//! A144 係争物取り扱い人 (Sequestrator) のマイルストーン供託金の精算。
//!
//! 印刷本文（正本は `data/bga-card-base-ledger.csv` の A144 行 `card_text`。
//! 出典の内訳は `src/cards/per_card/a144.rs` のファイルヘッダ参照）:
//! 「このカードの上に葦3とレンガ4を置く。次に牧場3/畑タイル5を達成した
//! プレイヤーはカードに置いた葦3/レンガ4を得る。（さかのぼって適用しない）」
//!
//! 精算の読み取り（裁定）:
//! - 供託金はカードを出したときに一般サプライからカード上に置かれ、
//!   `PublicState::card_accumulations` の `(owner, "A144")` 台帳に
//!   葦3・レンガ4として保持される（配置は既存語彙
//!   `CardEffect::OnPlayPlaceOnCard` が行う）。
//! - 「達成したプレイヤー」に所有者の除外はない。カードを出した後に
//!   閾値を跨いだ所有者も受け取れる。「次に達成した」の順序は、各回跨ぎが
//!   確定した時点の席順（0, 1, 2, ...）で決まる。同時に跨いだ場合は
//!   席順で先のプレイヤーが受け取り、残りは失われない（別閾値の供託金は
//!   残る）。
//! - 「さかのぼって適用しない」は遷移条件として実装する: 精算直前の
//!   スナップショットで既に閾値以上だった席は、カードを出した時点を
//!   問わず（出した後も含め）その閾値では受け取れない。牧場数・畑タイル
//!   数は通常の進行では減らないため、これは「出した時点で既に達成して
//!   いたプレイヤーは受け取れない」と同値になる。
//! - 「畑タイル5」の畑タイルは農場盤面（15セル）上の物理タイルを数える
//!   (`Player::farm_fields`)。カード畑（仮想畑）はタイルではないため
//!   数えない。仕様JSONのパラメータ名 `field_tiles_at_least` も同義。
//!
//! 精算フックの配置（農場が変わりうる全実経路の出口）:
//! - `Game::apply_work_with_pause_options`（全作業アクションの単一
//!   funnel。ライブ/再生/Web の全モードが通る）: ログハッシュを
//!   記録する直前に精算し、コミット済み状態と記録ハッシュを一致させる。
//!   一時停止（pause）コミット時と完了コミット時の両方で精算する。
//! - `resume_pending_with_room_event`（全pending再開の単一funnel）:
//!   再開完了直後、`pending_resolution` イベントの記録前に精算する。
//!   再生時の期待後状態ハッシュ照合より前に行い、ライブと再生を一致させる。
//! - `Game::start_round`: ラウンド開始効果（耕作等）の跨ぎを、
//!   ラウンド開始完了時点で精算する。
//!
//! 精算は冪等である: 供託金は受け取り時に台帳から取り除かれるため、
//! 嵌套した入口（例: アクション内のラウンド遷移）で複数回呼ばれても
//! 二重に払われない。プレビュー用の使い捨てクローン上では結果が
//! 破棄される。

use crate::model::{Game, Good};

/// 対象カードID。
pub(crate) const A144_CARD_ID: &str = "A144";
/// 牧場の達成閾値（印刷本文「牧場3」）。
pub(crate) const PASTURE_THRESHOLD: u32 = 3;
/// 畑タイルの達成閾値（印刷本文「畑タイル5」）。
pub(crate) const FIELD_TILE_THRESHOLD: u32 = 5;

/// 農場が変わりうる入口の実行前に取る席毎の (牧場数, 物理畑タイル数)。
pub(crate) fn snapshot(game: &Game) -> Vec<(u32, u32)> {
    game.public
        .players
        .iter()
        .map(|player| {
            (
                player.pastures.len() as u32,
                player.farm_fields() as u32,
            )
        })
        .collect()
}

/// カード上の供託金残高を読む。
fn pool(game: &Game, owner: usize, good: Good) -> u32 {
    game.public
        .card_accumulations
        .get(&owner)
        .and_then(|cards| cards.get(A144_CARD_ID))
        .and_then(|goods| goods.get(&good))
        .copied()
        .unwrap_or(0)
}

/// 供託金を台帳から取り除く（`set_card_counter` と同じ掃除規約）。
fn drain_pool(game: &mut Game, owner: usize, good: Good) {
    let remove_owner = {
        let Some(cards) = game.public.card_accumulations.get_mut(&owner) else {
            return;
        };
        let Some(goods) = cards.get_mut(A144_CARD_ID) else {
            return;
        };
        goods.remove(&good);
        if goods.is_empty() {
            cards.remove(A144_CARD_ID);
        }
        cards.is_empty()
    };
    if remove_owner {
        game.public.card_accumulations.remove(&owner);
    }
}

/// 閾値を跨いだ席へ供託金を払う。供給上限で溢れる受け取りは行わず、
/// 供託金は台帳に残す（通常のゲームでは発生しない防御）。払出は作業
/// フェーズの建設資源獲得には数えない（`set_uncounted`）。
fn claim(game: &mut Game, owner: usize, seat: usize, good: Good) {
    let amount = pool(game, owner, good);
    if amount == 0 {
        return;
    }
    let Some(total) = game.public.players[seat]
        .supply
        .get(good)
        .checked_add(amount)
    else {
        return;
    };
    game.public.players[seat].supply.set_uncounted(good, total);
    drain_pool(game, owner, good);
}

/// `before`（入口時点のスナップショット）と現在の農場状態を比べ、
/// 牧場3 / 畑タイル5 を跨いだ席へ A144 の供託金を払う。
pub(crate) fn settle(game: &mut Game, before: &[(u32, u32)]) {
    let player_count = game.public.players.len();
    if before.len() != player_count {
        return;
    }
    for owner in 0..player_count {
        if !game.public.players[owner]
            .played_cards
            .iter()
            .any(|card| card == A144_CARD_ID)
        {
            continue;
        }
        for seat in 0..player_count {
            let (pastures_before, fields_before) = before[seat];
            if pastures_before < PASTURE_THRESHOLD
                && game.public.players[seat].pastures.len() as u32 >= PASTURE_THRESHOLD
            {
                claim(game, owner, seat, Good::Reed);
            }
            if fields_before < FIELD_TILE_THRESHOLD
                && game.public.players[seat].farm_fields() as u32 >= FIELD_TILE_THRESHOLD
            {
                claim(game, owner, seat, Good::Clay);
            }
        }
    }
}
