# A115 森林官 — シナリオテスト監査

## 対象と結論

対象は A115 森林官（Chief Forester）のみ。着手時点の `main`（`134baefd6b10d8e272e74c7e614e8dc63cc0b3f2`）に、カード定義と実行経路を通るシナリオテストが既に存在する。要求された発動条件、非発動条件、対象範囲、支払い、前後タイミングを確認した結果、現行テストで網羅済みであり、新しいシナリオを追加する差分はない。本書は既存カバレッジと印刷本文との照合結果を記録する監査文書である。

`.github/workflows/`、`Cargo.toml`、`tests/` は変更しない。`tests/a115_chief_forester.rs` は保護対象だが、同ファイルに必要な統合シナリオが揃っているため、重複するテストを別の場所へ複製せず、監査記録のみを追加した。

## 印刷本文・仕様・実装の照合

| 項目 | 印刷本文・仕様上の要点 | `main` の定義・実行 | 判定 |
| --- | --- | --- | --- |
| 種別・コスト・前提・印刷点 | 職業、コストなし、前提なし、0点 | `src/cards/band_a.rs` の A115 定義は `Occupation`、空コスト、`points: 0`。前提欄はこの定義形式に存在せず、仕様 `prerequisites: []`。 | 一致 |
| 発動条件・対象範囲 | 所有者が木材の累積スペースを使うたび | `AfterWorkerSpaceSowOneField` の対象は `Forest` / `Copse` / `Grove`。`src/card_events/worker.rs::handle_after_worker_space_sow_one_field` は WorkerPlaced 以外、スペースなし、対象外スペースを解決して終了する。 | 一致 |
| 付与する行為 | その後に畑1つだけへ種まき | 1回の決定に対して合法な (畑, 作物) 候補を提示し、選択後に通常の sow 経路で解決する。別々の候補畑が複数あっても、解決する植え付けは1つ。 | 一致 |
| 支払い | プレイ費用なし。種まきには選択した作物が必要 | A115 は `Lessons` でプレイ可能。sow 候補は現在の穀物・野菜在庫に応じて生成され、実行時に選んだ作物が在庫から減る。 | 一致 |
| 順序 | 木材スペース使用の後に追加種まき | `CardEffect::AfterWorkerSpaceSowOneField` は after-worker dispatch に登録される。実ゲームの `Game::apply_with_decisions(Forest)` は配置後に決定を提示し、決定解決後に sow と after-sow 効果を続ける。 | 一致 |
| 頻度 | 条件を満たすたび | 定義に回数制限がなく、独立した木材スペース使用ごとに発動する。 | 一致 |

仕様 JSON `data/bga-card-specs/A115.json` は `forest` / `copse` / `grove` を明示し、`fields: 1`、`optional: false`、`frequency: every_use` を記録する。カード本文は台帳 `data/bga-card-base-ledger.csv` の A115 行に記録されている。記録されたカード本文の要旨と効果定義に不一致は見つからなかった。仕様 JSON の参照は BGA カードページ等の二次資料であり、これを Lookout の一次出典として扱ってはいない。

## 既存シナリオのカバレッジ

すべて `tests/a115_chief_forester.rs` にある。テスト名を列挙する。

| 必要な確認 | 既存シナリオ |
| --- | --- |
| 定義・プレイ可否 | `a115_definition_matches_spec`、`a115_is_reachable_in_the_default_registry_and_pool` |
| 発動条件を満たす | `a115_spec_normal_forest_grants_a_one_field_sow`、`a115_grove_and_copse_also_grant_the_sow` |
| 発動条件を満たさない | `a115_spec_not_triggered_fishing_grants_nothing`、`a115_non_owner_uses_grant_nothing` |
| 繰り返し条件 | `a115_every_wood_use_fires_again` |
| 対象範囲の境界（1畑のみ・候補列挙・作物制約） | `a115_offers_every_payable_planting_and_respects_vegetable_only`、`a115_interactive_pause_chooses_cell_and_crop`。2畑を提示しても選択後に片方だけが植わり、もう片方は空のまま。 |
| 候補なし・不正な境界値 | `a115_no_candidates_resolves_without_pausing`、`a115_decision_refuses_out_of_range_candidates` |
| コストの支払い | `a115_headless_apply_sows_the_first_option` は解決後に穀物在庫が1減ること、`a115_interactive_pause_chooses_cell_and_crop` は選んだ野菜だけが1減り、未選択の穀物は変化しないことを確認。A115自体は無償プレイ。 |
| 使用前後のタイミング | `a115_interactive_pause_chooses_cell_and_crop` と `a115_headless_apply_sows_the_first_option` は実 `Game` の Forest 配置から追加 sow へ進む後置決定を確認。`a115_granted_sow_fires_the_after_sow_trigger` は付与 sow の解決後に after-sow 効果が発火することを確認。ハンドラーは `WorkerPlaced` 以外を無視する。 |
| 所有者・保存再開 | `a115_non_owner_uses_grant_nothing`、`a115_paused_decision_survives_save_load_and_resolves_once` |

テスト JSON `data/bga-card-tests/A115.json` の normal / not-triggered の2契約も、それぞれ上記の実行経路テストで裏付けられている。

## 監査範囲外・記録上の注意

- `data/bga-card-base-ledger.csv` の A115 行は `review_status=inventory_only` / `implementation_status=not_started`。仕様 JSON も `implementation_status=not_started` と記録している一方、main には定義と統合テストが存在する。これはシナリオ欠落や印刷本文との不一致ではなく、実装状況メタデータの同期課題であり、本監査では変更しない。
- 新しいカードテスト契約・fixture・artifact は追加しない。
- 公式ルール一般（種まきの処理）は 2016年改訂版 Lookout 公式ルールを正本とする。カード固有本文は上記台帳記録を照合対象とした。二次資料と一次資料の位置づけは区別した。

## 検証・制約

Rust / cargo はローカル実行しない。Rust の検証は PR の GitHub Actions `Rust CI` / `CI required` に委ねる。差分はこの監査文書のみで、Rust ソース、カードデータ、保護対象、生成 artifact を変更していない。
