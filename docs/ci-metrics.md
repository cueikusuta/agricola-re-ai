# CI メトリクスの計測手順と指標定義

GitHub Actions の実行履歴を Actions Runs API から集計し、CI 改善の before/after を同じ定義で比較するための手順です。集計スクリプトは [scripts/ci_metrics.py](../scripts/ci_metrics.py)、読み取り専用で GitHub へは一切書き込みません。

## 計測手順

```bash
# 直近24時間（既定）
python scripts/ci_metrics.py

# 期間を明示する（UTC）
python scripts/ci_metrics.py --since 2026-12-27T00:00:00Z --until 2026-12-28T00:00:00Z

# 機械処理用の JSON / Markdown をファイルへ
python scripts/ci_metrics.py --hours 24 --json --out ci-metrics.json

# 取得結果を保存して、あとでオフライン集計する
python scripts/ci_metrics.py --hours 24 --save-input snapshot.json
python scripts/ci_metrics.py --input snapshot.json

# skipped run を含める旧 critical path 定義も出せる
python scripts/ci_metrics.py --include-skipped-in-critical-path
```

- 前提: `gh` がログイン済みで、対象リポジトリの Actions を読めること（`repo` スコープ）。
- `--chunk-hours`（既定 6 時間）ごとに区切って取得します。Actions の run 一覧は **1 クエリ 1000 件で打ち切られる** ため、窓が上限に達したら自動で半分に分割して再取得します。上限到達の 6 回の半分割（最小でも 2 分未満の窓）でも 1000 件以上が返る場合は、欠測した snapshot を作らないようエラー終了します（fail closed）。24 時間で 6,000 run を超える日は 1 回の計測に数分かかります。
- `--save-input` の snapshot は正規化済みの run 配列です。比較対象の変更前後で同じ snapshot 形式を使えば、API の状態変化に影響されずに再集計できます。
- 期間は run の `created_at`（UTC）で判定します。窓の開始前に作成され、窓の中で完了した run は含みません。
- 計測結果を PR に貼るときは、実行時刻（UTC）・対象期間・取得コマンドを併記してください。途中で終わる実行中の run は完了集計から外れるため、期間が同じでも取得タイミングで数値がわずかに変わります。

## 指標定義

| 指標 | 定義 |
| --- | --- |
| run | Actions Runs API の workflow run 1 件。再実行（rerun）は同じ run の `run_attempt` が増える |
| 完了（completed） | `conclusion` が空でない run。`in_progress` / `queued` は完了集計から除外 |
| 成功（success） | `conclusion == success` |
| 失敗（failure） | `conclusion` が `failure` / `timed_out` / `startup_failure` |
| キャンセル（cancelled） | `conclusion == cancelled`。concurrency の `cancel-in-progress` や手動キャンセルを含む |
| スキップ（skipped） | `conclusion == skipped`。成功にも失敗にも数えない |
| 成功率 | `success / completed`（スキップとキャンセルは分母に含む） |
| キャンセル率 | `cancelled / completed` |
| 実行時間（分） | 完了 run の `updated_at - run_started_at`。workflow の壁時計で、ジョブの runner 時間の合計ではない |
| 平均分 / 合計分 | 実行時間の平均（完了 run のみ） / 合計 |
| bot 起点 | `triggering_actor.login`（空なら `actor.login`）が `[bot]` で終わる run。`workflow_run`・`schedule`・bot アカウントの `workflow_dispatch` が該当する |
| PR 起点 run | `pull_requests` が空でない run |
| event 別 | run の `event`（`pull_request` / `push` / `workflow_run` / `workflow_dispatch` / `issue_comment` など） |
| PR critical path | PR 番号と `head_sha` の組ごとに、その head に紐づく観測 run の最初の `created_at` から最後の `updated_at` までの経過を出す。`conclusion == skipped` の run は既定で除外する（ラベル・コメント起点の空実行が壁時計を延ばさないようにするため）。PR ごとに残すのは、head ごとの最初の run の作成時刻が最も遅い head（窓内で最後に観測した head）で、全観測 run が完了した head だけを集計し、中央値・p90（nearest-rank）・最大と最も遅い head の一覧を出す |

### 定義上の注意

