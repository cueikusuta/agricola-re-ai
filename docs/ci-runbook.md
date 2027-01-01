# CI 赤チェック対応 runbook

PR で赤いチェックが出たときに「どのチェックか → 何をすればよいか」を引くための 1 ページです。workflow の正本は `.github/workflows/*.yml`、実行条件の一覧は [ci-performance.md](ci-performance.md) を参照してください。

## 最初に見ること

1. PR の必須チェックは `ci.yml` の集約チェック `CI required` と `Ledger pre-merge gate` です。まず `CI required` のログで `did not pass` と出ている失敗 job 名を特定し、下の表の該当行へ進みます。`Ledger pre-merge gate` が赤い場合は台帳側の差分なので、その行を先に確認します。
2. 失敗 job のログで最初のエラー行を読みます。**再実行（Rerun）はフレークと確認できたときだけ**にし、修正は新しいコミットを push して新しい HEAD で緑を待ちます。
3. ワーカー・レビュー担当はローカルで `cargo` / `rustc` を実行しません（[AGENTS.md](../AGENTS.md) 第18項）。ローカルで実行してよいのは Python と node の軽量テストです。
4. `skipped` は失敗ではありません（トポロジで省略された job、docs のみの PR、Web 関連パスを触らない PR のブラウザ検証など）。`cancelled` は concurrency で新しい push に置き換えられた結果なので、最新 HEAD の run が走っていれば対応不要です。

## 赤いチェック → やること

