# #3411 Phase 1 — 公開 ops モジュールの分類監査

2026-12-25 時点の作業ツリー `b989eaf8f2fc7125c5706f3e2994e4ad82f30887`（ローカルの `origin/main` と一致）。対象は `src/` 直下の `*_ops.rs` 98件。Rust・登録・配布・公開 API の変更はない。

## 結論

**本番参照は42件、未配線は56件。廃止候補は2件に限る。** 98件すべてに `src/lib.rs` の `pub mod` があり、直接の `pub use` は0件。外部からは `agricola_re_ai::<module>::<item>` を利用できる。未配線だけを理由に削除しない。

| 分類 | 件数 | 全行数 | 公開項目数 | 次の扱い |
| --- | ---: | ---: | ---: | --- |
| production_wired | 42 | 24,388 | 953 | 呼出元を保護 |
| test_only | 21 | 3,487 | 201 | テストの意図・未着手カードを維持 |
| foundation_needed | 17 | 6,071 | 212 | 仕様・接続先の照合を継続 |
| duplicate | 16 | 6,039 | 215 | 重なる部分だけを比較・統合 |
| removable | 2 | 787 | 30 | 廃止可否を公開 API ごとに精査 |
| 計 | 98 | 40,772 | 1,611 | 未配線分は16,384行 |

[12月18日監査の到達性調査と C7](refactor-card-implementation-candidates-2026-12-18.md) は91件・35,178行、うち未配線68件・19,087行、本番参照あり23件。今回は総数が7件増、未配線が12件減、本番参照ありが19件増。前回はモジュール名の探索と文字列中のカード ID を使った近似で、今回のコメント由来 ID や参照分離とは集計方法が異なる。差分をそのまま配線完了数には換算できない。Issue 表題の48候補より8件多い。元の48件別の判定記録は提示されていないため、差の全件帰属は未確定。

同じ HEAD で自ファイルと `src/lib.rs` を除き、各ファイルの最初の `#[cfg(test)]` より前で名前を単純検索すると未配線は49件になる。次の2点で今回の56件と差が出た。

- 本番扱いされる9件のうち、`b137_wholesaler_ops`、`d_stone_and_trigger_ops`、`future_round_policy_ops`、`hard_cluster_7_ops`、`stone_house_and_alt_ops` は他の src ファイルではコメントのみ。`hard_cluster_5_ops`、`multi_type_hearth_ops`、`other_player_interrupt_ops`、`trigger_bonus_ops` のコード参照はテストに限られる。
- 逆に `cd_special_and_renovate_ops` と `pass_left_special_ops` は最初のテスト属性より後に本番参照があり、単純検索では見落とされる。したがって 49 + 9 − 2 = 56。

## 再現と読み方

```sh
python scripts/audit_ops_modules.py --summary
python scripts/audit_ops_modules.py --json
python scripts/audit_ops_modules.py --check-ledger docs/audit/ops-modules-classification-2026-12-25.md
python -m unittest tests.test_audit_ops_modules -v
```

- 表のモジュール名は `src/<module>.rs`。行数は内部テスト・空行込み。公開項目は非テスト部の無制限の `pub fn/struct/enum/trait/type/const`（メソッド・修飾付き関数を含む）の宣言数。公開範囲を型解決した結果ではない。
- `prod_refs` は自身を除く `src/**/*.rs` の非テスト参照ファイル数。宣言・直接再公開を切り分け、`src/lib.rs` の通常利用と `src/bin/` を含める。`test_refs` は他ファイルの単体テストと `tests/**/*.rs` の参照ファイル数の合計。自身のテストは含めない。`pub_use` は直接再公開元ファイル数。JSON に各パス、公開項目数と全コメントの A〜E＋3桁の ID を収録。ベンチは別集計で参照0件。
- 分類は本番参照、外部テスト参照の順に優先。単体テストから参照される対象は26件、統合テストからは43件。未配線では単体のみ1件、統合のみ17件、両方3件。残る35件は、明確に退けられた旧案、稼働中の具体的な重複、保護すべき基盤を個別判定した。重複には部分重複も含む。たとえば #345 に関係する重複も保護対象。
- コメント、文字列、文字リテラルをマスクし、複数のテスト属性と波括弧、別ファイルのテスト宣言を追跡する。機能フラグは本番で成立し得るものとして扱う。字句上の参照であり、マクロ展開、生成コード、動的な include、別名経由の再公開連鎖、外部クレート、実行時の到達は保証しない。特に `space_resource_transfer_ops` は未配線5件からの参照だけで本番参照ありになる。
- 判断材料は各ファイルの説明・公開項目・呼出元、[設計](../design.md)、[工程表](../roadmap-m7-onward.md)、[決定記録](../rule-decisions.md)、`data/bga-card-specs/<ID>.json` の `effects` と `review.implementation_status`、依頼時の公開 Issue 一覧（158件）。「未着手」は JSON の `not_started`。実装や Issue と時差があり得る。表の ID は代表例で、履歴番号はオープン依存を示さない。ルール自体の新規裁定・公式確認は行っていない。
- `--check-ledger` は網羅性、重複、分類名、本番参照との矛盾、テスト専用の根拠を検査する。行数や理由はこのスナップショットの記録。重複・基盤・廃止の判断は自動更新しない。

