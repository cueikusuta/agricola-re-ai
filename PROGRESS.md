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
## docs/deepai-test-audit-deck-b — B帯54枚のテスト網羅性監査（文書のみ）

- **目的**: 現在の main で Rust 実装済みの B帯54枚について、カード定義（`src/cards/*.rs`）・イベント配線（`src/card_events.rs` / `src/engine.rs`）・`src/cards/` 単体テスト・`tests/` 統合テスト・`data/bga-card-tests/` テスト契約の5点を突き合わせ、発動・非発動・コスト・前提条件・人数制限・境界条件のテスト抜け漏れを監査し、`docs/audit/deepai-test-audit-deck-b.md` にまとめる。ソースと `data/` は変更しない。1タスク＝1PR、マージしない。
- **現在地**: 対象54枚の実測（`extract_implemented_card_ids` ＋収穫3枚、台帳の `implementation_status` は不使用）を確定し、5点突合の抽出スクリプトを書いている。基準コミットは main `2cd95f77`。
- **次の一歩**: 抽出結果（定義・契約ケース・Rustテスト関数名）からカードごとの判定表を作り、不足の種類（シナリオなし／境界なし／前提条件なし等）と優先度を付けて文書化する。Pythonゲート3本を確認して push/PR。

### 結果（2026-11-21 完了）

- 成果物: `docs/audit/deepai-test-audit-deck-b.md`（新規、文書のみ。ソースと `data/` は変更なし）。
- 分類内訳（54枚）: 十分22／部分的6／単体のみ15／単体（発動経路）6／単体のみ（薄い）4／Rustテストなし1（B162）。
- 主な指摘: (1) B162 は契約3ケースのみで Rust テスト皆無。(2) ラウンド開始発動の B057・B118・B107・B114 と収穫発動の B050・B061 は本番経路（`Game::start_round` / 実際の収穫）を通す統合テストがなく、配線確認の水準まで（A157型の不発リスク）。(3) B077 は単体1件のみで前提未満・代価不足の独立ケースなし。(4) 契約ケース1件のみのカード7枚（B010・B013・B068・B095・B098・B099・B126）。
- 未確定事項として5件を文書化（B106 の数え方 #817、B107 の配置方式 #785、B114 の野菜選択 #619、B007・B037 の partial 仕様）。断定せず選択肢と影響を記載。
- Python ゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py --report /tmp/catalog-report.json`）はいずれも errors 0 を確認。
- 次の作業: 本章のコミットを push し、PR を作成する（マージしない）。

## 台帳・仕様の実装状態照合（deepai-4）

- 担当: DeepAI
- ブランチ: `research/deepai-notstarted-ledger-reconcile`（基点 `origin/main` = `6650320`。`main` へは push しない）
- 依頼: コード内にID記載があり、台帳 `data/bga-card-base-ledger.csv` が `not_started` の19枚について、定義・接続・テストの実態を判定し、台帳の `implementation_status` と `data/bga-card-specs/<ID>.json` の `review.implementation_status` を実態に合わせる。1 Issue = 1 ブランチ = 1 PR、マージ禁止。
- 対象19枚: B005 B006 B007 B009 B037 B047 B051 B054 B071 B073 B105 B117 B122 B132 B143 B151 B153 B154 B160
- 判定方針: `CardDefinition` がレジストリに登録され、効果が dispatcher に接続され、回帰テストが通るものを `implemented`（台帳）/ `tested`（仕様）。前提条件の未施行など既知の未完成は仕様の `review.unresolved_fields` に残し、無理に実装しない。
- 現在地: 完了。19枚 = 台帳 `implemented` / 仕様 `tested`、PR #617 作成済み（**マージしない**）。Actions は Rust CI / Pipeline Gates / Script test suites の全ジョブ success（run 46943497265 / 46943503395 / 46943509038）。再開する場合は PR #617 のレビュー結果から。
- 同期: `origin/main` `a8bc946` を `git merge` で取り込み、`PROGRESS.md` の add/add コンフリクトは main の内容を残して本節を追記する両立案で解消した（force push なし）。
- 記録: `result-deepai-ledger-reconcile.md`