| チェック名（job 名） | workflow | 原因の見分け | やること |
| --- | --- | --- | --- |
| `CI required` | Rust CI（`ci.yml`） | ログに `... did not pass` で失敗 job 名が出る | その job の行へ。`CI required` 自体の中身は集約だけ |
| `Detect changed files` | Rust CI | 変更判定・`plan-build` のエラー | ログの Python エラーを読み、`ci_adaptive_shards.py` の入力不備ならコード修正。単発失敗なら再実行 |
| `Detect changed files`（整形チェック） | Rust CI（`ci.yml` の `changes` ジョブ内 `Check Rust formatting` ステップ） | ログに `::error title=rustfmt diff::` が出て失敗。この場合 `lint` は走るが重いジョブ（unit / integration / benchmark）は起動しない | すぐ直さず **Rustfmt autofix を待つ**。`lint` も同じ整形違反で失敗し、同じ run の `rustfmt autofix` ジョブが同じ HEAD へ `chore(fmt): apply rustfmt` を push する（新しい HEAD で CI が再実行される）。autofix が動かない（HEAD が既に進んだ・fork・権限不足等）ときだけ手元で `cargo fmt --all` して push。docs-only PR では整形ステップが skip されこのジョブは success |
| `rustfmt & clippy`（rustfmt 側） | Rust CI | ログの `Check Rust formatting` ステップが失敗（`rustfmt fast check` が通った後にここで落ちるのは稀） | すぐ直さず **Rustfmt autofix を待つ**。`ci.yml` の lint 失敗時に同じ run の `rustfmt autofix` ジョブが同じ HEAD へ `chore(fmt): apply rustfmt` を push する（新しい HEAD で CI が再実行される）。autofix が動かない（HEAD が既に進んだ・fork・権限不足等）ときだけ手元で `cargo fmt --all` して push |
| `rustfmt & clippy`（clippy 側） | Rust CI | ログの `cargo clippy --locked --all-targets --all-features -- -D warnings` ステップが失敗 | 警告箇所を修正して push。機械適用可能な指摘だけまとめて直すなら opt-in の `gh workflow run rustfmt-autofix.yml --ref <branch> -f apply_clippy_fixes=true`（bot が `chore(clippy): apply clippy fixes` を push） |
| `cargo test (unit 1/2)` / `cargo test (unit 2/2)` | Rust CI | `--lib` の失敗テスト名がログに出る | 失敗テスト名を確認して修正し push。`split3` では `slice` 2 シャード（`1/2`・`2/2`）、`split` と main push は `1/1`。`single` トポロジのときは `cargo test` の 1 job になる（`CI_ALLOW_SPLIT_BUILD=false` の明示時のみ） |
| `cargo test (integration 1/2)` / `cargo test (integration 2/2)` | Rust CI | 該当シャードの統合テスト失敗 | ログの失敗テスト名（`--test` / `--bin`）と期待値の差分を修正。`split3` が 2 シャード（`1/2`・`2/2`）、`split` は 1 シャード（`1/1`）。main push と `single` では実行しない。シャード番号は再実行でずれることがあるので名前で追う |
| `cargo test`（`single` トポロジ時のみ） | Rust CI | `CI_ALLOW_SPLIT_BUILD=false` で `single` が選ばれ、全テストを 1 job で実行して失敗 | 上記 unit / integration と同じ原因。`split` に戻せば job 名は変わる |
| `M1/M2/M7 seeded performance` | Rust CI | ベンチマークの失敗・数値逸脱 | 固定 seed の再現テストなので、ログのどの seed / 指標が外れたかを確認し、テストかベンチの期待値を修正。docs / tests-only 変更では skipped が正常 |
| `Python unittest discovery` | Script test suites | ログの `FAIL:` / `ERROR:` のモジュール名、または収集エラー | 該当モジュールを `python -m unittest tests.test_<name> -v` で再現して修正。収集エラーは「scripts 配下に test_*.py」「tests のサブディレクトリ」「テスト 0 件」「全体 40 件未満」のいずれか |
| `Pipeline gates (spec/catalog/blockers)` | Pipeline Gates | ステップ名で判別: `BGA card spec contract (chapter gate: errors must be empty)` / `Blocked-card register stays fail closed` / `Card catalog audit` / `Card catalog and blocker unit tests` | それぞれ `python scripts/validate_bga_card_specs.py`、`python scripts/card_verification_blockers.py`、`python scripts/validate_card_catalog.py`、`python -m unittest discover -s tests -p test_card_catalog_validator.py`（+ `test_card_verification_blockers.py`）で再現して直す。PR の Python validator の単一所有者なので、ここが赤いときは他の validator workflow を探さない |
| `Player fields and card reachability audits` | Card and player audits | ステップ名で判別: `Player fields must match the allowlist` / `Card reachability has no new duplicate definitions` / `Card status drift unit tests` | 該当スクリプト（`python scripts/check_player_model_growth.py --strict` / `python scripts/audit_card_reachability.py --check` / `python scripts/card_status_drift.py`）と unittest をローカルで再現。`Report ledger vs code-evidence drift` と `Report sync_card_ledger status` は report-only（`continue-on-error`）なので赤くならない |
| `bga-spec-contract` | BGA Card Spec Contract | main push・`merge_group` 側で spec validator と builder 再現テスト。PR では起動しない（PR の spec validator は Pipeline Gates、`test_bga_card_specs_builder.py` は Script test suites が実行） | `python -m unittest discover -s tests -p test_bga_card_specs_builder.py -v` を再現 |
| `check`（表示名 `Card Japanese Effect Labels`） | Card Japanese Effect Labels | `node tests/test_card_effect_labels.cjs` の失敗 | `node tests/test_card_effect_labels.cjs` をローカルで実行し、`web/index.html` のラベル定義を直す |
| `Browser UI E2E + Full Game` | Browser UI E2E + Full Game | 赤い場合と skipped の場合を分ける | 赤いとき: Playwright / `node --test` の失敗シナリオをログで確認。既知の reload 直後フレーク（#4211 で修正済み）なら 1 回だけ `gh run rerun <run-id> --failed`。PR が Web 関連パス（`web/**`・`src/web.rs`・`src/web/**` のうち `!src/web/tests.rs` を除く・`tests/e2e/**`・`package.json`・workflow）を変更し、かつ draft でないときに自動で実行される。main への merge push では自動実行しないため、main の Web 挙動をマージ直後に確認する場合は `gh workflow run web-e2e.yml --ref main` を手動 dispatch する（夜間は `nightly-gates-fallback.yml` から実行される）。draft 中の push は job を skip し runner を使わず、PR を ready にすると `ready_for_review` でその時点の HEAD が実行される。同一 PR への連続 push は先行 run をキャンセルするため、最新 HEAD の run だけを確認する。paths に一致しない PR では起動せず、draft のまま検証が必要なら手動 dispatch する。`src/engine.rs`・`src/returning_home.rs`・`scripts/check_web_decision_types.py` など共有経路のみの変更は自動対象外だが、Web の本人選択や実ブラウザ受入が明示された PR は **main を取り込んでから** `gh workflow run web-e2e.yml --ref <branch>` を dispatch する（階層化前に作られたブランチは旧 workflow も起動するため）。PR では `Select E2E tests` ジョブの選択結果に従い、`mode=full` なら 4 shard + Full Game、`mode=selected` なら影響するテストだけを 1 shard で実行する（`mode=none` は shard ジョブなし）。失敗時は該当 shard のジョブ（`Browser UI E2E + Full Game (N/M)`）のログと `Select E2E tests` の選択理由を確認し、起動した全ジョブの成功を確認する。いずれも run の `head_sha` が対象ブランチ HEAD と一致し、E2E スモーク（と全件時の Full Game）が全成功した記録を最新 HEAD で確認する。push 後は再実行する。古い SHA の成功を流用しない |
| `Ledger pre-merge gate`（job 名 `ledger-premerge-gate`） | Ledger pre-merge gate | ログと step summary の `rc`。`1` は台帳 drift、`2` は checker/scope 異常・base 進行・未実行 | 必須チェック。`1` なら台帳を同期して push（`python3 scripts/sync_card_ledger.py`）。`2` なら step summary の理由を確認し、base が進んでいれば base を取り込んで再実行。正当な上書きは `ledger-sync:override` ラベルと `vars.LEDGER_OVERRIDE_ACTORS` の対象者だけが行える。`vars.LEDGER_PRE_MERGE_REQUIRED=true` のとき required モード、未設定時は report モード |
| `Ledger override check` | Ledger gate override | override ラベル・コメント・base 変更のイベント後に、required 名 `Ledger pre-merge gate` の check run を再評価するジョブが失敗 | 必須チェックではない（report モードでは skip）。ログの override 判定（対象者・ラベル・ゲート rc）を確認し、override が無効なら台帳を直して push。Check run を書けなかった場合はログの identity 照合エラーを確認 |
| `ledger-check` | Ledger Daily Check | main の日次 read-only チェック失敗。`rc=1` は drift、`rc>1` は checker error | PR の必須チェックではない。期間内にマージされた台帳変更を確認し、`python3 scripts/sync_card_ledger.py --check` をローカルで再現して直す。自動では再実行されず、schedule は現在不発のため `nightly-gates-fallback` からの `workflow_dispatch` が主経路 |
| `resolve autofix target` / `rustfmt autofix` / `clippy autofix (opt-in)` | Rustfmt autofix | `ci.yml` の lint 失敗後に呼ばれる autofix が失敗 | 必須チェックではない。同じ HEAD で失敗が続く、または autofix が何もせず終わる場合はログの `resolve` 判定（head 不一致・デフォルトブランチ）を確認し、必要なら手元で fmt / clippy を直して push |
| `report` | Card implementation report | main push 後のレポート生成失敗 | PR の必須チェックではない。ログの `--check-reports --check` の差分を確認し、`python3 scripts/card_impl_diff.py --check` を再現 |
| Docs link audit（report-only, non-blocking） | Pipeline Gates | ステップは `continue-on-error` のため、指摘があってもCIは赤くならない | PR で `issues: N` が出たら `python3 scripts/check_docs_links.py` を実行し、新規の切れを修正する。過去の監査・スナップショット文書は `scripts/docs_link_allowlist.json` の理由を確認 |

## チェックではない失敗

- **`action_required` / 承認待ち**: bot や fork からの push で `pull_request` の run が承認待ちになった状態。PR のプルダウンから承認するか、次の push を待つ（`RUSTFMT_AUTOFIX_TOKEN` 設定時は通常イベントで走る）。
- **`cancelled`**: `concurrency`（`cancel-in-progress: true`）で同じ PR / ref の新しい run に置き換えられた状態。最新 HEAD の run が走っていれば対応不要。
- **`skipped`**: docs のみで Rust ジョブが省略、`split` / `split3` で `cargo test` が省略、PR が Web 関連パスを触らずブラウザ検証が起動しない、など設計どおりのスキップ。再実行しない。
- **flaky の判定**: 同じ SHA の再実行で同じ失敗が再現するか、ログに既知のフレーク（Playwright の reload 直後など）が出ているかを確認。再実行は 1 回までとし、直らなければコードかテストを直す。
