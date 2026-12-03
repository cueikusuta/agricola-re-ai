# 標準PUCTの4人10-7ドラフト機能検証

2026-12-03、評価基盤統合後の `main` コミット `18ff12759b974eb38e38094968a79ad09e7afcb4` で実行した。合成カード `fixture_4p` でドラフトから全14ラウンドの対戦、再演、集計までを確認した。設計書 §4.1 の機能検証にあたり、正式な強さの判定は保留。

## 条件と計測値

4人戦、10-7同時ドラフト、追加アクションスペースOFF、4 seedブロック、各arm16試合、計32試合。1ブロックにつき焦点席を全4席へ1回ずつ移した。ゲームseedは702560–702563、ドラフトseedは1702560–1702563。両armのドラフト方策はCardValue。候補armは標準PUCT対Greedy 3席、鏡像対照armはGreedy 4席。当初はPUCT・MCTSとも1手32シミュレーションで試行したが、100秒時点で完了行が0件だったため停止した。ローカルで完走できる条件として、参照相手をGreedyに変更し、焦点席の探索を時間予算で止める設定を選んだ。

対戦中の焦点席の予算は1手20ms。PUCTは `prior_temperature=6`、構成IDは `puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0`。構成IDの32は固定上限モード用の設定値で、この実行のPUCT探索は時間予算で停止する。ドラフトはピック時間を観測し、期限は強制していない。

| 焦点席 | 首位率 | 期待順位 | 平均得点差 |
|---|---:|---:|---:|
| 標準PUCT | 100.00% | 1.000 | +34.271点 |
| Greedy鏡像対照 | 25.00% | 2.500 | 0.000点 |

首位率は同率首位を按分。得点差は焦点席の得点から相手3席の平均を引いた値。首位率、期待順位の順で報告し、得点差を併記した。差の95%区間、席別集計、得点差の分布、ガード判定は [生成レポート](report.md) にある。区間は4独立ブロックのブートストラップを10,000回、seed 20261106で計算した。 PUCTの首位率は飽和ガードに抵触した。首位率差は+75ppで、4ブロック全てで同じ差だったため、この標本の区間は[+75, +75]pp。対戦相手やカード効果が変わった場合の差は、この区間から推定できない。

| 焦点席 | 意思決定数 | 1手の最大時間 ms | タイムアウト数 | フォールバック数 | ピック最大時間 ms |
|---|---:|---:|---:|---:|---:|
| 標準PUCT | 699 | 18.561 | 0 | 0 | 0.246 |
| Greedy鏡像対照 | 532 | 0.079 | 0 | 0 | 0.180 |

試合の実行は **14.904秒**、2.147試合/秒。ビルド・集計時間を除く。標準CPUのローカル環境（`AMD64 Family 25 Model 97 Stepping 2, AuthenticAMD`、Windows、`rustc 1.99.1 (58cf8f9c3 2026-10-13)`、release）で、小規模の機能検証として実行した。意思決定時間のp95・p99は試合行にある。全手の個票は保存しないため、全試合横断の分位は集計していない。

## 正式規模の見通し

設計書 §2.2 の初期規模は250ブロック、1,000試合/arm。今回と同じ合成カード、探索予算、CPUで単一プロセスに単純換算すると **約15.5分**。これは4ブロックの実測からの換算で、正式条件の所要時間は未測定。正式カードと期限付き予算が決まった後、GitHub-hosted標準CPUで小バッチの速度を計り直し、250ブロックの実行計画を登録する。

今回の公式照合済み4人用プールは職業0枚、小進歩0枚。G1の各40枚を満たしていない。#155 のドラフト慣行、ピック期限強制、事前登録・G0との照合も正式計測の前提。[条件の記録](run-manifest.json)

## 保全と再現

[事前マニフェスト](run-manifest.pre.json)、[終了マニフェスト](run-manifest.json)、[集計JSON](report.json)、[圧縮試合行](shard-0.matches.jsonl.gz)、[検証記録](evidence.json) を保全した。全32行が14ラウンド完走・再演検証済み。ファイルの SHA-256 は検証記録にある。この実行はローカルのためActions Run IDはない。

同じコードSHAをチェックアウトして次を実行する。

```text
cargo run --release --locked --bin eval_harness -- --output target/i625-repro --code-sha 18ff12759b974eb38e38094968a79ad09e7afcb4 --players 4 --blocks 4 --seed-start 702560 --draft-seed-start 1702560 --candidate puct --baseline greedy --opponent greedy --draft-mode draft_10_7_simultaneous --cards fixture_4p --candidate-draft-ai card_value --baseline-draft-ai card_value --additional-action-space false --search-mode time-budgeted --decision-budget-ms 20 --puct-simulations 32 --puct-prior-temp 6 --smoke
python scripts/eval_report.py --root target/i625-repro
```

保全データを再集計する場合は、事前・終了マニフェストを同じ実行フォルダーへコピーし、圧縮試合行をその配下の `shard-0/matches.jsonl` に展開する。事前マニフェストのバイト列を保持して `python scripts/eval_report.py --root <実行フォルダー>` を実行すると、報告指標を再計算できる。
