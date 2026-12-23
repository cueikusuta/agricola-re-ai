# A149 塗装美術家 シナリオテスト監査

## 対象・判定

対象カードは A149「塗装美術家 / House Artist」のみ。基点は current `main` `a8ed56a36d2af711071427d8013d37ce64184b73`。

**結論: 今回追加すべき実行シナリオはなく、既存テストが指定された条件を網羅している。** 本 PR はその根拠を記録する監査ドキュメントのみで、カード定義・テスト・台帳は変更しない。

## 印刷本文と定義の照合

印刷本文の確認元は `data/bga-card-base-ledger.csv` の A149 行に収録された本文転記（AGENTS.md §6 の許可範囲）と、同カードの仕様 `data/bga-card-specs/A149.json`。本文の要旨は「累積スペース『小劇場』を使うたびに、追加で部屋建設を行い、部屋1つにつき葦1安くなる」。本文全文は再掲しない。

| 項目 | 本文の要旨 | current main の定義・実行経路 | 判定 |
| --- | --- | --- | --- |
| 発動条件 | 小劇場を使うたび | `src/cards/band_a.rs` の A149 は `AfterWorkerSpaceBuildRooms { space: TravelingPlayers, reed_discount_per_room: 1 }`。`src/card_events/worker.rs` は WorkerPlaced 後に指定スペースを照合 | 一致 |
| 対象・効果 | 追加の部屋建設、部屋ごとに葦1割引 | `PendingKind::BuildRooms` を A149 起点で作り、建設ごとに1葦を減額。通常の Farm Expansion にはこの割引を付けない | 一致 |
| プレイ条件・費用 | 4人用職業、カード自体のコストなし | A149 定義は職業・4人以上・カード費用なし | 一致 |
| 発動頻度 | 使用ごと | `use_limit: None` と after-worker の走査で使用ごとに判定 | 一致 |

印刷本文と実装定義の間に修正対象となる食い違いは確認しなかった。仕様JSONの `optional: true` は `review.notes` が記録する既存の明示的ルール判断に基づく。本文の「追加アクションを得る」は任意性を明記していないため、この点は本文と反する確定事項とは扱わず、今回新たな解釈を追加しない。仕様JSONは `bga_checked`、`unresolved_fields: []`。

## 既存シナリオの網羅性

| 必要な確認 | current main の実行テストと根拠 |
| --- | --- |
| 発動条件を満たす | `tests/a149_house_artist.rs::a149_builds_two_rooms_for_one_reed_each_in_one_extra_action` は4人戦で小劇場を使用し、A149由来の部屋建設選択が現れ、選択した2部屋を建てられることを確認する。`tests/a149_room_event.rs::a149_two_paid_rooms_award_e052_before_the_same_harvest` も同じ発動経路から2部屋建設を解決する。 |
| 発動条件を満たさない | `tests/a149_house_artist.rs::a149_headless_default_uses_the_extra_action_but_other_spaces_do_not_trigger_it` は別スペース使用時に選択・建設・資源消費が起きないことを確認する。 |
| 対象範囲の境界 | `tests/a149_house_artist.rs::a149_one_reed_pays_for_only_one_room_and_rejects_an_over_budget_sequence_atomically` は葦1で1部屋だけが支払える境界、2部屋選択が失敗して状態・資源を変えないことを確認する。`a149_does_not_discount_the_ordinary_farm_expansion_action` は通常の Farm Expansion には割引が及ばないことを固定する。 |
| コスト支払い | `a149_builds_two_rooms_for_one_reed_each_in_one_extra_action` は木10・葦2から2部屋を建てた後の木・葦残高を確認する。`a149_decline_is_legal_and_does_not_pay_or_build` は辞退時に支払いも建設もないこと、`a149_identity_cost_points_prerequisites_and_four_player_eligibility` はカード自体が無償であることを確認する。 |
| 前後のタイミング | `tests/a149_room_event.rs::a149_two_paid_rooms_award_e052_before_the_same_harvest` は小劇場使用後の A149 建設を、同じラウンドの収穫へ進む前に確定し、その建設に結び付く E052 の処理を確定前プレビューとも照合する。`src/web.rs::a149_web_surfaces_and_resolves_the_optional_room_sequence` は小劇場使用直後に選択を提示し、解決するまで次の手を進めないことを確認する。 |

追加の補助確認として `tests/a149_house_artist.rs::a149_no_room_resources_creates_no_meaningless_decision` が建設可能な資源がない場合の空選択抑止を確認する。`tests/a014_carpenters_hammer.rs::a014_web_preserves_a149_choice_on_the_last_worker_before_harvest` と `tests/b145_brushwood_collector.rs::last_worker_a149_two_rooms_choose_per_site` は最終ワーカー前後の選択・支払い経路も扱う。

仕様契約 `data/bga-card-tests/A149.json` の正常・葦境界・辞退・不発・通常建設費・プレイ人数6ケースは、`data/bga-card-specs/A149.json` の `review.test_case_ids` と対応している。実行時のゲーム状態・資源支払い・タイミングは上表の Rust テストが検証している。

## 台帳状態と変更範囲

`data/bga-card-base-ledger.csv` の A149 `implementation_status` は `implemented` で、`tested` ではない。よって「台帳でテスト済み」の重複停止条件には該当しない。一方、既存の Rust シナリオは上記の通り必要な項目を網羅するため、テスト追加ではなく監査記録を作成する。

`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい artifact は追加していない。

## 典拠

- `data/bga-card-base-ledger.csv` A149 行: 印刷本文の転記、AGENTS.md §6 による原文収録の許可対象。
- `data/bga-card-specs/A149.json`: 効果・プレイ条件・既存レビュー記録。参照元として記載された `agricola.cloudfree.jp/?p=3276` は第三者Wikiであり、一次典拠とは扱わない。
- `src/cards/band_a.rs`, `src/card_events/worker.rs`, `src/card_events/action_handlers.rs`: current main の定義・発動・選択経路。
- `docs/rule-decisions.md` A149 項: 過去の誤転記修正の記録。
- 前例としての監査PR: C045 (#2290)、A088 (#2271)、A016 (#2261)。
