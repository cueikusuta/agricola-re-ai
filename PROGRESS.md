# PROGRESS

## DeepAI — 台帳 implementation_status の照合（14枚、ブランチ `research/deepai-card-ledger-status`）

- 基点: `origin/main` = `6650320`。対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
- 判定: implemented 7（A042/A049/A050/A051/A121/A122/A157）/ tested 1（A145）/ in_progress 6（A036/A037/A077/A090/A151/A152）。
- 第0〜2章 済: ドキュメント・台帳14行・仕様JSON14件・ビルダー12件を更新。14枚で台帳と仕様の不一致0。
- 第3章: PR #618 作成済み（マージしない）。pull_request の check が付かないため workflow_dispatch で Rust CI / Pipeline Gates / Script tests を実行し、URL を PR 本文へ記録。
- ローカル: 仕様バリデータ errors 0、ビルダー再生成 3 tests OK、ブロッカー・カタログ errors 0、cargo fmt 0。
- 再開はこの節から。
