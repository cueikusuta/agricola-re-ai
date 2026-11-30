# PROGRESS

## Freebuff — 残りラウンド数で量が変わる効果（ブランチ `feat/freebuff-remaining-rounds-cards`）

- 基点: `origin/main`（3b3149c）。成果物: `result-freebuff-remaining-rounds.md`、PR（作成まで・マージしない）。
- 洗い出し: 仕様JSONで `remaining_rounds` / `rounds_remaining` / `rounds: "remaining*"` を持つ15枚
  （A033/A135/A136/B033/B066/B136/C127/C135/C136/D047/D057/D135/D136/E041/E044/E045）。
- 実装: **A033 新しい土地（新規）** と **A135 家畜官（閾値解釈の修正）**。
  - 共通化: `cards::remaining_rounds = 14 - round`、`cards::remaining_rounds_gain`（累積しきい値）、
    `OnPlayGainPerRemainingRound`、`OnPlayGainByRemainingRounds`、`CardRequirement::FarmyardAllUsed`。
  - 数え方の根拠: A033 の BGA wiki 寸評「12Rで2点4飯」＋コンペンディウム282番 B136
    「12〜13Rで1木、9〜11Rで2木、6〜8Rで3木、6Rより前で4木」。
- 対象外: A136/B136/C135/C136（終了時得点が別依頼範囲）、
  B066/D047/D057/E041/E044/E045（未来ラウンドスペース配置が進行中）、
  D135/D136（終了時得点・needs_resolution）。
- 保留: B033（改築禁止の共通制約が未整備）、C127（ラウンド依存コストを判定する API が無い）。
  理由は結果ファイル 4-1〜4-3。
- ローカル検証: fmt / clippy -D warnings / `cargo test --lib` 611件 / A033 7件＋A135 17件 / 仕様バリデータ。
  Actions と独立レビューは未実施。
- 再開はこの節から。マージはしない。
