# Freebuff — 台帳と仕様JSONの implementation_status 突き合わせ（全840枚）

- ブランチ `research/freebuff-impl-status-xcheck`（基点 `origin/main` = `6650320`）。
  成果物: `docs/impl-status-crosscheck.md`、`scripts/audit_impl_status_crosscheck.py`。
  PR は作成まで・マージしない。
- 突き合わせ: 台帳840行 × 仕様JSON 840件（欠落0・余剰0）。食い違い **48件**。
  内訳 = 台帳のみ implemented 1（A005）/ 仕様JSONのみ implemented 11 / その他 36。
- コード実態: 48件すべてに `src/cards/*.rs` の `pub fn verified_*` 内の定義と効果がある
  （定義なし0件）。誤っている側は 47件が台帳、1件（A005）が仕様JSON。
- 記録変更: **0件**。48件すべてが依頼文の除外範囲（コードにID記載かつ台帳 not_started 47件、
  名指し6枚のうち A005 1件、`review.status in_progress` 0件）に該当し、他担当の判定対象。
  判断理由と1件ごとの根拠は `docs/impl-status-crosscheck.md` 第4・6章。
- 除外枚数のずれ: 依頼文の122枚に対し、基準 main では条件一致が **151枚**。枚数ではなく
  条件で除外を適用した（保守側）。詳細は同書 6章。
- 再開はこの節から。次にやることは 7章の推奨（台帳側47件・A005 の仕様JSON）だが、
  いずれも他担当の範囲なので本ブランチでは実施しない。

---

# PROGRESS（旧: 残りラウンド数で量が変わる効果）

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
