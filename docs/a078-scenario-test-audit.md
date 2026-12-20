# A078 カヌー シナリオテスト監査

対象: A078「カヌー」(Canoe)。2026-12-20 時点の `main` (`134baef`) を確認。

## 結論

この PR では実行テストを追加していない。既存のカードシナリオテスト・本番 dispatcher テスト・エンジン経路テストが、要求された発動条件・対象範囲・タイミングをすでに検証している。テストを置く `tests/` は本タスクで変更禁止であり、同じ検証を重複させないため、根拠を記録する監査 PR とした。

ただし全要件が網羅済みというわけではない。A078 固有の「木2の支払いで木が2減る」ことを直接表明するテストは既存に無く、この点は下記「未カバー」に記録した。

## 仕様・台帳・実装の一致

- `data/bga-card-specs/A078.json`（`review.status` = `bga_checked`、`unresolved_fields` 空）: 小改善、費用は木2、前提は「職業1枚以上」、1点、`after_worker_space` で `worker_space_used: fishing` のとき owner に食料1と葦1。
- `scripts/card_spec_diff.py A078` の台帳照合: 費用 `wood:2`・前提「職業1」・1点・対象2〜4人・`card_text`「累積スペース『漁』を使うたびに、追加で食料1と葦1を得る。」が仕様と一致する。差分は `review.status`（台帳 `inventory_only` 対 仕様 `bga_checked`）のみで、仕様内容の不一致ではない。
- 実装 `src/cards/presets.rs` の `A078` 定義: `[(Wood, 2)]`、1点、`CardRequirement::MinimumOccupations(1)`、`gain(Space::Fishing, Good::Food, 1)` と `gain(Space::Fishing, Good::Reed, 1)`。印刷本文・仕様と一致し、不一致は確認されなかった。

## 既存テストによる網羅根拠

| 要件 | テスト | 実際に検証している内容 |
| --- | --- | --- |
| 前提不成立（職業0枚） | `tests/card_scenarios/band_a.rs::a078_prereq_and_fishing_bonus` | 木2を持ち職業0枚で `play_minor("A078")` がエラーになる。 |
| 前提の境界（職業0枚→1枚） | `src/cards/presets.rs::verified_minor_worker_tests::a078_fishing_provides_two_types_of_bonus` | 木2・職業0枚で `can_play` が偽、職業1枚を加えると真。 |
| 効果の内容（食料1・葦1） | 同 presets テスト | `owner("A078", 2, &[Fishing, ReedBank])` で漁使用後に食料1・葦1、漁以外（葦の沼地）では増えない。 |
| 発動スペース（漁のみ） | `src/card_events/tests.rs::a078_canoe_e2e_via_verified_registry_pool` | 手組みの `CardSet` に A078 定義を置き、本番 dispatcher `dispatch_after_worker` で Forest では食料・葦が増えず event budget と card use も消費しないこと、Fishing では両効果が発火し budget 2・card use 2 になることを確認する（テスト名の "verified_registry_pool" は経緯によるもので、カード定義はテスト内で直接構築している）。 |
| シナリオ経路の加算 | `tests/card_scenarios/band_a.rs::a078_prereq_and_fishing_bonus` | 漁の累積食料 +1、葦1になる。DayLaborer では食料2・葦0のままで追加効果なし。 |
| タイミング（pause/resume） | `src/card_events/tests.rs::a078_two_fishing_effects_apply_after_engine_pause_resume` | `verified_basic_card_set(2)` の実カードを使い、`played_cards` に A078 を置いた状態で Fishing に配置すると `Transition::Paused` になり、`ChooseTriggerOrder` の resume 後に食料・葦がともに +1 され、Fishing が使用済みになる。 |

## 未カバー（既存テストで直接は表明していない点）

- 費用の支払い: A078 定義の木2は仕様・台帳・presets 定義の照合で確認でき、支払いロジック自体は `src/cards/presets.rs::verified_minor_worker_tests` の `a049_pays_exactly_one_food_to_play`（`play_validate_pay`）や `b064_is_minor_improvement_costing_wood_two_with_one_point` などで汎用に検証されている。一方、A078 を職業1枚以上の状態で `play_minor` して木が2減ることを直接表明するテストは無い。上記 presets テストの「木2で `can_play` が真」は支払い可否の確認であり、減算の確認ではない。
- 追加テストを置く `tests/`（および `.github/workflows/`、`Cargo.toml`）は本タスクで変更禁止のため、この1点は別タスクの候補として記録するにとどめ、本 PR では差分を追加していない。既存カバレッジを「網羅済み」と過大に主張しない。

## 判断

発動条件・対象スペース・効果内容・タイミングは既存テストで重複なく確認できるため、追加シナリオは不要と判断した。費用減算の直接表明のみ未カバーとして残る。

根拠: 2016年改訂版ルールの印刷本文を正とする要件、`data/bga-card-specs/A078.json`、カード台帳の照合結果、および上記の既存テスト実装。
