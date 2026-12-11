# カード実装状態の突合と是正（Issue #202）

- 実施日: 2026-12-11
- 基点: `main` = `2037a19e2ae19a2df4d027ff158f7e11866fe31b`
- 作業ブランチ: セッション専用ブランチ（`arena/...`）
- 目的: `data/bga-card-base-ledger.csv` の `implementation_status` と `data/bga-card-specs/<ID>.json` の `review.implementation_status` を、同じ根拠で説明できる状態に戻し、以後の片側更新をCIで検出する。
- 変更しないもの: Rustのソースとテスト、`review.status`、`review.unresolved_fields`、`docs/card-catalog-ae-audit.csv`（#115）、検証済みプール、公式PDF・カード画像・カード原文。
- 手順・判定規則の正本: [`docs/rust-effect-migration.md`](../rust-effect-migration.md)

## 1. 変更前の実測

`data/bga-card-base-ledger.csv` と `data/bga-card-specs/*.json` の `implementation_status` は **67枚で食い違っていた**。63枚は台帳が `not_started` のまま仕様JSONだけが実装を記録し、3枚は台帳だけが記録し、1枚は両側が異なる非 `not_started` を記録していた。

| 台帳 / 仕様 | 枚数 | 代表例 |
|---|---:|---|
| `not_started` / `implemented` | 32 | A025, B002, C035, D009, E096 |
| `not_started` / `in_progress` | 17 | A001, A135, B132, D035, E001 |
| `not_started` / `tested` | 14 | A006, A112, B006, D005 |
| `tested` / `not_started` | 2 | C006, C007 |
| `implemented` / `not_started` | 1 | A005 |
| `tested` / `implemented` | 1 | C076 |

このため `docs/audit/deepai-test-audit-deck-{a,b,c,d}.md` と `docs/audit/freebuff-impl-source-check-part2.md` は、台帳の値を使わず `src/cards/*.rs` の本番部を手作業で数え直している。`docs/audit/deepai-test-audit-deck-a.md` 15項、`docs/audit/deepai-test-audit-deck-c.md` の F-13/A-13 が、この乖離を`implementation_status` 再同期の課題として挙げていた。

## 2. 是正の方法

`scripts/check_bga_card_status_consistency.py` を先に作り、`--plan` が出した差分だけを適用した。判定は次のとおりで、コードから機械的に確認できる根拠だけを使う。

| 状態 | 根拠 |
|---|---|
| `not_started` | 本番RustにIDが無い |
| `implemented` | 本番Rustに定義がある |
| `tested` | 本番Rustに定義があり、小文字ID始まりの専用テストがある |
| `in_progress` | 定義はあるが印刷効果の一部が未接続の「保留」。コードからは判定せず、記録済みの値を保持・伝播する（定義の無いカードには与えない） |

台帳・仕様・生成正本 `scripts/build_bga_card_specs.py` の3か所を同じ値にした。生成正本で直したのは `C007`（`implementation_status` が未設定）と `C076`（`implemented`）である。`tests/test_bga_card_specs_builder.py` の再生成一致テストが、両者のずれを今後の退行として検出する。

CIへの接続は `scripts/validate_bga_card_specs.py` の中で行った。既存の Pipeline Gates / BGA Card Spec Contract が同スクリプトを実行するため、workflow ファイル（保護パス）を変更せずに全PRで突合が走る。`tests/` も保護パスのため、判定規則のフィクスチャは `scripts/check_bga_card_status_consistency.py --self-test` に置いた。

## 3. 是正後の分布

| 記録 | `not_started` | `in_progress` | `implemented` | `tested` | 合計 |
|---|---:|---:|---:|---:|---:|
| 基本台帳 | 718 | 18 | 72 | 32 | 840 |
| 仕様JSON | 718 | 18 | 72 | 32 | 840 |

本番RustにIDがあるカードは226枚、専用テストを持つカードは208枚。仕様JSONの `review.status`（`bga_checked` 493 / `needs_resolution` 342 / `partial` 5）と公式照合は前後で変わっていない。

## 4. 67枚の変更前後

「専用テスト」列は根拠の所在を示す。`—` のカードは専用テストが無く、`implemented` を上限とした。

