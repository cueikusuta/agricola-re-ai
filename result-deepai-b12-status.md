# B帯12枚: コード内ID記載の分類と実装ステータス突合

- 対象カード: B016, B017, B058, B060, B063, B064, B068, B097, B106, B114, B135, B144
- 対象リポジトリ: `cueikusuta/agricola-re-ai`
- ブランチ: `data/b144-id-mention-audit`
- 基準コミット: `origin/main` = `6650320`（2026-12-02 Merge PR #598「アクションスペース使用時トリガー 14枚 + 累積段階語彙」）
- 作業worktree: `C:\Users\agent\work\deepai\agricola-b12`

## 第1章 全数調査（コード内のID記載の分類）

### 方法

1. `src/` と `tests/` の全 `.rs` を文字列検索し、12枚のIDが現れる箇所を列挙した。
2. 各記載を「定義（`CardDefinition` の `id`）」「効果ハンドラ」「テスト」「コメント/プリセット等の言及」に分類した。
3. 定義ごとに、それを返す関数と、`src/registry.rs::build_default_registry` からの登録行を確認した。
4. 効果ハンドラを `src/card_events.rs` で確認し、実装・休眠（no-op）・部分実装を区別した。
5. 台帳 `data/bga-card-base-ledger.csv` の `implementation_status` と、仕様 `data/bga-card-specs/<ID>.json` の `review.implementation_status` を突合した。

### 結果一覧

| ID | 定義（main） | 登録関数 | 効果ハンドラの状態 | 主なテスト | 判定 |
| --- | --- | --- | --- | --- | --- |
| B016 | `src/cards/presets.rs:1447-1461`（id 1449） | `verified_round_and_harvest_cards`（`src/registry.rs:1177`） | 実装。`src/card_events.rs:1199` + 改築後の任意厩は `src/pending.rs:221` の専用ペンディングで選択 | `src/renovation_followup_tests.rs:306,366,407,435`（4件） | implemented |
| B017 | `src/cards/band_b.rs:797-824`（id 799） | `verified_b_afterworker_simple_cards`（`src/registry.rs:1191`） | 実装。`src/card_events.rs:1893`（任意判断）+ 実行部 2303 | `src/cards/band_b.rs` の `b017_*` 6件 + `src/card_events.rs` の `b017_optional_decision_e2e_*` | implemented |
| B058 | `src/cards/band_b.rs:183-201`（id 185） | `verified_band_b_cards`（`src/registry.rs:1186`） | 実装。`src/card_events.rs:2611`（`HarvestFieldGain`） | `src/cards/band_b.rs` の `b058_*` 4件、`tests/b058_crack_weeder.rs` 7件 | implemented |
| B060 | `src/cards/band_b.rs:861-874`（id 863） | `verified_b_afterworker_simple_cards`（`src/registry.rs:1191`） | 実装。`src/card_events.rs:1902`（任意判断）+ 2322 | `src/cards/band_b.rs` の `b060_*` | implemented |
| B063 | `src/cards/band_b.rs:877-891`（id 879） | `verified_b_afterworker_simple_cards`（`src/registry.rs:1191`） | 実装（`AfterWorkerOptionalExchange` を後処理で解決。`src/card_events.rs:1905` / 2335） | `src/cards/band_b.rs` の `b063_*` | 保留（下記） |
| B064 | `src/cards/presets.rs:973-986`（id 975） | `verified_worker_bonus_cards`（`src/registry.rs:1160`） | 実装。`AfterWorkerGainIfUsed`（`src/card_events.rs:848` / 2260） | `src/cards/presets.rs` の `b064_*` 2件 | implemented |
| B068 | `src/cards/band_b.rs:509-526`（id 511） | `verified_band_b_cards`（`src/registry.rs:1186`） | 実装。`OnPlayPlowField { vegetable_only: true }` | `src/card_events.rs` の `b068_engine_path_creates_vegetable_only_field` | 保留（下記） |
| B097 | `src/cards/presets.rs:2887-2897`（id 2889） | `verified_round_start_cards`（`src/registry.rs:1181`） | 休眠。ハンドラは `src/card_events.rs:6217-6229` で常に no-op、`effect_condition_holds` も false（1985行） | `tests/ch06_round_start_gains.rs:174`（定義の存在のみ） | in_progress |
| B106 | `src/cards/presets.rs:2901-2911`（id 2903） | `verified_round_start_cards`（`src/registry.rs:1181`） | 実装。`src/card_events.rs:6244-6270` がラウンドスペースの品物を判定して獲得 | `tests/ch06_round_start_gains.rs:189,325` | 保留（下記） |
| B114 | `src/cards/presets.rs:1339-1352`（id 1341） | `verified_round_and_harvest_cards`（`src/registry.rs:1177`） | 部分実装。`src/card_events.rs:5291-5309` は食料1のみ。仕様の「穀物1か野菜1を選ぶ」段は未実装（同ファイル 5286-5290 のコメントで needs_resolution と明記） | `src/cards/presets.rs` の `b114_*` 2件 | in_progress |
| B135 | `src/cards/presets.rs:2916-2935`（id 2918） | `verified_round_start_cards`（`src/registry.rs:1181`） | 休眠。ハンドラは `src/card_events.rs:6277-6292` で常に no-op、`effect_condition_holds` も false（1997行） | `tests/ch06_round_start_gains.rs:205`（定義の存在のみ） | in_progress |
| B144 | `src/cards/band_b.rs:62-84`（id 67） | `verified_band_b_cards`（`src/registry.rs:1186`） | 実装。`gain(Space::ClayPit, Wood, 1)` / `Hollow` / `ClayPit, Reed, 1` | `tests/ch01_band_cards.rs:537-616`、`src/cards/band_b.rs` の `b144_*` | implemented |

