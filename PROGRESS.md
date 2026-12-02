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