- 実行時間は workflow run の壁時計です。同じ run 内の複数ジョブは並列なので「ランナー消費分数」の合計ではなく、run 単位の比較（before/after の相対変化）に使います。
- 失敗・キャンセル・スキップの合計は完了 run と一致します。`other` は `neutral` や `action_required` など上記以外です。
- bot 起点はログイン名だけで判定します。人間が `workflow_dispatch` した run や、人間の push で起動した `pull_request` は bot に数えません。`github-actions[bot]` が push したコミットで起動した `pull_request` run は `triggering_actor` が bot になるため bot 起点です。
- PR critical path は `pull_requests` が付いた run だけを対象にします。閉じた PR や、API が `pull_requests` を返さない run（ブランチだけの push など）は含まれないため、PR 数が少なく出ることがあります。PR の総数・マージ待ち時間ではなく、**Actions が同じ PR head 上で消費した時間**の指標です。`skipped` の run は既定で除外されます（旧定義と同じく含める場合は `--include-skipped-in-critical-path` を指定）。
- PR critical path の `complete` は「その head で観測した全 run に結論が出た」ことだけを意味し、PR の現在の head であること、`CI required` などの必須チェックが合格したこと、マージ可能であることは意味しません。必須チェックの結果は GitHub の PR チェック一覧で確認してください。
- 同じ PR でも head が複数観測された場合、採用するのは**その head の最初の run が最も遅い** head です。各 head の run の時刻だけが窓内にある場合、最後の push と一致しないことがあります（後行 run や head 間で期間が重なる場合）。
- `run_attempt > 1` の再実行は 1 件の run として最新 attempt の状態だけが返ります。過去 attempt の時間は含みません。

## 比較のしかた

1. 変更前後で同じ `--hours` または同じ長さの `--since`/`--until` を指定する。期間が重なる計測どうしは比較しない。
2. 変更前の snapshot を `--save-input` で保存し、変更後の計測と同じ期間・同じコマンドで集計する。
3. workflow 別の `run`・`成功率`・`平均分`・`合計分`・`キャンセル率` と、`PR critical path` の中央値・p90 を見る。合計分だけでは、PR 数やマージ数の変動と区別できない。
4. 1 日の run 数・稼働率は日や時間帯で変わるため、単日の数値ではなく同じ長さの期間（例: 変更前 24 時間と変更後 24 時間）で比べる。

## 計測例（2026-12-28 00:35Z 時点の直近24時間）

実行: `python scripts/ci_metrics.py --hours 24`

- 全 run: 6,110（完了 6,098 / 成功 4,688 / 失敗 471 / キャンセル 659 / スキップ 250）
- 合計時間: 21,660 分（平均 3.6 分）
- bot 起点 run: 587（10%） / PR 紐付き run: 1,273（21%）

| workflow | run | 成功率 | キャンセル率 | 平均分 | 合計分 | 失敗 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust CI | 1,088 | 43% | 26% | 7.8 | 8,465 | 333 |
| Script test suites | 634 | 85% | 9% | 4.1 | 2,595 | 35 |
| Browser UI E2E | 282 | 74% | 19% | 8.5 | 2,385 | 17 |
| Card and player audits | 687 | 96% | 2% | 1.9 | 1,321 | 6 |
| Pipeline Gates | 717 | 96% | 2% | 1.7 | 1,190 | 16 |
| G0 gate (real data) | 90 | 71% | 29% | 12.4 | 1,107 | 0 |
| Mode-wide Simulator Verification | 90 | 83% | 17% | 7.5 | 666 | 0 |

- PR critical path: 完了 34 / 実行中 4、中央値 9.7 分 / p90 36.3 分 / 最大 52.3 分。
- 24 時間で 6,110 run を返すため、6 時間ごとの分割取得を繰り返しています。1 クエリの 1000 件上限で欠測しないよう、窓が上限に達したら自動で半分割します。
- 以前の 24 時間サンプル（1,000 件）では Rust CI 173 件・平均 5.9 分・成功率 36% と出ていましたが、これは API の 1000 件上限で打ち切られた最初の 1 ページ分です。上の数値が分割取得後の全件です。

## この計測で見えた最大の無駄

**Rust CI のキャンセル実行（24 時間で 278 件 / 1,696 分）。** Rust CI の実行時間 8,465 分のうち 20% を、結論の出ないまま捨てられる実行が占めています。

- PR ブランチ: 109 件 / 1,158 分。後続 push や bot（rustfmt-autofix など）の再ディスパッチで置き換えられた run です。
- `main` ブランチ: 169 件 / 538 分。main への push で起動した Rust CI 240 件のうち **70% がキャンセル** されています（`cancel-in-progress: true` が `rust-ci-refs/heads/main` でも効き、連続マージで前の run を捨てる）。
- 参考: 同時期の失敗 333 件は 2,601 分で、失敗と合わせると Rust CI の実行時間の 51%（4,297 分）が完了以外の結論に終わっています。bot 起点の Rust CI は 123 件 / 1,498 分で、うち 114 件は `workflow_dispatch`（rustfmt-autofix からの再ディスパッチ）です。

最初の改善候補は、PR ごとに変化しない `main` のキャンセル（538 分/日）と、PR ブランチの二重実行の削減です。main のキャンセルは 2026-12-28 に main の Rust CI を 30 分バッチへ移す PR で対応済みです（[ci-performance.md](ci-performance.md) の「main の Rust CI は 30 分バッチ」）。変更前後は上記表と PR critical path で測れます。

## Ledger Sync 変更（#4176）の before/after 観測