## 全件台帳

| module | category | lines | prod_refs | test_refs | pub_use | related_cards_or_issues | rationale |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| accum_and_barter_ops | test_only | 179 | 0 | 1 | 0 | B146 #2254、B147 #2258、B166、E009 | 手札破棄による追加取得と BarterHutTrade の家畜交換を検証。累積イベント接続は別確認。 `tests/accum_and_barter_ops.rs` |
| accum_hetero_ops | production_wired | 1289 | 7 | 4 | 0 | C093、C114、C130、D101 | space_accum.rs が good_on_space_maps で異種在庫を集計。移動・回収も提供。 |
| accum_space_ops | production_wired | 436 | 1 | 0 | 0 | A056、A082 #2846、A108 | harvest.rs が is_building_resource を利用。置き残し・直取りの全経路までは示さない。 |
| action_timing_ops | production_wired | 1670 | 13 | 7 | 0 | B092 #2197、B108 #3049 | engine.rs の revealed_round_space_index と band_b.rs の ActionTimingRule が配置条件を共有。 |
| anytime_free_action_ops | production_wired | 664 | 6 | 6 | 0 | C101、D027、D060 #3345 | pending.rs が RetrainingSwap を保持し、engine/anytime.rs が畑の破棄処理を呼ぶ。 |
| b137_wholesaler_ops | test_only | 146 | 0 | 1 | 0 | B137 #3373 | on_play_b137 の初期4品とスペース別の取り出し。hard_cluster_4_ops の言及は説明文。仕様は未着手。 `tests/b137_wholesaler_ops.rs` |
| bonus_category_ops | duplicate | 265 | 0 | 0 | 0 | E098、E101、履歴 #692 | MonotonicBonusCategoryTracker の得点区分は score.rs の cards・bonus_points 分離と重複。固有の上限検査は移植判断が必要。 |
| bonus_ledger_replay_ops | removable | 574 | 0 | 0 | 0 | E098、E101、履歴 #689 | BonusLedger の独立イベント列とハッシュ方針は rule-decisions.md §#689 で不採用。model.rs が正規再演の席別残高を照合。 |
| bonus_point_decision_ops | duplicate | 435 | 0 | 0 | 0 | C098、C099、D099、A100 #345 | 支払・畑配分・帰宅判定が bonus_scoring_ops の HarvestBonusExchangeRule、optimal_empty_field_food_placement、帰宅交換と重なる。#345 の完了まで保持。 |
| bonus_scoring_ops | production_wired | 1016 | 15 | 2 | 0 | C098、C099、D099、A100 #345 | card_zones.rs が record_card_play_round を呼び、採点・収穫・選択再開でも共用。 |
| bureaucrat_scoring_ops | production_wired | 173 | 3 | 0 | 0 | A136、C135、E136 | card_events/on_play.rs が unstarted_rounds_remaining、cards/scoring.rs が同点・ゼロの扱いを利用。 |
| c_cooking_and_bundle_ops | test_only | 98 | 0 | 1 | 0 | C062、C065 #3369、C105、C107 #3367 | 倍化履歴、granary_unstarted_rounds、購入、パン焼き窓。C065・C107 は仕様上未着手。 `tests/c_cooking_and_bundle_ops.rs` |
| c_harvest_and_round_ops | test_only | 130 | 0 | 1 | 0 | C041、C044、C046、C049 | FarmShopChoice、鶏小屋の予約、マンドリンと給食交換。C041・C046・C049 は未着手。 `tests/c_harvest_and_round_ops.rs` |
| card_action_space_ops | production_wired | 911 | 9 | 2 | 0 | A039 #3085、A162、D116、E161 | model.rs の CardActionSpaceRegistry と engine.rs の a162_gap_open がカード上の配置可否を支える。 |
| card_counter_ops | duplicate | 381 | 0 | 0 | 0 | B019 #2760、B021、E027 | CardCounterLedger の初期化・増減・閾値は card_events/counters.rs の set_card_counter、remove_card_counter、handle_card_threshold_trigger と重複。切替方向は別検証。 |
| card_effect_special_ops | production_wired | 304 | 1 | 0 | 0 | A165、B103 #2698、E082 | engine.rs の is_building_material 呼出しを確認。辞退補償の全接続は未判定。 |
| card_play_order_ops | duplicate | 417 | 0 | 0 | 0 | B050、C116、#3409 | execute_canonical_play_sequence が cards/play_cost.rs の prerequisites_met_in_context、card_zones.rs の play_from_hand_in_round、card_events/dispatch.rs の dispatch_playを別の状態で模擬。自己除外テストを残す。 |
| card_special_ops | production_wired | 1549 | 5 | 2 | 0 | A165、B103 #2698、B155、D117 | model.rs の CardSpecialOpsState と engine.rs の ExtraBreedOutcome が繁殖等の状態・結果を共有。 |
| cd_special_and_renovate_ops | production_wired | 111 | 2 | 1 | 0 | C113、C119、D023、D037 | cards/play_cost.rs と card_events/passive_handlers.rs が can_play_sculpture を共有。D023 専用経路とは別。 |
| d023_pioneering_spirit_ops | production_wired | 300 | 5 | 1 | 0 | D023 #3045 | engine.rs の usable_by_owner と engine/work.rs の専用処理でラウンド別の所有者制限を扱う。 |
| d156_retail_dealer_ops | test_only | 96 | 0 | 1 | 0 | D156 | on_play_d156 が小麦と食料を積み、on_after_worker_space_d156 が配る。per_card/d156.rs からの直接利用なし。 `tests/d156_retail_dealer_ops.rs` |
| d_harvest_and_fence_ops | production_wired | 95 | 1 | 1 | 0 | D083 #3396、D155 #3392、E037 | cards/scoring.rs が cattle_skull_bonus_points を呼ぶ。柵の猪・収穫交換は個別確認が必要。 |
| d_round_and_cooking_ops | production_wired | 200 | 6 | 5 | 0 | D048 #3088、D056 #3391、D069、E085 | field_sow_occ_ops が apply_slaughterhouse_bonus を利用。調理・ラウンド条件を集約。 |
| d_stone_and_trigger_ops | test_only | 123 | 0 | 1 | 0 | D076 #3397、D077、D162、D163 | 給食後の救済、石造改築、レンガ交換。band_d.rs の BrickBurner への言及はコメントのみ。 `tests/d_stone_and_trigger_ops.rs` |
| d_well_and_truffle_ops | production_wired | 76 | 1 | 2 | 0 | D039、D044、D045、D046 | card_events/worker.rs が truffle_slicer_can_buy を呼ぶ。井戸の予約とは分けて評価。 |
| draft_convention_ops | duplicate | 487 | 0 | 0 | 0 | #104、#106 | rotate_packs と SimultaneousPickBarrier が draft.rs の DraftRuleset、pass_packets、resolve_round と重複。開始席抽選・方向設定を別比較。 |
| draft_harness_timeout_ops | duplicate | 500 | 0 | 0 | 0 | #104、#106、履歴 #676 | TenSevenDraftSession の代替選択と記録は bin/paired_eval.rs が使う draft_timeout_harness.rs の run_timed_10_7_draft と重複。 |
| draft_persistence_ops | duplicate | 409 | 0 | 0 | 0 | #104、#223 | DraftSessionState の途中保存・席別観測が draft.rs の DraftState::to_json、from_json_verified、observe と重複。保存形式の互換性は未確認。 |
| draft_pool_gate_ops | duplicate | 347 | 0 | 0 | 0 | #105 | 公式確認・人数別の40/80枚判定は card_pool.rs の verified_eligible_pool、pool_gate_report と重複。eval_harness.rs も G1_MIN_PER_KIND を利用。 |
| draft_save_restore_ops | foundation_needed | 347 | 0 | 0 | 0 | #104、#223 | DraftSaveEnvelope が対局開始時の由来と各席の選択履歴を復元。docs/draft-protocol-m11.md L188 がサーバ用参照実装と明記。 |
| e040_bee_statue_ops | test_only | 100 | 0 | 1 | 0 | E040 | on_play_e040 の積み順と peek_e040_top、配置後の取り出しを検証。仕様は未着手。 `tests/e040_bee_statue_ops.rs` |
| e_action_and_build_ops | test_only | 122 | 0 | 1 | 0 | E075、E088、E128 #3359、E141 | 木材交換・柵の選択・大進歩後の apply_saddler_after_major_build 等。4枚とも未着手。 `tests/e_action_and_build_ops.rs` |
| e_future_round_ops | test_only | 111 | 0 | 1 | 0 | E042、E043、E044、E048、E108 | waterway_placements と餌用ビートの奇数回予約、家別給食。E108 の将来食料は未着手。 `tests/e_future_round_ops.rs` |
| end_scoring_c031_c033_ops | production_wired | 44 | 2 | 1 | 0 | C031、C033 | score.rs と cards/scoring.rs が書斎・緑化計画の終局ボーナス計算を利用。 |
| farm_accum_vocab_ops | test_only | 387 | 0 | 2 | 0 | C001、D001、E004、E005 | rebuild_fences、形状耕作、畑の小麦破棄と累積取得を検証。pass_left_special_ops の実経路と比較可能。 `tests/after_fence_build_exchange_vocab.rs`、`tests/farm_accum_vocab_ops.rs` |
| farm_and_bake_ops | test_only | 147 | 0 | 1 | 0 | A057、A064 #3399、B025 #2848、D090 | 家畜別給付、barley_mill_harvest_food、パン焼き付与と追加耕作を直接検証。Issue と仕様上の tested を区別。 `tests/farm_and_bake_ops.rs` |
| fence_mixed_payment_ops | duplicate | 311 | 0 | 0 | 0 | A016、履歴 #550 | enumerate_legal_fence_payments と engine/fencing.rs の pay_with_substitution_plan が木・粘土の混合支払いを扱う。docs/a016-rammed-clay-split-audit.md に削除による退行の指摘あり。 |
| field_crop_batch2_ops | production_wired | 494 | 3 | 1 | 0 | A113 #3376、B165、C069 | model.rs が UnderCropFieldOverlay を保持し、harvest.rs が apply_b165_game_catcher を呼ぶ。 |
| field_crop_batch3_ops | production_wired | 533 | 6 | 0 | 0 | C108、D070、D071、D072 | harvest.rs の STRAW_FERTILIZER と model.rs のC108NextHarvestSkipを確認。 |
| field_crop_batch4_ops | foundation_needed | 353 | 0 | 0 | 0 | E025、E058、E073 #3325、E112 | apply_e073_full_single_field_harvest と所有者限定収穫・収穫辞退。先頭3枚は未着手。field_crop_ops の共通操作だけでは選択を表せない。 |
| field_crop_ops | production_wired | 630 | 5 | 0 | 0 | A058 #2824、A070、A072 #2832 | returning_home.rs の HARVEST_ROUNDS と card_events/action_handlers.rs の A058_ROUNDSを確認。 |
| field_gain_and_occupation_cost_ops | duplicate | 272 | 0 | 0 | 0 | A020、履歴 #787 | OccupationPaymentPlan と支払実行は field_sow_occ_ops の plan_occupation_payment、execute_occupation_payment と重複。耕作判定・畑配置費の差分を保留。 |
| field_sow_occ_ops | production_wired | 1798 | 18 | 2 | 0 | D049、B155、D152、D056 | engine.rs の sow_yield_per_field や cards/play_cost.rs の職業費処理が参照。支払と畑獲得の共通処理。 |
| field_sow_special_ops | production_wired | 1382 | 9 | 0 | 0 | A020、A105、C020、E018 | model.rs が FieldSowSpecialState を保持し、pending.rs が SEED_ALMANAC_PAYMENT を照合。 |
| future_delivery_ops | production_wired | 1125 | 5 | 1 | 0 | #806、B096 #3336、B157 #3342 | model.rs の FutureDeliveryWindowState と card_events/round.rs の配送処理で予約と受取窓を管理。 |
| future_round_goods_ops | test_only | 129 | 0 | 1 | 0 | E047 #3372、E120 #3371、E119、B119 | FutureRoundGoodsSchedule による交互配置、木取得後の翌回予約と回収。仕様4件は未着手。 `tests/future_round_goods_ops.rs` |
| future_round_place_ops | test_only | 151 | 0 | 1 | 0 | A074、B043、B044 #2795、B046 | FutureRoundSchedule が厩・種まき等に応じて予約。schedule_chick_coop を含む境界のテスト。 `tests/future_round_place_ops.rs` |
| future_round_policy_ops | foundation_needed | 432 | 0 | 0 | 0 | A089 #3374、B096 #3336、B093 | audited_seven_card_matrix が相対回・到着条件を分離。A089 の将来厩を照合する基準。per_card/b096.rs はコメントのみ。 |
| future_round_reservation_ops | foundation_needed | 336 | 0 | 0 | 0 | #806 | FutureRoundReservationLedger は家畜・選択回・任意支払いを同じ予約で表現。future_delivery_ops と選択・受取条件の対応を確認するまで保持。 |
| hard_cluster_2_ops | production_wired | 565 | 2 | 2 | 0 | A039 #3085、A089 #3374、B119 | cards/mod.rs の HardCluster2CardKind と card_events/resolve.rs の on_play が接続。全10枚の稼働を意味しない。 |
| hard_cluster_4_ops | foundation_needed | 447 | 0 | 0 | 0 | A097 #3299、B042 #3085、B138 #3157、C099 #345 | パン焼き置換、宿屋交換、木材課税の b138_tax_applies 等。これらは未着手。B137 は別モジュールに委ねる。 |
| hard_cluster_5_ops | test_only | 386 | 0 | 1 | 0 | D096、D097 #3248、D102 #3340、D119 #3301 | d096_on_play_wood を D096 のテストが比較。D102 の厩返却など未着手部分もあり保持。 `src/cards/per_card/d096.rs` |
| hard_cluster_6_ops | foundation_needed | 445 | 0 | 0 | 0 | D139 #3300、E054、E081、E103、E123 | d139_on_meeting_place の双方給付とカード上の山の照合・消費。各仕様は未着手。E132 は別経路。 |
| hard_cluster_7_ops | foundation_needed | 225 | 0 | 0 | 0 | D074 #3312、A060、D059、C168 | d074_refund_wood と進歩返却・手番スキップの試作。D074 は effects が null。trigger_bonus_ops との返金条件比較に残す。 |
| harvest_and_trigger_ops | production_wired | 430 | 2 | 2 | 0 | B065、B079、B082、B111 | harvest.rs が AssetValuePurchase を列挙し、model/pending_resume.rs が購入を適用。 |
| harvest_conversion_ops | production_wired | 265 | 1 | 1 | 0 | A059 #2828、A061 | harvest.rs が evaluate_a059_potato_ridger を呼び、収穫時の交換・購入を扱う。 |
| harvest_exchange_ops | production_wired | 117 | 1 | 1 | 0 | C034、B168 | harvest.rs が apply_napier_grass_post_harvest を実行。家族成長等の別ヘルパーは個別確認。 |
| housing_family_exceptions_ops | production_wired | 122 | 1 | 1 | 0 | D085、E030、E092 | engine.rs が E092FieldDoctorState を生成。居住枠・新生児給食も定義。 |
| multi_role_card_ops | foundation_needed | 286 | 0 | 0 | 0 | D025 #3327、#3423 | CardRoleSet で兼用時の前提枚数を判定し、register_on_play_card_field で畑登録。D025 は in_progress。#3423 は関連調査先。 |
| multi_type_card_ops | foundation_needed | 256 | 0 | 0 | 0 | A060、D025、D059、D060、#3423 | count_catalog_categories と dealable_minor_deck_ids が二重計上方針と欠番を分離。D025 の複合種別と配布候補の照合に保持。 |
| multi_type_hearth_ops | test_only | 101 | 0 | 2 | 0 | A060、D059、#3423 | 返却可能なかまどと MultiTypeCountChoice を検証。per_card/a060.rs からの参照も単体テスト内。 `src/cards/per_card/a060.rs`、`tests/multi_type_hearth_a060_d059.rs` |
| multiplayer_and_pass_ops | test_only | 194 | 0 | 1 | 0 | A007、A144 #818、A159 #3302 | left_neighbor、DisputeHandlerPool と漁・葦反応を検証。A144・A159 は未着手。 `tests/multiplayer_and_pass_ops.rs` |
| non_harvest_round_end_ops | duplicate | 378 | 0 | 0 | 0 | A084、B053、C084、D064、D167 | 非収穫回の繁殖・交換・製パンが card_events/action_handlers.rs の handle_special_breed、handle_non_harvest_round_end_choose_exchange、handle_non_harvest_round_end_bake_bread と重複。 |
| on_play_immediate_batch_ops | production_wired | 816 | 5 | 1 | 0 | B123、B167 #2194、C127 #2412、E078 | band_b.rs 等の ImmediateOnPlayKind を card_events/resolve.rs が処理。 |
| on_play_immediate_ops | production_wired | 692 | 2 | 4 | 0 | B088 #2253、E078 | model.rs が is_building_resource を使用。on_play_immediate_batch_ops からも即時処理を参照。 |
| other_player_interrupt_ops | test_only | 188 | 0 | 3 | 0 | A128、A142 #2258、A150、C152 | 建設費と操り人形師の割込みを単体・統合で照合。実配送に使う other_player_interrupt_t3_ops と区別。 `src/cards/per_card/c152.rs`、`src/other_player_interrupt_a128_scenario_tests.rs`、`tests/other_player_interrupt_ops.rs` |
| other_player_interrupt_t3_ops | production_wired | 735 | 9 | 13 | 0 | A142 #2258、C151 #2214、C152 | card_events/dispatch.rs と model/pending_resume.rs が他者行動への割込みを配送・再開。 |
| other_player_space_reaction_ops | duplicate | 302 | 0 | 0 | 0 | E066、C145、D160、E160 #3333 | 対象席・報酬・二重発火防止は engine/card_hooks.rs が呼ぶ other_player_reactions.rs の apply_action_space_reactions、ReactionExecutionGuard と重複。 |
| pass_left_extra_ops | test_only | 107 | 0 | 1 | 0 | C008、C009、D006 | 播種済み畑への追加、家畜購入、石交換を直接検証。C008 は pass_left_special_ops にも同名処理あり。 `tests/pass_left_c008_c009_d006.rs` |
| pass_left_farm_ops | duplicate | 308 | 0 | 0 | 0 | C001、D001、E003、#2226 | 柵再構築・労働者回収・変形耕作は pass_left_special_ops の apply_c001_overhaul_with_regions、apply_e003_return_worker、zigzag_plow_candidates と重複。左隣計算は別照合。 |
| pass_left_immediate_ops | duplicate | 693 | 0 | 0 | 0 | A004、A009、D008、E002、#2226 | 代替支払いは cards/play_cost.rs の pay_resolved_cost_option、左渡しは card_zones.rs の handle_post_play_destination と重複。即時播種と占有履歴を別確認。 |
| pass_left_special_ops | production_wired | 797 | 5 | 1 | 0 | C001、C008、D001、E003、E004、E005 | engine.rs の has_worker_on_space と card_events/resolve.rs の特殊盤面処理が接続。 |
| post_action_purchase_ops | production_wired | 236 | 1 | 1 | 0 | D113、D137 #3313、D073 #3247 | harvest.rs が apply_d113_food_merchant_on_grain_harvest を呼ぶ。他の購入窓は個別確認。 |
| puct_eval_scale_ops | foundation_needed | 455 | 0 | 0 | 0 | #627 | canonical_issue_627、席順表、再演検証付き集計と停滞判定を定義。正式計測の契約として保持。実測値は今回の対象外。 |
| renovation_reaction_ops | production_wired | 637 | 1 | 0 | 0 | C149、#2112 | card_events/dispatch.rs が dispatch_v01_renovation_reactions で他者の改築完了を配送。 |
| repeat_plow_policy_ops | foundation_needed | 306 | 0 | 0 | 0 | A091 #3401、B091 #3120、B090、E019 | WoodSpacePolicy と RepeatPlowTracker が対象スペース・反復回数・任意耕作を分離。実装 Issue の境界テストに保持。 |
| return_home_and_round_end_ops | foundation_needed | 345 | 0 | 0 | 0 | #685、D102 #3338、A100 #345 | ReturnHomeStage と ReturnHomeEffectQueue が帰宅段階と再開順を表現。returning_home.rs と未着手の厩返却等を照合する基準。 |
| scoring_and_pair_ops | production_wired | 184 | 5 | 1 | 0 | B141 #3337、C133、C134 #3331、E132 #2747 | harvest.rs の apply_e132_vegetable_lover_harvest と score.rs 等が交換・組数得点を利用。 |
| space_resource_transfer_ops | production_wired | 284 | 5 | 0 | 0 | D101、D138、E015、E152、E166 | ActionSpaceItemRegistry を space_transfer_group_* の5ファイルだけが参照。5件とも本番参照ゼロで、対局への到達は確認できない。 |
| space_transfer_group_a_ops | duplicate | 289 | 0 | 0 | 0 | A056、A082 #2846、A108、A137、A164 | apply_a056_basket と apply_a108_mushroom_collector の木の返却は card_events/worker.rs の A056・A108 optional_exchange 分岐と重複。A082 は保護。 |
| space_transfer_group_bc1_ops | foundation_needed | 235 | 0 | 0 | 0 | B028、B081、C036、C093 | apply_c036_clay_deposit と apply_c093_stone_gatherer が配置・移動を試算。後者2枚は未着手。accum_hetero_ops への移行可否を比較。 |
| space_transfer_group_c2_ops | foundation_needed | 231 | 0 | 0 | 0 | C102、C114、C130、C156 | apply_c114_soil_scientist 等で異種資材の移動と家畜条件を扱う。全4枚が仕様上未着手、band_c.rs に定義あり。登録・選択経路の照合まで保持。 |
| space_transfer_group_d_ops | duplicate | 245 | 0 | 0 | 0 | D019、D068、D098、D101 | 粘土・葦の配置が engine/card_hooks.rs の apply_d019_crusher_plow、apply_d068_small_basket と重複。D098・D101 は別途比較。 |
| space_transfer_group_de_ops | foundation_needed | 209 | 0 | 0 | 0 | D138 #2262、E152 #2264、E015、E166 | apply_d138_pet_lover と apply_e152_bargain_hunter が家畜の置き残しと食料配置による小進歩を扱う。両仕様は未着手。稼働経路との差を確認するまで保持。 |
| space_use_extra_action_ops | production_wired | 191 | 3 | 2 | 0 | B087、C028、C131、D028 | card_events/worker.rs、model/pending_resume.rs、web.rs が追加職業条件の is_lessons_space を共有。 |
| special_field_unified_ops | foundation_needed | 422 | 0 | 0 | 0 | #728、E070、E080 #2389、E069 #2386 | enumerate_unified_sow_targets で通常畑とカード畑を列挙。畑数の集計範囲と E070 の任意性を統合する基準。 |
| special_rule_cards_ops | production_wired | 260 | 5 | 2 | 0 | B029、B027 #2878 | engine.rs と engine/animals.rs が授業・鍋利用の記録を更新。B027 付与の完了判定は別。 |
| stock_threshold_ops | removable | 213 | 0 | 0 | 0 | E100、E102、履歴 #639 | 全種・任意種・N種を切り替える旧仮説。E100 は card_events/round.rs の全種条件、E102 は round_boundary.rs の購入。可変判定に対応する保留仕様なし。 |
| stone_house_and_alt_ops | test_only | 208 | 0 | 1 | 0 | E126 #3370、E154 #3332、D119 #3301、E109 | 石の家での選択報酬、改築反応、代替大進歩費を検証。hard_cluster_6_ops の E109 言及は説明文。 `tests/stone_house_and_alt_ops.rs` |
| stone_house_bonus_ops | production_wired | 245 | 1 | 0 | 0 | C030、D034 | cards/scoring.rs が resolve_stone_house_bonus で石造ボーナスの排他を裁定。 |
| threshold_and_cache_ops | production_wired | 200 | 3 | 1 | 0 | A048、A081 #2851、B113、E039 #3362 | card_events/worker.rs の apply_a048_shaving_horse_after_wood_deposit と保留選択経路が接続。 |
| trigger_bonus_ops | test_only | 71 | 0 | 2 | 0 | D074 #3312、B039、D096 | D096 の初期木材を単体で比較。D074 の手番末返金、B039 の羊数別得点にも統合テストから参照。 `src/cards/per_card/d096.rs`、`tests/trigger_bonus_ops.rs` |
| turn_flow_ops | production_wired | 846 | 6 | 3 | 0 | A097 #3299、C140 #2717、E026 #2700 | engine.rs、pending.rs、web.rs が GrantedActionKind を共有し付与行動を再開。 |
| undeployed_person_ops | test_only | 313 | 0 | 1 | 0 | A035、C003、B108 #3049 | has_undeployed_person と deploy_undeployed_person による未配置人物の即時配置を A035 で検証。 `tests/a035_swimming_class.rs` |
| vocab_ext_ops | production_wired | 901 | 7 | 1 | 0 | A114、A161、C052、D110 | band_a.rs の RoundGatedGainRule と band_d.rs の AccumulationThresholdRule が獲得条件を表現。 |
| worker_movement_ops | production_wired | 301 | 1 | 0 | 0 | A129、B130、C150、D093 | engine/swagman.rs が WorkerMovementLedger を利用し配置履歴と再利用を扱う。 |
| worker_placement_ops | production_wired | 764 | 3 | 4 | 0 | A022、B094、D024 | engine.rs の WorkerTokenKind と model.rs の SpaceOccupancyLedger が一時労働者と複数占有を表す。 |
| worker_placement_t3_ops | foundation_needed | 741 | 0 | 0 | 0 | A092 #3339、A094、C042、D134、E125 | a092_adopt_newborn と辞退後の追加配置、手番飛ばしを定義。A092 は effects が null。worker_placement_ops を使う側で逆参照なし。 |