|---|---|---|---|
| A001 | not_started / in_progress | in_progress / in_progress | `ch05_build_stable.rs::a001_builds_free_stable_on_fenced_one_cell_pasture` |
| A005 | implemented / not_started | implemented / implemented | `presets.rs::a005_clay_bonus_tracks_two_clay_per_reward` |
| A006 | not_started / tested | tested / tested | `a006_storage_barn.rs::a006_projection_and_dispatch_agree_for_all_ownership_combinations` |
| A008 | not_started / tested | tested / tested | `band_a.rs::a008_grain_vegetable_fixed_with_prereqs` |
| A019 | not_started / in_progress | in_progress / in_progress | `ch04_place_on_round_spaces.rs::a019_places_one_tile_five_rounds_ahead` |
| A025 | not_started / implemented | implemented / implemented | `tests.rs::a025_a026_a085_a087_passive_flags_match_across_three_paths` |
| A026 | not_started / implemented | implemented / implemented | `presets.rs::a026_sleeping_corner_requires_two_grain_fields` |
| A036 | not_started / implemented | implemented / implemented | `presets.rs::a036_legacy_projection_exchanges_one_food_for_one_point` |
| A044 | not_started / in_progress | in_progress / in_progress | `ch04_place_on_round_spaces.rs::a044_places_food_on_the_next_three_rounds` |
| A047 | not_started / in_progress | in_progress / in_progress | `ch04_place_on_round_spaces.rs::a047_places_one_food_per_already_built_fence` |
| A062 | not_started / in_progress | in_progress / in_progress | `harvest.rs::a062_exchanges_grain_for_food_and_points` |
| A076 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::a076_exchanges_grain_for_clay_and_food_at_work_phase_start` |
| A085 | not_started / implemented | implemented / implemented | `presets.rs::a085_homekeeper_sets_flag` |
| A087 | not_started / implemented | implemented / implemented | `presets.rs::a087_conservator_sets_flag` |
| A096 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::a096_grants_wood_when_a_stone_quarry_is_revealed` |
| A112 | not_started / tested | tested / tested | `a112_scythe_worker.rs::a112_definition_and_registry_use_the_existing_effect_vocabulary` |
| A118 | not_started / tested | tested / tested | `tests.rs::a118_harvest_field_fixed_wood_fires_and_no_pending` |
| A134 | not_started / tested | tested / tested | `a134_full_pastures.rs::a134_normal_grants_wood_and_clay_on_play` |
| A135 | not_started / in_progress | in_progress / in_progress | `a135_animal_reeve.rs::a135_reachable_via_default_registry` |
| A145 | not_started / tested | tested / tested | `tests.rs::a145_reed_fires_at_harvest_tail_not_field` |
| A149 | not_started / implemented | implemented / implemented | `web.rs::a149_web_surfaces_and_resolves_the_optional_room_sequence` |
| A153 | not_started / in_progress | in_progress / in_progress | `a153_b154_animal_count_bonus.rs::a153_normal_fires_at_five_boars` |
| A161 | not_started / implemented | implemented / implemented | `a161_patch_caretaker.rs::a161_definition_matches_cost_points_and_player_eligibility` |
| B002 | not_started / implemented | implemented / implemented | `ch02_b_onplay_simple.rs::b002_normal_grants_free_pasture` |
| B003 | not_started / implemented | implemented / implemented | `ch02_b_onplay_simple.rs::b003_normal_pay_2_food_play_occupation` |
| B006 | not_started / tested | tested / tested | `ch03_onplay_per_count.rs::b006_normal_family_3_stone_delta_3` |
| B007 | not_started / tested | tested / tested | `ch03_onplay_per_count.rs::b007_normal_bottom_row_2_food_delta_4` |
| B008 | not_started / implemented | implemented / implemented | `ch02_b_onplay_simple.rs::b008_normal_exchange_grain_for_vegetable` |
| B020 | not_started / in_progress | in_progress / in_progress | `ch04_place_on_round_spaces.rs::b020_places_tiles_on_rounds_seven_eight_nine` |
| B030 | not_started / implemented | implemented / implemented | `presets.rs::b030_and_c132_score_from_their_tracked_state` |
| B037 | not_started / tested | tested / tested | `ch03_onplay_per_count.rs::b037_real_definition_pinned` |
| B038 | not_started / implemented | implemented / implemented | `advanced_fencing_and_baking_tests.rs::b038_locks_house_adjacent_unused_spaces` |
| B041 | not_started / implemented | implemented / implemented | `b041_hauberg.rs::b041_is_registered_and_matches_printed_metadata` |
| B054 | not_started / tested | tested / tested | `b_ch01_remaining_effects.rs::b054_sow_grants_one_food_per_stable` |
| B070 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::b070_buys_crops_before_harvest_rounds_only` |
| B089 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::b089_builds_one_stable_per_round_in_a_stone_house` |
| B100 | not_started / implemented | implemented / implemented | `presets.rs::b100_scores_later_cumulative_space_cards_only` |
| B110 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::b110_grants_food_with_stone_and_vegetable_in_round_14` |
| B116 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::b116_grants_wood_when_the_reed_bank_was_empty` |
| B117 | not_started / tested | tested / tested | `b_ch01_remaining_effects.rs::b117_work_phase_end_grants_wood_when_stone_exceeds_clay` |
| B132 | not_started / in_progress | in_progress / in_progress | `b132_estate_master.rs::b132_normal_full_farmyard_two_vegetables` |
| B149 | not_started / implemented | implemented / implemented | `advanced_fencing_and_baking_tests.rs::b149_build_specified_pasture_charges_flat_two_wood` |
| B151 | not_started / tested | tested / tested | `b_ch01_remaining_effects.rs::b151_passive_lets_owner_enter_occupied_space` |
| B154 | not_started / in_progress | in_progress / in_progress | `a153_b154_animal_count_bonus.rs::b154_normal_fires_at_seven_sheep` |
| B160 | not_started / tested | tested / tested | `b_ch01_remaining_effects.rs::b160_not_triggered_when_one_watched_space_stays_free` |
| C006 | tested / not_started | tested / tested | `band_c.rs::c006_costs_one_food_and_has_zero_points` |
| C007 | tested / not_started | tested / tested | `band_c.rs::c007_costs_one_wood_and_has_zero_points` |
| C016 | not_started / implemented | implemented / implemented | `advanced_fencing_and_baking_tests.rs::c016_free_field_fences_are_one_shot` |
| C035 | not_started / implemented | implemented / implemented | `presets.rs::c035_scores_minus_one_per_hand_card` |
| C059 | not_started / in_progress | in_progress / in_progress | `band_c.rs::c059_end_game_scores_fifth_and_sixth_vegetable` |
| C076 | tested / implemented | tested / tested | `band_c.rs::c076_requires_three_occupations_and_costs_three_wood` |
| C103 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::c103_exchanges_food_and_grain_in_both_directions` |
| C117 | not_started / implemented | implemented / implemented | `—` |
| C132 | not_started / implemented | implemented / implemented | `—` |
| D005 | not_started / tested | tested / tested | `ch03_onplay_per_count.rs::d005_normal_sown_fields_2_clay_delta_2` |
| D009 | not_started / implemented | implemented / implemented | `presets.rs::d009_exchanges_sheep_for_boar_and_cattle` |
| D012 | not_started / in_progress | in_progress / in_progress | `harvest.rs::d012_automatic_food_gain` |
| D035 | not_started / in_progress | in_progress / in_progress | `d035_fodder_chamber.rs::d035_two_player_14_livestock_is_2_points` |
| D036 | not_started / implemented | implemented / implemented | `presets.rs::d036_scores_three_only_within_the_sheep_limit` |
| D043 | not_started / in_progress | in_progress / in_progress | `ch04_place_on_round_spaces.rs::d043_places_0_1_2_3_food` |
| D062 | not_started / in_progress | in_progress / in_progress | `harvest.rs::d062_exchanges_grain_for_food` |
| D084 | not_started / in_progress | in_progress / in_progress | `harvest.rs::d084_converts_vegetable_to_owned_animal` |
| D100 | not_started / implemented | implemented / implemented | `—` |
| D105 | not_started / implemented | implemented / implemented | `band_d.rs::d105_food_per_clay_and_grain_per_stone_accumulations` |
| E001 | not_started / in_progress | in_progress / in_progress | `ch05_build_stable.rs::e001_requires_fifteen_fences` |
| E096 | not_started / implemented | implemented / implemented | `—` |
| E102 | not_started / implemented | implemented / implemented | `ch07_round_start_phase_cards.rs::e102_buys_one_good_for_family_food_or_nothing` |

## 5. 判定に使わなかったもの

- `docs/card-catalog-ae-audit.csv` の `review_status` / `eligible_at_*`（全840件 `unverified` のまま。#115の管轄）
- BGA向けWikiの記載内容（効果の解釈の材料であり、Rust実装状態の根拠ではない）
- カード画像・公式PDF・カード原文（`AGENTS.md` 第6項）
- 手作業のIssueコメント・過去のPR本文

## 6. 残る課題

1. `in_progress` の妥当性（どの印刷効果が未接続か）は機械検証できない。カード実装Issue側で管理する。
2. 本番コード中のカードID文字列は、除外リストや前提条件の列挙でも一致する。定義の厳密抽出は `docs/audit/deepai-test-audit-deck-a.md` 15項の継続課題である。
3. 専用テストの命名（小文字ID始まり）を変える場合は、`scripts/check_bga_card_status_consistency.py` の正規表現も同じPRで更新する。
4. `scripts/collect_bga_card_data.py` の実装検出（ID文字列の有無で2値化）は本PRでは変更していない。台帳を再生成したときは突合ゲートを後段で実行する。
5. `tests/` を触れる作業で、`--self-test` のフィクスチャを `tests/test_bga_card_status_consistency.py` へ移すかを判断する（現在は `scripts/` 内に保持）。
6. 本是正は `docs/card-catalog-ae-preliminary.csv`（公式照合の入力側）と `docs/card-catalog-ae-audit.csv`（#115）の `review_status` を変更しない。
