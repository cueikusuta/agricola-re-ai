# 実装×台帳 一対一差分レポート（Issue #115 / M10-DATA）

再生成:

```sh
python3 scripts/card_impl_diff.py \
  --json docs/card-implementation-diff.json \
  --markdown docs/card-implementation-diff.md
```

**自動突合レポート。片側が正しいと断定せず、`verified` へ昇格させない。**

公式原文・カード画像・カード全文は収録しない。台帳の `preliminary`（自動一次分類）と`unverified`（公式照合未了）は本レポートでは変更しない。差分は監査の入力であり、コードと台帳のどちらかを正しいと確定するものではない。

## 1. 数え方（構造検証と照合は別）

| 項目 | 値 |
|---|---:|
| 台帳の行数 | 840 |
| 一次台帳の行数 | 840 |
| `src/cards/*.rs` が定義するカードID | 695 |
| 同・定義の総数（人数別バリアントを含む） | 697 |
| 既定レジストリに登録されたID | 680 |
| 一次台帳が「実装済み」と主張するID | 52 |
| 差分が1件以上あるカード | 664 |
| うち**重い差分**（下記3節） | 12 |
| 情報提供の差分だけのカード | 651 |
| パーサ限界だけのカード（効果を判定していない） | 1 |

定義数はコードにある `CardDefinition` を数える。**配布可能でも公式照合済みでもない。**

JSONの `implemented` は対局向けの既定レジストリへの接続を示す。`build_default_registry()` から到達できない定義は `not-in-default-registry` として別に数える。

## 2. 台帳とコードの整合性

- コードにあり台帳に無いID: 0 件
- 一次台帳が実装済みと主張してコードに無いID: 0 件
- コードにあるが一次台帳が未実装と主張するID: 643 件
- `build_default_registry()` に未接続のID: A036, A039, B149, C016, C035, C117, C132, D009, D024, D056, D114, E016, E033, E036, E096
- うち旧A/B固定回帰用のみ: B149

全登録数は人数条件を適用した実対局の配布枚数とは異なる。公式照合の状態で配布セットを分けない。

Issue #115 が名指しした高リスクカードの在処:

| ID | 状態 |
|---|---|
| A005 | コードに定義あり |
| D159 | 台帳のみ（コードに定義なし） |

一次台帳の `implementation_reference` は 34 件のまま更新されていないため、実際に定義があるカードが「未実装」と表示される。**台帳側の追従は本PRの範囲外**であり、本レポートは推測で `implementation_reference` を書き換えない。

## 3. 差分の内訳（重い差分と情報提供を分離）

仕様JSONのトリガー語彙（`on_use_grain_utilization` など）は `src/cards` の効果語彙より細かく、 1対1に対応しない。家族レベルの相違は**監査の材料**であって実装誤りの証明ではないため、 以下の3種類に分けて数える。

- **重い差分**: 実装または台帳の不整合を具体的に示すもの
- **情報提供**: 語彙の粗さに由来する可能性があるもの（`preliminary-says-unimplemented` など）
- **パーサ限界**: 本スクリプトが式を読めず、効果について何も主張しないもの

| 差分 | 種別 | 件数 |
|---|---|---:|
| `cost-differs-from-spec` | **重い** | 7 |
| `cost-modelled-as-requirement` | 情報提供 | 2 |
| `effect-hook-differs-from-spec` | 情報提供 | 267 |
| `effect-hook-not-modelled-in-parser` | パーサ限界 | 1 |
| `effect-hook-unresolved-in-code` | **重い** | 2 |
| `effect-wired-outside-definition` | 情報提供 | 14 |
| `kind-differs-from-audit-ledger` | **重い** | 1 |
| `kind-differs-from-preliminary-ledger` | **重い** | 1 |
| `kind-differs-from-spec` | **重い** | 1 |
| `not-in-default-registry` | 情報提供 | 15 |
| `player-count-variants` | 情報提供 | 1 |
| `points-differ-from-spec` | **重い** | 4 |
| `preliminary-says-unimplemented` | 情報提供 | 643 |
| `spec-cost-not-comparable` | 情報提供 | 16 |
| `spec-points-pending-official-source` | 情報提供 | 1 |

