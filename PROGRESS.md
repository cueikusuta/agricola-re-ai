# PROGRESS

## DeepAI — 台帳 implementation_status の照合（14枚、ブランチ `research/deepai-card-ledger-status`）

- 基点: `origin/main` = `6650320`。対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
- 現状: 調査完了・判定確定。implemented 7 / tested 1 / in_progress 6（理由は `docs/card-ledger-status-reconcile.md`）。
- 変更: 台帳 `implementation_status`、仕様JSON `review.implementation_status`（必要なら notes）、`scripts/build_bga_card_specs.py` の対応エントリ。コードは変えない。
- 章立て: 第0章 文書 → 第1章 implemented/tested 8枚 → 第2章 in_progress 6枚 → 第3章 ゲートとPR。各章で commit+push。
- 再開はこの節から。PR は作成まで・マージしない。
