# A109（小商人 / Small Trader）シナリオテスト監査・食い違い修正

監査対象: `main` 基点 `134baef` のカード定義・エンジン呼び出し箇所・仕様JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A109 行の転記（「大きいまたは小さい進歩」アクションをするたびに、手札から進歩を出したら、追加で食料3を得る。）を正とし、`data/bga-card-specs/A109.json` および `docs/rule-decisions.md`（Issue #390、2026-12-12 決定）と照合した。

## 結論

- **カード定義（`src/cards/band_a.rs` の A109）**: 印刷本文・仕様と一致（職業・コストなし・前提なし・0点・`use_limit: None`・`AfterImprovementPlayedGain { good: Food, amount: 3 }`・`PlayedArea`）。定義自体は変更していない。
- **エンジン側の食い違い修正（3点＋B049 ゲート分離）**: 既存仕組みの範囲で修正し、テストを追加した。
  1. `src/engine/work.rs`: `Space::MeetingPlace` + `Detail::PlayMinor` / `PlayMinorCostOption` の `is_improvement_action` を `true` → `false`（集会所は Minor Improvement のみ付与のため不発）。
  2. `src/engine/work.rs`: `Space::MajorImprovement` + `Detail::PlayMinorChoice` の `is_improvement_action` を `false` → `major_or_minor_action`（盤面の大進歩マスでは `true` で発火、付与経路からの委譲では `false` で不発）。
  3. `src/engine/work.rs`: `RoundSpaceAction::ChooseAction`（`RoundSpaceGrantedAction::MinorImprovement`）の `Detail::PlayMinor` を `true` → `false` にし、`PlayMinorChoice` / `PlayMinorWithPlow` / `PlayMinorWithRoundSpaces` / `PlayMinorCostOption` の委譲にも `execute_work_with_action_flag(..., required != RoundSpaceGrantedAction::MinorImprovement)` を通して `major_or_minor_action` を伝搬。
  4. `src/card_events/dispatch.rs`: Phase 4b の `if is_improvement_action` ガードを `CardEffect::AfterImprovementPlayedGain` のみに限定し、B049 天秤（`AfterPlacementGainIfImprovementsEqualOccupations`）がアクション種別に依存せず発火するよう分離。
- **未対応の仕組み不足（別 Issue に分離）**: `Space::HouseRedevelopment`（`Detail::Renovate` / `Detail::RenovateDetailed`）は市場大進歩（`Option<Improvement>`）しか扱えず、改築後に手札の小進歩を出す経路自体が存在しない。1 PR の範囲を超える新詳細形・合法手・UI/リプレイ拡張が必要なため、[Issue #2553](https://github.com/cueikusuta/agricola-re-ai/issues/2553) に記録した。

## 印刷本文・Issue #390 決定との経路照合

| 経路 | 期待 | 本 PR 後 | 確認テスト |
| --- | --- | --- | --- |
| `MajorImprovement` + `PlayMinor` | 発火 | `true` | `tests/ch04_after_improvement_played.rs` + `src/card_events/a109_small_trader_scenario_tests.rs` |
| `MajorImprovement` + `PlayMinorChoice` | 発火 | `true`（修正済み） | `a109_major_improvement_play_minor_choice_triggers` |
| `MeetingPlace` + `PlayMinor` | 不発 | `false`（修正済み） | `a109_meeting_place_play_minor_and_choice_do_not_trigger` |
| `MeetingPlace` + `PlayMinorChoice` | 不発 | `false` | `a109_meeting_place_play_minor_and_choice_do_not_trigger` |
| カード付与 `RoundSpaceGrantedAction::MinorImprovement` + `PlayMinor` / `PlayMinorChoice` | 不発 | `false`（修正済み） | `a109_granted_minor_only_does_not_trigger_for_play_minor_or_choice` |
| カード付与 `MajorOrMinorImprovementAction`（A095） | 発火 | `true` | `a109_granted_major_or_minor_action_triggers` |
| `FamilyGrowthWithRoom` + `GrowWithMinor` | 不発 | `false` | `tests/ch04_after_improvement_played.rs` |
| `Lessons` + `PlayOccupation` | 不発 | `false` | `a109_market_major_purchase_and_lessons_occupation_do_not_trigger` |
| 市場大進歩購入（`Detail::Buy`） | 不発 | 経路外 | `a109_market_major_purchase_and_lessons_occupation_do_not_trigger` |
| `HouseRedevelopment` + 手札小進歩 | 発火 | 未実装（Issue #2553） | 契約 `A109-renovation-combined` のみ |
| B049 天秤との独立性 | B049 は発火 | 分離済み | `b049_scales_stays_decoupled_from_a109_action_gate` |

## 既存テスト（`tests/ch04_after_improvement_played.rs`、保護対象のため変更なし）

- レジストリ到達性、`apply_on_play_effects` の不変性
- ディスパッチャ経路: 小進歩で +3 食料、職業で不発、複数回発動、A109 プレイ前の小進歩は不発、`is_improvement_action = false/true`
- エンジン経路: `FamilyGrowthWithRoom + GrowWithMinor` 不発、`MajorImprovement + PlayMinor` 発火

## 追加した実動テスト（`src/card_events/a109_small_trader_scenario_tests.rs`）

- `a109_definition_and_self_play_match_printed_text`
- `a109_meeting_place_play_minor_and_choice_do_not_trigger`
- `a109_major_improvement_play_minor_choice_triggers`
- `a109_granted_minor_only_does_not_trigger_for_play_minor_or_choice`
- `a109_granted_major_or_minor_action_triggers`
- `a109_market_major_purchase_and_lessons_occupation_do_not_trigger`
- `a109_cost_must_be_paid_before_reward_is_granted`
- `a109_play_order_multiple_uses_and_owner_only_boundaries`
- `b049_scales_stays_decoupled_from_a109_action_gate`

## 契約JSON（`data/bga-card-tests/A109.json` / `data/bga-card-specs/A109.json`）

- A109 は `scripts/build_bga_card_specs.py` の `CARDS` 表外のため直接編集し、仕様JSONの `review.test_case_ids` と同期した。
- 台帳（`data/bga-card-base-ledger.csv`）の `implementation_status` は `implemented` のまま仕様JSONと一致しているため変更していない。
- `data/bga-card-specs/A109.json` の `review.notes` の未反映記述を更新し、残存の改築併用経路を Issue #2553 へ紐づけた。

## 典拠

- 一次出典（アクション名）: 2016年改訂版 Lookout 公式付録 §6 Action Spaces（`docs/rule-decisions.md` Issue #390 節に整理済み）
- 台帳転記: `data/bga-card-base-ledger.csv` A109 行
- 第三者資料（一次典拠とは主張しない）: `https://agricola.cloudfree.jp/?p=3316`、`https://agricola.cloudfree.jp/cardlist_en/`
