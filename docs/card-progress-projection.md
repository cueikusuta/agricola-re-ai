# カード進捗の読み取り投影（6状態＋要修正）

このレポートは **main の台帳と公開済みの GitHub PR/Issue を読み取るだけ** です。既存の台帳CSV、spec、同期スクリプト、CI、レビュー・保護設定を変更しません。

```sh
python3 scripts/card_progress_projection.py
python3 scripts/card_progress_projection.py --json
python3 scripts/card_progress_projection.py --snapshot observation.json --json
```

通常実行には既存の認証済み `gh` が必要です。全 open PR/Issue のページを取得し、main SHA と inventory が変わった場合、または変更ファイル件数が欠落またはファイル名が重複した場合には `UNKNOWN` で終了します。不完全な入力から「未着手」と断定しません。JSON は全840枚・対象HEAD・main SHA・観測時刻を出力します。提供snapshotは独立の再現入力で、実行時にlive照合した扱いにはしません。

| 表示状態 | 根拠 |
|---|---|
| 未着手 | main `not_started`、対象実コードPRも明示claim Issueも確認なし |
| 実装中 | main `not_started`、対象のopen Issueにclaimあり、実コードPRなし |
| PR提出済 | main `not_started`、対象カードの本番per_cardソース追加または明示対象ファイル変更を含むopen PRあり（supersededを除く、Draft/holdも明示） |
| 部分実装済 | main `in_progress` |
| 実装完了 | main `implemented` |
| 検証完了 | main `tested` |

要修正は別軸。exact headに紐づく明示署名・正式判定の不合格レビューが候補にあり、合格記録の候補がなければ表示します。候補PRの修正要求であって、mainに既存の製品不具合があるとの判定ではありません。候補ごとの不合格/合格/未確認、claim、hold、Draft、競合情報、CI待ち/失敗はJSONに別々に保持します。CI成功は実装完了や検証完了への昇格根拠ではなく、単なるCI失敗を製品不具合と断定しません。提出済みの COMMENTED/APPROVED/CHANGES_REQUESTED で有効な提出時刻・ID・投稿者を持ち、GitHub review commit と本文の対象HEADが両方とも現在headに一致する判定のみ採用します。未提出・dismiss済み・不明状態は根拠にしません。CIはcheck runのhead_shaが対象HEADと一致するもののみ評価し、別HEAD・未確認HEADの名前は別欄に表示します。レビュー・チェック・ラベルの取得欄欠落は UNKNOWN で停止します。旧headレビュー、superseded候補の結果、補助カードファイルの修正を対象カードの完了に転写しません。明示Card/Cards欄をタイトル内の単なるカード言及より優先し、本番per_cardの大文字・小文字stemを認識します。明示対象外の新規本番ファイルも候補として示しますが、そのPRの判定を自動転写しません。対象per_card実pathのないPRは未分類として表示し、タイトルだけから本体があるとは判定しません。

## 運用上の保護

- この6状態は報告・選択用の投影で、既存4状態の永続スキーマではありません。何も書き換えません。
- `未着手0` だけでカード開発が完了したとは判定しません。PR提出済が残る限り未統合です。既存の正式全体試験切替条件もそのままです。
- 将来の永続スキーマ移行は、既存4状態の許容値・同期rank・spec builder・監査・受入条件・保護テストとopen PRを別途整合してから行います。
- `python3 -m unittest tests.test_card_progress_projection` でfixtureを検証できます。実データ取得とfixtureは区別します。
