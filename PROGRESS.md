# PROGRESS

## DeepAI — 台帳 implementation_status の照合（14枚、ブランチ `research/deepai-card-ledger-status`）

- 基点: `origin/main` = `6650320`。対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
- 判定: implemented 7（A042/A049/A050/A051/A121/A122/A157）/ tested 1（A145）/ in_progress 6（A036/A037/A077/A090/A151/A152）。
- 第0章 済: `docs/card-ledger-status-reconcile.md` と結果ファイル第0章。
- 第1章 済: 台帳8行と仕様JSON 7件 + ビルダーを implemented/tested に更新。Pythonゲート・cargo fmt 緑。
- 次: 第2章 in_progress 6枚（A036/A037/A077/A090/A151/A152）の台帳・仕様JSON・ノート更新 → commit+push → PR 作成（マージしない）。
- コードは変えない。PR本文には枚ごとの根拠（ファイル:行）とActionsの run URL を書く。
