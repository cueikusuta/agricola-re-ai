//! A092 養父母 (Adoptive Parents).
//!
//! 台帳 (data/bga-card-base-ledger.csv, card-text の正本):
//! 職業 / コストなし / 表示点数 0 / 役 ワーカー / 2-4人対応 / 2016ベース
//!
//! 印刷テキスト: 食料1を払えば、このラウンドで増えた新しい家族1人も
//! アクションを行える。その場合、新しい家族は新生児に含めない。
//!
//! エンジンマッピング:
//! - 家族増加 (`grow()`) で新生児が生まれたラウンドに、A092 所有者は
//!   食料1を支払って新生児1人に今回ラウンドのアクションを許可する
//!   (`Player::a092_extra_action_available` でワーククォータを+1)。1ラウンド1回。
//! - その新生児は「新生児」に含めない (`newborns` を1減らし、餌代を1食→2食に)。
//! - 既存語彙では「家族増加後の新生児行動許可＋新生児除外」を表現できない
//!   ため、カード専用実装とする。`src/cards/mod.rs` の `CardEffect` に新規
//!   変異体を追加せず、所有カード判定をエンジン側で行う。

use super::{CardDefinition, CardKind, PostPlayDestination};

pub fn a092_adoptive_parents() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}
