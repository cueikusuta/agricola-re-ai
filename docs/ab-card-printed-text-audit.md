# A/B カード 印刷条件 監査フォローアップ

本ドキュメントは、PR #738 の A/B帯カード監査で「(1) 実装が印刷と一致しない」かつ「(2) 仕様JSONが印刷と一致しない」と分類された A018 / A044 / A052 の3枚について、印刷条件を実装し仕様JSON・テスト契約と同期した内容を記録する。

正本は台帳 `data/bga-card-base-ledger.csv` の `card_text` / `prerequisite` 列（BGA Wiki 転記、source_url 付き、AGENTS.md 第6項の例外）とする。

## 修正済み (P1)

| カード | 印刷文字（台帳） | 修正前 | 修正後 | 根拠 |
|---|---|---|---|---|
| A018 車輪鋤 (Wheel Plow) | 職業2 の前提条件。ラウンド中最初に農地/開墾を使った人物が畑を2耕す | 前提条件なし（職業0〜1でも出せた） | `CardRequirement::MinimumOccupations(2)`（コード）＋ `play.prerequisites: occupation_count n=2`（spec JSON） | 台帳 `prerequisite` = 職業2; BGA Wiki ?p=3407 |
| A044 池の小屋 (Pond Hut) | ちょうど職業2（上限も下限も必要） | 前提条件なし | `MinimumOccupations(2)` **and** `MaximumOccupations(2)`（コード）＋ `play.prerequisites: occupation_count n=2,max=2`（spec JSON） | 台帳 `prerequisite` = ちょうど職業2; BGA Wiki ?p=3381 |
| A052 手投げ斧 (Throwing Axe) | ラウンド7またはその後に出す | 前提条件なし（ラウンド1から出せた） | `CardRequirement::MinimumRound(7)`（コード）＋ `play.prerequisites: round_gte n=7`（spec JSON） | 台帳 `prerequisite` = ラウンド7またはその後に出す; BGA Wiki ?p=3373 |

コード側は `CardEffect::Prerequisite` を `TriggerPhase::Replace` に組み込み、`can_play` / `prerequisites_met` で出し時の条件を実際に強制する（`src/cards/mod.rs`, `src/card_events.rs`）。A044 の「ちょうど2」は下限と上限の両方が必要なため、B050 の `MaximumOccupations(3)` 実装形を上限の先例とする。A052 のラウンドゲートは B051 の `MinimumRound(7)` と同じ形。

## spec JSON と builder の同期

3枚の spec JSON は手編集せず、`scripts/build_bga_card_specs.py` の `PREREQ` にエントリ（A018 / A044 / A052）を足して再生成した。これらのカードは builder 管理対象であり、`test_bga_card_specs_builder.py` がコミット済み JSON と builder 出力の完全一致を検証する。

語彙：A044 は `occupation_count` の `n/max` を、A052 は `round_gte` を spec 述語として使用（いずれも `schemas/bga-card-spec.schema.json` の `condition` で許容される形式）。

## 確認し問題なかったカード（変更なし）

- A063 オランダ式風車: 焼成ボーナスは収穫後のラウンドにガード済み。`dispatch_after_harvest_bake` は `src/card_events/dispatch.rs:1825` で `round < 2 || !HARVEST_ROUNDS.contains(&(round - 1))` の時点で早期リターンし、ハンドラの無条件食料加算はそのウィンドウ内に到達した場合のみ到達する。
- A143 石切り: `MinimumPlayers(3)` は台帳の 3+/4+ 該当（2人用 `no`）と一致。
- B050 バターチャーン: `MaximumOccupations(3)` は 条件「職業3以下」と一致。A044 の上限の先例。
- B051 採掘シャベル: `MinimumRound(7)` は ラウンド7以降 と一致。A052 のラウンドゲートの先例。

## テスト契約

`data/bga-card-tests/{A018,A044,A052}.json` は、移行規則（rust_scenario_migrated_cards()）どおり Rust シナリオテスト（`tests/card_scenarios/band_a.rs` の `a018_*` / `a044_*` / `a052_*`）へ移行済みのため退役。テスト契約側の変更はこの再構築の対象外（`tests/` は保護パス）ため、当面は spec JSON / コード側の同期を優先する。

Refs #738