### 3.1 重い差分の全件

| ID | 日本語名 | 差分 | コード側の根拠 |
|---|---|---|---|
| A037 | 大枠のこぎり | `effect-hook-unresolved-in-code` | presets.rs / pool=verified_round_and_harvest_cards |
| B048 | 森の石 | `points-differ-from-spec` | counter_cards.rs / pool=verified_band_b_counter_cards |
| B055 | 整備保証 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_b_counter_cards |
| B072 | 農業愛 | `effect-hook-unresolved-in-code` | band_b.rs / pool=verified_band_b_cards |
| C075 | 薪 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_c_counter_cards |
| C117 | 補助作業員 | `kind-differs-from-audit-ledger`, `kind-differs-from-preliminary-ledger`, `kind-differs-from-spec` | mod.rs / 未登録=new_mechanism_card_definitions |
| C120 | 農作業従事者 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_c_counter_cards |
| E021 | 羊皮の絨毯 | `cost-differs-from-spec` | band_e.rs / pool=verified_band_e_counter_cards |
| E031 | 室内装飾品 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E038 | 釣竿集め | `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E052 | 小部屋 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E056 | ローマ土器 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |

各項目は `src/cards` を直接読んで確認した上で掲載している。 **修正はカード効果エンジン側（`src/`）の範囲なので本PRでは行わない。** 記録のみ行い、後続Issueの入力とする。

### 3.2 カード定義外にある実装の根拠

配線の存在を示す。カードルール全体や通常対局の動作を検証したという意味ではない。

- **A162**: Game::space_pool admits the Forest/Clay Pit gap for its owner (src/engine.rs); execute_work grants the fixed reward through the ordinary worker path (src/engine/work.rs; a162_live_tests in src/card_action_space_ops.rs)
- **B024**: next_worker_or_round consumes consecutive_bonus_remaining so the owner places again in the same work phase when one of the two consecutive placements can use a livestock market, and grant_b024_consecutive_bonus arms the bonus when the owner's work turn starts (src/engine/work.rs; src/model.rs PublicState::consecutive_bonus_remaining; src/cards/band_b_tests.rs b024_lasso_tests)
- **B029**: commit_worker_placement records the 授業 (Lessons) half and the cooking-conversion sites record the pot-improvement half (src/engine.rs commit_worker_placement; src/engine/anytime.rs CookAnimal/ConvertCrop; src/engine/baking.rs bake_allocated; src/engine/animals.rs place_animals; src/field_sow_occ_ops.rs pay_animal_play_cost; src/special_rule_cards_ops.rs award; src/cards/per_card/b029.rs)
- **C070**: play_from_hand_in_round registers the vegetable-only card field (src/card_zones.rs); each vegetable that field yields in a field phase may be turned into 4 food via FeedingPlan::c070_cook (src/harvest.rs; src/cards/band_c_tests.rs)
- **D024**: next_worker_or_round consumes simultaneous_placement_stage so the owner places the 4th person immediately after the 3rd with no interleaved turn, grant_d024_simultaneous_offer arms the offer at the 3rd-person turn when the owner has exactly 4 family members, and d024_second_placement_space re-opens the 3rd person's space for the 4th (src/engine/work.rs; src/card_special_ops.rs CardSpecialOpsState::simultaneous_placement_stage; src/cards/per_card/d024.rs d024_simultaneous_pair tests)
- **D048**: d_round_and_cooking_ops::resolve_civic_facade_round_start compares the owner's private hand before round-start effects in card_events::dispatch_start_round_with_accumulations; civic_facade_can_play enforces the minimum of three rooms through cards::play_cost::prerequisites_met_in_context (src/d_round_and_cooking_ops.rs; src/cards/per_card/d048.rs)
- **D056**: d_round_and_cooking_ops::apply_slaughterhouse_bonus fires from the kitchen, oven and hearth cook actions (src/d_round_and_cooking_ops.rs; tests/d056_slaughterhouse.rs; ledger status `tested`)
- **D075**: play_from_hand_in_round registers one card field with two wood-only planting slots (src/card_zones.rs); ordinary sowing and field-phase harvest consume and yield wood through this field (src/engine.rs; src/harvest.rs; src/cards/band_d_tests.rs d075_normal_sow_and_harvest). 未確認・別修正: 得点で1畑と数える処理、C112と木材・小麦を混ぜる播種、特殊柵と併用する播種、通常対局の保存と独立再演。カードの完成を示さない。
- **D116**: card action space registration, placement, fee payment, and effect execution are wired via PublicState::card_action_spaces and Detail::UseCardActionSpace (src/card_action_space.rs; src/engine/work.rs)
- **E072**: play_from_hand_in_round registers the standard card field (src/card_zones.rs); the field phase awards one food only when that field yields a crop (src/harvest.rs; src/cards/band_e_tests.rs)
- **E073**: the owner's single-field full harvest rides FeedingPlan::e073_full_harvest_field, validated in harvest_fields_with_plan and applied by the field-phase yield loop in harvest_fields_for_plans, which takes ALL standing crops from the one chosen planted field while every other field keeps the normal single-crop harvest (src/harvest.rs; src/cards/per_card/e073.rs e073_* tests)
- **E092**: Game::can_grow_on_room_space admits the room-less growth through field_doctor_allows, and execute_growth_checked_worker spends the once-per-game use in card_uses_game (src/engine.rs; e092_surround_growth_and_replay in src/cards/per_card/e092.rs)
- **E112**: the owner's per-field grain retention choices ride FeedingPlan::e112_leave_crop_fields, validated in harvest_fields_with_plan and applied by the field-phase yield loop in harvest_fields_for_plans, which keeps the grain token on each selected standing grain field and grants 1 grain from the general supply instead (src/harvest.rs; src/cards/band_e_tests.rs)
- **E161**: card action space registration, placement, fee payment, and effect execution are wired via PublicState::card_action_spaces and Detail::UseCardActionSpace (src/card_action_space.rs; src/engine/work.rs)

## 4. カード別の一対一差分（全件）

費用は `資源+数量` の連結。`未記録` は仕様JSONまたは台帳に値が無い、 `未解析` はコードから機械的に読めなかったことを示す。 `effects_state` の `empty` はコードが `vec![]` を積んでいる、`unresolved` は 本スクリプトが式を読めていないことを示す。

| ID | 日本語名 | 英語名 | 種別(コード/台帳/仕様) | 費用(コード/仕様) | 点数(コード/仕様) | hook(コード/仕様) | 人数(コード/仕様) | 効果の解析状態 | 定義元 | 差分 |
|---|---|---|---|---|---|---|---|---|---|---|
| A001 | 雨除け | Shelter | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| A002 | 移動耕作 | Shifting Cultivation | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A003 | ペーパーナイフ | Paper Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | a003.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A004 | 幅木 | Baseboards | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| A005 | 粘土積み場 | Clay Embankment | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | — |
| A006 | 納屋 | Storage Barn | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A007 | 園芸用ナイフ | Gardener's Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A008 | 食材かご | Food Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A009 | 子供の動物市場 | Young Animal Market | minor_improvement/minor_improvement/minor_improvement | 0/sheep1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `cost-modelled-as-requirement` |
| A010 | 板張りの小屋 | Wooden Shed | minor_improvement/minor_improvement/minor_improvement | reed1 wood2/reed1 wood2 | 0/0 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | A010.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A011 | ぬかるんだ畑 | Mud Patch | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A012 | 水飲み場 | Drinking Trough | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| A013 | 改築事業所 | Renovation Company | minor_improvement/minor_improvement/minor_improvement | wood4/wood4 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A014 | 大工の金槌 | Carpenter's Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A015 | 大工の手斧 | Carpenter's Axe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A016 | 踏み粘土 | Rammed Clay | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A017 | 開墾鋤 | Reclamation Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_animal_accommodation | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A018 | 車輪鋤 | Wheel Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A019 | 手押し鋤 | Handplow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A020 | 畝立て鋤 | Double-Turn Plow | minor_improvement/minor_improvement/minor_improvement | grain1/未記録 | 0/0 | on_play, other, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| A021 | 家族向け住宅 | Family Friendly Home | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A022 | 電報 | Telegram | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 1/1 | on_play/on_play, round_start | 未記録/2, 3, 4 | resolved | a022.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A023 | 採石事業所 | Stone Company | minor_improvement/minor_improvement/minor_improvement | clay2 reed1/clay2 reed1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A024 | 脱穀板 | Threshing Board | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A025 | 乳母車 | Bassinet | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A026 | 寝室 | Sleeping Corner | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A027 | 窯置き場 | Oven Site | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A028 | 森の学校 | Forest School | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A029 | ビールベンチ | Ale-Benches | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | a029.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A030 | パン焼き天板 | Baking Sheet | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_bake_bread, prerequisite/after_bake_bread | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A031 | 担保 | Debt Security | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A032 | かいば桶 | Manger | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A033 | 新しい土地 | Big Country | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A034 | 剪定ばさみ | Loppers | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/after_fence_build | 未記録/2, 3, 4 | resolved | a034.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A035 | 水泳教室 | Swimming Class | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | other/round_end | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A036 | ファサード彫刻 | Facades Carving | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | A036.rs; 未登録=per_card_a036 | `preliminary-says-unimplemented`, `not-in-default-registry` |
| A037 | 大枠のこぎり | Bucksaw | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/after_renovation | 未記録/2, 3, 4 | empty | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented`, `effect-hook-unresolved-in-code` |
| A038 | 羊の毛布 | Wool Blankets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A039 | 礼拝所 | Chapel | minor_improvement/minor_improvement/minor_improvement | clay2 wood3/clay2 wood3 | 3/3 | other/after_worker_space | 未記録/2, 3, 4 | resolved | a039.rs; 未登録=per_card_a039 | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-hook-differs-from-spec` |
| A040 | 陶工の中庭 | Potter's Yard | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 0/0 | on_play/after_farmyard_space_used, on_play | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A041 | キッチンスライサー | Vegetable Slicer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_upgrade_fireplace | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A042 | 森の湖畔荘 | Forest Lake Hut | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A043 | 堆肥 | Farmyard Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, round_start/after_stable_built | 未記録/2, 3, 4 | resolved | a043.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A044 | 池の小屋 | Pond Hut | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A045 | 防火用貯水池 | Fire Protection Pond | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | after_renovation, prerequisite, round_start/after_renovation | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A046 | 蹄ナイフ | Claw Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | a046.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A047 | 格子垣 | Trellises | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A048 | 削り馬 | Shaving Horse | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_wood_gain | 未記録/2, 3, 4 | resolved | a048.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A049 | 営巣地 | Nest Site | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A050 | ミルクがめ | Milk Jug | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A051 | 流し網船 | Drift-Net Boat | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A052 | 手投げ斧 | Throwing Axe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A053 | 陶器パイプ | Claypipe | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | round_end/round_end | 未記録/2, 3, 4 | resolved | a053.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A054 | 信用貸し | Credit | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite, round_end/on_play, round_end | 未記録/2, 3, 4 | resolved | a054.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A055 | 物置 | Junk Room | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 0/0 | after_improvement/after_improvement | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A056 | かご | Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | a056.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A057 | 搾乳施設 | Milking Parlor | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A058 | アスパラガスナイフ | Asparagus Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/round_end | 未記録/2, 3, 4 | resolved | a058.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A059 | じゃがいも畝立て機 | Potato Ridger | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_field_phase/after_harvest_vegetable_gain | 未記録/2, 3, 4 | resolved | a059.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A060 | 東洋かまど | Oriental Fireplace | multi_type/multi_type/multi_type | 0/未記録 | 1/1 | other/未記録 | 未記録/2, 3, 4 | resolved | a060.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| A061 | 箕 | Winnowing Fan | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | harvest_field_phase/after_harvest | 未記録/2, 3, 4 | resolved | a061.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A062 | 樽詰ビール | Beer Keg | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A063 | オランダ式風車 | Dutch Windmill | minor_improvement/minor_improvement/minor_improvement | stone2 wood2/stone2 wood2 | 2/2 | after_harvest/after_bake_bread | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | `effect-hook-differs-from-spec` |
| A064 | 大麦製粉機 | Barley Mill | minor_improvement/minor_improvement/minor_improvement | wood1/未記録 | 1/1 | harvest_field_phase, on_play/harvest_field_phase | 未記録/2, 3, 4 | resolved | a064.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| A065 | ペレット種子 | Seed Pellets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_sow, prerequisite/before_sow | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A066 | 餌皿 | Feeding Dish | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A067 | 穀物スコップ | Corn Scoop | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A068 | アスパラガスの贈り物 | Asparagus Gift | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_fence_build | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A069 | 大温室 | Large Greenhouse | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A070 | 掘り取り機 | Lifting Machine | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | a070.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A071 | 掘り返しシャベル | Clearing Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/未記録 | 未記録/2, 3, 4 | resolved | a071.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A072 | 石灰肥料 | Calcium Fertilizers | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | a072.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A073 | 農業用肥料 | Agricultural Fertilizers | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | a073.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A074 | 厩の木 | Stable Tree | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, round_start/after_stable_built, round_start | 未記録/2, 3, 4 | resolved | a074.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A075 | 木挽水車 | Lumber Mill | minor_improvement/minor_improvement/minor_improvement | stone2/stone2 | 2/2 | passive, prerequisite/when_buying | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `effect-hook-differs-from-spec` |
| A076 | わら粘土 | Cob | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | work_phase_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A077 | 背負いかご | Hod | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| A078 | カヌー | Canoe | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A079 | 園芸用くわ | Garden Hoe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow/after_sow | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A080 | 石ばさみ | Stone Tongs | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A082 | 労働証明書 | Work Certificate | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | a082.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A083 | 羊飼いの杖 | Shepherd's Crook | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A084 | 穀物飼料 | Silage | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A085 | 家政婦 | Homekeeper | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A086 | 調教師 | Animal Tamer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A087 | 修理屋 | Conservator | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A088 | 生け垣管理人 | Hedge Keeper | occupation/occupation/occupation | 0/0 | 0/0 | passive/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `effect-hook-differs-from-spec` |
| A090 | 鋤職人 | Plow Driver | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| A091 | 焼畑農家 | Shifting Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | a091.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A093 | ベッド造り | Bed Maker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_room_construction | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A095 | 釣り師 | Angler | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A096 | 受注生産職人 | Task Artisan | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, stone_accumulation_space_revealed | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A098 | 厩建築士 | Stable Architect | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A099 | 放牧人 | Fellow Grazer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | A099.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A101 | 調理器具商 | Cookery Outfitter | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A102 | 小売人 | Grocer | occupation/occupation/occupation | 0/0 | 0/0 | other/on_play, passive | 未記録/2, 3, 4 | resolved | a102.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A103 | 港の商人 | Portmonger | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A104 | 木材収穫者 | Wood Harvester | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A105 | 猫車押し | Barrow Pusher | occupation/occupation/occupation | 0/0 | 0/0 | passive/after_field_gained | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A106 | 液肥散布人 | Slurry Spreader | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A107 | 待ち構え | Catcher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A108 | キノコ探し | Mushroom Collector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A109 | 小商人 | Small Trader | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement/after_improvement | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A110 | 仕立屋 | Roughcaster | occupation/occupation/occupation | 0/0 | 0/0 | after_clay_construction/after_renovation, after_room_construction | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | `effect-hook-differs-from-spec` |
| A111 | 壁装飾人 | Wall Builder | occupation/occupation/occupation | 0/0 | 0/0 | other, round_start/after_room_construction, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A112 | 大鎌使い | Scythe Worker | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A113 | 異端教師 | Heresy Teacher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A114 | 季節労働者 | Seasonal Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A115 | 森林官 | Chief Forester | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A116 | 木こり | Wood Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | — |
| A117 | 木材調達人 | Wood Carrier | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A118 | 樹木庭師 | Treegardener | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A119 | 薪集め | Firewood Collector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | — |
| A120 | レンガ大工 | Clay Hut Builder | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, on_play, round_start/after_renovation, on_play, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A121 | レンガの刻印打ち | Clay Puncher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A122 | 鍋パン作り | Pan Baker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | `preliminary-says-unimplemented` |
| A123 | 梁打ち | Frame Builder | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A124 | 石材研磨師 | Knapper | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space/before_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A125 | 聖職者 | Priest | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | — |
| A126 | 熟練職人 | Master Workman | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space/before_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A127 | 間借り人 | Lodger | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/passive, round_end | 3, 4/3, 4 | resolved | a127.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A128 | 岸辺の建築士 | Riparian Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A129 | 放浪者 | Swagman | occupation/occupation/occupation | 0/0 | 0/0 | passive/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A131 | 工芸指南 | Craft Teacher | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_improvement | 3, 4/3, 4 | resolved | a131.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A132 | 居酒屋の店主 | Publican | occupation/occupation/occupation | 0/0 | 0/0 | other/before_sow | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A133 | ほら吹き | Braggart | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A134 | 満載畜産家 | Full Farmer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A135 | 家畜官 | Animal Reeve | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A136 | 監督官 | Drudgery Reeve | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A137 | 川辺の羊飼い | Riverine Shepherd | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A138 | もり打ち | Harpooner | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A139 | 窪地のみはり | Hollow Warden | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A140 | ショベル運搬人 | Shovel Bearer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A141 | カブ農家 | Turnip Farmer | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_end/round_end | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A142 | 紐編み | Cordmaker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A143 | 石切り | Stonecutter | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/when_buying | 3, 4/3, 4 | resolved | presets.rs; pool=verified_multiplayer_passive_cards | `effect-hook-differs-from-spec` |
| A145 | 綱作り | Ropemaker | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest/after_harvest | 未記録/3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A146 | 倉庫管理係 | Storehouse Steward | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A147 | 家畜追い | Animal Dealer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A148 | 綿羊飼い | Woolgrower | occupation/occupation/occupation | 0/0 | 0/0 | other/harvest_feeding, passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A149 | 塗装美術家 | House Artist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A150 | 舞台の裏方 | Stagehand | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A151 | 吟遊楽人 | Minstrel | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite, round_start/round_start | 4/4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A152 | 夜学生 | Night-School Student | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_end/round_end | 4/4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| A153 | 豚持ち | Pig Owner | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_animal_acquisition | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A154 | 主計官 | Paymaster | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A155 | 奇術師 | Conjurer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | — |
| A156 | 買い付け人 | Buyer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A157 | ボヘミアン | Bohemian | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A158 | 台所の芸術家 | Culinary Artist | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A160 | リュート奏者 | Lutenist | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A161 | 菜園の世話人 | Patch Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A162 | 森の監督者 | Forest Tallyman | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite/after_worker_space, passive | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| A163 | 熟練建築家 | Building Expert | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A164 | 柴刈り | Wood Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A165 | 猪飼い | Pig Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play, round_end | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A166 | 牛飼いの女 | Cattle Feeder | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | b166.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A167 | 種畜買い付け人 | Breeder Buyer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A168 | 動物訓練士 | Animal Teacher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A169 | ひよこおむつ | Diaper Service | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_animal_acquisition | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A170 | 白菜田 | Cabbage Field | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A171 | 土壌改良 | Soil Amendment | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/round_end | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A172 | わら細工 | Straw Craft | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_wood_gain | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A173 | 森の番人 | Forest Guardian | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A174 | よせ鉢 | Arrangement | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A175 | 電気配線 | Electrical Wiring | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A176 | ラジコン飛行機 | Radio Controlled Airplane | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A177 | 空飛ぶ馬 | Flying Horse | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A178 | ねじれ鋤 | Twist Plow | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A179 | 窓 | Window | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A180 | おもてなしの心 | Hospitality | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A181 | 幼児 | Toddler | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A182 | 魔女 | Witch | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A183 | おむつ | Diaper | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A184 | 柴犬 | Shiba Inu | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A185 | ねこ | Cat | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A186 | 馬 | Horse | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A187 | 干し草 | Hay | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A188 | 種 | Seed | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A189 | 虫除け | insect repellent | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A190 | チーズ | Cheese | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A191 | バター | Butter | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A192 | 生クリーム | Heavy Cream | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A193 | ソーセージ | Sausage | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A194 | 牛乳 | Milk | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A195 | おにぎり | Rice Ball | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A196 | 果物 | Fruit | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A197 | 野菜 | Vegetable | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A198 | 魚 | Fish | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A199 | 種芋 | Seed Potato | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A200 | 種なし | Seedless | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
