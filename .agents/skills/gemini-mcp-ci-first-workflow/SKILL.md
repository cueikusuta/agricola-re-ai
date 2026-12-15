---
name: gemini-mcp-ci-first-workflow
description: >
  Web Gemini (Neon) およびローカル開発エージェントが gemini-local-dev-mcp（Tailscale Funnel 経由）を
  使って Rust 等リポジトリを複数セッション・複数サブエージェントで連続並列実行する際の再発防止スキル。
  worktree でのローカル cargo check/clippy/test によるクライアント HTTP タイムアウト切断（URL_UNREACHABLE /
  CONNECTION_CLOSED）を防ぎ、GitHub Actions への検証完全委譲、誤停止回避（server_status 疎通確認）、
  バッチ実行・task_id 分離を徹底したいときに使う。
---

# Gemini MCP CI-First Workflow

`gemini-local-dev-mcp` 経由で複数セッション・複数サブエージェントを止めずに連続稼働させるための運用手順。

## 背景と原則

- ローカル PC の MCP サーバー（`server.py`）が正常稼働していても、1回のツール呼び出しが **約 45〜60 秒** を超えると、Web Gemini 側の MCP HTTP クライアントが先にタイムアウトして接続を閉じ、`URL_UNREACHABLE` / `CONNECTION_CLOSED` を返す。
- 特に新規 `git worktree` は `target/` が空（cold build）であり、同 PC 上で他エージェント（HermesAgent 等）が並列ビルドしていると、`cargo check --lib` 1回でも 60 秒を超過しやすい。
- **解決策**: ローカル MCP では **30 秒以内で確実に終わる軽量操作だけ** を行い、コンパイル・clippy・テストは **GitHub Actions に完全委譲** する。

---

## 1. ローカル実行の禁止リストと許可リスト

### 禁止（MCP 経由では実行しない）

- `cargo check` / `cargo clippy` / `cargo test` / `cargo build` / `cargo doc`（`--lib` や単体テスト指定を含む）
- `edit_and_verify` の `verify_commands` に上記 `cargo` ビルド系コマンドを入れること
- `run_batch` / `run_pipeline` で `timeout_sec > 45` を前提とする長時間コマンドを回すこと
- 同一 PR の `gh pr checks` を数秒おきに連打するタイトポーリング

### 許可（すべて数秒〜30秒以内・`timeout_sec: 30` 以下を明示）

- 調査・編集: `workspace_summary` / `search_batch` / `read_batch` / `edit_and_verify` / `git_inspect`
- フォーマット確認・整形: `cargo fmt --all` / `cargo fmt --all -- --check` / `rustfmt --edition 2021 --check <files>`
- 軽量構文チェック: `python -m py_compile <files>` / `node --check <files>`
- Git / GitHub 操作: `git_worktree_create` / `git_commit_push_pr` / `gh pr checks <PR>` / `gh run list --branch <branch> --limit 5` / `gh run view <run_id> --log-failed`

---

## 2. 標準ワークフロー（CI-First ループ）

1. **セッション開始（1回のみ）**
   - `workspace_summary` で構成を確認する（繰り返し呼ばない）。
   - サブエージェント／Issue ごとに一意の `task_id`（例: `issue-772`, `pr-1345`）を決め、全ツール呼び出しへ渡す。
2. **Worktree 分離（1 Issue = 1 worktree = 1 branch = 1 PR）**
   - `git_worktree_create` で独立 worktree を作成する。複数サブエージェントが同じ worktree / ブランチへ同時書き込みしない。
3. **バッチ調査**
   - `search_batch`（最大 20 クエリ、`context_lines` は `0..3`）と `read_batch`（最大 20 ファイル）で往復回数を圧縮する。
