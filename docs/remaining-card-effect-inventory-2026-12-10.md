# 残りカードの効果に必要なエンジン機能

2026-12-10 時点の `main`、`d43aaf66dc24da6a28bebc835d8f517a5687ae90` を調べた。A〜E の台帳 840 枚のうち、Rust が実際に構築するカード一覧 `card_set_full_catalog()` に 272 枚が登録されており、未登録の 568 枚を棚卸しした。A166 と A167 は変更前の仕様で集計し、変更後の挙動は下の実装欄に示す。

12月9日の [PR #922](https://github.com/cueikusuta/agricola-re-ai/pull/922) はソースコード中のカードIDを使った棚卸し。ここでは登録済みカードを実行時の一覧で数え直し、未登録の全カードを付録に載せた。登録済みカードの効果が印刷カードどおりかどうかは、この集計の対象外。

## 数え方

- 台帳から再現する場合は `card_set_full_catalog().definitions` の `id` を1行ずつ出力し、台帳の `card_id` から引く。各仕様は `scripts/analyze_card_unlocks.py` の `find_missing_vocabulary` で比較した。効果が未記入の仕様でもプレイ条件は照合した。
- `trigger` は発動のタイミング、`predicate` は実行条件、`operation` は効果の操作、`other.kind` は個別に意味を定めた操作の種類。1枚が複数の項目に出る。数量式の引数、入れ子の操作、各項目を組み合わせた挙動はこの比較の対象外。`<unspecified>` は仕様に種類の記載がないことを示す。
- GitHub のオープン中のプルリクエスト（PR）154件と、Hermes の進行中・未完了タスク171件を調べた。全カード一覧には ID の言及を照合した印を付けた。言及には調査や保留理由も含まれるため、件数だけで担当を断定せず、候補の選定には本文と実装範囲を使った。カード ID を列挙していない担当範囲は、この方法では検出できない。

| 仕様の状態 | 枚数 |
| --- | ---: |
| 不足候補あり | 379 |
| 仕様ファイルなし | 23 |
| 効果が空 | 17 |
| 効果の定義なし | 69 |
| 照合済み項目に不足なし | 80 |

機械照合では 399 枚に 312 項目の不足候補が出た。出典が未確認の仕様も含む。

## 今回の実装と見送り

上位では、追加アクション34枚、効果の選択31枚、ラウンド終了時の発動19枚、ラウンド番号の判定13枚、耕作10枚に既存の実装PRがある。種類未記入56枚と custom の条件19枚は個別の仕様を指すため、共通の効果としてまとめられない。ここでは、既存の家畜配置に接続でき、出典で確認できた家畜獲得2枚の範囲を実装した。

| 項目 | 結果 |
| --- | --- |
| 収穫直前の任意購入 | A166 草干しを適用。畑フェイズ前に、所有する購入カード1枚につき家畜1頭の購入を指定できる。支払いと配置はどちらも成功したときに反映する。 |
| 牧場数に応じた食料の値引き | A166 に適用。牧場1つにつき食料1を引き、0で止める。牧場のマス数・家畜数・厩の数とは別に数える。 |
| 同じ手番での部屋と厩の建設 | A167 種畜買い付け人を適用。行動前後の農場を比較し、部屋と厩が両方増えたときだけ、部屋の材質に対応する家畜1頭を得る。単独で発動したときは既存の配置選択で指定できる。ほかの効果と同時に発動し、効果順を選択した場合は、既存の厩建設報酬と同じ自動配置を使う。 |
| 収穫のタイミングと家畜購入の別候補 | D129 は木材を残したうえで行う建築付与であり、家畜購入には含まれない。台帳で解釈確認が継続中。A168 はすでに登録済みで、授業直後の家畜購入に既存の支払い処理を使用している。 |
| 予約した品物・マーカーに連動する追加アクション | B093、B096、B164、B045 などは [Issue #806](https://github.com/cueikusuta/agricola-re-ai/issues/806) が扱う。家畜予約と回収は [PR #660](https://github.com/cueikusuta/agricola-re-ai/pull/660)、[PR #708](https://github.com/cueikusuta/agricola-re-ai/pull/708) と重なる。E028 は4人戦の利用可否が台帳で未確定で、付与経路は [PR #917](https://github.com/cueikusuta/agricola-re-ai/pull/917) に関連する。 |
| 効果の選択、ラウンド終了・改築、ラウンド番号判定、耕作 | 選択は [PR #916](https://github.com/cueikusuta/agricola-re-ai/pull/916)、ラウンド終了と改築は [PR #969](https://github.com/cueikusuta/agricola-re-ai/pull/969)、ラウンド番号は [PR #940](https://github.com/cueikusuta/agricola-re-ai/pull/940)、耕作は [PR #970](https://github.com/cueikusuta/agricola-re-ai/pull/970) が対応中。 |
| 厩建設を条件とする別候補 | E114 は Hermes と [Issue #583](https://github.com/cueikusuta/agricola-re-ai/issues/583) が扱う。同じ手番での部屋建設を条件とする A167 の処理からも外れる。 |

A166 と A167 の仕様には、BGA 向けのカード資料と英語コンペンディウムの両方に一致する内容を反映した。基本の増築・厩・収穫の順番は公式ルール pp. 7–9。リポジトリのロードマップは2〜4人戦を扱うため、2枚の登録は印刷条件に合わせて4人用の実験カードプールに限った。A166 は収穫計画から選び、A167 が単独で発動したときの家畜配置には保留決定に対応した `apply_with_plans` と `resolve_pending_and_resume` を使う。既定の自動方針は、食料0で購入できて空きがある場合だけ購入する。ブラウザーの既存の対戦設定には4人戦のこのプールを使う設定がない。

[Lookout 公式ルール](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf) · [BGA 向け英語カード一覧](https://agricola.cloudfree.jp/cardlist_en/) · [英語コンペンディウム](https://www.reedstonefood.com/agricola/compendium)

C108 居候で収穫を丸ごと飛ばす場合に、その直前の購入が残るかは確認できなかった。収穫自体を飛ばすため購入できない解釈と、収穫の外側で購入できる解釈がある。違いはそのラウンドに牛を買えるかどうか。現在の実装では、この組み合わせで購入を指定すると判断待ちのエラーを返す。[Issue #973](https://github.com/cueikusuta/agricola-re-ai/issues/973) · [公式ルール p. 9](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=9) · [BGA 向け C108 および A166 の説明](https://agricola.cloudfree.jp/cardlist_en/)

## 不足候補の項目別一覧

「言及なし」は上記のタイトル・本文の検索でカード ID に一致した案件がない枚数。機能そのものの重複は実装欄の確認結果を参照。

| 項目 | 枚数 | 言及なし | カード ID |
| --- | ---: | ---: | --- |
| `other.kind:<unspecified>` | 56 | 2 | B011, B012, B014, B023, B024, B027, B028, B030, B069, B072, B076, B083, B086, B089, B093, B096, B113, B119, C046, D121, D122, D123, D124, D125, D126, D127, D128, D130, D132, D134, D135, D136, D147, D150, D151, E070, E072, E075, E076, E078, E080, E081, E084, E085, E086, E088, E090, E092, E093, E094, E095, E096, E097, E112, E119, E120 |
| `operation:grant_action` | 34 | 4 | A073, A093, A096, A131, A139, B001, B025, B088, B092, B093, B094, B096, B127, C021, C024, C042, C151, D002, D003, D010, D021, D129, E013, E014, E015, E022, E023, E028, E062, E063, E064, E095, E125, E136 |
| `other.kind:choice` | 31 | 0 | A086, A114, A142, A150, B053, B141, B146, B147, B150, B152, B156, B165, B166, B167, C110, D071, D073, D091, D093, D097, D101, D102, D103, D107, D113, D115, D119, E009, E039, E163, E167 |
| `predicate:custom` | 19 | 0 | B052, B056, B065, D039, D040, D041, D042, D044, D046, D048, D049, D051, D053, D058, D059, D060, D064, D068, D069 |
| `trigger:round_end` | 19 | 0 | A029, A035, A053, A058, A070, A084, A100, A127, A141, A165, B053, B139, D010, D052, D079, D102, D107, E022, E125 |
| `predicate:round_in` | 13 | 0 | A058, A081, A126, A127, A165, B042, B051, B127, B134, B139, C073, D079, E010 |
| `operation:plow_field` | 10 | 0 | A017, B018, B020, D001, D017, D019, E017, E020, E069, E128 |
| `predicate:action_space_name` | 10 | 0 | C042, C045, D137, D138, D139, D141, D147, D149, D151, E121 |
| `predicate:other_player_only` | 10 | 0 | A039, A150, A154, A160, C051, C146, C149, C151, E156, E160 |
| `trigger:after_renovation` | 9 | 0 | A045, A120, B134, C119, C146, C149, D077, D111, E154 |
| `trigger:after_room_construction` | 8 | 0 | A014, A093, A111, A123, D015, D094, D096, E049 |
| `predicate:raw_text` | 7 | 0 | C117, D001, D022, D033, D036, D071, D080 |
| `predicate:round_space_has_marker` | 7 | 1 | A019, A022, A089, B018, B020, D091, E028 |
| `trigger:any_time` | 7 | 0 | B032, B080, B104, C050, C139, E014, E086 |
| `other.kind:substitute_cost` | 6 | 0 | A016, A028, D082, D088, D095, D117 |
| `predicate:sow_unconditional` | 6 | 0 | A065, A079, A094, A154, C073, D017 |
| `predicate:worker_on_space` | 6 | 0 | B056, D094, E003, E010, E020, E029 |
| `trigger:after_work_phase` | 6 | 0 | B140, D093, E010, E020, E023, E158 |
| `other.kind:stack_goods_on_card` | 5 | 0 | A081, A102, B137, D099, E040 |
| `predicate:has_improvement` | 5 | 0 | A027, A131, C052, C060, E062 |
| `predicate:occupations_played_count` | 5 | 1 | C035, C036, C039, C040, C048 |
| `trigger:after_sow` | 5 | 0 | A079, C073, E050, E071, E079 |
| `trigger:before_bake_bread` | 5 | 0 | A097, B067, D066, E063, E064 |
| `trigger:before_worker_space` | 5 | 0 | A124, A126, B063, B138, D119 |
| `operation:renovate` | 4 | 0 | A013, B088, E002, E094 |
| `other.kind:build_improvement` | 4 | 0 | A027, C060, C095, D095 |
| `predicate:round_number` | 4 | 0 | C037, C073, D092, D099 |
| `trigger:after_field_gained` | 4 | 0 | A105, C080, D104, E164 |
| `trigger:before_sow` | 4 | 0 | A065, A154, D017, E017 |
| `trigger:harvest` | 4 | 0 | B101, E132, E134, E153 |
| `other.kind:ignore_occupation` | 3 | 0 | A028, B129, E021 |
| `other.kind:move_all_goods_on_card_to_supply` | 3 | 0 | A081, D091, D116 |
| `other.kind:place_unplaced_person` | 3 | 0 | A094, C003, D094 |
| `predicate:action_space_used` | 3 | 0 | C121, C126, C130 |
| `predicate:has_empty_room` | 3 | 0 | C021, D021, D092 |
| `predicate:round_lte` | 3 | 0 | B014, B023, B038 |
| `predicate:space_is` | 3 | 0 | B042, E055, E067 |
| `trigger:after_stable_construction` | 3 | 1 | A043, A167, E114 |
| `trigger:on_take_from_accumulation` | 3 | 0 | D140, D143, D146 |
| `trigger:stone_accumulation_space_revealed` | 3 | 0 | A096, C021, D116 |
| `trigger:your_turn_in_work_phase` | 3 | 0 | B161, C150, E062 |
| `other.kind:count_as_field` | 2 | 0 | B141, D075 |
| `other.kind:family_growth_without_room` | 2 | 0 | C127, C129 |
| `other.kind:pay_for_resource` | 2 | 0 | C124, C126 |
| `other.kind:take_from_accumulations` | 2 | 0 | D098, E005 |
| `other.kind:take_top_good_from_card` | 2 | 0 | A102, E040 |
| `other.kind:use_other_space_with_same_person` | 2 | 0 | A129, B130 |
| `predicate:accumulation_resource_count_at_least` | 2 | 0 | D140, D146 |
| `predicate:animal_is` | 2 | 0 | E053, E085 |
| `predicate:declined_improvement` | 2 | 0 | B103, D021 |
| `predicate:field_is` | 2 | 0 | E068, E069 |
| `predicate:is_cumulative_space` | 2 | 0 | B092, E066 |
| `predicate:new_pasture_created` | 2 | 0 | A083, B124 |
| `predicate:occupation_count_gte` | 2 | 0 | B039, B040 |
| `predicate:occupation_count_is` | 2 | 0 | E089, E097 |
| `predicate:pre_rounds_at_least` | 2 | 0 | E135, E136 |
| `predicate:resource_count` | 2 | 0 | C029, D076 |
| `predicate:room_type_is` | 2 | 0 | B111, C149 |
| `predicate:rooms_exceed_people` | 2 | 0 | A004, D010 |
| `predicate:round_is` | 2 | 0 | B110, E119 |
| `predicate:round_space_in` | 2 | 0 | A124, B137 |
| `predicate:rounds_remaining` | 2 | 0 | C135, C136 |
| `predicate:wood_on_this_round_space` | 2 | 1 | B096, B119 |
| `trigger:action_space_used` | 2 | 0 | C042, C045 |
| `trigger:after_improvement_declined` | 2 | 0 | B103, D021 |
| `trigger:after_wood_gain` | 2 | 0 | A048, E047 |
| `trigger:anytime` | 2 | 0 | B157, C069 |
| `trigger:end_of_work_phase` | 2 | 0 | B158, D142 |
| `trigger:game_start` | 2 | 0 | E135, E136 |
| `trigger:harvest_breeding` | 2 | 0 | E084, E133 |
| `trigger:harvest_end` | 2 | 1 | A166, B082 |
| `trigger:on_other_player_action` | 2 | 0 | D139, D149 |
| `trigger:on_play_occupation` | 2 | 0 | B109, D152 |
| `trigger:on_use_fishing_or_reed_accumulation` | 2 | 0 | B040, E055 |
| `trigger:work_phase_start` | 2 | 0 | A076, B081 |
| `operation:build_room` | 1 | 0 | E127 |
| `other.kind:add_good_to_matching_fields` | 1 | 0 | A113 |
| `other.kind:add_good_to_single_crop_type_fields` | 1 | 0 | A072 |
| `other.kind:allow_family_member_to_act` | 1 | 0 | D092 |
| `other.kind:award_most_rooms_bonus` | 1 | 0 | B136 |
| `other.kind:bake_single_grain` | 1 | 0 | A061 |
| `other.kind:become_vegetable_field` | 1 | 0 | C070 |
| `other.kind:bonus_for_stored_wood` | 1 | 0 | B162 |
| `other.kind:breed_animal` | 1 | 0 | A084 |
| `other.kind:build_fences_now` | 1 | 0 | C016 |
| `other.kind:build_room_with_discount` | 1 | 0 | C149 |
| `other.kind:build_stable_alternate_cost` | 1 | 0 | C056 |
| `other.kind:buy_animal` | 1 | 0 | C009 |
| `other.kind:buy_major_via_minor_action` | 1 | 0 | C027 |
| `other.kind:buy_stone` | 1 | 0 | C143 |
| `other.kind:capacity` | 1 | 0 | D086 |
| `other.kind:combine_reed_bank_and_clay_pit` | 1 | 1 | A162 |
| `other.kind:conditional_gain_after_use` | 1 | 0 | C058 |
| `other.kind:cooking_double_food` | 1 | 0 | C062 |
| `other.kind:disable_one_stable_pasture` | 1 | 0 | E033 |
| `other.kind:discard_field_goods_plow_one` | 1 | 0 | C018 |
| `other.kind:discard_field_grain` | 1 | 0 | E004 |
| `other.kind:discount_cost` | 1 | 0 | D074 |
| `other.kind:family_score_override` | 1 | 0 | E159 |
| `other.kind:feeding_requirement_modifier` | 1 | 0 | E159 |
| `other.kind:field_internal_exchange` | 1 | 0 | C069 |
| `other.kind:forbid_renovation` | 1 | 0 | A010 |
| `other.kind:free_breeding_if_room` | 1 | 0 | A165 |
| `other.kind:free_outer_edge_fences` | 1 | 0 | E016 |
| `other.kind:gain_animals_in_stabled_pastures` | 1 | 0 | B168 |
| `other.kind:gain_from_other_supply` | 1 | 0 | A156 |
| `other.kind:grant_action` | 1 | 0 | D087 |
| `other.kind:grant_extra_person` | 1 | 0 | A022 |
| `other.kind:grant_private_action_space` | 1 | 0 | E161 |
| `other.kind:grant_public_action_space` | 1 | 0 | B042 |
| `other.kind:grant_residence_slot` | 1 | 0 | D085 |
| `other.kind:mark_round_space` | 1 | 0 | A022 |
| `other.kind:move_card_animals_to_fields` | 1 | 0 | A148 |
| `other.kind:move_field_good_to_supply` | 1 | 0 | A070 |
| `other.kind:move_person_to_unoccupied_space_and_act` | 1 | 0 | E010 |
| `other.kind:move_resource_pair_to_supply` | 1 | 0 | C146 |
| `other.kind:newborn_food_requirement` | 1 | 0 | E030 |
| `other.kind:pay_animal` | 1 | 0 | B157 |
| `other.kind:place_animals_on_fenced_pasture` | 1 | 0 | A083 |
| `other.kind:place_clay_on_unused_farmyard` | 1 | 0 | A040 |
| `other.kind:place_field_on_round_space` | 1 | 0 | B018 |
| `other.kind:place_food_on_card` | 1 | 0 | E022 |
| `other.kind:place_food_on_future_rounds` | 1 | 0 | B157 |
| `other.kind:place_harvested_on_card` | 1 | 0 | E134 |
| `other.kind:place_resource_pairs_on_improvements` | 1 | 0 | C146 |
| `other.kind:place_rewards_on_card` | 1 | 0 | A144 |
| `other.kind:place_sheep_on_future_rounds` | 1 | 1 | B164 |
| `other.kind:place_wood_from_supply_on_rooms` | 1 | 0 | C132 |
| `other.kind:place_worker_on_accumulation_space` | 1 | 0 | C125 |
| `other.kind:play_occupation_without_cost` | 1 | 0 | A097 |
| `other.kind:play_via_major_improvement_only` | 1 | 0 | A010 |
| `other.kind:rebuild_fences` | 1 | 0 | C001 |
| `other.kind:recall_first_placed_person` | 1 | 0 | C022 |
| `other.kind:reduce_sown_goods` | 1 | 0 | E017 |
| `other.kind:remove_person_if_no_housing` | 1 | 0 | A127 |
| `other.kind:remove_stables` | 1 | 0 | B149 |
| `other.kind:require_empty_pasture` | 1 | 0 | E036 |
| `other.kind:return_person_from_space` | 1 | 0 | E003 |
| `other.kind:reuse_neighbor_used_space` | 1 | 0 | C150 |
| `other.kind:reuse_second_person_space` | 1 | 0 | A130 |
| `other.kind:run_field_phase` | 1 | 0 | E025 |
| `other.kind:skip_field_and_breeding_for_food` | 1 | 0 | E058 |
| `other.kind:substitute_reed_with_wood` | 1 | 0 | B145 |
| `other.kind:take_all_goods_from_round_space` | 1 | 0 | A111 |
| `other.kind:take_clay_from_space` | 1 | 0 | A040 |
| `other.kind:take_field_from_round_space` | 1 | 0 | A019 |
| `other.kind:take_from_other_accumulation` | 1 | 0 | A137 |
| `other.kind:take_good_from_accumulation` | 1 | 0 | A082 |
| `other.kind:take_vegetable_from_one_field` | 1 | 0 | A058 |
| `other.kind:tax_space_use` | 1 | 0 | C051 |
| `other.kind:use_action_space` | 1 | 0 | E129 |
| `other.kind:use_action_space_even_if_occupied` | 1 | 0 | C129 |
| `other.kind:use_cumulative_space_food` | 1 | 0 | B155 |
| `other.kind:use_resource_from_card` | 1 | 0 | E123 |
| `other.kind:use_two_spaces_one_person` | 1 | 0 | C023 |
| `predicate:accumulation_exactly` | 1 | 0 | A107 |
| `predicate:accumulation_has_at_least_3_of_non_wood_resource` | 1 | 0 | D143 |
| `predicate:accumulation_space_has_exactly_one` | 1 | 0 | D138 |
| `predicate:accumulation_space_name` | 1 | 1 | C039 |
| `predicate:accumulation_space_unoccupied` | 1 | 0 | D142 |
| `predicate:action_space_is` | 1 | 0 | E066 |
| `predicate:action_space_is_animal_accumulation` | 1 | 0 | D165 |
| `predicate:action_space_not_accumulating` | 1 | 0 | E129 |
| `predicate:action_type` | 1 | 0 | D150 |
| `predicate:all_accumulated_animals_accommodated` | 1 | 0 | A017 |
| `predicate:all_other_players_have_unplaced_people` | 1 | 0 | E062 |
| `predicate:all_other_players_more_family` | 1 | 0 | E014 |
| `predicate:all_persons_placed` | 1 | 0 | E125 |
| `predicate:animal_count_at_most` | 1 | 0 | E037 |
| `predicate:animal_type_at_least_2_3_bred` | 1 | 0 | E133 |
| `predicate:any_player_has_card` | 1 | 0 | B101 |
| `predicate:board_wood_empty` | 1 | 0 | B139 |
| `predicate:both_cumulative_spaces_used` | 1 | 0 | B158 |
| `predicate:build_room_or_renovate` | 1 | 0 | B145 |
| `predicate:cooking_conversion_goods` | 1 | 0 | C053 |
| `predicate:cost_paid_with` | 1 | 0 | C040 |
| `predicate:cultivated_fields_at_least` | 1 | 0 | C018 |
| `predicate:current_round_lte` | 1 | 0 | E119 |
| `predicate:exact_sheep_count` | 1 | 0 | C038 |
| `predicate:family_size_lte` | 1 | 0 | B022 |
| `predicate:farmyard_goods_placed` | 1 | 0 | B140 |
| `predicate:farmyard_unused_became_used` | 1 | 0 | A073 |
| `predicate:fenced_stable_count` | 1 | 0 | E033 |
| `predicate:field_adjacent_to_pasture` | 1 | 0 | E071 |
| `predicate:field_vegetable_stacked` | 1 | 0 | C057 |
| `predicate:food_taken_in` | 1 | 0 | A146 |
| `predicate:grain_converted_at_least` | 1 | 0 | E057 |
| `predicate:harvest_number` | 1 | 0 | C124 |
| `predicate:harvested_from` | 1 | 0 | C070 |
| `predicate:harvested_last_vegetable` | 1 | 0 | E069 |
| `predicate:harvested_last_wood` | 1 | 0 | E068 |
| `predicate:harvested_this_card_at_least` | 1 | 0 | E072 |
| `predicate:harvesting_grain_field` | 1 | 0 | E112 |
| `predicate:has_grain_field` | 1 | 0 | B032 |
| `predicate:has_person_on_action_space` | 1 | 0 | E129 |
| `predicate:has_pottery_or_upgrade` | 1 | 0 | B031 |
| `predicate:has_sheep` | 1 | 0 | E084 |
| `predicate:has_sheep_on_farm` | 1 | 0 | B104 |
| `predicate:has_stone_in_stock` | 1 | 0 | B110 |
| `predicate:house_has_exactly_2_rooms` | 1 | 0 | E092 |
| `predicate:house_surrounded_by_4_fields` | 1 | 0 | E092 |
| `predicate:house_type` | 1 | 0 | C123 |
| `predicate:improvement_cost_includes` | 1 | 0 | E156 |
| `predicate:improvement_is_baking` | 1 | 0 | C137 |
| `predicate:is_action_space` | 1 | 0 | B094 |
| `predicate:is_action_space_above_most_recent_round_space_card` | 1 | 0 | B120 |
| `predicate:is_first_occupation` | 1 | 0 | E098 |
| `predicate:is_most_recently_revealed_action_space` | 1 | 0 | B112 |
| `predicate:max_score_categories_at_4` | 1 | 0 | E127 |
| `predicate:most_pastures` | 1 | 0 | E136 |
| `predicate:most_vegetables` | 1 | 0 | E135 |
| `predicate:no_livestock` | 1 | 0 | B034 |
| `predicate:no_unused_farm_spaces` | 1 | 0 | E093 |
| `predicate:not_harvest_breeding` | 1 | 0 | E053 |
| `predicate:not_renovation_from_wood` | 1 | 0 | B111 |
| `predicate:not_stone_room` | 1 | 0 | B111 |
| `predicate:occupation_played_after_this` | 1 | 0 | D152 |
| `predicate:occupation_played_from_hand` | 1 | 0 | E163 |
| `predicate:occupies_accumulation_space` | 1 | 0 | D142 |
| `predicate:offspring_at_least` | 1 | 0 | E090 |
| `predicate:only_owner_with_two_room_house` | 1 | 0 | B163 |
| `predicate:other_of_pair_occupied` | 1 | 0 | C145 |
| `predicate:own_placement_index_this_round` | 1 | 0 | A107 |
| `predicate:owner_occupies_space_adjacent_to_used_space` | 1 | 0 | D165 |
| `predicate:pasture_adjacent_to_house` | 1 | 0 | E011 |
| `predicate:pastures_count` | 1 | 0 | C050 |
| `predicate:pay_wood` | 1 | 0 | B109 |
| `predicate:person_is_second_placed_this_round` | 1 | 0 | D150 |
| `predicate:person_returned_from_fishing` | 1 | 0 | A035 |
| `predicate:persons_returned_from_accumulation_at_least` | 1 | 0 | A100 |
| `predicate:reed_taken_at_least` | 1 | 0 | A142 |
| `predicate:renovation_to_stone_house` | 1 | 0 | C132 |
| `predicate:resource_count_of_owner_at_least` | 1 | 1 | D129 |
| `predicate:resource_in_hand` | 1 | 0 | B074 |
| `predicate:resources_gained_in_work_phase_at_least` | 1 | 0 | A053 |
| `predicate:right_neighbor_last_used` | 1 | 0 | C150 |
| `predicate:rooms_built_at_once_at_least` | 1 | 0 | A014 |
| `predicate:round_at_least` | 1 | 0 | B092 |
| `predicate:round_in_range` | 1 | 0 | E129 |
| `predicate:round_is_odd` | 1 | 1 | B096 |
| `predicate:same_good_already_taken_this_work_phase` | 1 | 0 | A161 |
| `predicate:sown_at_least_one_field` | 1 | 0 | E079 |
| `predicate:space_is_animal_accumulation` | 1 | 0 | E116 |
| `predicate:stable_number_built` | 1 | 0 | E114 |
| `predicate:stables_at_least` | 1 | 1 | A167 |
| `predicate:stables_built_on_own_turn` | 1 | 0 | A074 |
| `predicate:stables_count` | 1 | 0 | C050 |
| `predicate:stored_exact_wood` | 1 | 0 | B162 |
| `predicate:takes_reed_or_stone_from_space` | 1 | 0 | E077 |
| `predicate:unfenced_stable_without_animal` | 1 | 0 | E083 |
| `predicate:unused_cumulative_space_goods_ge_5` | 1 | 0 | B161 |
| `predicate:unused_farmyard_spaces_at_least` | 1 | 0 | A057 |
| `predicate:user_is_not_owner` | 1 | 0 | E081 |
| `predicate:vegetable_field_count` | 1 | 1 | B045 |
| `predicate:vegetables_planted` | 1 | 0 | A079 |
| `predicate:wood_rooms_built_at_least` | 1 | 0 | E049 |
| `predicate:worker_ordinal` | 1 | 0 | E116 |
| `trigger:accumulation_space_used` | 1 | 1 | C039 |
| `trigger:after_animal_accommodation` | 1 | 0 | A017 |
| `trigger:after_animal_acquisition` | 1 | 0 | E053 |
| `trigger:after_brick_accumulation_used` | 1 | 0 | C036 |
| `trigger:after_cooking_conversion` | 1 | 0 | C053 |
| `trigger:after_event` | 1 | 0 | B145 |
| `trigger:after_farmyard_space_used` | 1 | 0 | A040 |
| `trigger:after_final_harvest` | 1 | 0 | D099 |
| `trigger:after_harvest_vegetable_gain` | 1 | 0 | A059 |
| `trigger:after_play_occupation` | 1 | 0 | E089 |
| `trigger:after_stable_built` | 1 | 0 | C056 |
| `trigger:after_stables_built` | 1 | 0 | A074 |
| `trigger:after_upgrade_fireplace` | 1 | 0 | A041 |
| `trigger:before_final_harvest` | 1 | 0 | D098 |
| `trigger:before_play_improvement` | 1 | 0 | B075 |
| `trigger:breeding` | 1 | 0 | E090 |
| `trigger:breeding_phase_start` | 1 | 0 | E083 |
| `trigger:build_room` | 1 | 0 | B111 |
| `trigger:check_card_becomes_room` | 1 | 0 | E085 |
| `trigger:continuous` | 1 | 0 | B115 |
| `trigger:convert_animal_to_food` | 1 | 0 | E085 |
| `trigger:each_field_phase` | 1 | 0 | B039 |
| `trigger:field_placed` | 1 | 0 | C037 |
| `trigger:first_time_all_livestock_fed_from_accumulation` | 1 | 0 | B034 |
| `trigger:first_turn_of_round` | 1 | 0 | E093 |
| `trigger:game_end_scoring` | 1 | 0 | B100 |
| `trigger:harvest_field` | 1 | 0 | C070 |
| `trigger:major_improvement_built` | 1 | 0 | C043 |
| `trigger:on_any_player_take_accumulation` | 1 | 0 | B079 |
| `trigger:on_build_fence` | 1 | 0 | B030 |
| `trigger:on_build_major_improvement` | 1 | 0 | E128 |
| `trigger:on_build_room_or_play_improvement_or_renovate` | 1 | 0 | E123 |
| `trigger:on_build_room_stable_fence` | 1 | 0 | B027 |
| `trigger:on_build_stable` | 1 | 0 | B085 |
| `trigger:on_card_played_or_built` | 1 | 0 | E122 |
| `trigger:on_harvest` | 1 | 1 | D129 |
| `trigger:on_use_day_laborer` | 1 | 0 | E059 |
| `trigger:on_use_forest_accumulation` | 1 | 0 | B028 |
| `trigger:on_use_grain_utilization` | 1 | 0 | E067 |
| `trigger:on_use_lesson_and_major_improvement` | 1 | 0 | B029 |
| `trigger:on_use_this_card` | 1 | 0 | E081 |
| `trigger:on_use_wood_accumulation` | 1 | 0 | E015 |
| `trigger:other_player_action` | 1 | 0 | E066 |
| `trigger:other_player_uses_grain_seeds` | 1 | 0 | E095 |
| `trigger:pay_occupation_cost` | 1 | 0 | B155 |
| `trigger:reed_bed_cumulative_space_receives_reed` | 1 | 0 | B116 |
| `trigger:renovate` | 1 | 0 | B168 |
| `trigger:round_1_work_phase_start` | 1 | 0 | E096 |
| `trigger:setup_phase_end` | 1 | 0 | B110 |
| `trigger:sow` | 1 | 0 | B115 |
| `trigger:sow_action_declined` | 1 | 0 | A094 |
| `trigger:store_from_cumulative_space` | 1 | 0 | B162 |
| `trigger:unused_farm_space_used` | 1 | 0 | C048 |
| `trigger:use_family_growth` | 1 | 0 | E092 |
| `trigger:when_last_crop_removed_from_card` | 1 | 0 | E070 |

## 未登録カード全件

「出典確認済み」の仕様でも印刷本文と一致するかどうかは別途確認する。効果が未記入のカードは出典と仕様が揃うまで実装範囲に含めない。既存案件欄の「言及あり」は公開 PR または Hermes の本文に ID があることを示す。

| カード ID | 仕様のレビュー状態 | 効果の状態 | 不足候補 | 既存案件 |
| --- | --- | --- | --- | --- |
| A004 | needs_resolution | 不足候補あり | `predicate:rooms_exceed_people` | 言及あり |
| A009 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| A010 | bga_checked | 不足候補あり | `other.kind:forbid_renovation`、`other.kind:play_via_major_improvement_only` | 言及あり |
| A011 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A013 | bga_checked | 不足候補あり | `operation:renovate` | 言及あり |
| A014 | bga_checked | 不足候補あり | `predicate:rooms_built_at_once_at_least`、`trigger:after_room_construction` | 言及あり |
| A016 | bga_checked | 不足候補あり | `other.kind:substitute_cost` | 言及あり |
| A017 | bga_checked | 不足候補あり | `operation:plow_field`、`predicate:all_accumulated_animals_accommodated`、`trigger:after_animal_accommodation` | 言及あり |
| A019 | bga_checked | 不足候補あり | `other.kind:take_field_from_round_space`、`predicate:round_space_has_marker` | 言及あり |
| A022 | bga_checked | 不足候補あり | `other.kind:grant_extra_person`、`other.kind:mark_round_space`、`predicate:round_space_has_marker` | 言及あり |
| A027 | bga_checked | 不足候補あり | `other.kind:build_improvement`、`predicate:has_improvement` | 言及あり |
| A028 | bga_checked | 不足候補あり | `other.kind:ignore_occupation`、`other.kind:substitute_cost` | 言及あり |
| A029 | bga_checked | 不足候補あり | `trigger:round_end` | 言及あり |
| A030 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A033 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A034 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A035 | bga_checked | 不足候補あり | `predicate:person_returned_from_fishing`、`trigger:round_end` | 言及あり |
| A036 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A039 | bga_checked | 不足候補あり | `predicate:other_player_only` | 言及あり |
| A040 | bga_checked | 不足候補あり | `other.kind:place_clay_on_unused_farmyard`、`other.kind:take_clay_from_space`、`trigger:after_farmyard_space_used` | 言及あり |
| A041 | bga_checked | 不足候補あり | `trigger:after_upgrade_fireplace` | 言及あり |
| A043 | bga_checked | 不足候補あり | `trigger:after_stable_construction` | 言及あり |
| A044 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A045 | bga_checked | 不足候補あり | `trigger:after_renovation` | 言及あり |
| A046 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A048 | bga_checked | 不足候補あり | `trigger:after_wood_gain` | 言及あり |
| A053 | bga_checked | 不足候補あり | `predicate:resources_gained_in_work_phase_at_least`、`trigger:round_end` | 言及あり |
| A055 | partial | 照合済み項目に不足なし | — | 言及あり |
| A056 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A057 | bga_checked | 不足候補あり | `predicate:unused_farmyard_spaces_at_least` | 言及あり |
| A058 | bga_checked | 不足候補あり | `other.kind:take_vegetable_from_one_field`、`predicate:round_in`、`trigger:round_end` | 言及あり |
| A059 | bga_checked | 不足候補あり | `trigger:after_harvest_vegetable_gain` | 言及あり |
| A060 | needs_resolution | 効果の定義なし | — | 言及あり |
| A061 | bga_checked | 不足候補あり | `other.kind:bake_single_grain` | 言及あり |
| A064 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| A065 | bga_checked | 不足候補あり | `predicate:sow_unconditional`、`trigger:before_sow` | 言及あり |
| A069 | bga_checked | 照合済み項目に不足なし | — | — |
| A070 | bga_checked | 不足候補あり | `other.kind:move_field_good_to_supply`、`trigger:round_end` | 言及あり |
| A071 | needs_resolution | 効果の定義なし | — | 言及あり |
| A072 | bga_checked | 不足候補あり | `other.kind:add_good_to_single_crop_type_fields` | 言及あり |
| A073 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:farmyard_unused_became_used` | 言及あり |
| A074 | bga_checked | 不足候補あり | `predicate:stables_built_on_own_turn`、`trigger:after_stables_built` | 言及あり |
| A076 | bga_checked | 不足候補あり | `trigger:work_phase_start` | 言及あり |
| A079 | bga_checked | 不足候補あり | `predicate:sow_unconditional`、`predicate:vegetables_planted`、`trigger:after_sow` | 言及あり |
| A081 | bga_checked | 不足候補あり | `other.kind:move_all_goods_on_card_to_supply`、`other.kind:stack_goods_on_card`、`predicate:round_in` | 言及あり |
| A082 | bga_checked | 不足候補あり | `other.kind:take_good_from_accumulation` | 言及あり |
| A083 | bga_checked | 不足候補あり | `other.kind:place_animals_on_fenced_pasture`、`predicate:new_pasture_created` | 言及あり |
| A084 | bga_checked | 不足候補あり | `other.kind:breed_animal`、`trigger:round_end` | 言及あり |
| A086 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| A089 | needs_resolution | 不足候補あり | `predicate:round_space_has_marker` | 言及あり |
| A092 | needs_resolution | 効果の定義なし | — | 言及あり |
| A093 | bga_checked | 不足候補あり | `operation:grant_action`、`trigger:after_room_construction` | 言及あり |
| A094 | needs_resolution | 不足候補あり | `other.kind:place_unplaced_person`、`predicate:sow_unconditional`、`trigger:sow_action_declined` | 言及あり |
| A096 | bga_checked | 不足候補あり | `operation:grant_action`、`trigger:stone_accumulation_space_revealed` | 言及あり |
| A097 | needs_resolution | 不足候補あり | `other.kind:play_occupation_without_cost`、`trigger:before_bake_bread` | 言及あり |
| A100 | bga_checked | 不足候補あり | `predicate:persons_returned_from_accumulation_at_least`、`trigger:round_end` | 言及あり |
| A102 | bga_checked | 不足候補あり | `other.kind:stack_goods_on_card`、`other.kind:take_top_good_from_card` | 言及あり |
| A103 | needs_resolution | 効果の定義なし | — | 言及あり |
| A105 | bga_checked | 不足候補あり | `trigger:after_field_gained` | 言及あり |
| A107 | bga_checked | 不足候補あり | `predicate:accumulation_exactly`、`predicate:own_placement_index_this_round` | 言及あり |
| A108 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A111 | bga_checked | 不足候補あり | `other.kind:take_all_goods_from_round_space`、`trigger:after_room_construction` | 言及あり |
| A113 | bga_checked | 不足候補あり | `other.kind:add_good_to_matching_fields` | 言及あり |
| A114 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| A120 | bga_checked | 不足候補あり | `trigger:after_renovation` | 言及あり |
| A123 | bga_checked | 不足候補あり | `trigger:after_room_construction` | 言及あり |
| A124 | bga_checked | 不足候補あり | `predicate:round_space_in`、`trigger:before_worker_space` | 言及あり |
| A126 | bga_checked | 不足候補あり | `predicate:round_in`、`trigger:before_worker_space` | 言及あり |
| A127 | bga_checked | 不足候補あり | `other.kind:remove_person_if_no_housing`、`predicate:round_in`、`trigger:round_end` | 言及あり |
| A129 | bga_checked | 不足候補あり | `other.kind:use_other_space_with_same_person` | 言及あり |
| A130 | bga_checked | 不足候補あり | `other.kind:reuse_second_person_space` | 言及あり |
| A131 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:has_improvement` | 言及あり |
| A134 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A136 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A137 | bga_checked | 不足候補あり | `other.kind:take_from_other_accumulation` | 言及あり |
| A138 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A139 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| A141 | bga_checked | 不足候補あり | `trigger:round_end` | 言及あり |
| A142 | bga_checked | 不足候補あり | `other.kind:choice`、`predicate:reed_taken_at_least` | 言及あり |
| A144 | bga_checked | 不足候補あり | `other.kind:place_rewards_on_card` | 言及あり |
| A146 | bga_checked | 不足候補あり | `predicate:food_taken_in` | 言及あり |
| A147 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A148 | bga_checked | 不足候補あり | `other.kind:move_card_animals_to_fields` | 言及あり |
| A150 | bga_checked | 不足候補あり | `other.kind:choice`、`predicate:other_player_only` | 言及あり |
| A154 | bga_checked | 不足候補あり | `predicate:other_player_only`、`predicate:sow_unconditional`、`trigger:before_sow` | 言及あり |
| A156 | bga_checked | 不足候補あり | `other.kind:gain_from_other_supply` | 言及あり |
| A158 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A159 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A160 | bga_checked | 不足候補あり | `predicate:other_player_only` | 言及あり |
| A161 | bga_checked | 不足候補あり | `predicate:same_good_already_taken_this_work_phase` | 言及あり |
| A162 | bga_checked | 不足候補あり | `other.kind:combine_reed_bank_and_clay_pit` | — |
| A163 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A164 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| A165 | bga_checked | 不足候補あり | `other.kind:free_breeding_if_room`、`predicate:round_in`、`trigger:round_end` | 言及あり |
| A166 | bga_checked | 不足候補あり | `trigger:harvest_end` | 今回適用 |
| A167 | bga_checked | 不足候補あり | `predicate:stables_at_least`、`trigger:after_stable_construction` | 今回適用 |
| B001 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| B004 | needs_resolution | 効果の定義なし | — | 言及あり |
| B011 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B012 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B014 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:round_lte` | 言及あり |
| B018 | bga_checked | 不足候補あり | `operation:plow_field`、`other.kind:place_field_on_round_space`、`predicate:round_space_has_marker` | 言及あり |
| B020 | bga_checked | 不足候補あり | `operation:plow_field`、`predicate:round_space_has_marker` | 言及あり |
| B022 | needs_resolution | 不足候補あり | `predicate:family_size_lte` | 言及あり |
| B023 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:round_lte` | 言及あり |
| B024 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B025 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| B027 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`trigger:on_build_room_stable_fence` | 言及あり |
| B028 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`trigger:on_use_forest_accumulation` | 言及あり |
| B029 | needs_resolution | 不足候補あり | `trigger:on_use_lesson_and_major_improvement` | 言及あり |
| B030 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`trigger:on_build_fence` | 言及あり |
| B031 | needs_resolution | 不足候補あり | `predicate:has_pottery_or_upgrade` | 言及あり |
| B032 | needs_resolution | 不足候補あり | `predicate:has_grain_field`、`trigger:any_time` | 言及あり |
| B034 | needs_resolution | 不足候補あり | `predicate:no_livestock`、`trigger:first_time_all_livestock_fed_from_accumulation` | 言及あり |
| B035 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| B038 | needs_resolution | 不足候補あり | `predicate:round_lte` | 言及あり |
| B039 | needs_resolution | 不足候補あり | `predicate:occupation_count_gte`、`trigger:each_field_phase` | 言及あり |
| B040 | needs_resolution | 不足候補あり | `predicate:occupation_count_gte`、`trigger:on_use_fishing_or_reed_accumulation` | 言及あり |
| B041 | bga_checked | 照合済み項目に不足なし | — | — |
| B042 | needs_resolution | 不足候補あり | `other.kind:grant_public_action_space`、`predicate:round_in`、`predicate:space_is` | 言及あり |
| B043 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| B044 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| B045 | bga_checked | 不足候補あり | `predicate:vegetable_field_count` | — |
| B046 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| B051 | bga_checked | 不足候補あり | `predicate:round_in` | 言及あり |
| B052 | needs_resolution | 不足候補あり | `predicate:custom` | 言及あり |
| B053 | bga_checked | 不足候補あり | `other.kind:choice`、`trigger:round_end` | 言及あり |
| B056 | needs_resolution | 不足候補あり | `predicate:custom`、`predicate:worker_on_space` | 言及あり |
| B059 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B063 | bga_checked | 不足候補あり | `trigger:before_worker_space` | 言及あり |
| B065 | needs_resolution | 不足候補あり | `predicate:custom` | 言及あり |
| B067 | bga_checked | 不足候補あり | `trigger:before_bake_bread` | 言及あり |
| B069 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B070 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B072 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B074 | bga_checked | 不足候補あり | `predicate:resource_in_hand` | 言及あり |
| B075 | bga_checked | 不足候補あり | `trigger:before_play_improvement` | 言及あり |
| B076 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B078 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B079 | bga_checked | 不足候補あり | `trigger:on_any_player_take_accumulation` | 言及あり |
| B080 | bga_checked | 不足候補あり | `trigger:any_time` | 言及あり |
| B081 | bga_checked | 不足候補あり | `trigger:work_phase_start` | 言及あり |
| B082 | bga_checked | 不足候補あり | `trigger:harvest_end` | 言及あり |
| B083 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B084 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B085 | bga_checked | 不足候補あり | `trigger:on_build_stable` | 言及あり |
| B086 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B088 | bga_checked | 不足候補あり | `operation:grant_action`、`operation:renovate` | 言及あり |
| B089 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B092 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:is_cumulative_space`、`predicate:round_at_least` | 言及あり |
| B093 | bga_checked | 不足候補あり | `operation:grant_action`、`other.kind:<unspecified>` | — |
| B094 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:is_action_space` | 言及あり |
| B096 | bga_checked | 不足候補あり | `operation:grant_action`、`other.kind:<unspecified>`、`predicate:round_is_odd`、`predicate:wood_on_this_round_space` | — |
| B100 | bga_checked | 不足候補あり | `trigger:game_end_scoring` | 言及あり |
| B101 | bga_checked | 不足候補あり | `predicate:any_player_has_card`、`trigger:harvest` | 言及あり |
| B103 | bga_checked | 不足候補あり | `predicate:declined_improvement`、`trigger:after_improvement_declined` | 言及あり |
| B104 | bga_checked | 不足候補あり | `predicate:has_sheep_on_farm`、`trigger:any_time` | 言及あり |
| B109 | bga_checked | 不足候補あり | `predicate:pay_wood`、`trigger:on_play_occupation` | 言及あり |
| B110 | bga_checked | 不足候補あり | `predicate:has_stone_in_stock`、`predicate:round_is`、`trigger:setup_phase_end` | 言及あり |
| B111 | bga_checked | 不足候補あり | `predicate:not_renovation_from_wood`、`predicate:not_stone_room`、`predicate:room_type_is`、`trigger:build_room` | 言及あり |
| B112 | bga_checked | 不足候補あり | `predicate:is_most_recently_revealed_action_space` | 言及あり |
| B113 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| B115 | bga_checked | 不足候補あり | `trigger:continuous`、`trigger:sow` | 言及あり |
| B116 | bga_checked | 不足候補あり | `trigger:reed_bed_cumulative_space_receives_reed` | 言及あり |
| B119 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:wood_on_this_round_space` | 言及あり |
| B120 | bga_checked | 不足候補あり | `predicate:is_action_space_above_most_recent_round_space_card` | 言及あり |
| B124 | needs_resolution | 不足候補あり | `predicate:new_pasture_created` | 言及あり |
| B127 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:round_in` | 言及あり |
| B129 | needs_resolution | 不足候補あり | `other.kind:ignore_occupation` | 言及あり |
| B130 | bga_checked | 不足候補あり | `other.kind:use_other_space_with_same_person` | 言及あり |
| B133 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B134 | bga_checked | 不足候補あり | `predicate:round_in`、`trigger:after_renovation` | 言及あり |
| B136 | needs_resolution | 不足候補あり | `other.kind:award_most_rooms_bonus` | 言及あり |
| B137 | needs_resolution | 不足候補あり | `other.kind:stack_goods_on_card`、`predicate:round_space_in` | 言及あり |
| B138 | needs_resolution | 不足候補あり | `trigger:before_worker_space` | 言及あり |
| B139 | needs_resolution | 不足候補あり | `predicate:board_wood_empty`、`predicate:round_in`、`trigger:round_end` | 言及あり |
| B140 | needs_resolution | 不足候補あり | `predicate:farmyard_goods_placed`、`trigger:after_work_phase` | 言及あり |
| B141 | bga_checked | 不足候補あり | `other.kind:choice`、`other.kind:count_as_field` | 言及あり |
| B145 | bga_checked | 不足候補あり | `other.kind:substitute_reed_with_wood`、`predicate:build_room_or_renovate`、`trigger:after_event` | 言及あり |
| B146 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B147 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B148 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| B149 | bga_checked | 不足候補あり | `other.kind:remove_stables` | 言及あり |
| B150 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B152 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B155 | bga_checked | 不足候補あり | `other.kind:use_cumulative_space_food`、`trigger:pay_occupation_cost` | 言及あり |
| B156 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B157 | bga_checked | 不足候補あり | `other.kind:pay_animal`、`other.kind:place_food_on_future_rounds`、`trigger:anytime` | 言及あり |
| B158 | bga_checked | 不足候補あり | `predicate:both_cumulative_spaces_used`、`trigger:end_of_work_phase` | 言及あり |
| B161 | bga_checked | 不足候補あり | `predicate:unused_cumulative_space_goods_ge_5`、`trigger:your_turn_in_work_phase` | 言及あり |
| B162 | bga_checked | 不足候補あり | `other.kind:bonus_for_stored_wood`、`predicate:stored_exact_wood`、`trigger:store_from_cumulative_space` | 言及あり |
| B163 | bga_checked | 不足候補あり | `predicate:only_owner_with_two_room_house` | 言及あり |
| B164 | bga_checked | 不足候補あり | `other.kind:place_sheep_on_future_rounds` | — |
| B165 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B166 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B167 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| B168 | bga_checked | 不足候補あり | `other.kind:gain_animals_in_stabled_pastures`、`trigger:renovate` | 言及あり |
| C001 | bga_checked | 不足候補あり | `other.kind:rebuild_fences` | 言及あり |
| C003 | needs_resolution | 不足候補あり | `other.kind:place_unplaced_person` | 言及あり |
| C009 | needs_resolution | 不足候補あり | `other.kind:buy_animal` | 言及あり |
| C010 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C011 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C012 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C016 | bga_checked | 不足候補あり | `other.kind:build_fences_now` | 言及あり |
| C018 | needs_resolution | 不足候補あり | `other.kind:discard_field_goods_plow_one`、`predicate:cultivated_fields_at_least` | 言及あり |
| C021 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:has_empty_room`、`trigger:stone_accumulation_space_revealed` | 言及あり |
| C022 | bga_checked | 不足候補あり | `other.kind:recall_first_placed_person` | 言及あり |
| C023 | bga_checked | 不足候補あり | `other.kind:use_two_spaces_one_person` | 言及あり |
| C024 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| C027 | bga_checked | 不足候補あり | `other.kind:buy_major_via_minor_action` | 言及あり |
| C029 | bga_checked | 不足候補あり | `predicate:resource_count` | 言及あり |
| C030 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C034 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C035 | bga_checked | 不足候補あり | `predicate:occupations_played_count` | 言及あり |
| C036 | bga_checked | 不足候補あり | `predicate:occupations_played_count`、`trigger:after_brick_accumulation_used` | 言及あり |
| C037 | bga_checked | 不足候補あり | `predicate:round_number`、`trigger:field_placed` | 言及あり |
| C038 | bga_checked | 不足候補あり | `predicate:exact_sheep_count` | 言及あり |
| C039 | bga_checked | 不足候補あり | `predicate:accumulation_space_name`、`predicate:occupations_played_count`、`trigger:accumulation_space_used` | — |
| C040 | needs_resolution | 不足候補あり | `predicate:cost_paid_with`、`predicate:occupations_played_count` | 言及あり |
| C042 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:action_space_name`、`trigger:action_space_used` | 言及あり |
| C043 | bga_checked | 不足候補あり | `trigger:major_improvement_built` | 言及あり |
| C044 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C045 | bga_checked | 不足候補あり | `predicate:action_space_name`、`trigger:action_space_used` | 言及あり |
| C046 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| C048 | bga_checked | 不足候補あり | `predicate:occupations_played_count`、`trigger:unused_farm_space_used` | 言及あり |
| C050 | bga_checked | 不足候補あり | `predicate:pastures_count`、`predicate:stables_count`、`trigger:any_time` | 言及あり |
| C051 | needs_resolution | 不足候補あり | `other.kind:tax_space_use`、`predicate:other_player_only` | 言及あり |
| C052 | bga_checked | 不足候補あり | `predicate:has_improvement` | 言及あり |
| C053 | needs_resolution | 不足候補あり | `predicate:cooking_conversion_goods`、`trigger:after_cooking_conversion` | 言及あり |
| C054 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C056 | needs_resolution | 不足候補あり | `other.kind:build_stable_alternate_cost`、`trigger:after_stable_built` | 言及あり |
| C057 | needs_resolution | 不足候補あり | `predicate:field_vegetable_stacked` | 言及あり |
| C058 | needs_resolution | 不足候補あり | `other.kind:conditional_gain_after_use` | 言及あり |
| C060 | needs_resolution | 不足候補あり | `other.kind:build_improvement`、`predicate:has_improvement` | 言及あり |
| C061 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C062 | needs_resolution | 不足候補あり | `other.kind:cooking_double_food` | 言及あり |
| C065 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C069 | needs_resolution | 不足候補あり | `other.kind:field_internal_exchange`、`trigger:anytime` | 言及あり |
| C070 | needs_resolution | 不足候補あり | `other.kind:become_vegetable_field`、`predicate:harvested_from`、`trigger:harvest_field` | 言及あり |
| C071 | needs_resolution | 効果の定義なし | — | 言及あり |
| C073 | bga_checked | 不足候補あり | `predicate:round_in`、`predicate:round_number`、`predicate:sow_unconditional`、`trigger:after_sow` | 言及あり |
| C078 | needs_resolution | 効果の定義なし | — | 言及あり |
| C080 | bga_checked | 不足候補あり | `trigger:after_field_gained` | 言及あり |
| C081 | needs_resolution | 効果の定義なし | — | 言及あり |
| C084 | needs_resolution | 効果の定義なし | — | 言及あり |
| C085 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C086 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C087 | needs_resolution | 効果の定義なし | — | 言及あり |
| C088 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C089 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C093 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C094 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C095 | bga_checked | 不足候補あり | `other.kind:build_improvement` | 言及あり |
| C096 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C097 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C098 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C099 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C100 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C101 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C102 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C103 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C104 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| C105 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C108 | needs_resolution | 効果の定義なし | — | 言及あり |
| C109 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C110 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| C114 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| C117 | needs_resolution | 不足候補あり | `predicate:raw_text` | 言及あり |
| C118 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C119 | bga_checked | 不足候補あり | `trigger:after_renovation` | 言及あり |
| C121 | needs_resolution | 不足候補あり | `predicate:action_space_used` | 言及あり |
| C122 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C123 | needs_resolution | 不足候補あり | `predicate:house_type` | 言及あり |
| C124 | needs_resolution | 不足候補あり | `other.kind:pay_for_resource`、`predicate:harvest_number` | 言及あり |
| C125 | needs_resolution | 不足候補あり | `other.kind:place_worker_on_accumulation_space` | 言及あり |
| C126 | needs_resolution | 不足候補あり | `other.kind:pay_for_resource`、`predicate:action_space_used` | 言及あり |
| C127 | needs_resolution | 不足候補あり | `other.kind:family_growth_without_room` | 言及あり |
| C128 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C129 | needs_resolution | 不足候補あり | `other.kind:family_growth_without_room`、`other.kind:use_action_space_even_if_occupied` | 言及あり |
| C130 | needs_resolution | 不足候補あり | `predicate:action_space_used` | 言及あり |
| C132 | needs_resolution | 不足候補あり | `other.kind:place_wood_from_supply_on_rooms`、`predicate:renovation_to_stone_house` | 言及あり |
| C133 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C134 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| C135 | needs_resolution | 不足候補あり | `predicate:rounds_remaining` | 言及あり |
| C136 | needs_resolution | 不足候補あり | `predicate:rounds_remaining` | 言及あり |
| C137 | needs_resolution | 不足候補あり | `predicate:improvement_is_baking` | 言及あり |
| C139 | needs_resolution | 不足候補あり | `trigger:any_time` | 言及あり |
| C143 | needs_resolution | 不足候補あり | `other.kind:buy_stone` | 言及あり |
| C145 | needs_resolution | 不足候補あり | `predicate:other_of_pair_occupied` | 言及あり |
| C146 | needs_resolution | 不足候補あり | `other.kind:move_resource_pair_to_supply`、`other.kind:place_resource_pairs_on_improvements`、`predicate:other_player_only`、`trigger:after_renovation` | 言及あり |
| C149 | needs_resolution | 不足候補あり | `other.kind:build_room_with_discount`、`predicate:other_player_only`、`predicate:room_type_is`、`trigger:after_renovation` | 言及あり |
| C150 | needs_resolution | 不足候補あり | `other.kind:reuse_neighbor_used_space`、`predicate:right_neighbor_last_used`、`trigger:your_turn_in_work_phase` | 言及あり |
| C151 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:other_player_only` | 言及あり |
| C153 | needs_resolution | 効果が空 | — | 言及あり |
| C154 | needs_resolution | 効果が空 | — | 言及あり |
| C155 | needs_resolution | 効果が空 | — | 言及あり |
| C156 | needs_resolution | 効果が空 | — | 言及あり |
| C157 | needs_resolution | 効果が空 | — | 言及あり |
| C158 | needs_resolution | 効果が空 | — | 言及あり |
| C159 | needs_resolution | 効果が空 | — | 言及あり |
| C160 | needs_resolution | 効果が空 | — | 言及あり |
| C161 | needs_resolution | 効果が空 | — | 言及あり |
| C162 | needs_resolution | 効果が空 | — | 言及あり |
| C163 | needs_resolution | 効果が空 | — | 言及あり |
| C164 | needs_resolution | 効果が空 | — | 言及あり |
| C165 | needs_resolution | 効果が空 | — | 言及あり |
| C166 | needs_resolution | 効果が空 | — | 言及あり |
| C167 | needs_resolution | 効果が空 | — | 言及あり |
| C168 | needs_resolution | 効果が空 | — | 言及あり |
| D001 | needs_resolution | 不足候補あり | `operation:plow_field`、`predicate:raw_text` | 言及あり |
| D002 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| D003 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| D008 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D009 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| D010 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:rooms_exceed_people`、`trigger:round_end` | 言及あり |
| D011 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| D013 | needs_resolution | 効果の定義なし | — | 言及あり |
| D014 | needs_resolution | 効果の定義なし | — | 言及あり |
| D015 | bga_checked | 不足候補あり | `trigger:after_room_construction` | 言及あり |
| D017 | bga_checked | 不足候補あり | `operation:plow_field`、`predicate:sow_unconditional`、`trigger:before_sow` | 言及あり |
| D018 | needs_resolution | 効果の定義なし | — | 言及あり |
| D019 | bga_checked | 不足候補あり | `operation:plow_field` | 言及あり |
| D021 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:declined_improvement`、`predicate:has_empty_room`、`trigger:after_improvement_declined` | 言及あり |
| D022 | needs_resolution | 効果の定義なし | `predicate:raw_text` | 言及あり |
| D023 | needs_resolution | 効果の定義なし | — | 言及あり |
| D024 | needs_resolution | 効果の定義なし | — | 言及あり |
| D025 | needs_resolution | 効果の定義なし | — | 言及あり |
| D027 | needs_resolution | 効果の定義なし | — | 言及あり |
| D029 | needs_resolution | 効果の定義なし | — | 言及あり |
| D031 | needs_resolution | 効果の定義なし | — | 言及あり |
| D033 | needs_resolution | 効果の定義なし | `predicate:raw_text` | 言及あり |
| D036 | needs_resolution | 効果の定義なし | `predicate:raw_text` | 言及あり |
| D039 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D040 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D041 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D042 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D044 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D045 | needs_resolution | 効果の定義なし | — | 言及あり |
| D046 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D047 | bga_checked | 照合済み項目に不足なし | — | — |
| D048 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D049 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D051 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D052 | bga_checked | 不足候補あり | `trigger:round_end` | 言及あり |
| D053 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D055 | needs_resolution | 効果の定義なし | — | 言及あり |
| D056 | needs_resolution | 効果の定義なし | — | 言及あり |
| D057 | bga_checked | 照合済み項目に不足なし | — | — |
| D058 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D059 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D060 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D064 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D066 | bga_checked | 不足候補あり | `trigger:before_bake_bread` | 言及あり |
| D067 | needs_resolution | 効果の定義なし | — | 言及あり |
| D068 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D069 | needs_resolution | 効果の定義なし | `predicate:custom` | 言及あり |
| D071 | needs_resolution | 不足候補あり | `other.kind:choice`、`predicate:raw_text` | 言及あり |
| D072 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D073 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D074 | needs_resolution | 不足候補あり | `other.kind:discount_cost` | 言及あり |
| D075 | needs_resolution | 不足候補あり | `other.kind:count_as_field` | 言及あり |
| D076 | needs_resolution | 不足候補あり | `predicate:resource_count` | 言及あり |
| D077 | needs_resolution | 不足候補あり | `trigger:after_renovation` | 言及あり |
| D078 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| D079 | bga_checked | 不足候補あり | `predicate:round_in`、`trigger:round_end` | 言及あり |
| D080 | needs_resolution | 不足候補あり | `predicate:raw_text` | 言及あり |
| D082 | needs_resolution | 不足候補あり | `other.kind:substitute_cost` | 言及あり |
| D083 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D085 | needs_resolution | 不足候補あり | `other.kind:grant_residence_slot` | 言及あり |
| D086 | needs_resolution | 不足候補あり | `other.kind:capacity` | 言及あり |
| D087 | needs_resolution | 不足候補あり | `other.kind:grant_action` | 言及あり |
| D088 | needs_resolution | 不足候補あり | `other.kind:substitute_cost` | 言及あり |
| D089 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D091 | needs_resolution | 不足候補あり | `other.kind:choice`、`other.kind:move_all_goods_on_card_to_supply`、`predicate:round_space_has_marker` | 言及あり |
| D092 | needs_resolution | 不足候補あり | `other.kind:allow_family_member_to_act`、`predicate:has_empty_room`、`predicate:round_number` | 言及あり |
| D093 | needs_resolution | 不足候補あり | `other.kind:choice`、`trigger:after_work_phase` | 言及あり |
| D094 | needs_resolution | 不足候補あり | `other.kind:place_unplaced_person`、`predicate:worker_on_space`、`trigger:after_room_construction` | 言及あり |
| D095 | needs_resolution | 不足候補あり | `other.kind:build_improvement`、`other.kind:substitute_cost` | 言及あり |
| D096 | needs_resolution | 不足候補あり | `trigger:after_room_construction` | 言及あり |
| D097 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D098 | needs_resolution | 不足候補あり | `other.kind:take_from_accumulations`、`trigger:before_final_harvest` | 言及あり |
| D099 | needs_resolution | 不足候補あり | `other.kind:stack_goods_on_card`、`predicate:round_number`、`trigger:after_final_harvest` | 言及あり |
| D101 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D102 | needs_resolution | 不足候補あり | `other.kind:choice`、`trigger:round_end` | 言及あり |
| D103 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D104 | needs_resolution | 不足候補あり | `trigger:after_field_gained` | 言及あり |
| D106 | needs_resolution | 効果の定義なし | — | 言及あり |
| D107 | needs_resolution | 不足候補あり | `other.kind:choice`、`trigger:round_end` | 言及あり |
| D108 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| D110 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D111 | needs_resolution | 不足候補あり | `trigger:after_renovation` | 言及あり |
| D113 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D114 | needs_resolution | 効果の定義なし | — | 言及あり |
| D115 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| D116 | needs_resolution | 不足候補あり | `other.kind:move_all_goods_on_card_to_supply`、`trigger:stone_accumulation_space_revealed` | 言及あり |
| D117 | bga_checked | 不足候補あり | `other.kind:substitute_cost` | 言及あり |
| D119 | needs_resolution | 不足候補あり | `other.kind:choice`、`trigger:before_worker_space` | 言及あり |
| D121 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D122 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D123 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D124 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D125 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D126 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D127 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D128 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D129 | needs_resolution | 不足候補あり | `operation:grant_action`、`predicate:resource_count_of_owner_at_least`、`trigger:on_harvest` | — |
| D130 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D132 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D134 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D135 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D136 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| D137 | needs_resolution | 不足候補あり | `predicate:action_space_name` | 言及あり |
| D138 | needs_resolution | 不足候補あり | `predicate:accumulation_space_has_exactly_one`、`predicate:action_space_name` | 言及あり |
| D139 | needs_resolution | 不足候補あり | `predicate:action_space_name`、`trigger:on_other_player_action` | 言及あり |
| D140 | needs_resolution | 不足候補あり | `predicate:accumulation_resource_count_at_least`、`trigger:on_take_from_accumulation` | 言及あり |
| D141 | needs_resolution | 不足候補あり | `predicate:action_space_name` | 言及あり |
| D142 | needs_resolution | 不足候補あり | `predicate:accumulation_space_unoccupied`、`predicate:occupies_accumulation_space`、`trigger:end_of_work_phase` | 言及あり |
| D143 | needs_resolution | 不足候補あり | `predicate:accumulation_has_at_least_3_of_non_wood_resource`、`trigger:on_take_from_accumulation` | 言及あり |
| D145 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D146 | needs_resolution | 不足候補あり | `predicate:accumulation_resource_count_at_least`、`trigger:on_take_from_accumulation` | 言及あり |
| D147 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:action_space_name` | 言及あり |
| D148 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| D149 | needs_resolution | 不足候補あり | `predicate:action_space_name`、`trigger:on_other_player_action` | 言及あり |
| D150 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:action_type`、`predicate:person_is_second_placed_this_round` | 言及あり |
| D151 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:action_space_name` | 言及あり |
| D152 | needs_resolution | 不足候補あり | `predicate:occupation_played_after_this`、`trigger:on_play_occupation` | 言及あり |
| D153 | needs_resolution | 効果の定義なし | — | 言及あり |
| D154 | needs_resolution | 効果の定義なし | — | 言及あり |
| D156 | needs_resolution | 効果の定義なし | — | 言及あり |
| D157 | needs_resolution | 効果の定義なし | — | 言及あり |
| D159 | needs_resolution | 効果の定義なし | — | 言及あり |
| D161 | needs_resolution | 効果の定義なし | — | 言及あり |
| D162 | needs_resolution | 効果の定義なし | — | 言及あり |
| D164 | needs_resolution | 効果の定義なし | — | 言及あり |
| D165 | needs_resolution | 不足候補あり | `predicate:action_space_is_animal_accumulation`、`predicate:owner_occupies_space_adjacent_to_used_space` | 言及あり |
| D167 | needs_resolution | 効果の定義なし | — | 言及あり |
| E002 | needs_resolution | 不足候補あり | `operation:renovate` | 言及あり |
| E003 | bga_checked | 不足候補あり | `other.kind:return_person_from_space`、`predicate:worker_on_space` | 言及あり |
| E004 | bga_checked | 不足候補あり | `other.kind:discard_field_grain` | 言及あり |
| E005 | bga_checked | 不足候補あり | `other.kind:take_from_accumulations` | 言及あり |
| E009 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| E010 | bga_checked | 不足候補あり | `other.kind:move_person_to_unoccupied_space_and_act`、`predicate:round_in`、`predicate:worker_on_space`、`trigger:after_work_phase` | 言及あり |
| E011 | bga_checked | 不足候補あり | `predicate:pasture_adjacent_to_house` | 言及あり |
| E012 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E013 | bga_checked | 不足候補あり | `operation:grant_action` | 言及あり |
| E014 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:all_other_players_more_family`、`trigger:any_time` | 言及あり |
| E015 | bga_checked | 不足候補あり | `operation:grant_action`、`trigger:on_use_wood_accumulation` | 言及あり |
| E016 | bga_checked | 不足候補あり | `other.kind:free_outer_edge_fences` | 言及あり |
| E017 | bga_checked | 不足候補あり | `operation:plow_field`、`other.kind:reduce_sown_goods`、`trigger:before_sow` | 言及あり |
| E020 | bga_checked | 不足候補あり | `operation:plow_field`、`predicate:worker_on_space`、`trigger:after_work_phase` | 言及あり |
| E021 | needs_resolution | 不足候補あり | `other.kind:ignore_occupation` | 言及あり |
| E022 | needs_resolution | 不足候補あり | `operation:grant_action`、`other.kind:place_food_on_card`、`trigger:round_end` | 言及あり |
| E023 | bga_checked | 不足候補あり | `operation:grant_action`、`trigger:after_work_phase` | 言及あり |
| E025 | bga_checked | 不足候補あり | `other.kind:run_field_phase` | 言及あり |
| E028 | bga_checked | 不足候補あり | `operation:grant_action`、`predicate:round_space_has_marker` | — |
| E029 | bga_checked | 効果が空 | `predicate:worker_on_space` | 言及あり |
| E030 | needs_resolution | 不足候補あり | `other.kind:newborn_food_requirement` | 言及あり |
| E033 | bga_checked | 不足候補あり | `other.kind:disable_one_stable_pasture`、`predicate:fenced_stable_count` | 言及あり |
| E036 | bga_checked | 不足候補あり | `other.kind:require_empty_pasture` | 言及あり |
| E037 | needs_resolution | 不足候補あり | `predicate:animal_count_at_most` | 言及あり |
| E039 | bga_checked | 不足候補あり | `other.kind:choice` | 言及あり |
| E040 | bga_checked | 不足候補あり | `other.kind:stack_goods_on_card`、`other.kind:take_top_good_from_card` | 言及あり |
| E041 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E042 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E043 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E044 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E046 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E047 | needs_resolution | 不足候補あり | `trigger:after_wood_gain` | 言及あり |
| E048 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E049 | bga_checked | 不足候補あり | `predicate:wood_rooms_built_at_least`、`trigger:after_room_construction` | 言及あり |
| E050 | bga_checked | 不足候補あり | `trigger:after_sow` | 言及あり |
| E053 | needs_resolution | 不足候補あり | `predicate:animal_is`、`predicate:not_harvest_breeding`、`trigger:after_animal_acquisition` | 言及あり |
| E054 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E055 | needs_resolution | 不足候補あり | `predicate:space_is`、`trigger:on_use_fishing_or_reed_accumulation` | 言及あり |
| E057 | needs_resolution | 不足候補あり | `predicate:grain_converted_at_least` | 言及あり |
| E058 | needs_resolution | 不足候補あり | `other.kind:skip_field_and_breeding_for_food` | 言及あり |
| E059 | needs_resolution | 不足候補あり | `trigger:on_use_day_laborer` | 言及あり |
| E062 | needs_resolution | 不足候補あり | `operation:grant_action`、`predicate:all_other_players_have_unplaced_people`、`predicate:has_improvement`、`trigger:your_turn_in_work_phase` | 言及あり |
| E063 | needs_resolution | 不足候補あり | `operation:grant_action`、`trigger:before_bake_bread` | 言及あり |
| E064 | needs_resolution | 不足候補あり | `operation:grant_action`、`trigger:before_bake_bread` | 言及あり |
| E065 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E066 | needs_resolution | 不足候補あり | `predicate:action_space_is`、`predicate:is_cumulative_space`、`trigger:other_player_action` | 言及あり |
| E067 | needs_resolution | 不足候補あり | `predicate:space_is`、`trigger:on_use_grain_utilization` | 言及あり |
| E068 | needs_resolution | 不足候補あり | `predicate:field_is`、`predicate:harvested_last_wood` | 言及あり |
| E069 | needs_resolution | 不足候補あり | `operation:plow_field`、`predicate:field_is`、`predicate:harvested_last_vegetable` | 言及あり |
| E070 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`trigger:when_last_crop_removed_from_card` | 言及あり |
| E071 | bga_checked | 不足候補あり | `predicate:field_adjacent_to_pasture`、`trigger:after_sow` | 言及あり |
| E072 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:harvested_this_card_at_least` | 言及あり |
| E075 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E076 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E077 | bga_checked | 不足候補あり | `predicate:takes_reed_or_stone_from_space` | 言及あり |
| E078 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E079 | bga_checked | 不足候補あり | `predicate:sown_at_least_one_field`、`trigger:after_sow` | 言及あり |
| E080 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E081 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:user_is_not_owner`、`trigger:on_use_this_card` | 言及あり |
| E082 | bga_checked | 照合済み項目に不足なし | — | 言及あり |
| E083 | bga_checked | 不足候補あり | `predicate:unfenced_stable_without_animal`、`trigger:breeding_phase_start` | 言及あり |
| E084 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:has_sheep`、`trigger:harvest_breeding` | 言及あり |
| E085 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:animal_is`、`trigger:check_card_becomes_room`、`trigger:convert_animal_to_food` | 言及あり |
| E086 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`trigger:any_time` | 言及あり |
| E088 | bga_checked | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E089 | bga_checked | 不足候補あり | `predicate:occupation_count_is`、`trigger:after_play_occupation` | 言及あり |
| E090 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:offspring_at_least`、`trigger:breeding` | 言及あり |
| E092 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:house_has_exactly_2_rooms`、`predicate:house_surrounded_by_4_fields`、`trigger:use_family_growth` | 言及あり |
| E093 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:no_unused_farm_spaces`、`trigger:first_turn_of_round` | 言及あり |
| E094 | bga_checked | 不足候補あり | `operation:renovate`、`other.kind:<unspecified>` | 言及あり |
| E095 | bga_checked | 不足候補あり | `operation:grant_action`、`other.kind:<unspecified>`、`trigger:other_player_uses_grain_seeds` | 言及あり |
| E096 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`trigger:round_1_work_phase_start` | 言及あり |
| E097 | bga_checked | 不足候補あり | `other.kind:<unspecified>`、`predicate:occupation_count_is` | 言及あり |
| E098 | bga_checked | 不足候補あり | `predicate:is_first_occupation` | 言及あり |
| E099 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E100 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E101 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E102 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E103 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E104 | 仕様ファイルなし | 仕様ファイルなし | — | — |
| E105 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E106 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E108 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E109 | 仕様ファイルなし | 仕様ファイルなし | — | 言及あり |
| E112 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:harvesting_grain_field` | 言及あり |
| E114 | needs_resolution | 不足候補あり | `predicate:stable_number_built`、`trigger:after_stable_construction` | 言及あり |
| E116 | needs_resolution | 不足候補あり | `predicate:space_is_animal_accumulation`、`predicate:worker_ordinal` | 言及あり |
| E119 | needs_resolution | 不足候補あり | `other.kind:<unspecified>`、`predicate:current_round_lte`、`predicate:round_is` | 言及あり |
| E120 | needs_resolution | 不足候補あり | `other.kind:<unspecified>` | 言及あり |
| E121 | needs_resolution | 不足候補あり | `predicate:action_space_name` | 言及あり |
| E122 | needs_resolution | 不足候補あり | `trigger:on_card_played_or_built` | 言及あり |
| E123 | needs_resolution | 不足候補あり | `other.kind:use_resource_from_card`、`trigger:on_build_room_or_play_improvement_or_renovate` | 言及あり |
| E124 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E125 | needs_resolution | 不足候補あり | `operation:grant_action`、`predicate:all_persons_placed`、`trigger:round_end` | 言及あり |
| E126 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E127 | needs_resolution | 不足候補あり | `operation:build_room`、`predicate:max_score_categories_at_4` | 言及あり |
| E128 | needs_resolution | 不足候補あり | `operation:plow_field`、`trigger:on_build_major_improvement` | 言及あり |
| E129 | needs_resolution | 不足候補あり | `other.kind:use_action_space`、`predicate:action_space_not_accumulating`、`predicate:has_person_on_action_space`、`predicate:round_in_range` | 言及あり |
| E132 | needs_resolution | 不足候補あり | `trigger:harvest` | 言及あり |
| E133 | needs_resolution | 不足候補あり | `predicate:animal_type_at_least_2_3_bred`、`trigger:harvest_breeding` | 言及あり |
| E134 | needs_resolution | 不足候補あり | `other.kind:place_harvested_on_card`、`trigger:harvest` | 言及あり |
| E135 | needs_resolution | 不足候補あり | `predicate:most_vegetables`、`predicate:pre_rounds_at_least`、`trigger:game_start` | 言及あり |
| E136 | needs_resolution | 不足候補あり | `operation:grant_action`、`predicate:most_pastures`、`predicate:pre_rounds_at_least`、`trigger:game_start` | 言及あり |
| E137 | needs_resolution | 効果の定義なし | — | 言及あり |
| E138 | needs_resolution | 効果の定義なし | — | 言及あり |
| E139 | needs_resolution | 効果の定義なし | — | 言及あり |
| E140 | needs_resolution | 効果の定義なし | — | 言及あり |
| E142 | needs_resolution | 効果の定義なし | — | 言及あり |
| E143 | needs_resolution | 効果の定義なし | — | 言及あり |
| E144 | needs_resolution | 効果の定義なし | — | 言及あり |
| E145 | needs_resolution | 効果の定義なし | — | 言及あり |
| E146 | needs_resolution | 効果の定義なし | — | 言及あり |
| E147 | needs_resolution | 効果の定義なし | — | 言及あり |
| E148 | needs_resolution | 効果の定義なし | — | 言及あり |
| E149 | needs_resolution | 効果の定義なし | — | 言及あり |
| E150 | needs_resolution | 効果の定義なし | — | 言及あり |
| E151 | needs_resolution | 効果の定義なし | — | 言及あり |
| E152 | needs_resolution | 効果の定義なし | — | 言及あり |
| E153 | needs_resolution | 不足候補あり | `trigger:harvest` | 言及あり |
| E154 | needs_resolution | 不足候補あり | `trigger:after_renovation` | 言及あり |
| E156 | needs_resolution | 不足候補あり | `predicate:improvement_cost_includes`、`predicate:other_player_only` | 言及あり |
| E157 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E158 | needs_resolution | 不足候補あり | `trigger:after_work_phase` | 言及あり |
| E159 | needs_resolution | 不足候補あり | `other.kind:family_score_override`、`other.kind:feeding_requirement_modifier` | 言及あり |
| E160 | needs_resolution | 不足候補あり | `predicate:other_player_only` | 言及あり |
| E161 | needs_resolution | 不足候補あり | `other.kind:grant_private_action_space` | 言及あり |
| E163 | needs_resolution | 不足候補あり | `other.kind:choice`、`predicate:occupation_played_from_hand` | 言及あり |
| E164 | needs_resolution | 不足候補あり | `trigger:after_field_gained` | 言及あり |
| E165 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E166 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
| E167 | needs_resolution | 不足候補あり | `other.kind:choice` | 言及あり |
| E168 | needs_resolution | 照合済み項目に不足なし | — | 言及あり |
