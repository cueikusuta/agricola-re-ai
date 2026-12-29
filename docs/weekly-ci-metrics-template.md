# 週次 CI・リポジトリ指標 記録テンプレート

毎週の定点観測用の記録雛形。数値の定義と比較ルールは [ci-metrics.md](ci-metrics.md) に従う。記録時は同じ UTC の終了時刻を使い、24h と 7d を同じ取得時刻で揃える。

記録日時: `YYYY-MM-DD HH:MM JST`（`YYYY-MM-DDTHH:MM:SSZ`） / 記録者: 
対象リポジトリ: `cueikusuta/agricola-re-ai`
24h 窓: `YYYY-MM-DDTHH:MM:SSZ`〜`YYYY-MM-DDTHH:MM:SSZ`
7d 窓: `YYYY-MM-DDTHH:MM:SSZ`〜`YYYY-MM-DDTHH:MM:SSZ`

## 1. 全体サマリ

前週の記録を「前週」列へ転記し、同じ長さの窓で比較する。

| 指標 | 24h | 前週 24h | 7d | 前週 7d | メモ |
| --- | ---: | ---: | ---: | ---: | --- |
| run 数 | | | | | |
| 実行時間合計（分、run の壁時計） | | | | | |
| 成功率（success / completed） | | | | | |
| キャンセル率（cancelled / completed） | | | | | |
| 失敗 run 数 | | | | | |
| bot 起点 run 数 | | | | | |
| PR 紐付き run 数 | | | | | |
| PR critical path 中央値（分） | | | | | 完了 head のみ |
| PR critical path p90（分） | | | | | 完了 head のみ |
| PR critical path 最大（分） | | | | | 完了 head のみ |
| 未完了の PR head 数 | | | | | 取得時点の状態 |
| 全 run のうち完了・実行中 | | | | | `completed` / `in_progress` |

## 2. workflow 別（実行時間上位）

`ci_metrics.py` の workflow 別一覧から、実行時間合計の上位 5〜10 件を転記する。実行時間はコストそのものではなく、workflow の壁時計に基づく代理指標。

| workflow | run 数 | 実行時間合計（分） | 全体に占める割合 | 成功率 | キャンセル率 | 平均分 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| | | | | | | |
| | | | | | | |
| | | | | | | |
| | | | | | | |
| | | | | | | |

## 3. リポジトリの状態（`ci_metrics.py` の対象外）

| 指標 | 今週 | 前週 | 取得方法・定義 |
| --- | ---: | ---: | --- |
| マージされた PR 数（今週） | | | 取得期間内にマージされた PR |
| open PR 数 | | | 取得時点 |
| open Issue 数 | | | 取得時点 |
| 7日以上更新なし open PR | | | `updatedAt` が 7 日前より前 |
| 7日以上更新なし open Issue | | | `updatedAt` が 7 日前より前 |

## 4. 取得できるもの・できないもの

| 指標 | `scripts/ci_metrics.py` | 補足 |
| --- | --- | --- |
| run 数、成功・失敗・キャンセル・スキップ、成功率、キャンセル率 | 取得できる | 全 workflow・workflow 別・event 別 |
| 実行時間合計、平均、PR critical path | 取得できる | run の壁時計。ランナーの課金分数ではない |
| bot 起点 run、PR 紐付き run | 取得できる | `bot 起点` の判定は [ci-metrics.md](ci-metrics.md) 参照 |
| コスト上位 workflow | 代理なら取得できる | 実行時間合計順で並べる。実際の請求額ではない |
| ランナー分数（job の合計） | 取得できない | 各 run の jobs API を集計する追加実装が必要 |
| 実際の費用・課金分数 | 取得できない | Billing API や利用明細の確認が必要 |
| マージ数、open PR / Issue、滞留件数 | 取得できない | `gh pr list` / `gh issue list` で取得する |

## 5. 毎週の手順

```bash
# 同じ終了時刻で 24h と 7d を取得する
NOW=$(date -u +%Y-%m-%dT%H:%M:%SZ)
SINCE24=$(date -u -d '24 hours ago' +%Y-%m-%dT%H:%M:%SZ)
SINCE7D=$(date -u -d '7 days ago' +%Y-%m-%dT%H:%M:%SZ)

python scripts/ci_metrics.py \
  --since "$SINCE24" --until "$NOW" \
  --out ci-metrics-24h-weekly.md --save-input ci-metrics-24h-weekly.json

python scripts/ci_metrics.py \
  --since "$SINCE7D" --until "$NOW" \
  --out ci-metrics-7d-weekly.md --save-input ci-metrics-7d-weekly.json
```

1. 上のコマンドで 24h と 7d の Markdown を生成し、全体サマリと workflow 上位を転記する。7d は取得件数が多いため、24h より時間がかかる。
2. PR のマージ数と open PR / Issue を取得する。

```bash
# 今週のマージ数
gh pr list --repo cueikusuta/agricola-re-ai --state merged \
  --search "merged:>=YYYY-MM-DD" --limit 1000 --json number --jq 'length'

# open PR / Issue 数
gh pr list --repo cueikusuta/agricola-re-ai --state open --limit 1000 --json number --jq 'length'
gh issue list --repo cueikusuta/agricola-re-ai --state open --limit 1000 --json number --jq 'length'

# 7日以上更新なしの件数
CUT=$(date -u -d '7 days ago' +%Y-%m-%dT%H:%M:%SZ)
gh pr list --repo cueikusuta/agricola-re-ai --state open --limit 1000 \
  --json updatedAt --jq "[.[]|select(.updatedAt < \"$CUT\")]|length"
gh issue list --repo cueikusuta/agricola-re-ai --state open --limit 1000 \
  --json updatedAt --jq "[.[]|select(.updatedAt < \"$CUT\")]|length"
```

3. 前週の記録と比較し、増減の大きい workflow・滞留の変化・未完了 PR head を「メモ」に書く。
4. 取得中に追加・更新された run は完了集計から外れる。取得時刻と未完了件数を残し、数値が途中経過である場合は確定値と区別する。
5. 生成した `ci-metrics-*.md` と `*.json` は作業用ファイルなのでコミットしない。
