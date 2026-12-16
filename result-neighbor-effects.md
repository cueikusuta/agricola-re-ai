# 隣接プレイヤー効果（pass-left の共通化と実装）作業結果

対象 Issue: 「隣のプレイヤーが関わる効果のカード実装」（pass-left と隣接状態参照）
ブランチ: `feat/deepai-neighbor-effects`
基点: `origin/main`（マージ開始時 `fa01aeaf59380a219769a071f91a3c72b66d4789`）を取り込み、force-push せずに解消した。

## 0. 結論

- pass-left の2表現（`CardDefinition::post_play = LeftNeighborHand` と旧 `CardEffect::PostPlayPassLeft`）を
  `card_zones::handle_post_play_destination` の1経路に統合し、実行点を
  `card_events::dispatch_play_with_accumulations_and_space` の1箇所にまとめた。
- 左右方向は `post_play_destination::left_neighbor_seat` の正本どおり **時計回り隣席 `(seat + 1) % players`**
  に統一した（`docs/rule-decisions.md` の `1P -> 2P -> 3P -> 4P -> 1P` と一致）。main ではフィールド表現が
  `(player + 1) % players`、旧エンジン経由の効果表現が `(player + n - 1) % players` と食い違っていたため、
  3〜4人戦で効果表現のカードだけ逆隣へ渡る不一致を解消した。
- このPRで共通経路へ接続したのは **9枚**: A002 / A005 / A008 / B006 / B007 / C005 / D004 / E007 / E008。
- 既存 main の pass-left 定義（A006, B002/B003/B005/B008/B009, C006/C007, D002/D003, D007, D009, E006 など）も
  同じ共通ヘルパーを通るようになり、旧エンジン側の重複呼び出し6箇所を削除した。
- B068 は Issue #715 で仕様の `post_play.destination` が `played_area` に訂正済みのため接続しない。
- C004/D005 は仕様上 `left_neighbor_hand` だが、保護されたシナリオテストが `played_cards` に残ることを
  要求しているため、本PRでは `PlayedArea` のまま残す（残課題として明記）。
- 隣接状態を参照する B129 / C150 は、文献で効果は確定したが、エンジンの状態追加（最終手番の記録、
  ラウンド13スペースの座席占有判定）を伴うため、このPRでは実装せず設計案を記録した（第4章）。

## 1. 対象の確定

- `data/bga-card-specs/*.json` の `post_play.destination = left_neighbor_hand` を全件抽出し、
  `src/cards/` の定義と照合した。
- このPRで接続した9枚:
  - A002 移動耕作 / A005 粘土の山 / A008 食材かご
  - B006 採石場見学 / B007 賃金
  - C005 改修
  - D004 横挽きの木材
  - E007 ライ麦パン / E008 農産物直売所
- 接続方法は、8枚はカード定義に `post_play: LeftNeighborHand` を設定し、C005 は既存の `card()` 定義を
  `cards::pass_left()` で包んだ。A005 のみ、同カードを含む基本2人戦プリセットの定義直列化が保護された
  サンプラー golden テストで固定されているため、定義は `PlayedArea` のまま互換を維持し、
  `post_play_destination::effective_post_play_target` が ID で実行時に左隣へ渡す。効果ハンドラは変更していない。
- 対象外:
  - B068 マメ畑: Issue #715（2026-12-13）で「左隣へ渡るのは各デッキの001〜009のみ」と仕様が訂正され、
    `played_area` になったため接続しない。
  - C004 筆記板 / D005 畑の粘土: 仕様は `left_neighbor_hand` だが、保護された
    `tests/card_scenarios/band_c.rs` / `band_d.rs` が `played_cards` に残ることを明示的に検証している。
    `tests/` は変更禁止のため、本PRでは定義を `PlayedArea` のまま残し、共通経路側は対応済みなので
    保護契約の見直しと同時に別途接続する残課題とする。
  - A001 雨除け / C002 厩 / E001 簡易納屋: 既存 main でも `PlayedArea` のまま（厩まわりの進行中範囲）。

## 2. post-play 共通化・左右方向の統一

### 2.1 変更内容

- `src/card_zones.rs`
  - `handle_post_play_destination` を `post_play_destination::effective_post_play_target` と
    `left_neighbor_seat` を使う実装に置き換えた。フィールド表現と旧効果表現を同じ経路で処理する。
  - 座席数・プレイヤー添字・手札配列の範囲を検証する。1人戦は左隣が無いので場に残す。
  - 既に左隣の手札にある場合は何もしない（冪等）。場にも左隣の手札にも無い場合は
    `CardNotInZone` を返す。
  - `Player::card_points` はカードの点数を移動前に `checked_sub` で確認し、失敗時はカードを動かさない
    （部分適用を防ぐ）。成功後に `move_card` で場から左隣の手札へ移し、`card_points` を更新する。
    負の印刷点も正しく戻る。
