# 対戦AI評価レポート

- 実行モード: **smoke**
- condition_id: `7cdcb914a88e3f43d75a98932c3302048f01df3ea56c2e499c8268e4096da817`
- 人数: 4 / カード: `fixture_4p` / ドラフト: `draft_10_7_simultaneous`
- 探索: `time-budgeted`（予算 20 ms）
- seed: 702560 から 4 ブロック（1ブロック = 4 席 × 2arm）
- 試合: 32（arm あたり 16）
- 直接対戦（head_to_head）: True

> **注意:** SMOKE RUN: the numbers are a wiring check, not a strength measurement.

> **注意:** TEST FIXTURE CARDS: functional verification only; not an official card pool.

## 指標

| arm | 首位率 | 単独1位率 | 首位到達率 | 期待順位 | 得点差平均 |
|---|---:|---:|---:|---:|---:|
| candidate | 100.00 pp | 100.00 pp | 100.00 pp | 1.000 | 34.27 |
| baseline | 25.00 pp | 25.00 pp | 25.00 pp | 2.500 | -0.00 |

## 差（candidate − baseline、seedブロック単位）

| 指標 | 点推定 | 95%CI | ブロックSD | 必要ブロック数（5pp/80%） |
|---|---:|---|---:|---:|
| 首位率 | 0.750 | [0.750, 0.750] | 0.000 | - |
| 期待順位（負 = 候補が良い） | -1.500 | [-1.500, -1.500] | 0.000 | - |
| 得点差（正 = 候補が良い） | 34.271 | [30.292, 40.229] | 6.051 | 114948 |

首位率のCIは分布の95%区間であり、+5pp目標の達成判定ではない。候補が採用かどうかは事前登録した辞書式判定（章3）で行う。

## 席別首位率（0〜1）

| arm | 席0 | 席1 | 席2 | 席3 | spread |
|---|---:|---:|---:|---:|---:|
| candidate | 1.000 | 1.000 | 1.000 | 1.000 | 0.000 |
| baseline | 0.000 | 0.500 | 0.250 | 0.250 | 0.500 |

## ガード（記録）

- 飽和（首位率 ≥ 95%）: fail（最大 100.0%）
- 鏡像armの首位率: 0.250（対称なら 0.250、絶対偏差 0.000） — descriptive
- 直接対戦として解釈可: True
- 10秒観測: pass
- 公式最終モード: fail
- 未解決ガード: saturation, official_final_mode, smoke_mode

## 判定（辞書式二層）

- 事前登録: False
- 第一層シグナル: `adopted_target_met`（首位率差 75.00 pp、95%CI [75.00, 75.00] pp）
- 第二層（期待順位）: 参照可 False / descriptive_only（点推定 -1.500、95%CI [-1.500, -1.500]）
- 最終: `undetermined` — the manifest has no pre-registered decision (design §3.3); the first-layer signal below is descriptive only

## 得点差の分布（candidate / baseline）

| arm | min | p10 | p50 | p90 | max |
|---|---:|---:|---:|---:|---:|
| candidate | 17.67 | 19.00 | 35.33 | 46.00 | 52.33 |
| baseline | -74.67 | -51.00 | -3.00 | 34.33 | 46.67 |

## 注意

- This report computes design metrics; adoption requires a pre-registered lexicographic decision and passing guards.
- 首位率の独立標本は試合ではなく seed ブロック。4席を独立試合として数えない。
- 期待順位・得点差は補助指標であり、首位率の判定を覆さない（設計 §1.3・§3.3）。
- 異なる condition_id の Run を合算しない（設計 §5.5）。