## Phase 2 — 互換性を維持する作業順

各行を別 Issue・別ブランチ・別 PR とする。表中の名前は末尾の `_ops` を省略。対象は重複16件と廃止候補2件の計18件。基盤17件とテスト専用21件は移行先・再現テストが確定するまで現状維持。廃止候補だけでは3件に届かないため、最初の PR に得点分野の比較を同梱し、廃止件数を増やさない。

| 順 | 対象 | 互換性と検証 |
| --- | --- | --- |
| 1 得点・再演（4） | `bonus_ledger_replay`、`stock_threshold`、`bonus_category`、`bonus_point_decision` | 前2件だけが廃止候補。後2件は比較とテスト移植に限定。旧 BonusLedger と ThresholdQuantifier は型が異なるため別型の単純な再公開を避ける。得点区分・二重加算・改変拒否・全種条件・家族人数分の支払境界を固定。#345 の選択を維持。 |
| 2 ドラフト（4） | `draft_convention`、`draft_harness_timeout`、`draft_persistence`、`draft_pool_gate` | draft、draft_timeout_harness、card_pool に寄せる。旧 DraftMode・選択 API は変換層で維持。固定シードで2〜4席の回転・同時確定・時間切れ・途中復元・相手手札の非公開・40/80境界を比較。 |
| 3 スペース反応（3） | `space_transfer_group_a`、`space_transfer_group_d`、`other_player_space_reaction` | 旧レジストリと Game の差は薄いラッパーで吸収。木・粘土・葦の保存則、人数差、相手と受益者、二重配送を検査。#2846・#3333 の未確認分と5群共通の space_resource_transfer は残す。 |
| 4 農場と費用（3） | `fence_mixed_payment`、`field_gain_and_occupation_cost`、`pass_left_farm` | 支払候補列挙と盤面変更を分離し、公開結果型を維持。A016 は [既存監査](../a016-rammed-clay-split-audit.md) の混合・無料分優先を回帰検証。畑取得と耕作の区別、職業費不足時の原子性、柵の再建と労働者回収も比較。 |
| 5 カード処理順（4） | `card_counter`、`card_play_order`、`pass_left_immediate`、`non_harvest_round_end` | 旧イベント型とカウンターの保存形式を保持。前提・費用・自己除外・閾値・3人以上の左渡し・非収穫時の発火順を固定。#2226・#2760 の対象は接続先が確定するまで移動しない。 |