補足:

- 12枚すべてに `CardDefinition` があり、いずれも `build_default_registry` から到達する（テスト専用の定義ではない）。
- 「言及のみ」の疑いがあったのは、`scripts/build_bga_card_specs.py` の台詞（curated effect table）と `data/bga-card-specs/*.json`・`data/bga-card-tests/*.json` であり、これらは仕様・テスト契約のデータであってエンジン定義ではない。B016/B017/B058 は同スクリプトにも表として載っているが、これは仕様JSONの生成元であり、定義の正本は `src/cards/` 側である。
- 旧ブランチ（`research/deepai-unresolved-sweep`）で確認した `src/cards.rs` の B144 定義は、main では `src/cards/band_b.rs` に移動している（main に `src/cards.rs` は無い）。

## 第2章 台帳・仕様JSONへの反映

### 反映した8枚

| ID | 台帳 | 仕様JSON `review.implementation_status` | 根拠 |
| --- | --- | --- | --- |
| B016 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・任意厩の決定フロー・4件のテストが揃っている |
| B017 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・任意判断・森林/林/切株の3テストが揃っている |
| B058 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・収穫ハンドラ・エンジン経由テストが揃っている |
| B060 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・支払い判断・6ラウンド配布がテスト済み |
| B064 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・穀物活用/漁の複合条件がテスト済み |
| B114 | `not_started` → `in_progress` | `not_started` → `in_progress` | 食料1は動くが、穀物/野菜の選択段が未実装 |
| B135 | `not_started` → `in_progress` | `not_started` → `in_progress` | 定義はあるがラウンド開始ハンドラが休眠（no-op） |
| B144 | `not_started` → `implemented` | `not_started` → `implemented` | 定義・登録・3つの獲得効果・専用テストが揃っている |

仕様JSONの `review.notes` には、B016（PR #452 の取り込み済み）、B114（部分実装の内容）、B135（休眠の理由）の3枚だけ補足を追記した。

### 据え置いた4枚（オープンPRが同じ仕様JSONを編集中）

| ID | 理由 | 現時点の実装実態 |
| --- | --- | --- |
| B063 | PR #565 が `data/bga-card-specs/B063.json` の発火順（`after_worker_space` → `before_worker_space`）を修正中 | 現行main仕様（後処理）には一致するが、修正後仕様（職業コスト支払い前）には未対応。どちらの仕様を正とするかが #565 で決まるまでステータスを確定しない |
| B068 | PR #424 が `B068.json` の語彙統一を編集中 | 定義・効果は実装済み（`implemented` 相当） |
| B097 | PR #395 が `B097.json` のテスト契約を編集中 | 定義のみでハンドラ休眠（`in_progress` 相当） |
| B106 | PR #395 が `B106.json` のテスト契約を編集中 | 実装済み（`implemented` 相当） |

この4枚は、各PRのマージ後に同じ基準でステータスを更新する（本PRの結果一覧に判定を残してある）。

### 生成器の同期

`scripts/build_bga_card_specs.py` は仕様JSON・テスト契約JSONの再生成元で、`tests/test_bga_card_specs_builder.py::test_regeneration_matches_committed_files` が生成結果とコミット済みファイルの一致を検証する。B016/B017/B058 の表エントリに `implementation_status: implemented` を追加し（B016 は notes も仕様JSONと同一に更新）、`--cards B016,B017,B058 --force` で再生成しても差分が出ないことを確認した。

## 第3章 PR

- PR: [#619](https://github.com/cueikusuta/agricola-re-ai/pull/619)（base `main`、マージはしない）
- ブランチ: `data/b144-id-mention-audit`
- コミット:
  - `docs: B帯12枚のID記載分類と実装ステータス突合の記録`
  - `data: B帯8枚の実装ステータスを実態に合わせる`
- ローカル検証: `validate_bga_card_specs.py` errors 0 / `card_verification_blockers.py` problems 0 / `validate_card_catalog.py` ok / `unittest discover -p "test_bga_card*.py"` 26 tests OK
- CI: PR 作成から数分経過しても check-run が作成されなかった（同時期の #615〜#618 も空）。pull_request トリガーの起動待ちであり、ローカルの3ゲートとPythonテストは通過済み。状況は PR #619 のコメントに記載。

