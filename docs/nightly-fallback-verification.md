# 夜間 fallback 初回 dispatch 確認手順（2026-12-29 00:42Z 以降）

`schedule` が発火しない前提で、`nightly-gates-fallback.yml`（成功した main Rust CI の `workflow_run`）から `scripts/ci_nightly_fallback.py` が各 workflow を最大24時間に1回 `workflow_dispatch` する経路を確認する。

## 初回に期待する挙動

- fallback は main の Rust CI が **成功** 完了したときだけ起動する。Rust CI が失敗・キャンセル、または main に push がなければ動かない。
- 対象の最新 main 完了 run の `createdAt` が24時間以上前で、進行中の main run がなく、UTC 日付ごとの claim tag がまだ無い場合だけ dispatch する。
- 2026-12-28 時点の最終 main run:
  - `g0-gate.yml` / `mode-verification.yml`: 00:42:36Z → **2026-12-29 00:42:36Z 以降に初回 dispatch 期待**。
  - `web-e2e.yml`: 08:46:34Z（workflow_dispatch）→ 2026-12-29 08:46:34Z 以降まで skip。
  - `ledger-daily-check.yml`: 08:08:50Z → 2026-12-29 08:08:50Z 以降まで skip。
- したがって 00:42Z と 08:08Z の間の fallback では **G0 gate と Mode-wide だけが dispatch され、web-e2e と ledger-daily-check は skip 表示になるのが正常**。

## 確認手順

1. 最新の fallback run を確認する。

```bash
gh run list --repo cueikusuta/agricola-re-ai --workflow nightly-gates-fallback.yml \
  --limit 5 --json databaseId,createdAt,event,status,conclusion,headSha
```

`event=workflow_run`, `status=completed`, `conclusion=success` を確認し、ログを見る。

```bash
gh run view <FALLBACK_RUN_ID> --repo cueikusuta/agricola-re-ai --log \
  | rg 'dispatch |dispatched |skip |claim tag|failed to dispatch|: .*Error'
```

期待ログ:
- `dispatch g0-gate.yml: no completed run within 86400s; claimed refs/tags/ci-nightly-gates/g0-gate/<YYYY-MM-DD>`
- `dispatched g0-gate.yml: workflow_dispatch run <RUN_ID> (<TIMESTAMP>)`
- `dispatch mode-verification.yml: ...` / `dispatched mode-verification.yml: workflow_dispatch run <RUN_ID> ...`
- 初回の web/ledger は `skip ...: latest main run is completed and within 86400s`。

2. 実 dispatch された run を確認する。

```bash
gh run list --repo cueikusuta/agricola-re-ai --workflow g0-gate.yml \
  --branch main --limit 3 --json databaseId,createdAt,event,status,conclusion
gh run list --repo cueikusuta/agricola-re-ai --workflow mode-verification.yml \
  --branch main --limit 3 --json databaseId,createdAt,event,status,conclusion
```

`event=workflow_dispatch`、対象 commit が main の current head、結論が `success` であることを確認する。claim tag は `gh api repos/cueikusuta/agricola-re-ai/git/matching-refs/tags/ci-nightly-gates` で確認できる。

## 各 workflow の期待挙動と見るべきログ

| workflow | 期待結果 | 見るべきログ / 成果物 |
| --- | --- | --- |
| `g0-gate.yml` | `gate` job success、G0 verdict `pass` | step summary の `**G0 verdict: \`pass\`**`、`g0-report` artifact。失敗時は `G0 is not pass; see the g0-report artifact for the hold/fail checks` |
| `mode-verification.yml` | `verify` matrix 全成功、`aggregate` success | ログの `verify matrix result: success`、`combined-mode-evidence.md` / `.json` artifact |
| `web-e2e.yml` | `browser-ui` job success | `Playwright browser scenarios (E2E)` と `Run actual Chromium 14-round tests (Full Game)` step が成功 |
| `ledger-daily-check.yml` | `ledger-check` job success、drift なし | ログの `LEDGER_SYNC_DAILY_CHECK rc=0`、summary の `ledger sync check clean (rc=0)`。rc=1 は drift、rc>=2 は checker error として job failure |

## 失敗時の対応・ロールバック

- fallback が `failed to dispatch or confirm: ...` で失敗した場合:
  - claim tag が作成済みで dispatch が確認できないなら、二重実行を避けるためまず run 一覧を確認する。
  - 対象 workflow を一度だけ手動実行する: `gh workflow run <workflow> --repo cueikusuta/agricola-re-ai --ref main`。
  - その日の claim tag を削除して再試行する場合のみ、`refs/tags/ci-nightly-gates/<workflow>/<YYYY-MM-DD>` を削除する（他の日・他 workflow の tag は消さない）。
  - 連続失敗や誤 dispatch が続く場合は `gh workflow disable nightly-gates-fallback.yml --repo cueikusuta/agricola-re-ai` で fallback を止め、原因確認後に手動 dispatch で運用する。
- `ledger-daily-check` が失敗した場合:
  - read-only のため自動 PR は作られない。summary の drift を確認し、通常の pre-merge gate PR で台帳を修正する。手動で status を書き換えない。
- `g0-gate` / `mode-verification` / `web-e2e` が失敗した場合:
  - artifact とログを確認し、同じ原因のまま無条件に再実行しない。修正 PR を経由し、必要なら `gh run rerun <RUN_ID> --failed` を1回だけ行う。
- 共通: fallback はあくまで保険であり、必須 pre-merge gate や可視の nightly 結果を bypass するために使わない。schedule が復旧した場合は、fallback と二重実行になり得るため、先に fallback の停止または重複観測を行う。
