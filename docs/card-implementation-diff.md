# 実装×台帳 一対一差分レポート（Issue #115 / M10-DATA）

正本は GitHub Actions の `Card implementation report` が保存する Artifact `card-implementation-diff-<SHA>`。同じ SHA で次のコマンドを実行すると、`target/card-audit/` に JSON と Markdown を再生成できる。

```sh
python3 scripts/card_impl_diff.py
```

**自動突合レポート。片側が正しいと断定せず、`verified` へ昇格させない。**

公式原文・カード画像・カード全文は収録しない。台帳の `preliminary`（自動一次分類）と`unverified`（公式照合未了）は本レポートでは変更しない。差分は監査の入力であり、コードと台帳のどちらかを正しいと確定するものではない。

## 1. 数え方（構造検証と照合は別）

| 項目 | 値 |
|---|---:|
| 台帳の行数 | 840 |
| 一次台帳の行数 | 840 |
<<<<<<< HEAD
<<<<<<< HEAD
| `src/cards/*.rs` が定義するカードID | 695 |
| 同・定義の総数（人数別バリアントを含む） | 697 |
| 既定レジストリに登録されたID | 680 |
||||||| d0f4648db
| `src/cards/*.rs` が定義するカードID | 691 |
| 同・定義の総数（人数別バリアントを含む） | 693 |
| 既定レジストリに登録されたID | 676 |
=======
| `src/cards/*.rs` が定義するカードID | 708 |
| 同・定義の総数（人数別バリアントを含む） | 710 |
| 既定レジストリに登録されたID | 696 |
>>>>>>> origin/main
||||||| 61e05b44c
| `src/cards/*.rs` が定義するカードID | 708 |
| 同・定義の総数（人数別バリアントを含む） | 710 |
| 既定レジストリに登録されたID | 696 |
=======
| `src/cards/*.rs` が定義するカードID | 724 |
| 同・定義の総数（人数別バリアントを含む） | 726 |
| 既定レジストリに登録されたID | 712 |
>>>>>>> origin/main
| 一次台帳が「実装済み」と主張するID | 52 |
<<<<<<< HEAD
<<<<<<< HEAD
| 差分が1件以上あるカード | 664 |
||||||| d0f4648db
| 差分が1件以上あるカード | 660 |
=======
| 差分が1件以上あるカード | 677 |
>>>>>>> origin/main
| うち**重い差分**（下記3節） | 12 |
<<<<<<< HEAD
| 情報提供の差分だけのカード | 651 |
||||||| d0f4648db
| 情報提供の差分だけのカード | 647 |
=======
| 情報提供の差分だけのカード | 664 |
>>>>>>> origin/main
||||||| 61e05b44c
| 差分が1件以上あるカード | 677 |
| うち**重い差分**（下記3節） | 12 |
| 情報提供の差分だけのカード | 664 |
=======
| 差分が1件以上あるカード | 693 |
| うち**重い差分**（下記3節） | 13 |
| 情報提供の差分だけのカード | 679 |
>>>>>>> origin/main
| パーサ限界だけのカード（効果を判定していない） | 1 |

定義数はコードにある `CardDefinition` を数える。**配布可能でも公式照合済みでもない。**
JSONの `implemented` は対局向けの既定レジストリへの接続を示す。
`build_default_registry()` から到達できない定義は `not-in-default-registry` として別に数える。

## 2. 台帳とコードの整合性

- コードにあり台帳に無いID: 0 件
- 一次台帳が実装済みと主張してコードに無いID: 0 件
<<<<<<< HEAD
<<<<<<< HEAD
- コードにあるが一次台帳が未実装と主張するID: 643 件
- `build_default_registry()` に未接続のID: A036, A039, B149, C016, C035, C117, C132, D009, D024, D056, D114, E016, E033, E036, E096
||||||| d0f4648db
- コードにあるが一次台帳が未実装と主張するID: 639 件
- `build_default_registry()` に未接続のID: A036, A039, B149, C016, C035, C117, C132, D009, D024, D056, D114, E016, E033, E036, E096
=======
- コードにあるが一次台帳が未実装と主張するID: 656 件
||||||| 61e05b44c
- コードにあるが一次台帳が未実装と主張するID: 656 件
=======
- コードにあるが一次台帳が未実装と主張するID: 672 件
>>>>>>> origin/main
- `build_default_registry()` に未接続のID: A036, A039, B149, C035, C117, C132, D009, D024, E016, E033, E036, E096
>>>>>>> origin/main
- うち旧A/B固定回帰用のみ: B149

全登録数は人数条件を適用した実対局の配布枚数とは異なる。公式照合の状態で配布セットを分けない。

Issue #115 が名指しした高リスクカードの在処:

| ID | 状態 |
|---|---|
| A005 | コードに定義あり |
| D159 | 台帳のみ（コードに定義なし） |

一次台帳の `implementation_reference` は 34 件のまま更新されていないため、
実際に定義があるカードが「未実装」と表示される。**台帳側の追従は本PRの範囲外**であり、
本レポートは推測で `implementation_reference` を書き換えない。

## 3. 差分の内訳（重い差分と情報提供を分離）

仕様JSONのトリガー語彙（`on_use_grain_utilization` など）は `src/cards` の効果語彙より細かく、
1対1に対応しない。家族レベルの相違は**監査の材料**であって実装誤りの証明ではないため、
次の3種類に分けて数える。

- **重い差分**: 実装または台帳の不整合を具体的に示すもの
- **情報提供**: 語彙の粗さに由来する可能性があるもの（`preliminary-says-unimplemented` など）
- **パーサ限界**: 本スクリプトが式を読めず、効果について何も主張しないもの