- `src/card_events/dispatch.rs`
  - 点数加算（`update_card_points_on_play`）の後、post-play を
    `handle_post_play_destination` の1回の呼び出しに統一した。
  - D002/D003 の保留（MeetingPlace / MajorImprovement / FamilyGrowthWithRoom / ModestFamilyGrowth で
    dwelling plan / furrows を後続の保留解決へ委ねる既存判断）は維持し、保留時はこの共通呼び出しをスキップする。
- `src/engine.rs`
  - 各プレイ経路に残っていた `handle_post_play_destination` の明示呼び出し6箇所を削除し、
    `dispatch_play` 側の1箇所に集約した（二重移動を防止）。
- `src/cards/mod.rs`
  - 既存定義を1行で包める `pub(crate) fn pass_left(definition)` を追加した。
- `src/cards/band_a.rs`, `band_b.rs`, `band_c.rs`, `band_d.rs`, `band_e.rs`, `presets.rs`
  - A005 を除く上記8枚の `post_play` を `LeftNeighborHand` に変更・設定した。
  - A005 は基本2人戦プリセットの定義内容を変えない互換ルーティングとし、`src/post_play_destination.rs` の
    `effective_post_play_target` で ID から `LeftNeighborHand` を返すようにした。併せて、
    改善数カウント（`award_first_occupation_improvement_bonus`）も `effective_post_play_target` を使うようにした。
  - `src/cards/band_d.rs` の D007 向けエンジンテスト4件は旧 `(owner + players - 1) % players` から
    正本の `(owner + 1) % players` に期待値を更新した。
- `src/pass_left_immediate_ops.rs`
  - ヘッダの注意書きを、共通ヘルパーも同じ `left_neighbor_seat` を使う現在の状態に更新した。
- `src/cards/mod.rs` の2人戦プリセット `content_hash` ピン留め
  - 今回の9枚のうち組み込み2人戦プリセット（`verified_basic_card_set`）に含まれるのは A005 のみ。
    ただし A005 の定義直列化は変えず実行時ルーティングにしたため、ピン留め値
    `58491e865725a8362f89cb5dbc9dd5b71f2a9e9579a2d4e26b0c72e7f4619e83` は変更しない
    （定義数・ID順も不変）。D004/E007/E008 は `verified_immediate_resource_cards` に含まれるが、
    2人戦プリセットでは D/E が除外されるためハッシュ対象外。

### 2.2 挙動の要点

- 2人戦では左隣と右隣が同じ席になるため方向差は表面化しないが、3人戦以上では時計回り隣席
  `(seat + 1) % n` に統一される。
- カードは出した時に一度だけ左隣へ移る。再入しても既に左隣の手札にあれば動かず、点数も二重に引かない。
- 1人戦（テスト用）は移動先が無いため場に残す。
- pass-left するカードの `card_points` は出した時に加算し、渡す時に同額を減算するため、
  `played_cards` の印刷点数合計と一致する。

### 2.3 追加したソーステスト

- `src/card_zones.rs`:
  - 2〜4人戦の全座席で、両表現が `left_neighbor_seat` の時計回り左隣と一致すること
  - 移動と点数差し引き、および再実行時の冪等性
  - 負の印刷点の扱い
  - 点数の `checked_sub` 失敗時にカードを動かさない原子性
  - フィールド表現の1人戦で場に残ること
- 既存の3人戦方向テストの期待値を `(p + 1) % 3` に更新した。
- 統合テストの既存契約（`tests/ch02_b_onplay_simple.rs`, `tests/a006_storage_barn.rs`,
  `tests/b105_e006_gain_each.rs`, `tests/d002_dwelling_plan.rs`, `tests/mcts_pass_left.rs` など）は
  変更せず、CI で確認する。

## 3. 接続したカード一覧

| ID | カード | 費用 | 出した時の効果（要約） | 接続方法 |
|---|---|---|---|---|
| A002 | 移動耕作 | 飯2 | 畑1つを耕す | `post_play` |
| A005 | 粘土の山 | 飯1 | 保管粘土2につき粘土1 | `effective_post_play_target` 実行時互換ルーティング |
| A008 | 食材かご | 葦1 | 前提: 職業2・改善2。麦1と野菜1 | `post_play` |
| B006 | 採石場見学 | 飯2 | 前提: 職業1。家族1人につき石1 | `post_play` |
| B007 | 賃金 | 無料 | 飯2＋下部の大改善1につき飯1 | `post_play` |
| C005 | 改修 | 飯1 | レンガの部屋1につきレンガ1＋改善1につきレンガ1 | `pass_left` ヘルパー |
| D004 | 横挽きの木材 | 飯1 | 手元の石1につき木1 | `post_play` |
| E007 | ライ麦パン | 麦1 | 飯4 | `post_play` |
| E008 | 農産物直売所 | 野菜1 | 野菜1 | `post_play` |