### 廃止候補の確認記録

- **bonus_ledger_replay_ops**（574行・公開21項目・内部テスト6件）。[決定記録の冒頭](../rule-decisions.md#L7) は #689 で独立台帳を不採用とし、E098・E101 の点を既存残高に含める。両仕様は tested。正規の `src/model.rs` は保存値と再演値の `bonus_points` を比較し、`src/score.rs` が区分を集計する。旧イベント列を復活させる依存は提示一覧にない。復元破損検出・重複防止のテスト価値は残る。
- **stock_threshold_ops**（213行・公開9項目・内部テスト4件）。[E100](../../data/bga-card-specs/E100.json) は労働開始時の6種すべての判定で、`src/cards/band_e.rs` と `src/card_events/round.rs` が実装。[E102](../../data/bga-card-specs/E102.json) は家族数に応じた購入で、`src/cards/presets.rs` と `src/round_boundary.rs` が担当。ともに tested。旧 #639 の任意種・N種を含む切替案を求める依存は提示一覧にない。条件の境界テストは移植する。

### 各 PR の受け入れ条件

1. 着手時に最新 main と Issue・カード仕様を再確認し、監査 JSON を変更前後で比較。新しい参照や保留仕様があれば対象から外す。公開関数・型・関連項目・トレイト実装・serde 表現を個別に棚卸しする。
2. 旧パスでの利用例を外部クレート相当の統合テストに固定。同じ型・署名・意味なら旧 `pub mod` 内で `pub use crate::<移行先>::<項目>;` を使う。異なる場合は旧型・ラッパーを残す。外部利用が不明で互換性を保証できなければ削除を見送る。非推奨化と破壊的変更は別途扱う。
3. 同一入力で戻り値、失敗時の状態、ログ・再演、観測の秘匿性を比較する。内部テストの移植前に実装を消さない。台帳の対象ファイル・分類を更新し、Python の監査・テストを再実行する。
4. 最新 PR HEAD の GitHub Actions で適用対象の fmt・clippy・テスト・固定シード再現と `CI required` を確認し、同じ HEAD の独立レビューを経る。結果と URL を PR に記録する。