| 差分 | 種別 | 件数 |
|---|---|---:|
| `cost-differs-from-spec` | **重い** | 7 |
| `cost-modelled-as-requirement` | 情報提供 | 2 |
<<<<<<< HEAD
<<<<<<< HEAD
| `effect-hook-differs-from-spec` | 情報提供 | 266 |
||||||| d0f4648db
| `effect-hook-differs-from-spec` | 情報提供 | 263 |
=======
| `effect-hook-differs-from-spec` | 情報提供 | 274 |
>>>>>>> origin/main
||||||| 61e05b44c
| `effect-hook-differs-from-spec` | 情報提供 | 274 |
=======
| `effect-hook-differs-from-spec` | 情報提供 | 284 |
>>>>>>> origin/main
| `effect-hook-not-modelled-in-parser` | パーサ限界 | 1 |
| `effect-hook-unresolved-in-code` | **重い** | 3 |
| `effect-wired-outside-definition` | 情報提供 | 19 |
| `kind-differs-from-audit-ledger` | **重い** | 1 |
| `kind-differs-from-preliminary-ledger` | **重い** | 1 |
| `kind-differs-from-spec` | **重い** | 1 |
| `not-in-default-registry` | 情報提供 | 12 |
| `player-count-variants` | 情報提供 | 1 |
| `points-differ-from-spec` | **重い** | 4 |
<<<<<<< HEAD
<<<<<<< HEAD
| `preliminary-says-unimplemented` | 情報提供 | 643 |
| `spec-cost-not-comparable` | 情報提供 | 16 |
||||||| d0f4648db
| `preliminary-says-unimplemented` | 情報提供 | 639 |
| `spec-cost-not-comparable` | 情報提供 | 16 |
=======
| `preliminary-says-unimplemented` | 情報提供 | 656 |
| `spec-cost-not-comparable` | 情報提供 | 18 |
>>>>>>> origin/main
||||||| 61e05b44c
| `preliminary-says-unimplemented` | 情報提供 | 656 |
| `spec-cost-not-comparable` | 情報提供 | 18 |
=======
| `preliminary-says-unimplemented` | 情報提供 | 672 |
| `spec-cost-not-comparable` | 情報提供 | 19 |
>>>>>>> origin/main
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
| C131 | 個人教師 | `effect-hook-unresolved-in-code` | c131.rs / pool=verified_band_c_cards |
| E021 | 羊皮の絨毯 | `cost-differs-from-spec` | band_e.rs / pool=verified_band_e_cards |
| E031 | 室内装飾品 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E038 | 釣竿集め | `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E052 | 小部屋 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E056 | ローマ土器 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |

各項目は `src/cards` を直接読んで確認した上で掲載している。
**修正はカード効果エンジン側（`src/`）の範囲なので本PRでは行わない。**
記録のみ行い、後続Issueの入力とする。

### 3.2 カード定義外にある実装の根拠

配線の存在を示す。カードルール全体や通常対局の動作を検証したという意味ではない。

- **A162**: Game::space_pool admits the Forest/Clay Pit gap for its owner (src/engine.rs); execute_work grants the fixed reward through the ordinary worker path (src/engine/work.rs; a162_live_tests in src/card_action_space_ops.rs)
- **B024**: next_worker_or_round consumes consecutive_bonus_remaining so the owner places again in the same work phase when one of the two consecutive placements can use a livestock market, and grant_b024_consecutive_bonus arms the bonus when the owner's work turn starts (src/engine/work.rs; src/model.rs PublicState::consecutive_bonus_remaining; src/cards/band_b_tests.rs b024_lasso_tests)
- **B029**: commit_worker_placement records the 授業 (Lessons) half and the cooking-conversion sites record the pot-improvement half (src/engine.rs commit_worker_placement; src/engine/anytime.rs CookAnimal/ConvertCrop; src/engine/baking.rs bake_allocated; src/engine/animals.rs place_animals; src/field_sow_occ_ops.rs pay_animal_play_cost; src/special_rule_cards_ops.rs award; src/cards/per_card/b029.rs)
- **C053**: d_round_and_cooking_ops::apply_gypsy_crock_bonus fires from the anytime cook/crop conversions, market-cook accommodation, animal play-cost cooking and cooking-improvement baking (src/engine/anytime.rs; src/engine/animals.rs; src/field_sow_occ_ops.rs; src/engine/baking.rs), and harvest feeding settles one cooked batch through gypsy_crock_bonus_food (src/harvest.rs; tests/c053_gypsy_crock.rs)
- **C070**: play_from_hand_in_round registers the vegetable-only card field (src/card_zones.rs); each vegetable that field yields in a field phase may be turned into 4 food via FeedingPlan::c070_cook (src/harvest.rs; src/cards/band_c_tests.rs)
- **D024**: next_worker_or_round consumes simultaneous_placement_stage so the owner places the 4th person immediately after the 3rd with no interleaved turn, grant_d024_simultaneous_offer arms the offer at the 3rd-person turn when the owner has exactly 4 family members, and d024_second_placement_space re-opens the 3rd person's space for the 4th (src/engine/work.rs; src/card_special_ops.rs CardSpecialOpsState::simultaneous_placement_stage; src/cards/per_card/d024.rs d024_simultaneous_pair tests)
- **D048**: d_round_and_cooking_ops::resolve_civic_facade_round_start compares the owner's private hand before round-start effects in card_events::dispatch_start_round_with_accumulations; civic_facade_can_play enforces the minimum of three rooms through cards::play_cost::prerequisites_met_in_context (src/d_round_and_cooking_ops.rs; src/cards/per_card/d048.rs)
- **D056**: d_round_and_cooking_ops::apply_slaughterhouse_bonus fires from the kitchen, oven and hearth cook actions (src/d_round_and_cooking_ops.rs; tests/d056_slaughterhouse.rs; ledger status `tested`)
- **D075**: play_from_hand_in_round registers one card field with two wood-only planting slots (src/card_zones.rs); ordinary sowing and field-phase harvest consume and yield wood through this field (src/engine.rs; src/harvest.rs; src/cards/band_d_tests.rs d075_normal_sow_and_harvest). 未確認・別修正: 得点で1畑と数える処理、C112と木材・小麦を混ぜる播種、特殊柵と併用する播種、通常対局の保存と独立再演。カードの完成を示さない。
- **D116**: card action space registration, placement, fee payment, and effect execution are wired via PublicState::card_action_spaces and Detail::UseCardActionSpace (src/card_action_space.rs; src/engine/work.rs)
- **E068**: play_from_hand_in_round registers the wood-only card field (src/card_zones.rs); wood sowing reaches it through wood_sow_cells (src/engine.rs), and the field phase grants 1 vegetable only when the last wood is harvested from this card (src/harvest.rs; src/cards/per_card/e068.rs)
- **E072**: play_from_hand_in_round registers the standard card field (src/card_zones.rs); the field phase awards one food only when that field yields a crop (src/harvest.rs; src/cards/band_e_tests.rs)
- **E073**: the owner's single-field full harvest rides FeedingPlan::e073_full_harvest_field, validated in harvest_fields_with_plan and applied by the field-phase yield loop in harvest_fields_for_plans, which takes ALL standing crops from the one chosen planted field while every other field keeps the normal single-crop harvest (src/harvest.rs; src/cards/per_card/e073.rs e073_* tests)
- **E092**: Game::can_grow_on_room_space admits the room-less growth through field_doctor_allows, and execute_growth_checked_worker spends the once-per-game use in card_uses_game (src/engine.rs; e092_surround_growth_and_replay in src/cards/per_card/e092.rs)
- **E093**: Game::grant_e093_extra_person adds one round-only person to the owner's work quota when the farmyard has no unused space and a person remains in the supply, and records the ReturnToSupply grant in PublicState::temporary_workers; Game::start_round rebuilds the quota from Player::family and clears that ledger, which is the printed return to the supply (src/engine/work.rs; src/model.rs start_round; e093_extra_person_acts_then_returns_to_the_supply in src/cards/per_card/e093.rs)
- **E112**: the owner's per-field grain retention choices ride FeedingPlan::e112_leave_crop_fields, validated in harvest_fields_with_plan and applied by the field-phase yield loop in harvest_fields_for_plans, which keeps the grain token on each selected standing grain field and grants 1 grain from the general supply instead (src/harvest.rs; src/cards/band_e_tests.rs)
- **E133**: run_harvest_from_stage applies each owner's BreedingPlan and then calls per_card_generated::e133::award_breeding_phase_bonus, which adds the printed tier to Player::bonus_points (src/harvest.rs; e133_* tests in src/cards/per_card/E133.rs)
- **E156**: dispatch_play_with_accumulations_and_space fires the minor/multi-type printed-cost event (and the A027/C095 on-play major build) after the play, the clay-construction dispatcher reports in-scan free builds, and the shared buy sites call trigger_claypit_owner_improvement (scanning OTHER seats' played cards for E156) (src/card_events/dispatch/play.rs; src/card_events/dispatch/construction.rs dispatch_clay_construction_phases; src/card_events/dispatch.rs trigger_claypit_owner_improvement / trigger_claypit_owner_for_new_improvements; src/engine/work.rs buy sites; src/engine/improvements.rs granted buys; src/engine/site_manager.rs D095; src/engine/anytime.rs E027; src/model/pending_resume.rs B027/MajorOrMinor; src/model/pending_resume/post_work.rs clay-construction resume; e156_* tests in src/cards/per_card/e156.rs)
- **E161**: card action space registration, placement, fee payment, and effect execution are wired via PublicState::card_action_spaces and Detail::UseCardActionSpace (src/card_action_space.rs; src/engine/work.rs)

## 4. カード別の一対一差分（全件）

費用は `資源+数量` の連結。`未記録` は仕様JSONまたは台帳に値が無い、
`未解析` はコードから機械的に読めなかったことを示す。
`effects_state` の `empty` はコードが `vec![]` を積んでいる、`unresolved` は
本スクリプトが式を読めていないことを示す。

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
| A060 | 東洋かまど | Oriental Fireplace | multi_type/multi_type/multi_type | 0/未記録 | 1/1 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | a060.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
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
| A159 | 海の指物師 | Joiner of the Sea | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | a159.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A160 | リュート奏者 | Lutenist | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A161 | 菜園の世話人 | Patch Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A162 | 森の監督者 | Forest Tallyman | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite/after_worker_space, passive | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| A163 | 熟練建築家 | Building Expert | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A164 | 柴刈り | Wood Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A165 | 猪飼い | Pig Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play, round_end | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A166 | 草干し | Haydryer | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, prerequisite/harvest_start | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A167 | 種畜買い付け人 | Breeder Buyer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A168 | 動物訓練士 | Animal Teacher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B001 | 裕福な生活 | Upscale Lifestyle | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B002 | 小牧場 | Mini Pasture | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B003 | 密造酒 | Moonshine | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B004 | 薪の山 | Wood Pile | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B005 | 経験の蓄積 | Store of Experience | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B006 | 採石場見学 | Excursion to the Quarry | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B007 | 賃金 | Wage | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B008 | 露店 | Market Stall | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B009 | むち | Beating Rod | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B010 | 移動住宅 | Caravan | minor_improvement/minor_improvement/minor_improvement | food3 wood3/food3 wood3 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | — |
| B011 | 畝 | Feedyard | minor_improvement/minor_improvement/minor_improvement | clay1 grain1/clay1 grain1 | 1/1 | other/on_play | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B012 | 家畜収容所 | Stockyard | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/stone1 wood1 | 1/1 | other/on_play | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B013 | 家具職人小屋 | Carpenter's Parlor | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/stone1 wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B014 | 鷹の塔 | Hawktower | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | B014.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B015 | 工作台 | Carpenter's Bench | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | B015.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B016 | 解体ハンマー | Mining Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_renovation, on_play/after_renovation, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| B017 | 森林鋤 | Forest Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B018 | 草地鍬 | Grassland Harrow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | b018.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B019 | 突き鋤 | Moldboard Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | — |
| B020 | 鎖状農具 | Chain Float | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B021 | 干し草小屋 | Hayloft Barn | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | on_play, prerequisite/after_good_gain, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `effect-hook-differs-from-spec` |
| B024 | 投げ縄 | Lasso | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | （なし）/your_turn_in_work_phase | 未記録/2, 3, 4 | empty | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| B025 | パン焼き棒 | Bread Paddle | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_occupation, on_play/after_occupation, on_play | 未記録/2, 3, 4 | resolved | b025.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B026 | 耕地の垣根 | Agrarian Fences | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | b026.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B027 | 工具箱 | Toolbox | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_own_turn | 未記録/2, 3, 4 | resolved | b027.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B028 | 林学教育 | Forestry Studies | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | b028.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B029 | 料理教室 | Cookery Lesson | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | （なし）/on_use_lesson_and_major_improvement | 未記録/2, 3, 4 | empty | b029.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| B030 | 棒杭柵 | Wood Palisades | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | end_scoring, passive/passive | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B031 | 製陶所の敷地 | Pottery Yard | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | B031.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B032 | 煮沸釜 | Kettle | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | other, prerequisite/passive | 未記録/2, 3, 4 | resolved | b032.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B033 | 暖炉 | Mantlepiece | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | -3/-3 | on_play, passive, prerequisite/on_play, passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B034 | 特別な餌 | Special Food | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive, prerequisite/after_animal_accommodation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B035 | 装蹄刀 | Hook Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/after_animal_acquisition | （なし）/2, 3, 4 | resolved | b035.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B036 | ガラスビン | Bottles | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 4/4 | other/（なし） | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| B037 | 大農場の称号 | Grange | minor_improvement/minor_improvement/minor_improvement | 0/0 | 3/3 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B038 | 建設予定地 | Future Building Site | minor_improvement/minor_improvement/minor_improvement | 0/0 | 3/3 | passive/end_scoring, passive | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B039 | 機織り機 | Loom | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | end_scoring, harvest_field_phase, prerequisite/end_scoring, harvest_field_phase | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B040 | 醸造所の池 | Brewery Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | -1/-1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B041 | ハウベルグ | Hauberg | minor_improvement/minor_improvement/minor_improvement | food3/food3 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B042 | 森の宿屋 | Forest Inn | minor_improvement/minor_improvement/minor_improvement | clay1 reed1/clay1 reed1 | 0/0 | other, prerequisite/after_worker_space, passive | 未記録/2, 3, 4 | resolved | b042.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B043 | 料理店 | Chophouse | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | after_worker_space, on_play, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | B043.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| B044 | ひな小屋 | Chick Stable | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | B044.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| B045 | イチゴ花壇 | Strawberry Patch | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 2/2 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `effect-hook-differs-from-spec` |
| B046 | 会館 | Club House | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | b046.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| B047 | ニシン鍋 | Herring Pot | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B048 | 森の石 | Forest Stone | minor_improvement/minor_improvement/minor_improvement | stone1/未記録 | 0/1 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `spec-cost-not-comparable`, `points-differ-from-spec` |
| B049 | 天秤 | Scales | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_placement, prerequisite/after_improvement, after_occupation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B050 | 撹乳器 | Butter Churn | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B051 | 採掘シャベル | Digging Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B052 | 成育農場 | Growing Farm | minor_improvement/minor_improvement/minor_improvement | clay2 reed1/clay2 reed1 | 2/2 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B053 | 彫刻学科 | Sculpture Course | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | other/round_end | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B054 | 肥料運搬車 | Tumbrel | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow, on_play/after_sow, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B055 | 整備保証 | Maintenance Premium | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/0 | 0/0 | after_renovation, after_worker_space, on_play/after_renovation, after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `preliminary-says-unimplemented`, `cost-differs-from-spec` |
| B056 | 小川 | Brook | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B057 | 食器洗い場 | Scullery | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B058 | 雑草掻き | Crack Weeder | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B059 | 食料箱 | Food Chest | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B060 | 仕込み水 | Brewing Water | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B061 | 三圃式農業 | Three-Field Rotation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B062 | フォーク型くわ | Pitchfork | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B063 | 味見 | Tasting | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | before_pay_occupation_cost/before_pay_occupation_cost | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B064 | 水車の輪 | Mill Wheel | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | `preliminary-says-unimplemented` |
| B065 | 小麦貯蔵庫 | Grain Depot | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | b065.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| B066 | 荷車 | Sack Cart | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B067 | 手押し台車 | Hand Truck | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | before_bake_bread/before_bake_bread | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B068 | マメ畑 | Beanfield | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B069 | 陶工市 | Potters Market | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | other, round_start/passive, round_start | 未記録/2, 3, 4 | resolved | B069.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B070 | 新規購入 | New Purchase | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | round_start/harvest_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B071 | 収穫小屋 | Harvest House | minor_improvement/minor_improvement/minor_improvement | clay1 reed1 wood1/clay1 reed1 wood1 | 2/2 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B072 | 農業愛 | Love for Agriculture | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | （なし）/on_play | 未記録/2, 3, 4 | empty | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-unresolved-in-code` |
| B073 | 贈り物かご | Gift Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B074 | 深い森 | Thick Forest | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | b074.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B075 | 木工作業場 | Wood Workshop | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | passive, prerequisite/before_play_improvement | 未記録/2, 3, 4 | resolved | b075.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B076 | 天井 | Ceilings | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_renovation, on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | b076.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B077 | 粘土層の窪地 | Loam Pit | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| B078 | 葦の群生帯 | Reed Belt | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | B078.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B079 | 荷揚げかご | Corf | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | after_worker_space/on_any_player_take_accumulation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B080 | 硬磁器 | Hard Porcelain | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B081 | 手引き車 | Handcart | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | work_phase_start/round_start | 未記録/2, 3, 4 | resolved | b081.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B082 | 資産価値 | Value Assets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest/harvest_end | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B083 | 泥溜り | Muddy Puddles | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | other/on_play | 未記録/2, 3, 4 | resolved | b083.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B084 | どんぐりいっぱいのカゴ | Acorns Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | b084.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B086 | トリュフ探し | Truffle Searcher | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B089 | 馬手 | Groom | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B090 | 組合の鋤手 | Cooperative Plower | occupation/occupation/occupation | 0/0 | 0/0 | other/on_use_farmland | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B091 | 鋤手助手 | Assistant Tiller | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | b091.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B092 | 靴下編み | Little Stick Knitter | occupation/occupation/occupation | 0/0 | 0/0 | passive/on_action_space_use | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B094 | 家畜警護 | Stock Protector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, before_worker_space/after_worker_space, before_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B095 | レンガ積み職人 | Master Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B096 | 養樹園の指物師 | Tree Farm Joiner | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play, round_start | 未記録/2, 3, 4 | resolved | b096.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B097 | 学者 | Scholar | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B098 | 有機農業者 | Organic Farmer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| B099 | 家庭教師 | Tutor | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| B100 | 散らかし屋 | Clutterer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented` |
| B101 | 建具大工 | Furniture Carpenter | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_start | 未記録/2, 3, 4 | resolved | b101.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B102 | 女性顧問 | Consultant | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | `player-count-variants` |
| B103 | 畑の取引人 | Field Merchant | occupation/occupation/occupation | 0/0 | 0/0 | on_play/after_improvement_declined, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B104 | 夢羊病者 | Sheep Walker | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B105 | 箱造り | Case Builder | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B106 | 清廉潔白な人 | Moral Crusader | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B107 | 召使 | Manservant | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | — |
| B108 | かまど焚き | Oven Firing Boy | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/on_action_space_use | 未記録/2, 3, 4 | resolved | b108.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B109 | 紙すき | Paper Maker | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation/on_play_occupation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B110 | 路面舗装工 | Pavior | occupation/occupation/occupation | 0/0 | 0/0 | round_start/setup_phase_end | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B111 | 純朴な人 | Rustic | occupation/occupation/occupation | 0/0 | 0/0 | build_room/build_room | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B112 | サイロ番 | Silokeeper | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/on_action_space_use | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B113 | 苗床の管理人 | Patch Caregiver | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B114 | 子なし | Childless | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| B115 | 板金工の親方 | Tinsmith Master | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive, sow | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B116 | 岸辺の林業者 | Shoreforester | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, reed_bed_cumulative_space_receives_reed | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B117 | 情報屋 | Informant | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/end_work_phase, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B118 | 小作人 | Small-scale Farmer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B119 | 杣人 | Lumberjack | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | b119.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B120 | 掃除屋 | Sweep | occupation/occupation/occupation | 0/0 | 0/0 | passive/on_action_space_use | 未記録/2, 3, 4 | resolved | b120.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B121 | 地質学者 | Geologist | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/after_worker_space | 未記録/2, 3, 4 | unresolved | presets.rs; pool=verified_minor_worker_cards | `effect-hook-not-modelled-in-parser` |
| B122 | 鉱物学者 | Mineralogist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B123 | 屋根付け | Roof Ballaster | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B124 | 整地人 | Trimmer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B125 | 借地農夫 | Estate Worker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B126 | 大工 | Carpenter | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B127 | 女たらし | Seducer | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B129 | 隣り合わせた人 | Seatmate | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B130 | 汎農 | Full Peasant | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | b130.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B132 | 地主 | Estate Master | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B133 | 村の農婦 | Village Peasant | occupation/occupation/occupation | 0/0 | 0/0 | other/end_scoring | 未記録/3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B134 | 名家録の編纂者 | Housebook Master | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, prerequisite/after_renovation | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B135 | 栄養士 | Nutrition Expert | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_start/round_start | 3, 4/3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B136 | 執事 | House Steward | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B138 | 森の守護者 | Forest Guardian | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/before_worker_space, on_play | 3, 4/3, 4 | resolved | b138.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B139 | 森林科学者 | Forest Scientist | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/round_end | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B141 | 畑の世話人 | Field Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play, passive | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B142 | 八百屋 | Greengrocer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | — |
| B143 | 粘土守 | Clay Warden | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B144 | 坑夫 | Collier | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B145 | 柴結び | Brushwood Collector | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/after_event | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B146 | イリュージョニスト | Illusionist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B147 | 緑衣の狩人 | Huntsman | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | b147.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B148 | ペット仲買人 | Pet Broker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B149 | 屋外飼育人 | Open Air Farmer | occupation/occupation/occupation | 0/0 | 0/0 | passive/on_play | 未記録/4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-hook-differs-from-spec` |
| B150 | 大規模農家 | Large-Scale Farmer | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/after_worker_space | 4/4 | resolved | b150.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B151 | 小百姓 | Little Peasant | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive, prerequisite/on_play, passive | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B153 | 寮長 | Housemaster | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, prerequisite/end_scoring | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B154 | 羊持ち | Sheep Keeper | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_animal_acquisition | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B155 | Art Teacher(美術教師) | Art Teacher | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play, pay_occupation_cost | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B156 | 倉庫番 | Storehouse Keeper | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B157 | 塩作り | Salter | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite, round_start/passive | 4/4 | resolved | b157.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B158 | 森林地区管理 | District Manager | occupation/occupation/occupation | 0/0 | 0/0 | end_work_phase, prerequisite/end_work_phase | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B159 | 農家の大将 | Lieutenant General | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/other_player_action | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B160 | 飲み屋の亭主 | Pub Owner | occupation/occupation/occupation | 0/0 | 0/0 | end_work_phase, on_play, prerequisite/end_work_phase, on_play | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B161 | 軟弱者 | Weakling | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/your_turn_in_work_phase | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B162 | 伐採人 | Forest Clearer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/store_from_cumulative_space | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B163 | 牧師 | Pastor | occupation/occupation/occupation | 0/0 | 0/0 | on_play/passive | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B164 | 羊使い | Sheep Whisperer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B165 | 獲物調達人 | Game Provider | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/before_harvest | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B166 | 牛飼いの女 | Cattle Feeder | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | b166.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B167 | 厩舎長 | Stable Sergeant | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B168 | 牧畜の達人 | Pasture Master | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation/renovate | 未記録/4 | resolved | b168.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C001 | オーバーホール | Overhaul | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C002 | 厩 | Stable | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| C003 | 馬車旅行 | Carriage Trip | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C004 | 筆記板 | Writing Boards | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C005 | 改修 | Remodeling | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C006 | 石取り作業 | Stone Clearing | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C007 | 刈り鋏 | Blade Shears | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C008 | 植物性肥料 | Plant Fertilizer | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C009 | 自動水受け皿 | Automatic Water Trough | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C010 | 二段ベッド | Bunk Beds | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | c010.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C011 | 動物園 | Wildlife Reserve | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C012 | Cattle Farm | Cattle Farm | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C013 | 木製スライドハンマー | Wood Slide Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| C014 | わら葺き屋根 | Straw-Thatched Roof | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C016 | 畑の柵 | Field Fences | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | passive/on_play | 未記録/2, 3, 4 | resolved | c016.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C017 | 新しい畑 | Newly-Plowed Field | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C018 | 回転鋤 | Roll-Over Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C019 | 耕運鋤 | Swing Plow | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | — |
| C020 | もぐら鋤 | Mole Plow | minor_improvement/minor_improvement/minor_improvement | food1 wood3/food1 wood3 | 0/0 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C024 | 小麦畑のベッド | Bed in the Grain Field | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/harvest_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C026 | 脱穀棒 | Flail | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C029 | ビアテーブル | Beer Table | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C030 | 木骨の屋敷 | Half-Timbered House | minor_improvement/minor_improvement/minor_improvement | clay1 reed1 stone2 wood1/clay1 reed1 stone2 wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C031 | 書斎 | Writing Chamber | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C033 | 緑化計画 | Greening Plan | minor_improvement/minor_improvement/minor_improvement | food3/food3 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C034 | ナピアグラス培養機 | Elephantgrass Plant | minor_improvement/minor_improvement/minor_improvement | clay2 stone1/clay2 stone1 | 0/0 | harvest_feeding, prerequisite/after_harvest | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C035 | ランタンの家 | Lantern House | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 7/7 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| C036 | 粘土地帯 | Clay Deposit | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C038 | キリスト教 | Christianity | minor_improvement/minor_improvement/minor_improvement | 0/0 | 2/2 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C039 | アトリエボート | Studio Boat | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C040 | ズタ袋 | Canvas Sack | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| C041 | 農産店 | Farm Store | minor_improvement/minor_improvement/minor_improvement | clay2 wood2/clay2 wood2 | 0/0 | other/after_harvest_feeding | 未記録/2, 3, 4 | resolved | c041.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C043 | 農舎 | Farm Building | minor_improvement/minor_improvement/minor_improvement | clay1 reed1/clay1 reed1 | 1/1 | other, round_start/major_improvement_built | 未記録/2, 3, 4 | resolved | c043.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C044 | 鶏小屋 | Chicken Coop | minor_improvement/minor_improvement/minor_improvement | reed1/未記録 | 1/1 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| C045 | シチュー | Stew | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | c045.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C047 | 園芸用熊手 | Garden Claw | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C050 | 厩の庭 | Stable Yard | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, other, prerequisite/on_play, passive | 未記録/2, 3, 4 | resolved | c050.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C052 | 猟師の帽子 | Huntsman's Hat | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C053 | 三つ足やかん | Gypsy's Crock | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 1/1 | （なし）/after_cooking_conversion | 未記録/2, 3, 4 | empty | C053.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| C055 | アトリエ | Studio | minor_improvement/minor_improvement/minor_improvement | clay1 reed1/clay1 reed1 | 1/1 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C056 | 給餌柵 | Feed Fence | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, passive/after_stable_built, passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C057 | 生野菜 | Crudite | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | c057.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C058 | 木彫 | Woodcraft | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C059 | シュナップス蒸留所 | Schnapps Distillery | minor_improvement/minor_improvement/minor_improvement | stone2 vegetable1/stone2 vegetable1 | 2/2 | end_scoring, harvest_feeding/end_scoring, harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C060 | 陶工の小窯 | Small Potter's Oven | minor_improvement/minor_improvement/minor_improvement | clay2/未記録 | 5/5 | on_play, prerequisite/before_bake_bread, on_play | 未記録/2, 3, 4 | resolved | c060.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| C061 | ビールジョッキ | Beer Stein | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_bake_bread/after_bake_bread | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C063 | クラフトビール醸造所 | Craft Brewery | minor_improvement/minor_improvement/minor_improvement | clay1 wood2/clay1 wood2 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C064 | 穀物蒸留酒製造所 | Corn Schnapps Distillery | minor_improvement/minor_improvement/minor_improvement | clay2 wood1/clay2 wood1 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| C066 | 永遠のライ麦畑 | Eternal Rye Cultivation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest, prerequisite/after_harvest | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C067 | ミネラルフィーダー | Mineral Feeder | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C068 | 書棚 | Bookcase | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_occupation, prerequisite/after_occupation | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C069 | 区画整理 | Land Consolidation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | c069.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C070 | レタス畑 | Lettuce Patch | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | prerequisite/harvest_field_phase, passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| C072 | 収穫祭計画 | Harvest Festival Planning | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C073 | 海藻肥料 | Seaweed Fertilizer | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | after_sow/after_sow | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C074 | 私有林 | Private Forest | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, prerequisite, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C075 | 薪 | Firewood | minor_improvement/minor_improvement/minor_improvement | 0/food2 | 0/0 | other, round_start/未記録 | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `preliminary-says-unimplemented`, `cost-differs-from-spec` |
| C076 | 木材荷車 | Wood Cart | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C077 | 粘土補給 | Clay Supply | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C078 | ヒキガエル | Reed-Hatted Toad | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C079 | 石車 | Stone Cart | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C081 | 資源拠点 | Material Hub | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 0/0 | other, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C082 | よろず屋 | Hardware Store | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C083 | 若牛 | Early Cattle | minor_improvement/minor_improvement/minor_improvement | 0/0 | -3/-3 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C084 | ライ麦飼料 | Perennial Rye | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C086 | 家畜の餌係 | Livestock Feeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C087 | 左官屋 | Mason | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/2, 3, 4 | resolved | c087.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C088 | 見習い大工 | Carpenter's Apprentice | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C090 | 畑番 | Field Watchman | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C091 | 耕作の英雄 | Plow Hero | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C093 | 内地管理者 | Inner Districts Director | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C094 | 厩掃除人 | Stable Cleaner | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C095 | カゴ編み | Basket Weaver | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C098 | サイコロ彫り | Cube Cutter | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C100 | 使用人頭 | Butler | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring, on_play | 未記録/2, 3, 4 | resolved | c100.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C101 | 屋台の所有者 | Stall Holder | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | c101.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C102 | 森林保護者 | Tree Guard | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C103 | 青果商 | Green Grocer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented` |
| C105 | かご運び | Basket Carrier | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start/harvest_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C106 | じゃがいも収穫者 | Potato Harvester | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C108 | 居候 | Layabout | occupation/occupation/occupation | 0/0 | 0/0 | other/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C109 | シュナップス蒸留者 | Schnapps Distiller | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C111 | 小動物飼育員 | Small Animal Breeder | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C112 | 脱穀者 | Thresher | occupation/occupation/occupation | 0/0 | 0/0 | passive/before_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C113 | 冬場の管理人 | Winter Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest, on_play/after_harvest, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C114 | 土壌科学者 | Soil Scientist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C115 | 種まき人 | Sower | occupation/occupation/occupation | 0/0 | 0/0 | other/after_improvement | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec` |
| C116 | 調度品職人 | Furniture Maker | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation, on_play/after_occupation, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C117 | 補助作業員 | Legworker | minor_improvement/occupation/occupation | 0/0 | 0/0 | passive/after_worker_space | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `kind-differs-from-audit-ledger`, `kind-differs-from-preliminary-ledger`, `kind-differs-from-spec`, `effect-hook-differs-from-spec` |
| C118 | 木材集め | Wood Collector | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C120 | 農作業従事者 | Agricultural Labourer | occupation/occupation/occupation | food1/0 | 0/0 | after_worker_space, on_play/on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| C121 | 陶土こね | Clay Kneader | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C122 | レンガ貼り | Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | passive/when_buying | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C123 | フリーメイソン | Freemason | occupation/occupation/occupation | 0/0 | 0/0 | work_phase_start/round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C124 | 石材輸入業者 | Stone Importer | occupation/occupation/occupation | 0/0 | 0/0 | other/harvest_breeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C125 | 夜間労働者 | Nightworker | occupation/occupation/occupation | 0/0 | 0/0 | passive/round_start | 未記録/2, 3, 4 | resolved | c125.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C126 | 発掘者 | Excavator | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C127 | 愛人 | Lover | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C128 | 木の家増築士 | Wooden Hut Extender | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/未記録 | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C129 | 二人目の配偶者 | Second Spouse | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/passive | 3, 4/3, 4 | resolved | presets.rs; pool=verified_multiplayer_passive_cards | `preliminary-says-unimplemented` |
| C130 | 郊外指導者 | Outskirts Director | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/未記録 | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C131 | 個人教師 | Private Teacher | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite/after_worker_space | 3, 4/3, 4 | resolved | c131.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-unresolved-in-code` |
| C132 | こけら葺き職人 | Timber Shingle Maker | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, passive/end_scoring, passive | 未記録/3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| C133 | 兵士 | Soldier | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, prerequisite/end_scoring | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C135 | 村長 | Constable | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C136 | 牧場長 | Ranch Provost | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C139 | 籠造りの妻 | Basketmaker's Wife | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding, on_play, prerequisite/on_play, passive | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C140 | 包装の達人 | Packaging Artist | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play, replace_action | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C141 | 羊の世話人 | Sheep Provider | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C142 | てき屋 | Market Crier | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C143 | 石買い付け人 | Stone Buyer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play, passive | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C144 | 葦屋根の改装業者 | Reed Roof Renovator | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, on_play, prerequisite/after_renovation, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C145 | 森林評論家 | Forest Reviewer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C147 | 牛の飼育士 | Cowherd | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C148 | 泥だらけの入居者 | Mud Wallower | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, other/after_worker_space, card_clay_reaches | 未記録/4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec` |
| C149 | 資材再生業者 | Resource Recycler | occupation/occupation/occupation | 0/0 | 0/0 | other/after_renovation | 未記録/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C151 | 種まきの指導者 | Sowing Director | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C152 | 人形使い | Puppeteer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | c152.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C153 | 原型製作者 | Pattern Maker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_renovation | 未記録/4 | resolved | c153.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C156 | 装蹄師 | Hoof Caregiver | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/未記録 | 4/4 | resolved | c156.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C158 | 森林活動家 | Forest Campaigner | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space, prerequisite/before_worker_space | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C160 | 先行騎手 | Outrider | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/before_worker_space | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C161 | 芋掘り | Potato Digger | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C163 | 素材運び | Material Deliveryman | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | c163.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C164 | 黒羊飼い | German Heath Keeper | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C165 | 獲物捕り | Game Catcher | occupation/occupation/occupation | 0/0 | 0/0 | on_play/未記録 | 未記録/4 | resolved | c165.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C166 | 牛使い | Cattle Whisperer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C167 | 家畜買い取り人 | Cattle Buyer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D001 | ジグザグ鍬 | Zigzag Harrow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D002 | 住居計画 | Dwelling Plan | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D003 | あぜの溝 | Furrows | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D004 | 横挽きの木材 | Cross-Cut Wood | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| D005 | 畑の粘土 | Field Clay | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D006 | 珪化木 | Petrified Wood | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D007 | 三つ又の矛 | Trident | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D008 | シダの胞子 | Fern Seeds | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D009 | 獲物の交換 | Game Trade | minor_improvement/minor_improvement/minor_improvement | 0/sheep2 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | d009.rs; 未登録=per_card_d009 | `preliminary-says-unimplemented`, `not-in-default-registry`, `cost-modelled-as-requirement` |
| D010 | コウノトリの巣 | Stork's Nest | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | d010.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D011 | 芝生用肥料 | Lawn Fertilzer | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented` |
| D012 | 搾乳所 | Milking Place | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 1/1 | harvest_feeding/harvest_feeding, passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D013 | こて | Trowel | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/未記録 | 未記録/2, 3, 4 | resolved | d013.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D014 | ハンマー破砕機 | Hammer Crusher | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/未記録 | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D015 | レンガの柱 | Clay Supports | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | passive/when_buying | 未記録/2, 3, 4 | resolved | d015.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D016 | 木製ホエイ桶 | Wooden Whey Bucket | minor_improvement/minor_improvement/minor_improvement | food1 wood1/food1 wood1 | 0/0 | passive/before_worker_space | 未記録/2, 3, 4 | resolved | D016.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D017 | ドリル鍬 | Drill Harrow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/before_sow | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D018 | 蒸気鋤 | Steam Plow | minor_improvement/minor_improvement/minor_improvement | food1 wood1/food1 wood1 | 1/1 | other/未記録 | 未記録/2, 3, 4 | resolved | d018.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D019 | 粉砕鋤 | Pulverizer Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D020 | 折り返し鋤 | Turnwrest Plow | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D021 | 男児希望 | Recruitment | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | passive, prerequisite/after_improvement_declined | 未記録/2, 3, 4 | resolved | d021.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D023 | 開拓者の魂 | Pioneering Spirit | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | （なし）/未記録 | 未記録/2, 3, 4 | empty | d023.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D024 | 兄弟愛 | Brotherly Love | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | （なし）/your_turn_in_work_phase | 未記録/2, 3, 4 | empty | d024.rs; 未登録=per_card_d024 | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-wired-outside-definition` |
| D025 | 魔女の踊り場 | Witch's Dance Floor | multi_type/multi_type/multi_type | 0/0 | 0/未記録 | （なし）/未記録 | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `spec-points-pending-official-source` |
| D026 | 大工の敷地 | Carpenter's Yard | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | `preliminary-says-unimplemented` |
| D027 | 再教育 | Retraining | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | d027.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D028 | 書き机 | Writing Desk | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | d028.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D029 | 畜糞用くまで | Muck Rake | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D030 | 職人地区 | Artisan District | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D031 | 貯蔵部屋 | Storeroom | minor_improvement/minor_improvement/minor_improvement | stone2 wood1/stone2 wood1 | 1/1 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | d031.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D032 | 木のくまで | Wood Rake | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D033 | 避暑地の別荘 | Summer House | minor_improvement/minor_improvement/minor_improvement | stone1 wood3/stone1 wood3 | 0/0 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D034 | 豪華な宿泊所 | Luxurious Hostel | minor_improvement/minor_improvement/minor_improvement | clay2 wood1/clay2 wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D035 | 飼料部屋 | Fodder Chamber | minor_improvement/minor_improvement/minor_improvement | grain3 stone3/grain3 stone3 | 2/2 | end_scoring, prerequisite/end_scoring | （なし）/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D036 | 品種登録 | Breed Registry | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | end_scoring, prerequisite/end_scoring, passive | 未記録/2, 3, 4 | resolved | D036.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D037 | 彫像 | Sculpture | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 2/2 | prerequisite/（なし） | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D038 | 搾乳台 | Milking Stool | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring, harvest_field_phase, prerequisite/end_scoring, harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D039 | トリュフスライサー | Truffle Slicer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | d039.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D040 | 汚水溜め | Cesspit | minor_improvement/minor_improvement/minor_improvement | 0/0 | -1/-1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D041 | 馬力船 | Horse-Drawn Boat | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D042 | 教育手当 | Education Bonus | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | after_occupation, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D043 | ウサギ小屋 | Hutch | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D044 | 森の井戸 | Forest Well | minor_improvement/minor_improvement/minor_improvement | food1 stone1/food1 stone1 | 1/1 | on_play, prerequisite, round_start/未記録 | 未記録/2, 3, 4 | resolved | d044.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D045 | 羊の井戸 | Sheep Well | minor_improvement/minor_improvement/minor_improvement | stone2/stone2 | 2/2 | on_play, round_start/未記録 | 未記録/2, 3, 4 | resolved | d045.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D046 | ペレット圧縮機 | Pellet Press | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | other, prerequisite, round_start/passive, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D047 | 教会墓地 | Churchyard | minor_improvement/minor_improvement/minor_improvement | reed1 stone1/reed1 stone1 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D048 | 市民のはりぼて | Civic Facade | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | （なし）/round_start | 未記録/2, 3, 4 | empty | d048.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| D049 | 本棚 | Bookshelf | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | passive, prerequisite/before_play_occupation | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D050 | 対外援助 | Foreign Aid | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, passive, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | d050.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D052 | 麺棒 | Rolling Pin | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | prerequisite, round_end/round_end | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D054 | マスの池 | Trout Pool | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| D055 | 新しい市場 | New Market | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D056 | 屠畜場 | Fatstock Stretcher | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/after_cooking_conversion | 未記録/2, 3, 4 | empty | d056.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| D057 | 卸売市場 | Wholesale Market | minor_improvement/minor_improvement/minor_improvement | vegetable2 wood1/vegetable2 wood1 | 3/3 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D059 | 掘り土窯 | Earth Oven | multi_type/multi_type/multi_type | 0/未記録 | 3/3 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | d059.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| D060 | 大製陶所 | Large Pottery | multi_type/multi_type/multi_type | clay1 stone1/未記録 | 3/3 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | d060.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| D061 | わらのたわら | Bale of Straw | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_start/harvest_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| D062 | ビールタップ | Beer Tap | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_feeding, on_play/harvest_feeding, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D063 | 段地 | Lynchet | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D064 | 焼き菓子教室 | Baking Course | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D065 | 麦ふるい | Grain Sieve | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D066 | 陶磁器 | Potter Ceramics | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | before_bake_bread/before_bake_bread | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D067 | 刈り取りフック | Reap Hook | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/未記録 | 未記録/2, 3, 4 | resolved | D067.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D068 | 小さなかご | Small Basket | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D069 | 小温室 | Small Greenhouse | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | on_play, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | D069.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D070 | わら肥料 | Straw Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D071 | 植え替え | Changeover | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other/after_harvest | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D072 | 厩舎肥料 | Stable Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D073 | 補給ボート | Supply Boat | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | d073.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D075 | 樹木畑 | Wood Field | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | prerequisite/passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| D076 | 生活保護 | Social Benefits | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | harvest_feeding, prerequisite/after_harvest | 未記録/2, 3, 4 | resolved | d076.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D077 | 再生レンガ | Recycled Brick | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | after_renovation, prerequisite/after_renovation | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D078 | 葦の池 | Reed Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D079 | 人参博物館 | Carrot Museum | minor_improvement/minor_improvement/minor_improvement | clay2 wood1/clay2 wood1 | 2/2 | prerequisite, round_end/round_end | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D080 | レンガハンマー | Brick Hammer | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | after_improvement, other/after_improvement | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| D081 | 屋根梯子 | Roof Ladder | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_renovation, passive/after_renovation | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D082 | 狩りの記念品 | Hunting Trophy | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | passive/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| D083 | 残飯 | Pigswill | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | after_worker_space, on_play/after_worker_space | 未記録/2, 3, 4 | resolved | d083.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| D084 | 飼料ペレット | Feed Pellets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_feeding, on_play/harvest_feeding, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D086 | 羊仲介者 | Sheep Agent | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D087 | 建築士 | Master Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | d087.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D088 | 石臼職人 | Millwright | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D089 | 厩番 | Stablehand | occupation/occupation/occupation | 0/0 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D090 | 鋤鍛冶 | Plow Maker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D091 | 鋤手 | Plowman | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D092 | 児童相談員 | Child Ombudsman | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D095 | 現場監督 | Site Manager | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D096 | 家具調達人 | Furnisher | occupation/occupation/occupation | 0/0 | 0/0 | on_play/after_room_construction, on_play | 未記録/2, 3, 4 | resolved | d096.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D097 | 無心する学生 | Begging Student | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, on_play/harvest_start, on_play | 未記録/2, 3, 4 | resolved | d097.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D098 | 交渉使節 | Transactor | occupation/occupation/occupation | 0/0 | 0/0 | other/before_final_harvest | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D099 | 土器作り | Earthenware Potter | occupation/occupation/occupation | 0/0 | 0/0 | other/after_final_harvest, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D100 | 君主 | Lord of the Manor | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D101 | 菓子職人 | Sugar Baker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D105 | 彫刻家 | Sculptor | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D106 | ウイスキー蒸留者 | Whisky Distiller | occupation/occupation/occupation | 0/0 | 0/0 | other, round_start/passive, round_start | 未記録/2, 3, 4 | resolved | d106.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D107 | 釣鐘鋳造師 | Bellfounder | occupation/occupation/occupation | 0/0 | 0/0 | other/round_end | 未記録/2, 3, 4 | resolved | d107.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D108 | 石工 | Stone Carver | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | d108.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D109 | 種まきの達人 | Sowing Master | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D110 | 養魚家 | Fish Farmer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D111 | 内装業者 | Interior Decorator | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, round_start/after_renovation, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D112 | 若い農夫 | Young Farmer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D113 | 食料商人 | Food Merchant | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | d113.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
<<<<<<< HEAD
| D114 | 種商人 | Seed Trader | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/未記録 | 未記録/2, 3, 4 | resolved | d114.rs; 未登録=per_card_d114 | `preliminary-says-unimplemented`, `not-in-default-registry` |
| D115 | 飼い葉の栽培人 | Fodder Planter | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/未記録 | 未記録/2, 3, 4 | empty | d115.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
||||||| d0f4648db
| D114 | 種商人 | Seed Trader | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/未記録 | 未記録/2, 3, 4 | resolved | d114.rs; 未登録=per_card_d114 | `preliminary-says-unimplemented`, `not-in-default-registry` |
=======
| D114 | 種商人 | Seed Trader | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/未記録 | 未記録/2, 3, 4 | resolved | d114.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
>>>>>>> origin/main
| D116 | 樹木検査人 | Tree Inspector | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/passive, stone_accumulation_space_revealed | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| D117 | 木の専門家 | Wood Expert | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, when_buying | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D118 | 唐変木 | Bonehead | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/after_improvement, after_occupation, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_d_counter_cards | `effect-hook-differs-from-spec` |
| D119 | 森の労役者 | Wood Barterer | occupation/occupation/occupation | 0/0 | 0/0 | passive/before_worker_space | 未記録/2, 3, 4 | resolved | D119.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D120 | 粘土配達人 | Clay Deliveryman | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D121 | 左官 | Clay Plasterer | occupation/occupation/occupation | 0/0 | 0/0 | passive/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D122 | 粘土運搬人 | Clay Carrier | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | d122.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D123 | 改築準備 | Renovation Preparer | occupation/occupation/occupation | 0/0 | 0/0 | other/build_room | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D124 | 密使 | Emissary | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/2, 3, 4 | resolved | d124.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D125 | 森林交易人 | Forest Trader | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D126 | 畑の耕作者 | Field Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D127 | 稼ぎ頭 | Hardworking Man | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/passive | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D128 | 建設の獅子 | Building Tycoon | occupation/occupation/occupation | 0/0 | 0/0 | other/after_room_construction | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D131 | 職人技術奨励者 | Craftsmanship Promoter | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D132 | 隠れ農夫 | Hide Farmer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, prerequisite/passive | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D133 | ビール露店経営者 | Beer Tent Operator | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/未記録 | 3, 4/3, 4 | resolved | d133.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D134 | 牡蠣食べ | Oyster Eater | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/passive | 3, 4/3, 4 | resolved | d134.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D135 | 園芸事務長 | Gardening Head Official | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D136 | 家畜活動家 | Animal Activist | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/passive | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D137 | 交易教師 | Trade Teacher | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | d137.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D138 | 動物好き | Pet Lover | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/before_worker_space | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D139 | 議長 | Chairman | occupation/occupation/occupation | 0/0 | 0/0 | other/on_other_player_action | 未記録/3, 4 | resolved | d139.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D140 | 大口たたき | Loudmouth | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/未記録 | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D141 | 種屋 | Seed Seller | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D143 | 木材裁断師 | Tree Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_take_from_accumulation | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D144 | 水辺の労働者 | Water Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/on_action_use | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D145 | 屋根点検者 | Roof Examiner | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 3, 4/3, 4 | resolved | d145.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D146 | 荷物運搬人 | Porter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_take_from_accumulation | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D147 | 罠づくり | Trap Builder | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite, round_start/after_worker_space, round_start | 3, 4/3, 4 | resolved | d147.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D148 | 屋内飼育の専門家 | Domestician Expert | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D149 | 臨時労働者 | Casual Worker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D150 | 信仰深い配偶者 | Godly Spouse | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/on_action_use | 4/4 | resolved | d150.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D152 | パトロン | Patron | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/before_play_occupation | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D153 | 裕福な男 | Wealthy Man | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, prerequisite/harvest_start | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D154 | 煙突掃除人 | Chimney Sweep | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/未記録 | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D155 | 黒檀細工職人 | Ebonist | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/未記録 | 4/4 | resolved | d155.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D156 | 小売業者 | Retail Dealer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/4 | resolved | d156.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D157 | パーティー主催者 | Party Organizer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, other, prerequisite/after_family_growth, end_scoring | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D158 | マメな会計士 | Bean Counter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, other/未記録 | 未記録/4 | resolved | counter_cards.rs; pool=verified_band_d_counter_cards | — |
| D160 | 助産師 | Midwife | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D161 | キャベツ買い | Cabbage Buyer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_renovation | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D162 | レンガ焼き | Clay Firer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/on_play, passive | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D163 | 旅する壁職人 | Journeyman Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, after_room_construction, on_play, prerequisite/after_renovation, after_room_construction, on_play | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D164 | ペット育成人 | Pet Grower | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D165 | 猪追い | Pig Stalker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D166 | 厩の乳搾り | Stable Milker | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | d166.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| D167 | 純血種の育成者 | Pure Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/on_play, round_end | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D168 | 家畜の世話人 | Stockman | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| E001 | 簡易納屋 | Pole Barns | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| E002 | 改築資材 | Renovation Materials | minor_improvement/minor_improvement/minor_improvement | clay3 reed1/clay3 reed1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E003 | ティータイム | Tea Time | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E004 | 落雷 | Thunderbolt | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E005 | 夜の戦利品 | Night Loot | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E006 | 再集計 | Recount | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E007 | ライ麦パン | Pumpernickel | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| E008 | 農産物直売所 | Farmers Market | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| E009 | 物々交換所 | Bartering Hut | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E011 | ふれあい動物園 | Petting Zoo | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E012 | 家畜の寝床 | Animal Bedding | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | passive, prerequisite/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented` |
| E013 | 石の家改築 | Stone House Reconstruction | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | other/passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E014 | 伐採のこぎり | Wood Saw | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/passive | 未記録/未記録 | resolved | e014.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E015 | 釘入れかご | Nail Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E016 | 茨の垣根 | Briar Hedge | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive/passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E017 | 地ならし鋤 | Skimmer Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive, prerequisite/after_worker_space, before_sow | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E018 | 種子図鑑 | Seed Almanac | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | other, prerequisite/after_improvement | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E019 | 牛突き棒 | Ox Goad | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E021 | 羊皮の絨毯 | Sheep Rug | minor_improvement/minor_improvement/minor_improvement | 0/sheep1 | 1/1 | on_play, passive, prerequisite/passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| E024 | 野心 | Ambition | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive, prerequisite/passive | 未記録/未記録 | resolved | presets.rs; pool=verified_extra_simple_cards | `preliminary-says-unimplemented` |
| E026 | 日時計 | Sundial | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/end_work_phase | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E027 | 貯金箱 | Piggy Bank | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest, other/end_work_phase, passive | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E028 | しおり | Bookmark | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play, round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E029 | 家宝 | Heirloom | minor_improvement/minor_improvement/minor_improvement | 0/0 | 2/2 | prerequisite/（なし） | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E030 | 子供のおもちゃ | Child's Toy | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 2/2 | other/harvest_feeding | 未記録/未記録 | resolved | e030.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| E031 | 室内装飾品 | Upholstery | minor_improvement/minor_improvement/minor_improvement | reed1/0 | 0/0 | other/after_improvement | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| E032 | 身廊 | Nave | minor_improvement/minor_improvement/minor_improvement | reed1 stone2/reed1 stone2 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E033 | ビーバーの巣 | Beaver Colony | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | after_worker_space, passive/after_worker_space, passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E034 | 登記簿 | Land Register | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E035 | 人間不信 | Misanthropy | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E036 | ハーブ園 | Herbal Garden | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 2/2 | passive/passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E037 | 牛の頭骨 | Ox Skull | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E038 | 釣竿集め | Rod Collection | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/1 | after_worker_space, other/after_worker_space, end_scoring | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `points-differ-from-spec` |
| E041 | 泥水 | Muddy Waters | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E042 | 水路 | Water Gully | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E043 | 納屋の猫 | Barn Cats | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E044 | 飼料ビート | Fodder Beets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E045 | 折りたたみはしご | Fruit Ladder | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | on_play, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E046 | 睡蓮の池 | Waterlily Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E047 | 樹液採取器 | Syrup Tap | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/stone1 wood1 | 1/1 | after_worker_space, round_start/after_worker_space, round_start | 未記録/未記録 | resolved | e047.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| E048 | 町役場 | Town Hall | minor_improvement/minor_improvement/minor_improvement | clay2 wood2/clay2 wood2 | 2/2 | harvest_feeding/harvest_feeding | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E049 | 両頭つるはし | Twibil | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | other/after_room_construction | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E050 | 野草 | Wild Greens | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_sow/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E051 | 鯨油 | Whale Oil | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, passive/after_worker_space, before_pay_occupation_cost | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E052 | 小部屋 | Cubbyhole | minor_improvement/minor_improvement/minor_improvement | 0/reed1 wood1 | 0/1 | other/after_room_construction | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec`, `points-differ-from-spec` |
| E055 | 石の堰 | Stone Weir | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E056 | ローマ土器 | Roman Pot | minor_improvement/minor_improvement/minor_improvement | 0/clay1 | 0/1 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `cost-differs-from-spec`, `points-differ-from-spec` |
| E057 | チーズフォンデュ | Cheese Fondue | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 1/1 | after_bake_bread/after_bake_bread | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E059 | 刃付き櫛 | Comb and Cutter | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E061 | 揚げ床 | Raised Bed | minor_improvement/minor_improvement/minor_improvement | clay2 stone2/clay2 stone2 | 1/1 | harvest_start, prerequisite/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E065 | お布施袋 | Almsbag | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E066 | 穀物小屋 | Barn Shed | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other, prerequisite/other_player_action | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E067 | 穀物袋 | Grain Bag | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E068 | サクランボ果樹園 | Cherry Orchard | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | （なし）/harvest_field_phase, passive | 未記録/未記録 | empty | e068.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E071 | 牛糞 | Cow Patty | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | after_sow, prerequisite/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E072 | アーティチョーク畑 | Artichoke Field | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | prerequisite/harvest_field_phase, passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E073 | 大鎌 | Scythe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/harvest_field_phase | 未記録/未記録 | empty | e073.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E074 | トネリコの木 | Ash Trees | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E075 | 石斧 | Stone Axe | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/未記録 | resolved | e075.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| E076 | 材木の山 | Lumber Pile | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E077 | 根掘り鍬 | Mattock | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E078 | 手品 | Sleight of Hand | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E079 | 土起こしシャベル | Field Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E082 | 不当利得 | Profiteering | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/after_worker_space, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E083 | 牧人の笛 | Shepherd's Whistle | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/breeding_phase_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E084 | ドリーの母 | Dolly's Mother | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | other, passive/harvest_breeding | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E085 | 皮なめし職人 | Master Tanner | occupation/occupation/occupation | 0/0 | 0/0 | other/check_card_becomes_room, convert_animal_to_food | 未記録/未記録 | resolved | e085.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E086 | 檻作り | Pen Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E089 | 厩大工 | Stallwright | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation/after_occupation | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E091 | 畑作り | Plow Builder | occupation/occupation/occupation | 0/0 | 0/0 | passive/harvest_use_joinery, play_minor_improvement | 未記録/未記録 | resolved | e091.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E092 | 村医者 | Field Doctor | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/use_family_growth | 未記録/未記録 | empty | e092.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E093 | 牽引役 | Motivator | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/first_turn_of_round | 未記録/未記録 | empty | e093.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E094 | 預言者 | Prophet | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E095 | 製粉業者 | Miller | occupation/occupation/occupation | 0/0 | 0/0 | other/on_play, other_player_uses_grain_seeds | 未記録/未記録 | resolved | e095.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E096 | 長老 | Elder | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E098 | 神童 | Prodigy | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E099 | 無関心な親 | Uncaring Parents | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest/after_harvest | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E100 | 博物館の館長 | Museum Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | work_phase_start/round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E101 | はみだし者 | Blighter | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E102 | 獲得者 | Acquirer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented` |
| E104 | スパイス商人 | Spice Trader | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E106 | 急ぎの売り手 | Emergency Seller | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E107 | 土地調査士 | Land Surveyor | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E110 | 歯医者 | Dentist | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest, other/harvest_feeding, harvest_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E111 | 世捨て人 | Recluse | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, round_start/harvest_start, round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E112 | 穀物泥棒 | Grain Thief | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/harvest_field_phase | 未記録/未記録 | empty | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E113 | 教母 | Godmother | occupation/occupation/occupation | 0/0 | 0/0 | after_family_growth/after_family_growth | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E114 | 物置小屋作り | Shed Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/after_stable_built | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E115 | 種の下僕 | Seed Servant | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E116 | もみの木切り | Fir Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E117 | パイプ喫煙家 | Pipe Smoker | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E118 | 薪切り | Kindling Gatherer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E119 | 土地相続人 | Land Heir | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | e119.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| E120 | くず回収者 | Scrap Collector | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | e120.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| E121 | 丘の耕作者 | Hill Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E122 | 小作農 | Cottar | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement/after_improvement_played | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E124 | 市長候補者 | Mayor Candidate | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play/end_scoring, on_play, passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E127 | 勤勉な農夫 | Diligent Farmer | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E128 | 馬具屋 | Saddler | occupation/occupation/occupation | 0/0 | 0/0 | other/after_improvement | 未記録/未記録 | resolved | e128.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E129 | 模倣者 | Imitator | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/on_action_space_used | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E131 | 市場長 | Market Master | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/on_action_space_used | 3, 4/未記録 | resolved | E131.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E132 | 野菜愛好家 | Veggie Lover | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding, other/end_scoring, harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E133 | チャンピオンブリーダー | Champion Breeder | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/harvest_breeding | 未記録/未記録 | empty | E133.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E135 | ピクルス作り | Pickler | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play/end_scoring, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E136 | 畜産労働者 | Animal Husbandry Worker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/end_scoring, game_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E137 | 亜麻農家 | Flax Farmer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E138 | 家畜の専門家 | Livestock Expert | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E139 | ウサギ飼い | Bunny Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E140 | 荷馬車の運転手 | Carter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E142 | 密輸業者 | Smuggler | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_feeding_phase | 未記録/未記録 | resolved | e142.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E144 | セールスマン | Wares Salesman | occupation/occupation/occupation | 0/0 | 0/0 | other/after_card_played_or_built | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E145 | 成金 | Parvenu | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E146 | 転売人 | Reseller | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement/after_improvement | 未記録/未記録 | resolved | band_e.rs; 未登録=e146_reseller | `preliminary-says-unimplemented` |
| E147 | 家畜追い立て人 | Animal Driver | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, prerequisite/harvest_start | 3, 4/3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E148 | 怠け者 | Lazybones | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_worker_space, on_play | 4/未記録 | resolved | band_e.rs; 未登録=e148_lazybones | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E149 | 真夜中の柵作り | Midnight Fencer | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start/harvest_start | 未記録/未記録 | resolved | band_e.rs; 未登録=e149_midnight_fencer | `preliminary-says-unimplemented` |
| E150 | 石打ち | Rock Beater | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive, when_buying | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E152 | バーゲンハンター | Bargain Hunter | occupation/occupation/occupation | 0/0 | 0/0 | round_start/未記録 | 未記録/未記録 | resolved | E152.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| E153 | 石の彫刻家 | Stone Sculptor | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E156 | 粘土坑所有者 | Claypit Owner | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/after_improvement | 未記録/未記録 | empty | e156.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E157 | 使用権利人 | Usufructuary | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E159 | 老いた守銭奴 | Old Miser | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, passive, prerequisite/end_scoring, harvest_feeding | 4/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E160 | 海藻集め | Kelp Gatherer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E161 | パン職人の長老 | Elder Baker | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/passive | 未記録/未記録 | empty | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| E162 | 起業家 | Entrepreneur | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | — |
| E165 | 熟練猟師 | Master Huntsman | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement, on_play/after_improvement, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E166 | 肉焼き名人 | Roastmaster | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E167 | 酪農家 | Dairy Crier | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | e167.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |

