# CIの実行条件・高速化方針

CI の run 数・成功率・所要時間・キャンセル率・bot 起点 run・PR critical path の計測手順と指標定義は [ci-metrics.md](ci-metrics.md) を参照してください。

2026-12-31 にマージした高速化の before/after、24h 再計測、再計測手順は [ci-after-2026-12-31.md](ci-after-2026-12-31.md) にまとめています。

2027-01-02 にマージした CI/E2E 最適化の before/after と実測の総括は [2027-01-02 総括](#2027-01-02-総括) にまとめています。

赤いチェックからの復旧手順は [ci-runbook.md](ci-runbook.md) を参照してください。

`arena/*` PR の 24h 計測と順序ゲート（fail-fast ordering）の設計は [ci-arena-fail-fast-ordering.md](ci-arena-fail-fast-ordering.md) にあります（2027-01-01 に `arena/*` PR 限定で実装済み。#4732 / #4739）。


## 目的
- 必要なテストを削らず、GitHub-hosted Ubuntu上の通常のコード変更PRを**60秒以内**に近づける。
- 60秒は達成目標であり、現状値ではない。2026-12-26 の計測では `split` 約240秒・`split3` 約208秒・`single` 432〜508秒で、通常のRust変更PRは目標を定常的に超えている（下記「テストトポロジの自動選択」）。
- 通常の文書変更ではRustのビルド・テスト・ベンチマークを省略する。コードが参照するファイルの例外は下表に示す。
- CIが必須チェックに指定されてもドキュメントだけのPRを待機状態にしない。

## 現在の仕様（早見表）

このファイルは「現在の仕様（この節）」→「詳細な仕様」→「時系列の計測ログ（末尾）」の順に並べ直しています。過去の実験結果や計測値は仕様ではありません。

PR の必須チェックは `ci.yml` の集約チェック `CI required`（lint / test / benchmark の結果を集約）と `Ledger pre-merge gate` です。以下の workflow は PR の変更パスやイベントに応じて追加で走ります。

| ワークフロー（ファイル） | 主な起動条件 | PR での扱い | 備考 |
| --- | --- | --- | --- |
| Rust CI（`ci.yml`） | 全 PR、`main`/`develop` への push、`merge_group`、`workflow_dispatch` | 全 PR で実行（変更パスにより一部ジョブを省略。draft PR は `changes` が skip され全ジョブ skip） | `CI required` を出す必須ゲート。通常の PR は `changes`（整形チェックを含む）→ `lint-parallel`（`rustfmt & clippy (parallel)`）・unit・integration・benchmark を並列 → gate。`arena/*` PR だけは順序ゲート（[ci-arena-fail-fast-ordering.md](ci-arena-fail-fast-ordering.md)）で `lint`（`rustfmt & clippy`）が先に走り、heavy ジョブはその成功を待つ。main push は UTC 4 時間バケットに 1 回だけ `changes`（整形チェック込み）→ `lint-parallel`・`test-unit`・`warm-ci-test-deps` → gate（タグ記録は gate 内）を実行（[ci-main-push-batching.md](ci-main-push-batching.md)）。main push の unit テストは split3 と同じ build-once 経路（`build-unit-archive` → `test-shards` の unit 2 シャード）で実行する。詳細は「変更ファイルごとの判定」「テストトポロジの自動選択」 |
| Pipeline Gates（`pipeline-gates.yml`） | PR は spec / spec tests（`data/bga-card-specs/**`・`data/bga-card-tests/**`）・catalog CSV・`schemas/bga-card-*.schema.json`・`tests/card_scenarios/**`・対象 script/test の変更時のみ（2027-01-02 に paths 追加）、`merge_group`、main push（限定パス）、`workflow_dispatch` | パス一致時のみ（2027-01-02 以降） | spec validator・blocked-card register・card catalog audit、report-only の docs リンク検査（非ブロッキング）。PR の Python validator の単一所有者 |
| Script test suites（`script-tests.yml`） | 変更パスつき PR（`scripts/**`・`tests/**`・`tests_harness/*.rs`・`Cargo.toml`・`.github/workflows/**`・`src/cards/**`・`src/registry*`・`data/**`・`schemas/bga-card-*.schema.json`・`docs/card-catalog-ae-*.csv`・`build.rs`）、`workflow_dispatch` | パス一致時のみ | `python3 scripts/run_script_tests.py`。ローカル実行も同じコマンド。`test_bga_card_specs_builder.py` もここで実行する |
| Card and player audits（`card-audits.yml`） | 変更パスつき PR（`src/**/*.rs`、下記 5 本の対象 script、カード系 data、対象テスト等）、`workflow_dispatch` | パス一致時のみ | player field / card reachability / status drift の 3 検査。report-only の台帳 drift / sync 報告は 2027-01-02 に削除（`Ledger pre-merge gate` が単一所有者） |
| BGA Card Spec Contract（`bga-card-contract.yml`） | main push（`data/bga-card-specs/**`、`data/bga-card-tests/**`、schemas、builder 等）、`merge_group`、`workflow_dispatch` | 起動しない（2026-12-31）。PR の spec validator は Pipeline Gates、builder 再現テストは Script test suites が実行する | main push では spec validator 自体も実行。PR での重複起動を削除した |
| Card Japanese Effect Labels（`card-ui-serde.yml`） | `web/index.html`・`tests/test_card_effect_labels.cjs` の PR / main push | パス一致時のみ | |
| Browser UI E2E + Full Game（`web-e2e.yml`） | PR は ready（draft でない）かつ Web 関連パス変更時のみ自動実行（`paths` フィルタ、`!src/web/tests.rs` を除く）。main は `workflow_dispatch`、`nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`（日次 cron `0 19 * * *` は現在不発）。main への merge push では自動実行しない（2026-12-31） | ready PR が paths に一致したとき（ラベル条件なし、`ready_for_review` を含む）。`arena/*` PR は `pull_request` では起動せず、同一 HEAD の Rust CI が success で終わった `workflow_run` でのみ実行する（順序ゲート。#4732 / #4739）。`workflow_run` は `branches: [arena/**]` に限定し、同一リポジトリの PR かつ Rust CI が success のときだけ `select` 以降を実行する（fail / draft では job を skip）。`select` と `build-server` は並列に開始し、`browser-ui` が両方を待つ（#4678）。shard の matrix は `fail-fast: true` で、失敗した shard の Playwright が落ちた場合は Full Game を実行しない（#4688）。PR 差分から影響する e2e ファイルだけを選択実行し、共有ファイル変更や判定不能時は全件実行（下記「Browser UI E2E の選択実行」）。draft は job を skip し runner を使わない。一致しないが Web 実挙動を受入確認に含む PR は手動 dispatch 必須 | `pull_request` に paths フィルタと `types: [opened, synchronize, reopened, ready_for_review]` を付け、非該当 PR は run 自体を作らない。draft 中の push は job-level `if` で skip し、ready にした時点の HEAD で実行する。同一 PR の連続 push は workflow-level concurrency の `cancel-in-progress: true` で先行 run をキャンセルする。`src/engine.rs`・`src/returning_home.rs`・`scripts/check_web_decision_types.py` など共有経路は paths に含めず、Web 受入が明示された非該当 PR は `gh workflow run web-e2e.yml --ref <branch>` で最新 HEAD を実行・全成功確認する。階層化前に作られたブランチは main 取り込みまで旧 workflow も起動する |
| G0 gate（`g0-gate.yml`） | `nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`、手動 `workflow_dispatch` | 実行しない | 自動既定値は 1,000 episodes 等の固定値 |
| Mode-wide Simulator Verification（`mode-verification.yml`） | `nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`、手動 `workflow_dispatch` | 実行しない | `cancel-in-progress: false` |
| Nightly Gates Fallback（`nightly-gates-fallback.yml`） | main push の **成功した** Rust CI 完了を `workflow_run` で受け、G0 gate / Mode-wide / Ledger Daily Check / Browser UI E2E の最新 main 完了 run の `createdAt` から24時間経過しているものだけを `workflow_dispatch`。UTC 日付ごとの Git tag claim で重複を防止 | 実行しない | `schedule` 不発の代替。`actions: write` / `contents: write` を使用 |
| Ledger Daily Check（`ledger-daily-check.yml`） | `schedule`（`0 15 * * *`）と `workflow_dispatch`。schedule は現在不発。main の成功した Rust CI 完了を受ける nightly-gates-fallback から24時間ガードで `workflow_dispatch`、失敗時は T3 統合担当/Captain が手動 dispatch | 実行しない | 同期 PR は作らない。read-only の drift チェックのみ。job 名は `ledger-check` |
| Ledger pre-merge gate（`ledger-premerge-gate.yml`） | `pull_request`（`opened` / `synchronize` / `reopened`。paths フィルタなし） | 全 PR で実行（チェックは常に報告）。台帳関連パス（カード ID を含むパス・`data/bga-card-specs/**`・`src/cards/**`・`src/registry*`・`tests/card_scenarios/**`・台帳 CSV・sync 系 script）を触る PR だけ base/head fetch と gate 評価を実行し、それ以外は step summary に skip を記録して success（2027-01-02） | 必須チェック（branch protection の required checks は `CI required` と `Ledger pre-merge gate`）。`vars.LEDGER_PRE_MERGE_REQUIRED=true` のとき required モード、未設定時は report モード。`edited` やラベル操作では起動しない |
| Ledger gate override（`ledger-gate-override.yml`） | `pull_request`（`labeled` / `unlabeled` / `edited` の base 変更）、`issue_comment`（override ラベル付き PR） | `vars.LEDGER_PRE_MERGE_REQUIRED=true` かつ override ラベル関連のイベントのみ | report モードでは job が skip される。Checks API で required 名 `Ledger pre-merge gate` の check run を書き換える |
| Rustfmt autofix（`rustfmt-autofix.yml`） | `ci.yml` の `lint` または `lint-parallel` 失敗時（`workflow_call`）、`workflow_dispatch` | PR の lint 失敗時のみ（同一リポジトリ PR） | lint 失敗時、同じ HEAD のときだけ整形コミットを作る。`workflow_run` 起動は廃止（成功・キャンセル完了でも run が作られていたため） |
| Card implementation report（`card-implementation-report.yml`） | main push（カード関連パス）、`workflow_dispatch` | 実行しない | |
| paired-eval / perf-baseline / mass-batch-smoke / episode-data / m13 / m8-evidence | 専用パスの PR、または `workflow_dispatch` のみ（`m8-evidence` は `g0-gate` からの `workflow_call` が主経路） | パス一致時のみ / 既定なし | 長時間の評価は自動では走らない |

ワークフロー定義の正本は `.github/workflows/*.yml` です。この表と定義が食い違う場合は workflow 定義を優先し、この表を更新してください。

## main push の Rust CI 軽量経路（2026-12-28）

- 2026-12-28 の #4175 は main への merge ごとの Rust CI を 30 分間隔の `schedule` に移したが、GitHub Actions の scheduled workflow は実際には発火せず（`event=schedule` の run が 0 件）、#4202 で main push トリガーを復旧した。
- 本変更では、main push の Rust CI を `changes` → `lint` → `cargo test (unit)` に限定する。`test-integration` は PR、`merge_group`、`workflow_dispatch`、`develop` への push でのみ実行する。`benchmark` は 2027-01-02 以降、PR では `perf` ラベル付与時のみ、main push では UTC 4 時間バケットの検証時（かつ性能対象パスの変更時）のみ実行する。
- 2026-12-31 に main push の検証を **UTC 4 時間バケットで 1 回**にバッチ化した（[ci-main-push-batching.md](ci-main-push-batching.md)）。`changes` の `Main push batch gate`（`scripts/ci_main_batch_gate.py`）が現在 main HEAD か確認し、バケットタグ（`refs/tags/ci-main-batch/<YYYY-MM-DDTHH>`）が未記録の push だけ `changes` 内の整形チェック・`lint-parallel`・`test-unit`（と `warm-ci-test-deps`）を実行する。タグは `CI required` 成功後にそのジョブ内のステップが記録するため、キャンセル・失敗した検証は次の push が再試行する。タグ記録済みの push は `validation_scope=main-batch-skipped` として `CI required` が成功する。`schedule` は使わず push を心拍にし、API 失敗時は fail-open で検証を実行する。PR / `merge_group` / `workflow_dispatch` 経路は不変。
- main push の unit は既存の `test-unit` ジョブを使い、`--lib` を `ci-test-unit` プロファイルで実行する。main push では `test`（single の全テスト）と `test-integration` をスキップし、`CI required` は `changes` success、`lint-parallel` success、`test-unit` success、残り skipped を正常とする（`lint` ジョブは `pull_request` かつ `arena/*` のときだけなので main push では常に skipped）。`data/bga-card-specs/**` のみの main 変更は従来どおり `test` の data-specs 経路を実行する。
- `workflow_dispatch` は concurrency group を `rust-ci-dispatch-<ref>` に分離する。main push（`rust-ci-refs/heads/main`）の `cancel-in-progress` が手動の全検証をキャンセルしないようにする。
- `CI required` の gate は `validation_scope=main-unit-only|main-batch-skipped|full|data-specs-only|docs-only` をログと step summary に記録し、軽量 main と全検証の成功を区別できるようにする。
- **失う検証範囲**: main マージ後の integration テストは CI が自動では回さない。PR CI は個々のブランチで完全な検証を行うが、複数 PR が個別には green でも統合すると壊れる意味的マージ競合は main では検出されない。必要なら merge queue（`merge_group`）を使うか、分離された concurrency group の `workflow_dispatch` で手動実行する。性能ベンチマークは main push の 4 時間バケット検証で 1 回実行し、PR では `perf` ラベルを付けたときだけ実行する。
- 根拠: 2026-12-28 の 24 時間で main push の Rust CI は 240 run / 1,020 分、うち 169 run / 538 分が concurrency によるキャンセルだった。main push の作業を lint + unit に絞ると、integration と benchmark の分だけ削減できる。1,020 分は run 時間ベースの観測値、削減率は個別 run の job 時間からの推計であり、ランナー消費額の実測値ではない。数値の定義と測り方は [ci-metrics.md](ci-metrics.md)。

## 開発支援スクリプトの検証
リポジトリ直下で `python scripts/run_script_tests.py` を実行する。GitHub Actions の Script test suites と同じ検査で、個別のテスト名は `-v` で表示できる。Python のテストは `tests/test_名前.py` に unittest 形式で置く。scripts 配下の test_*.py、tests のサブディレクトリに置いたテスト、収集件数がゼロのモジュール、全体で40件未満の場合はエラーになる。

性能レポートの統合だけを確認する場合は `python -m unittest discover -s tests -p test_perf_merge.py -v` を使う。旧 scripts/test_perf_merge.py の検証はこのテストに統合した。

## 変更ファイルごとの判定
| 変更対象（各行のパスのみの場合） | rustfmt | clippy | cargo test | M1/M2/M7ベンチマーク |
| --- | --- | --- | --- | --- |
| Markdown、通常の `docs/**`・`scripts/**`、`schemas/**`、通常の `data/**`、`.github/ISSUE_TEMPLATE/**` | スキップ | スキップ | スキップ | スキップ |
| `data/bga-card-specs/**` | スキップ | スキップ | 仕様を直接読む統合テストとユニットテスト | スキップ |
| `tests/**`、`src/**/tests.rs`、`src/**/*_tests.rs`、`src/cards/band_*.rs`、`docs/m8-evidence-requirements.json`、`scripts/run-windows.ps1` | 実行 | 実行 | 通常 | スキップ |
| その他のRustソース、`Cargo.toml`、`Cargo.lock`、`build.rs`、`.cargo/**` | 実行 | 実行 | 通常 | main push の 4 時間バケット検証時のみ（PR は `perf` ラベルで実行） |
| `web/**`、`src/web.rs`、`src/web/**` | 実行 | 実行 | 通常 | スキップ |
| `.github/workflows/**`、ツールチェーン設定、その他の未登録パス | 実行 | 実行 | 通常 | スキップ |
| PR に `perf` ラベル（変更パスに関わらずベンチマークをオプトイン） | 変更パスによる | 変更パスによる | 変更パスによる | 実行 |
| PR（`perf` ラベルなし） | 変更パスによる | 変更パスによる | 変更パスによる | スキップ（main push で事後実行） |
| `workflow_dispatch`（既定）、`merge_group` | 実行 | 実行 | 通常 | 実行 |
| `workflow_dispatch` で `data_specs_only=true`（台帳同期PR用） | スキップ | スキップ | 仕様を直接読む統合テストとユニットテスト | スキップ |

PR時はPRのベースブランチとの差分、main/developへのpush時は直前コミットとの差分を判定する。PRとpushの重複実行を避けるため、`issue/**` へのpushではなくPRでCIを走らせる。未公開PRブランチの検査が必要なら手動実行する。

ベンチマーク（M1/M2/M7 と `card_pool_report`）は 2027-01-02 以降、PR では **`perf` ラベルを付けたときだけ**実行する（変更パスに関係なくオプトイン）。main push では `changes` の `perf` フィルタで判定し、UTC 4 時間バケットの検証（`main_verify_due=true`）かつ性能対象パスの変更時にだけ実行する。対象は `src/**`（テスト専用モジュール `src/**/tests.rs`・`src/**/*_tests.rs`、`src/cards/band_*.rs`、ブラウザ UI/HTTP 層の `src/web.rs`・`src/web/**` を除く）と `Cargo.toml`・`Cargo.lock`・`build.rs`・`.cargo/**` のみ。`workflow_dispatch` と `merge_group` は従来どおり常に実行する。`CI required` はベンチマークが実行対象のときだけ成功を要求し、スキップ時は成功する。ラベル追加だけでは CI は再起動しないため、追加後に push するか `gh workflow run ci.yml --ref <branch>` で再実行する。

- 計測（2026-12-30T17:00Z〜2026-12-31T17:00Z、Rust CI 459 run）: ベンチマーク job は 453 件作られ、実行 243 件（success 205・cancelled 32・failure 6）、skip 210 件（main push・整形ゲート前のスキップ等）。実行分は 617.7 runner 分（PR 506.9 分・`workflow_dispatch` 110.8 分・median 2.85 分・p90 3.4 分）。
- PR 実行 188 件のうち 168 件（454.4 分）を GitHub API のコミット→PR→変更ファイル対応で分類すると、新フィルタでスキップされるのは 55 件 / 144.1 分（31.7%）: `src/web.rs` のみ 19 件 55.2 分、`.github/workflows/**` のみ 16 件 73.4 分、`web/index.html` のみ 2 件 6.2 分、`src/web/tests/**` のみ 2 件 6.4 分。未対応 20 件（52.5 分）を同じ比率で按分すると PR 分の削減は約 160 分/日、ベンチマーク全体の約 26% と見積もる。Rust CI 全体（直近 6h 換算 約 5,400 分/日）の約 3% に相当する。
- 検出を弱めない範囲に限定した: 性能対象パス（ゲームエンジン・カード実装の Rust ソース、`Cargo.toml`/`Cargo.lock`/`build.rs`/`.cargo/**`）の変更は main に取り込まれると 4 時間以内に必ず 1 回ベンチマークが走る。PR 単位の実行は `perf` ラベルで明示的にオプトインできる。

### `perf` ラベル起動への変更（2027-01-02）

- 計測（2027-01-01T21:13Z〜2027-01-02T03:13Z、6 時間、Rust CI 197 run）: ベンチマーク job の実行は 73 件 / 188.5 runner 分。内訳は PR 36 件 / 99.1 分（`perf` ラベル付き PR は 0 件）、`workflow_dispatch` 33 件 / 89.5 分、main push 4 件（キュー中キャンセルのみで実時間 0 分）。
- 新しい条件では PR 分 36 件 / 99.1 分（6 時間あたり全体の約 50%）が消え、main push の 4 時間バケット実行が最大 2 件 / 約 5 分増える見込み。ネット −95 分 / 6 時間程度。
- `workflow_dispatch` 分は計測 run 側の運用課題なのでこの変更の対象外。`merge_group` は常時実行のまま。

実行条件の正本は [ci.yml](../.github/workflows/ci.yml) の `changes` と各ジョブの `if`。複数パスを含む場合は各行の対象を合わせ、通常テストが対象なら仕様限定実行を兼ねる。集約ジョブ `CI required` は変更判定と対象ジョブの成功を確認する。省略されたジョブは実行済みに数えない。

整形チェック（旧 `format-check` ジョブ、チェック名 `rustfmt fast check`）は `changes` ジョブ内の `Check Rust formatting` ステップで実行する。`changes` が走るイベントで Rust に関係する変更（`rust` / `embedded`）のときだけ checkout と `cargo fmt --all -- --check` を行い、docs-only PR ではどちらも行わない（2027-01-01 に別ジョブから統合。詳細は「整形ゲートの `changes` 統合（2027-01-01）」）。

## fmt/clippy ゲート（2026-12-31 に並列化）

現在の構成（2027-01-01）: `ci.yml` は同じ lint 本体を共有 reusable workflow `rust-lint.yml` 経由で 2 つのジョブから呼ぶ。`lint-parallel`（チェック名 `rustfmt & clippy (parallel)`）が通常の PR・main push・`merge_group`・`workflow_dispatch` で重いジョブと並列に走り、`lint`（チェック名 `rustfmt & clippy`）は `arena/*` PR だけで実行して重いジョブの前提になる（順序ゲート #4732）。重いジョブ（`test`、`test-unit`、`test-integration`、`build-integration-lib`、`build-unit-archive`、`benchmark`）は `needs: [changes, lint]` を持つが、`arena/*` 以外では `lint` が skipped なので待ちは発生しない。`CI required` は `lint` / `lint-parallel` のうち実行された側の結果を判定する（両方 success のときは異常として失敗）。

以下は 2026-12-31〜2027-01-01 の計測記録です。

整形チェック（`rustfmt fast check`）は当初 `format-check` という独立ジョブで約 10〜20 秒（マージ後の実測は 6〜21 秒・中央値 12 秒）で走っていたが、2027-01-01 の #4670 で `changes` ジョブ内の `Check Rust formatting` ステップへ統合し、独立ジョブとチェック名は廃止した。`changes` が整形チェックを通したときは `fmt_checked=success` が `lint` / `lint-parallel` に渡され、`rust-lint.yml` は同じ `cargo fmt --check` を繰り返さない（#4737）。整形違反の場合は `changes` が失敗し、`fmt_checked=failure` を受けた lint 側が同じ違反で失敗して `rustfmt-autofix` を起動する。2026-12-31 の 06:14〜12:14 JST（6 時間）の Rust CI では失敗 26 件のうち 11 件が lint 起因で、そのうち 9 件が整形違反だった。整形は `rustfmt & clippy` の最初のステップで 14〜23 秒で検出できたが、並列化（#4543）以降は重いテスト job が完了するまで走り続け、1 件あたり平均 14.5 job-min（9 件で 159 job-min）を無駄にしていた。`format-check` を重い job の `needs` に挟むと、整形違反の run は重い job を起動せずに落ちる。代償は正常 run の critical path +10〜20 秒（`changes` 8 秒の後に直列。マージ後の実測は 10〜20 秒）と、`rustfmt` の二重実行（`lint` 側は autofix のトリガーとして現状維持）。clippy 違反（6 時間で 2 件、約 85 秒で検出）は従来どおり重い job と並走する。

- 2026-12-31 の変更前（緑の PR run 14件、2026-12-31 00:00〜00:15 UTC）: `rustfmt & clippy` の所要は中央値 87秒（clippy 単体 62〜72秒）で、`lint` 完了後に重いジョブが始まっていた。実働 critical path（changes + lint + 最長の重いジョブ + gate）は中央値 402.5秒（316〜555秒）、ジョブ合計は中央値 845.5 job-second。
- 変更後（PR #4543、run 52869426566 attempt 2、runner queue 待ちなし）: changes 5秒の直後 7〜9秒で `lint` 84秒・unit 222秒（build 81 + run 119）・integration 1/2 259秒・2/2 176秒・benchmark 204秒が一斉に開始し、critical path は 267秒（中央値 402.5秒から約 135秒短縮）。ジョブ合計は 953 job-second で同規模（split3 構成）。
- トレードオフ: `lint` が失敗した run は、従来は重いジョブを起動せず 40〜90秒で終わっていたが、今後は並走するテストの完了を待ってからゲートが落ちる。直近 37 PR run（2026-12-30〜31）では lint 失敗は 5件（15%）。
- マージ後（#4612、2026-12-31 13:13:20Z〜15:35Z の PR Rust CI run 46 件）の実測: `rustfmt fast check` が失敗した 3 件（run 52973015295 / 52973604256 / 52975778905）はいずれも unit / integration / benchmark を skipped にし、同ブランチの直後の run の実測から合計 約 31.5 job-min の重いジョブが起動しなかった。成功 36 件の fast check 所要は 6〜21 秒（中央値 12 秒）で、重いジョブは完了の 2〜4 秒後に開始しており、critical path への追加は 10〜20 秒。clippy 起因の lint 失敗 2 件（52976102943 / 52976941249）は従来どおり重いジョブを並走させた。計測の詳細は [ci-after-2026-12-31.md](ci-after-2026-12-31.md)「終盤マージ分のマージ後観測」。
- clippy の incremental キャッシュ（PR #4638、2026-12-31）: `lint` の clippy ステップで `CARGO_INCREMENTAL=1` を有効にし、`target/debug/incremental` を per-run キー＋`restore-keys` の `actions/cache` で保存する（rust-cache はキーが不変のため更新されない）。lint 範囲（`--locked --all-targets --all-features -- -D warnings`）は同じ。直近成功 39 run の clippy ステップは中央値 65 秒（job 89 秒）だったが、`src/lib.rs` を 1 行触った run（53012750285）では clippy 29 秒・job 63 秒になった（restore 2 秒 + save 3 秒を含む）。incremental アーカイブは約 344 MB/run で、リポジトリのキャッシュ上限 10 GB を早く消費する点がトレードオフ。
- 以下は 2026-12-26〜27 時点の「先行ゲート（早期失敗）」設計の記録。

- 失敗時の確定は、整形違反で約25秒、clippy 違反で約50〜100秒。以前は重いジョブが並走したまま `cargo test` / `benchmark` の完了（200〜500秒）を待ってから実行全体が失敗になっていた。
- 2026-12-26 時点の直近100実行では失敗27件のうち整形8件・clippy 8件。これら16件で本来不要だった重いジョブの実行時間は整形失敗分 1,757秒、clippy 失敗分 3,534秒（合計約88 job-min／100実行）。失敗分の `lint` 所要は整形 6〜18秒、clippy 35〜82秒。
- 成功した実行では `cargo test`（unit/integration）の開始が `lint` の完了（60〜85秒）だけ後ろにずれ、実行全体の壁時計は約60〜75秒伸びる（例: 214秒→283秒）。ジョブの総実行時間は変わらない。
- `data/bga-card-specs/**` のみの変更では `rust` が false で `lint` がスキップされ、`test` は `needs.lint.result == 'skipped'` のまま `scripts/run_spec_tests.py` が仕様統合テストと `--lib` ユニットテストを実行する。per-card のユニットテストは仕様JSONの `implementation_status` などを直接検証するため、台帳同期だけの変更でも実行しないと、PRのCIは通るのに main の `cargo test (unit)` が落ちる（2026-12-26 の #3681 → #3690: C060 の `implementation_status` 変更で、ユニットテストを実行しないPR 6実行と main push 1実行が失敗し、21分後に修正）。
- 2026-12-27: `needs` に `lint` が入ったことで、`lint` がスキップされる data-only PR では `needs.lint.result == 'skipped'` の分岐に入らず `test` 全体がスキップされ、`CI required` が失敗していた（#3696）。スキップされた依存ジョブは自動的に後続もスキップするため、`test` の `if` に `always()` を付けて data-specs-only 経路を実行させる（`always() && (needs.lint.result == 'success' || needs.lint.result == 'skipped') && ...`）。
- 2026-12-27: `GITHUB_TOKEN` の push では `pull_request` の CI が起動せず、`workflow_dispatch` で回しても PR の必須チェックには数えられない。`ledger-sync.yml` はリポジトリ専用 GitHub App（`vars.LEDGER_SYNC_APP_CLIENT_ID` / `secrets.LEDGER_SYNC_APP_PRIVATE_KEY`）のトークンで checkout・commit・PR 作成を行い、通常の `pull_request` CI が自動で走るようにする（未設定時は `GITHUB_TOKEN` にフォールバック）。`ci.yml` の `workflow_dispatch` 入力 `data_specs_only=true` は手動のデータ限定 CI 用に残す。（2026-12-30 以降 `ledger-sync.yml` は廃止され、台帳同期は PR の `Ledger pre-merge gate`、日次の read-only チェックは `ledger-daily-check.yml` に移った。手順は [ai-tasks.md](agents/ai-tasks.md) を参照）
- `CI required` の判定は変えていない。`lint` が失敗すると、並走するジョブの結果にかかわらず `CI required` が「rustfmt & clippy did not pass」を出して失敗する（並列化前は後続がスキップされていた）。

## lint 自動修正（PR ブランチへの bot コミット）
`.github/workflows/rustfmt-autofix.yml` は同一リポジトリ PR の `ci.yml` の `lint`（`arena/*` PR）または `lint-parallel`（それ以外）が失敗したとき、reusable workflow（`workflow_call`）として呼ばれ、失敗した検査に応じて修正する。整形違反のときは `chore(fmt): apply rustfmt`、整形が通っている（clippy 違反の）ときは `chore(clippy): apply clippy fixes` のコミットを PR ブランチへ通常 push（force 禁止）する。どちらの経路でも整形後に `cargo clippy --fix`（MachineApplicable のみ）と `cargo fmt --all` を実行し、整形失敗の背後に隠れていた clippy 違反も同じ bot コミットで解消する。どちらも `github-actions[bot]` 名義で、ジョブは `clippy` 共有キーの Cargo キャッシュを使う。ワーカーがローカルで cargo を実行できない制約（[AGENTS.md](../AGENTS.md) 第18項）の下で、lint 失敗の往復を削るための仕組み。2026-12-31 の 24 時間で Rust CI の失敗 166 件のうち clippy 34 件・rustfmt 34 件を占め、そのうち 8 件は `chore(fmt)` 修正コミットの直後に clippy で失敗し直していたため、clippy の自動修正を opt-in から通常の PR lint 失敗経路にも広げた。

- 呼び出し元: `ci.yml` の `rustfmt-autofix` ジョブ。`needs: [changes, lint, lint-parallel]` で `failure() && (needs.lint.result == 'failure' || needs.lint-parallel.result == 'failure')`、`github.event_name == 'pull_request'`、head が同一リポジトリ（`github.event.pull_request.head.repo.full_name == github.repository`）、head ref がデフォルトブランチでないときだけ `uses: ./.github/workflows/rustfmt-autofix.yml` を呼ぶ。これにより run は lint 失敗時だけ作られる（従来の `workflow_run` は成功・キャンセル完了でも run を作り、直近 1h49 で 83 run 中 55 が skipped だった）。
- 権限: 権限は呼び出し元ジョブの job-level `permissions`（`contents: write`・`actions: write`）に限定し、ワークフロー全体は読み取りのまま。fork PR では GitHub が `GITHUB_TOKEN` を読み取り専用にし、さらに上記 `if` でジョブ自体を実行しないため書き込み経路に入らない。`secrets: inherit` で `RUSTFMT_AUTOFIX_TOKEN` を渡すが、未設定時は `github.token` を使う。
- 対象: `resolve` ジョブが `inputs.head_ref` と `inputs.head_sha` を受け取り、失敗 HEAD の枝が既に進んでいれば `ls-remote` で検知して何もしない（`eligible=false`）。確認できた HEAD のときだけ書き込みジョブ `rustfmt` が走る。
- ループ防止: 整形差分がなければ push しない。HEAD が既に `chore(fmt): apply rustfmt` で始まる場合は処理を飛ばす。push は fast-forward のみで、実行中にブランチが進んで reject された場合は次の push 実行に任せる。
- トークン: 既定は `GITHUB_TOKEN`（`github.token`）。この場合 bot コミットに `[skip ci]` を付け、bot push で発生する pull_request ワークフロー（actor が `github-actions[bot]` として承認待ちの `action_required` になる）を抑制する。代わりに push 後に `gh workflow run ci.yml --ref <head>` で新しい HEAD の ci.yml を一度だけ起動する（同じ SHA の ci.yml run が既にあれば起動しない）。リポジトリ Secret `RUSTFMT_AUTOFIX_TOKEN`（PAT 等）が設定されている場合は `[skip ci]` を付けずにそのトークンで push し、通常の pull_request イベントで CI を走らせる（workflow_dispatch は使わない）。
- concurrency: workflow レベルではなく書き込みジョブ（`rustfmt`）に置き、その手前に `resolve` ジョブを置く。`resolve` が「対象ブランチの現在 HEAD == `inputs.head_sha`」を `ls-remote` で確認して `eligible=true` のときだけ `rustfmt` ジョブが並行グループ `rustfmt-autofix-<repository>-<head_ref>-<head_sha>` に入る。グループには head SHA も含めるので、古い HEAD の実行が新しい HEAD の writer を取り消すことはなく、writer は checkout 後に branch HEAD を再確認し、非 force の push で同一 HEAD の 1 回だけ成功する。ci.yml の `rust-ci-<PR番号>` と同じグループにすると、差分がない場合でも ci.yml をキャンセルしてしまうため分けている。clippy opt-in は `clippy-autofix-<repository>-<ref>` で別管理。
- 注意点: 自動修正コミットは HEAD を進めるため、進行中の独立レビュー・自動レビューの対象 HEAD は新しい SHA に読み替える必要がある。ドラフト PR も対象。既存の `rustfmt & clippy` チェックはそのまま残る。fmt 違反の検出は従来どおり ci.yml の `Check Rust formatting` が行い、`CI required` の判定も ci.yml のみ。autofix は失敗後に修正コミットを作るだけなので、修正後は新しい HEAD で CI がもう一度必要になる（修正到着は失敗 run の完了後）。
- clippy 自動修正: PR の `lint` 失敗が rustfmt ではなく clippy だった場合も同じ reusable workflow が `cargo clippy --fix --locked --allow-dirty --allow-staged --all-targets --all-features` と `cargo fmt --all` を実行し、MachineApplicable な差分があれば `chore(clippy): apply clippy fixes`（`GITHUB_TOKEN` 経路では `[skip ci]` 付き）を push する。ループ防止は修正種別ごとに行い、`chore(fmt)` コミットの後に別途見つかった clippy 修正は1回だけ適用できる。手動実行 `gh workflow run rustfmt-autofix.yml --ref <branch> -f apply_clippy_fixes=true` も従来どおり残す。push 後は既存の rustfmt 経路と同じく `ci.yml` を1回だけ dispatch し、残る clippy 警告やテストは CI で検証する。コンパイルエラーなど自動適用できない失敗では差分がなく、追加のコミットは作らない。
- autofix 再実行の dispatch（2027-01-02）: `GITHUB_TOKEN` 経路の再実行は `gh workflow run ci.yml --ref <head> -f autofix_pr=<PR番号>` で起動する。入力 `autofix_pr` があると (a) ci.yml の concurrency を PR の run と同じ `rust-ci-<PR番号>` に置き、同じブランチへの新しい push の run が古い bot コミットの再実行を取り消す（従来は `rust-ci-dispatch-<ref>` で別グループだった）、(b) `workflow_dispatch` でも走っていた M1/M2/M7 seeded performance をスキップする（PR は `perf` ラベル時のみ実行するため、autofix 再実行はベンチマーク要求ではない）。`autofix_pr` を定義していない古い PR ブランチでは `gh workflow run` が入力を拒否するので、失敗時に `autofix_pr` なしの dispatch へフォールバックする。計測（2027-01-01T19:27Z〜2027-01-02T07:27Z の 12 時間、Actions jobs API）: bot が dispatch した ci.yml run は 23 件・265.3 job-min（平均 11.5 分）。23 件すべてで seeded benchmark が走り合計 62.5 job-min、13 件の 113.8 job-min は同じブランチへの新しい push の後（＝古い HEAD）に実行されていた。autofix ジョブ自身は #4838 の fmt-only 経路で 1 件 2.19 分（31 件 68.0 分/12h）から約 0.48 分（fmt 判定は `Detect lint failure kind` で行う）に短縮済み。
- 既定の `GITHUB_TOKEN` 経路では、ci.yml を `workflow_dispatch` で起動するため check run は commit に付くが、PR のチェック一覧（`statusCheckRollup`）に表示されない場合がある（2026-12-27 に PR #3788 の bot コミットで確認）。PR 画面のチェック表示を確実にしたい場合は `RUSTFMT_AUTOFIX_TOKEN` を設定する。
- 運用上の注意: 失敗 run の所要は中央値 12 秒（2026-12-26 の実測）で検出自体は既に速い。このワークフローの目的は検出の高速化ではなく、失敗 run と修正の往復そのものを減らすことにある。

## 重いワークフローの階層化（2026-12-28）
PRの必須チェックは軽量な`ci.yml`の`CI required`集約（lint/test/benchmark）だけにし、重いジョブをPRの既定経路から外す。PRの`critical path`を決めていたG0 gate・Mode-wide Simulator・Browser UI E2E・Browser UI Full Gameは、次の階層で実行する。

| ワークフロー | 既定の起動 | PRからの明示実行 |
| --- | --- | --- |
| `g0-gate.yml` | `nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`、手動 `workflow_dispatch` | なし |
| `mode-verification.yml` | `nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`、手動 `workflow_dispatch` | なし |
| `web-e2e.yml`（Browser UI E2E + Full Game） | `workflow_dispatch`、`nightly-gates-fallback.yml` から最大24時間に1回 `workflow_dispatch`（日次 cron `0 19 * * *` は現在不発）。main への merge push では自動実行しない（2026-12-31） | ready（draftでない）PRが`web/**`・`src/web.rs`・`src/web/**`（`!src/web/tests.rs`を除く）・`tests/e2e/**`・`package.json`・workflowを変更したとき（pathsフィルタで自動。`ready_for_review`で起動）。draftはjobをskipし連続pushは先行runをキャンセル。paths非該当やdraftのまま実行が必要なPRは`gh workflow run web-e2e.yml --ref <branch>`で手動実行し最新HEAD全成功を確認 |

- PR が Web 関連パス（`web/**`、`src/web.rs`、`src/web/**` のうち `!src/web/tests.rs` を除く、`tests/e2e/**`、`package.json`、`.github/workflows/web-e2e.yml`）を触ると、ready（draft でない）PR では自動で E2E スモークと Full Game が同じビルド済みサーバーで起動する。draft 中の push は job を skip して runner を使わず、PR を ready にした `ready_for_review` イベントでその時点の HEAD を実行する。同じ PR への連続 push は workflow-level concurrency（`cancel-in-progress: true`）で先行 run をキャンセルし、古い HEAD の E2E を走らせ続けない。paths に一致しない PR は run 自体が作られず、`CI required`と軽量な検査だけが走る。
- 共有経路（`src/engine.rs`・`src/returning_home.rs`・`scripts/check_web_decision_types.py` など）は paths に含めず、全エンジン変更へ重い検証を拡大しない。paths 非該当でも Web の本人選択や実ブラウザ受入が明示された PR は、`gh workflow run web-e2e.yml --ref <branch>` で最新 HEAD を手動実行し、E2E スモーク + Full Game の全成功記録を確認する（例: #4229 のような Web テスト・engine 経路のみの修正）。
- `web-e2e.yml` は `labeled` 起点での skipped run を避けるため一時的に `pull_request` を外していたが、Web 関連 PR で必ず自動実行される担保を入れるため `paths` フィルタ付きの `pull_request` トリガーを戻した（2026-12-28）。paths に該当しない PR は run が作られない。2026-12-31 以降は draft PR の push で job を skip し、`ready_for_review` で ready 時点の HEAD を実行する。該当 PR はラベル条件なしで ready 後は毎 push 実行され、同一 PR の連続 push は先行 run をキャンセルする（`ci.yml` の draft 扱いと同じ）。手動実行は `gh workflow run web-e2e.yml --ref <branch>` で、draft のままや paths 非該当ブランチでも実行できる。重い検証は一般的な必須チェックではないが、PR で個別にブラウザ検証を要求した場合は、dispatch した run の `head_sha` が対象ブランチ HEAD と一致し、対象試験が全成功した記録を最新 HEAD で確認する。push 後は再実行する。古い SHA の成功を流用しない。
- 階層化前（2026-12-28 10:26 JSTより前）に作られたブランチは、そのブランチ自身の古いworkflow定義（旧Browser UI E2E・Full Game）でPRイベントを起動し続ける。GitHub ActionsはPRイベントにhead側のworkflowファイルを使うため、そうしたブランチではmainを取り込むまで旧workflowがskipped runを作る。重いブラウザ検証をdispatchする前にmainを取り込むこと（古い定義のheavyブラウザ検証が再起動するのを防ぐ）。
- main側の保証: G0とMode-wideは、main の**成功した** Rust CI 完了を契機に、最新 main 完了 run の `createdAt` から24時間経過していれば `nightly-gates-fallback.yml` から1回だけ `workflow_dispatch` される。cancelled/failure 起点では dispatcher は起動しない。dispatcher は UTC 日付ごとの claim tag を作成できたときだけ起動し、run 確認がタイムアウトしてもタグを残して再起動を抑止する。Browser UI E2E + Full Game は `nightly-gates-fallback.yml` から `workflow_dispatch` される（main への merge push では実行しない。2026-12-31）。判定は `gh run list --event` で `workflow_dispatch` と `schedule` をそれぞれ取得した最新 main run の `createdAt` が24時間以上前であること、かつ main で実行中の run が無いこと（`cancel-in-progress` で進行中の試験を打ち切らないため）。日次 cron は現在発火しないが、復旧時に備えて定義は保険として残す。ただし UTC 日付の claim tag は fallback の dispatch にしか効かないため、schedule が同時刻に起動した場合は二重実行になり得る（schedule を再開するときは fallback 側の停止または観測を先に行う）。
- どのワークフローも`workflow_dispatch`を維持し、必要なSHAと条件を明示して手動実行できる。
- G0とMode-wideの自動既定値は従来の固定値（1,000エピソード/1,000試合等）を使い、`workflow_dispatch`入力の不正値は自動補正しない。
- `concurrency`の`cancel-in-progress: false`はG0/Modeで維持する（実行中の証拠をキャンセルしないため）。

## Browser UI E2E の draft skip と ready 実行（2026-12-31）

`web-e2e.yml` の PR トリガーに `ready_for_review` を加え、job-level `if` で draft PR の shard job を skip する（`ci.yml` の draft 扱いと同じ）。同一 PR の連続 push を止める workflow-level concurrency（`group: web-e2e-<PR番号>`、`cancel-in-progress: true`）は変更前から有効で、今回も維持する。必須チェックの契約は変えていない。E2E は `CI required` に含まれず、draft のまま検証が必要な場合は `workflow_dispatch` が job を skip せずに動く。ready にすれば `ready_for_review` の HEAD で実行される。

- before（2026-12-30T01:20:22Z〜2026-12-31T01:20:22Z、`python scripts/ci_metrics.py --hours 24 --json`）: E2E は 546 run（完了 543、実行中 3）、成功 209（38.5%）、失敗 143、キャンセル 191（35.2%）、合計 7,634.6 分（平均 14.1 分）。イベント別は pull_request 438、push 85、workflow_dispatch 22、schedule 1。キャンセル分の壁時計は 1,754.8 分で、これは変更前から concurrency が回収していた分。
- draft skip の効果見込み: 期間内の pull_request E2E run 438 件のうち、PR の draft 期間中に始まった run は 106 ブランチのタイムライン照合で 4 件（0.9%）。残り 2 件は PR 未紐付けブランチ。単純比例では約 4 run / 約 56 分（壁時計）の削減で、E2E 全体の 0.7% 程度。事前に想定した数千分規模の削減は、キャンセルが既に効いていたため発生しない。
- 追跡手順: マージ後 24 時間で同じ `ci_metrics.py --hours 24` を回し、E2E の run 数・キャンセル率・合計分と、draft skip による追加削減（4 run 前後）を確認する。`ready_for_review` で走る run が 0 になっていないこと、`workflow_dispatch` が draft でも実行できることもあわせて確認する。

## Browser UI E2E の main push トリガー廃止（2026-12-31）

`web-e2e.yml` から `push: branches: [main]` トリガーを削除した。main へ merge されるたびに E2E を再実行していたが、PR の `pull_request` run は GitHub の merge ref（`refs/pull/<N>/merge`）に対して既に同じ内容を検証しており、main push run のほぼ全てが重複だった。main の Web 関連検証は `nightly-gates-fallback.yml` からの `workflow_dispatch`（最大24時間に1回）と `schedule`、手動 `workflow_dispatch` で継続する。必須チェックの契約（`CI required` + `Ledger pre-merge gate`）は変更していない。

- 計測窓: 2026-12-30T01:40Z〜2026-12-31T01:40Z（24h、Actions Runs API）。
- E2E run 内訳: 合計 535 = pull_request 427（108 PR ブランチ、キャンセル 126）・push 85（すべて main の merge commit、重複 SHA なし）・workflow_dispatch 22・schedule 1。
- main push 85 run の実測（85 run すべての jobs API）: 合計ランナー時間 **1,208.9 分**（成功 34 run = 762.8 分、平均 22.4 分/run、キャンセル 49 run = 422.4 分、平均 8.6 分/run、失敗 1 run = 22.1 分）。壁時計は 778.5 分。
- 重複の裏付け: push run の merge commit 85 件すべてを associated PR に解決し、84 件（98.8%）の PR ブランチに先行する PR E2E 成功があり、成功した main push run 34 件のうち 33 件が PR E2E 成功と対応した。
- 見込み after（24h あたり）: **run 数 −85（約 −15.9%）**、**ランナー時間 −約 1,209 分（E2E の約 14〜16%）**、キャンセル −49。夜間の基準実行（1 日 1 run 程度）と手動 dispatch は残る。
- 注意: PR の merge ref 検証後に base が進んで merge された場合や、複数 PR の相互作用は夜間実行で検出する。マージ直後に main の Web 挙動を確認したくなった場合は `gh workflow run web-e2e.yml --ref main` を手動実行する。

## PR 系 Python ゲートのパス限定と重複削除（2027-01-02）

PR で走る Python ゲートのうち、`ledger-premerge-gate.yml`・`card-audits.yml`・`pipeline-gates.yml` の 3 本を対象に、計測（2027-01-01T19:27Z〜2027-01-02T07:27Z、12h、AGRI-241）の job/step 実測値から削減した。必須チェックの契約（`CI required` + `Ledger pre-merge gate`）は変えていない。

- Ledger pre-merge gate（77.5 分/189 run、うち評価 41.2・fetch 5.7）: `scripts/ledger_pr_scope.py` が changed files から `ledger_relevant`（カード ID を含むパス・`data/bga-card-specs/**`・`src/cards/**`・`src/registry*`・`tests/card_scenarios/**`・台帳 CSV・sync 系 script）を判定し、false の PR では base/head fetch と評価を skip して step summary に理由を残す。チェック自体は全 PR で success として報告する。12h の PR run 189 件（69 ブランチ）を現在の PR ファイル一覧で再判定すると ledger_relevant=false は 15 件（7.9%）で、削減は約 3.6 分/12h。**このリポジトリの PR はほぼカード・台帳関連パスを触るため、パス限定だけでは Ledger gate はほとんど減らない**（`kind=none` は 3/189 のみ）。
- Card and player audits（71.2 分/162 run）: report-only の `Report ledger vs code-evidence drift`・`Resolve PR card scope`・`Report sync_card_ledger status`（計 22.3 分/12h）を削除。同じ検査は必須の `Ledger pre-merge gate` が全 PR で実行しており、非ブロッキングの重複だった。paths の `scripts/**` は監査スクリプト 5 本の列挙に置き換え、12h の card-audits run 162 件のうち 29 件（18%）が起動しなくなる（約 −12.8 分/12h）。`src/**/*.rs`・`tests/**/*.rs` は reachability が全走査するため残す。
- Pipeline Gates（37.4 分/190 run、全 PR 起動）: pull_request に paths を追加（spec / spec tests / catalog CSV / schema / card_scenarios / 対象 script・test）。12h の PR run 189 件のうち 127 件（67%）が起動しなくなる（約 −25 分/12h）。`merge_group` と main push の挙動は不変。
- 合計の見込み after: 12h で約 −41 分（約 −82 分/日、対象 3 本の before 186 分/12h → 約 145 分/12h）。E2E・Rust CI には波及しない。
- 失う検証範囲: (1) 台帳関連パスを触らない PR では Ledger gate の評価を skip する。カード所有テストが `src/cards/**` 以外の Rust ファイルに置かれ台帳状態を変えるケースはこの判定に含まれず、日次の `Ledger Daily Check` と次に台帳関連パスを触る PR まで検出が遅れる。(2) Pipeline Gates は paths 非該当 PR では走らないため、docs リンクの report-only 検査も docs のみの PR では走らない。

## Rust CI オーケストレーションの実測（2027-01-02、P6: 削減余地なし）

Rust CI の `changes`・計画・build 系ジョブを対象に計測した（`2027-01-02T06:43Z〜11:37Z` に完了した Rust CI 150 run: PR 114 / push 26 / workflow_dispatch 10、`actions/runs/{id}/jobs` の job・step 開始/終了時刻、読み取りのみ）。**待ち時間と計画ジョブの固定費は既に小さく、AGRI-241 P6 の見込み（オーケストレーション −10〜15 分/12h）は出ない**。

- ジョブ間の待ち時間（中央値 / p90）: run 作成 → `changes` 開始 4 s / 27 s（PR）、`changes` 完了 → 最初の重いジョブ開始 3 s / 9 s、`build-*` 完了 → `test-shards` 開始 2 s / 3 s、`test-shards` 完了 → `CI required` 開始 3 s / 4 s。20 s を超える待ちは 50 run 中 8 run（98〜126 s）で、すべて `arena/*` PR が `lint` の順序ゲートを待つ意図的な待ち。
- 計画ジョブ `changes` は平均 15.0 s。内訳は `Check Rust formatting` 5.3 s、checkout 0.8 s（PR の Rust 変更時は 2〜5 s）、paths-filter 3 回で 1.8 s、`Plan adaptive test build topology` 1.3 s、`Set up job` 1.1 s、残りはジョブ起動・終了。paths-filter を `git diff` に置き換えても最大 1.8 s/run の短縮で、docs-only PR に checkout が増えるため置き換えない。
- 重複ステップ: 非 `changes` ジョブ 499 実行の固定費は checkout 3.0 s + rust-cache 2.9 s + `Set up job` 1.6 s + registry index 0.7 s + offline probe 0.6 s + nextest install 0.6 s ≒ 9.4 s/job。各ジョブが新しい runner で走る以上、ジョブを統合しない限り削れず、統合は critical path（build 77〜132 s + shard 83〜104 s）を伸ばすため行わない。
- オーケストレーションジョブ（sample 150 run）: `Detect changed files` 150 件 / 2,222 s（15.0 s 平均）、`CI required` 148 件 / 531 s（3.6 s 平均）、`Delete the shared unit test archive cache` 56 件 / 256 s（4.6 s 平均）。前 2 つは必須チェック報告と変更判定の最小構成（1 ジョブ/run）で統合できない。
- 検討して見送った変更: `cleanup-unit-archive` ジョブを `gate` の最終ステップに統合すると split3 1 run のジョブ数は 10 → 9 になるが、実測では runner 実時間がほぼ横ばい（cleanup −256 s / gate +約 250 s）で、ジョブ削除と gate への `actions: write` 追加に見合わないため採用しなかった（#4893 はクローズ）。

## Browser UI E2E の選択実行（2026-12-31）

`web-e2e.yml` は `select` ジョブで `scripts/select-e2e-tests.cjs` を実行し、PR の差分から実行する `tests/e2e/*.test.cjs` を決める。選択結果は `E2E_TEST_FILES` として `scripts/run-web-e2e-workers.cjs` に渡し、選択時は 1 shard だけ起動して Full Game は省略する。全件時は従来どおり 4 shard で、Full Game は shard 4 で実行する（#4587 以降）。

- 全件（安全側）になる条件: `web/**`・`src/web.rs`・`src/web/**`・`package.json`・`.github/workflows/web-e2e.yml` など共有パス、本番に効く `src/**`・`scripts/**`・`data/` の一部などカード・テストに紐づかないパス、`tests/e2e/` の静的 `require()` 依存に現れないヘルパー・fixture・`full-game.cjs`、台帳の変更行からカード ID を読めない場合、git 差分の取得失敗・スクリプト例外。PR 以外のイベント（nightly、`workflow_dispatch`）は常に全件。
- 選択になる条件: 変更された `tests/e2e/*.test.cjs` 本体、台帳（`data/bga-card-base-ledger.csv`）の `+/-` 行のカード ID に対応するテストファイル（ファイル名の `-` 区切りトークンがカード ID と一致。カード名を持たないバッチテストは `scripts/select-e2e-tests.cjs` の `CARD_TEST_FILES` 対応表で補う（B048 / C061 / C120 / D108 → `tests/e2e/card-batch1-web.test.cjs`））、`data/bga-card-specs/<ID>.json` 変更に対応するテストファイル、静的 `require()` の推移依存でそのヘルパーを使うテストファイル。`docs/**` と `*.md` は選択を広げない。
- 選択を広げないパス（2027-01-01 追加。web サーバーのビルド成果物とブラウザシナリオに影響しない）: `.github/workflows/web-e2e.yml` 以外の `.github/**`、`data/bga-card-tests/**`、`scripts/e2e-durations.json`、`tests/e2e/**` 以外の `tests/**`（Rust 統合テスト・Python 契約テスト）、テスト専用の Rust ソース（`src/**/*_tests.rs`、`src/**/tests.rs`、`src/**/tests/**`。いずれも `#[cfg(test)]` 配下で E2E サーバーのバイナリには入らない）。
- 該当するテストがないカード行だけの変更は `mode=none` となり shard ジョブを起動しない。
- 選択の契約テストは `tests/test_web_e2e_selection.py`（19 件）と `tests/test_e2e_selection_inventory.py`（バッチテストしか持たないカードの spec 変更でも選択されること、バッチファイルにしかない E2E の対応表からの漏れ、duration 表の網羅を検査）。`CI required`・既存の必須チェック・PR の paths フィルタ・main/nightly/dispatch の全件実行は変更していない。
- 2027-01-01 計測（2026-12-30T12:00Z〜2026-12-31T18:30Z の web-e2e PR run 119 件・select ジョブのログから全数）: 変更前は full 91 / selected 28。`full` の阻害理由のうち 44 件は今回追加した「選択を広げないパス」だけが最後の阻害理由で、その PR の変更パスで再判定すると 12 件が selected、6 件が none、残り 26 件は本番ソース変更のため full のまま（PR の現在の差分で再判定）。24h 換算で約 −12 件 full→selected・−6 件 full→none。報告済みの平均 runner 分（full 10.4 分、selected 1.98 分）で約 −200 分/日（選択 run の分数とテスト網羅は不変で、実行対象は減らないが full で走っていたケースが選択に変わる）。
- 24時間計測（2026-12-30T01:19Z〜2026-12-31T01:19Z）: `web-e2e` は 547 run / 7,631 分。PR 起点は 439 run / 6,573 分・107 ブランチ。当時の PR ファイル一覧に選択器を適用すると 69 ブランチが全件（5,426 分）、38 ブランチが選択（1,141 分）、1 ブランチが判定不能（13 分）。選択ブランチは 4 shard→1 shard かつ対象テスト限定になるため、全件実行の 3 割程度（約 800 分/24時間、全体の約 10%）の削減見込み。共有 Web コードを触る修正 PR は従来どおり全件で、`src/web.rs` 等を含む PR の削減はこの変更では行わない。連続 push のキャンセル（AGRI-126）と併用すると選択対象ブランチの重複実行も減る。

## Browser UI E2E の選択実行の内訳と select・ビルドの並列化（2027-01-01）

`web-e2e` の選択実行（1 shard・1/1）のどこに時間がかかっているかを jobs/steps API で計測した（2026-12-31T22:53Z〜2027-01-01T00:02Z の 28 run、PR・dispatch・schedule を含む）。選択経路と全件経路は `select`・`build-server`・ブラウザ job のセットアップまで完全に共通で、差はブラウザ job のテストステップだけだった。

| 区間 | 選択（1/1） | 全件（1/4〜4/4） |
| --- | ---: | ---: |
| `select` job | 19〜24 秒（うち checkout 12〜16 秒） | 同じ |
| `build-server` job | 64〜88 秒（checkout 2〜4・rust-cache 2〜8・cargo build 51〜73・キャッシュ保存 1〜3） | 同じ |
| ブラウザ job のテスト以外 | 22〜33 秒（セットアップ・checkout・Node 8〜12・フォント 12〜20・npm 1〜3・サーバー復元 2〜3） | 同じ |
| ブラウザ job のテストステップ | 4〜34 秒（worker 起動の固定費 1〜10 秒＋最長ファイル 16〜24 秒） | 93〜152 秒＋ Full Game 36〜42 秒（shard 4） |
| ブラウザ job 合計 | 26〜68 秒 | 122〜172 秒 |
| run 壁時計（run 作成から最後の job 完了） | 176〜252 秒 | 255〜467 秒 |

- 選択が有利な場面: 選択ファイルが数本（観測は 1〜4 本）のとき。テストステップが 4〜34 秒で、4 shard の 93〜152 秒＋ Full Game より 60〜120 秒短く、ランナーも 3 job 少ない。
- 選択が不利になり得る場面: 選択ファイルが 30〜40 本を超えるとき。1 shard は 4 worker なので壁時計は「合計時間 ÷ 4」、全件は 16 worker 相当の「合計時間 ÷ 16」になり、共通の固定費を払った上でテストステップだけが 4 倍差で伸びる。現時点の選択対象はカード 1 枚・変更テスト数本単位なのでこの領域には入っていない。
- 選択経路でテスト本体より固定費が大きいこと: 1〜4 本の選択ではテストステップ（4〜34 秒）よりブラウザ job のテスト以外（22〜33 秒）が大きい。さらに `select` は直列に置かれていたため、選択の確定（19〜24 秒）と build job のランナー割当待ち（実測 1〜62 秒）が毎回壁時計に乗っていた（`select` 開始から build 開始まで: 中央値 27 秒・平均 33 秒・最小 10 秒・最大 86 秒、28 run）。

変更（`build-server` の `needs: select` を外し、build を select と並列に開始し、`browser-ui` が両方を待つ）:

- 変更後（PR #4678、dispatch run 53063891191・53064406941、run 53061389331 は混雑時の PR run）: `select` 開始から build 開始までが −8 秒（build が select より先に開始）・+1 秒・−115 秒。before の中央値 27 秒は丸ごと消え、build job の前に `select` を待つ区間は無くなった。run 壁時計は 248 秒（select 12 秒・build 73 秒・ブラウザ 155 秒）と 231 秒（select 8 秒・build 72 秒・ブラウザ 152 秒）で、どちらも `select` の所要と割当待ちの分だけ旧構成より短い。
- 検証範囲は不変。`mode=none` の PR だけは shard を起動しない代わりに build 1 job（約 80 秒・ランナー時間のみ）を払う。2027-01-01 の計測では `mode=none` は 24 時間で 6 件程度。
- 残っている固定費（この計測時点）: フォント導入 6〜12 秒/ブラウザ job、`select` の checkout 12〜16 秒、build の cargo build 51〜73 秒。フォントはその後の JP サブセット OTF 取得（上の節）で数秒に、build はソースハッシュキャッシュ（同節）で同一 Rust ソースなら 8〜12 秒に短縮されている。並列化はそのどちらとも独立で、効果は `select` の直列区間に限られる。

## Browser UI E2E のテストファイル間状態隔離（2026-12-31）

`web-e2e.yml` の worker は 1 本の web サーバーを複数のテストファイルで共有する。サーバー（`src/web.rs` の `serve_on`）は 1 セッションだけを持ち、セッションはゲーム・保留中の決定・ドラフト・対戦時計をまとめて保持するため、テストファイルは実行順に依存していた。

- 実際に起きた汚染: `web-view-missing-batch.test.cjs` の todo テストが残した保留中の決定（`after_worker_occupation` など）により、直後の `draft-verified.test.cjs` の `POST /api/draft/new` が `400`（「対戦の選択を完了してからドラフトを開始してください。」）で失敗した（run 52924516844・52925658097）。`scripts/e2e-schedule.cjs` の `assignWorkers` は worker 内をパス順に並べ替えて回避していたが、`--test-isolation=none` のプロセス内共有状態や worker の割り当てが変わると同じ順序になる保証はない。
- 共有されていた状態:
  - サーバーセッション（ゲーム状態・保留中の決定・アクティブなドラフト・対戦時計）。`/api/new` がゲーム・`pending`・`draft`・時計をまとめて作り直す唯一の入口。
  - テストプロセス内の残留物（`--test-isolation=none` で 1 worker = 1 プロセス）: `tests/e2e/optional-choice-helpers.cjs` が持つ共有ブラウザ接続・コンテキスト・ページ、`definitionMap` のキャッシュ（implemented プールの不変データ）、`client()` ごとに `page.request.post` へ重ねるラッパー。ページの中身は各テストの `reload()` がサーバーの最新ビューを適用するため状態を持ち越さない。
  - ファイルシステム: `artifacts/` はスクリーンショットとエラー文の書き出しのみで他のテストは読まない。ドラフトのチェックポイント保存先（`AGRICOLA_WEB_DRAFT_CHECKPOINT_DIR`）は未設定時に無効で、`draft-resume.test.cjs` は一時ディレクトリの専用サーバーを使う。`save-restore.test.cjs` も専用ポートの自前サーバーで動く。
- 修正:
  - `tests/e2e/support/session.cjs` を追加し、`resetSession()` が `POST /api/new`（2 人・seed 1・preset implemented）でセッションを初期化するようにした。
  - `/api/new` を先頭で呼ばず、共有サーバーの状態に依存して始まるファイル（`draft.test.cjs`・`draft-verified.test.cjs`・`a162-shared-space.test.cjs`・`d130-room-wood-payment.test.cjs`・`returning-home-web.test.cjs`）がテスト冒頭で `resetSession()` を呼ぶようにした。それ以外のファイルは `findSeed` / `prepare()` / `#new` ボタンなど既に先頭でセッションを作り直している。
  - `tests/e2e/session-isolation.test.cjs` を追加。保留中の決定を残したセッションで `/api/draft/new` が 400 になることと、`resetSession()` 後は成功することを固定する。
- 規約: 新しい E2E テストファイルは、実行順に関係なく独立して動くよう、最初の状態依存操作より前にセッションを初期化する（`/api/new`、`prepare()`、`findSeed`、または `resetSession()`）。worker 内のファイル順に依存するテストを追加しない。
- 検証（順序を変えた実行、一時ブランチで実施し、検証後にブランチ削除。PR #4595）:
  - 共有サーバーで「保留中の決定を残すファイル → draft ファイル」の順に流す一時ワークフローを用意した。`node --test` は引数の順ではなくパス昇順でファイルを実行するため、汚染役のファイル名を `aaa-polluter.test.cjs` にして draft より前に置き、`--test-concurrency=1 --test-isolation=none` で同一サーバー・同一プロセスで実行した。
  - before（main `94ddfbdc0`、run 52936154873）: `draft-verified.test.cjs` が `the draft/new request succeeded` で失敗し、`draft.test.cjs` も失敗（14 件中 13 件失敗）。
  - after（本 PR HEAD、run 52936170065）: `session-isolation.test.cjs` を含む 15 件すべて成功。
  - 通常の `web-e2e.yml`（PR HEAD）も成功。

## Browser UI E2E の shard 分割（2026-12-30）

- `web-e2e.yml` の `Browser UI E2E + Full Game` は 4 ジョブの matrix shard（`Browser UI E2E + Full Game (1/4)` 〜 `(4/4)`）で実行する（選択実行時は `(1/1)` の 1 シャード）。`package.json` の `test:e2e:shard` は `scripts/run-web-e2e-workers.cjs` を呼び、各 shard の `tests/e2e/*.test.cjs`（round-robin に 1/4）をさらに複数 worker に分割して並列実行する。各 worker は専用ポートのゲームサーバー・専用 Playwright ブラウザサーバー・別プロセスの `node --test` を持ち、テストファイルは worker ごとに重複なく割り当てられる。
- ブラウザを使う共通ハーネス（`tests/e2e/optional-choice-helpers.cjs`）は `AGRICOLA_BROWSER_WS` があれば worker 共有の Playwright ブラウザに `chromium.connect` し、なければ従来どおり `chromium.launch` する。worker は `E2E_WORKERS`（既定は 4 と CPU 数の小さい方）、`E2E_SHARED_BROWSER=0` でブラウザ共有を無効化、`E2E_TEST_ISOLATION=none|process` で `node --test` の隔離方式を上書きできる（既定は Node 24+ で `none`、Node 22 では `process`）。`AGRICOLA_WEB_BIN` でサーバーバイナリを指定でき、既定は `target/debug/agricola-re-ai`。
- サーバー（`src/web.rs` の `serve_on`）は 1 プロセスが単一のゲームセッションをシリアル処理するため、同じサーバーに対するテストの並列実行はできない。worker ごとに別サーバーを持たせることで状態競合を避けている。Full Game（`tests/e2e/full-game.cjs`）は workflow が起動する 8787 のサーバーを再利用する（2026-12-30 時点は shard 1、2026-12-31 の #4587 以降は shard 4）。
- 計測（2026-12-30、両方とも PR の成功 run）:
  - before（run 52678879181、04:26Z 開始）: ジョブ 18m48s、セットアップ 1m43s（cargo build 74s）、E2E 16m42s、Full Game 0m39s。テスト 365 ファイル / 369 トップレベルテスト、合計テスト時間 861s。
  - after（run 52682762464、04:56Z 開始）: run の壁時計 8m15s。shard 別ジョブ時間は 8m13s / 7m30s / 6m35s / 5m43s、E2E ステップは 6m02s / 5m47s / 4m53s / 4m04s、Full Game 0m38s。セットアップは各 shard 約 1m40s。
  - 結果: 壁時計 18m48s → 8m15s（約 2.3 倍）。ただし shard ごとにセットアップを払うため、ランナー時間の合計は約 18.8 分 → 約 28 分（+49%、公開リポジトリ）。
- 残る偏り: `c015-trellis`・`c016-field-fences`・`c019-swing-plow` はブラウザテストの中で `cargo test` を呼んでフィクスチャを生成する。4 並列ではそれぞれの shard がテストバイナリを個別にビルドするため、3 shard が約 96〜127 秒を追加で払っている。フィクスチャ生成をブラウザテストの外へ出す、または shard 分割数を増やす前にこの 3 件を軽くすると、最長 shard をさらに 2 分短縮できる見込み。

### ビルド 1 回化と shard 配分の修正（2026-12-31）

- `web-e2e.yml` に `Build web server for E2E` ジョブを追加し、`cargo build --locked` の成果物（`target/debug/agricola-re-ai`）を Actions キャッシュ（キーは OS と commit SHA）で 4 shard へ配る。PR では artifact をアップロードしない規約（`tests/test_pre_pr_gate.py`）に合わせた形。shard 側からは `Swatinem/rust-cache` とビルドステップを外した（従来は 4 shard がそれぞれ約 65〜80 秒のビルドとキャッシュ復元を払っていた）。
- `scripts/run-web-e2e-workers.cjs` の `cargoHeavy` 例外を削除した。対象 4 ファイル（`c015`・`c016`・`c019`・`e144`）はいずれもチェックイン済みフィクスチャを使うようになり `cargo test` を呼ばないため、1 worker に直列で積む理由がなくなっていた。これが shard 2 の E2E ステップを他より約 100 秒遅くしていた。
- 計測（前後とも PR の成功 run、`Browser UI E2E + Full Game` + `Build web server for E2E` のジョブ時間合計と run 壁時計）:
  - before（直近成功 12 run の平均）: 合計 23.8 分/run（20.5〜29.0 分）、run 壁時計 7.3 分（5.7〜10.8 分）。shard 別 266〜445s、内訳は cargo build 4×約 68s + キャッシュ復元、E2E ステップ 4×約 230s（shard 2 は cargoHeavy で +60〜100s）、Full Game 約 40s（shard 1）。
  - after（run 52870419179、`68bbef34f`）: 合計 19.1 分/run（build 95s + shard 265s / 272s / 258s / 256s）、run 壁時計 7.1 分。E2E ステップは 212s / 239s / 229s / 287s、Full Game 36s。shard は 4 本のまま、壁時計はほぼ同じ。
  - 結果: 合計ランナー時間 −4.7 分/run（約 −20%）。1 回だけ `contextual-ui` のキーボード操作サブテストが flake したが、同一 SHA の rerun で成功した。

### Rust CI テスト job のビルド共有（build-once 試作・2026-12-31）

- 背景: 直近 100 run（2026-12-31 07:45〜12:12Z）は split 70 / split3 30。split3 では unit 2 シャードが同じ `ci-test-unit --lib` バイナリをそれぞれビルドしていた（unit ビルド平均 84 秒/回 n=122、integration ビルド 167 秒/回 n=113、unit 実行 112 秒、integration 実行 60 秒）。
- probe 実測（run 52963248660 / 52964996733）:
  - `cargo nextest archive` のサイズ: unit 23 MB、integration 全 target 180 MB。Actions キャッシュ保存 2〜4 秒、復元 1〜2 秒（156 MB/s）。PR ワークフローは artifact アップロード禁止（`tests/test_pre_pr_gate.py`）なので転送はキャッシュのみ。
  - restore 側は `cargo nextest run --archive-file ... --workspace-remap .` で実行。unit は追加の展開不要（2 スライス計 186 秒、5,011 テスト成功）。integration はテストが `CARGO_BIN_EXE_*` のビルド時絶対パスを呼ぶため archive を workspace ルートへ展開する必要がある。
- 実装（unit のみ共有）: `build_mode == split3` のとき `build-unit-archive` が 1 回ビルドして archive を保存し、`test-unit-archive`（2 シャード）が復元して `--archive-file` で実行する。split / single / main push は従来経路のまま。
- 計測（split3 before/after、Actions jobs/steps API）:
  - before（run 52961359483）: unit 1/2 140 秒（build 74 + run 55）、unit 2/2 261 秒（build 100 + run 143）、integration 1/2 188 秒、2/2 204 秒。unit 2 job 合計 401 秒。
  - after（run 52968596461）: build-unit-archive 103 秒（build 89 + 保存・展開）、test-unit-archive 1/2 84 秒（run 79）、2/2 96 秒（run 88）。unit 3 job 合計 283 秒（−118 秒 / −29%）。critical path は integration（238 秒）と変更前から同程度で、unit 経路は 213 秒に短縮。
- integration 共有を試した結果: 1 job で全 target をビルドすると 227 秒かかり、テスト系は 673 秒（−120 秒）でも critical path が +40 秒伸びた。180 MB/run のキャッシュ増も重いので当時は採用しなかった。2027-01-01 の #4708 で共有対象を `lib (ci-test)` だけに絞った形を採用し、#4740 で Cargo の fingerprint/deps を渡して再利用を完成させた（末尾「split3 integration 2 シャードの lib ビルド共有」）。
- 見込み: split3 1 run あたり unit 共有で約 −110〜120 秒（unit 2 job の −24〜29%）の runner 分。split には影響なし（run の約 70%）。Rust CI 455 run/日・split3 約 30% とすると −約 400〜450 分/日。キャッシュ増は 23 MB/run（split3 のみ）。

### shard 内 worker 並列化とハーネス固定費の計測（2026-12-30）

- ローカル（Windows、成功/失敗の既知集合は同一のキャッシュ済みバイナリ）で shard 1/4（145 ファイル・219 テスト）を計測:
  - 変更前（単一サーバー・単一プロセス直列 `node --test --test-shard=1/4`）: 318.6s
  - 変更後（4 worker・worker ごとの専用サーバー、ブラウザは worker 共有）: 93.4s
  - 変更後（上記 + `--test-isolation=none`）: 85.2s（既定設定）
- 固定費の内訳（同端末、warm）: サーバー起動 123ms、`node --test` 起動 + `playwright-core` 読込 367ms/ファイル、ブラウザ起動 130〜143ms + newPage 95〜112ms + goto/ready 180〜196ms + close 80ms、`/api/new`（preset implemented、150KB）24〜33ms、`/api/save` 125ms + UI load 203ms。アプリ側に wasm はなく、ネイティブ Rust サーバーが 236KB の inline HTML/JS を配信する。
- 共有ブラウザに接続したテストはコンテキストを閉じてから切断するだけで、worker のブラウザプロセスはテストファイルをまたいで再利用される。

### 共通ハーネスの重複排除（2026-12-30）

- `verify-batch2.cjs` の `saveReload` は保存後に不要な `ctx.reload()` を挟んでから `/api/load` 後にもう一度 reload していた（2 reload）。先頭の reload を削除し、保存→load→reload の 1 回にした。assert は従来どおり load 後の復元状態で行う。
- `verify-batch2.cjs` の `start` と `verify.cjs` の `prepare` は、seed 用 API 呼び出しの前に `openBrowser` でページを開いてから直後に reload していた。`openBrowser(t, {deferLoad: true})` で初回ロードを遅らせ、`client.reload()` が未ロード（`about:blank`）なら `goto`、それ以外は `reload` するようにした。ページロードは 1 回だけになる。
- ローカル shard 1/4（145 ファイル・219 テスト、失敗集合は前後で同一）: 壁時計 85.2s → 74.8s（−12.2%）、テスト時間合計 357.0s → 312.5s（−12.5%）。1 ファイルあたりの固定費から初回ロード約 180ms と追加 reload 約 75ms を削減。
- 直近 CI の上位ファイルは `c015-trellis` / `c016-field-fences`（各 100 秒超）で、内訳は e2e 内の `cargo test` によるテストバイナリのビルド。ハーネスではなくフィクスチャ生成側のコストで、別途 `cargo test` を分離または先にビルドする必要がある。並列 runner は `c015` / `c016` / `c019` / `e144` を同じ worker にまとめ、同一ジョブ内での二重ビルドを避ける。

## E2E のファイル単位固定費の削減（2026-12-31）

- `web-e2e.yml` の `setup-node` を Node 22 から Node 24 に上げ、`scripts/run-web-e2e-workers.cjs` が既定で付ける `--test-isolation=none` が実際に有効になるようにした。変更前は Node 22 にこのオプションが無く、1 テストファイルごとに `node --test` 子プロセスが起動して `playwright-core` を読み込んでいた（実測 287ms/ファイル）。
- `tests/e2e/optional-choice-helpers.cjs` の `openBrowser` は、プロセス内で最初のテストだけブラウザ接続・コンテキスト・ページを作り、以降のテストは同じ接続とページを再利用する。`pageerror` リスナーはテストごとに付け外しし、テスト終了時は `node:test` の `after` フックで接続を閉じる（テストは `--test-concurrency=1` で直列実行のため競合しない）。変更前は 1 テストごとに `chromium.connect`・`newContext`・`newPage` を払っていた（合計 326ms/ファイル相当）。テスト内容とアサーションは変えていない。
- ローカル計測（Windows、`tests/e2e/*.test.cjs` を 20 本おきに取った 38 ファイルのサンプル、既知の失敗集合は前後で同一 2 件）: 変更前（プロセス隔離 + テストごとブラウザ）64.6s → 変更後（`--test-isolation=none` + 共有セッション）41.1s（−36%）。内訳は Node 隔離のみで 53.7s（−10.9s、287ms/ファイル）、共有セッションでさらに −12.4s（326ms/ファイル）。
- 全 755 ファイル換算の固定費削減は約 460 秒（テスト時間合計）。CI では 4 shard × 4 worker に分散するため、1 worker あたり約 29 秒の短縮（1 shard あたり約 2 分弱、16 worker 合計で約 7.7 分/run のランナー時間削減）に相当する。

## Script test suites のカード専用プロファイル（2026-12-28）

- `script-tests.yml` は PR の全 changed files（rename は元パスと先パスの両方）が明示カード allowlist（`data/**`・`src/cards/**`・`src/registry.rs`・`src/registry/**`・`docs/card-catalog-ae-*.csv`・`build.rs`）内で、head と base（sha・ref）がイベントと前後で一致し、files API 件数が `changed_files` と完全一致したときだけ `scripts/run_script_tests.py --profile card` を実行する。判定は `scripts/script_tests_profile.py`（`CARD_PATH_PATTERNS` + `classify_profile`）が行い、混在パス・allowlist 外・API 失敗・件数不一致・head/base 不一致・空リスト・空白や制御文字やバックスラッシュを含む曖昧なパス・`..` や絶対パス、rename なのに `previous_filename` が欠落した files 応答はすべて `full` に倒す（fail closed）。パスは判定前に strip や区切り置換をしない。`$GITHUB_OUTPUT` には `profile=card|full` の enum だけを書き、理由（パス名や例外文字列を含み得る）はログに JSON で出す。
- `card` は `run_script_tests.py` の `CARD_PROFILE`（カードデータ・台帳・仕様・`src/cards` を読む 34 モジュール）だけを実行し、`FULL_ONLY_REASONS` に全 full 専用モジュールと理由を明示列挙する。未分類の新規 `tests/test_*.py` は card 実行時にエラーになり、分類を強制する。`scripts/**`・`tests/**`・`tests_harness/**`・`Cargo.toml`・`.github/**` の変更や `workflow_dispatch` は従来どおり `--profile full` で `tests/test_*.py` 全件。
- 実測（2026-12-27T02:00Z〜2026-12-28T02:00Z の Actions API）: Script test suites は 651 run（pull_request 633、workflow_dispatch 18）、cancelled 61、failure 33。合計 2,466 runner 分、中央値 3.25 分、p90 5.77 分。直近 100 PR の changed files では約 30% がカード系パスのみだった。
- ローカル実測（Windows）: full 128 秒、card 106 秒（重い `test_bga_card_spec_cost_gate`・`test_card_impl_diff`・`test_bga_card_spec_bidirectional_tests` はカードデータを読むので card にも残る）。削減幅はテストステップの約 17%。CI のテスト実行ステップは約 63 秒なので、同じ比率ならカード系 PR 1 件あたり約 10 秒。約 30% の PR が card に切り替わる前提で 633 run/24h の約 30% × 10 秒 ≒ 約 32 分/日の削減見込み（全 PR 適用の上限は約 105 分/日）。

## テストトポロジの自動選択（single / split / split3）
`changes` ジョブは Rust のコンパイルより前に [ci_adaptive_shards.py](../scripts/ci_adaptive_shards.py) の `plan-build` を実行し、Live API で実行中・待機中のジョブ数（`CI_MAX_CONCURRENT_JOBS` を上限とみなす）を数えて次のいずれかを選ぶ。判定は実行のたびに変わりうる。

| 条件 | `build_mode` | 使うランナー |
| --- | --- | --- |
| `CI_ALLOW_SPLIT_BUILD=false` | `single` | 1本（`cargo test` で全テスト） |
| `CI_ALLOW_SPLIT3_BUILD=false`、API エラー、`queued > 0`、空きスロットが12未満 | `split` | 2本（`--lib` と 統合テスト1本） |
| `queued == 0` かつ空きスロットが12以上 | `split3` | 6本（`build-unit-archive` 1本 + `--lib` `slice` 2分割 + `build-integration-lib` 1本 + 統合テスト2本） |

- 空きスロットは `CI_MAX_CONCURRENT_JOBS` から実行中ジョブ数（自ジョブ分を除く）を引いた値。`queued > 0` は「2本目のランナーまでは出すが3本目は出さない」という意味だけに使う。混雑時も `single` には落とさない。2026-12-31 の計測で、直近24件の Rust CI PR run のうち15件が `free_slots < 2` で `single` に落ち 477〜658秒かかっており、同じ期間の `split` はキュー待ちを含めても 226〜348秒だった。混雑時は `split` の2ジョブもキューに並ぶが、`single` は1本でも約10分ランナーを占有し合計ランナー時間でも不利。API エラー時は `split` に倒す。
- `split3` の空きスロット閾値は 2027-01-01 の計測で 9 から 12 へ引き上げた（末尾「2027-01-01: split3 の費用対効果の再計測と閾値 9 → 12」）。split3 は `split` より 3 ジョブ多い 5 本構成で、test のランナー時間が +3.8 分（+46%）増える一方、critical path の短縮は約 58 秒（−17%）にとどまる。

- `plan-build` は `build_mode`、`integration_shards`、`integration_shard_total`、`unit_shards`、`unit_shard_total`、`suite_matrix` を `changes` の出力に書く。`unit_shards` は `split3` のとき `[1, 2]`、それ以外は `[1]` で、unit シャードは matrix で `--partition slice:M/N` を渡す。`test`（`cargo test`）ジョブは `single` のときだけ実行する。`split` では `test-suite` が `suite: [unit, integration]` の matrix（`fail-fast: true`、チェック名は従来どおり `cargo test (unit 1/1)` / `cargo test (integration 1/1)`）として 2 suite を並列実行し、片方が失敗したらもう片方をキャンセルする（2027-01-02、下記）。`split3` では `build-unit-archive` と `build-integration-lib` の後に `test-shards` が 1 つの matrix（`suite_matrix` の出力: unit 1/2・2/2 と integration 1/2・2/2、`fail-fast: true`）を実行し、suite をまたいで兄弟シャードをキャンセルする。チェック名は従来どおり `cargo test (unit 1/2)` など。main push の unit は `test-unit`（1/1）または `test-shards`（`split3` の 2 シャード）が担う。集約ジョブ `CI required` はこの排他（`single` は `test`、`split` は `test-suite`、`split3` は `test-shards`、main push は `test-shards` または `test-unit` が成功）を検査するため、トポロジを増やす場合は集約条件も同時に確認する。
- 統合テストの割り当ては `cargo metadata` から `[[test]]` と `#[test]` を持つ `[[bin]]` を動的に列挙し、`--test`／`--bin` のフラグに変換する。固定のテスト名一覧は持たず、新しい `[[test]]` を追加しても取りこぼさない。`split3` では2シャードが互いに素で全対象の和になる（`--shard K/N`）ことを Python テストで検査する。`Cargo.toml` に `autotests = false` を設定しているため、`tests/*.rs` は [build.rs](../build.rs) の `STANDALONE_TESTS` か `[[test]]` 登録のどちらかで必ず実行対象になる。単独 target にする場合は `STANDALONE_TESTS` と `[[test]]` の両方を同時に更新する。
- キャッシュは依存クレートだけを保存する（`cache-workspace-crates: false`）。単一実行・統合シャード・共有ビルド・warm は `ci-test-deps-v5`、unit 側（`test-unit` / `build-unit-archive`）は `ci-test-fast-deps-v3` を使う（2027-01-01 の #4695 で v4/v3、#4740 で v5 に更新）。ワークスペース成果物を保存しないため、PR ごとのキャッシュ容量は依存分だけになる。
- プロファイルは用途で分ける。`--lib`（テスト本体が小さく、ビルド時間が支配的）だけ `ci-test-unit`（`opt-level=0` / `codegen-units=16`）を使い、統合テストは `ci-test`（`opt-level=1` / `codegen-units=4`）のままにする。統合テストを `opt-level=0` にすると PUCT・リプレイ系の実行が5〜9倍遅くなった計測があり（ci.yml の該当コメント）、ビルド短縮を打ち消すため。codegen-units は 2026-12-31 の sweep で決めた（下記）。
- 実行時間の実測値とジョブ別の所要時間は PR と Actions のログで確認する。この表は判定条件の説明であり、目標時間の達成を意味しない。

## 実行時間
- 従来の `cargo test --locked --all-targets` はデバッグビルドで、400試合のテストに約90.6秒、別の再現テストに約39.8秒かかった。
- Rustテストは nextest の `ci-test` プロファイルで実行する。通常はライブラリ・統合テストと指定バイナリが対象。仕様限定時は [run_spec_tests.py](../scripts/run_spec_tests.py) が `tests/**/*.rs` で `bga-card-specs` を含む行（行頭が `//` のものを除く）を探す。直下のファイルは対象名で実行し、サブディレクトリにも該当があれば共有コードを考慮して `--tests` に広げる。0件なら失敗する。パスの分割生成や外部ライブラリ経由の参照は検出できないため、導入時には選定方法も更新する。
- テストとベンチマークは別のキャッシュを使用する。ベンチマークは `agricola-re-ai` と `card_pool_report` を release でビルドする。
- 変更されていないソースに対して独立ベンチマークを再実行しない。通常CIでは実行コードの変更時に、M1 OFF/ON各100試合、M2の基準seed 7100（50シード）と未使用seed 26000（20シード）の両設定、M7のカードありseed 901〜910（各10シード・先後交代）を計測する。
- CI所要時間は並列実行ジョブの最遅時間＋変更判定＋ゲート確認。キャッシュがない初回、キュー待機、GitHub側の負荷で60秒を超える場合がある。**未計測の目標達成は宣言しない。**
- Ubuntu runnerにはRustツールチェーン・rustfmt・clippyが最初からあるため、各ジョブの追加rustupセットアップを外す。Ubuntu 26への移行中にランナーの差による結果の不安定化を抑えるため、現段階では `ubuntu-24.04` に固定している。

## PR 検証の Actions 逃がし（2026-11-17）
ワーカー・DeepAI・レビュー担当はローカルで Cargo や rustc を実行しない。旧指示や CI 混雑時も同様。作業ブランチを各ワーカーが push し、PR を作成・更新する（旧 Atelier の監督プロセスによる代行 push は行わない）。最新 HEAD の GitHub Actions で `CI required` と適用対象のチェックが成功するまでマージしない。未実行・待機・中断・旧 SHA の結果で代替しない。

- Rust の実行範囲は上表の変更パスに従う。対象テストは Actions のログで確認し、実行されていないものを成功と報告しない。失敗時はログを調べて修正し、再 push 後の SHA で再確認する。
- scripts/pre_pr_gate.sh と .ps1 は Python 検査だけを行う。scripts/run_spec_tests.py は Actions 専用。m8_evidence.py はログを読む。通常の PR では検証レポートや画面を artifact に保存しない。main 統合評価や手動の分散実験は別運用。
- Windows で人が UI を使う場合は scripts/run-windows.ps1 を使う。全作業コピー共通の名前付き Mutex でビルドを直列化し、Cargo のジョブも 1 にする。直接の Cargo 起動はこの制御を通らない。

## 確認項目
1. 通常の実行コード変更PRでrustfmt・clippy・通常テストが実行され、M1/M2/M7統合性能計測は `perf` ラベルなしではスキップされる。`perf` ラベル付き PR ではベンチマークが実行され、`CI required` がその成功を要求する。
2. main push の 4 時間バケット検証で性能対象パスが変わっていればベンチマークが実行され、`CI required` がその成功を要求する。
3. 通常の文書のみの変更PRでRustジョブがスキップされ、CI requiredが成功する。
4. 手動実行で全ジョブが選択される。
5. 新規の未登録パス（例 `examples/new.rs`）を変更したPRでもRustチェックが実行され、main push では性能対象パスとしてベンチマークも実行される。
6. 冷・温キャッシュそれぞれの最遅ジョブとCI全体の時間を確認する。

公式の参考: [GitHub 必須チェックのスキップ仕様](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks)、[dorny/paths-filter](https://github.com/dorny/paths-filter)、[Rust cache](https://github.com/Swatinem/rust-cache)、[Cargo test --release](https://doc.rust-lang.org/cargo/commands/cargo-test.html)。

## 計測ログ（時系列）

過去の計測・実験の記録です。現在の仕様は上の各節を参照してください。

### 2026-11: 高速化実験の記録
| コミット | 主な設定 | GitHub Actions全体 | 判定 |
| --- | --- | ---: | --- |
| `794b28d` | Cargo release全テスト＋分離M1/M2 | 67秒 | 60秒超過 |
| `1961193` | nextest 0.9.151、その他据え置き | **50秒** | 60秒以内を実測達成 |
| `f0c79bd` | nextest、通常runnerの一部でツールチェーン準備が停滞 | 283秒 | GitHub側準備時間の変動で超過 |
| `b80babc` | Ubuntu 24.04固定・preinstalled rustfmt | 107秒 | キュー待機約34秒＋冷えたreleaseビルドによって超過 |
| `c30d6a0` | nextest+統合性能計測（release） | 115秒 | キュー待機約30秒＋Rustテストの冷えたreleaseビルド45秒により超過 |
| `c01fe56` | CIテストのみ独立 `ci-fast` (opt2/codegen32)、初回冷キャッシュ | 132秒 | キュー待機約60秒＋依存パッケージ初回コンパイルのため超過。温キャッシュは別途測定 |
| `e8e9421` | ci-fast温キャッシュ＋統合計測 | 97秒 | テスト43秒・clippy48秒のほか、最終ゲートのRunner割当てで約33秒待機し超過 |
| `3413b7b` | 本番release nextest・統合性能計測・4並列 | 122秒 | CI全成功、ジョブの割当て待ち約50秒・性能ジョブ開始遅延を含む |
| `906f5d8` | M7追加MCTS通しテスト・本番release nextest | 62秒 | 全ゲート成功。Clippyの事前バージョン照会に5秒など短縮余地が残る |
| `215e466` | version-probeだけ除去した全テスト | 102秒 | 全ゲート成功、依存キャッシュはhitだが本体releaseコンパイル53秒 |
| `90466cd` | 初回sccache試験、バージョンprobe除去 | 82秒 | 全ゲート成功、sccache 1件miss・1件write（自作ライブラリ）。温キャッシュ確認前 |
| `0c5fc72` | 次回sccache再利用（テストのみ） | 71秒 | 全ゲート成功。sccache 1/1 hit、自作libのreleaseビルド17.6秒 |
| `43d0cea` | ベンチマークのリリースコンパイルにもsccache | 97秒 | 全成功。2ジョブとも1/1 cache hitだが、テストでCargo index待機約27秒 |
| `1740e3e` | オフラインCargo事前判定を試験 | 79秒 | 全成功。cache hitでもoffline fetch判定は失敗し、オンライン実行へフォールバックした。方法を撤回 |

M1/M2のリリースビルド統合は成功した。コンパイル成果物の再利用策として、`mozilla-actions/sccache-action@v0.0.11` をnextestと統合ベンチマークのreleaseビルドだけに適用した。初回は1件cache missだったが温キャッシュでは両ジョブで各1件hitを記録し、自作libの再コンパイルは短縮した。`cargo fetch --locked --offline` の事前判定はキャッシュ復元後でも失敗するため、本CIでは採用しない。CI軽量化Issue #97では、Ubuntu 24.04に組込み済みRustのバージョン照会ステップだけを削除する。Rust本体、rustfmt、clippy、nextest、全ベンチマークおよび最終ゲートは維持する。削減量の正確な判断はPRのCI成功後の実測に基づく。`ci-fast` は冷・温キャッシュの両方で60秒を超え、release方式の最速50秒に及ばなかったため撤回した。releaseキャッシュ共有とUbuntu同梱のRustツール利用を採用。最終構成の時間は最終CIログで確認する。GitHub-hostedランナーの割当てやキュー待機はリポジトリ内の設定だけで常時60秒以内に保証できない。CIの所要時間を報告するときはコミットとrun URLを付ける。

### 2026-11-06: #99 Cargo registry 索引キャッシュ検証
| 対象 | GitHub Actions run | 実測 | 結果 |
| --- | --- | ---: | --- |
| main `607f813`（変更前） | [42067107964](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42067107964) | 89秒 | 全ゲート成功。Cargo index更新に約11秒、nextest step 53秒 |
| PR #100 `be51501`（索引キャッシュ初回） | [42070243738](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42070243738) | **64秒** | 全ゲート成功。初回は索引キャッシュなしで `rand` のoffline解決ができず、通常オンライン実行へフォールバック。次のCI実行で温キャッシュを検証 |
| PR #100 `8407f41`（索引キャッシュ温） | [42070567795](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42070567795) | 188秒 | 全ゲート成功、オフライン成功。ただしrunner/ビルドが遅く、sccache missも発生 |
| PR #100 `bb612c2`（workspace key誤設定） | [42071397625](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42071397625) | 117秒 | 全ゲート成功。追加`key`が共有キーの設定に反映されなかったため、専用キャッシュを形成できず |
| PR #100 `b90fe527`（workspace共有キー分離） | [42071839344](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42071839344) | **55秒** | **60秒以内を実測達成**。203 Rustテスト成功（2 ignored）、rustfmt・Clippy・M1/M2/M7性能ジョブ・CI required成功。
| PR #100 `45a7e4c`（共有workspaceキャッシュ温） | [42072173741](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42072173741) | 79秒 | 全成功だが性能ジョブのreleaseバイナリを毎回コンパイル。ジョブ別成果物の混在を見直し |
| PR #100 `25daa87`（テストと性能計測のキャッシュ分離、初回） | [42072590717](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42072590717) | 73秒 | 全チェック成功。性能計測30秒、テスト52秒。`release-test-v3` と `release-benchmark-v3` のキャッシュ作成中 |

`actions/cache` で `~/.cargo/registry/index` を `Cargo.lock` ハッシュ別に保存する。Rustテストのjobだけが保存し、Clippy・統合ベンチマークのjobは読み取り専用にする。各jobで `cargo fetch --locked --offline` が成功した場合だけ後続のCargoをオフライン動作させる。索引またはパッケージが不足している場合は**必ずオンラインへ戻す**ため、ネットワークを理由にテストを省略しない。変更前のCI品質ゲートはすべて維持する。 `Swatinem/rust-cache` の `cache-workspace-crates: true` をreleaseテスト・性能ベンチマークに導入し、独立した共有キャッシュ名を `release-test-v3`（テスト）と `release-benchmark-v3`（性能計測）に分離した。両ジョブがそれぞれ必要な成果物を保存して再利用するため、初回作成と温キャッシュで速度を分けて検証する。コンパイル済み自作クレートも保存するが、ソースが更新された場合はCargoのフィンガープリントで再ビルドされる。**runnerの割当て待ち、ネットワーク、cache missなどの外部要因で60秒を超える場合があるため、継続的な全回保証ではない**。

### 2026-12-26: split3 の2シャード割り当て（再計測）
`_SHARD2_PINNED_SHARD` は `tests_bundle` を shard 1 に 0+2、shard 2 に 1+3 と置いていたが、実測では shard 2 が一貫して遅かった。rust-ci run 51883046151 / 51883060087 の nextest ログでテスト別の所要を合計すると、shard 1 が約104秒（`tests_bundle_0` 43〜47秒 + `tests_bundle_2` 31〜34秒 + `m1_final_acceptance` 15秒 + `integration_acceptance` 6〜7秒）、shard 2 が約153秒（`tests_bundle_1` 54〜62秒 + `tests_bundle_3` 59〜69秒 + `eval_harness_smoke` 25〜30秒 + `card_scenarios` 11〜13秒）で、テスト実行は 24〜26秒 対 38〜45秒。バンドルのコンパイルも 1+3 が重い（`sum=47.5秒` 対 `38.0秒`）。同じ2シャードのまま `tests_bundle_3` を shard 1、`tests_bundle_2` を shard 2 に移すと、テスト合計は約128秒 対 約128秒、バンドルコンパイル合計も約69秒 対 約67秒で両方向が揃う。2シャードの構成数・対象の網羅性・`--shard K/N` の排他はいずれも変えない。期待短縮は split3 実行の最長シャードで十数秒（実測の shard 2−shard 1 差 約27秒の中央値のうち、テスト実行差 12秒程度 + コンパイル差数秒）。

ジョブ全体の所要はビルドが支配的で（例: split の統合テスト1本はビルド147秒 + テスト実行66秒）、テスト実行の短縮だけでは大きくは変わらない。`split`（統合テスト1本）の中央値 234秒が `split3`（最長シャード 204秒）より長いため、混雑時の `split3` 抑制条件（`queued == 0` かつ空き9枠以上）を緩める案は同時実行枠と他PRの待ち時間を押し上げるため今回も採用しない。

### 2026-12-26: fmt/clippy を分割する折衷案の評価
成功時の壁時計から lint の直列化（約66〜73秒、うち rustfmt 約5〜8秒・clippy 約56秒）を除くため「rustfmt だけ先行ゲート、clippy は重いジョブと並走」にする案は、直近54実行（2026-12-26 01:23Z 以降の `ci.yml`）の実測では見送る。

- 成功18実行：各60秒前後の短縮見込み（18 × 約60秒 = 約1,080秒）。
- clippy 失敗7実行：変更前は 37〜167秒で打ち切っていたのが、重い4ジョブの完了まで待つ形になり約300秒/実行。増分 約220秒 × 7 = 約1,540秒、さらに重い4ジョブ × 約200秒 ≒ 約93 job-min を浪費する。
- rustfmt 失敗4実行は先行ゲートのままなので変化なし。
- 差し引きで平均壁時計は悪化し、ランナー消費も増える。よって採用しない。rustfmt と clippy を同一ジョブ内で並行実行する案は rustfmt が 5〜8秒のため短縮幅も同程度で、ジョブ構造を変える利得が小さい。

2026-12-26 の計測（rust-ci 実行 51856234476 / 51856047014 / 51855809491 / 51857602011 / 51857568161）で、`single` は `lib (test)` を opt-level=1 でコンパイルするためビルドだけで約293秒、実行全体で432〜508秒かかっていた。`split` は約240秒、`split3` は約208秒で、ランナー消費の合計も `split`（約370秒・2本）が `single`（約432秒・1本）より少ない。以前は `queued > 0` の時点で `single` に落ちていた（例: `queued=5>0 (active=11)` で空き10枠、`queued=3>0 (active=17)` で空き4枠）。混雑時の方が遅くなる逆転を避けるため、`single` は空きスロットが2未満（2本目のランナーを確保できない）ときだけ選び、`queued > 0` では `split3` を禁止して `split` を保つ。

`scripts/validate_bga_card_specs.py` は、台帳と仕様JSONの `implementation_status` がRust定義・専用テストと一致するか（`scripts/check_bga_card_status_consistency.py`）も同じ実行で検査する。台帳と仕様JSONは複数セッションが並行して更新するため、片側だけの更新をここで検出する。

[Script test suites](../.github/workflows/script-tests.yml) は `scripts/**`、`tests/**`、`.github/workflows/**` と、カード定義・カードデータ（`src/cards/**`、`src/registry.rs`、`src/registry/**`、`data/**`、`docs/card-catalog-ae-*.csv`）の変更で `Python unittest discovery` を実行する。ローカルでは例として `python -m unittest discover -s tests -p test_pre_pr_gate.py` で対象を絞れる。

カード実装 PR では `python3 scripts/card_impl_diff.py --check` で台帳とコードの整合性を確認する。`target/card-audit/` に出力される JSON と Markdown はコミット不要。テストでは一時ディレクトリに生成した両ファイルを検証する。

対象ファイルを変更する `main` への push または手動実行で、[Card implementation report](../.github/workflows/card-implementation-report.yml) が対象 SHA から両ファイルを生成する。`--check-reports --check` で再現性と整合性を検証し、成功時に Artifact `card-implementation-diff-<SHA>` として保存する。取得方法と再生成手順は[差分レポートの案内](card-implementation-diff.md)を参照。

### 2026-12-28: main の Rust CI 30 分バッチ（#4175 → #4202 で revert）

この案は #4175 で導入され、#4202（2026-12-28T02:38Z マージ）で revert された。現在は `ci.yml` の `push` が `[main, develop]` に戻り、main への push で Rust CI が起動する。以下は当時の設計と計測の記録。
- main へのマージごとに起動していた Rust CI を、`schedule`（毎時 7 分・37 分の 30 分間隔）に移した。`ci.yml` の `push` は `develop` のみに限定し、main push では起動しない。
- 起動した schedule run でも、`changes` ジョブの `main_batch` ステップが、このワークフローの直近の**完了した** schedule run（`event=schedule&branch=main&status=completed`）の `head_sha` と `conclusion` を確認し、同じ HEAD で `success` のときだけ `rust` / `benchmark` を `false` にして重いジョブを省略する（HEAD 変化時のみ実行）。直前 run が failure / cancelled、HEAD が異なる、履歴がない、Actions API の呼び出しが失敗した場合は `needed=true` として通常の検証を実行する（fail open）。
- no-op で重いジョブを省略した schedule run も workflow としては success で記録される。ただし省略は「直前の同一 HEAD の完了 run が success」かつ「その前に同一 HEAD の実検証が成功している」経路でしか起きない。手動実行や失敗 run しかない HEAD では省略しない（当時の対照テストは #4202 の revert で削除済み）。
- 根拠: 2026-12-28 の 24 時間で main push の Rust CI は 240 run / 1,020 分、うち 169 run / 538 分が `ci.yml` の concurrency（`cancel-in-progress: true`、group `rust-ci-${{ github.event.pull_request.number || github.ref }}`）によるキャンセルだった。連続する main push の間隔は中央値 2.5 分で、5 分以内が 151/239 組。30 分バケットでまとめると 45 run / 約 300 分（約 720 分/24 時間の削減）を見込む。数値の定義と測り方は [ci-metrics.md](ci-metrics.md)。
- PR、`merge_group`、`workflow_dispatch`、`develop` への push の挙動と、`CI required` の判定条件は変更しない。`main: CI required` ルールセットの required status check は PR 向けで、main push の CI はもともとマージを止めるチェックではない。
- **保証の範囲**: 30 分間隔は `schedule` トリガーの起動間隔であり、GitHub Actions の scheduled workflow は混雑時に遅延・欠落することがある。加えて run のキュー待ちと実行時間（main の完了 run は平均 6.6 分）も加わるため、「統合不具合を最大 30 分以内に検出する」ことの保証ではない。検出までの目安は schedule 遅延 + キュー待ち + 実行時間で、遅延・欠落した場合は次の起動または手動 `workflow_dispatch` まで延びる。
- **手動実行との競合**: `concurrency` は `rust-ci-${{ github.event.pull_request.number || github.ref }}` のままで、main の schedule run と main への手動 `workflow_dispatch` は同じ `rust-ci-refs/heads/main` group を共有する（`cancel-in-progress: true`）。重なった場合は後から入った run がもう一方をキャンセルし、キャンセルされた run は `conclusion=cancelled` の完了 run として残るため、次の schedule は `needed=true` で再実行する。`main_batch` が参照するのは `event=schedule` の完了 run だけなので、手動実行が先に成功していてもその HEAD の schedule は 1 回実行する。
- 日次の 1 本化（nightly 案 A）との違い: nightly は 1〜2 run / 7〜13 分で約 1,010 分/24 時間の削減と削減量は最大だが、マージ後の統合不具合の検出が最大 24 時間遅れる。30 分バッチは削減量が約 720 分とやや小さい代わりに、通常の検出遅れを 30 分間隔＋実行時間に抑える（schedule の遅延・欠落は保証外）。統合回帰を翌日まで許容できるなら nightly を選べばよい。

### 2026-12-28: 無駄打ち削減の計測
Actions API で 2026-12-27T00:40Z〜2026-12-28T00:40Z の24時間を集計した before 基準を記録する。

- 実行数: 1000（`cancelled` 130、キャンセル率 13.0%）
- 実行時間合計（`run_started_at`〜`updated_at` の近似）: 2772.7 分
- 多い順: `Rust CI` 172、`Card and player audits` 115、`Script test suites` 109、`Rustfmt autofix` 105、`BGA Card Spec Contract` 99、`Ledger Sync` 57（うち `workflow_run` 29）
- `Ledger Sync` の `workflow_run` は 10 head で最大 5 件ずつ発生していた。

今回の安全な範囲の変更は次のとおり。

- `mass-batch-smoke.yml` と `episode-data.yml` の concurrency を古い PR 実行のキャンセルへ変更し、手動実行は `run_id` で分離した。
- `rustfmt-autofix.yml` は、head がすでに `chore(fmt): apply rustfmt` または `chore(clippy): apply clippy fixes` のコミットのときに job を開始しない。PAT/GITHUB_TOKEN の既存分岐と、全適用チェックを新しい head に登録する経路は維持する。
- `g0-gate` / `mode-verification` の `cancel-in-progress: false` は exact SHA の証拠保持方針のため変更しない。`ledger-sync` の wake を一部の完了イベントだけに限定する案は、登録遅延・順序逆転で再同期を取りこぼすため採用しない。

マージ後 24 時間の after 集計は同じ API 条件で取得し、この節に追記する。

### 2026-12-28: テストプロファイル実験
統合テスト（`ci-test`、`--lib` を除く）の lib compile 支配時間を削るため、同じソース・同じ依存キャッシュでプロファイル設定だけを変えた実験を GitHub Actions 上で実施した。実験用 run: [52202695117](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52202695117)（各バリアントを別 runner で並列実行、`cargo nextest run --no-run` ののち `cargo nextest run`）。

| バリアント | ビルド | テスト実行 | 合計 | 判定 |
| --- | ---: | ---: | ---: | --- |
| baseline（opt-level 1, codegen-units 32, debug 0） | 162s | 65s | 227s | 基準 |
| codegen-units 64 | 186s | 86s | 272s | ビルド・テストとも悪化 |
| codegen-units 128 | 256s | 119s | 375s | 悪化 |
| opt-level 0, codegen-units 64 | 99s | 308s | 407s | ビルドは 63s 短縮だがテストが約 4.7 倍遅くなり総時間は悪化 |
| strip = symbols | 173s | 85s | 258s | 短縮なし |
| incremental 有効（cold build） | 163s | — | — | ビルド短縮なし。テスト工程は設定差で再コンパイルが発生 |

- `debug` は現行 `ci-test` プロファイルで既に `0` のため、debug 情報量の削減余地はない。
- incremental は CI の cold build では利得がなく、workspace crate キャッシュを有効化しない現行構成では効果がない。
- 最速の opt-level 0 はテスト実行が支配的になり、CI 全体では不利。codegen-units の拡大もこのコードベースでは逆効果だった。
- 結論: プロファイル設定の調整では lib compile 104s を実用上短縮できない。残る手段はテスト対象のビルド数削減またはクレート分割などの構造変更であり、単独の設定変更としては採用しない。
- 2026-12-28 の shard 構成での再測定（#4191 実験、integration 1/2・2/2）: `ci-test` は build 132〜140s + run 34〜37s、`ci-test-unit` は build 60〜65s + run 114〜120s で、合計はほぼ同じ（+3〜10s）かわずかに悪化。統合テストは `ci-test` のままにする。unit ジョブは既に `ci-test-unit`（build 55〜84s + run 82〜97s）で、これ以上のプロファイル変更余地はない。一方 data-specs 経路（`scripts/run_spec_tests.py`）は対象テストが少なく実行時間の増加（60→112s）よりビルド短縮（261→93s）が勝つため `ci-test-unit` を採用した（#4190）。

### 2026-12-28: 統合 shard のビルド内訳
統合テスト shard 1/2（job 161435305004、`ci-test`）の `[build-timings]` 出力:

- wall 137.9s / 31 units / unit 合計 188.0s
  - lib: 1 unit 105.1s（55.9%、[6.0..111.1s]）
  - tests_bundle: 2 units 44.6s（23.7%、24.6s + 20.1s、lib 完了後の [113.4..137.9s] に並列）
  - bins: 14 units 18.3s（9.7%）
  - standalone_tests: 12 units 14.1s（7.5%）
  - build_script: 2 units 5.8s（3.1%）

削減余地の確認:

- `[dev-dependencies]` は空。`[features]` は `perf-count-alloc` のみで、`perf-baseline.yml` 専用（テストジョブでは未使用）。
- テストターゲットは `[[test]]` 27 件（standalone + bundle 4）で、shard 1/2 と 2/2 の合計と一致し、未使用ターゲットはない。bins のテスト（`eval_harness`・`perf_baseline`・`paired_eval`）も実行されている。
- wall の 76% は lib 単体のコンパイル（105.1s）で、ターゲット・依存・フィーチャの整理では変わらない。lib 完了後の tail は約 27s（tests_bundle のコンパイル）。
- 結論: テスト範囲を変えずにターゲット・依存・フィーチャの整理で削れるビルド時間はほぼない。削るにはプロファイル（前節で不採用）かクレート構成の変更が必要。

### 2026-12-28: cache-workspace-crates の実測
実験（#4199、クローズ済み）: unit / integration ジョブの `Swatinem/rust-cache@v2` を `cache-workspace-crates: 'true'`・`shared-key` を v2 に変更し、キャッシュ未作成（cold）とヒット（warm）を比較した。

| 実行 | 状態 | unit build | integration build | キャッシュ |
| --- | --- | ---: | ---: | --- |
| run 52207182349 | 新規キー（cold） | 90s | 152s / 145s（1/2・2/2） | unit ジョブが 61.6MB を保存。integration の 2 shard は同一 shared-key のため “Failed to save: Unable to reserve cache with key … another job may be creating this cache” で保存できず |
| run 52207912521 | ヒット（src/lib.rs 変更） | 92s | 140s / 142s | 59MB を約 4 秒で復元したが `Compiling agricola-re-ai` が実行される |

- 単一クレート構成では Rust ソース変更時に唯一の workspace クレートが必ず再コンパイルされるため、ヒットしてもビルドは短縮されない（cold と同等）。
- 転送は約 60MB/PR、キャッシュステップに 4〜8 秒。見返りがないため `cache-workspace-crates: 'false'` のまま維持する。
- integration の 2 shard は同一 `shared-key` のため同時保存が失敗する。将来キャッシュを使う場合も `add-job-id-key` などで shard ごとに分ける必要がある。
- 効果が出るのはクレート分割で未変更側を再利用できる場合に限るが、分割自体は [ci-crate-split-estimate.md](ci-crate-split-estimate.md) のとおり非推奨。

### 2026-12-28: 再実行（rerun）の実測
2026-12-27T02:00Z〜2026-12-28T02:25Z に作成された `workflow_runs` 6,342 件を Actions API で集計し、`run_attempt > 1` を再実行として計測した。

- 再実行された run: **15 件（0.24%）**、attempt 2 の実時間合計 **5,136 秒（85.6 分）**。同期間の全 run 実時間（約 21,130 分）の **0.4%**。
- workflow 別:

| workflow | 再実行 | attempt 2 | 主な原因 |
| --- | ---: | ---: | --- |
| Browser UI E2E | 6 | 55.6 分 | 5 件: `browser-smoke` のステップ失敗→再実行で成功（フレーク）。1 件: concurrency の cancel 後 |
| Rust CI | 4 | 23.2 分 | `cargo test` 失敗→再実行で成功（フレーク）1、`rustfmt & clippy` の実失敗 1（再実行も失敗）、cancel 後 1、`action_required` 1 |
| Script test suites | 1 | 3.8 分 | `action_required` |
| Rustfmt autofix | 1 | 1.0 分 | `action_required` |
| Card and player audits / Pipeline Gates / BGA Card Spec Contract | 3 | 2.0 分 | `action_required` |

- 原因分類（attempt 2 秒ベース）: **フレーク 54.3 分（63%）**、人の操作（承認待ち `action_required` 14.6 分 + cancel 後 15.0 分）29.6 分（35%）、実失敗の再実行 1.8 分（2%）。
- `browser-smoke` のフレークは、Playwright シナリオ 229 件が pass 229 / fail 0 でもステップが失敗している事例を含む（ジョブのステップ結論が failure）。再実行 1 回あたり 6〜13 分と高額。

削減余地と対策:

1. フレークの本体は Browser UI E2E（約 47 分）。`node --test` や Playwright の待機を安定化するか、テストランナーのリトライを入れる。PR の明示 dispatch と日次 cron でしか走らないため件数は少ないが 1 件の被害が大きい。
2. 人の操作分では、concurrency の cancel を再実行しない（新しい push / 明示 dispatch で再実行される）、`action_required` の承認後にまとめて再実行しない運用にする。
3. 実失敗（rustfmt）は再実行しても直らない。attempt 1 のジョブ結論は `/actions/runs/{id}/attempts/1/jobs` で確認できるので、再実行前に確認する。

### 2026-12-28: 変更後の CI 計測（after）
計測: `python scripts/ci_metrics.py --hours 24`（窓 2026-12-27T02:41:51Z〜2026-12-28T02:41:51Z）。ベースラインは [ci-metrics.md](ci-metrics.md) の 2026-12-28 00:35Z 時点（6,110 run / 21,660 分）。同じ before 窓（12-27T00:35Z〜12-28T00:35Z）を再取得すると 6,115 run / 21,805 分だった。

#### 計測条件の注意

- #4169〜#4211 の一連の変更は 2026-12-28 01:26〜02:38Z にマージされた。now の 24h 窓には最後の約 71 分しか含まれないため、**24h 全体の差分は主に日次変動**であり、変更の効果を純粋には表さない。
- 変更の効果を見るため、変更後の 71 分スライス（12-28T01:25〜02:41Z）を前日同時刻（12-27T01:25〜02:41Z）と比較した。これも短時間・同時刻比較で活動量変動の影響を受ける。
- `ci_metrics.py` の実行時間は workflow run の壁時計（`updated_at - run_started_at`）で、ランナー消費分数ではない。

#### 24h 全体

| 指標 | before（docs 基準） | before（再取得） | now | 差分（now − 再取得） |
| --- | ---: | ---: | ---: | ---: |
| run | 6,110 | 6,115 | 6,108 | −7 |
| 合計分 | 21,660 | 21,805 | 20,464 | −1,341（−6.2%） |
| 成功 / 失敗 / キャンセル / スキップ | 4,688 / 471 / 659 / 250 | 4,701 / 473 / 661 / 250 | 4,611 / 426 / 671 / 396 | |

主な減少（分）: Rust CI 8,558→8,213（−345）、Card and player audits 1,321→1,126（−195）、Script test suites 2,598→2,410（−188）、Pipeline Gates 1,190→1,014（−176）、Rustfmt autofix 993→822（−171）、BGA Card Spec Contract 672→532（−140）、Browser UI E2E 2,406→2,333（−72）、G0 gate 1,125→1,056（−68）。

主な増加（分）: Browser UI E2E + Full Game 0→56（#4180 の統合で新設、65 run）、Rust CI 実験 2 本 0→15、Cardless Mass Batch Smoke 0→3、Episode Dataset 0→1、Ledger Sync 605→615（+11）。キャンセル 659→671、スキップ 250→396。

#### 変更後の 71 分スライス（効果の確認）

| 指標 | 前日同時刻 | 変更後 |
| --- | ---: | ---: |
| run | 432 | 436 |
| 合計分 | 1,669 | 429（−1,240、−74%） |

減少（分）: Rust CI 573→229、Script test suites 261→75、Card and player audits 170→16、BGA Card Spec Contract 155→2、Pipeline Gates 164→16、Rustfmt autofix 136→5、G0 gate 86→0、Mode-wide Simulator Verification 48→0、Browser UI E2E 27→16、Browser UI Full Game 8→3。増: Browser UI E2E + Full Game 0→46。run 数はほぼ同じで、合計分が大幅に減っている。

#### まだ効果が見えていない・注意が必要な項目

- Ledger Sync: 24h 605→615 分（+11）、`workflow_run` 175→184 run（193→211 分）。#4176 の効果は窓の大半が変更前のため未反映（before 基準 405 run / 624 分 → 402 run / 615 分でほぼ横ばい）。完全な after は 2026-12-28T03:00Z 以降の 24h 窓で別途取得する（[ci-metrics.md](ci-metrics.md) の手順）。
- main の Rust CI: 30 分バッチ（#4175）は #4202（02:38Z マージ）で revert 済み。main push は 240 run / 1,033 分（キャンセル 170）→ 220 run / 975 分（キャンセル 153）でまだ差は小さい。
- Browser UI E2E の失敗 17→21 件は draft reload のフレーク（#4211 で修正済み）。

### 2026-12-31: 混雑時の single フォールバック廃止（AGRI-122）
2026-12-31 時点の直近24件の Rust CI pull_request run（Actions API）を集計した。

| トポロジ | run 数 | ジョブ所要（例） | 合計ランナー時間/run（目安） |
| --- | ---: | --- | ---: |
| `single`（`free_slots < 2` で選択） | 15 | 477〜658秒（例: 625秒、658秒） | 約10.4分 |
| `split`（`--lib` + 統合テスト1本） | 9 | unit 206〜319秒 / integration 226〜348秒 | 約7.2〜9.4分 |

- `split` の内訳例（[run 52878736583](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52878736583)）: unit ビルド78秒 + 実行111秒 = 206秒、integration ビルド146秒 + 実行66秒 = 226秒、benchmark 193秒、lint 78秒。`#4543` の lint 並列化後は integration が critical path。
- したがって `choose_build_mode` は空きスロット不足や API エラーで `single` に落とさず、常に `split`（十分な余裕があれば `split3`）を選ぶ。`single` は `CI_ALLOW_SPLIT_BUILD=false` の明示時のみ。
- 期待効果: 混雑時に `single` を引いた約6割の PR run で critical path が約625秒 → 約330〜430秒、ランナー時間も run あたり約3分減。`split` 選択率が上がるため同時実行ジョブ数は増えるが、`single` の長時間占有が減る。

### 2026-12-31: split3 の unit テスト 2 シャード化（AGRI-136）
`split3` では統合テストが 2 シャードになって 1 本あたり 150〜193 秒に下がる一方、`--lib` の unit ジョブ 1 本（ビルド 85 秒 + 実行 149 秒 = 240 秒）が最長になり critical path を決めていた。空きスロットが十分なときだけ、unit テストも nextest の `--partition slice:M/2` で 2 ランナーに分ける。

- before（`split3`、2026-12-30 05:00Z〜12-31 05:00Z の Rust CI 424 run と 12-31 05:05Z の PR run 52905989655）: unit 240〜248 秒（build 85 + run 149〜161）、integration シャード 194〜198 秒、critical path 274 秒（run 作成→`CI required`）。
- after（PR #4582、`slice:1/2` の 2 run = run 52907210824・52907976000）: unit 1/2 127〜185 秒（build 63〜95 + run 53〜78）、unit 2/2 165〜176 秒（build 81〜84 + run 61〜80）、critical path 227〜296 秒（227 秒の run は integration シャード 207 秒が最長）。run 作成→`CI required` の値で、並列の benchmark は 140〜200 秒。
- 各 run の最大 job: before 248 秒（unit）→ after 207 秒（integration）。unit シャードの合計テスト数は 2,483 と完全に均等、実行時間は 53〜80 秒（負荷変動を含む）。`hash:1/2` は遅いテストが片側に寄り 60 秒 / 103 秒だったため `slice:1/2` を採用した。
- runner 時間: `split3` 1 run あたり unit 240 秒 → 2 シャード計 350 秒（+110 秒）。`split` と main push は 1 シャード（`slice:1/1`）のままなので追加コストなし。
- 計測上の注意: 同時刻でもランナー性能のばらつきが大きく（build が 120〜190 秒）、integration の値は 162〜277 秒に散った。ジョブ所要の中央値と最大値の両方で比較している。
## 2026-12-31: E2E 上位スローテストの 1 テストあたりコスト削減（#4576）

- 計測: 最新 main の web-e2e 2 run（52892470368 / 52891363388、head `12c23399e` / `dc8dae325`）と、PR #4576 の run 52895061795（head `a4ec54a85`）の node --test 出力から集計。
- 対象テスト時間合計（4 shard・16 worker の全テスト duration 合算）: 3789.8s / 3734.6s（平均 3762.2s）→ **3122.0s（−640.2s、−17.0%）**。
- 4 shard の E2E worker wall 合算: 16.9 分 / 16.6 分 → **14.0 分（−2.75 分、約 −16%）**。ランナー時間換算でも約 2.8 分/run の削減。
- 主な短縮（2 run 平均 → PR run）: A016 39.3→31.5s、A020 34.9→28.8s、C098 29.6→24.1s、C020 18.5→12.0s、A139 21.1→16.6s、D136 16.6→10.1s、D094 15.7→11.0s、D132 12.4→8.0s、E135 11.0→4.7s、A008 9.9→3.1s、D031 13.1→6.5s。
- B145 は 59.0→58.4s、E018 は 29.2→43.1s だった（ランナー負荷の分散が大きく、両者とも変更による有意な差は確認できない）。
- 変更: `tests/e2e/optional-choice-helpers.cjs` でサーバー状態の変化を追跡し、変化していない場合の重複 `reload()` を省略（`page.request.post` と `api()` は dirty、`uiPost` は synced として扱う）。`tests/e2e/support/browser.cjs` でワーカー共有 Chromium への接続を共通化し、上位の直接起動テストへ適用。B145/A016/A020/C098/A139/C020 はサブテスト間で 1 ページを再利用。アサーションと保存/再読込検証は不変。

## 2026-12-31: 遅い E2E テスト 31〜60 位への共有ブラウザ・reload 省略の横展開（#4579）

- 計測: 最新 main（a0fff0991、#4576 統合済み）の web-e2e run 52896859203 と、PR #4579 の run 52898089627（head `d45a5eb47`）の node --test 出力から集計。
- 対象テスト時間合計（4 shard の全テスト duration 合算）: 3143.6s → **2661.7s（−481.9s、−15.3%）**。
- 4 shard の E2E worker wall 合算: 17.1 分（1023.3s）→ **14.6 分（877.2s、−2.4 分、約 −14%）**。
- 横展開内容: 31〜60 位のうち直接 `chromium.launch` していた 12 ファイルを含む残り 77 ファイルを `tests/e2e/support/browser.cjs` の `connectBrowser()` に置換し、ワーカー共有 Chromium に接続。`tests/e2e/support/card-batch1.cjs` と `tests/e2e/support/web-card-batch.cjs` の `reload(page)` に UI/サーバー状態の同期追跡を追加し、状態が変わっていない reload を省略（`api()` と `page.request.post` は dirty、成功した `uiPost` は synced）。アサーションは不変。
- 主な短縮: card-batch1-web 38.0→29.3s、D099 22.3→14.5s、D080 20.9→15.8s、E039 20.1→16.0s、A017 19.5→15.2s、B165 18.3→12.5s、C020 17.4→14.1s、D006 15.6→11.3s、C015 15.5→9.4s、D094 14.2→9.1s、D125 13.9→10.2s、D136 13.1→9.7s、C016 12.6→9.9s、A040 8.7→4.1s、D031 8.4→5.9s、A019 9.0→6.0s、D132 9.7→6.7s。B145 83.7→54.7s は同ファイルへの変更はなく、ランナー負荷の分散を含む。
- CI: head `d45a5eb47` の web-e2e run 52898089627 と全チェックが成功。

## 2026-12-31: E2E の reload をページ再読込からアプリ内 state 適用へ（#4584）

- 計測: main 相当のコードに一時的な計測（api/uiPost/openSpace/reload の所要時間）を入れた web-e2e run 52905953398（workflow_dispatch）と、変更後 head `05f4a8364` の run 52907150497。どちらも 4 shard × 4 worker・全 760 ファイル。
- 計測で分かったこと（1 worker あたりの合計、例: 157.5s の worker）: `reload()` は 185 回・27.3s（1 回あたり約 148ms）、`api()` は 736 回・18.4s、`openSpace` 132 回・14.1s、`uiPost` 142 回・10.4s。`findSeed` は 7〜204 回で 0.1〜5.1s、`definitionMap` は 0〜10 回で 0.04〜1.2s と小さい。0.5% 未満の要素ではなく、`page.reload()` の再読込（344KB の `web/index.html` の再パースとアプリ初期化）が最大の固定費だった。
- 変更: `tests/e2e/optional-choice-helpers.cjs` の `client(page)` が、`/api/new`・`/api/play`・`/api/free`・`/api/harvest`・`/api/decision`・`/api/load`・`/api/action_details/commit` の応答ビューを保持し、状態が変わったときの `reload()` はそのビューを `state` に適用して `render()` する（エディタ・選択状態・ページ位置は初期化し、再読込後と同じ UI 状態にする）。ビューを持たない変更（`/api/save` 応答、生の `page.request.post`）は従来どおり `page.reload()`。`tests/e2e/support/card-batch1.cjs` と `web-card-batch.cjs` の `reload(page)` も同じ方式。`definitionMap` と `dealWithCards` の implemented プール取得はワーカープロセス内で 1 回にキャッシュ。アサーション・保存/再読込の検証・UI 操作は不変。
- 結果: テスト duration 合計（node --test spec 出力、1098 件）2299.7s → **2082.4s（−217.3s、−9.5%）**。16 worker の wall 合算 1888.3s → **1667.8s（−220.5s、−11.7%）**。最も遅い shard の wall 158.5s → **132.9s（−25.6s、−16.1%）**。
- 主な短縮（before → after、run 間の負荷差を含む）: E018 36.6→26.0s、A016 26.4→18.8s、A020 24.4→18.2s、A139 14.6→10.3s、card-batch1-web 24.7→21.9s、D047 6.3→3.7s、D147 7.2→4.5s、B080 7.7→5.1s。B145 47.2→65.3s・C015 8.8→13.5s は同ファイルへの変更の影響が小さくランナー負荷の分散とみられる。
- CI: head `05f4a8364` の web-e2e run 52907150497 は 4 shard すべて成功（failed_workers=0）。

## 2026-12-31: Full Game を最短 shard に移して critical path から外す（#4587）

- 計測: 最新 main `9a155bd27` の workflow_dispatch run 52912673869（静穏時）と直前の main push run 52904018254。
  - Playwright step 時間（shard 1/2/3/4）: 150s / 90s / 151s / 82s（run 52912673869）、276s / 262s / 228s / 202s（run 52904018254）。Full Game は 4 run とも 37〜45s（この 2 run では 43s）。
  - テスト duration 合計: 851 tests / 1478s（52912673869）、887 tests / 2999s（52904018254）。run 間のランナー負荷差が大きく絶対値は同一条件で比較できないが、ファイル順位は安定。
  - ホットスポット（52912673869）: E018 42s（shard 1/w3）、B145 41s（shard 2/w1）、A016 32s（shard 1/w4）、C098 31s・card-batch1 28s（shard 3/w1）、A020 27s（shard 1/w1）、Issue #109 D002 22s（shard 3/w2）。E018/B145 等は 1 ファイル内の組合せケースを逐次実行しており 1 worker を占有する。ファイル分割は今回の範囲外。
  - 構造: Full Game は shard 1 の Playwright 完了後に直列で走るため、shard 1 が最長 shard と並ぶ run では Full Game の 37〜45s がそのまま critical path に乗る。shard 4 は 4 run 中 3 run で最短。
- 変更: `.github/workflows/web-e2e.yml` の Full Game 実行条件を `matrix.shard == 1` から `matrix.shard == 4` に変更。Full Game の検証内容、shard のファイル選択、4 shard 構成、テスト総数は不変。ランナー消費は増えない。
- 結果（before = run 52912673869、after = PR #4587 head `5cecd415e` の run 52913875138）:
  - Playwright step 時間（shard 1/2/3/4）: 150 / 90 / 151 / 82s → 151 / 87 / 111 / 80s（run 間の負荷差を含む）。
  - Full Game: shard 1 の 43s → shard 4 の 36s（shard 4 完了 06:15:43、shard 1 完了 06:15:56 で critical path から外れた）。
  - shard の最長 step 列（Playwright + Full Game）: 193s（150+43）→ **151s**（−42s、−22%）。
  - web-e2e ワークフロー全体の wall: 313s（06:01:31–06:06:44）→ **286s**（06:11:12–06:15:58、−27s、−8.6%）。
  - テスト合計 duration は 851 tests のまま（1478s → 1282s はランナー負荷差で、テスト内容は不変）。
  - 過去 4 run の比較（Playwright step + Full Game）: 52891363388 は 343s→298s、52904018254 は 319s→276s、52892470368 は 298s→298s（変化なし。shard 3 が元々 critical）。

## 2026-12-31: 重い E2E ファイルの分解と A020 分割（#4590）

- 計測: run 52914607700（main `f4e34205d`、Playwright step 114/93/111/88s + Full Game 38s on shard 4）の node --test 出力をファイル単位・サブテスト単位で集計。最上位は B145 41.8s、E018 29.2s、web-view-missing-batch 27.0s、A016 20.9s、C098 18.8s、A020 18.5s、card-batch1 15.8s。
- 1 操作あたりのコスト（一時的な計測 probe run 52916992088、E018/B145 の fixture 使用）: `/api/load` 123〜253ms、`/api/play`（UI 経由）59〜192ms、`/api/save` 53〜65ms、`/api/preview` 44ms、選択肢クリック 84〜110ms、`/api/state` 10ms、不正リクエスト拒否 10ms、`page.goto` 607ms。重いファイルは「1 サブテスト = 1〜3 秒 × 16〜17 ケース」の積み上げで、1 ファイルが 1 worker を 40 秒前後占有する。
- 変更（#4590、tests/e2e のみ）: A020（18.5s）を 2 ファイルに分割し、共有ヘルパーを `tests/e2e/support/a020-double-turn-plow.cjs` に切り出した。早期コストと農場配置＋旧セーブ（6.9s）と almanac の支払い耕地（11.4s）が別ファイルになり、アサーション・検証内容は不変。ファイル名はカード ID トークン `a020` を保ち select-e2e-tests の対応を維持。
- 試行（#4589、マージせずクローズ）: B145 と E018 を各 3 ファイルへ分割。分割自体は通り、B145 は最大 25.1s・E018 は最大 13.6s に下がったが、新規ファイル挿入で後続ファイルの shard 割り当て（`index % 4`）が回転し、Full Game を載せる shard 4 が重くなった。
- 検証 run の結果（workflow_dispatch、すべて success）:

  | run | head | Playwright step（shard 1/2/3/4） | Full Game | 最長列 | 16 worker duration 合計 |
  | --- | --- | --- | ---: | ---: | ---: |
  | 52914607700 | `f4e34205d` | 114 / 93 / 111 / 88 | 38s（shard 4） | 126s | 1201s |
  | 52920744473 | `c8b786633` | 100 / 89 / 109 / 82 | 37s（shard 4） | 119s | 1171s |
  | 52919355467 | `56cb1b7f1`（A020 分割） | 85 / 106 / 115 / 124 | 38s（shard 4） | 162s | 1375s |
  | 52918017896 | B145+E018 分割 | 110 / 82 / 82 / 112 | 40s（shard 4） | 152s | 1299s |

- 結論: run 間のランナー負荷差が大きく（worker duration 合計が 1171s〜1375s）、分割でファイル占有は下がるが 4 shard の割り当てはファイル数増加でずれるため critical path の改善は保証されない。A020 分割後の run は負荷 +17% の時間帯で、正規化しても最長列は改善しなかった。次のレバーは (1) 実測 duration に基づく shard/worker 割り当て（`scripts/run-web-e2e-workers.cjs` と選択スクリプト）、(2) Full Game を shard と直列にせず専用ジョブで並列実行、の 2 つで、いずれも実測つきの承認が必要。

## 2026-12-31: E2E の shard/worker 割り当てを実測 duration ベースに（AGRI-139 / #4592）

- 変更: `scripts/run-web-e2e-workers.cjs` の round-robin 割り当て（shard は `index % 4`、worker は `index % workers`）を、ファイルごとの実測 duration に基づく貪欲法（LPT: 長いものから最小負荷の bin へ）に置き換えた。shard 分割のあと、各 shard 内を worker へ同様に分割する。
  - duration テーブルは `scripts/e2e-durations.json` に置き、実行時に読む（CI API 依存なし、決定論的、追加レイテンシなし）。未知ファイルはテーブルの中央値、テーブルが読めない場合は既定値 1500ms。全ファイルが同値なら LPT は従来の round-robin と同じ割り当てに退化する。
  - full suite（`E2E_TEST_FILES` 未指定）では Full Game が shard 4 で走るため、shard 4 の初期負荷に 38s を加算してテスト量を減らす。selected 実行（1 shard）でも worker 分割には LPT が効く。
  - `scripts/e2e-duration-reporter.cjs` が各 worker のファイル別テスト duration を `# e2e-file-durations {...}` の 1 行 JSON として出力し、`scripts/update-e2e-durations.cjs --run <run-id>...` が複数 run のログからファイルごとの中央値を `scripts/e2e-durations.json` に書き戻す。テーブルは 2026-12-31 に run 52923295786 / 52924516844 / 52925658097 の 3 run 中央値で生成（764 ファイル）。
  - worker 内のファイル実行順は従来と同じパス順（アルファベット順）に固定した。実行順を duration 順にすると、`web-view-missing-batch.test.cjs` の todo テストが共有サーバーに pending decision を残し、直後に走る `draft-verified.test.cjs` の `/api/draft/new` が 400 になる既存のファイル間状態依存が顕在化したため（2 run 連続で再現）。テスト間の分離は別課題。
- モデル予測（3 run 中央値テーブル、4 shard × 4 worker、Full Game 38s on shard 4）: 最長列 164s → 129.7s（−21%）。shard 別テスト合計 361/410/382/427s → 405/404/404/366s、worker 最大負荷 102/137/123/126s → 101/101/101/92s。
- 実測 before（run 52923295786、テーブルなし＝round-robin 相当 + Full Game 補正）→ after（run 52927391298、テーブルあり、全チェック成功）:
  - Playwright step 時間（shard 1/2/3/4）: 123 / 104 / 142 / 102s → **95 / 89 / 97 / 87s**。
  - Full Game: 42s → 36s。shard の最長列（Playwright + Full Game）: 144s（shard 3）→ **123s**（shard 4: 87+36、−15%）。
  - 16 worker の wall 合計: 1545.8s → **1309.5s**（テスト duration 合計も 1532.4s → 1300.3s とランナー速度差を含む）。
  - 同一 runner 上の worker 偏り（最遅 worker ÷ 平均 worker、shard ごと）: before 1.12 / 1.12 / 1.31 / 1.20 → after **1.02 / 1.05 / 1.02 / 1.05**。
- 注意: shard は別々の GitHub-hosted runner で走るため、runner ごとの速度差（同 run 内で ±15% 程度）が shard 合計のばらつきに残る。duration テーブルは定期的に `node scripts/update-e2e-durations.cjs --run <id>` で更新する。ファイル構成が大きく変わったときは新しい full run のログから作り直す。
- tests: `tests/test_e2e_schedule.py`（割り当ての網羅性、重いファイルの分散、worker バランス、Full Game 補正、テーブル未設定時の round-robin 互換、worker 内パス順、レポーター、更新スクリプト）。

## 2026-12-31: D002 / D003 のページ共有（#4620）

- `tests/e2e/d002-dwelling-plan.test.cjs`（7 サブテスト）と `tests/e2e/d003-furrows.test.cjs`（5 サブテスト）がサブテストごとに `browser.newPage()` + `page.goto()` していたのを、ファイル内で 1 ページを共有する形にした。状態は従来どおり `load()` で読み込み、アサーション・操作・フィクスチャは不変。
- PR の before/after（full dispatch 4 shard、run 52949241512 → 52966353845）: D002 14,960ms → **14,299ms（−4.4%）**、D003 17,558ms → **12,012ms（−31.6%）**。全テスト duration 合計 1561.3s → 1498.7s、最長 shard 189s → 153s（他ファイルのランナー速度差を含む）。
- マージ後の実測（run 52972828555、13:26:08Z、4 shard すべて success）: D002 **13,444.98ms**、D003 **11,390.57ms**。変更前の `scripts/e2e-durations.json` 中央値は D002 14,960ms、D003 16,627ms で、D003 の約 −31%、D002 の −10% が再現した。
- 教訓: 同一ファイル内で複数サブテストがページを作り直す E2E は、ページ共有と `load()` による状態適用だけで数割短くなる。残りのページ生成も `tests/e2e` 内で同じ形に直せる。

## 2027-01-01: 残りのサブテスト別ページ生成を共有ページへ（#4667）

- サブテストごとに `browser.newPage()` + `page.goto()` を繰り返していた残りのファイルを D002/D003 と同じ形にした: `e017-skimmer-plow`（5 サブテスト）、`a017-reclamation-plow`（5 サブテスト）、`d099-final-harvest`（`cpuLastSave` と 3 サブテスト）。`web-view-missing-batch` はテストごとにブラウザ接続を張り直し、実装済みカード定義マップも毎回取得していたため、1 ページ共有とプロセス内キャッシュにまとめた。アサーション・操作・フィクスチャ・検証内容は不変。
- 実測（full dispatch 4 shard、before run 53051860240 = main `6c126f6bc` → after run 53052455864 = PR head `10a380d77`、どちらも success）:
  - e017-skimmer-plow 9,125.6ms → **5,451.3ms（−40%）**、a017-reclamation-plow 12,230.3ms → **6,465.9ms（−47%）**、d099-final-harvest 10,768.9ms → 12,137.1ms（別の selected run 53051857850 では 8,416ms。run 間変動の範囲）、web-view-missing-batch 16,287.6ms → **15,011.6ms（−8%）**。
  - 全テスト duration 合計 1667.6s → 1418.8s、16 worker の壁時間合計は最大 132.5s → 107.0s、最長 shard の worker pool wall 140.5s → 107.9s（いずれも runner 速度差を含む）。
- `scripts/e2e-durations.json` の上記 4 ファイルの値を after run の実測値に更新した（他ファイルは従来の 3 run 中央値のまま）。
- 教訓: ページ生成を毎回やり直すのは `goto` 1 回あたり約 0.6s の実費。API 側の状態変更だけで済むテストでも、ブラウザ接続とカード定義取得はファイル単位で共有できる。

## 2026-12-31: duration テーブル更新と card-batch1-web のページ再利用（#4609）

- 計測: 最新 main（6b9c84d10）のフル web-e2e dispatch run 52946081872 / 52947747827 / 52949241512（いずれも success）の worker ログから `node scripts/update-e2e-durations.cjs` 相当でファイル別 duration の中央値を再生成（764 → 767 ファイル、合計 1576.7s → 1475.6s）。テーブル更新のモデル予測（4 shard × 4 worker、Full Game 38s on shard 4）: 最長列 129.8s → **122.8s（−5.4%）**、worker 最大負荷 101.4s → **94.2s**、shard 別テスト合計 405/405/404/366s → 377/377/376/339s。
- 変更（`tests/e2e` と duration データのみ）: `card-batch1-web.test.cjs` は 16 サブテストがそれぞれ `browser.newPage()` + `page.goto()` でページを作っていたため、1 ファイル内で 1 ページを共有し、サブテスト開始時の `reload()` で状態を適用する形に変更した。アサーション・API/UI 操作・検証内容は不変。
- 結果: before run 52946081872 → after run 52950665819（fe34039e2、4 shard すべて success）で、card-batch1-web の test duration は 20205ms → **9825ms（−51%、−10.4s）**。全テスト duration 合計は 1502.4s → 1502.3s で、他ファイルの run 間変動（B145 48s → 59s など）に埋もれた。同一 runner 上の worker 偏り（最遅 ÷ 平均）は before 1.05 / 1.06 / 1.03 / 1.04、after 1.07 / 1.04 / 1.06 / 1.02。shard 間の wall 差（after 97 / 124 / 104 / 90s）は runner 速度差が支配的。
- 教訓: shard 間の偏りは個別シードの固定割り当てでは制御できず、実測 duration テーブルが効くのは worker 内の偏りとファイル単体の占有。duration テーブルはファイル構成の変更やページ再利用の最適化後、3 run の中央値で再生成する。card-batch1-web のように `newPage()` + `goto()` をサブテストごとに繰り返すテストはページ再利用だけで約半分になる。

## 2027-01-01: duration テーブル再生成と Full Game shard の重み付け修正

- 計測: main 系で完走したフル web-e2e dispatch 5 run（52969997278 / 52970005345 / 52966353845 / 52978762684 / 53047182423、すべて success、0b0dbeb82 以降の HEAD）の worker ログから `scripts/update-e2e-durations.cjs` でファイル別中央値を再生成。777 ファイル、合計 1425.7s（旧テーブルは 767 ファイル・1465.2s、新規ファイル 10 本は未計測だった）。
- モデル（4 shard × 4 worker、Full Game 38s を shard 4、`scripts/e2e-schedule.cjs`）: 旧テーブル・旧配分は最長列 **123s**（shard 別テスト合計 379/379/379/341s）。新テーブル・旧配分は **120s**（shard 4 は worker 最大 82s + Full Game 38s）。
- 原因: `assignShards` は Full Game の 38s を shard 全体の負荷として 1 回だけ足していたが、実際はその shard のテスト壁（合計 ÷ worker 数）に 38s が直列加算される。worker 数倍（4 倍）に見積もらないと Full Game shard にテストを割り当てすぎる。Full Game 重みを `fullGameMs × workerCount` にすると、新テーブルで最長列 **99s**（shard 別テスト 395/395/395/243s、worker 最大 99/99/99/61 + Full Game = 99s）、旧配分から −21s（−17.5%）。
- shard 数比較（新テーブル、修正後の重み付け、Full Game 38s、worker 4）: 4 shard **99s**、3 shard **132s**、2 shard **198s**。テスト総量 ÷ worker 数 + Full Game は約 356 + 38s で shard 数によらず、shard あたりの固定費（checkout・node・フォント apt-get で実測 13〜24s を含む約 25〜30s）は 4→3 で約 30 runner 秒減るだけ。最長列 +33s と引き換えなので 4 shard を維持する。
- 実測のばらつき: 同一 run 内でも shard 4 の 4 worker が揃って 1.6 倍遅い run（53047182423、shard 4 テスト壁 131s + Full Game 46s）があり、通常は shard 4 テスト壁 75〜86s。Full Game ステップは 34〜46s（38s は妥当な中央値）。予測の最長列は runner 速度差で上下するため、5 run 中央値のテーブルとモデル差で評価する。
- 変更: `scripts/e2e-durations.json` を上記 5 run 中央値で更新し、`assignShards` に worker 数引数を追加して Full Game のシード負荷を `fullGameMs × workerCount` に修正。`scripts/run-web-e2e-workers.cjs` は shard 割り当て前に worker 数を渡す。回帰テスト `test_full_game_weight_scales_with_workers` を追加。

## 2026-12-31: ci-test / ci-test-unit の codegen-units を 4 / 16 に見直し（AGRI-136 以降の続き）

Rust CI の critical path は `test-integration`（`ci-test`、lib 1 クレート + テストバンドル 4 本）。2026-12-31 の PR run（例: [52943976896](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52943976896)）の `[build-timings]` は wall 215.1s で、lib 139.7s、tests_bundle 4 本の合計 199.3s（lib 完了後の tail 約 55s、4 並列）、standalone 39.9s、bins 27.0s。依存キャッシュはヒット（48MB、`cache-workspace-crates: false`）で、ワークスペースクレート 1 つと各テストクレートだけが毎回コンパイルされる。

4 vCPU ランナーに対して codegen-units 32/64 は分割過多と見込み、codegen-units だけを振る sweep を 2 回実施した（workflow_dispatch、[52946439890](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52946439890) / [52947832038](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52947832038)、各バリアントを別ランナーで並列実行、`CARGO_PROFILE_CI_TEST_CODEGEN_UNITS` 等で上書き、フルセットを build → run）。

| profile | codegen-units | build | test run |
| --- | ---: | ---: | ---: |
| ci-test（integration フルセット） | 2 | 147s | 49s |
| ci-test | 4 | 148〜158s | 57〜59s |
| ci-test | 6 | 183s | 77s |
| ci-test | 8 | 181〜200s | 62〜92s |
| ci-test | 16 | 168s | 71s |
| ci-test | 32（変更前） | 220s | 92s |
| ci-test-unit（`--lib`） | 4 | 99s | 157s |
| ci-test-unit | 8 | 74〜78s | 115s |
| ci-test-unit | 16 | 68〜82s | 112〜119s |
| ci-test-unit | 32 | 80〜81s | 119s |
| ci-test-unit | 64（変更前） | 99s | 204s |

- `ci-test` は cgu=4 で lib 112.5s / bundles 合計 116.2s（cgu=32 は lib 149.8s / bundles 207.5s）。ライブラリとテストクレートの両方が速くなり、テスト実行も短縮した。cgu=2 は build は最速だが run がさらに伸びる余裕を見て 4 を採用（同一 run 内で cgu=4 と差がない範囲）。
- 同一ランナーでの paired 比較（run [52952070640](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52952070640)、各バリアントで target ディレクトリを分け依存も含めて build、順序を入れ替えた 2 ジョブ）: 32→4 の順で cgu=32 build 223s / run 79s → cgu=4 build 205s / run 79s（−18s）、4→32 の順で cgu=4 build 234s / run 101s → cgu=32 build 247s / run 102s（−13s）。run 時間はほぼ同等で、同じランナー内では build が 13〜18s 短縮した。
- runner 間の速度差（±15〜30%）が大きいため、並列 sweep の差は大きめに出る。同一ランナーの paired 比較で確認できた確実な改善幅は build −13〜−18s（−5〜8%）で、critical path への寄与も同程度と見積もる。
- `ci-test-unit` は cgu=16 が最も良い。cgu=4 は build が伸び run も悪化、cgu=64 は build・run とも悪い。
- 変更: `[profile.ci-test] codegen-units = 4`、`[profile.ci-test-unit] codegen-units = 16`。opt-level と debug は不変。依存キャッシュの `shared-key` は `ci-test-deps-v2` / `ci-test-fast-deps-v2` に更新した（プロファイル変更で依存のコード生成設定が変わり、旧キャッシュとフィンガープリントが一致しないため）。
- 最初の PR run（[52949439017](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52949439017)、依存キャッシュが新キーで cold）: integration 1/2 build 150s（lib 107.5s + bundle 2 本 32.8s + 依存 55.1s）/ run 38s、2/2 build 164s（lib 116.6s + bundle 36.2s + 依存 62.8s）/ run 47s。依存 49 クレートの再コンパイル分を含む値で、冷キャッシュでも旧構成の 164〜215s と同程度以下だった。
- マージ後（#4608、11:28:46Z 以降）の integration 1/2 `[build-timings]`（units=31、warm）: 139.2s / 139.7s / 140.4s / 156.1s / 179.7s / 182.1s（run 52961359483 / 52958988175 / 52960029173 / 52969996310 / 52968589244 / 52965753147）。変更前の同時刻帯（cgu=32、units=31）は 119.7s と 190.5s で、runner 間の速度差が大きく、この非 paired の比較では −5〜8% を独立に確認できない。根拠は上記の paired 比較とする。
- 依存キャッシュの `shared-key` v2 化により、マージ後最初の PR run（[52956814078](https://github.com/cueikusuta/agricola-re-ai/actions/runs/52956814078)、11:31Z）は units=80（依存の再コンパイル込み）で integration 1/2 build 195.1s。11:47Z 以降の run は units=31 に戻った。


## Browser UI E2E shard の固定費（フォント取得）削減（2027-01-01）

`browser-ui` の各 shard は `apt-get update -qq` と `apt-get install fonts-noto-cjk fonts-noto-color-emoji` で日本語フォントを入れていた。run [53051936178](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53051936178) のジョブ別ログでは、フォントステップ 11〜28 秒のうち約 16 秒が `apt-get update`、約 6 秒が dpkg のステータスデータベース読み込みで、パッケージ取得自体（61.2MB）は 1.6 秒、`fonts-noto-color-emoji` はランナーイメージに導入済みだった。

変更: ランナーイメージ同梱の apt パッケージリストから `apt-get download fonts-noto-cjk` で .deb を取得し、`dpkg-deb -x` で展開して `NotoSansCJK-*.ttc` だけを `~/.local/share/fonts` に置く。パッケージリストが参照できず取得に失敗した場合だけ `apt-get update` と再取得へフォールバックする。絵文字フォントが欠けている場合も同様に apt で入れる。ワークフローの job 構成・shard 数・テスト対象は変えていない。

計測（full dispatch。shard 1〜4 の「テスト以外のステップ合計」とフォントステップ）:

| run | shard 1 | shard 2 | shard 3 | shard 4 |
| --- | --- | --- | --- | --- |
| 変更前 [53051860240](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53051860240) | 22s（フォント 15s） | 21s（14s） | 19s（13s） | 18s（11s） |
| 変更前 [53051936178](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53051936178) | 45s（28s） | 29s（15s） | 34s（19s） | 23s（13s） |
| 変更後 [53053043093](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53053043093) | 15s（6s） | 16s（6s） | 13s（6s） | 17s（7s） |

- フォントステップは 6〜7 秒で固定（apt-get download 約 2s、dpkg-deb 展開 約 4s）。既存の apt 依存は 1 秒未満で済む。
- shard あたり固定費は中央値 20 秒前後から 13〜17 秒へ。4 shard 合計で約 25〜35 ランナー秒/run の削減、critical path も最も重い shard で 5〜10 秒短くなる。テスト本体の壁（85〜140 秒）は run ごとのランナー速度差が大きく、固定費を除いた比較で確認した。
- ログ確認: フォントステップは `apt-get update` を一度も実行せず、`fc-match 'Noto Sans CJK JP'` が `Noto Sans CJK JP` を返し、全 4 shard のテストと Full Game が成功した。

### JP サブセット OTF の直接取得（2027-01-01 追加）

前段の変更後も、フォントステップは shard あたり 5〜11 秒（直近の full dispatch 10 本では 5〜34 秒）残っていた。run [53064406941](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53064406941) のジョブ別ログの内部時刻では、61.2MB の `fonts-noto-cjk` .deb の取得・展開・`fc-cache` が 3.5〜5 秒、開始前の `fc-list : family`（fontconfig キャッシュが冷たい）と `apt-get download` の初期化が 1.3〜2 秒だった。

- actions/cache でフォントを配る案は見送り: 復元対象が .deb 相当の 61MB 前後になり、復元だけで取得（2.8〜4.8 秒）と同程度、初回は 4 shard 分の保存も走る。
- 採用手順: notofonts/noto-cjk の固定タグ `Sans2.004` から JP サブセットの `NotoSansJP-Regular.otf`（4.5MB）と `NotoSansJP-Bold.otf`（4.7MB）を `curl` で取得し、SHA-256 を検証して `~/.local/share/fonts` に置く。取得失敗またはハッシュ不一致なら従来の `apt-get download fonts-noto-cjk` 経路へフォールバックする。開始時の `fc-list` 2 回は `dpkg -s fonts-noto-color-emoji` とファイル有無の確認に置き換え、fontconfig のコールドスキャンを 1 回（末尾の `fc-match 'Noto Sans JP'`）に減らした。ワークフローの job 構成・shard 数・テスト対象は変えていない。

| run | shard 1 | shard 2 | shard 3 | shard 4 |
| --- | --- | --- | --- | --- |
| 変更前 [53064406941](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53064406941) | 5s | 6s | 5s | 11s |
| 変更前 [53063891191](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53063891191) | 8s | 8s | 7s | 10s |
| 変更後 [53066210471](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53066210471) | 3s | 3s | 3s | 3s |

- 変更後は全 4 shard が 3 秒（ステップ内の自己計測も `Font setup finished in 3s`）。`fc-match 'Noto Sans JP'` が `Noto Sans JP` を返し、apt フォールバックは未実行、全 shard と Full Game が成功した。
- shard あたり 2〜8 秒（中央値で約 3 秒）の短縮。4 shard 合計で 10〜15 ランナー秒/run。残る 3 秒は `curl` 2 本・`sha256sum`・`fc-cache`・冷たい fontconfig の初回ロード。

## Script test suites の静的解析結果キャッシュ（2027-01-01）

- 背景（実測 2026-12-31）: `Python unittest discovery` の直近成功 run [53056837746](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53056837746) は job 1 分 17 秒（プロファイル選択 4 秒、テスト実行 64 秒。`-v` の 849 テストを 62.7 秒で実行）。12-31 の Script test suites は 332 run / 465.1 runner 分（前日 12-30 は 503 run / 1,070.2 分）。無作為に抜いた 65 run のログでは 63 run が `full` プロファイル、2 run だけが `card` だった。フル実行でも約 60% の時間は、`validate_bga_card_specs.run()` の反復（全テストで約 14 回）が占め、1 回ごとに `SourceIndex` が 2 個作られ `index_cards(collect_sources())` が 2 回走っていた。
- 変更パスによる対象絞り込みの検討（採用せず）: カード系モジュールは `src/**` の本番 Rust と `tests/*.rs`、`tests/e2e/**`（`check_card_test_status.web_test_evidence`）も読むため、Rust 変更だけの PR からカードデータ系モジュールを外すことは網羅性を落とす。full 専用モジュールのうち Rust 変更で不要と言えるのは 25 モジュール約 15 秒分だけで、`card` allowlist に `tests/e2e/**` を足しても 12-31 のサンプル 62 PR のうち `card` に移るのは 2→16 件と限定的だった（`src/engine.rs` など `src/` 本体の変更が最多の阻害要因）。
- 実装: リポジトリの静的解析を内容キーのメモ化にした（`scripts/card_impl_diff.py` の `index_cards`、`scripts/check_bga_card_status_consistency.py` の `SourceIndex._scan_src` / `_scan_integration` と `_repository_definition_ids`）。キーはファイル名と本文の SHA-256 で、ソースが変われば必ずキャッシュミスになる。テストは同じリポジトリ状態で複数回 validator を回すため、2 回目以降は解析結果を使い回す。ワークフロー YAML は変更しない。
- ローカル実測（Windows、同じ worktree を変更前後で使って計測、`scripts/run_script_tests.py`）: `--profile full` 849 テスト 78.5 秒 → 852 テスト 43.4 秒（−45%、テスト +3 は本変更の回帰テスト）、`--profile card` 426 テスト 53.0 秒 → 429 テスト 35.0 秒（−34%）。CI のテストステップ 62.7 秒は同じ比率なら約 35 秒になる見込み（マージ後に Actions の実測で確認する）。

## Script test suites の subprocess 再解析を in-process に統合（2027-01-01）

- 背景（#4676 マージ後の実測）: run [53060994325](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53060994325)（HEAD `77ba37ef`）は job 52 秒・テスト実行ステップ 43 秒（853 テスト、41.7 秒）。残る重い 3 モジュール `test_bga_card_specs_builder`・`test_card_impl_diff`・`test_audit_ops_modules` は、テスト本体ではなく別プロセスで CLI を再実行しており、内容キーのメモ化をプロセス間で共有できなかった（ローカル計測 4.6 / 6.1 / 2.9 秒）。
- 変更（#4680）: 3 モジュールの subprocess 実行を同一プロセスのエントリポイント呼び出しに置き換えた。`validate_bga_card_specs.run()`、`card_impl_diff.main(argv)`、`audit_ops_modules.main(argv=None)`（引数リストを受け取る形に変更）。アサーション・出力ファイル・終了コードの検証内容は不変で、ワークフロー YAML は変更しない。先行モジュールが同じリポジトリ状態で温めた解析キャッシュを 3 モジュールが共有する。
- ローカル実測（Windows、`scripts/run_script_tests.py`）: `--profile full` 853 テスト 37.5 秒 → 32.9 秒、`--profile card` 429 テスト 26.0 秒。1 プロセス内のモジュール別では `test_bga_card_specs_builder` 4.6→2.2 秒、`test_card_impl_diff` 6.1→1.1 秒、`test_audit_ops_modules` 2.9→3.1 秒（audit 本体は 1 回の実解析が必要なため減少なし）。
- CI 実測: run [53064677217](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53064677217)（HEAD `6bf4b6ff`、`full` プロファイル）は job 37 秒（00:48:47Z〜00:49:24Z）、テスト実行ステップ 24 秒（00:48:56Z〜00:49:20Z、unittest 集計 22.4 秒、853 テスト）。変更前の job 52 秒・テストステップ 43 秒から、テストステップ 43→24 秒（−44%）、job 52→37 秒（−29%）。
- 注意: 3 モジュールは CLI の引数解析・標準出力・戻り値までは引き続き検証するが、独立した子プロセスであること自体は検証しなくなる。`if __name__ == "__main__"` の薄い入口は未カバー。

## Browser UI E2E の select 直列区間と debug ビルド短縮（2027-01-01）

full web-e2e run 26 件（2026-12-31T22:24Z〜23:14Z、success/failure 完走分）のジョブ／ステップ時間を集計した:

| 区間 | 変更前の実測 |
| --- | --- |
| `select` ジョブ | 12〜29s（中央値 19s）。内訳は `actions/checkout` の `fetch-depth: 0` が大半（11〜13s、全ブランチとタグを取得） |
| `build-server` ジョブ | 64〜102s（中央値 80s）。`cargo build --locked` が 53〜87s（中央値 68s）、`Swatinem/rust-cache` restore 1〜8s、checkout 3〜6s |
| `build-server` の待ち | `select` の完了を待つため、run 開始から `build-server` の開始まで直列に 18〜30s |
| shard のサーバー取得 | Actions キャッシュ `web-e2e-server-v1-<os>-<sha>` は同一 run の `build-server` が保存したものを 4 shard が復元（命中率は実質 100%、1〜3s）。2027-01-01 の容量対策で、この受け渡しはソースハッシュキー `web-e2e-server-src-v1-<os>-<hash>` の再利用に置き換えた |

変更（job 構成・shard 数・トリガーは不変）:

- `select` の checkout を `fetch-depth: 1` にし、pull request イベントのときだけ `git fetch --no-tags --depth=1 origin "$BASE_SHA"` でベースコミットを1つ取得する。`scripts/select-e2e-tests.cjs` は shallow クローンで merge base が引けない場合に `git diff base..head`（ツリー比較）へフォールバックする（PR の merge commit に対しては three-dot と同一の差分になることを直近 12 merge commit で確認。ただし `base.sha` がチェックアウトされる merge commit の第 1 親より古いと base 側の変更が混ざるため、2027-01-02 に merge commit の第 1 親を基準にする修正を入れた。末尾の「E2E 選択の比較基準を PR merge commit の第 1 親に変更」を参照）。
- `build-server` の `cargo build --locked` に `CARGO_PROFILE_DEV_DEBUG=0` を渡し、E2E 用サーバーバイナリから debuginfo を落とす。生成物は 37.0MB → 11.0MB になり、Actions キャッシュの転送量も約 1/3 になる。

計測（full `workflow_dispatch`、いずれも全ジョブ success）:

| run | select ジョブ | select の checkout | build ステップ | build-server ジョブ |
| --- | ---: | ---: | ---: | ---: |
| 変更前（26 run 中央値） | 19s | 12s | 68s | 80s |
| 変更後 [53054941720](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53054941720) | 6s | 3s | 57s | 76s |
| 変更後 [53055529748](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53055529748) | 6s | 2s | 52s | 75s |

- `select` は 19s → 6s（−13s）。`build-server` のビルドステップは 68s → 52〜57s（−11〜16s）。合わせて critical path の直列区間が約 24〜29s 短くなり、1 run あたり約 0.5 ランナー分の削減。
- 参考: 同じ時間帯の release ビルド（`capy/e2e-release-server`、run [53054449775](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53054449775)）は 161s で、debug ビルドの 2.4 倍。debuginfo を落とした debug ビルドは release より大幅に速い。
- 残る直列区間は `select`（6s）→ `build-server`（75s、うちビルド 52〜57s）。`build-server` が `select` を待つ待ち時間とランナー待ち（実測 0〜41s）は残る。`select` と `build-server` を1ジョブに統合する案は job 構成の変更になるため、これらの計測を添えて別途承認を仰ぐ。
- 2027-01-01: 統合ではなく `build-server` の `needs: select` を外して並列化し、`browser-ui` が両方を待つ形にした（PR #4678、上節「Browser UI E2E の選択実行の内訳と select・ビルドの並列化」）。


## 2027-01-01: 整形ゲートの `changes` 統合（#4670）

`format-check`（`rustfmt fast check`）ジョブを廃止し、同じ `cargo fmt --all -- --check` を `.github/workflows/ci.yml` の `changes` ジョブ内（`Decide whether the rustfmt check applies` → `Check Rust formatting`）で実行する。重いジョブ（`test` / `test-unit` / `test-integration` / `build-unit-archive` / `benchmark`）はこの時点では `needs: [changes]` だけを持ち、整形チェック通過後に開始した。2027-01-01 の #4732 で `needs` に `lint` が加わったが、`lint` は `arena/*` PR だけで実行されるため、それ以外の PR は従来どおり並列のまま。planner 用の sparse checkout は通常の checkout に置き換えた（sparse のままだと `Cargo.toml` が無く整形チェックが動かない）。

- 2026-12-31 22:04〜22:54Z の緑の PR run 22 件（split 19・split3 2・single 1）の split モードの内訳中央値（run 作成→`CI required` の壁時計は 515 秒）: run 作成→`Detect changed files` 開始 55 秒（GitHub のスケジューリング待ち）／`changes` 9 秒／`changes` 完了→`rustfmt fast check` 開始 **54 秒**（3〜106 秒）／fast check 13 秒／fast check 完了→テスト job 開始 38 秒／最長のテスト job 255 秒（unit 246 = build 80 + run 144、integration 255 = build 164 + run 76、benchmark 173）／テスト完了→`CI required` 開始 24 秒／gate 4 秒。
- 変更後（PR #4670 の run [53052675381](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53052675381) attempt 2、head `469fb778`、23:15:30Z〜23:20:35Z）: `changes` 18 秒（paths-filter 3 + checkout 2 + planner 1 + 判定 1 + rustfmt 7）、`changes` 完了→unit 開始 3 秒・integration 開始 4 秒、unit 208 秒、integration 255 秒、ゲート待ち 26 秒、`CI required` 2 秒。`changes` 完了→`CI required` 完了は 287 秒（変更前の中央値 397 秒、差はほぼ fast check の runner 待ち 54 秒と fast check の直列 13 秒の除去）。attempt 1 は `changes` 13 秒、`changes` 完了→テスト開始 31〜66 秒（run 中に runner 待ちが重なった回）、integration 352 秒。
- 追加サンプル（run [53054751936](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53054751936)、head `46a5b1b7`、23:22:23Z〜23:28:23Z）: `changes` 22 秒、`changes` 完了→テスト開始 72 秒（runner 混雑）、unit 254 秒、integration 237 秒、ゲート待ち 3 秒、`changes` 完了→`CI required` 完了 338 秒。
- 早期失敗の確認: 未整形の `src/lib.rs` を含む検証ブランチの run [53053849160](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53053849160)（`workflow_dispatch`）は `changes` の `Check Rust formatting` で失敗し、unit / integration / benchmark / archive は skipped、lint 系（当時は `lint`、#4732 以降の非 arena は `lint-parallel`）は `!cancelled()` で実行され同じ整形違反で失敗、`CI required` も失敗した。
- 運用上の注意: 整形違反は今後 `changes` ジョブ（`Detect changed files`）の失敗として現れ、`rustfmt fast check` というチェック名は無くなる。`rustfmt-autofix` は `lint` 失敗時に従来どおり起動する（`lint` の `if` に `!cancelled()` を追加）。docs-only PR では checkout も rustfmt も走らない。main push では 4 時間バケットが due のときだけ整形チェックを実行する。
- ジョブ数は 1 run あたり 7 → 6 に減る。

## Browser UI E2E のサーバービルドを `--bin` に限定し Rust ソースハッシュで再利用する（2027-01-01）

`build-server` の `cargo build --locked` は、E2E が使う `agricola-re-ai`（`src/main.rs`）だけでなく `src/bin/` の解析用バイナリ 11 本（`eval_harness.rs`・`paired_eval.rs` など計約 6.6 千行）も毎回ビルドしていた。また `Swatinem/rust-cache` は `CARGO_PROFILE_DEV_DEBUG=0` 導入前のキャッシュを同一キーで復元し続け（`Cache up-to-date` で上書きされない）、依存クレート 25 個を毎 run 再コンパイルしていた。

変更（`build-server` のステップのみ。job 構成・トリガー・matrix・shard 数・検証対象は不変）:

- ビルドを `cargo build --locked --bin agricola-re-ai` に限定し、`rust-cache` の `prefix-key` を `v1-rust` に上げて debuginfo 無しの依存を保存し直す。
- サーバーバイナリの入力（`Cargo.toml`・`Cargo.lock`・`build.rs`・`.cargo/config.toml`・`src/`・`tests_harness/`）の SHA-256 をキーにした `actions/cache`（`web-e2e-server-src-v1-<os>-<hash>`）を追加し、一致するキャッシュがあれば `rust-cache` とビルドを丸ごと省略する。`web/**` や `tests/e2e/**` だけを変えた PR は main と同じ Rust ソースなのでヒットする。

計測（full `workflow_dispatch`、いずれも全ジョブ success）:

| run | 状況 | ハッシュ計算 | 既存サーバー復元 | rust-cache | build ステップ | build-server ジョブ |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 変更前（main 系 34 run、`--bin` 無し） | — | — | — | 2〜14s | 45〜81s（中央値 57s） | 57〜101s（中央値 76s） |
| [53067701288](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53067701288) | 初回（キャッシュ冷） | — | — | 1s | 54s | 62s |
| [53068265688](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53068265688) | 依存キャッシュ温（`--bin` のみ） | — | — | 7s | 52s | 74s |
| [53068626326](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53068626326) | ソースハッシュ初回（保存） | 0s | 1s | 3s | 61s | 75s |
| [53069013037](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53069013037) | ソースハッシュ命中 | 0s | 1s | skipped | skipped | **8s** |

- `--bin` 限定と `rust-cache` 更新だけで build ステップは中央値 57s → 52s（約 −5s）。ワークスペースの lib コンパイル（約 48s）が大半で、残りは 12 本のバイナリのビルドと毎回の依存再コンパイルだった。
- ソースハッシュ命中時は build-server が 75s → 8s（−67s）。ミス時もハッシュ計算と保存で +2〜3s のみ。ブラウザ shard は同じバイナリを復元する（2027-01-01 の容量対策でキーは `web-e2e-server-src-v1-<os>-<hash>` に統一した）。
- ログ確認: 命中 run では `Restore a server built from identical Rust sources` が命中し、`Build local web server` と `Swatinem/rust-cache` は skipped、全 4 shard と Full Game が成功した。

## Browser UI E2E の Full Game を 4 サーバーで並列実行（2027-01-01）

Full Game ステップ（4 シナリオの 14 ラウンド対戦 + 配布確認）は 33〜43 秒で、shard 4 の Playwright ステップの後ろに直列で走る。shard 4 が最長 shard と並ぶ run ではそのまま critical path に乗る。

計測（一時的なタイマーを入れた probe run [53070113449](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53070113449)、full dispatch、4 vCPU ランナー）:

- シナリオ別の `gameTotal`（probe のオーバーヘッドとランナー負荷を含む。probe 無しの同じ時間帯の実測は 7.9〜9.5s）: seed 42 が 10,195ms、seed 43 が 11,776ms、seed 44 が 9,981ms、seed 45 が 9,068ms。
- seed 43 の内訳: 確定ボタン押下からサーバー応答とダイアログ終了までの待ちが約 4.7s（39%。`submitAndRequireSuccess` 2.33s + `playAndObserveResponse` 2.28s + `submitAndRequireError` 0.08s）、残り約 7.1s（61%）がブラウザ自動化。自動化の主な内訳は `attemptManualOperations` 4.94s（入れ子の `chooseAction` と確定待ちを含む）、`chooseAction` 合計 3.83s（ページ送りとボタン探索の往復）、`inspectAvailableEditors` 1.75s、`doHarvest` 1.58s、round 7 の reload と `visibleFingerprint` 0.35s、`verifyPrivateHand` 0.16s。
- つまり応答待ち約 4 割・テスト側自動化約 6 割で、#4682 のホットパス改善は応答待ち側にすでに反映されている。テスト側の往復削減でも縮む余地はあるが、4 シナリオは互いに独立なので、まずシナリオを並列化するのが大きい。

変更:

- `tests/e2e/full-game.cjs`: サーバーは 1 プロセス 1 セッションなので、シナリオ 1 はワークフローが起動する `AGRICOLA_WEB_URL`（8787）をそのまま使い、シナリオ 2〜4 はテスト自身が空きポート（`AGRICOLA_WEB_PORT=0`、出力 URL を待って接続）でサーバーを起動する。4 シナリオの subtest を `node:test` の `{concurrency: 4}` で同時に走らせる。シナリオごとに独立した通信カウンター（旧モジュール共有の `traffic`）を持つ。サーバーバイナリが無い環境では従来どおり 1 URL で順次実行する。検証内容・アサーション・成果物の形は変えていない。
- `scripts/e2e-schedule.cjs`: Full Game の shard 4 重み `FULL_GAME_MS` を 38,000 → 20,000ms に更新（4 並列後のステップ実測 18s に対する余裕込み）。モデルの最長列は 98.5s → 93.5s（shard 別テスト合計 394/393/394/241s → 374/374/374/301s）。`tests/test_e2e_schedule.py` の既定値テストも追随。

計測（full `workflow_dispatch`、いずれも全ジョブ success。before = main `ce5a92909` の run [53071022159](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53071022159)、after = この PR の head `d4baaaf65` の run [53071504886](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53071504886)）:

| 指標 | before | after |
| --- | ---: | ---: |
| Full Game ステップ | 36s | **18s（−50%）** |
| Full Game テスト本体（4 シナリオ + 配布確認） | 35.3s（8.27 / 9.51 / 8.78 / 7.93s） | **17.5s**（15.0 / 16.5 / 15.9 / 14.5s） |
| shard 4 の Playwright ステップ | 67s | 63s |
| shard 4 のテスト直列合計（Playwright + Full Game） | 103s | **81s** |
| 同 run の最長 shard（参考・ランナー差を含む） | shard 3 129s | shard 3 148s |

- 並列化で 1 シナリオあたりの時間は 8〜9.5s から 14.5〜16.5s に伸びる（4 vCPU を 4 サーバー + Chrome + Node で共有するため）が、4 本の合計は半分になる。
- ログ確認: 4 シナリオすべてが同時に開始し、coverage の内容（`uiSubmits` 49/55/71/61、手動操作・ダイアログ観測・最終順位）は before と一致した。追加起動したサーバーのログは `artifacts/full-game-server-{2,3,4}.log` に残る。

## 失敗 run の早期終了: matrix fail-fast と Full Game 停止（AGRI-183、2027-01-01）

`reports/AGRI-181.md` の「直近 6h の失敗 run が総消費の 32%」を受けて、失敗 run の内訳を job 単位の開始・終了時刻で分類し、成功時の待ち時間を変えない範囲で効くレバーを実装した。対象は 2026-12-31T20:03:11Z〜2027-01-01T02:03:11Z（6h、run 1,111）と同 24h 窓（run 2,756、job 付き run 999 / 2,421）の Actions jobs API スナップショット。

### 失敗 run の内訳（Rust CI + Browser UI E2E の失敗のみ）

| 指標（runner 分） | 6h | 24h |
| --- | ---: | ---: |
| 全消費 | 3,684.5 | 9,917.3 |
| 失敗 run の消費（run 数） | 1,183.2（119） | 2,735.5（251） |
| うち失敗した job 自身 | 296.8 | 733.7 |
| うち最初の失敗より前に完了した並走 job | 374.0 | 821.4 |
| うち最初の失敗後に走り続けた他 job | 284.0 | 663.5 |
| └ matrix 内の兄弟 shard（早期終了の対象） | 39.9 | 92.5 |
| └ 別 job の並走（cross-job、対象外） | 182.7 | 449.6 |
| └ rustfmt autofix など失敗後の後処理（無駄ではない） | 61.9 | 121.4 |
| うち失敗した shard に続けて走った Full Game ステップ | 1.4 | 12.9 |

- 失敗 run の消費の約 3 割は「失敗確定後に並走 job が走り続けている」時間だった。残りの大半は失敗より前に完了した並走 job で、成功時の待ち時間と引き換えにしか削れない。
- 失敗した job 自体は速い（`cargo nextest` は既定で最初の失敗テストで打ち切るため、unit のテスト実行ステップは平均 1.6〜2.3 分）。`--no-fail-fast` は付いておらず、nextest 側の追加変更は不要だった。
- 失敗の発生源は `arena/*` ブランチが多く（24h の失敗 run 消費 2,735.5 分のうち 1,506.3 分 = 55.1%）、E2E 失敗 101 run の 70 run が `arena/*`、Rust CI 失敗 150 run の 82 run が `arena/*` だった。

### 検討した案（24h 換算）

| 案 | 削減見込み | 成功時の待ち時間 | 判断 |
| --- | ---: | --- | --- |
| matrix fail-fast（E2E shard 4 本、split3 の unit/integration 2 本）+ 失敗 shard の Full Game 停止 | **105.5 分**（全体 −1.1%、失敗 run の −3.9%） | 変化なし（成功 run は全 shard 実行のまま） | **実装** |
| Rust の別ジョブ間 fail-fast（lint・unit・integration・benchmark を 1 つの matrix にまとめて fail-fast: true、または失敗時に他 job を止める仕組み） | 最大 449.6 分（全体 −4.5%） | 変化なし | workflow 構造の変更。2027-01-01 の #4732 で `arena/*` PR 限定の順序ゲートとして実装（通常 PR は対象外） |
| 重い job を lint の後ろに直列化（`needs: lint`） | 471.3 分（lint 先頭失敗 50 run の重い job 全量） | **+約 1.35 分/run**（成功時 lint の中央値） | 成功時が遅くなるため不採用 |
| `arena/*` の WIP ブランチで E2E / benchmark を draft 扱いにする | 対象は 24h で `arena/*` 全体 4,015.8 分（40.5%）、うち失敗 1,506.3 分 | 変化なし | 運用判断。ユーザー承認待ち |

### 実装した変更

- `.github/workflows/web-e2e.yml` の `browser-ui` matrix を `fail-fast: true` にし、Full Game ステップの条件へ `steps.chromium_tests.outcome == 'success'` を追加した。
- `.github/workflows/ci.yml` の split3 で 2 shard になる `test-unit-archive` と `test-integration` の matrix を `fail-fast: true` にした（`test-unit` は split 時は 1 shard なので変更しない）。
- 成功 run のジョブ構成・実行テスト・時間は変えていない。失敗 run でのみ、失敗確定後に残る兄弟 shard と失敗 shard 上の Full Game を打ち切る（同じ run の他の失敗は隠れることがあるが、赤い run の次回再実行で網羅される）。

### 見込み（同一 24h 窓のリプレイ）

- 6h: 3,684.5 → 3,643.2 分（−41.3 分、−1.1%）。24h: 9,917.3 → 9,811.8 分（−105.5 分、−1.1%）。失敗 run 消費は 24h で 2,735.5 → 2,630.0 分（−3.9%）。
- 実測の after はマージ後に失敗 run が再発生してから `python scripts/ci_metrics.py --hours 24` で確認する。
- 残る最大の上乗せは cross-job の 449.6 分/24h（全体の 4.5%）。次に `arena/*` の扱い（40.5%）。
## Full Game の自動化往復削減（2027-01-01）

Full Game（`tests/e2e/full-game.cjs`）のブラウザ自動化は 1 操作ごとに複数の CDP 往復をしていた。`chooseAction` はアクションボードのページ送りとボタン探索を Playwright の locator 呼び出しで行い（`#actions button` の `allTextContents`、件数の `count`、一致するまでの各ボタンの `innerText`、クリック、`#editor` の表示待ち）、`inspectAvailableEditors` はエディタごとにフィールド id を 1 件ずつ `count` し、キャンセルと非表示待ちを別々に往復していた。どちらも DOM 走査とクリックを 1 回の `page.evaluate` にまとめる。`openEditor` は `showModal()`、`#cancel` は `close()` で同期的に状態が変わるため、`#editor` が既に開いていれば表示待ちの往復も省く。クリックは同じ描画ボタンへの実 DOM クリックで、検証内容・アサーション・成果物は変えていない。

計測（full `workflow_dispatch`、4 シナリオ並列。before = main `30bf8268c` の run [53072822933](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53072822933)、after = この変更の run [53073196561](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53073196561)、いずれも全ジョブ success）:

| 指標 | before | after |
| --- | ---: | ---: |
| Full Game ステップ（`node --test`） | 15.7s | **14.8s（−6%）** |
| Full Game テスト本体 | 15.45s（13.49 / 14.58 / 13.90 / 12.97s） | **14.47s（−6.3%）**（12.73 / 13.26 / 13.34 / 12.48s） |
| shard 4 の Playwright ステップ（ランナー速度の参考） | 66s | 98s |

- ログ確認: 4 シナリオの coverage は一致（`uiSubmits` 49/55/71/61、`workerActions` 28、ダイアログ観測・手動操作・最終順位）。after の run は shard 4 の Playwright 壁が 66s → 98s と遅いランナーだったため、この before/after は保守的な比較になる。

一時タイマーを入れた probe run（before = main + timers の run [53073614962](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53073614962)、after = この変更 + timers の run [53073636308](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53073636308)。4 シナリオ合計、呼び出し回数は同一）:

| ヘルパー | before | after |
| --- | ---: | ---: |
| `chooseAction`（301 回） | 21.34s | **2.34s（−89%、1 回 70.9ms → 7.8ms）** |
| `inspectAvailableEditors`（20 回、入れ子の `chooseAction` を含む） | 10.14s | **1.76s（−83%）** |
| `cancelEditor`（49 回 → 95 回） | 1.88s（38ms/回） | 0.73s（7.7ms/回） |
| `attemptManualOperations`（106 回、入れ子を含む） | 25.94s | 16.01s |
| サーバー応答待ち（`playAndObserveResponse` 146 回 + `submitAndRequireSuccess` 86 回） | 20.69s | 21.77s（ほぼ不変） |

- 削減はブラウザ自動化側だけで、サーバー応答待ちは変わらない。probe run のテスト本体は 17.77s → 11.97s だが、両 run のランナー速度が違う（shard 4 の Playwright 壁が 73〜77s と 63〜67s）ため、公式の before/after には上の非 probe の表を使う。

## Rust CI 依存キャッシュのプロファイル別キー分離（2027-01-01、PR #4689）

計測（2027-01-01 02:50〜03:03Z の成功 PR run 5 本）: `test-integration`（`--cargo-profile ci-test`）は `Swatinem/rust-cache` を `Restored from cache key ... full match: true` で復元していたのに、依存 29 クレート（`proc-macro2` `syn` `serde` `serde_json` `thiserror` `rand` ほか）を毎回再コンパイルしていた（最初の `Compiling` から最後の依存まで 16〜23 秒、build 全体 153〜229 秒）。

原因: キー `v0-rust-ci-test-deps-v2-Linux-x64-55590f80-be07a30f` の main エントリは `ci-test-unit` プロファイルで作られた成果物（`target/ci-test-unit`）しか持たず、`ci-test` をビルドする integration ジョブは restore こそ成功するが `target/ci-test/deps` が欠けていて全依存を再ビルドする。rust-cache のキーハッシュは `Cargo.lock` と rustc から作られ `[profile.*]` を含まないため、immutable キーのまま `Cache up-to-date.` で上書きもされない恒久状態だった。同じ `.github/workflows/ci.yml` 内でも `ci-test-unit` 用の `ci-test-fast-deps-v2`、clippy 用の `clippy`、benchmark 用の `release-benchmark-mold-v1` は正常（依存ヒットで workspace のみコンパイル）。

変更: `test` と `test-integration` の `shared-key` を `ci-test-deps-v2` → `ci-test-deps-v3` に更新（ステップ内の `with:` のみ）。キー名にプロファイルを含め、別プロファイルの成果物と衝突しないようにした。

計測（PR #4689）:

| run | 状況 | integration の復元 | コンパイル | 依存のコンパイル窓 | build |
| --- | --- | --- | ---: | ---: | ---: |
| before [53079014951](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53079014951) | full match（v2） | 別プロファイルの中身 | 30（依存29+ws） | 16.1s | 169s |
| before [53074116548](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53074116548) | full match（v2） | 同上 | 30 | 約16s | 153s / 164s |
| after 初回 [53079928927](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53079928927) | miss→新キーを保存 | — | 30 | 22.2s / 23.1s | 193s / 198s |
| after 2 回目 [53080550503](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53080550503) | full match（v3） | ci-test の依存 | **1（workspace のみ）** | **0s** | 151s / 187s |

- 初回は新キー作成のため従来どおり 29 依存をコンパイルする（save は約 39.5 MB、integration shard の 1 本が保存し他方は reserve 競合でスキップ）。同じ PR の再プッシュからは 100% ヒットし、依存コンパイル（16〜23 秒/ジョブ）が消える。ステップ所要は restore 約 2 秒のまま。
- 残課題: main push は `ci-test-unit` プロファイルしかビルドしないため、`ci-test-deps-v3` は main に種が無く、新規 PR の初回プッシュは毎回 miss になる（PR ブランチのキャッシュは他 PR から参照できない）。cross-PR でヒットさせるには main 側で `ci-test` の依存を温めるステップ／ジョブが必要（構造変更のため要承認）。
- 副次観測: リポジトリのキャッシュ使用量は 9.4 GB／上限 10 GB で、うち `clippy-incremental-v1-*` が 19 エントリ 6.4 GB（1 件約 360 MB、run ごとに新キー保存）を占める。LRU 退避で依存キャッシュが押し出されるリスクがある。

## clippy incremental キャッシュの容量上限（2027-01-01、PR #4690）

計測（2027-01-01 03:22Z）: リポジトリの Actions キャッシュは 101 エントリ・10.65 GB（上限 10 GB）で、`clippy-incremental-v1-*` が 21 エントリ 7.60 GB（1 件 345〜362 MB）を占めていた。キーが `github.run_id` / `run_attempt` を含むため clippy を実行する run ごとに 1 件増える（run [53080550503](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53080550503): restore 345 MB → `Finished dev profile in 25.08s` → `Cache saved with key: clippy-incremental-v1-Linux-53080550503-1` 361 MB）。PR 由来のキャッシュは他の PR から参照できないので、この保存は容量を減らさず増やすだけだった。

変更（`lint` ジョブ内のステップのみ、権限・ジョブ構成・テスト範囲は不変）:

- `actions/cache/restore` で `clippy-incremental-v2-<OS>-<ISO週>`（+ `restore-keys: clippy-incremental-v2-<OS>-`）から復元する。
- `actions/cache/save` は `github.ref == 'refs/heads/main'` かつ完全一致ヒットでないときだけ実行し、同じ週キーで保存する。週キーは `date -u +%G-week%V`。
- PR は main スコープのエントリを読むだけ（Actions のキャッシュ検索はカレントブランチで当たらなければ既定ブランチも探す）。週が変われば main の最初の clippy が前週エントリへフォールバックして新しい週キーを保存するので、種は切れない。アクセスの無い古い週は GitHub 側の失効に任せる。

計測:

| run | 状況 | clippy | lint ジョブ wall | キャッシュ |
| --- | --- | ---: | ---: | --- |
| before（初回 push） [53081861174](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53081861174) | 新方式 v2 miss（cold） | 1m 08s | 100s | 保存なし（PR） |
| before（同一 PR 再 push・旧方式） [53080550503](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53080550503) | v1 を前回 run から復元 | 25.08s | 67s | 361 MB 保存 |
| after（main の種作成） [53082308431](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53082308431) | v2 miss → `clippy-incremental-v2-Linux-2026-week53` 保存 | 1m 08s | 100s | 360.9 MB / 1 件 |
| after（main 再実行） [53082678818](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53082678818) | v2 exact hit、保存なし | 33.24s | 68s | 変化なし |
| after（PR 復元） [53083272077](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53083272077) | main の週次エントリを復元（344 MB / 約 5s） | 43.05s | 72s | 保存なし（PR） |

- 速度: 冷たい 68s に対し PR で 43s（−37%）、lint ジョブ wall は 100s → 72s。旧方式の自己復元（25s / 67s）と比べた代償はジョブ wall +5s 程度で、テスト並走の非クリティカルパス。
- 容量: 古い v1 エントリ 20 件（7.24 GB）を削除した後で 82 エントリ・3.60 GB（削除前 101 件・10.65 GB）。clippy 分は 7.60 GB → 0.36 GB で、以降は週 1 件ペース。
- 運用注意: 週次エントリは exact hit で保存しないので、その週の main は同じスナップショットを再利用し続ける（週の後半は種が古くなり cold 側へ寄る）。新規 PR の初回 clippy は main の種に依存し、種が無ければ従来どおり 68s。
- 残る per-run 増加: `rust-ci-unit-archive-v1-*`（25 件 600 MB。同一 run の build→shard 受け渡し専用で次 run には不要）、`web-e2e-server-v1-*`（21 件 230 MB）。`v0-rust-release-benchmark-mold-v1` はブランチ単位で 11 枝 1.91 GB。次に容量を空けるなら unit archive をアーティファクト等の run 内受け渡しに替えるのが効く。

## run 内受け渡しキャッシュの蓄積対策（2027-01-01、PR #4693）

計測（2027-01-01 03:42〜03:56Z）: リポジトリの Actions キャッシュは 82 エントリ・3429 MB で、うち同一 run の受け渡し専用キーが `rust-ci-unit-archive-v1-*` 25 件 572 MB と `web-e2e-server-v1-*` 21 件 219 MB を占めていた。どちらも per-run / per-sha キーで次の run からは参照されないまま残る。PR ワークフローの artifact アップロードは `tests/test_pre_pr_gate.py` が禁止しているため、キャッシュを使い続けたまま残らない形にした。

変更:

- `ci.yml`: `cleanup-unit-archive` ジョブを追加（`needs: [changes, build-unit-archive, test-unit-archive]`、`if: always()`、権限は `actions: write` のみ）。shards 完了後に `DELETE /repos/{owner}/{repo}/actions/caches?key=rust-ci-unit-archive-v1-<os>-<run_id>-<sha>` で受け渡しエントリを消す（`needs` は #4708 で `build-integration-lib`・`test-integration` も追加され、`rust-ci-integration-lib-v2-*` も同じジョブで削除する）。削除できない場合（フォーク PR の読み取り専用トークンなど）はログを残して継続し、CI の判定は変えない。gate の `needs`・ジョブ構成・テスト範囲は不変。
- `web-e2e.yml`: ソースハッシュ付きの既存エントリ `web-e2e-server-src-v1-<os>-<hash>` を run 内受け渡しにも使う。`build-server` は `outputs.server_hash` を公開し、`Share the built server with the E2E shards` ステップ（`web-e2e-server-v1-<os>-<sha>` への `actions/cache` 保存）を削除。`browser-ui` の 4 shard は同じ src キーを `actions/cache/restore` で復元する。

計測:

| 項目 | before | after |
| --- | --- | --- |
| キャッシュ全体 | 82 件・3429 MB | 既存 stale 46 件を削除して 36 件・2638 MB。検証 run 後も 37 件・2648 MB（+1 件はソースハッシュ付き `web-e2e-server-src-v1-Linux-46377663613b3638` 10 MB） |
| unit archive 受け渡し | 1 run ごとに 1 件 22.9 MB が残る | run 後に削除され残らない |
| e2e サーバー受け渡し | 1 run ごとに 1 件 10 MB が残る | per-run エントリを作らず src キー 1 件を共用 |

- 検証 run [53083983987](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53083983987)（PR #4693、head `951715bdb`、split3）: `Delete the shared unit test archive cache` が 3s で成功し、ログに `deleted cache entry rust-ci-unit-archive-v1-Linux-53083983987-93094882c09123862bcf7233d64ebe493962c748`。cleanup は gate と並走で critical path に乗らない。unit shard 復元は従来どおり。
- e2e run [53083983930](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53083983930)（同 PR）: 4 shard すべてが `Cache restored from key: web-e2e-server-src-v1-Linux-46377663613b3638` で復元し、Full Game を含め全ジョブ成功。`web-e2e-server-v1-*` の新規エントリは作られなかった。
- 実行時間: 変更前の比較 run [53081861174](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53081861174)（split3）は run 壁 232s、unit archive ビルド 99s、unit shard 82s / 74s。検証 run は run 壁 239s、unit archive ビルド 103s、unit shard 92s / 91s、cleanup 3s で、差はランナー変動の範囲。e2e の build-server は 68s、shard は 114〜151s で、受け渡し先のキー変更による時間差は見られない。
- 削除の権限: `gh api -X DELETE .../actions/caches?key=<key>` はキー完全一致で消え、既存 stale 46 件の削除でも到達を確認した（46/46 成功）。既存分の一括掃除は今回一度だけ実施している。
- 残る増加: ソースハッシュ付きの `web-e2e-server-src-v1-*` は Rust ソースが変わった PR ごとに 1 件 10 MB 増える（内容アドレスキーで再利用は効く）。必要なら古いハッシュのエントリを同様に間引く余地がある。

## ci-test lib コンパイルの内訳と rustc 並列フロントエンド（2027-01-01）

integration シャードの critical path の大半を占める `lib (ci-test)`（143〜145s）について、rustc の `-Z time-passes` で内訳を取得し、並列フロントエンド `-Z threads=4` を paired 計測した。

内訳（probe run [53085730244](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53085730244)、`passes` variant、rustc 1.100.1、4 vCPU、`ci-test` = opt-level 1 / codegen-units 4 / debug 0、lib 単体の rustc total 93.8s）:

| パス | 時間 | 備考 |
| --- | ---: | --- |
| `finish_ongoing_codegen`（バックエンド合計） | 46.2s | 4 CGU 並列。内訳は `LLVM_passes` 24.5s、`LLVM_thinlto` 36.6s、`codegen_crate` 15.4s（重複計上を含む） |
| `MIR_borrow_checking` | 10.3s | frontend、単一スレッド |
| `type_check_crate` | 7.5s | frontend、単一スレッド |
| `generate_crate_metadata` | 7.2s | frontend、単一スレッド |
| `monomorphization_collector_graph_walk` | 3.1s | |
| `codegen_to_LLVM_IR` | 4.5s | |
| `expand_crate` | 1.7s | |
| `coherence_checking` / `resolve_crate` / lints ほか | 各 0.3〜1.4s | |

- frontend（型検査・借用検査・メタデータ・単相化収集など）は単一スレッドで合計 35〜40s、backend は codegen-units=4 で並列化済み。プロファイル変更（opt-level / codegen-units / incremental / debug）は 2026-12-31 の sweep で測定済みで、残る未測定のレバーは frontend の並列化だった。
- 変更: `test` / `test-unit` / `test-integration` / `build-unit-archive` の 4 ジョブに job env `RUSTC_BOOTSTRAP: "1"` と `RUSTFLAGS: "-Z threads=4"` を追加した（その後 `build-integration-lib` と `warm-ci-test-deps` も同じ env を持つ）。`-Z threads` は experimental な rustc フラグで、stable rustc では `RUSTC_BOOTSTRAP=1` が必要。コード生成設定・テスト範囲・ジョブ構成は変えていない。
- 依存キャッシュ: `RUSTFLAGS` が変わると依存 crate のフィンガープリントも変わるため、`ci-test-deps-v3` → `v4`、`ci-test-fast-deps-v2` → `v3` に更新した（immutable キーのままだと既存ブランチが毎回依存を再ビルドするため）。各ブランチの初回 run で依存（約 29 crate、16〜23s）が 1 度だけ再ビルドされる。

paired 計測（同一ランナーで 2 回ずつ、`cargo rustc --lib --profile ci-test`、run [53086048125](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53086048125)。各値は `RUSTC_BOOTSTRAP` 変更に伴う依存再ビルド約 5.5s を含むため、lib 単体は表の値から 5.5s を引いたもの）:

| ランナー | 順序 | baseline | threads=4 | 差 |
| --- | --- | ---: | ---: | ---: |
| A | threads=4 → baseline | 149.5s | 127.0s | −22.5s |
| B | baseline → threads=4 | 136.3s | 128.8s | −7.5s（threads 側は依存再ビルド 5.5s 込み） |

- 単発（別ランナー、run [53085730244](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53085730244)）では baseline 150.7s、threads=2 145.8s、threads=4 109.1s だったが、ランナー間の速度差が ±30% あるため paired の値（−8〜−23s、概ね −10〜15%）を根拠とする。
- リスク: `-Z threads` は rustc の experimental 機能で、将来の toolchain 更新で仕様が変わる可能性がある。失敗した場合は該当 4 ジョブの env 2 行を外すだけで元に戻る。テスト実行時間・テスト範囲は変わらない（フロントエンドの並列化のみ）。

## E2E duration テーブル再計測（2027-01-01、今日の CI 高速化反映）

- 計測: 最新 main のフル web-e2e dispatch 4 run（[53087711512](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53087711512) main `39ec48cbb`、[53088127729](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53088127729) `90f01e6d8`、[53088411227](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53088411227) / [53088814411](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53088814411) `ca3e175e1`、すべて success、4 shard × 4 worker = 16 worker サンプル/run）のログから `node scripts/update-e2e-durations.cjs --run ...` でファイル別中央値を再生成した。780 ファイル（テーブル上の旧エントリは 777 で、うち 2 件は削除済みファイル）、テスト duration 合計は 1419.6s → **1542.8s**、中央値の既定値は 882ms → **950ms**。
- run ごとの duration 合計は 1619.9 / 1527.4 / 1480.3 / 1530.9s で、旧テーブル（5 run 中央値）の run より全体に 4〜14% 遅い時間帯だった（同一テスト構成のまま）。個別ファイルでは E018 44.9s → 61.0s、B145 56.5s → 42.8s、A016 26.6s → 22.2s など、ランナー速度差と一部テスト変更の影響が混在する。
- shard モデル（`scripts/e2e-schedule.cjs`、4 shard × 4 worker、Full Game 20s を shard 4、既定 worker 4）:
  - 旧テーブル: 最長列 **94.1s**、worker 最大負荷 94.1s、shard 別テスト合計 376.0/376.0/376.0/296.0s（shard 4 の worker 最大 74.0s + Full Game 20s）。
  - 新テーブル: 最長列 **101.7s**、worker 最大負荷 101.7s、shard 別テスト合計 406.3/406.1/406.1/326.1s（shard 4 の worker 最大 81.7s + Full Game 20s）。
  - 各 shard の 4 worker 負荷は 101.4〜101.7s で揃っており（shard 4 は 81.5〜81.7s）、LPT 割り当ての偏りは最遅 ÷ 平均で 1.00。
  - shard 数比較（新テーブル・Full Game 20s）: 3 shard 128.9s、4 shard **101.7s**、5 shard 81.4s。4 shard を維持する。
- Full Game ステップの実測は 17 / 17 / 14 / 17s（4 run、shard 4 の Playwright 後に直列）で、`FULL_GAME_MS` 20,000ms は余裕込みで妥当。shard 4 のテスト壁 81.7s + 20s が他 shard の 101.6s と揃う。
- 注意: 今回の 4 run は同一時間帯に連続実行したためランナー負荷が高めで、絶対値は前回テーブルより大きい。相対的なファイル間比率と、同一テーブル内での worker/shard 分散を表すための更新であり、CI 変更による減速ではない。

## 2027-01-01: split3 の費用対効果の再計測と閾値 9 → 12

当日の改修（unit build-once #4619、integration ターゲットのシャード限定、rustc 並列フロントエンド #4695、ホットパス #4682 #4684 #4686）の後で、`scripts/ci_adaptive_shards.py` の `split` / `split3` 判定を見直した。

計測条件: Rust CI（`ci.yml`）の `pull_request` run 89 件（2026-12-31T22:59Z〜2027-01-01T04:40Z）のうち、unit または integration を実行した 79 件。build_mode は `Detect changed files` ジョブのログ（`plan-build` の reason）とジョブ名（`unit 1/1` か `unit 1/2`・`2/2`）で分類し、各 run の開始→終了時刻とランナー時間は Actions jobs API から集計した。「idle」は `queued == 0` の run。

| モード | 構成 | run 数（成功） | critical path 中央値 | wall 中央値 | test ランナー分 中央値 | 最長 test job 中央値 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `split`（idle） | unit 1 + integration 1 | 14 | 338s | 306s | 8.3 分（unit 3.9 + int 4.3） | 276s |
| `split3` | unit 共有ビルド + unit 2 + integration 2（#4708 以降は integration 共有 lib ビルドを含む） | 24 | 279.5s | 276s | 12.1 分（unit 4.6 + int 7.4） | 244s |

- 差: split3 は test ランナー時間が **+3.8 分/run（+46%）**増え、critical path は **−58.5s（−17%）**、wall は −30s になる。1 run あたり 3.8 ランナー分を払って 1 分弱の短縮であり、費用対効果は以前より悪化した。ベンチマークを実行しなかった成功 run だけでも全 job のランナー時間中央値は split 10.1 分（n=24）→ split3 13.7 分（n=13）で +3.6 分。
- 内訳: 共有ビルド（`build shared unit test archive` 中央値 100.5s）+ unit 2 シャード（88s / 84s）の合計 272.5s は split の unit 1 本（234s）より +38.5s にすぎず、build-once の効果で unit 分割はほぼ無料になっている。一方 integration は 2 シャード合計 446.5s（209.5s + 237s）で、split の 1 本 256s に対して **+190s（+3.2 分）** 増える。両シャードが同じ lib をビルドするためで、テスト実行（49.2s / 47.6s）やシャード間のバランス（1/2 と 2/2 の差は中央値 4s）は問題ではない。critical path の改善は integration 2 シャード化で最長ジョブが 276s → 244s になる分だけで、unit 分割は（integration が最長のため）critical path に寄与していない。
- `queued > 0` の split は中央値 401s、idle split は 338s で、混雑の影響は別枠。split3 の選択率は 79 件中 36 件（46%）で、その自由スロットは 9〜19 にほぼ一様に分布し、9〜11 の run が 9 件（25%）を占めた。
- 決定: split3 の費用対効果が下がったため、閾値を 9 → 12 へ引き上げ、空きスロットが 12 未満（9〜11）のときは `split` を使う。`SPLIT3_MIN_FREE_SLOTS = 12`。split3 の 5 test ジョブで 12 枠のうち 7 枠を残し、閑散時だけ使う（既定の `CI_ALLOW_SPLIT3_BUILD=false` で完全に無効化できる）。観測した 5.7 時間で split3 から split へ移るのは 9 件（約 38 run/日）で、split3 1 run あたり +3.8 分の差から **約 140〜150 ランナー分/日** の削減見込み。代償はその run の critical path +58s 程度。テスト範囲は変えない。
- 閾値は 2026-12-24 に split3 が 3 ランナー構成だった時点で決めた 9 のままで、その後 unit 2 シャード化（4 ランナー）と build-once（5 ランナー）で構成が変わっていた。今回の引き上げは構成の変化と再計測を反映したもの。
- 残るレバー: integration の 2 シャード化をやめれば（unit 分割のみ）test ランナー時間は split 比 +0.6 分に抑えられるが critical path の改善は無くなる（split の最長は integration 256s、unit 2 分割側は最長 188s）。split3 自体の削減を進めるなら、リポジトリ変数 `CI_ALLOW_SPLIT3_BUILD=false` で無効化できる（その場合の見込み削減は約 550〜600 ランナー分/日、6 時間あたりの実測から試算）。

## 失敗 run 早期終了（#4688）と -Z threads（#4695）のマージ後実測（2027-01-01）

マージ直後の窓 2027-01-01T04:07:28Z（#4688）〜07:07Z（約 3.0 時間）を Actions jobs API で集計した。新規 run は追加していない。

- #4688（matrix fail-fast / Full Game 停止）の動作: Rust CI 失敗 7 run・E2E 失敗 6 run のうち兄弟 shard をキャンセルしたのは E2E 2 run（[53087480958](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53087480958) / [53088245394](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53088245394)）と unit 1 run（[53097718067](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53097718067)）。キャンセルは失敗確定から 5〜17 秒後に発生し、仕組みは期待どおり動いた。残りの失敗は 1 shard 構成（split / 1 件選択）か、マージ前の workflow を持つ dispatch（`arena/*` の古いブランチ）で、兄弟が存在しない。マージ後のフル mode 成功 11 run では全 shard と Full Game が従来どおり実行され（Full Game 0.20〜0.28 分・すべて success）、成功時の挙動は変わっていない。
- 実削減は 3.0 時間で約 1.0 ランナー分（E2E 0.65 分 + unit 0.36 分）。E2E の失敗は shard 終盤（失敗 shard 1.93〜1.97 分 / 中央値 2.03 分）で起き、unit も 1.18 / 中央値 1.83 分で、兄弟の残り時間がほぼ無かった。24h 換算 約 8 分/日で、見込み −105.5 分/24h には届いていない。参考としてマージ前の同日 00:00〜04:07Z のフル mode E2E 失敗 9 件では兄弟の残り時間合計が 13.8 分（約 81 分/日換算、1 件あたり平均 1.5 分）で、削減量は失敗時刻に強く依存する。3 時間・3 件の標本では見込みの検証にならない。
- Full Game 停止パス（shard 4 の Playwright 失敗）はこの窓では発生せず未検証。
- #4695（`-Z threads=4`）: PR run の build ステップ中央値（マージ前 02:00〜04:19:56Z vs 後 04:19:56〜07:07Z、計測用ブランチ除外）。`build shared unit test archive` 86s → **69s**（n=21/14、−17s）、unit shard build 84s → **66.5s**（n=8/6、−17.5s）で、paired 計測の −8〜−23s と整合する。integration shard build は 153s → 155s で変化なし。v4 キーは main に種が無く、新規 PR ブランチの初回は依存 29 crate の再ビルド（16〜23s）が上乗せされて lib の短縮を相殺している（#4689 の残課題のとおり）。
- #4689（`ci-test-deps-v3`）: 04:18:32Z の run [53087481028](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53087481028) の integration で `Restored from cache key "...ci-test-deps-v3..." full match: true`、`Compiling` は `agricola-re-ai` のみを確認（意図どおり）。ただし v3 キーは 57 分後の #4695 で v4 へ更新され、プロファイル別キーの設計はそのまま v4 に引き継がれた。

## main push で ci-test 依存キャッシュ（v4）を温める（2027-01-01）

`ci-test-deps-v4` は main に種が無く、新規 PR ブランチの初回 push ごとに依存 29 クレートを再ビルドしていた（#4689 の残課題）。main の 4 時間バケット検証に `warm-ci-test-deps` ジョブを追加し、PR の integration / single テストが復元する v4 キーの種を main 側で作る。

- 計測（2027-01-01T07:12Z 時点の直近 24 時間、Actions API の読み取りのみ、新規 run なし）: `pull_request` の Rust CI run 367 件・head ブランチ 123 本。初回 run に `ci-test` ビルド（integration シャードまたは single の `test`）があったのは 91 本・137 ジョブ（平均 1.51 ジョブ/本）。依存再ビルドは 1 ジョブあたり実測 20.0s（run [53100639344](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53100639344) の `Compiling` 06:28:44→06:29:04、AGRI-184 の 5 run は 16〜23s）。したがって削減見込みは 137 × 約 20s ≒ **約 46 ランナー分/日**（初回 push の critical path も同程度短くなる）。#4708（split3 の lib 共有）がマージされると依存ビルドは run あたり 1 回（共有ライブラリビルダー）になるため、91 × 約 20s ≒ 約 30 ランナー分/日 に縮むが、正味は残る。
- キーは #4740 で `ci-test-deps-v4` から `ci-test-deps-v5` へ更新した。`test` と `warm-ci-test-deps` が同じ mtime（`2020-01-01T00:00:00Z`）で書き込むよう揃え、main の種を PR が full match で復元しても依存を再ビルドしないようにした（mtime がずれると full match なのに全 29 クレートを再ビルドする）。`warm-ci-test-deps` は `workflow_dispatch`（`data_specs_only` 以外）でも同じ条件で実行される。
- コスト: バケット検証は 4 時間あたり最大 1 回（バッチング統合後の実測: 00:16Z / 04:07Z / 04:11Z の 3 回/6.9h ≒ 6〜7 回/日）。定常状態では rust-cache の `cache-hit` が true ならビルドをスキップするので、ジョブは checkout とキャッシュ復元のみの約 10〜15s（約 1〜1.5 ランナー分/日）。`Cargo.lock` や rustc の変更・キャッシュ退避で main に exact エントリが無いときだけビルドする（依存 20s + workspace lib 約 110s + セットアップ ≒ 約 2.5 分、発生は週数回以下）。`cache-on-failure` は既定 false のままにして、途中失敗したキャッシュを種にしない。
- 設計メモ: Cargo は「依存だけ」をビルドする手段を提供しない（`cargo check` は `.rmeta` のみで `cargo build`/nextest の rlib に再利用されない）。そのため初回の種作りは workspace lib のコンパイル（ci-test、約 110s）を含むが、成果物は `cache-workspace-crates: 'false'` で保存対象から外れ、キャッシュ内容は PR の integration が保存するもの（依存のみ、約 40 MB）と同じになる。既存の `test-unit` ジョブに相乗りさせないのは、v3 キャッシュ（`ci-test-fast-deps-v3`）に `target/ci-test` の成果物が混入して main エントリが約 2 倍（80 MB 前後）になり、全 unit シャードの復元を重くするため。独立ジョブにして v4 キーだけを書き換える。キーの材料（`Cargo.lock`・rustc・RUSTFLAGS）は `test-integration` と同じ条件で、両ジョブとも job 環境（`RUSTC_BOOTSTRAP`・`RUSTFLAGS: -Z threads=4`）と `add-job-id-key: 'false'` を揃えている。
- ゲートには含めない（`gate` の `needs` に追加しない）。キャッシュ・ウォームの失敗で `CI required` を赤にしないため。

## web-e2e の成果物アップロード計測と成功時スクリーンショットの停止（2027-01-01）

- 計測: `web-e2e.yml` には成果物アップロードのステップが無い。PR ワークフローは artifact を上げない規約（`tests/test_pre_pr_gate.py` の `test_no_pr_artifact_uploads`）で、Actions API の artifacts は成功 run（[53110803994](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53110803994)）と失敗 run（[53101507206](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53101507206)）のどちらも 0 件、サイズ 0 B・アップロード時間 0 秒だった。成功時に不要な成果物を上げている状態でも、失敗時に上げすぎている状態でもない。失敗時のスクリーンショットとログはランナー内の `artifacts/` に書かれるだけで外には出ない（失敗証跡を残すには規約側の見直しが要る）。
- 一方で、成功時に参照用 PNG を書いて捨てるテストが 3 本あった（フル 1 run あたり 11 枚: `responsive-ui` 3・`bga-tabletop` 6・`contextual-ui` 2）。`tests/e2e/support/screenshots.cjs` を追加し、`CI` 環境では `E2E_SCREENSHOTS=1` を指定したときだけ書くようにした。ローカル実行は従来どおり書き出し、失敗時のキャプチャは無条件のまま。
- 計測（`# e2e-file-durations` の中央値）:

| テストファイル | before（成功 run 40 件、n=29） | after（PR #4720 の run [53113154877](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53113154877)、n=1） | 差 |
| --- | ---: | ---: | ---: |
| `responsive-ui.test.cjs` | 4690 ms | 3624 ms | −1066 ms |
| `bga-tabletop.test.cjs` | 4880 ms | 3910 ms | −970 ms |
| `contextual-ui.test.cjs` | 2793 ms | 2847 ms | +54 ms（ノイズ範囲） |

- after は 1 サンプルずつで run 自体も 3 ファイルのみの選択実行のため絶対値は目安。合計では約 2 秒/フル run の短縮で、主にフルページの PNG 2 枚を書く 2 本に効いた。ランナー時間の削減は小さいが、CI で誰も読まないファイルを作らない状態になった。

## E2E duration テーブルの契約テストと新規 E2E ファイル追加手順（2027-01-01）

- `tests/test_e2e_selection_inventory.py` の `test_every_e2e_test_file_has_a_duration_entry` は、`tests/e2e/*.test.cjs` と `scripts/e2e-durations.json` の対応を fail-closed で検査する（未登録があると `Python unittest discovery` が赤になる）。#4713 / #4714 で追加された 3 本が未登録のまま main に入り赤になったため、#4726 で 950ms（テーブル中央値）を登録して復旧した。
- 新規の E2E テストファイルを追加する PR では、同じ PR の中で次のどちらかを実行してから push する:
  - `node scripts/update-e2e-durations.cjs --fill-missing` を実行し、未登録ファイルをテーブル中央値で登録する（既存の値と `source_runs` は変えず、値が 0 の未計測エントリも中央値に直す）。
  - または `scripts/e2e-durations.json` の `files` に `"tests/e2e/<name>.test.cjs": <ms>` を 1 行足す（未計測なら 950 などの中央値）。
- 実測値は後から `node scripts/update-e2e-durations.cjs --run <id>...` でまとめて中央値に更新すればよい。未登録のまま放置すると実行時は中央値フォールバックで動いてしまうため、実行計画に差は出ないが、テーブルの見た目と実測がずれる。
- 契約テストの失敗メッセージに上記コマンドを表示するので、赤になった場合はメッセージの 1 行コマンドをそのまま実行すれば緑になる。fail-closed は維持し、警告扱いには緩めていない。

## 2027-01-01: split3 integration 2 シャードの lib ビルド共有（AGRI-194）

split3 の integration 2 シャードは同じ `lib (ci-test)` をそれぞれビルドしており、これが split3 の追加費用の大半（AGRI-193 の再計測で 2 シャード合計 +190s）だった。`lib (ci-test)` を 1 ジョブ（`build-integration-lib`）でビルドし、成果物を Actions キャッシュで 2 シャードへ渡す方式を試作して計測し、#4708 で実装した。

計測（2027-01-01）:

| 項目 | before（split3 の通常 PR run 18 シャード / 9 run、03:06–04:48Z） | after（計測 workflow run 53096835354） |
| --- | ---: | ---: |
| lib コンパイル | 中央値 117.7s（75.3–146.6s、build step 155s の 55%） | 共有ビルド 122s（ジョブ 134s） |
| シャードのビルド | build step 中央値 155s（102–199s） | 28s / 44s（lib は fresh、bundle・bins のみ） |
| テスト実行 | 中央値 38.5s（25–57s） | 33s / 48s |
| シャードのジョブ合計 | 中央値 215s（143–275s） | 75s / 110s |
| integration のランナー時間 | 2 シャード計 約 430s | 134 + 75 + 110 = 319s（**−111s、−26%**） |
| critical path（integration 経路） | 215s | 134 + 110 = 244s（**+約 15–30s**） |

- キャッシュ: 成果物は非圧縮 236 MB（`libagricola_re_ai.rlib` 159 MB、build script 出力 78 MB、`.d` 40 KB）で、圧縮後 **57 MB**。保存 1〜2s（約 60 MB/s）、シャード側の復元は各 1〜3s。per-run キー `rust-ci-integration-lib-v2-<os>-<run_id>-<sha>` は `cleanup-unit-archive` が run 終了後に削除する（unit archive と同じ方式）。
- Cargo は workspace クレートのソースを mtime で fingerprint するため、成果物を復元するだけではシャードが lib を再ビルドする（復元 1〜3s で成功しても build 108〜126s、`Dirty ...: the file src/cards/per_card has changed` が理由）。両ジョブのチェックアウト直後に tracked file とディレクトリの mtime を固定値（`touch -d '2020-01-01T00:00:00Z'`）へ揃えることで fresh と判定され、シャードのビルドは 28s / 44s に下がった。
- キャッシュ対象（#4740 で確定）: `target/ci-test/libagricola_re_ai.rlib`・`.d`・`build/agricola-re-ai` に加え、`target/ci-test/deps/libagricola_re_ai-*`・`target/ci-test/deps/agricola_re_ai-*.d`・`target/ci-test/.fingerprint/agricola-re-ai-*` を渡す。fingerprint と dep-info が無いと Cargo は復元した rlib を未ビルドと扱い、シャードが lib を再コンパイルする（2027-01-01 実測で 1 シャード 79〜126s）。キーは v2 に更新し、`cleanup-unit-archive` が unit archive と一緒に削除する。
- #4740 で `test` / `warm-ci-test-deps` / `test-integration` / `build-integration-lib` の `ci-test-deps` キーを v5 に上げ、各ジョブのチェックアウト直後に mtime を固定して共有ビルドとシャードが同じ fingerprint を再現するようにした。
- 残る検討: critical path の増加要因は共有ビルドジョブの直列化（セットアップ + ティアダウン + handoff で約 15〜30s）。runner 分数は 1 run あたり約 2 分減り、split3 の選択率（約 25〜45%）から **約 150〜250 ランナー分/日** の削減見込み。テスト範囲は不変。

## 2027-01-01: 重い E2E ファイルの内訳計測と C151 の probe シード固定（#4738）

- 計測: 各 helper の包含時間を出力する一時プローブを入れた PR #4736 の選択 E2E run [53123797084](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53123797084)（1 シャード 4 worker、e018 / b145 / a016 / c098 の 4 ファイルのみ。1 ランナー 4 vCPU を 4 worker が共有）と、フル 4 shard の run [53087711512](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53087711512)。
- 内訳（選択 run、包含時間のため列は厳密な和にならない）:

| ファイル | 合計 | `/api/load` | `/api/save` | その他（play / decision / preview / state / UI） |
| --- | ---: | ---: | ---: | ---: |
| e018 | 47.5s | 19.3s / 32 回（602ms） | 7.4s / 54 回（137ms） | 20.8s |
| b145 | 47.0s | 19.6s / 34 回（576ms） | 9.2s / 66 回（139ms） | 18.2s |
| a016 | 26.7s | 12.7s / 17 回（747ms） | 6.9s / 38 回（181ms） | 7.1s |
| c098 | 26.9s | 8.9s / 20 回（443ms） | 3.8s / 24 回（158ms） | 14.2s |

- 観察: `/api/load` 443〜747ms・`/api/save` 137〜181ms で、保存テキスト（約 169KB = `card_set` 67KB + `log` 89KB）の再検証とログ再再生が時間の 56〜73% を占める。呼び出し回数は各サブテストの「初期化 → 操作 → 保存/再読込の正準再現チェック」に対応しており、待機・往復・セットアップの余剰はほぼ無い（`/api/state` 26ms、拒否 POST 43ms、UI クリック 20〜60ms、`#actionNav` のページ送りは現行 UI に存在せず 1 回の可視確認だけ）。ページ共有・共有ブラウザは適用済みなので、この 4 ファイルの追加短縮はサーバー側の再生コスト削減が主なレバーになる。
- 改善（`tests/e2e/c151-sowing-director-web.test.cjs`）: C151 の probe は seed 1..120 を順に試し、最初の grant を seed 35 で得るまでに 34 seed・804 ターンを `/api/play` で再生していた（実測 51,962ms がテーブル中央値、53,461ms が run 53087711512）。配布と既定 CPU 評価は決定的なので、seed 35 を最初に試し、grant が得られないときだけ従来の sweep に戻す（`PROBE_SEEDS`）。探索・検証・アサーションは不変。
- 結果: C151 53,461ms → **4,520ms**（フル dispatch run [53125377534](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53125377534)、4 shard すべて success。`::notice::C151 E2E fixture seed=35 grantRound=11 mode=ui-trigger trigger=day_laborer prefixActions=21 probePlays=22 seeds=1` で従来と同一の fixture）。選択 PR run [53124810697](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53124810697) でも 5,771ms。`scripts/e2e-durations.json` の C151 を 51,962 → 4,520 に更新した。
- フル run の全テスト duration 合計は 1,619.9s（before run 53087711512、780 ファイル）→ 1,359.2s（after run 53125377534、786 ファイル）だが、この間に別 PR の改善・6 本の新規ファイル・ランナー速度差が含まれるため、C151 以外をこの変更に帰属させない。

## 2027-01-01: 共通 E2E ヘルパーの往復削減（バッチ 9）

Full Game（[#4687](https://github.com/cueikusuta/agricola-re-ai/pull/4687)）と同じ「DOM 操作を 1 回の `page.evaluate` にまとめる」を、カードテストが共有する共通ヘルパーへ広げた。対象は `tests/e2e/optional-choice-helpers.cjs`、`tests/e2e/support/card-batch1.cjs`、`tests/e2e/support/web-card-batch.cjs`、`tests/e2e/support/verify.cjs`、`tests/e2e/support/verify-batch2.cjs`。

- `openSpace`（action タイルを開く）: これまでは「ボタン矩形の取得（evaluate）→ `page.mouse.click`」の 2 往復、`card-batch1` ではさらに `#editor` 表示待ちの 3 往復だった。押す DOM ボタンの探索・スクロール・実 DOM クリックを 1 回の `page.evaluate` にまとめ、エディタが開いたかは同じ評価の戻り値で確認する（`openEditor` は `showModal()` で同期的に開くため）。
- `playOccupation` / `playMinor` 系（`verify.cjs`・`verify-batch2.cjs`・`card-batch1.cjs`・`web-card-batch.cjs`）: `selectOption` と `#confirm` クリックの 2 往復を、select の値を設定して `#confirm.click()` する 1 回の evaluate にまとめた。`editorPayload()` は select の `value` を読むだけで change イベントに依存しない。`#buyKind`（change リスナーあり）は従来どおり `selectOption`。
- `applyView` / `reload`: `applyView` は `state` と `busy` を evaluate の中で同期的に設定して `render()` するため、直後の `waitForFunction` を削除した。各 `reload` の末尾にあった `waitForFunction` は `page.goto` / `page.reload` の経路だけに残した。
- アサーション・検証内容・保存/再読込の検証・UI 操作は変えていない。

計測: 共有ヘルパーの呼び出し回数と包含時間を出力する一時プローブ（`::notice::E2E_HELPER_METRICS`）を入れた full `workflow_dispatch` 2 回（before = main `dbbff713b` + probe の run [53130187115](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53130187115)、after = この変更 + probe の run [53130684969](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53130684969)。両方とも 4 shard + Full Game success）。値は 16 worker の合計と 1 回あたり。

| ヘルパー（呼び出し数、両 run 同一） | before | after |
| --- | ---: | ---: |
| `client.reload`（3,619） | 113.8s / 31.4ms | **74.4s / 20.5ms（−35%）** |
| `batch2.playOccupation`（1,093） | 151.3s / 138.4ms | **110.3s / 100.9ms（−27%）** |
| `batch2.playMinor`（356） | 52.6s / 147.8ms | **34.7s / 97.5ms（−34%）** |
| `verify.playOccupation`（66） | 8.5s / 128.6ms | **6.0s / 91.3ms（−29%）** |
| `batch1.placeWithUi`（54） | 7.5s / 138.7ms | **5.7s / 104.6ms（−25%）** |
| `choice.applyView`（283） | 11.5s / 40.7ms | **8.1s / 28.5ms（−30%）** |
| `client.openSpace`（1,905） | 38.4s / 20.1ms | 40.7s / 21.3ms（+6%） |
| `client.uiPost`（2,088） | 184.8s / 88.5ms | 164.0s / 78.5ms（−11%） |

- 参考（HTTP 待ちが支配的なヘルパー、after のランナーが遅い）: `client.api`（10,727 回）20.6ms → 25.1ms（+22%）、`batch2.saveReload`（570 回）167.2ms → 180.3ms（+8%）、`choice.openBrowser`（800 回）22.7ms → 36.2ms（+59%）。after の run はネットワーク待ちが 1〜2 割遅いランナーだったため、往復削減の効果は上の差分より大きいとみられる。
- テストファイル duration 合計は before 1,273.2s → after 1,373.7s（両 run とも 786 ファイル、worker 平均 76.0s → 82.3s）。after のランナー速度差（`b145-brushwood-collector` だけで +25.5s）が支配的で、全ファイル合計からは帰属できない。呼び出し回数が全ヘルパーで完全に一致したことは、操作回数・検証内容が変わっていないことの確認になる。

## 2027-01-01: main push 検証の unit を split3 の build-once 経路へ

main push の検証（UTC 4 時間バケットに 1 回）は `cargo test (unit 1/1)` 1 ジョブで 5,055 件の unit テストを実行しており、critical path（changes 20 秒 → unit → `CI required` 5 秒）のほぼ全部がこのジョブだった。split3 の unit build-once 経路（`build-unit-archive` → 2 シャード）を main push にも使うようにした。

計測（2027-01-01 10:00–10:30Z、Actions jobs/steps API）:

| 項目 | main push 検証 10 run（2026-12-31 16:55Z〜2027-01-01 08:13Z） | split3 PR run 12 run（09:00–10:55Z） |
| --- | ---: | ---: |
| ジョブ合計 | 213–378 秒（中央値 268、平均 269） | build-unit-archive 64–91 秒（中央値 76、平均 76） |
| build（nextest --no-run） | 68–115 秒（中央値 86、平均 86） | 同じ build に archive 0.2 秒 + キャッシュ保存 1 秒を含む |
| テスト実行 | 132–245 秒（中央値 153、平均 166）、5,055 件 | 2 シャード合計 155–235 秒（平均 195）、遅い側 80–123 秒（中央値 103、平均 104） |
| critical path（unit 経路） | 269 秒 | 76 + 104 = 180 秒（−89 秒、−33%） |
| runner 時間/検証 | 269 秒 | 76 + 195 + cleanup 4 = 275 秒（+6 秒、+2%） |

- 実装: `changes` に `Plan main push unit shards` ステップを追加し、main push がバケット検証の対象（`rust == true` かつ due）のときだけ `build_mode=split3`・`unit_shards=[1,2]`・`unit_shard_total=2` を出力する。`build-unit-archive`／`cleanup-unit-archive` の main push 除外を外し（`build-unit-archive` には `main_verify_due == 'true'` を追加）、`test-unit` は main push では `build_mode == 'single'`（計画ステップが走らなかったフォールバック）のときだけ実行する。`gate` は main push でも `BUILD_MODE == split3` なら `test-unit-archive` の成功を要求する。
- 見込み: 検証 1 回あたり critical path −約 90 秒（−33%）、runner 時間 +6 秒（+2%、ほぼ中立）。バケットゲートで検証は最大 6 回/日なので日次では wall −5〜9 分・runner 分 +0.5 分程度と小さいが、main push の `CI required` が緑になるまでの待ちと、検証中に届いた push が二重検証される時間窓が約 3 割減る。
- 実動作の確認（merge commit `156ec9138`、最初の due=true な main push run [53245644118](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53245644118)、2027-01-02 04:03Z）: changes 17 秒 → `build shared unit test archive` 76 秒 → `cargo test (unit 1/2)` 92 秒・`(unit 2/2)` 80 秒（並列）→ `CI required` 4 秒、cleanup 6 秒。gate ログは `build_mode=split3`・`test_unit=skipped`・`test_unit_archive=success`・`validation_scope=main-unit-only`。run 作成から gate 完了まで **200 秒**（同じ時刻帯の単一ジョブ run [53111611478](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53111611478) は 281 秒、**−81 秒 / −29%**）。unit 経路の runner 時間は 249 秒 → build 76 + 2 シャード 172 + cleanup 6 = 254 秒（+5 秒、+2%）で見込みどおり。

## 2027-01-01: 補助 E2E ヘルパーの往復削減（バッチ 10）

バッチ 9（共通ヘルパー）に続き、利用ファイルの少ない補助ヘルパーの残ったブラウザ往復を 1 回の `page.evaluate` にまとめた。対象は `tests/e2e/support/a020-double-turn-plow.cjs`・`verify-b-batch.cjs`・`verify-batch12.cjs`（`revealActionButton`）・`verify-batch15.cjs`。検証内容・アサーション・呼び出し回数は不変。

- `a020`: `openCard`（可視確認ループ + タイルクリック + `#buyKind`/`#minor` の選択で最大 6 往復）を 1 回の evaluate に統合。`#minor`・`#buyKind` は change リスナー（A020 の農場ピッカー再構築）があるため `input`/`change` を同じ評価内で発火する。`choose`（拒否ボタン／マス選択と 3 マス目の disabled 確認）、`submit`（`#confirm` クリック + `#editor` の close 待ち）、`preview`（`#actionPreview` クリック）もそれぞれ 1 回の evaluate にまとめた。
- `verify-b-batch`: `buildRoomViaUi`（`#rooms`/`#stables` の fill 2 回 + クリック）、`buyMajorViaUi`（`#buyKind`/`#buy` の selectOption 2 回 + クリック）、`revealActionButton`（count/isVisible/isEnabled/click のループ）を 1 回の evaluate に統合。`verify-batch12` の同名 `revealActionButton` も同じ実装に揃えた。
- `verify-batch15`: `openHarvestEditor` は「収穫の詳細を指定」ボタンの探索・クリック・`#editor[open]` の確認を 1 回の evaluate（ボタンが現れるまでのページ内ポーリング付き）に統合し、`confirmHarvestUi` の `#confirm` クリックも evaluate に置き換えた。

計測: 呼び出し回数と包含時間を出力する一時プローブ（`::notice::E2E_HELPER_METRICS`）を入れた PR #4747 の選択 E2E run（before = プローブのみの run [53133307880](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53133307880)、after = 変更 + プローブの run [53134045154](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53134045154)。どちらも 1 シャード 4 worker・377 ファイル・success）。値は 4 worker の合計と 1 回あたり。

| ヘルパー（呼び出し数、両 run 同一） | before | after |
| --- | ---: | ---: |
| `a020.openCard`（16） | 1,183.4ms / 74.0ms | **216.9ms / 13.6ms（−82%）** |
| `a020.choose`（8） | 570.0ms / 71.2ms | **84.1ms / 10.5ms（−85%）** |
| `a020.preview`（8） | 619.9ms / 77.5ms | **357.6ms / 44.7ms（−42%）** |
| `a020.submit`（22） | 2,744.9ms / 124.8ms | **2,136.5ms / 97.1ms（−22%）** |
| `b.buildRoomViaUi`（2） | 369.2ms / 184.6ms | **148.9ms / 74.5ms（−60%）** |
| `b.buyMajorViaUi`（2） | 321.9ms / 160.9ms | **233.9ms / 117.0ms（−27%）** |
| `b.revealActionButton`（1） | 17.5ms / 17.5ms | **2.9ms / 2.9ms（−83%）** |
| `b15.openHarvestEditor`（20） | 3,778.7ms / 188.9ms | **2,589.4ms / 129.5ms（−31%）** |
| `b15.confirmHarvestUi`（15） | 820.4ms / 54.7ms | **535.5ms / 35.7ms（−35%）** |
| `a020.load`（19、変更なしの対照） | 6,185.2ms / 325.5ms | 6,680.7ms / 351.6ms（+8%） |

- 変更した 9 ヘルパーの合計は 10,425.9ms → 6,305.7ms（−39.5%）。`a020.load` は /api/load のサーバー再検証と UI 反映待ちが支配的で、変更していないのに after が +8% と遅く、ランナー差を含む。
- 呼び出し回数が全ヘルパーで完全に一致したことは、操作回数・検証内容が変わっていないことの確認になる。`submit` の `#editor` close 待ちは同じ evaluate 内で最大 12 秒ポーリングし、閉じなければアサーションで失敗する（従来の waitFor hidden のタイムアウトと同じ判定）。
- 選択 run の e2e 合計 wall は 89.4s → 97.9s（4 worker、`a020-double-turn-plow-almanac` のファイル時間 12.8s → 12.0s）。ランナー差が支配的で、全体への寄与は上のヘルパー差分（4 worker で約 4.1s）で見る。
- 残るレバー: `a020.load`・`confirmHarvestUi` の /api 応答待ちはサーバー側再生コスト。`verify-b-batch`/`verify-batch15` の `reload`・`openSpace` はバッチ 9 で削減済みの共通実装を使う。

## 2027-01-01: `/api/load` の内訳計測と再再生の境界ハッシュ統合（AGRI-216）

- 計測（一時プローブ、選択 E2E run [53140868226](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53140868226) の `a020.load` 19 回、`/api/load` 応答のプローブ endpoint とヘルパー計時）: E2E サーバーは debug ビルド（`opt-level=0`、依存も 0）。36 イベント・171KB の load の例では `parse`（本文 `Value` 化）19ms、`import_save` 358ms、`view` 11ms。`import_save` の支配要因はログ再再生で、状態ハッシュ 1 回が 0.8〜3.0ms、イベント 1 件あたり 2 回（前イベントの `after` と次イベントの `before`）計算されていた。クライアント側は `waitForFunction`・`setInputFiles`・render で 100〜500ms の固定費。
- 単位計測（一時テスト、run [53139036378](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53139036378)。lib は `ci-test-unit` の opt-level 0、依存は opt-level 3）: 36 イベントで deserialize 3.0ms・validate 0.4ms・初期状態 1.5ms・replay 124ms（cold）/ 33ms（warm）・post 0.4ms、応答 JSON 生成 3.5ms・serialize 1.2ms。依存を opt-level 0 にすると replay が数倍遅くなる。
- 判定: 再再生の省略は行わない。`integrity_hash` / `state_hash` は鍵なしハッシュで、改ざん保存は自己整合的に再計算できるため、再再生とイベント前後ハッシュの照合が唯一の「記録済みアクションから到達可能な状態」の証明になっている（`load_value` の改ざん拒否テストが依存）。同一内容の再読込を内容アドレスでキャッシュする案は安全だが、`a020.load` 19 回のうち同一内容の再読込は 3 件（136KB の `normal` フィクスチャ）だけで、削減は全体の 1〜2% にとどまり採用しない。
- 変更（#4750）: `validate_loaded` の再再生ループで境界ハッシュを 1 回だけ計算し、`after` と次イベントの `before` の両方に照合する（`apply_recorded_at` / `apply_recorded` は従来どおり前後を検証する wrapper とし、検証済み境界用の `apply_recorded_at_verified` を追加）。初回イベントの `before` は初期状態ハッシュの計算を再利用する。検査内容・順序・エラーメッセージは不変。
- 見込み: イベント数 × 状態ハッシュ 1 回分（36 イベントで約 65ms、`a020.load` の約 7%）. E2E サーバーを依存最適化プロファイルで build すると再再生全体が 2〜3 倍速くなる見込みだが、workflow の構造変更のため未実施（Captain 承認待ち）。

## 2027-01-01: `/api/harvest` 系のサーバー内フェーズ計測（AGRI-218）

AGRI-214 で残ったレバーとして挙がった `/api/harvest` のサーバー側コストを、一時プローブ（`src/web.rs` の `probe_mark` が `/api/harvest`・`/api/state`・`/api/load` のフェーズ別 ms を stderr に出し、E2E worker が `::notice::HARVEST_PROBE_SUMMARY` に worker 別平均で集計）で計測した。フル E2E 4 shard の run [53148250979](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53148250979)（probe のみ、main `05f6dfbc2`）。値はスイート全体の呼び出し数で重み付けした平均。

| endpoint | 呼び出し数/スイート | サーバー処理 平均 | 内訳（平均） |
| --- | ---: | ---: | --- |
| `/api/harvest` | 2,071 | 9.46ms | clone 0.2ms、feeding preview 1.0ms、breeding preview 0.9ms、適用（`apply_with_plans` / `apply_web_round_boundary` 等）4.0ms、view 3.8ms（harvest preview 0.6ms・spend offer 0.5ms）、JSON 化 1.1ms |
| `/api/state` | 2,002 | 5.13ms | view 3.4ms（feeding 状態では harvest preview の再計算を含む） |
| `/api/load` | 1,233 | 84.6ms（import 再検証の前段）＋ view 3.0ms | AGRI-216 の内訳（replay・ハッシュ検証） |

- `/api/harvest` は 1 回 10ms 未満、スイート合計でも約 20s（テスト実行時間合計 1,480s の約 1.3%）。支配的なのは収穫適用そのもの（4〜5ms）で、削減余地は小さい。
- `view()` は breeding/feeding の pending 中に同じ harvest preview を複数回作っていた（harvest 編集用・`harvest_spend_offer` 用・feeding hints 用）。1 回の projection に共有化する変更を一時的に当てて計測（run [53151784453](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53151784453)）すると、`/api/harvest` の view は 3.8 → 3.4ms（spend offer 0.47 → 0.0ms、harvest preview 0.58 → 0.27ms）に下がったが、スイート全体では約 1〜2s（0.1%）で、run 間のランナー差（harvest の適用フェーズ 4.5 → 5.5ms、呼び出し数 2,071 → 2,127）に埋もれた。複雑な harvest 状態の view を触るリスクに見合わないため実装は採用せず、計測専用 PR [#4753](https://github.com/cueikusuta/agricola-re-ai/pull/4753) はクローズした。
- 次のレバーは引き続き `/api/load`（import 再検証 85ms/回 × 1,233 回 ≈ 104s/スイート、E2E worker の wall の 2〜3 割）。AGRI-216 の判定どおり再再生の省略はできないため、E2E サーバーを依存最適化プロファイルで build する案（構造的ワークフロー変更、Captain 承認待ち）が最も効く。

## 2027-01-01: E2E サーバーの依存クレートのみ最適化ビルド（dev プロファイル A/B 計測）

E2E サーバーは dev プロファイル（ワークスペースも依存も `opt-level=0`）で build していた。ワークスペースを 0 のまま保ち、依存クレートだけ最適化する `[profile.dev.package."*"] opt-level = 2` を A/B 計測した（PR #4761）。

- 計測方法: `/api/load` ハンドラに一時プローブを入れ、`parse`（本文 JSON → `Value`）・`import_save`（保存検証・再再生）・`view` の ms を stderr に出力、E2E worker（`scripts/run-web-e2e-workers.cjs`）が `::notice::LOAD_PROBE_SUMMARY` に worker 別平均で集計した。値はスイート全体の呼び出し数（1,242 回、全 16 worker）で重み付けした平均。プローブは計測後に削除した。
- run: before = [53155677671](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53155677671)（プローブのみ・dev の依存 opt-level 0）、after = [53158070350](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53158070350)（`opt-level=2`・依存キャッシュ cold）／[53160379952](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53160379952)（同・dispatch 1 回目）／[53162600251](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53162600251)（同・dispatch 2 回目、ビルド済みサーバーキャッシュ hit）。いずれもフル E2E 4 shard。

| `/api/load` フェーズ | before（依存 opt-level 0） | after（依存 opt-level 2） |
| --- | ---: | ---: |
| parse | 6.1ms | 3.4〜4.2ms |
| import_save（再再生・ハッシュ検証） | 97.0ms | 48.1〜55.8ms |
| view | 3.5ms | 2.9〜3.3ms |
| **合計** | **106.5ms** | **54.4〜63.1ms（平均 60.1ms、−44%）** |

- 削減の大半は import_save（−41〜−50%）。再生ロジック自体はワークスペース（opt-level 0）のままだが、状態ハッシュ・整合性ハッシュ（`sha2`）と JSON 処理（`serde_json`）が依存側で最適化される分が効いた。AGRI-216 の指摘どおり opt-level 0 のハッシュ計算が import の大きな割合を占めていたことになる。
- スイート全体のテスト時間（shard の `# e2e-file-durations` 合計、16 worker）: before 1,415s、after 1,240s / 1,159s / 1,276s（平均 1,225s）。同日の main 起点フルスイート 6 run は 1,211〜1,460s（平均 1,310s）で、ランナー差が ±10% 程度ある。`/api/load` の削減分（1,242 回 × 約 46ms ≈ 57s）と整合する。shard の E2E ステップは before 477s（4 shard 合計）、after 443s / 382s / 433s。
- build コスト: `Build local web server` は before（依存キャッシュ hit、ワークスペースのみコンパイル）50〜57s、after のキャッシュ cold（30 クレートすべてコンパイル）81s（+約 25〜30s は 1 回だけ）。定常状態は依存キャッシュ hit でワークスペースのみのコンパイルとなり before とほぼ同じと見込まれるが、v2 キャッシュが main にできるまで dispatch では検証できなかった（dispatch 2 回目はビルド済みサーバーキャッシュ hit で `cargo` を実行しなかった）。プロファイル変更で依存のフィンガープリントが変わるため、`Swatinem/rust-cache` の `prefix-key` を `v1-rust` → `v2-rust` に更新した（旧エントリは key が一致してヒットし続け、毎回全依存を再コンパイルする状態になるため）。
- 判定: 採用。`/api/load` が約 45% 速くなり、E2E 1 回あたりスイート全体で約 55〜60s（ランナー差込みで約 4〜7%）短くなる。コストはキャッシュ生成時の依存コンパイル +25〜30s（キャッシュキーごとに 1 回）で、定常状態の build 時間は変わらない見込み。ローカルの `cargo build`（dev）も初回に依存を opt-level 2 でコンパイルするため初回のみ遅くなる。
- 残余の余地: 再生ロジックはワークスペースの opt-level 0 のまま。ワークスペースも `opt-level=1` にする（`ci-test` 相当）と再生が数倍速くなる見込みだが、サーバービルドが 2〜3 分に伸びる（`ci-test` は cgu=4・lib+バンドルで約 110s〜120s）。E2E フルスイート（1 日 1 回程度）より PR の選択 E2E の方が回数が多く、build 増が上回る可能性が高いため今回は見送る。

### 2027-01-02: #4761 マージ後の main 実測と v2-rust キャッシュの seed

`web-e2e.yml` は main への merge push では走らないため、main での計測は `workflow_dispatch` 1 回（run [53173962901](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53173962901)、main `c65f4afe0`、フル 4 shard）で行った。

- v2-rust キャッシュの seed: 成功。この run は main で最初の v2 キー利用で、`Swatinem/rust-cache` が `v2-rust-web-e2e-Linux-x64-55590f80-738bb151`（29.2MB）を 17:35:04Z に保存した。同じ run でソースハッシュ付きのビルド済みサーバー `web-e2e-server-src-v1-Linux-d9fbf3cd5af83cab`（10.4MB）も保存され、直後の PR run（例: [53174259919](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53174259919)）はこのサーバーキャッシュと v2-rust の両方を full match で復元できた。
- build-server: cold（依存もコンパイル）は `Build local web server` 64s・job 85s。定常状態（v2-rust full match）は `Build local web server` 38s（`cargo build` 37.3s、ワークスペースのみ）・job 47s で、before の 50〜57s（job 64〜88s）と比べて悪化はない。追加コストはキャッシュ生成時の 1 回だけ。
- フルスイートのテスト時間（`# e2e-file-durations` 合計、787 ファイル、16 worker）: 1,289s。before のプローブ run 1,415s より −126s、同日 main 起点フルスイート 6 run の平均 1,310s より −21s。after の 3 run は 1,159〜1,276s（平均 1,225s）で、main run はその上端近く。ファイル別 duration の中央値比でランナー速度を補正すると、main run は after 3 run の走者より 8.8% 遅く、補正後は約 1,185s（before は 1,415s / 補正後 約 1,253s、−5%）。生値の差が小さいのはランナー差（同日観測で ±10%）によるもので、削減方向は再現した。
- 判定: キャッシュは main に seed され、定常 build は悪化せず、フルスイート時間は before より短い。以後の PR E2E は main の v2 キャッシュとビルド済みサーバーをそのまま復元できる。

### 2027-01-02: duration テーブル再生成（#4761 後の main 2 run）

- 計測: 最新 main のフル web-e2e dispatch 2 run（[53173962901](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53173962901) main `c65f4afe0`、1,289.0s / 787 ファイル、[53180872780](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53180872780) main `3d6cb80b4`、1,448.3s / 790 ファイル、いずれも success・4 shard）の worker ログから `node scripts/update-e2e-durations.cjs --run 53180872780 --run 53173962901 --fill-missing` でファイル別中央値を再生成。790 ファイル、合計 1,376.3s、中央値 786ms（旧テーブル 790 ファイル・1,504.8s・中央値 950ms）。新規ファイル `c064-corn-schnapps-distillery` は両 run のログに計測値がなかったため中央値で補完した。
- モデル（4 shard × 4 worker、Full Game 20s を shard 4、`scripts/e2e-schedule.cjs`）: 最長列 **99.3s**（shard 3 の worker 列）→ **91.1s**（shard 3 の worker 列、−8.2%）。shard 別テスト合計 396.6/396.6/396.8/316.8s → 364.0/364.2/364.1/284.0s、worker 最大負荷 99.2/99.3/99.3/79.3s → 91.1/91.1/91.1/71.1s、Full Game shard の列は 99.3s → 91.1s（71.1s + Full Game 20s）で最長列と並ぶ。4 shard × 4 worker の構成はそのまま維持する。
- 教訓: 2 run 中央値でも LPT 割り当ては worker 間を 0.2s 以内に揃えられる。run 合計はランナー速度差で ±12%（1,289s / 1,448s）変動するため、テーブル更新の評価は絶対値ではなくモデル上の最長列で行う。

### 2027-01-02: #4761 後の最遅 E2E 10 ファイルとテスト側の次レバー

`scripts/e2e-durations.json`（#4786、main 2 dispatch の中央値）の上位 10 ファイルと、既存の計測からの内訳推定。内訳の「API 応答待ち」は `/api/load`・`/api/save` など HTTP 往復の包含時間（サーバー処理を含む）で、「ブラウザ操作」は DOM クリック・ページ遷移・`evaluate`・待機の時間。

| 順位 | ファイル | 表の値 | API 応答待ち（主に load / save） | ブラウザ操作・その他 | 根拠 |
| ---: | --- | ---: | ---: | ---: | --- |
| 1 | b145-brushwood-collector | 45.8s | 約 27s（load 34 回・save 66 回） | 約 18s | #4736 probe（load −46ms/回で補正） |
| 2 | e018-seed-almanac | 35.8s | 約 20s（load 32 回・save 54 回） | 約 16s | #4736 probe（同上） |
| 3 | c098-cube-cutter | 20.0s | 約 9s（load 20 回・save 24 回） | 約 11s | #4736 probe（同上） |
| 4 | a016-fence-payment | 18.4s | 約 13s（load 17 回・save 38 回） | 約 5s | #4736 probe（同上） |
| 5 | web-view-missing-batch | 15.4s | 約 2s（`/api/new` の deal 探索） | 約 13s のうち **12.4s は B041 の todo テストが応答の来ない `/api/play` を既定 12s 待っているだけ** | run 53180872780 の subtest ログ |
| 6 | d002-dwelling-plan | 14.2s | 約 7s | 約 7s | 7 subtest × (load 1〜2 回 + save 2〜3 回 + UI 操作) のコード読解 |
| 7 | a139-hollow-warden | 12.6s | 約 5.5s | 約 7s | 6 subtest の同型（load 1〜2 回 + save 2〜3 回 + 決済 UI） |
| 8 | draft.test | 12.1s | 約 1〜2s（`/api/draft/*` のみ） | 約 10s（うち `page.goto` 6 回 ≈ 3.6s） | コード読解 + subtest ログ |
| 9 | d032-external-verification | 11.3s | 約 6s（4 ケースで計 ~150 回の play/harvest、save/load 各 2〜3 回） | 約 5s | コード読解 + subtest ログ |
| 10 | save-restore | 11.2s | 約 3s（load 3 回 + save 数回 + サーバー再起動 2 回） | 約 8s（全 14 ラウンドの DOM 操作） | コード読解 |

上位 4 ファイルは #4761 で `/api/load` のサーバー処理が −44%（約 46ms/回）になった後も、残りの時間の大半は「1 subtest = 1 回の初期化 load + 操作 + 保存/再読込の正準検証」という構造そのもの（保存・再読込の検証は省略できない）で、テスト側の余剰は少ない。一方、5 位以降はテスト側の余剰が目立つ。

テスト側の次レバー（候補）:

1. **B041 の todo 待機を打ち切る（実装済み）**: `web-view-missing-batch` の B041 は既知の todo 不具合（Web が `/api/play` を送らない）を 12 秒待って失敗する。応答待ちのタイムアウトだけを 2 秒に短縮し、失敗理由・アサーションは不変。選択 E2E run [53215415381](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53215415381) で B041 12,441ms → 2,155ms、ファイル 15,407ms → 6,578ms（`scripts/e2e-durations.json` も更新）。
2. **draft.test のページ再利用と DOM 往復のバッチ化**: 6 シナリオが毎回 `page.goto`（合計約 3.6s）しており、`#draftReset` と 1 回の `goto` に置き換えられる。あわせて `playToCompletion` のピック操作（1 ラウンド 5〜7 往復）を 1 回の `evaluate` にまとめると（バッチ 9 と同型）、2〜4 秒の削減見込み。
3. **save-restore の `chooseAction` バッチ化**: 14 ラウンドを DOM 経由で再生する `chooseAction` はページ送りと `allTextContents` で 1 手あたり数往復しており、1 回の `evaluate` にまとめると（バッチ 9 の `openSpace` と同型）ブラウザ操作 8 秒のうち 3 割前後の削減見込み。検証内容は不変。


### 2027-01-02: draft / save-restore のページ再利用と DOM 往復削減

- 変更（`tests/e2e` のみ、アサーション・検証内容は不変）:
  - `tests/e2e/draft.test.cjs`: 6 シナリオが毎回行っていた `page.goto` を 1 回にまとめ、シナリオ間は `#draftReset` で解除する。`startDraft` のフォーム設定、各ラウンドのカード選択と確定、10-7 の 7 枚選択をそれぞれ 1 回の `evaluate` に集約（操作は実際のボタンの `click()`、`/api/*` の直接呼び出しは従来どおりなし）。
  - `tests/e2e/save-restore.test.cjs`: `chooseAction` の `#actionNav` ページ送り（現行 UI では `#actionNav` にボタンが入らない）とボタンごとの `innerText` ループを 1 回の `evaluate` に集約。`submit`・`plow`・`fingerprint`・`newGame` も 1 回の `evaluate` にまとめた。
- 計測（before: main フル dispatch 2 run [53180872780](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53180872780) / [53173962901](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53173962901) の同ファイル、after: PR #4794 の選択 E2E 2 run [53219521171](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53219521171) / [53220214159](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53220214159) の 1/1 shard。すべて success）:

| ファイル | before run 53180872780 | before run 53173962901 | 表の中央値 | after run 53219521171 | after run 53220214159 | 削減（中央値比） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| draft.test.cjs | 13.5s | 10.7s | 12.1s | **2.4s** | **3.5s** | −71〜80% |
| save-restore.test.cjs | 11.3s | 11.1s | 11.2s | **3.4s** | **5.1s** | −54〜70% |

- `scripts/e2e-durations.json` の同 2 ファイルは after 2 run の平均（2,943 / 4,258ms）に更新した。
- 判定: 採用。全件実行換算では約 −16s（12.1+11.2 → 2.9+4.3）、選択 E2E でも同 2 ファイルが対象になった PR では同程度短くなる。

### 2027-01-02: d002 / a139 の DOM 往復を 1 回の in-page 操作に集約（バッチ 11）

`reports/AGRI-224` の上位 6〜7 位（`d002-dwelling-plan` 14.2s、`a139-hollow-warden` 12.6s）のテスト側の余剰を削減した。内訳推定では両ファイルとも API 応答待ち（load/save の正準検証）約 7s / 約 5.5s、ブラウザ操作 約 7s で、後者を対象にした。検証内容・アサーション・`/api/*` の呼び出し回数は不変。

- 変更（`tests/e2e` のみ、PR #4797）:
  - `tests/e2e/d002-dwelling-plan.test.cjs`: `#confirm` クリック + `#editor` 待機、アクションタイル + `#minor`（/ `#buyKind`）選択、`#dwellingPlanDecision` + `#dwellingPlanChoice` + `#confirm`、`#cancelDwellingPlan`、`#dwellingPlanDecision` + `#cancel`、A149 の 2 ボタン、`#saveGame`/`#quickSave` の有効確認、収穫ボタンを、それぞれ実 DOM クリック/選択を行う 1 回の `page.waitForFunction` / `page.evaluate` に集約。効果順未対応のヒント待ちは同じ `waitForFunction` が文字列を返すようにし、`textContent` の往復を削除。
  - `tests/e2e/a139-hollow-warden.test.cjs`: `confirm`、`begin`（タイル + `#occupation` 選択）、`choose`（`#fireplaceDecision` + `#fireplaceChoice` のラベル確認 + 選択）、`#cancelFireplace`、収穫ボタンを同様に集約。`#actionNav` のページ送りループ（現行 UI ではボタンが入らない）を削除。
  - 再描画直後に押すボタンは in-page ポーリングで存在を待ってから押す（従来の locator 自動待機と同じ意味論）。Playwright の actionability 待ち（安定性確認・スクロール等）を経ない実 DOM クリックになる。
- 計測（before: `scripts/e2e-durations.json` の中央値、after: PR #4797 の選択 E2E [53221953520](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53221953520) の 2 attempt。1/1 shard・この 2 ファイルのみ、すべて success）:

| ファイル | before（表の中央値） | after attempt 1 | after attempt 2 | 削減（中央値比） |
| --- | ---: | ---: | ---: | ---: |
| d002-dwelling-plan.test.cjs | 14.2s | **5.7s** | **7.8s** | −45〜60% |
| a139-hollow-warden.test.cjs | 12.6s | **5.6s** | **7.8s** | −38〜55% |

- `scripts/e2e-durations.json` の同 2 ファイルは after 2 run の平均（6,759 / 6,695ms）に更新した。
- 判定: 採用。全件実行換算では約 −14s。d032-external-verification（11.3s、上位 8 位）は 4 ケースで計約 150 回の `/api/play`・`/api/harvest` を送る API 駆動が本体で、テスト側の DOM 往復は load/save と数回の UI 操作に限られるため今回は対象外とした。

### 2027-01-02: 1/1 経路の兄弟キャンセルと rustfmt autofix の整形専用経路

計測窓 2027-01-01T21:00Z〜2027-01-02T03:56Z（約 7 時間）の Rust CI 219 run（PR 135 / workflow_dispatch 52 / push 32、run ごとに Actions jobs API を取得）。

1. **1/1（`split`）経路の兄弟キャンセル**: 従来は `test-unit`（unit 1/1）と `test-integration`（integration 1/1）が独立ジョブで、片方が失敗しても他方が完走していた。`split` run 98 件（成功 56 / 失敗 29 / キャンセル 13）のうち 24 件でこの空走が発生し、合計 **43.72 runner 分**（unit 失敗 → integration 継続 43.25 分、逆向き 0.47 分）。例: run [53218967687](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53218967687) は unit が 23:54:26 に失敗、integration は 23:58:35 まで 4.13 分継続。run [53202009635](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53202009635) は unit 失敗の 5 秒後に integration が開始し 3.43 分完走。7 時間あたり約 **150 runner 分/日** 相当。
   - 変更: `split` の 2 suite を 1 ジョブ `test-suite` の matrix `suite: [unit, integration]`（`fail-fast: true`）にまとめた。チェック名は従来と同じ `cargo test (unit 1/1)` / `cargo test (integration 1/1)`。成功時は 2 suite が並列のままなので待ち時間は変わらない。`test-unit` は main push の single フォールバック専用、`test-integration` は `split3` 専用に条件を絞り、`CI required` は `split` で `test-suite` 成功・他テストジョブ skipped を要求する。
   - after 見込み: 兄弟は失敗から数秒でキャンセルされるため空走はほぼ 0（43.72 分 → キャンセル伝播の遅延 24 件 × 5〜10 秒 ≒ 2〜4 分 / 7h）。マージ後の実測で確認する。

2. **rustfmt autofix の整形専用経路**: 実行 30 件 / **67.23 runner 分**（`resolve` 1.6 分 + `rustfmt autofix` 65.6 分、平均 2.24 分/件）。内訳は `changes` の整形ゲート失敗が 22 件 / 46.65 分（うち bot commit を push 17 件、新しい push で run ごとキャンセル 4 件、push 失敗 1 件）、整形ゲート成功（clippy 失敗）3 件 / 7.07 分、整形チェック未実行 5 件 / 13.51 分。
   - 変更: autofix ジョブの先頭で `cargo fmt --all -- --check` だけを実行して失敗種別を判定し、整形のみの失敗では clippy キャッシュ復元と `cargo clippy --fix` を実行せず `cargo fmt --all` だけで終える。clippy 失敗時は従来どおり clippy --fix を実行する。整形の陰に隠れた clippy 警告は、push が起動する CI run の clippy で検出され、そこから再度 autofix（kind=clippy）へ入る。
   - after 見込み: 整形のみ 22 件 × 約 1.8 分（`Apply` ステップの実測 1.6〜2.3 分 + キャッシュ復元 5 秒、置き換え後は checkout + fmt で約 20〜25 秒）≒ **約 40 分/7h（約 135 分/日）** 減。

3. 今回対象外で残る空走: `split3` の suite 間（unit シャード失敗後に integration シャードが完走、6 件 / 15.17 分/7h）と、テスト失敗後も継続する benchmark（11 件 / 8.33 分/7h）。前者は suite ごとに `needs` が異なるため matrix 化には追加の設計が要る。

**マージ後の実測**（#4838 マージ commit d97618cd61 以降、2027-01-02T05:49:45Z〜08:57Z・約 3.1 時間、Rust CI 74 run: 成功 43 / 失敗 13 / キャンセル 14 / 実行中 4）:

- `split` の失敗 run 5 件（[53274538644](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53274538644)・[53274300560](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53274300560)・[53274070545](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53274070545)・[53273220621](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53273220621)・[53273215268](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53273215268)）で、unit 1/1 の失敗から integration 1/1 のキャンセルまで **8〜17 秒（中央値 16 秒 ≒ 0.27 分/件）**。変更前の同一条件（22 件）は中央値 2.05 分（0.22〜4.13 分、合計 43.25 分）。
- autofix の fmt-only 経路 6 件（成功 4 件: 22・25・27・29 秒、新しい push でキャンセル 2 件: 27・44 秒）。`Detect lint failure kind` 5〜11 秒、`Apply rustfmt or clippy fixes` 3〜5 秒、`Restore Cargo cache for clippy fixes` は skipped。変更前の fmt-only 22 件は 1.83〜3.63 分（合計 46.65 分、平均 2.12 分/件）。
- clippy 失敗時（[53273914007](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53273914007)）は従来どおり clippy キャッシュ復元と clippy --fix が実行された。
- 成功した `split` run 12 件は従来どおり unit 1/1 と integration 1/1 が同時刻に開始し並列で完走（待ち時間の増加なし）。
### 2027-01-02: b145 / e018 の DOM 往復を in-page 操作に集約（バッチ 12）

`scripts/e2e-durations.json` 上位 2 ファイル（`b145-brushwood-collector` 45.8s、`e018-seed-almanac` 35.8s）のテスト側の余剰を削減した。内訳推定（バッチ 11 の記録）では b145 は load 34 回 + save 66 回で約 27s / ブラウザ操作 約 18s、e018 は load 32 回 + save 54 回で約 20s / ブラウザ操作 約 16s で、後者を対象にした。検証内容・アサーション・`/api/*` の呼び出し回数は不変。

- 変更（`tests/e2e` のみ、PR #4835）:
  - `tests/e2e/b145-brushwood-collector.test.cjs`: `confirm`（`#confirm` in-page クリック + `#editor.open` 待ち）、`openWork`（ページ送りを含む 1 回の `waitForFunction`）、`openDwellingPlanPlay`、`#rooms` 入力、部屋・改築・美術家・住居計画の支払い選択と価格確認（オプション確認と選択を 1 回の `waitForFunction` に集約）、`#cancelDwellingPlan` / `#dwellingPlanDecision` / `#actionPreview` / `[data-site]` / 収穫ボタン / `#saveGame` の disabled 確認を in-page 操作に変更。
  - `tests/e2e/e018-seed-almanac.test.cjs`: `confirm`、`openMinor`（タイル選択 + `#minor` 選択を 1 回の `waitForFunction` に集約）、`previewWithoutCommit`、`answerCube`、`choose`（`#paidPlowDecision` + `#paidPlowCell`）、`openAndConfirmHarvest`、`cancel`、D002/D003 の選択、`#saveGame`/`#quickSave` の disabled 確認を同様に変更。不正な確定でエディタが閉じない確認は `#confirm` の in-page クリック後の `#editor.open` を返す形にし、Escape の代わりに `#editor.close()` を使う（アプリに dialog の cancel ハンドラがないことを確認済み）。
  - `selectOption` 相当は `select.value` 設定と `change` イベント送出で再現し、`#minor`・`#rooms`・支払い選択の UI 再描画リスナーを従来どおり動かす。`waitForFunction` には複数引数を渡さず 1 つのオブジェクト引数にまとめる。
- 計測（before: `scripts/e2e-durations.json` の中央値、after: PR #4835 の選択 E2E [53242910082](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53242910082)。1/1 shard・この 2 ファイルのみ、すべて success）:

| ファイル | before（表の中央値） | after | 削減（中央値比） |
| --- | ---: | ---: | ---: |
| b145-brushwood-collector.test.cjs | 45.8s | **17.0s** | −63% |
| e018-seed-almanac.test.cjs | 35.8s | **17.3s** | −52% |

- e018 は前 attempt ([53241930561](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53241930561)) でも成功しており 21.0s（b145 側のテストコードの不具合で run 全体は失敗）。
- `scripts/e2e-durations.json` の同 2 ファイルは after の実測値（16,983 / 17,309ms）に更新した。
- 判定: 採用。全件実行換算では約 −47s（45.8+35.8 → 17.0+17.3）。上位 3 位の c098-cube-cutter（20.0s）も 11s がブラウザ操作で、同じ手法の余地がある。

### 2027-01-02: c098 / a016 の DOM 往復を in-page 操作に集約（バッチ 13）

`scripts/e2e-durations.json` 上位のうち、ブラウザ操作の割合が大きい c098-cube-cutter（20.0s、うちブラウザ操作 約 11s）と a016-fence-payment（18.4s、うち約 5s）のテスト側 DOM 往復を、バッチ 11/12 と同じ in-page 集約で削減した。検証内容・アサーション・`/api/*` の呼び出し回数は不変。

- 変更（`tests/e2e` のみ、PR #4840）:
  - `tests/e2e/c098-cube-cutter.test.cjs`: `click` / `submit` を in-page の `click()` + `#editor.open` 待ちに変更し、`#editor` の表示待ちと Response 後の待機を統合。`openWork`（`#actionNav` 送り・タイル選択・`#minor` 選択）と `step`（収穫ボタン・`#birth_sheep` 選択・`#confirm`）をそれぞれ 1 回の `waitForFunction` に集約。A149 の「塗装美術家：部屋を建てる」ボタン、`#artistTender`、`[data-site="1"]`、D002/D003 の `#dwellingPlanDecision` / `#dwellingPlanChoice` / `#furrowsDecision` / `#furrowsPlant`、`#quickSave` の disabled 確認も in-page 操作に変更。
  - `tests/e2e/a016-fence-payment.test.cjs`: `open`（アクションタイル + `#pastures` 入力）、`preview`（`#actionPreview`）、`commit`（`#confirm` + `#editor.open` 待ち）、`#cancel`、`#fenceTender` / `#renovationTender` の選択、`#fenceAnimals` / `#pastures` の入力、`#fenceTender` の有無・`#actionPreviewStatus`・`#editorHint` の確認を in-page に変更。各 subtest 冒頭の `#editor` の Escape は `editor.close()`（アプリに dialog の cancel ハンドラなし）に置き換え。`#editorHint` の失敗メッセージは文字列一致を in-page でポーリングする。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success）:

| ファイル | before（[53247606091](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53247606091)、一時コメント追加のみの HEAD） | after（[53248679541](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53248679541)） | 削減 | 表の中央値（before） |
| --- | ---: | ---: | ---: | ---: |
| c098-cube-cutter.test.cjs | 14.5s | **9.2s** | −36% | 20.0s |
| a016-fence-payment.test.cjs | 12.5s | **8.6s** | −31% | 18.4s |

- before は同じ 2 ファイル構成の選択 E2E で測り直した（フル dispatch の中央値は runner 差を含むため）。全件実行換算では表の中央値比で約 −20.6s（20.0+18.4 → 9.2+8.6）。
- `scripts/e2e-durations.json` の同 2 ファイルは after の実測値（9,218 / 8,636ms）に更新した。
- 判定: 採用。上位 4 ファイルのうち残るのは e018 / b145（バッチ 12 済み）と d032（API 駆動）で、次点は a017-reclamation-plow（11.1s）と draft 系。

### 2027-01-02: split3 の suite 間 fail-fast とテスト失敗後の benchmark 直列化（AGRI-237）

計測窓 2027-01-01T21:34Z〜2027-01-02T05:34Z（8 時間、`ci.yml` 252 run のうち split3 57 run、run ごとに Actions jobs API を取得してジョブの開始・終了時刻から算出）。

1. **split3 の suite 間空走**: unit シャードと integration シャードが別々の matrix ジョブだったため、`fail-fast` は同じ suite の兄弟シャードしかキャンセルせず、unit シャードが失敗した後も integration シャードが完走していた。split3 の 12 件（のべ 14 シャード）で **14.6 runner 分 / 8h（約 44 分/日）**。内訳はすべて unit 失敗 → integration 継続で、1 シャードあたり平均 1.2 分。最大例は run [53243301161](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53243301161)（unit シャード失敗後、integration 1/2 が 1.78 分・2/2 が 1.67 分継続）。
   - 変更: `split3` の 4 シャードを 1 ジョブ `test-shards` の matrix（`include: ${{ fromJson(needs.changes.outputs.suite_matrix) }}`、`fail-fast: true`）にまとめた。`suite_matrix` は `plan-build`（`split3` のとき unit 1/2・2/2 + integration 1/2・2/2、それ以外は `[]`）と main push の `main_unit_plan`（unit 2 件のみ）が `changes` の出力に書く。チェック名は従来どおり `cargo test (unit 1/2)` / `cargo test (integration 1/2)`。各エントリは自分の suite の受け渡し（unit は `ci-archive/unit.tar.zst`、integration は共有 `ci-test` ライブラリ）だけを復元する。`test-unit-archive` と `test-integration` は削除した（`split` は `test-suite`、`split3` は `test-shards`、`single` は `test`、main push の unit は `test-shards` または `test-unit`）。
   - 制約: ジョブレベルの `if` では `matrix` コンテキストを参照できないため、共有ビルド（`build-unit-archive`／`build-integration-lib`）のどちらかが失敗した場合は全シャードを skip する（main push では `build-integration-lib` が skipped なので unit のみ）。以前は unit のビルドが失敗しても integration シャードは走っていたので、その場合の情報は減る（run は赤のまま）。
   - after 見込み: 兄弟は失敗から数秒〜十数秒でキャンセルされるため空走はほぼ 0（14.6 分 → キャンセル伝播 12 件 × 10 秒 ≒ 2 分 / 8h）。緑 run の critical path 増は、unit シャードが共有 `ci-test` ライブラリのビルド完了を待つ分だけで、緑の split3 33 run に対する試算で中央値 0 秒・最大 46 秒（integration が critical path の run が大多数）。

2. **テスト失敗後も継続する benchmark**: `benchmark` は `needs: [changes, lint]` でテストと並列に走っていたため、テストが失敗した run でも完走していた。15 件 / **11.7 runner 分 / 8h（約 35 分/日）**。benchmark 自体の長さは中央値 2.95 分（最大 3.63 分）。
   - 変更: `benchmark` の `needs` にテスト系ジョブ（`test` / `test-unit` / `test-suite` / `test-shards`）を追加し、すべてが `success` か `skipped` のときだけ実行する。テストが失敗した run では benchmark が起動しない。
   - after 見込み: 空走は 0（11.7 分 → 約 0 分 / 8h）。代わりに benchmark を要求する run（`perf` ラベル PR、4 時間バケットの main push 検証、手動 dispatch）は benchmark の開始がテスト完了後になり、critical path が約 3 分延びる。PR の必須チェック（`CI required`）を待たせるのは `perf` ラベル PR だけで、main push と dispatch は待ち時間に影響しない。
   - 実動作の確認: 使い捨てブランチで `split3` を強制した dispatch 2 件。
     - 正常系 run [53255373851](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53255373851): `build shared unit test archive` 05:40:14→05:41:29、`build shared ci-test library` 05:40:14→05:42:24、`cargo test (unit 1/2)` 05:42:27→05:43:47、`(unit 2/2)` 05:42:26→05:44:01、`(integration 1/2)` 05:42:27→05:46:40、`(integration 2/2)` 05:42:27→05:45:48（4 シャードが 1 ジョブの matrix として並列 success）。benchmark は最後のテスト完了（05:46:40）直後の 05:46:42 に開始し success、`CI required` success。
     - 失敗系 run [53256606940](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53256606940)（unit テストを 1 件失敗させた）: `cargo test (unit 2/2)` が 05:55:29 に失敗 → `(integration 1/2)` 05:55:31、`(integration 2/2)` と `(unit 1/2)` 05:55:45 に cancelled（伝播 2〜16 秒）。benchmark は skipped、`CI required` は failure。

#### #4843 マージ後の実測（2027-01-02T06:48Z〜14:51Z、8.05h、`ci.yml` 254 run / split3 88 run）

- suite 間 fail-fast は split3 の失敗 run 15 件すべてで動作し、失敗シャード以外の兄弟シャードが cancelled（キャンセル伝播 2〜20 秒）。suite 間の残余空走は 9.30 runner 分 / 8h（失敗 run あたり 0.62 分、before 1.56 分）。テスト失敗後に benchmark が完走した残余は 3 件 / 0.95 分 / 8h（before 16 件 / 12.43 分）で、テスト失敗時に benchmark が skipped になった run は 24 件。
- **回帰と修正**: `test-shards` の `RUSTC_BOOTSTRAP`／`RUSTFLAGS` をステップレベルに移したため、`Swatinem/rust-cache` のキャッシュキーが変わり integration シャードが依存キャッシュを引けなくなった（`No cache found.`、build ステップ 31 秒 → 127 秒）。緑 split3 run の changes→gate 中央値が 286 → 368 秒に伸びた主因。ジョブレベルの `env` に戻して修正（契約テストでジョブレベルにあることを検査）。

### 2027-01-02: a017 / draft-verified の DOM 往復を in-page 操作に集約（バッチ 14）

バッチ 13 の次点だった `a017-reclamation-plow`（表の中央値 11.1s）と `draft-verified`（10.8s）のテスト側 DOM 往復を、バッチ 11〜13 と同じ in-page 集約で削減した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- 変更（`tests/e2e` のみ、PR #4841）:
  - `tests/e2e/a017-reclamation-plow.test.cjs`: `sheep`（`#actionNav` のページ送り → 羊市場タイル → `#pet` チェック / `#discard` 入力 → `#confirm`）を 1 回の `waitForFunction` に集約し、`submit` / `settle` で `#confirm` in-page クリックと `#editor.open` 待ちを統合。`answer` は `#paidPlowDecision` の in-page クリック + `#paidPlowCell` の選択を 1 回の `waitForFunction` にまとめ、`#cancelPaidPlow`、収穫ボタン（`#actions button`）、`#saveGame` / `#quickSave` の disabled 確認も in-page に変更。
  - `tests/e2e/draft-verified.test.cjs`: `startDraft` の 8 入力（`#draftMode` / `#draftPlayers` / `#draftSeed` / `#draftDirOcc` / `#draftDirMinor` / `#draftOccFirst` / `#draftPool` / `#draftAi`）と `#draftNew` クリックを 1 回の `waitForFunction` にまとめ、`takeOneRound` は `state.draft` の読み取り・候補ボタンのクリック・`#draftConfirm` クリックを 1 回の `evaluate` に集約（`finishDraft` の完了確認も同じ呼び出しに統合）。履歴の展開と読み取り、`#draftStartGame`、タブ切替、`#draftStatus` / `#turn` / `#hand` の読み取り、盤面アクション（`takeSimpleAction`）も in-page に変更。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメント追加のみの HEAD）:

| ファイル | before（[53251380195](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53251380195)） | after 1（[53253892032](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53253892032)） | after 2（[53254872720](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53254872720)） | 表の中央値（before） |
| --- | ---: | ---: | ---: | ---: |
| a017-reclamation-plow.test.cjs | 5.1s | **4.1s** | 5.8s | 11.1s |
| draft-verified.test.cjs | 6.3s | **3.9s** | 5.3s | 10.8s |

- ファイル合計はブラウザ起動を含む最初の subtest のばらつきが大きく、2 回の平均では a017 −2%（5.06 → 4.97s）、draft-verified −27%（6.32 → 4.58s）。最初の subtest を除いた残り subtest の合計は a017 2.95s → 1.52s / 2.15s、draft-verified 3.16s → 1.22s / 1.88s と、いずれも明確に短縮された（a017 の最初の subtest は 2.05s → 2.54s / 3.59s と増えており、冷機のブラウザ起動とサーバー準備の揺れと判断した）。
- after 1 は main が進んで選択が 4 ファイルに増えた run（[53252617611](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53252617611)）を避け、main を取り込んで 2 ファイル構成に戻してから測った。
- `scripts/e2e-durations.json` の同 2 ファイルは after 2 回の平均（4,968 / 4,580ms）に更新した。
- 判定: 採用。draft 系の残り（draft.test 2.9s / draft-resume 6.3s）は同じ手法の余地があり、表の上位は d099-final-harvest（10.4s）、c020-mole-plow（10.1s）、c112-thresher-web-verification（10.1s）。

### 2027-01-02: c020 / d099 の DOM 往復を in-page 操作に集約（バッチ 15）

バッチ 14 の次レバーだった `c020-mole-plow`（表の中央値 10.1s）と `d099-final-harvest`（10.4s）のテスト側 DOM 往復を、バッチ 11〜14 と同じ in-page 集約で削減した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- 変更（`tests/e2e` のみ、PR #4847）:
  - `tests/e2e/c020-mole-plow.test.cjs`: `work`（盤面タイル選択 → `#cell` / `#plow` 入力 → `#confirm`）を 1 回の `waitForFunction` に集約し、`submit` / `settle` で `#confirm` の in-page クリックと `#editor.open` 待ちを統合。`#cancelPaidPlow` / `#paidPlowDecision` のクリック、`#paidPlowCell` の選択、収穫ボタン（`#actions button`）、`#saveGame` / `#quickSave` の disabled 確認も in-page に変更。
  - `tests/e2e/d099-final-harvest.test.cjs`: 収穫詳細ボタン（`#actions button`）のクリックと `#confirm` の確定を `harvestStep` として 1 回の `waitForFunction` にまとめ、human_last の盤面タイル選択と確定を `playTile` に集約。最終収穫ボーナスの回答（`#finalHarvestBonus`）も in-page クリックに変更。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメント追加のみの HEAD）:

| ファイル | before（[53259828174](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53259828174)） | after 1（[53260028970](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53260028970)） | after 2（[53260587831](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53260587831)） | after 3（[53260727578](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53260727578)） | 表の中央値（before） |
| --- | ---: | ---: | ---: | ---: | ---: |
| c020-mole-plow.test.cjs | 10.0s | **4.8s** | 7.7s | **5.9s** | 10.1s |
| d099-final-harvest.test.cjs | 9.5s | **5.2s** | 8.3s | **6.3s** | 10.4s |

- after 3 回の平均では c020 10.01 → 6.15s（−39%）、d099 9.54 → 6.61s（−31%）。after の振れ（4.8 / 7.7 / 5.9s）は before 間の差より大きく、runner の混雑差と判断した。
- `scripts/e2e-durations.json` の同 2 ファイルは after 3 回の平均（6,146 / 6,606ms）に更新した。
- 判定: 採用。表の上位で残るのは c112-thresher-web-verification（10.1s、共有 helper 経由のため変更すると選択が広がる）。draft 系の残り（draft.test 2.9s / draft-resume 6.3s）は同じ手法の余地がある。

### 2027-01-02: E2E 選択の比較基準を PR merge commit の第 1 親に変更

`pull_request` イベントの `select` は `github.event.pull_request.base.sha` を基準に two-dot diff を取っていた。この sha はイベント発火時点の base 先端で、チェックアウトされる merge commit（`github.sha`）の第 1 親（merge が実際に取り込んだ base 先端）より古いことがある。base が進むと、その間にマージされた他 PR の変更（台帳行・カード spec・共有ソース）がこの PR の差分として混ざり、選択ファイルが増えたり `full`（4 shard + Full Game）に落ちたりしていた。

- 実例（[53255997981](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53255997981)、a017/draft-verified の PR #4841）: 選択は `mode=full`、reason は `changed ledger rows: data/bga-card-base-ledger.csv; changed card spec: E015; E103; shared path changed: scripts/check_web_decision_types.py`。いずれも PR の変更外（base 側でマージ済みの他 PR）だった。merge commit `ebb52cf` の第 1 親 `24a86cac` を基準に同じ PR の差分を取り直すと `tests/e2e/a017-reclamation-plow.test.cjs` と `tests/e2e/draft-verified.test.cjs` の 2 ファイル選択になる。同じ push の [53252617611](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53252617611)（本来 2 ファイル）も base 側の A132/C049 の台帳行・spec が混ざって 4 ファイル選択になっていた。
- 変更（PR #4854）:
  - `.github/workflows/web-e2e.yml`: `select` の `pull_request` 経路で `github.event.pull_request.head.sha` を `--pr-head-sha` として渡す。job 構成・トリガー・matrix・必須チェックは不変。
  - `scripts/select-e2e-tests.cjs`: `--pr-head-sha` が与えられ、head がその PR head に対する synthetic merge commit（親が 2 つで第 2 親が PR head と一致）のとき、差分基準を第 1 親にする。shallow チェックアウトには第 1 親が入っていないので `git fetch --no-tags --depth=1 origin <第 1 親>` で取得し、取得できなければ従来の `base` にフォールバックする（選択は広がる方向にだけ倒れる）。台帳のカード ID 抽出も同じ基準を使う。head が merge commit でない場合（base と conflict して synthetic merge が作れない等）と `workflow_run`（arena）経路は従来どおり。
  - 契約テスト: `tests/test_web_e2e_selection.py` に 4 件追加。merge の第 1 親基準で base 側の変更が混ざらないこと、フラグなしでは従来どおり混ざること、head が merge commit でなければフラグを無視すること、shallow 1 commit クローンで第 1 親を fetch して選択できること。合計 24 件。
- 計測（2027-01-01T10:26Z〜2027-01-02T06:52Z の web-e2e、select job が走った PR/arena run 128 件のログを全数、各 PR のファイル一覧と照合）: `full` 67 件のうち 22 件は reason のパスがすべて PR の変更外（base 側の変更だけが原因の偽 full）。`selected` 59 件のうち 7 件は選択ファイルが base 側の変更で膨らんでいた（例: 2 ファイルの PR が 4 ファイル選択）。残りは `none` 2 件。偽 full 1 件あたり full 10.4 分 − selected 1.98 分 ≈ 8.4 runner 分とすると、この 24 時間で約 −185 runner 分/日、テスト網羅は変わらない。

### 2027-01-02: c112 / draft-resume の in-page 集約とシード探索・サブテスト並列化（バッチ 16）

バッチ 15 の次レバーだった `c112-thresher-web-verification`（表の中央値 10.1s）と、draft 系の残り `draft-resume`（6.3s）を削減した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- before 計測で in-file の timing diagnostic を取り、c112（12.85s）の内訳は openPage 3.0s / phase1 シード探索 4.8s / phase1 UI 2.6s / phase2 シード探索 1.0s / final-worker の walk 再実行 1.0s / phase2 UI 0.4s だった。draft-resume（8.78s）は server 起動と 4 サブテストの直列実行が中心だった。
- 変更（`tests/e2e` と docs / scripts のみ、PR #4853）:
  - `tests/e2e/c112-thresher-web-verification.test.cjs`: `uiPlayChecked` を盤面クリック・入力・事前確認・確定まで in-page の 1 待ちずつに集約（共有 helper は不変更）。既知の good seed（18）と final-worker seed（seed+2）を先頭に試し、全走査はフォールバックとして残した。phase 2 は探索で得た walk をそのまま UI 再開に使い、同じ walk の再実行を削除。
  - `tests/e2e/draft-resume.test.cjs`: `seedDraft` / `takePick` / `clickRequest` を in-page 化し、`disabled by default` の 2 ディレクトリと 2 プールのサブテストを `concurrency: 2` + `Promise.all` で並列化（それぞれ専用サーバー・専用ディレクトリ・専用ページ）。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は timing diagnostic 追加のみの HEAD）:

| ファイル | before（[53264806655](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53264806655)） | after 1（[53267202654](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53267202654)） | after 2（[53268587948](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53268587948)） | 表の中央値（before） |
| --- | ---: | ---: | ---: | ---: |
| c112-thresher-web-verification.test.cjs | 12.9s | **7.0s** | **4.6s** | 10.1s |
| draft-resume.test.cjs | 8.8s | **5.3s** | **2.7s** | 6.3s |

- 表の before 中央値と after 2 回平均では c112 10.09 → 5.80s（−42%）、draft-resume 6.27 → 4.01s（−36%）。`scripts/e2e-durations.json` の同 2 ファイルは after 2 回の平均（5,802 / 4,008ms）に更新した。
- 判定: 採用。next レバーは残る上位ファイルと、c112 の共有 helper（`card-batch3-helpers.cjs`）側の in-page 化（別途、依存ファイル込みの選択になるため単独 PR で）。

### 2027-01-02: c153 / c144 の seed 探索に既知 good seed の先頭試行（バッチ 17）

バッチ 16 の引き継ぎで seed 探索ループを持つファイルを洗い出し、上位の 2 本に同じ「既知 good seed を先頭試行＋全走査フォールバック」を適用した。検証内容・アサーション・`/api/*` 呼び出し回数は不変（seed の試行順のみ）。

- before 計測で in-file の timing diagnostic を取り、c153（4.7s）の内訳は seed 走査 2.0s（17 seeds × フルゲーム 1 回） / 2 回答リプレイ 0.8s、c144（3.8s）は 4p 他席改築テストの seed 1..5 走査（2 drives）1.6s だった。
- 変更（`tests/e2e` と docs / scripts のみ、PR #4863）:
  - `tests/e2e/c153-pattern-maker.test.cjs`: 既知の good seed 17 を seed 順の先頭に置き、`ctx.seed` と 1..48 の全走査はフォールバックとして残した。
  - `tests/e2e/c144-external-verification.test.cjs`: 4p 他席改築テストの seed 順の先頭に既知の good seed 5 を置き、1..80 の全走査・`drives < 12` の上限は維持した。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は timing diagnostic 追加のみの HEAD）:

| ファイル | before（[53274069507](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53274069507)） | after 1（[53274338658](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53274338658)） | 表の中央値（before） |
| --- | ---: | ---: | ---: |
| c153-pattern-maker.test.cjs | 4.7s | **4.9s**（テスト 3 は 2.9s → 2.3s） | 8.3s |
| c144-external-verification.test.cjs | 3.8s | **4.2s**（4p テストは 2.0s → 1.6s） | 9.6s |

- after のファイル合計は runner 混雑（同 run の他テストが 1.3〜1.4 倍遅い）で before を上回ったが、対象テスト単体は c153 2.9 → 2.3s（seed 走査 17 → 1）、c144 2.0 → 1.6s（drive 2 → 1）に短縮した。`scripts/e2e-durations.json` は after 1 の値（4,879 / 4,150ms）に更新した。
- 判定: 採用。残る上位ファイルは e018 / b145（バッチ 12 で in-page 化済み）と d032 / d001 系。既知 seed の先頭試行は他ファイルの seed 探索ループにも同じ形で適用できる。

### 2027-01-02: seed ヒント残り候補の計測（a164 / d132 / anytime-window-batch、バッチ 18）

バッチ 17 の引き継ぎで残っていた 3 ファイルに一時的な `t.diagnostic` を入れ、PR の選択 E2E で seed 走査の実測を取った。3 ファイルとも初回の seed=1 で成功し、seed ヒントに短縮できる走査がなかったため、テストのコード変更は行っていない（診断コミットは最終差分に含めない）。

- 計測（各 PR の選択 E2E、1/1 shard、すべて success。before は seed 診断の一時コミットのみの HEAD）:
  - `a164-wood-worker.test.cjs`（[53276315136](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53276315136)、PR #4870）: テスト 4.46s（`duration_ms` 4,700ms、表の中央値 7,505ms）。`A164 setup: seed=1 seedsTried=1 elapsedMs=584`。setup の残り約 2.1s は `prepare()` が 5 系統の局面を普通に進めるコストで、seed 走査は 1 回だけ。
  - `d132-hidden-farmer.test.cjs`（同 run）: テスト 4.79s（`duration_ms` 5,022ms、表 6,299ms）。`D132 deal: seed=1 seedsTried=1 elapsedMs=11`。コストは 14 ラウンドの API プレイと、収穫ごとの `page.reload()` と UI 収穫。
  - `anytime-window-batch.test.cjs`（[53278377838](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53278377838)、PR #4875）: ファイル 6.41s（表 7,278ms）。8 テストすべて `deal ... seed=1 tried=1`（6〜24ms）。C057 だけ 3.04s で、野菜フィールドを作る setup の周回が支配的。
- `scripts/e2e-durations.json` の 3 ファイルを計測値（4,700 / 5,022 / 6,405ms）に更新した。
- 判定: seed ヒント手法は残り候補では空振り。次に効くのは (1) d132 の中間収穫での `page.reload()` 削減、(2) anytime-window-batch の C057 setup 周回、(3) a164 の `prepare()` 5 系統の局面準備の共有。いずれも検証で踏む UI 経路の変更を伴うため、別タスクで扱う。

### 2027-01-02: E2E workflow_run の事前 path ゲート（非 web arena PR の空振り削減）

`arena/**` PR の E2E は Rust CI 成功後に `workflow_run` で起動する。`workflow_run` にはパスフィルタが無く、web を触らない arena PR でもジョブが起動し、`select` が `mode=none` を出すまで `build-server` が checkout・キャッシュ復元・サーバービルドを実行していた（2027-01-01T19:16Z〜2027-01-02T07:16Z の 12h: workflow_run 98 run のうち 32 run で稼働、job 実時間 38.1 分 = build-server 31.7 分 + select 6.5 分、browser-ui 実行 0 回。build-server は 26/32 が実ビルド、median 63.5 秒）。

- 変更（`.github/workflows/web-e2e.yml`）: `select` と `build-server` の先頭に API 専用のゲートステップ `Gate non-web arena PRs` を置き、`workflow_run` イベントのときだけ PR の draft と変更ファイル一覧（`GET /pulls/{n}` と `GET /pulls/{n}/files`）を取得する。draft または web-e2e パス（`web/*`, `src/web.rs`, `src/web/*`, `tests/e2e/*`, `package.json`, `.github/workflows/web-e2e.yml`、`src/web/tests.rs` は除外）を触らない PR なら `mode=none` / `skip=true` を出力し、後続の checkout・node setup・キャッシュ復元・ビルドをすべてスキップする。`select` は `pick` が走らないときの `mode` / `reason` をゲートの出力から埋める。API 取得に失敗した場合・PR 番号が payload に無い場合は従来どおり実行する（fail-open）。`select` の既存の差分ベース判定（`Resolve the arena PR base commit` と `web_changed` チェック）はそのまま残し、ゲートはその手前の早期判定として動く。
- 計測と検証: 12h の 32 run でゲートの 2 ジョブが実行するのは runner 起動 + API 2 回（計 10 秒未満/ジョブ）になる見込みで、38.1 分 → 8〜9 分（約 −30 分/12h = 約 −60 runner 分/日）。ゲートスクリプトを実際の PR 12 件（#4843〜#4854）にローカルで当てて確認し、非 web PR（#4852 #4851 #4850 #4844 #4843）は `mode=none`、web/e2e 変更 PR（#4854 #4853 #4849 #4848 #4847）は従来どおり続行になった。契約テストは `tests/test_ci_arena_ordering.py` に 2 件追加。
- 既知のトレードオフ: web を触る arena PR の critical path に API 2 回分（1〜2 秒）が増える。`select` を `needs` にしないので build-server の並列開始は保たれる。

### 2027-01-02: E2E フォント導入ステップの並列化と apt フォールバックの時間制限（P4）

AGRI-241 の P4 は「E2E shard の日本語フォント導入が 32.9 分/12h（約 300 実行）」を固定費としていた。実測で切り分けた結果、大半は `web-e2e.yml` が APT で `fonts-noto-cjk`（61MB）を入れていた旧ステップの名残だった。

- 計測（AGRI-241 と同じ 12h 窓の `jobs12h.json`、302 shard 実行）: 合計 32.85 分・平均 6.5s。内訳は 10s 以上が 28 実行（合計 20.8 分、うち 1 実行が 840s＝14 分）、残り 274 実行は平均 2.64s（ほぼ 2〜4s）。
  - 840s の実行は [run 53216679434](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53216679434) の shard 4/4（job 164801122173）。ログでは `sudo apt-get install fonts-noto-cjk` が 23:47:19Z に 61.2MB の取得を始め、00:00:44Z に完了していた（13 分半）。
  - 旧ステップが動いていたのは、base が `arena/*` ブランチの PR（head branch `dot/a090-d091-paid-plow-routing-followup` 等）で、そのブランチの workflow ファイルが 2027-01-01T01:11Z にマージ済みの #4681（`a73a0fa6a`、curl で 9MB のサブセット OTF を取得）より前の版だったため。現在の main のステップは 2〜4s で安定している。
- 変更（`.github/workflows/web-e2e.yml` の `Install Japanese UI fonts for screenshot evidence` のみ）:
  - Regular / Bold の curl を並行実行する（ローカル計測で 1.26s → 0.44s）。
  - APT フォールバックの `apt-get download` と `apt-get update` に `timeout`（90s / 60s）、`dpkg-deb -x` に 30s、絵文字フォント導入に 120s を付け、失敗時は明示的に exit 1 する。以前は上限がなく 1 shard で 840s かかった。
  - ステップに `timeout-minutes: 3` を設定。job 構成・トリガー・matrix・インストールするフォント・検証内容は不変。
- after 実測（PR #4858、4 shard の run [53273879617](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53273879617)、head `eb0a4aeee`）: 3 / 3 / 2 / 2s（平均 2.5s）。並列化単体の差は runner 上では before（2〜4s）とのノイズ内で、主な改善は apt フォールバックの上限とステップ timeout による尾部の制限（840s 級を最大 3 分に抑える）。現在 main の 302 実行換算では 32.85 分 → 約 13 分（旧ステップ分 20.8 分の解消、本 PR の直前コミット #4681 で大半が完了）＋ 尾部リスクの除去。


### 2027-01-02: 走査上限の大きい seed 探索ループの計測と seed ヒント（b161 / a158 / a132、バッチ 19）

バッチ 18 の引き継ぎ候補だった走査上限の大きい 3 ファイルに一時的な `t.diagnostic` を入れ、PR #4879 の選択 E2E で seed 走査を実測した。a158 と a132 に既知 good seed の先頭試行を実装し、b161 は適用なしと判断した。

- before 計測（[53280750065](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53280750065)、head `8a9b898d0`、mode=selected tests=3）:
  - `a158-culinary-artist-effect.test.cjs`: `A158 effect scan: dealSeed=1 hitSeed=236 scannedSeeds=236 games=62 elapsedMs=31607`、テスト 36,034ms。236 seed の走査で 62 ゲームを再生していた。
  - `a132-publican.test.cjs`: `A132 scan: hitSeed=37 scannedSeeds=37 dealt=3 played=2 offers=6 elapsedMs=1847`、テスト 5,106ms。
  - `b161-weakling.test.cjs`: `B161 scan: lastSeed=14 scannedSeeds=14 attempts=2 elapsedMs=1710`、テスト 4,337ms。2 回のゲームで 6 境界を分け合って観測しており、seed 14 単独では全境界が揃わないため先頭試行ヒントは適用しない。
- 変更:
  - `tests/e2e/a158-culinary-artist-effect.test.cjs`: seed 順の先頭に既知の good seed 236 を置き、従来の `deal.seed..+600`・`games < 120` の全走査はフォールバックとして残した。resetMode / drainOrder の選択を `games` の走査位置ではなく `seed` から導くように変え、seed 236 は従来と同じ方針（resetMode=2、day_laborer 先行の drainOrder）になるため、探索順が結果を変えない。
  - `tests/e2e/a132-publican.test.cjs`: seed 順の先頭に既知の good seed 37 を置き、1..160 の全走査はフォールバックとして残した。
  - 検証内容・アサーション・`/api/*` 呼び出し回数は不変（seed の試行順と、a158 のモード導出のみ）。
- after 計測（[53282226655](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53282226655)、head `b93d457f8`、mode=selected tests=3、success）:
  - `a158-culinary-artist-effect.test.cjs`: `A158 effect scan: dealSeed=1 hitSeed=236 scannedSeeds=1 games=1 elapsedMs=569`、テスト 5,102ms（−30.9s、−86%）。同一 seed 236・round 13・actor 1・owed 4・a158Offers=3 で従来と同じ fixture。
  - `a132-publican.test.cjs`: `A132 scan: hitSeed=37 scannedSeeds=1 dealt=1 played=1 offers=1 elapsedMs=276`、テスト 3,566ms（−1.5s、−30%）。同一 seed 37・R4・actor 1。
  - `b161-weakling.test.cjs` は不変更（4,399ms）。
- `scripts/e2e-durations.json` の 2 ファイルを計測値（5,102 / 3,566ms）に更新した（旧値 786 / 465ms は古い値で、今回の before 計測より大幅に小さかった）。
- 判定: 採用。seed 探索ループを持つファイルのうち走査が実コストになっているのは、走査上限が大きいファイルよりも「1 回の試行が重いファイル」（a158 のような数百・千ゲームを再生するもの）だった。b161 は複数 attempt の観測を積み上げるタイプなので、先頭ヒントではなく「観測済み flags で必要な attempt を絞る」余地として別タスク候補に残す。


### 2027-01-02: E2E build-server の内訳計測と mold / 並列フロントエンド化（AGRI-249、P7）

AGRI-241（12h 窓 2027-01-01T19:27Z〜2027-01-02T07:27Z）で `build-server` 121.8 分/12h と報告した分の内訳。Actions API の jobs/steps 実時間とビルドログの `Compiling` 行で計測した（読み取りのみ、dispatch 追加なし）。

- 同じ 12h 窓（141 exec）: 実ビルド 107 件 116.8 分 / 事前ビルド済みサーバーのキャッシュヒット 34 件 5.0 分。実ビルド 1 件の中央値は job 1.12 分・`cargo build` ステップ 0.90 分。ステップ内訳は `cargo build` 95.3 分（78.2%）、`rust-cache` restore 5.8、checkout 5.4、Set up job 2.3、キャッシュ保存 1.5、その他。
- イベント別（job 分）: pull_request 70.6（82 exec）／workflow_run 31.7（32 exec、うち 29 件は shard を 1 本も実行せず mode=none）／workflow_dispatch 18.3（26 exec）／schedule 1.3。
- 再計測（12.1h 窓 2027-01-01T22:30Z〜2027-01-02T10:37Z、192 exec / 167.0 分）: pull_request 109.7 分（実ビルド 93 件 104.9・キャッシュヒット 34 件 4.8）、workflow_dispatch 19.4 分（実ビルド 15・キャッシュヒット 11）、workflow_run 35.0 分（実ビルド 29、うちゲート前 26）、schedule 1.3。
- 実ビルド 138 件のログ解析: 135 件が依存キャッシュヒット（`Swatinem/rust-cache` 復元、`Compiling` は workspace の `agricola-re-ai` のみ）で中央値 54.4 秒・p90 63.0 秒。依存から再コンパイルしたのは 3 件（62〜82 秒、旧キー / キャッシュ退避）。`cargo build` が job 時間の 85.3% を占める。
- #4855（workflow_run path ゲート）後（2027-01-02T08:05Z〜10:37Z、2.53h）: workflow_run の exec は 3 件 3.4 分に減少（`select` の `HEAD_SHA` が `github.sha`＝main 先端のため、web を触る arena PR でも `mode=none` になり shard が走らない既存不具合による。別途報告）。
- キャッシュ容量: リポジトリ全体 9.68 GB / 10 GB。`clippy-incremental` の per-run エントリ 11 件で 3.70 GB、`v0-rust-release-benchmark-mold` 14 件 2.36 GB、`web-e2e-server-src` 140 件 1.38 GB。容量逼迫が cold build（3 件）の一因。

変更（`.github/workflows/web-e2e.yml` の `build-server` のみ）:

- `Setup mold linker`（`rui314/setup-mold`、ci.yml と同じ SHA）を `Restore a server built from identical inputs` の後・`Build local web server` の前に追加。prebuilt ヒット時はスキップする。
- `Build local web server` に `RUSTC_BOOTSTRAP: '1'` と `RUSTFLAGS: '-Z threads=4'` を追加（ci.yml の ci-test ビルドと同じ並列フロントエンド設定）。
- `rust-cache` の `prefix-key` を `v2-rust` → `v3-rust` に更新。RUSTFLAGS が変わると既存エントリは復元できても fingerprint 不一致で全依存を再コンパイルするため、キーを分けて1回だけ cold にする。
- 見込み: ウォームビルド 54 秒のうちリンクと並列化で 10〜15 秒の短縮（−18〜25%）。12h 138 ビルド換算で 23〜35 分/12h（日 45〜70 分）だが、実測はマージ後の build-server ログで確認する。
- マージ後実測（2027-01-02T10:58Z のマージ後、`v3-rust` の main primary が無い状態 = 各 PR の初回は cold）:
  - cold（30 クレート再コンパイル、job 期間 11:00〜11:40Z の 9 件）: `cargo build` 37.6〜64.0 秒、中央値 51.2 秒（旧キー cold は 62〜82 秒、中央値 67 秒）。
  - warm（workspace のみ 1 クレート、同じ PR の 2 回目以降: [53290379278](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53290379278) / [53291926085](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53291926085)）: `cargo build` **22.6 秒 / 35.9 秒**（旧 warm は 135 件で中央値 54.4 秒・最速 36.1 秒）。ただし n=2 で runner 速度の差を含む。
  - 参考: PR #4883 自身の run（[53286256131](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53286256131)）の cold は 60 秒、同一ソースの再 push（[53286517254](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53286517254)）は事前ビルド済みサーバーヒットで 10 秒。
  - `v3-rust` の main primary は次の main E2E 実行（schedule / nightly-gates-fallback）で作られる。それまでは PR の初回が cold（旧 warm と同程度）になる。

### 2027-01-02: E2E workflow_run の選択・checkout が main 先端を見ていた不具合の修正

`arena/**` PR の E2E は Rust CI 成功後の `workflow_run` で起動するが、`workflow_run` の文脈では `github.sha` が main 先端になる。`select` の `Select e2e files from the diff` の `HEAD_SHA` が `${{ github.sha }}` のままで、web を触る arena PR でも差分が空 → `mode=none` となり、サーバーだけビルドして shard が 1 本も走っていなかった（2027-01-01 の順序ゲート以降）。あわせて `build-server` と `browser-ui` の checkout も `github.sha` だったため、仮に shard が走っても main のコードをビルド・テストしていた（例: run [53281306604](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53281306604) の build-server は main `028a749dd` を checkout、PR #4865 の head は `aef83cbf`）。

- 変更（`.github/workflows/web-e2e.yml`）: `HEAD_SHA` と 3 か所の checkout（`select` は既存どおり、`build-server`・`browser-ui` に追加）を `${{ github.event.workflow_run.head_sha || github.sha }}` にした。`pull_request` イベントでは従来どおり `github.sha`（合成マージコミット）になる。
- 契約テスト: `tests/test_ci_arena_ordering.py` の `WebE2eArenaOrderingContract` に、`HEAD_SHA` が `github.sha` でないことと 3 ジョブの checkout ref を確認する 1 件を追加。
- コスト: これまで mode=none で捨てていた web arena PR の E2E が実際に走るようになる分、shard 分が増える（観測窓 2.53h で workflow_run 3 件 ≒ 1.2 件/h、正しくビルド＋4 shard で 1 件あたり数分の見込み）。無駄なビルドのみだった現状より正しい動作。

### 2027-01-02: c016 / c015 の DOM 往復を in-page 操作に集約（バッチ 21）

`scripts/e2e-durations.json` の上位から、まだ in-page 集約が入っていない独立ファイルの c016-field-fences（9,250ms）と c015-trellis（7,777ms）を対象に、バッチ 11〜15 と同じ in-page 集約を実装した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- 対象選定: 上位 2 件 e018 / b145 はバッチ 12 で in-page 済み、d032 / d001 は API 駆動（バッチ 11 で対象外判断済み）、card-batch1-web / c089 は共有ヘルパー経由（変更すると選択ファイルが広がる）、a020 は共有ヘルパーがバッチ 10 で in-page 済み。残る独立ファイルの上位が c016（9.25s）と c015（7.78s）。
- 変更（`tests/e2e` のみ、PR #4890）:
  - `tests/e2e/c016-field-fences.test.cjs`: `play`（`#actionNav` のページ送り → `meeting_place` タイル → `#minor` 選択 → `#confirm`）と `harvest`（「収穫の詳細を指定」→ `#confirm`）を 1 回の `waitForFunction` に集約。決断ボタン・`#pastures` の入力・`#cancel`・「この手を取り消す」/「辞退する」ボタン・`#saveGame` の disabled 確認・`#notice` の読み取りも in-page に変更し、4 サブテストで 1 ページを共有する。
  - `tests/e2e/c015-trellis.test.cjs`: `play`（ページ送り → `pig_market` タイル → `#pet` / `#discard` → `#confirm`）と収穫の流れを同様に集約。`#c015FencesDecision` + `#pastures`、`#c015MarketPlacement` + `#farmPicker` + `#animalPastures` の確認 + `#discard` + `#confirm` も in-page にまとめ、2 サブテストで 1 ページを共有する。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメント追加のみの HEAD）:

| ファイル | before（[53291114008](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53291114008)、head `8f52745a4`） | after（[53291368248](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53291368248)、head `315c43255`） | 削減 |
| --- | ---: | ---: | ---: |
| c016-field-fences.test.cjs | 7,974ms | **3,016ms** | −62% |
| c015-trellis.test.cjs | 8,072ms | **3,842ms** | −52% |

- `scripts/e2e-durations.json` の同 2 ファイルを after の実測値（3,016 / 3,842ms）に更新した。
- 判定: 採用。全件実行換算では約 −9.2s。次点の独立ファイルは d003-furrows（8.2s）、c139-harvest-feeding-choice（7.8s）、a081-interim-storage（7.7s）、d113-food-merchant（7.5s）など。

### 2027-01-02: 走査上限の大きい seed 探索ループの計測と seed ヒント（e114 / a094 / e158、バッチ 20）

バッチ 19 の引き継ぎ候補だった未計測の 3 ファイルに一時的な `t.diagnostic` を入れ、PR #4882 の選択 E2E で seed 走査を実測した。e114-web と a094-lazy-sowman-verification に既知 good seed の先頭試行を実装し、e158-stone-custodian は走査が実コストでないため不変更とした。

- before 計測（[53285869040](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53285869040)、head `4c4e0faa7`、mode=selected tests=3、success）:
  - `e114-web.test.cjs`: `E114 deal: seed=34 scannedSeeds=34 elapsedMs=1464` と `seed=34 scannedSeeds=34 elapsedMs=688`（2 サブテストがそれぞれ 34 seed を走査。テストファイル 7,276ms、走査だけで約 2.15s）。
  - `a094-lazy-sowman-verification.test.cjs`: `minorMode=false hitSeed=5 scannedSeeds=5 elapsedMs=900`、`minorMode=true hitSeed=1 scannedSeeds=1 elapsedMs=314`。ファイル 3,501ms。major-only 側の 4 seed 分のパス探索が約 0.9s。
  - `e158-stone-custodian.test.cjs`: `lastSeed=3 scannedSeeds=3 attempts=1 elapsedMs=1805`。ファイル 3,168ms。走査は 3 seed で、残りは 1 ゲームのプレイ（attempts=1）そのもの。seed ヒントで削れるのは通らない 2 seed の `/api/new` のみなので不変更。
- 変更:
  - `tests/e2e/e114-web.test.cjs`: `canonicalDealWithE114` の seed 順の先頭に 34 を置き、1..200 の全走査はフォールバックとして残した。
  - `tests/e2e/a094-lazy-sowman-verification.test.cjs`: major-only 経路の seed 順の先頭に 5 を置き、1..300 の全走査はフォールバックとして残した。minor-only 経路は従来どおり 1 から。
  - 検証内容・アサーション・`/api/*` 呼び出し回数は不変（seed の試行順のみ）。診断行は最終差分から除去。
- after 計測（[53287257981](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53287257981)、head `374d336f5`、mode=selected tests=2、success）:
  - `e114-web.test.cjs`: 6,366ms（before 7,276ms、−0.9s）。走査は 2 サブテストとも 1 seed のみ。
  - `a094-lazy-sowman-verification.test.cjs`: 3,847ms（before 3,501ms）。ファイル合計は runner 変動で上回ったが、走査は minorMode=false が seed 5、minorMode=true が seed 1 で各 1 seed。
  - 判定: 採用。残りの未計測候補では走査上限の大小より、1 回の試行の重さを見る方針を維持する。

### 2027-01-02: d003 / d113 の DOM 往復を in-page 操作に集約（バッチ 22）

`scripts/e2e-durations.json` の上位から独立ファイルの d003-furrows（8,175ms）と d113-food-merchant（7,525ms）を対象に、バッチ 11〜15・21 と同じ in-page 集約を実装した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- 対象選定: 上位のうち c139-harvest-feeding-choice / a081-interim-storage は共有ヘルパー（card-batch1 / verify-batch7）の /api 駆動ループが主体で、テスト側の DOM 往復が少ない。d003 と d113 はロケータ往復と page.reload が多い独立ファイル。
- 変更（`tests/e2e` のみ、PR #4895）:
  - `tests/e2e/d003-furrows.test.cjs`: `openMinor`（`#actionNav` のページ送り → `meeting_place` タイル → `#minor` 選択）、`chooseFurrows`（`#furrowsDecision` → `#furrowsPlant` 選択 → `#confirm`）、収穫詳細の展開と確定をそれぞれ 1 回の `waitForFunction` に集約。`#cancel`・無選択での `#confirm`（ヒント待ち）・`#saveGame`/`#quickSave` の disabled 確認・`#editorHint` 読み取り・`#actionPreview` も in-page に変更し、`previewWithoutCommit` の `/api/state` 再取得を 1 回にまとめた。
  - `tests/e2e/d113-food-merchant.test.cjs`: farmland / grain_utilization のタイル選択 → 入力 → 確定を `beginWork` の 1 本に集約。収穫詳細の展開は共有 `openHarvestEditor`（毎回 `page.reload()`）の代わりに applyView ベースの `openHarvest` を使い、選択肢のラベル確認と選択は in-page の `evaluate` に変更した（`page.reload()` の往復を 6 回削減）。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメント追加のみの HEAD）:

| ファイル | before（[53294393054](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53294393054)、head `ac2acb466`） | after（[53294632010](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53294632010)、head `49195d140`） | 削減 |
| --- | ---: | ---: | ---: |
| d003-furrows.test.cjs | 9,759ms | **6,724ms** | −31% |
| d113-food-merchant.test.cjs | 9,045ms | **6,536ms** | −28% |

- `scripts/e2e-durations.json` の同 2 ファイルを after の実測値（6,724 / 6,536ms）に更新した。
- 判定: 採用。全件実行換算では約 −5.5s。次点の独立ファイルは c139-harvest-feeding-choice（7.8s）、a081-interim-storage（7.7s）、d044-d045-well-deliveries（7.5s）。

### 2027-01-02: d089-stablehand-web の page.reload とロケータ往復を in-page に集約（バッチ 23）

`scripts/e2e-durations.json` 上位の d089-stablehand-web（7,363ms）と d044-d045-well-deliveries（7,465ms）に、バッチ 11〜22 と同じ in-page 集約を試作し、同一 PR の選択 E2E とテスト内の UI フェーズ計測で比較した。

- `tests/e2e/d089-stablehand-web.test.cjs`（採用）: 共有 `syncPage` の `page.reload()`（1 テスト 3 回、計 6 回）を、`/api/load` の応答をそのまま `applyView` で適用する `show` に置き換えた。`uiPlay` / `uiDecision` のロケータ往復（`#actionNav` のページ送り、`#editor` の可視待ち、`selectOption`、`fill`、クリック）は in-page の `play` / `decide` に集約した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。
- `tests/e2e/d044-d045-well-deliveries.test.cjs`（見送り）: `playOccupation` / `playMinor` / fencing / sheep_market を `playWith` に集約し、`/api/load` 後の `/api/state` 再取得 1 回を削除したが、テスト内 UI フェーズは 2,227 → 2,034ms（−193ms、−9%）にとどまった。D044 の occupation 経路では「タイルクリックの次フレームで editor を確認する」待ちが加わり、サブテストごとに +99〜106ms だった。ファイルを元に戻し、次バッチの課題にした。
- 計測（同一 PR の選択 E2E。before は一時コメント追加のみの HEAD、after は実装 HEAD。`workflow_dispatch` は 0 回）:

| HEAD | 選択ファイル | run | d089 ファイル | D089 の UI フェーズ（2 テスト合計） |
| --- | --- | --- | ---: | ---: |
| before1 `d8a03155f` | d089 + d044 | [53297722210](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53297722210) | 5,335ms | — |
| before2 `2ff533f07` | d089 + d044 | [53299792112](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53299792112) | 6,860ms | — |
| after1 `8a72f57af` | d089 + d044 | [53299444741](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53299444741) | 6,175ms | — |
| after2 `23cfbb752` | d089 + d044 | [53300477729](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53300477729) | 5,965ms | — |
| before 内訳 `2ed7a6a19` | d089 + d044 | [53300769037](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53300769037) | 4,632ms | 1,921ms |
| after 内訳 `8a75b2503` | d089 + d044 | [53300641898](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53300641898) | 5,653ms | 692ms |

- ファイル合計は runner 変動が ±20% 以上あり、before/after の差は範囲内に収まった。そこでテスト内で UI ヘルパー呼び出しの所要時間を一時計測すると（計測用の `console.log` は最終差分から除去）、d089 の UI フェーズは 1,921 → 692ms（−1,229ms、−64%）だった。before は `syncPage` 6 回とロケータ操作、after は `show` 2 回と `play` / `decide` 計 6 回。両方とも 2/2 pass。
- `scripts/e2e-durations.json` の d089 を paired after 実測の 5,965ms に更新した。最終 HEAD（`9e0c8365f`）の d089 単独選択 run（[53302127566](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53302127566)、1/1 shard、2/2 pass）ではファイル 4,615ms だった。
- 判定: 採用。総実行時間は runner 変動より小さい改善だが、UI フェーズの局所計測で削減を確認できた。d044-d045 は、タイルクリックと editor 表示を同一 evaluate に畳む実装にしてから再計測する。

### 2027-01-02: e157 の seed ヒントと e056 のページ共有（バッチ 24）

`scripts/e2e-durations.json` 上位から独立ファイルの e157-usufructuary（9,637ms）と e056-roman-pot（7,020ms）を選び、seed 探索の先頭ヒント（バッチ 16〜17・19〜20 と同じ手法）とサブテスト間のページ共有を実装した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- 対象選定: e157 は 3 つの seed 探索ループを持ち、一時診断の before 計測でテスト 1 が 66 seed を走査して 2.7s を費やしていた（残り 3 テストは各 1 seed で成功）。e056 はサブテストごとに `newPage()`（page 生成 + goto + 初期描画待ち）を 6 回呼び、before の時間の約 4.2s（初回 2.3s + 5 回 × 0.33〜0.43s）がページ準備だった。
- 変更（`tests/e2e` のみ、PR #4901）:
  - `tests/e2e/e157-usufructuary.test.cjs`: 通常 2p テストの seed 順の先頭に 66 を置き、1..400 の全走査はフォールバックとして維持（0 重複の先頭ヒント）。
  - `tests/e2e/e056-roman-pot.test.cjs`: `newPage()` が 1 ページを使い回し、サブテスト開始時に pageerror 配列だけをクリアする。状態の同期は従来どおり各サブテスト内の `reload(page)`（applyView ベース）が行う。3 箇所の `try/finally` + `page.close()` を削除（ページは `browser.close()` で閉じる）。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時診断マーカーのみの HEAD）:

| ファイル | before（[53301681518](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53301681518)、head `b1c5bd550`） | after（[53303023709](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53303023709)、head `481a07d42`） | 削減 |
| --- | ---: | ---: | ---: |
| e157-usufructuary.test.cjs | 9,637ms | **5,793ms** | −40% |
| e056-roman-pot.test.cjs | 7,020ms | **3,121ms** | −56% |

- before 診断: e157 は `ordinary scan: seed=66 scanned=66 elapsedMs=2733`、他 3 テストは各 1 seed（scan 11〜25ms、cap のみ 645ms）。e056 は `newPage` 6 回の合計が約 4.2s。
- `scripts/e2e-durations.json` の同 2 ファイルを after の実測値（5,793 / 3,121ms、source_runs 53303023709）に更新した。
- 判定: 採用。全件実行換算では約 −7.7s。次点の独立ファイルは d047-d055-web-verification（9.25s）、e056 の残りは API 駆動のラウンド進行（約 2.8s）、e157 の残りは 4 テストの実ゲームプレイ。E2E で `newPage()` をサブテストごとに作るファイルは同型の削減余地がある。

### 2027-01-02: C089 / D121-D123 のブラウザページ共有（バッチ 26）

`scripts/e2e-durations.json` 上位から、サブテストごとにブラウザページを作っていた c089-stable-master（9,572ms）と d121-d123-renovation（8,039ms）を選び、1 プロセス 1 ページの共有（バッチ 24 の e056 と同じ手法）を実装した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- `tests/e2e/c089-stable-master.test.cjs`: 4 テストが `h.openPage` で毎回 browser + page + goto を作っていたのを、モジュールレベルの 1 セッションに集約し、テスト開始時に pageerror 配列だけをクリアする（ブラウザは `after` で閉じる）。
- `tests/e2e/d121-d123-renovation.test.cjs`: 3 シナリオの `scenario()` が毎回 browser + page + goto を作っていたのを同じく 1 セッションに集約。各シナリオは従来どおり `/api/new` と `reload(page)` で状態を差し替える。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメントのみの HEAD、after は実装 HEAD。`workflow_dispatch` 0 回）:

| ファイル | before（[53311881625](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53311881625)、head `2cc16290d`） | after（[53313207954](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53313207954) attempt 2、head `b7df21678`） | 削減 |
| --- | ---: | ---: | ---: |
| c089-stable-master.test.cjs | 6,912ms | **5,041ms** | −27% |
| d121-d123-renovation.test.cjs | 5,957ms | **4,352ms** | −27% |

- 2 回目のテスト以降はページ準備の約 600ms が毎回消え、C089 テスト 2 は 1,318 → 726ms、テスト 4 は 2,662 → 2,046ms、D121 テスト 2 は 1,335 → 693ms、D123 は 1,624 → 953ms。after の初回サンプル（attempt 1）は先頭テストに初期化が寄り、ファイル合計は before を上回ったため attempt 2 を採用した（ファイル合計は runner 変動 ±20% 超に注意）。
- `scripts/e2e-durations.json` の同 2 ファイルを after の実測値（5,041 / 4,352ms、source_runs 53313207954）に更新した。
- 判定: 採用。全件実行換算では約 −3.5s。次バッチ候補は、残る上位の d047-d055-web-verification（API 駆動・ページは既に共有済み）、d032 / d001（共有ヘルパー経由で API 駆動）、d136 / d061 / c139 / a081（単一テスト・UI フェーズ削減型）。

### 2027-01-02: テスト内 UI フェーズ計測と D061 / D121 の in-page 集約（バッチ 25）

`scripts/e2e-durations.json` 上位の残り独立ファイル 6 本（d035-fodder-chamber、d061-bale-of-straw、d121-d123-renovation、d136-animal-activist、e043-barn-cats、e157-usufructuary）に一時的な UI 計測を入れ、PR #4907 の選択 E2E run（[53310622969](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53310622969)、6 ファイル 1/1 shard）で取得した。テスト内の UI ヘルパー所要時間（ファイル内の全テスト合計、`/api` 応答待ちを含む）は d035 3,108ms、d061 4,427ms、d121 3,754ms、d136 2,250ms、e043 1,611ms、e157 3,310ms。計測コードは最終差分から除去した。

- `tests/e2e/d061-bale-of-straw.test.cjs`: occupation / minor / farmland / grain_utilization のプレイと収穫確定（`openHarvestEditor` の full reload を含む）を、API が返した view を適用する `show` と 1 回の `waitForFunction` に集約した。`#detailHint` の読み取りは同じ in-page 実行に含め、保存→ロードの検証は `/api/load` 応答を直接 `show` する。検証内容・アサーション・`/api/*` 呼び出し回数は不変。
- `tests/e2e/d121-d123-renovation.test.cjs`: バッチ 26 の 1 ページ共有（`sharedPage`）を維持したまま、occupation / renovation / farm_expansion / reed_bank の操作と `#renovationTender` の選択肢読み取りを in-page の `uiPlay` に集約した。replay は `/api/load` 応答を `show` して `/api/state` の確認 1 回にした。検証内容・アサーション・`/api/*` 呼び出し回数は不変。
- 削減見込みが 1 秒未満の d035 / d136 / e043 / e157 は未変更（計測コードだけ元に戻した）。
- 計測（同一 PR の選択 E2E、すべて success。`workflow_dispatch` は 0 回）:

| ファイル | before UI フェーズ（[53310622969](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53310622969)） | after UI フェーズ（[53313757628](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53313757628)） | 削減 | before ファイル | after ファイル |
| --- | ---: | ---: | ---: | ---: | ---: |
| d061-bale-of-straw.test.cjs | 4,427ms | **3,235ms** | −1,192ms（−27%） | 7,610ms | **7,060ms** |
| d121-d123-renovation.test.cjs | 3,754ms | **2,809ms** | −945ms（−25%） | 7,015ms | **6,226ms** |

- 最終 HEAD（`4311981af`）の 2 ファイル選択 run（[53315123811](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53315123811)、1/1 shard、2/2 pass）ではファイル d061 5,410ms / d121 4,918ms だった（d121 はバッチ 26 の 4,352ms より大きいが runner 変動の範囲）。
- `scripts/e2e-durations.json` の同 2 ファイルを最終 run 実測（5,410 / 4,918ms、source_runs 53315123811）に更新した。
- 判定: 採用。ファイル合計は runner 変動内だが、UI フェーズは d061 −1.19s、d121 −0.95s を確認できた。残る独立ファイルの上位は d035（UI 3.1s の大半が `/api` 応答待ちと saveReload）、e157（3.3s）、d136（2.25s）で、純粋な DOM 往復は 1 秒未満と見込まれる。

### 2027-01-02: D095 / E114 のブラウザページ共有（バッチ 27）

`scripts/e2e-durations.json` 上位から、サブテストごとに `browser.newPage()`（新しい browser context + page + goto）を作っていた d095-site-manager（4,512ms）と e114-web（6,366ms）を選び、1 プロセス 1 ページの共有（バッチ 24 / 26 と同じ手法）を実装した。検証内容・アサーション・`/api/*` 呼び出し回数は不変。

- `tests/e2e/d095-site-manager.test.cjs`: 3 サブテストがそれぞれ `browser.newPage()` + `goto` を作っていたのを 1 ページに集約し、`page.close()` の try/finally を削除（`browser.close()` が閉じる）。
- `tests/e2e/e114-web.test.cjs`: 2 サブテストの `newPage()` が毎回 page + goto を作っていたのを 1 ページの使い回しに変更。pageerror 配列はサブテスト開始時にクリア。
- 計測（同一 PR の選択 E2E、1/1 shard・この 2 ファイルのみ、すべて success。before は一時コメントのみの HEAD、after は実装 HEAD。`workflow_dispatch` 0 回）:

| ファイル | before（[53315948466](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53315948466)、head `5141af5d0`） | after（[53316456440](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53316456440)、head `4c25cf308`） | 削減 |
| --- | ---: | ---: | ---: |
| d095-site-manager.test.cjs | 4,360ms | **2,799ms** | −36% |
| e114-web.test.cjs | 5,966ms | **4,411ms** | −26% |

- 2 回目以降のサブテストはページ準備が消えた（D095 の追加ケース: 504 → 172ms、E114 テスト 2: 1,399 → 1,114ms）。
- `scripts/e2e-durations.json` の同 2 ファイルを after の実測値（2,799 / 4,411ms、source_runs `53316456440`）に更新した。
- 判定: 採用。全件実行換算では約 −3.1s。ページを毎サブテスト作る残りは e033-beaver-colony（1s）・d046-pellet-press-decline（2s）など小さいファイルのみ。

### 2027-01-02: 単一テスト型ファイルの内訳計測と C139 のページ共有・in-page 集約（バッチ 28）

`scripts/e2e-durations.json` 上位の単一テスト型 3 本（d136-animal-activist、c139-harvest-feeding-choice、a081-interim-storage）に一時的な内訳計測を入れ、PR #4917 の選択 E2E（[53322369195](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53322369195)、3 ファイル 1/1 shard、before）でテスト内の `api` / `reload` / `ui` / `other` の所要時間を取得した。計測コードは最終差分から除去した。

- 内訳（ファイル内テスト合計、worker 起動後のテスト本文のみ）:
  - c139: 8,080ms = api 1,082 / reload 342 / ui 1,540 / other 5,116。`other` の主因は 4 テストが毎回 `connectBrowser` + `newPage` + `goto` を作っていたページ準備（テスト 2〜4 で各 430〜500ms）。
  - a081: 8,128ms = start 3,253（ページ準備 + カード配布）/ api 488 / reload 287 / ui 3,154（`uiPost` 26 回）/ open 404 / その他。`uiPost` 3.15s の大半は `/api/play` の応答待ち（サーバー側の CPU ターン処理）で、テスト側の往復削減余地は `openSpace` 404ms と evaluate 往復の計 1 秒未満。
  - d136: 4,971ms = api 1,858 / load 1,452 / reload 639 / ui 790 / state 152。api はカード配布とラウンド進行の `/api/*` 応答、load は `/api/load` 8 回分のサーバー解析が支配的で、テスト側の削減余地は 1 秒未満。
- `tests/e2e/c139-harvest-feeding-choice.test.cjs`（採用）: 4 シナリオがそれぞれ `connectBrowser` + `newPage` + `goto` を作っていたのをモジュールレベルの 1 ページ共有に集約（pageerror 配列はテストごとに付け替え、ブラウザはトップレベルの `after` で閉じる）。収穫詳細ボタン → C139 の変換数選択・C105 購入・E109 支出のチェック → `#confirm` を in-page の `evaluate` に集約し、選択肢の有無の検証も同じ実行で取得する。検証内容・アサーション・`/api/*` 呼び出し回数は不変。
- 計測（同一 PR の選択 E2E、1/1 shard・3 ファイルのみ、すべて success。before は計測用マーカーのみ、after は実装 HEAD。`workflow_dispatch` 0 回）:

| ファイル | before（[53322369195](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53322369195)、head `3ce8838c5`） | after（[53322915982](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53322915982)、head `f022d5edd`） | 削減 |
| --- | ---: | ---: | ---: |
| c139-harvest-feeding-choice.test.cjs | 8,090ms | **6,826ms** | −16%（−1,264ms） |

- c139 のテスト 2〜4 は 1,363 → 879ms、1,412 → 887ms、1,069 → 777ms。テスト 1 は初回のブラウザ接続・ページ読み込み（約 3.4s）を含むため 4,236 → 4,278ms で横ばい。
- 最終 HEAD の選択 E2E（[53323301894](https://github.com/cueikusuta/agricola-re-ai/actions/runs/53323301894)、1 ファイル 1/1 shard、success）では 4,605ms。before の 3 ファイル同時計測は並列 3 worker の影響を含むため、`scripts/e2e-durations.json` の c139-harvest-feeding-choice は最終 HEAD 実測の 4,605ms に更新し、`source_runs` に after と最終 HEAD の run を追記した（全体再生成はしていない）。
- 判定: c139 のみ採用。a081 / d136 はテスト側の削減余地が 1 秒未満のため未変更。

### 2027-01-02: E2E 4 shard の実測 wall time 確認と duration テーブル再生成

既存のフル web-e2e 成功 run 3 本のログだけで計測した（dispatch なし、ローカル Cargo なし）。

| run | head | Playwright テスト壁 (shard 1/2/3/4) | Full Game | job 壁 (1/2/3/4) | 最長 job |
| --- | --- | --- | ---: | --- | ---: |
| 53312192009 | `858d92904` | 115 / 84 / 138 / 90s | 18s（shard 4） | 130 / 99 / 151 / 123s | 151s |
| 53311206075 | `21b49ff84` | 146 / 126 / 104 / 93s | 18s（shard 4） | 160 / 144 / 121 / 125s | 160s |
| 53222744972 | `6b209b4a6` | 113 / 99 / 131 / 71s | 18s（shard 4） | 126 / 117 / 152 / 98s | 152s |

- 原因: `scripts/e2e-durations.json` の `source_runs` が 2 ファイルだけの選択 run 53315123811 になっており、その run に含まれないファイルは古い値のまま残っていた。2027-01-02 10:04 JST に追加された `a154-paymaster-interrupt-chain` は 80〜86s かかるのにテーブルは 786ms、`a158-culinary-artist-effect` は 62s に対して 5,102ms、既存の `e018-seed-almanac` も 38〜45s に対して 17,309ms だった。旧テーブルのモデル予測は 4 shard とも 82.5s で均等だったが、実測は最長 shard が 138〜146s に伸びていた。
- 変更: `scripts/e2e-durations.json` を最新フル run 53312192009 の 800 ファイル実測で再生成した（run 後に追加された 3 ファイルは既存値、0ms 測定の 2 ファイルはテーブル中央値で補完、803 ファイル）。run より後に変更されたバッチ 27 の D095 / E114 は main の after 実測（2,799 / 4,411ms、source_runs 53316456440 / 53313207954）を保持した。モデル予測（4 shard × 4 worker、Full Game 20s on shard 4）は shard 別テスト合計 368.3 / 368.3 / 368.4 / 288.4s、worker 最大負荷 92.1 / 92.1 / 92.1 / 92.1s、最長列 **92s** で全 shard が揃う。
- バックテスト: 上記 3 run のファイル別実測を各割り当てに当てて再計算すると、最長列は旧テーブル 160 / 170 / 127s → 新テーブル **120 / 115 / 114s**（−25〜32%）。実測 job 壁の最長 151 / 160 / 152s より低い水準になる。runner 間の速度差 ±15% は残る。
- 注意: duration テーブルは full run（`mode=full` の 4 shard 完走）から更新する。選択 run を `--run` に渡すと、その run に含まれないファイルが古い値のまま `source_runs` だけ進むため、追加直後の遅いファイルを未計測のまま残す。

## 2027-01-02 総括

2027-01-02（UTC）にマージした CI/E2E 最適化の before/after を、各節の実測から1か所に集めた節です。個別の計測条件・run URL・検証範囲は各見出し（「2027-01-02: ...」および 2027-01-02 の各仕様節）を参照してください。数値はすべて計測窓の実測、または「見込み」と明記した試算で、窓の長さと単位は行ごとに異なります。

### 水準の基準（変更前の棚卸し）

- 24h 再計測（2027-01-01T05:35Z〜2027-01-02T05:35Z、前日同窓比。#4837 等の変更前を含むため水準確認）: run 2,734 → 2,834（+3.7%）、run 時間合計 6,052.3 → 4,903.8 分（−19.0%）、1 run 平均 2.21 → 1.73 分（−21.8%）、スキップ除外成功率 82.6% → 85.8%、E2E 実行 228 run の平均 5.26 → 3.17 分（−40%）、Rust CI は 5.2 分/run で横ばい、PR critical path は median 6.4 分 / p90 18.2 分（前回 7.1 / 20.0）。
- 12h 棚卸し（2027-01-01T19:27Z〜2027-01-02T07:27Z、1,582 run、job 実時間 3,444.5 分 ≒ 6,890 分/日）: pull_request 2,416.1 分（70.1%）／workflow_dispatch 896.8 分（26.0%）／push 74.0 分（2.1%）／workflow_run 47.7 分（1.4%）／schedule 9.9 分（0.3%）。workflow 別は Rust CI 2,311.0 分（67.1%）、Browser UI E2E 738.1 分（21.4%）、Script test suites 114.0 分、Ledger pre-merge gate 77.5 分、Card and player audits 71.2 分、Pipeline Gates 37.4 分。job 固定費（setup / checkout / cache 等）は 399.9 分（11.6%）。
- 同 12h 窓の時刻分割: #4837 前（19:27〜04:53Z）Rust CI 234 run / 1,833.3 分（平均 7.84 分）、#4838・#4843 後（05:49〜07:27Z）39 run / 233.0 分（平均 5.97 分）。失敗 run の「最初の失敗後の継続実行」は 139.3 → 1.0 分/12h、`M1/M2/M7 seeded performance` は 242.3 分 → 0 分/12h。
- 6h スナップショット（2027-01-01T21:13Z〜2027-01-02T03:13Z、971 run、job 実時間 2,190.8 分）: Rust CI 1,444.6 分（integration 459・unit 407・lint 系 255・benchmark 185.2・その他）、E2E 476.2 分（4 シャード重い run 45 件 / 426.3 分）、workflow_dispatch 526.1 分（24.0%）。

### ワークフロー・ジョブの削減（マージ済み）

| PR | 対象 | before（実測） | after（実測 / 見込み） | 根拠の窓 |
| --- | --- | --- | --- | --- |
| #4837 | `M1/M2/M7 seeded performance` を PR は `perf` ラベル時のみ、main は UTC 4h バケットかつ性能対象パス変更時のみに限定 | PR 実走 36 件 / 99.1 分・`workflow_dispatch` 33 件 / 89.5 分・main push 4 件 / 0 分（合計 73 件 / 188.5 分 / 6h） | PR 分が消失、main バケット実行が最大 2 件 / 約 5 分増で **正味 −95 分/6h 見込み**（約 −380 分/日）。マージ後 main バケット run 53298077106 で 2 分 51 秒の実走と `CI required` success を確認 | 6h（21:13〜03:13Z） |
| #4838 | `split` 1/1 の unit / integration を 1 matrix（`fail-fast: true`）に統合、rustfmt autofix に fmt-only 経路 | 兄弟空走 24 件 / 43.72 分 / 7h（失敗 run 中央値 2.05 分継続）。autofix 30 件 / 67.23 分 / 7h（fmt-only 22 件は平均 2.12 分/件） | 失敗 split run 5 件すべて 8〜17 秒で兄弟キャンセル（中央値 16 秒 ≒ 0.27 分/件）。fmt-only autofix 6 件は平均 0.48 分/件（成功案件の中央値 26 秒、約 −80%） | after 3.1h（05:49〜08:57Z、74 run） |
| #4843 | `split3` 4 シャードを 1 matrix に統合し suite 間 fail-fast、benchmark をテスト系 `needs` で直列化 | suite 間空走 12 件 / 14.6 分 / 8h（失敗 run あたり 1.56 分）、テスト失敗後の benchmark 完走 15 件 / 11.7 分 / 8h | 失敗 run 15 件すべてで兄弟 cancelled、suite 間残余 9.30 分 / 8h（失敗 run あたり 0.62 分）、benchmark 残余 3 件 / 0.95 分 / 8h（失敗 24 run で skipped） | before 8h（21:34〜05:34Z）、after 8h（06:48〜14:51Z） |
| #4912 | #4843 でステップレベルの `RUSTFLAGS` が rust-cache キーを変えた回帰を修正（ジョブ env へ戻す） | integration シャードの build ステップ 31 秒 → 127 秒、緑 split3 の changes→gate 中央値 286 → 368 秒 | 検証 run 53315154280 で build 29 秒、integration シャード 69〜88 秒（回帰窓 191〜204 秒）、unit シャード 82〜94 秒 | 回帰窓 8h / 検証 1 run |
| #4854 | E2E 選択の差分基準を PR merge commit の第 1 親に固定 | web-e2e select 128 run 中 `full` 67 件のうち 22 件（33%）が base 側変更だけの偽 full、`selected` 59 件中 7 件が選択膨張 | 偽 full 解消（汚染 run 53255997981 を第 1 親基準で再実行すると 2 ファイル選択に戻る）。**約 −185 runner 分/日 見込み**、テスト網羅は不変 | 2027-01-01T10:26Z〜2027-01-02T06:52Z |
| #4855 | E2E `workflow_run` の `select` / `build-server` 先頭に API 専用の事前 path ゲート | workflow_run 98 run（稼働 32）で job 実時間 38.1 分 / 12h（build-server 31.7・select 6.5）、browser-ui 実行 0 | 非該当 run は 8〜9 分 / 12h へ（**約 −29〜30 分/12h = −60 分/日 見込み**）。マージ後 2.53h（08:05〜10:37Z）の workflow_run exec は 3 件 / 3.4 分（導入前 32 件 / 9.5h） | before 12h（19:16〜07:16Z） |
| #4859 | PR 系 Python ゲート 3 本のパス限定と重複報告削除 | Ledger gate 77.5 / Card audits 71.2 / Pipeline Gates 37.4 = **186.1 分 / 12h** | 73.9 / 41.9 / 12.3 = **128.1 分 / 12h 見込み**（−58 分/12h ≒ −116 分/日）。マージ後、Ledger gate の skip 経路は 6 秒で success、Pipeline Gates は 8 ブランチ中 3 ブランチ非起動を確認 | 12h（19:27〜07:27Z） |
| #4880 | autofix 再実行に `autofix_pr` 入力を追加し PR の concurrency へ合流・benchmark を skip | autofix 68.0 分/12h（#4838 後は約 15 分見込み）＋ bot 再実行 23 件 / 265.3 job-min（benchmark 23/23 件 62.5 分、古い HEAD の再実行 13 件 113.8 分） | **244.3 → 約 15 分/12h 見込み**（−176〜229 分/12h ≒ −350〜460 分/日）。マージ後 4.5h の bot 起点 7 run / 81.2 分のうち、入力付き 6 件は benchmark skipped、PR run と重なった dispatch は同一 `rust-ci-<PR>` で cancelled | 12h（19:27〜07:27Z）、after 4.5h |
| #4883 | E2E `build-server` に mold リンカと `-Z threads=4` | `cargo build` warm 中央値 54.4 秒（n=135）、cold 62〜82 秒（中央値 67 秒）、build-server 121.8 分/12h の 78% が cargo build | warm 22.6 / 35.9 秒（n=2）、cold 37.6〜64.0 秒（中央値 51.2 秒、n=9）、job warm 32 秒。**約 −23〜35 分/12h ≒ −45〜70 分/日 見込み** | 12.1h（22:30〜10:37Z）＋マージ後実測 |
| #4905 | 閉じた PR / 削除済みブランチの Actions キャッシュを掃除（`cache-prune.yml`） | 使用量 9.67 GiB / 10 GiB（287 件）、うち死んだ ref が 194 件 / 5.17 GiB（52%） | sweep（run 53316546537）で 207 件対象・202 件削除・5.30 GiB 解放 → 一覧 API で 93 件 / 4.58 GiB | 2027-01-02T13:2xZ / 15:19〜15:21Z |
| #4914 | `workflow_run` では actions/cache 保存が既定で読み取り専用になるため `build-server` に `cache-mode: write` | arena PR で `Cache the server` が `cache write denied: token has no writable scopes` で失敗し、4 シャードが `Cache not found` で落ちる | 修正（マージ済み）。次回の arena PR の E2E run で保存・restore を確認する | #4914 |
| #4916 | `scripts/e2e-durations.json` を最新フル run の 800 ファイル実測で再生成 | 選択 run の `source_runs` で未計測ファイルが旧値のまま（a154 80〜86 秒に対し 786ms、a158 62 秒に対し 5,102ms、e018 38〜45 秒に対し 17,309ms）。実測 job 壁の最長 151/160/152 秒 | モデル最長列 92 秒（4 shard 均等）。3 フル run へのバックテストは 160/170/127 秒 → **120/115/114 秒**（−25〜32%） | 既存フル run 3 本 |
| #4885 | E2E `workflow_run` の `HEAD_SHA` と checkout を `github.event.workflow_run.head_sha` に修正 | `github.sha`（main 先端）で差分が空になり、web を触る arena PR でも `mode=none` で shard 0 本、サーバーだけビルド（観測 2.53h で 3 件 / 3.4 分） | 正しく PR head を選択・checkout する（arena web PR で shard が走る分は増えるが正しい動作） | 2027-01-02 の観測 |

### 運用（dispatch 節約ルール）の効果

- 2027-01-02T07:15Z 前後の 6h 比較（`event=workflow_dispatch` のみ）: run 73 → 13（−82.2%）、runner 分 684.8 → 147.2（−78.5%）。前日同時間帯比でも 38 → 13 run（−65.8%）、342.7 → 147.2 分（−57.0%）。
- 削減の主成分は E2E dispatch −224.3 分（26 → 1 run）と Rust CI −250.6 分（41 → 12 run）。同一 SHA・同一 workflow で PR run が先行済みの重複 dispatch は 5 run / 39.8 分 → 1 run / 9.6 分。
- 残った 13 run のうち 11 run / 118.7 分（81%）は `github-actions[bot]` 起点（#4880 マージ前の `rustfmt-autofix` による 1 回の再検証 dispatch）。#4880 のマージ後 4.5h（12:12〜16:45Z）では bot 起点 7 run / 81.2 分で、seeded benchmark は入力付き 6 件すべて skipped、重なった PR run は cancelled。旧ブランチは自分の ci.yml（`autofix_pr` なし）で動くため、リベースまで benchmark 付き fallback dispatch が残る。

### E2E 往復削減バッチ 12〜28（テスト側の短縮）

各バッチは選択 E2E（1/1 shard）の before/after 実測（一部はファイル内 UI フェーズの一時計測）。検証内容・アサーション・`/api/*` 呼び出し回数は不変で、`scripts/e2e-durations.json` を after 値に更新しています。

| バッチ | PR | ファイル | before | after | 削減 | 手法 |
| ---: | --- | --- | ---: | ---: | ---: | --- |
| 12 | #4835 | b145-brushwood-collector | 45.8s | 17.0s | −63% | in-page 集約 |
| 12 | #4835 | e018-seed-almanac | 35.8s | 17.3s | −52% | in-page 集約 |
| 13 | #4840 | c098-cube-cutter | 14.5s | 9.2 / 8.5s | −36〜41% | in-page 集約 |
| 13 | #4840 | a016-fence-payment | 12.5s | 8.6 / 8.0s | −31〜36% | in-page 集約 |
| 14 | #4841 | a017-reclamation-plow | 5.1s | 4.97s 平均 | −2%（subtest 合計 −38%） | in-page 集約 |
| 14 | #4841 | draft-verified | 6.3s | 4.58s 平均 | −27% | in-page 集約 |
| 15 | #4847 | c020-mole-plow | 10.0s | 6.15s 平均 | −39% | in-page 集約 |
| 15 | #4847 | d099-final-harvest | 9.5s | 6.61s 平均 | −31% | in-page 集約 |
| 16 | #4853 | c112-thresher-web-verification | 12.85s | 5.80s 平均 | −42%（表中央値比） | in-page ＋ seed ヒント |
| 16 | #4853 | draft-resume | 8.78s | 4.01s 平均 | −36%（表中央値比） | in-page ＋ サブテスト並列 |
| 17 | #4863 | c153-pattern-maker | seed 走査 2.9s | 2.3s（17 → 1 seed） | ファイル合計は runner 変動 | seed ヒント |
| 17 | #4863 | c144-external-verification | drive 2 回 2.0s | 1.6s（2 → 1 drive） | 同上 | seed ヒント |
| 18 | #4875 | a164 / d132 / anytime-window-batch | 表 7,505 / 6,299 / 7,278ms | 4,700 / 5,022 / 6,405ms | seed ヒント余地なし（seed=1 初回成功、表更新のみ） | 計測のみ |
| 19 | #4879 | a158-culinary-artist-effect | 36,034ms | 5,102ms | −86%（−30.9s） | seed ヒント |
| 19 | #4879 | a132-publican | 5,106ms | 3,566ms | −30% | seed ヒント |
| 20 | #4882 | e114-web | 7,276ms | 6,366ms | 走査 34 → 1 seed | seed ヒント |
| 20 | #4882 | a094-lazy-sowman-verification | 3,501ms | 3,847ms（runner 変動） | 走査 5/1 → 1 seed | seed ヒント |
| 21 | #4890 | c016-field-fences | 7,974ms | 3,016ms | −62% | in-page 集約＋ページ共有 |
| 21 | #4890 | c015-trellis | 8,072ms | 3,842ms | −52% | in-page 集約＋ページ共有 |
| 22 | #4895 | d003-furrows | 9,759ms | 6,724ms | −31% | in-page 集約 |
| 22 | #4895 | d113-food-merchant | 9,045ms | 6,536ms | −28% | in-page 集約・reload 削減 |
| 23 | #4897 | d089-stablehand-web | UI フェーズ 1,921ms | 692ms | −64%（ファイル合計は runner 変動内） | in-page・reload 削減 |
| 24 | #4901 | e157-usufructuary | 9,637ms | 5,793ms | −40% | seed ヒント |
| 24 | #4901 | e056-roman-pot | 7,020ms | 3,121ms | −56% | ページ共有 |
| 25 | #4907 | d061-bale-of-straw | UI 4,427ms / ファイル 7,610ms | UI 3,235ms / 7,060ms | −27% | in-page 集約 |
| 25 | #4907 | d121-d123-renovation | UI 3,754ms / ファイル 7,015ms | UI 2,809ms / 6,226ms | −25% | in-page 集約 |
| 26 | #4910 | c089-stable-master | 6,912ms | 5,041ms | −27% | ページ共有 |
| 26 | #4910 | d121-d123-renovation | 5,957ms | 4,352ms | −27% | ページ共有 |
| 27 | #4913 | d095-site-manager | 4,360ms | 2,799ms | −36% | ページ共有 |
| 27 | #4913 | e114-web | 5,966ms | 4,411ms | −26% | ページ共有 |
| 28 | #4917 | c139-harvest-feeding-choice | 8,090ms | 6,826ms（最終 HEAD 単独 4,605ms） | −16%（−1,264ms） | ページ共有＋in-page 集約 |

- バッチ 18 の 3 本とバッチ 23 の d044-d045 は削減が見込めないと判断して変更なし（d044-d045 はファイル全体で −9% のため元に戻した）。バッチ 26〜28 で上位の独立ファイル候補は一巡し、残る上位は共有ヘルパー経由の API 駆動（card-batch1-web、d047-d055 など）で、テスト内 UI 往復の削減余地は小さい。

### 削減余地なし・見送りと残るコスト

- **Rust CI オーケストレーション（P6）は削減余地なし**: ジョブ間待ちは中央値 2〜4 秒、`changes` 平均 15.0 秒（うち整形チェック 5.3 秒）、重複ステップ固定費 9.4 秒/job。`cleanup-unit-archive` の gate 統合（#4893）は runner 実時間がほぼ横ばいのためクローズ。
- **E2E フォント固定費（P4）は大半が既に解消済み**: 12h の shard 実行 302 件で合計 32.85 分・平均 6.5 秒のうち、10 秒以上の 28 件（20.8 分）は旧ステップ（APT で 61.2MB を取得し 1 件 840 秒）で、現行 main は 2〜4 秒。残る 2 点（curl 並列化・apt フォールバックと絵文字フォントの timeout）を #4858 で修正。
- **build-server の下限**: 実ビルド 138 件中 135 件（97.8%）が rust-cache ヒットで、残りは PR head ごと 1 回のワークスペースクレートのコンパイル＋リンク（#4883 後の暖機で約 23〜36 秒）。キャッシュ改善の余地はほぼない。
- **残る最大の塊は Rust CI のテスト本体（integration + unit）と E2E 4 shard、次いで計測用 dispatch**。失敗 run の赤コスト（6h の 441.1 分）は fail-fast の後退ではなく、テスト段階で赤くなる PR の件数による。
- 計測上の注意: run 時間（run wall）・job 実時間（runner 分）・課金の 1 分切り上げは別指標。窓が改善 PR と交差するときは時刻でセグメント分けする。`e2e-durations.json` の全体再生成はフル run の実測から行う（選択 run では未計測ファイルの旧値が残る）。
