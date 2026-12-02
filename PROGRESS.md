# 進捗

このファイルは担当エージェントごとに節を分けて追記する。再開時は最新の節の「現在地」から始める。

## 台帳・仕様の実装状態照合（deepai-4）

- 担当: DeepAI
- ブランチ: `research/deepai-notstarted-ledger-reconcile`（基点 `origin/main` = `6650320`。`main` へは push しない）
- 依頼: コード内にID記載があり、台帳 `data/bga-card-base-ledger.csv` が `not_started` の19枚について、定義・接続・テストの実態を判定し、台帳の `implementation_status` と `data/bga-card-specs/<ID>.json` の `review.implementation_status` を実態に合わせる。1 Issue = 1 ブランチ = 1 PR、マージ禁止。
- 対象19枚: B005 B006 B007 B009 B037 B047 B051 B054 B071 B073 B105 B117 B122 B132 B143 B151 B153 B154 B160
- 判定方針: `CardDefinition` がレジストリに登録され、効果が dispatcher に接続され、回帰テストが通るものを `implemented`（台帳）/ `tested`（仕様）。前提条件の未施行など既知の未完成は仕様の `review.unresolved_fields` に残し、無理に実装しない。
- 現在地: 第1章 完了（7枚 = B006/B007/B037/B054/B117/B151/B160、台帳の `implementation_status` のみ更新。仕様は既に `tested` だった）。次は第2章（仕様 `not_started` の10枚）。
- 記録: `result-deepai-ledger-reconcile.md`
