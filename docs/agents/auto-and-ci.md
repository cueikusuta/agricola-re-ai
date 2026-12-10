# 自動実行時の確認省略範囲 & PR検証のActions逃がし詳細

## 自動実行時の確認省略範囲（旧第17項）
ユーザーが当該タスクで `auto` 等の自動実行を指示した場合、次の操作は対象タスク（1 Issue = 1目的 = 1ブランチ = 1PR）の範囲内で**チャットでの都度確認を省いて進めてよい**。ただし、この文書だけでアプリ・サンドボックス・GitHubの権限や承認が付与されるわけではない。

- **初期カレントディレクトリ**: シェルの `PWD` はこのリポジトリ直下。コマンドの頭に `cd <絶対パス> &&` を付けない（不要かつ承認要求の原因）。別ディレクトリは `--manifest-path` 等で指定する。
- **ローカル検証**: `cargo fmt` / `cargo clippy` / `cargo test`、`node --check`、feature ブランチでの `git add` / `git commit`。
- **リモート**: feature ブランチへの push（`git push -u origin <branch>` 形式）、`gh pr create` / `gh issue create` / `gh pr comment`。`main` や他セッションのブランチへは push しない。
- **開発依存**: Playwright スモーク用の `npm install --ignore-scripts --no-audit --no-fund`。
- **一時ファイル**: 当該タスク自身が生成した識別可能な一時ファイル（`target/` 内該当物など）の作成・削除のみ。他タスクの生成物や共有ディレクトリの一括削除は行わない。PR差分に含めない。
- **承認フロー**: アプリ・サンドボックス・GitHub が承認を要求した場合は正規フローに従う。拒否された場合は回避・迂回せず事実と理由を記録して独立実行可能な作業へ進む。
- **引き続き禁止**: `main` への直接コミット、force push、`git reset --hard`、`git clean -fd`、他セッションの作業ブランチの変更・上書き、外部サービスへの無断送信、秘密情報の読み出し・掲載。

## PR検証のActions逃がし（旧第18項・2026-11-17）
- PR作成時の検証は GitHub Actions を主体とし、ローカル実行は対象を絞る。
- ワーカーのローカル実行範囲:
  - `cargo fmt --check`
  - `cargo clippy --all-targets --all-features --locked -- -D warnings`
  - 自分が追加・変更したテスト（`cargo test --lib <カードID または 変更モジュール>`）
  - プール数・MCTSダイジェストを動かした場合に限り `cargo test --test m6_verified_pool` と `cargo test --lib mcts::tests::sample_game_distribution_digest_is_stable` を追加実行。
- **`cargo test --locked` の全件実行はローカル必須としない**（`ci.yml` の `cargo test` と `pipeline-gates.yml` のPythonゲート3本が全PRで実行）。
- PR本文のゲート欄・レビュー・マージ判断はローカル測定値ではなく **Actionsのチェック名・結論・run URL（対象HEAD SHAのcheck-runs）** を根拠とし、レビュー時のローカル全件再実行は行わない。
- Actions が赤い場合は失敗ジョブの失敗箇所ログのみ確認して修正・pushする。詳細は `docs/ci-performance.md` の「PR検証のActions逃がし」節。`Mode-wide Simulator Verification` / `G0 gate` など main 統合時の大量検証は [`docs/agents/ai-experiments.md`](ai-experiments.md) を維持。
