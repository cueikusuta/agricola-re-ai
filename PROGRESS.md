# Freebuff — 10-7ドラフトの期限強制（仮置き）とハーネス記録

- ブランチ `feat/freebuff-draft-harness`（基点 `origin/main` = `c019be0`）。PRは作成まで・マージしない。
  成果物: `src/draft.rs`、`src/eval_harness.rs`、`src/bin/eval_harness.rs`、`tests/m11_draft.rs`、
  `tests/eval_harness_smoke.rs`、`scripts/eval_report.py`、`docs/draft-protocol-m11.md` §12、
  `docs/rule-decisions.md`、`docs/ai-evaluation-design.md`、`result-freebuff-draft-harness.md`。
- 着手前: 10-7の手順と`eval_harness`からの実行は実装済み（`fixture_4p`で機能検証）。
  欠けていたのは期限超過の扱いのみ（`draft_pick_budget_enforced=false`固定）。
- 実装: `DraftTimeout`/`DraftAction::TimeoutPick`/`DraftState::commit_timeout_pick`と
  `DraftRuleset.decision_time_limit_ms`。ハーネスは`--draft-pick-budget-ms N`で1ピック期限を強制し、
  超過時は合法手で続行して`pick_timeout_count`と`DraftState.timeouts`に記録する仮置き。
- 検証: fmt / clippy / draft・harness系テスト、Actions 全チェック pass（PR #678）。正式な時間切れ規定は人間の決定待ち。
- 再開はこの節から。

---

# PROGRESS

作業現在地の記録。各タスクの進捗・コミット・次の作業を残す。

## research/qwen-ai-eval-design — 対戦AI評価基盤 設計書（2026-11-20 開始）

- 目的: `docs/ai-evaluation-design.md` を新規作成（成果物は本文書1つ）。既存コード・データは変更しない。
- 前提: 物差しは辞書式「首位率→期待順位」／探索・学習報酬は得点差／自損妨害なし／最終形は4人戦・10-7ドラフト／PUCT prior_temperature=6 標準。
- ブランチ: `research/qwen-ai-eval-design`（base: `origin/main` 9bbce14）。章ごとに commit + push。PRは作成まで（マージ禁止）。
- 正本参照: `AGENTS.md` / `docs/design.md` / `docs/roadmap-m7-onward.md`。

| 章 | 内容 | 状態 | commit |
|---|---|---|---|
| 1 | 目的・範囲・前提 | 完了 | b6f021d |
| 2 | 自己対戦の回し方 | 完了 | ad188f7 |
| 3 | 評価指標の定義と集計・優劣判定 | 完了 | f63ceee |
| 4 | 10-7ドラフトの評価 | 完了 | 0a7062c |
| 5 | 計測の記録形式 | 完了 | 9e68a6a |
| 6 | 未決定の一覧 | 完了 | （このコミット） |

- PR: 未作成。
- 次の作業: 第4章（10-7ドラフトの評価）を書く。
- 自己レビュー時の修正予定: 第1章「ルール engines」→「ルールエンジン」、第2章「学習Data」→「学習データ」、第3章§3.1表の「§3.6 の10秒観測」→「§3.5」（表記ゆれ・相互参照）。