4. **バッチ編集 + フォーマット確認**
   - `edit_and_verify`（最大 50 件）で変更を一括適用する。
     - 新規作成・全体書き換えは `op: "write"` + `content` を使う。
     - 部分置換は `op: "replace"` + 非空の正確な `old_text` + `new_text` を使う（`old_text` を空にしない）。
   - `verify_commands` は `["cargo fmt --all"]` または `["cargo fmt --all -- --check"]` のみ（`cargo check` 等を入れない）。
5. **プッシュ前 10 秒セルフチェック（ローカルビルド代替）**
   - **Rust Edition 2021 制約**: `if let ... && ...`（let-chain は Rust 2024 のみ）を使わない。
   - **インポート・モジュール登録**: `BTreeMap` 等の import 漏れ、`src/lib.rs` / `mod.rs` の `pub mod` 登録漏れがないか確認する。
   - **Clippy 頻出警告**: 大きな enum variant（例: `PendingDecision`）は `Box<...>` で囲んで `clippy::large_enum_variant` を避け、未使用 import / 変数を残さない。
   - **既存データ互換（`agricola-re-ai` 等の場合）**: 永続化・ハッシュ対象構造体へ追加する新規フィールドには `#[serde(default, skip_serializing_if = "...")]` を付与し、`LOG_VERSION` / state_hash / MCTS ダイジェスト互換を保つ。生成ファイルの改行コード（LF）を崩さない。
6. **コミット・プッシュ・PR 作成**
   - `git_commit_push_pr` でコミット・プッシュ・PR 作成を 1 往復で終える。
7. **GitHub Actions による検証と修正（並列インターリーブ）**
   - CI 待ちの間は別 Issue / 別 worktree の実装を進め、複数 PR の CI 状況を 1 回の `run_batch`（`gh pr checks`）でまとめて確認する。
   - 赤いジョブがあれば `gh run view <run_id> --log-failed` で失敗箇所だけ取得し、1 回の `edit_and_verify`（`cargo fmt --all -- --check` のみ）→ push で緑化する。
   - PR 本文・完了報告のゲート欄には、ローカル推測値ではなく **GitHub Actions のチェック名・結論・run URL** を記録する。

---

## 3. `URL_UNREACHABLE` / `CONNECTION_CLOSED` 時の復旧手順（誤停止防止）

`URL_UNREACHABLE` または `CONNECTION_CLOSED` が 1 回返っても、**即座に「MCP サーバー停止」と判断して全タスクを止めてはならない**。多くは単発のクライアントタイムアウト切断であり、サーバー本体は稼働継続している。

### 手順

1. **軽量疎通確認を 1 回だけ実行する**
   - `server_status(include_task_summary=False)` を呼ぶ。
2. **応答が返り、`paused: false` の場合（サーバーは生きている）**
   - 人間に再起動を求めず、そのまま続行する。
   - 直前作業の worktree を `git_inspect` で確認する（多くの場合、ファイル編集は既にディスクへ保存済み）。
   - 直前に実行していた重いコマンド（`cargo check` 等）を破棄し、CI-First フローへ切り替えてコミット・プッシュする。
3. **人間へ停止報告してよい条件（以下のいずれかのみ）**
   - `server_status(include_task_summary=False)` 自体も `URL_UNREACHABLE` / `CONNECTION_CLOSED` で失敗した（軽負荷でも本当に不通）。
   - `server_status` が `paused: true` を返した（`pause_reason` と `resume_condition`、完了済み範囲、残作業を明記して報告する）。
   - 認証要求・CAPTCHA・ブロック画面が発生した（自動回避せず全停止して人間へ報告する）。

---

## 4. 複数セッション・サブエージェント運用の目安

- **1 タスクあたり往復回数**: 10 往復以内を目標にする（バッチツール優先）。
- **コマンドタイムアウト**: `run_batch` は原則 `timeout_sec: 30` を指定し、長引く処理は CI へ逃がす。
- **未完了の扱い**: 失敗を成功と報告しない。未実行・CI 実行中のチェックはそのまま明記する。