## 5. 層化サンプルの整合性

- 対象: 16 件（deck (A-E) x outcome class (hard / parser-gap / hook-differs / informational / clean) round-robin over sorted ids）
- 差分あり: 12 件 → A001, A011, A037, B001, B011, B048, B121, C001, C011, C075, D001, D010
- 差分なし: 4 件 → A005, B010, C019, D158

| ID | 種別 | 重い差分 | 情報提供の差分 |
|---|---|---|---|
| A005 | clean | — | — |
| A037 | hard | `effect-hook-unresolved-in-code` | `preliminary-says-unimplemented` |
| A011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A001 | informational | — | `preliminary-says-unimplemented` |
| B010 | clean | — | — |
| B048 | hard | `points-differ-from-spec` | `spec-cost-not-comparable` |
| B011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B001 | informational | — | `preliminary-says-unimplemented` |
| B121 | parser-gap | — | — |
| C019 | clean | — | — |
| C075 | hard | `cost-differs-from-spec` | `preliminary-says-unimplemented` |
| C011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C001 | informational | — | `preliminary-says-unimplemented` |
| D158 | clean | — | — |
| D010 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D001 | informational | — | `preliminary-says-unimplemented` |

これは**仕様JSON・台帳・コードの三者一致率**であり、公式カードとの
偽陽性・偽陰性ではない。公式一次資料がないため、公式に対する誤り率は本環境では測れない。

## 6. このレポートが主張しないこと

- `verification_category` が未記入の 834 行を分類したこと（空欄は「未分類」であり `simple` ではない）
- カードの効果が公式ルールと一致すること（一次資料が無い）
- 台帳の `review_status` を `verified` に上げてよいこと
- 差分の解消方法（効果エンジンの変更は本PRの範囲外）