- B068 / C004 / D005 を除いた理由は第1章のとおり。

## 4. 隣接状態を参照するカードの調査（今回は実装せず）

### 4.1 B129 隣り合わせた人（Seatmate）

- 文献（BGAカード情報wiki, p=3128）: 「ラウンドスペース13にあるアクションスペースは、
  あなたの右隣か左隣のプレイヤーの人物達が占有していても使える。」
- 対象は「ラウンド13で公開されるアクションスペース」1つ。自分の右隣・左隣のどちらかの人物が
  1人だけ置いているときに、自分の人物を追加で置ける（ワーカーは消費する）。
- 実装案:
  - `PassiveRule::SeatmateRound13Space` を追加（保存フィールドは増やさない）。
  - ラウンド13で公開済みのスペースを `PublicState::revealed` から特定し、`space_occupant_owner` が
    自分の左右の座席であるときだけ、`passive_shared_space_allowed` と `legal_spaces` に追加する。
  - A026（Sleeping Corner）の「他のプレイヤーが1人で使っているスペースへ入れる」経路を再利用できる。
- 見送り理由: 既存の A025/A026 と同じ経路で実装できる見込みだが、ラウンド13スペースの同定、
  追加スペース（4人用の集団スペース）との排他、AI観測への影響を別途レビューする必要がある。
  A026 の実装をそのままコピーすると、追加スペースの `group_occupied` 条件と衝突しうる。

### 4.2 C150 オウムブリーダー（Parrot Breeder）

- 文献（BGAカード情報wiki, p=2939）: 「自分の手番に、共通のストックに小麦1を払うことで、
  右隣のプレイヤーが直前の手番で使用したアクションスペースを使用することができる。」
  寸評でも「その占有されてるアクションスペースに自分の手番で家族を置ける（ワーカーは使う）」と補足。
- 実装案: 右隣（`(seat + 1) % players`）の「直前の手番」のアクションスペースを記録する必要がある。
  - 案A: `PublicState` に `last_space_by_player: Vec<Option<Space>>` を追加する。
    保存・再演・状態ハッシュ・AI観測のすべてに影響するため、独立レビューが必要。
  - 案B: イベントログから右隣の直近の `PlaceWorker` を探す。状態追加は不要だが、
    「直前の手番がスペース使用でない場合」の判定と、ログを持たない観測経路の扱いが難しい。
  - 使用時は小麦1を共通ストックへ払い、そのスペースの効果を通常どおり適用する。
- 見送り理由: 状態追加またはログ依存のどちらを採るかで保存/再演の互換性が変わる。
  このPRは pass-left の共通化が主目的で、状態スキーマの変更を混ぜるとレビュー範囲が広がりすぎる。

### 4.3 その他の隣接カード

- 仕様の `post_play.destination = left_neighbor_hand` 以外で、他プレイヤーの状態を参照するカードは
  上記2枚（B129/C150）。C141 のような「他プレイヤーの行為に反応する」型は既に実装済みで、
  隣接座席に依存しないため対象外。
- 文献で効果は確定しており、未決定のルール解釈は無い。人間への質問チェックリストは無し。

## 5. 検証

ローカルの Cargo / Rust ビルド・テストは禁止のため、検証は GitHub Actions の最新HEADに対して行う
（結果は PR #560 の本文・コメントおよび本節に記録する）。

- 保護パス（`.github/workflows/`, `Cargo.toml`, `tests/`）は `origin/main` から変更していない。
- マージコミットは `origin/main` を第二親に持ち、force-push していない。
- コード変更HEAD `c7435b1c605ea99872280d79605b31798b9a0f76` の GitHub Actions:
  - Rust CI https://github.com/cueikusuta/agricola-re-ai/actions/runs/49874646836 :
    `Detect changed files` success、`rustfmt` success、`clippy` success、`cargo test` success、
    `M1/M2/M7 seeded performance` success、`CI required` success。
  - Pipeline Gates https://github.com/cueikusuta/agricola-re-ai/actions/runs/49874647094 :
    `Pipeline gates (spec/catalog/blockers)` success。
- この節を追記した最終ドキュメントコミットのチェック結果は PR #560 本文に記録する。

## 6. 残課題

- C004 / D005 の pass-left 接続: 共通経路は完成済み。保護されたシナリオテストの契約見直しと合わせて別途行う。
- B068 は Issue #715 の仕様（`played_area`）に従い、pass-left の対象外。
- A001 / C002 / E001 の pass-left は既存の進行中範囲。
- B129 / C150 は上記の設計案で別PR。
- D004/D005 の仕様に欠けている前提（D004: 職業3、D005: 栽培中の畑1）は、既存の監査結果どおり
  実装側にも前提が無い。カード効果そのものの修正はこのPRの範囲外。