#4176 で Ledger Sync の wake を `Rust CI` 完了のみに絞り、同期 PR ヘッド更新に 30 分の最小間隔を入れました。マージ後の効果を同じ定義で確認するための手順です。

### 観測対象と before 基準値

基準は #4176 マージ前の 24 時間（2026-12-27T01:03Z〜2026-12-28T01:03Z）です。取得コマンドは [scripts/ci_metrics.py](../scripts/ci_metrics.py) と Actions Runs API の branch 絞り込みです。

| 指標 | before（24h） | 取得元 |
| --- | ---: | --- |
| Ledger Sync workflow 全 run | 405 | `ci_metrics.py` の `workflows[name="Ledger Sync"].runs` |
| うち `event=push` / `event=workflow_run` | 222 / 183 | `ci_metrics.py` の `events` |
| Ledger Sync 合計分 | 624.4 | `workflows[name="Ledger Sync"].total_minutes` |
| Ledger Sync キャンセル率 / 失敗 | 18.5% / 20 | 同 row の `cancel_rate` / `failure` |
| ledger-sync/auto ブランチ CI run | 227 | `actions/runs?branch=ledger-sync/auto` の `workflow_runs` 件数 |
| 生成された同期 PR ヘッド数 | 43 | 同 branch run のユニーク `head_sha` 数 |
| マージされた ledger-sync/auto PR | 5 | `git log --merges` の subject |

### after の取得手順

1. マージ時刻（#4176 は 2026-12-28T01:38Z）から最低 1 時間空け、変更後の完全な 24 時間窓を取る。例: `--since 2026-12-28T03:00:00Z --until 2026-12-29T03:00:00Z`。before と同じ長さ（24 時間）にする。
2. 全体の集計と snapshot を保存する:

```bash
python scripts/ci_metrics.py \
  --since 2026-12-28T03:00:00Z --until 2026-12-29T03:00:00Z \
  --save-input work/ledger-after-snapshot.json --out work/ledger-after.md
python scripts/ci_metrics.py --input work/ledger-after-snapshot.json --json > work/ledger-after.json
```

3. `ledger-after.json` の次の値を before と並べる:
   - `workflows` の `workflow == "Ledger Sync"`: `runs`, `completed`, `success_rate`, `cancel_rate`, `avg_minutes`, `total_minutes`, `failure`
   - `events`: `event == "workflow_run"`（183 からの削減が主指標）、`event == "push"`、`event == "schedule"`（保険なので通常は少数）
   - `totals`: `runs`, `total_minutes`（他ワークフローの増減と混ざるため参考値）
   - `pr_critical_path`: `prs`, `complete_prs`, `median_minutes`, `p90_minutes`, `total_minutes`
   - `workflows` の `Rust CI` など他 5 workflow は全体値なので、Ledger 由来の分離は次の branch 集計で行う
4. ledger-sync/auto ブランチに限定した run 数とヘッド数を取る:

```bash
gh api --paginate --slurp \
  "repos/cueikusuta/agricola-re-ai/actions/runs?branch=ledger-sync/auto&per_page=100&created=%3E=2026-12-28T03:00:00Z" \
  > work/ledger-branch-after.json
python - <<'PY'
import json, collections
pages = json.load(open("work/ledger-branch-after.json"))
runs = [r for page in pages for r in page.get("workflow_runs", [])]
seen = [r for r in runs if r["created_at"] < "2026-12-29T03:00:00Z"]
print("runs", len(seen), "heads", len({r["head_sha"] for r in seen}))
print(collections.Counter(r["name"] for r in seen))
PY
```

5. マージされた同期 PR を数える:

```bash
git fetch origin main
git log --merges --since="2026-12-28T03:00:00Z" --until="2026-12-29T03:00:00Z" \
  --format=%s origin/main | grep -c "ledger-sync/auto"
```

### 判定の見方

- **主指標**: Ledger Sync の `events[workflow_run].runs` が before 183 から約 45 以下（`Rust CI` 完了 1 本分）に下がっていること。`Ledger Sync` 全体は 405 から約 267（push 222 + Rust CI 分 + schedule 数本）以下が目安。
- **副指標**: `ledger-sync/auto` ブランチの総 run 数（before 227）とユニーク head 数（before 43）。30 分スロットルで更新ヘッドが減っていれば総 run も下がる。
- **保護契約**: `active` / `approval_required` のヘッドが固定され、失敗・未完了のまま強制更新されないこと。`cancel_rate` が悪化していないことも確認する。
- **同期の正しさ**: マージ後の main で `python scripts/sync_card_ledger.py --check` が差分なしになること、および同期 PR と同じ head の `CI required` が成功していることを確認する。6h schedule と Rust CI wake が動いているかは `events` の `schedule` / `workflow_run` に 0 でない値があることで確認する。
- 単日の run 数はボリュームで上下するため、可能なら前後とも平日/同じ時間帯の 24 時間同士を比較する。比較期間の取得時刻（UTC）とコマンドを PR/レポートに併記する。
