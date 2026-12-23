# A034（剪定ばさみ / Loppers）シナリオテスト監査

監査対象: `origin/main`（基点 `cdbdea9`）のカード定義・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の日本語本文を基準に照合した。仕様JSON (`data/bga-card-specs/A034.json`) と実装 (`src/cards/band_a.rs`) も同じコスト・前提条件（職業2）・効果（`after_fence_build` 任意交換: 木材1＋ストックの柵1本 → 食料2＋ボーナス1点）で一致しており、定義と本文の食い違いは見つからなかった。

## 結論

既存のユニットテスト・シナリオテスト・エンジン結合テストが、発動条件・非発動条件・対象範囲の境界・コスト支払い・タイミングの前後を既に網羅しているため、重複するシナリオテストは追加しない。保護対象（`.github/workflows/`, `Cargo.toml`, `tests/`）は変更していない。カード台帳の実装状態は `implemented`、仕様の `test_case_ids` は `A034-normal` と `A034-declined`。

## 既存テストの根拠

### 発動条件を満たす場合・コストの支払い
- `src/cards/band_a.rs::a034_normal_exchanges_wood_and_fence_for_food_and_point`
  - 木材1を所持した状態で柵を4本建設した後に交換を受諾し、木材-1、食料+2、ボーナス+1点、`fences_paid == 1`、`fence_budget_used() == 5`、`fence_materials_remaining() == 10` を確認。
- `tests/card_scenarios/band_a.rs::a034_normal_pays_stock_fence_and_lowers_the_cap`
  - `Space::Fencing` で1マスの牧場（4本）を建設した後に `PendingResolution::Custom { confirmed: true }` で解決し、牧場建設分の木4＋交換分の木1の支払い、食料+2、ボーナス+1点、未建設ストック柵1の消費（建設済み柵4本は壊されない）を確認。

### 発動条件を満たさない場合（任意辞退・不発）
- `src/cards/band_a.rs::a034_declined_keeps_wood_and_fence`
- `tests/card_scenarios/band_a.rs::a034_declined_pays_nothing`
  - 交換可能な状態で辞退（`confirmed: false`）した場合、木材・食料・ボーナス点・`fences_paid` が変化せず建設済み柵が維持されることを確認。
- `src/cards/band_a.rs::a034_not_offered_without_a_fence_build`
- `tests/card_scenarios/band_a.rs::a034_not_offered_without_a_fence_build`
  - 柵建設が発生しないアクション（例: `Space::Forest`）ではオファーが発生しないことを確認。
- `src/cards/band_a.rs::a034_not_offered_without_wood`
  - 木材0ではコストを支払えずオファーが発生しないことを確認。
- `src/cards/band_a.rs::a034_not_offered_when_the_fence_budget_is_exhausted`
- `tests/card_scenarios/band_a.rs::a034_not_offered_when_the_fence_budget_is_exhausted`
  - 15本の上限を使い切っている場合（建設済み15本、または `fences_paid == 11`＋建設4本）はストックの柵を支払えないためオファーが発生しないことを確認。
- `src/cards/band_a.rs::a034_only_the_owner_benefits`
  - A034を場に持たないプレイヤーにはオファーが発生しないことを確認。

### 対象範囲の境界
- `src/cards/band_a.rs::a034_requires_two_occupations`
- `tests/card_scenarios/band_a.rs::a034_requires_two_occupations`
  - 職業0枚・1枚ではプレイ不可でコストも支払われないこと、職業2枚以上で木1を支払ってプレイできることを確認。
- `tests/card_scenarios/band_a.rs::a034_paid_material_gates_the_next_fence_build`
- `tests/a034_loppers.rs::a034_fence_budget_ledger_gates_the_next_build`
- `tests/a034_loppers.rs::a034_fence_budget_is_validated`
  - `fences_paid` が共有の15本上限に算入され、上限を超える次の柵建設・状態バリデーション（`built 4 + paid 12 = 16`）が拒否されることを確認。

### タイミングの前後
- `src/cards/band_a.rs::a034_fires_on_each_fence_building_action`
  - 柵建設アクションのたびに（`every_use`）再度オファーが発生し、都度 `fences_paid` と累積報酬が進むことを確認。
- `tests/card_scenarios/band_a.rs::a034_normal_pays_stock_fence_and_lowers_the_cap`
  - 決定待ち（`Transition::Paused`）時点ではまだ交換コストが引かれておらず、解決後にのみ反映されることを確認。
- `tests/a034_loppers.rs::a034_decision_survives_save_load_and_resolves_once`
  - 未解決のA034決定が save/load をまたいで保持され、解決が1回だけ適用されること、およびエンジン経路と共通リゾルバの結果が一致することを確認。

## 補足（台帳と仕様JSONのメタデータ差）

`scripts/card_spec_diff.py A034` では `review_status: ledger="inventory_only" vs spec="bga_checked"` の1件のみ差があるが、カード効果・コスト・前提条件・本文の差分はない。本PRでは台帳変更は行わない。

## 実施した変更

この監査記録のみを追加した。Rustコード、テストコード、仕様定義、台帳、CI設定は変更していない。
