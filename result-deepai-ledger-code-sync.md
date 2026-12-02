# 結果報告 — 台帳 × コード整合（DeepAI 8）

- ブランチ: `research/deepai-ledger-code-sync-2`
- 基点: `origin/main` 6650320
- 作業日: 2026-12-03

## 第0章 実測（2026-12-03）

### 対象A: 台帳 `not_started` だがコードにIDがある12枚

`main` の `src/cards/` を型付き効果定義・登録・テストの3点で確認した。12枚すべてに定義とテストがある。

| ID | 定義 | 登録 | テスト（代表） | 実装判定 |
|---|---|---|---|---|
| E001 | `src/cards/presets.rs:2613-2637` | `src/registry.rs:1195` | `tests/ch05_build_stable.rs:133-206` | 部分実装（pass-left 未実装） |
| E006 | `src/cards/band_e.rs:132-156` | `src/registry.rs:1184` | `tests/b105_e006_gain_each.rs:253-312` | 完了 |
| E024 | `src/cards/presets.rs:2804-2823` | `src/registry.rs:1179` | `tests/d026_e024_major_via_minor.rs:292-355` | 完了 |
| E032 | `src/cards/band_e.rs:157-172` | `src/registry.rs:1184` | `src/cards/band_e.rs:578-661` | 完了 |
| E034 | `src/cards/band_e.rs:106-118` | `src/registry.rs:1184` | `src/cards/band_e.rs:457-532` | 完了 |
| E035 | `src/cards/band_e.rs:119-131` | `src/registry.rs:1184` | `src/cards/band_e.rs:542-569` | 完了 |
| E050 | `src/cards/band_e.rs:173-183` | `src/registry.rs:1184` | `src/cards/band_e.rs:725-806` | 完了 |
| E107 | `src/cards/band_e.rs:32-50` | `src/registry.rs:1184` | `src/cards/band_e.rs:346`、`src/card_events.rs:12581` | 完了 |
| E111 | `src/cards/band_e.rs:51-71` | `src/registry.rs:1184` | `src/cards/band_e.rs:396`、`src/card_events.rs:12631` | 完了 |
| E113 | `src/cards/band_e.rs:72-87` | `src/registry.rs:1184` | `src/cards/band_e.rs:415` | 完了 |
| E117 | `src/cards/band_e.rs:19-31` | `src/registry.rs:1184` | `src/cards/band_e.rs:294`、`src/card_events.rs:12701` | 完了 |
| E118 | `src/cards/band_e.rs:88-105` | `src/registry.rs:1184` | `src/cards/band_e.rs:435` | 完了 |

E001 は仕様JSONの `post_play.destination = left_neighbor_hand` に対し、Rust 側は `post_play = PlayedArea` で `PostPlayPassLeft` を持たない。したがって「定義はあるが未完成」であり、仕様JSONの `in_progress` が正しい。

### 対象B: 記録衝突6枚

| ID | 台帳 | 仕様JSON | `main` の実装 | 判定 |
|---|---|---|---|---|
| A005 | `implemented` | `not_started` / `partial` | 定義・登録・テストあり | 仕様JSONを `implemented` に修正 |
| C070 | `not_started` | `not_started` / `needs_resolution` | なし | 両記録が正しい（PR #321 に C070 の変更なし） |
| A091 | `not_started` | `not_started` / `bga_checked` | なし | 両記録が正しい（PR #558 は未マージ・conflict） |
| B090 | `not_started` | `not_started` / `bga_checked` | なし | 同上 |
| B091 | `not_started` | `not_started` / `bga_checked` | なし | 同上 |
| E019 | `not_started` | `not_started` / `bga_checked` | なし | 同上 |

PR #558 は `mergeable=CONFLICTING`、PR #321 も `CONFLICTING`。未マージPR側の `implemented` を main の記録へ反映しない。

### 次章への申し送り

- E帯11枚（E001を除く）の仕様JSON `review.implementation_status` を `implemented` に更新する。
- 台帳12行を更新する（E001 は `in_progress`）。
- `scripts/build_bga_card_specs.py` 管理下の E006/E024/E032/E034/E035 はビルダー側にも同じ状態を書く。
- A005 仕様JSONは非ビルダー管理のため直接更新する。
## 第1章 E帯12枚の記録更新（2026-12-03）

### 変更

- data/bga-card-base-ledger.csv の12行を更新した。
  - E001: 
ot_started → in_progress
  - E006/E024/E032/E034/E035/E050/E107/E111/E113/E117/E118: 
ot_started → implemented
- 仕様JSONは E001 を除く11枚を implemented に更新した。E001 は既に in_progress で、pass-left 未実装の実態と一致するため変更しない。
- scripts/build_bga_card_specs.py の E006/E024/E032/E034/E035 に同じ状態を追加し、再生成時の巻き戻りを防いだ。

### 判定根拠

- E001 は src/cards/presets.rs:2613-2637 で stable 3個の即時建設までを実装するが、PostPlayPassLeft がなく post_play = PlayedArea。仕様JSONの left_neighbor_hand と一致しないため部分実装とした。
- 他11枚は定義・登録・テストが揃っており、印刷効果を型付き効果で表現している。
- 台帳の変更は12セルのみ（旧HEADとセル単位で比較し、他列の差分0を確認）。BOMとCRLFも維持した。

### 検証

- python scripts/validate_bga_card_specs.py → errors: []、spec_by_implementation.implemented = 57（+11）。
- python tests/test_bga_card_specs_builder.py → 3 tests OK（再生成一致）。
## 第3章 ゲート実行とPR作成（2026-12-03）

- PR #614: https://github.com/cueikusuta/agricola-re-ai/pull/614
- base: main / head: 
esearch/deepai-ledger-code-sync-2
- マージは行わない。

### ローカルゲート（Python、Rust変更なし）

- python scripts/validate_bga_card_specs.py → errors: []、spec_by_implementation.implemented = 57、spec_records = 840
- python scripts/card_verification_blockers.py → problems: []、
egister_holds: true
- python scripts/validate_card_catalog.py --report ... → errors: []、structure_validation.ok = true
- python tests/test_bga_card_specs_builder.py → 3 tests OK

### 変更ファイル

- data/bga-card-base-ledger.csv（12行）
- data/bga-card-specs/ 12ファイル（E帯11 + A005）
- scripts/build_bga_card_specs.py（5エントリの状態追加）
- PROGRESS.md、
esult-deepai-ledger-code-sync.md
