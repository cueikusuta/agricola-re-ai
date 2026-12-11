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

# PROGRESS — 台帳16枚の実装状況照合

- ブランチ: `research/deepai-ledger16-reconcile`
- 基点: `origin/main` = `6650320`
- 対象: A008 / A062 / A066 / A068 / A104 / A109 / A112 / A134 / A140 / A153 / A052 / A065 / A099 / A101 / A106 / A117
- 目的: コード内にIDがあるのに台帳が `not_started` のカードを、定義・効果接続・テストの実態に合わせて記録する。

## 完了

- [x] 16枚の `src/` 出現箇所をファイル別に列挙（定義・効果実装・テスト・コメント・プリセット）。
- [x] `CardDefinition` の有無、ディスパッチ接続、カード固有テストを確認。
- [x] 台帳15行の状態を更新（A109はPR #564のため保留）。
- [x] 仕様JSON 11ファイルの `review.implementation_status` を更新。
- [x] `scripts/build_bga_card_specs.py` の対応エントリを更新。
- [x] 根拠を `result-ledger16-reconcile.md` に記録。

## 判定

- `tested`（9）: A066 / A068 / A104 / A112 / A134 / A140 / A099 / A106 / A117
- `in_progress`（6）: A008 / A062 / A153 / A052 / A065 / A101
- 保留（1）: A109（オープンPR #564と競合）

## 次

- [x] ローカル対象テストとPythonゲートを実行（95 + 15 + 13 + 4 テスト pass）
- [x] コミット・push
- [x] PR作成（本文に1枚ずつの根拠、`in_progress` の理由、A109保留を記載）
- [x] Actionsの結果を確認（Rust CI / Pipeline Gates / BGA Spec Contract / Script suites すべて pass）

## 注意

- このブランチではRustコードを変更しない。
- A109の台帳・仕様はPR #564の決着まで触らない。
- `in_progress` の6枚は、前提・対象範囲・発動時点の追加を別タスクに分離し、本ブランチでは推測実装しない。
