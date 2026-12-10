# Agent instructions

## コア規約（常時適用）
1. ルールの正本は2016年改訂版Lookout公式ルール。基本設計の正本は `docs/design.md`、M7-C以降の工程・AI評価の正本は `docs/roadmap-m7-onward.md`。既存コード・最新PRと文書に相違があれば旧記述を鵜呑みにせず報告する。
2. 1 Issue = 1 ブランチ = 1 PR。全PRに実装内容・テスト結果（Actions check-runs）・曖昧なルール・公式典拠を記す。
3. ルール解釈不明時は推測しない。該当規則のページ・選択肢・影響をIssueに残し、人間の決定待ち。
4. 履歴上のM1制約を現在の機能禁止と誤解しない（現在はM7統合済み）。**Side Job の非実装方針のみ継続**。
5. 追加スペースは初期OFF、ONで2人用4択を排他処理、林の貯蓄は非選択時も維持する。
6. 公式PDF・カード画像・カード原文データを入れない。自作コードと自分の言葉による説明のみ。ライセンスファイルは作成しない。
7. ルールエンジンからAI・細部決定ポリシーを独立させ、AI観測から未公開カードと内部シードを排除する。
8. PR検証は Actions 主体（ローカルは `cargo fmt --check` / `clippy` / 変更対象の単体テストに絞る）。大量シミュレーション・自己対戦・AI比較は原則 GitHub Actions 標準CPUランナーで実行する。
9. シェルの初期 `PWD` はリポジトリ直下。コマンド先頭に不要な `cd <絶対パス> &&` を付けない。`main` 直接コミット・force push・`git reset --hard`・`git clean -fd`・他セッションブランチ上書き・秘密情報露出は禁止。

## 自動省エネ規約（トークン・コンテキスト保護）
1. **出力圧縮（`gh` / `git` / テスト）**:
   - PR・CI状況の確認はまず `python scripts/pr_brief.py`（または `gh ... --json <最小項目>`）を使う。`gh pr view` の全コメント・CIログ全文・未絞込の巨大 `git diff` を貼らない。
2. **部分読みと探索除外**:
   - `src/card_events.rs`（約490 KB）・`src/engine.rs`（約280 KB）・`docs/design.md`・`docs/roadmap-m7-onward.md`・`PROGRESS.md` 等の大型ファイルは全文読まず、`rg -n` で行番号を特定してから必要行だけ読む。
   - `.worktrees/`・`target/`・`artifacts/` は明示指示がない限り走査しない。不要な worktree を増やさない。
3. **画像上限**: `view_image` は原則1回 **1〜2枚** まで（一括並列読み込み禁止）。
4. **ポーリング禁止**: CI待ちやコマンド待機を複数ターンの `sleep` / `wait` で刻まない。1コマンド（`gh pr checks --watch` 等）で結果要約のみ受ける。
5. **サブエージェント損益基準**:
   - 1〜2ファイルの局所修正や親に文脈がある続き作業は**親で直接実行**する（起動コスト節約）。
   - **複数PRの一括処理（1 PR = 1サブエージェント）**・**大規模探索/長ログ調査**・**独立レビュー**のみサブエージェントに隔離し、親へは10行以内の要約だけ戻す。

## 役割別・詳細規約（該当タスク時のみ開く）
- 自動実行時の確認省略範囲 & PR検証のActions逃がし詳細（旧第17〜18項）：[`docs/agents/auto-and-ci.md`](docs/agents/auto-and-ci.md)
- AI実験・大量試合運用（旧第10〜13項）：[`docs/agents/ai-experiments.md`](docs/agents/ai-experiments.md)
- 独立レビュー・再レビュー（旧第14〜16項）：[`docs/agents/reviewer.md`](docs/agents/reviewer.md)
- カード実装供給・複数カードバッチ方針（Issue #530・旧第19項）：[`docs/agents/operations-policy.md`](docs/agents/operations-policy.md)
- レーンBカード量産ワーカー最小規則：[`docs/agents/card-worker.md`](docs/agents/card-worker.md)
