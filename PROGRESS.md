# PROGRESS.md — 現在地

このファイルは担当（エージェント/セッション）ごとに節を分けて追記する。他の担当の節・ブランチには触れない。
再開するときは、自分の節の「現在地」と「次にやること」から読み直す。

## B帯12枚のID記載と実装ステータス突合（担当: DeepAI / ブランチ `data/b144-id-mention-audit`）

### 目的

`B016, B017, B058, B060, B063, B064, B068, B097, B106, B114, B135, B144` の12枚について、

1. コード内のID記載をすべて洗い出し、「定義」か「テスト/コメント/プリセット等の言及」かを判定する。
2. 台帳 `data/bga-card-base-ledger.csv` と仕様 `data/bga-card-specs/<ID>.json` の `implementation_status` を実態に合わせる。
3. 1 Issue = 1 ブランチ = 1 PR で push する（マージはしない）。

### 現在地

- 第1章（全数調査）: 完了。12枚すべてに `CardDefinition` があり、`src/registry.rs::build_default_registry` から登録されている。詳細は `result-deepai-b12-status.md` の第1章。
- 第2章（反映）: 完了。8枚を更新（B016/B017/B058/B060/B064/B144 = `implemented`、B114/B135 = `in_progress`）。B063/B068/B097/B106 は仕様JSONをオープンPRが編集中のため据え置き（理由は結果ファイル第2章）。
- 第3章（PR）: 完了。[#619](https://github.com/cueikusuta/agricola-re-ai/pull/619) を作成（base `main`、マージしない）。CI結果はPRへ追記する。

### 次にやること

1. PR の Actions（`Pipeline gates` / `ci` / `bga-card-contract`）の結果をPR本文へ記録する。
2. 据え置いた4枚は、次のPRのマージ後に同じ基準でステータスを更新する。
   - B063: PR #565（発火順の修正）→ マージ後に `in_progress` か `implemented` を判定
   - B068: PR #424（語彙統一）→ マージ後に `implemented`
   - B097: PR #395（テスト契約）→ マージ後に `in_progress`
   - B106: PR #395 → マージ後に `implemented`

### 参照

- 調査結果と根拠: `result-deepai-b12-status.md`
- 変更ファイル: `data/bga-card-base-ledger.csv`, `data/bga-card-specs/{B016,B017,B058,B060,B064,B114,B135,B144}.json`, `scripts/build_bga_card_specs.py`

