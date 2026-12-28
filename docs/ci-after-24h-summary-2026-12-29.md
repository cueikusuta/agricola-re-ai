# CI 効率化 24h after サマリ（2026-12-29 07:00 JST 朝レポート用）

## 計測条件

- 記入予定時刻: 2026-12-29 07:00 JST（2026-12-28 22:00 UTC）
- after 窓: 2026-12-27T22:00:00Z〜2026-12-28T22:00:00Z（24 時間、run の `created_at` UTC 基準）
- before ベースライン: [ci-metrics.md](ci-metrics.md) の 2026-12-28 00:35Z 時点の 24 時間（2026-12-27T00:35:00Z〜2026-12-28T00:35:00Z）、**6,110 run / 21,660 分**
- 取得方法: `scripts/ci_metrics.py`（GitHub Actions Runs API、完了 run の `updated_at - run_started_at` の壁時計、完了 run のみ）
- 注意: after 窓は変更前の時間を含み、before 窓とも一部重複するため、これは朝時点のローリング 24h 比較であり、変更だけの純粋な因果効果ではない。変更完了後のクリーンな 24h 窓は `2026-12-28T03:00:00Z〜2026-12-29T03:00:00Z`（12:00 JST 以降）で別途確認する。

## 全体比較

| 指標 | before | after（記入） | 差分 |
| --- | ---: | ---: | ---: |
| run | 6,110 |  |  |
| 完了 / 成功 / 失敗 / キャンセル / スキップ | 6,098 / 4,688 / 471 / 659 / 250 |  /  /  /  /  |  |
| 合計時間（分） | 21,660 |  |  |
| 平均時間（分） | 3.6 |  |  |
| bot 起点 run | 587（10%） |  |  |
| PR 紐付き run | 1,273（21%） |  |  |

## workflow 別比較

| workflow | before run | before 合計分 | before 成功率 | after run | after 合計分 | after 成功率 | 合計分差分 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust CI | 1,088 | 8,465 | 43% |  |  |  |  |
| Script test suites | 634 | 2,595 | 85% |  |  |  |  |
| Browser UI E2E | 282 | 2,385 | 74% |  |  |  |  |
| Card and player audits | 687 | 1,321 | 96% |  |  |  |  |
| Pipeline Gates | 717 | 1,190 | 96% |  |  |  |  |
| G0 gate (real data) | 90 | 1,107 | 71% |  |  |  |  |
| Mode-wide Simulator Verification | 90 | 666 | 83% |  |  |  |  |

参考: 2026-12-28 02:41Z 取得時点の同形式の after 値は 6,108 run / 20,464 分（baseline 比 −6.2%）。最終値は下記の朝の取り直しで置き換える。

## 朝 07:00 JST の取り直し手順

1. リポジトリで `gh auth status` を確認する。
2. 07:00 JST（22:00 UTC）以降に、明示窓で実行する:

```bash
python scripts/ci_metrics.py \
  --since 2026-12-27T22:00:00Z \
  --until 2026-12-28T22:00:00Z \
  --out ci-metrics-after-2026-12-29.md \
  --save-input ci-metrics-after-2026-12-29.json
```

3. 出力の「全体」「workflow 別」を上の表へ転記し、差分は after − before（合計分は % も算出）で記入する。
4. API エラーや実行中 run の取りこぼしが疑われる場合は、数分後に同じコマンドを再実行する。保存した snapshot からは `python scripts/ci_metrics.py --input ci-metrics-after-2026-12-29.json` でオフライン再集計できる。
5. 生成した `ci-metrics-after-*` は作業用ファイルなのでコミットしない。
