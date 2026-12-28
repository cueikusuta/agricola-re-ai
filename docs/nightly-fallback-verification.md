# 夜間 fallback 初回 dispatch 確認手順（2026-12-29 00:42Z 以降）

`schedule` が発火しない前提で、`nightly-gates-fallback.yml`（成功した main Rust CI の `workflow_run`）から `scripts/ci_nightly_fallback.py` が各 workflow を最大24時間に1回 `workflow_dispatch` する経路を確認する。

## 初回に期待する挙動

- fallback は main の Rust CI が **成功** 完了したときだけ起動する。Rust CI が失敗・キャンセル、または main に push がなければ動かない。
- 対象の最新 main 完了 run の `createdAt` が24時間以上前で、進行中の main run がなく、UTC 日付ごとの claim tag がまだ無い場合だけ dispatch する。
- 2026-12-28 時点の最終 main run:
  - `g0-gate.yml` / `mode-verification.yml`: 00:42:36Z → 最短 eligible 時刻は 2026-12-29 00:42:36Z。
  - `web-e2e.yml`: 08:46:34Z（workflow_dispatch）→ 2026-12-29 08:46:34Z まで skip。
  - `ledger-daily-check.yml`: 08:08:50Z → 2026-12-29 08:08:50Z まで skip。
- 00:42Z は**最短 eligible 時刻であり、発火時刻の約束ではない**。実際の dispatch は、その時刻以降に成功した main Rust CI 完了が届いたときに限られる。また 00:42Z と 08:08Z の間の fallback では **G0 gate と Mode-wide だけが dispatch され、web-e2e と ledger-daily-check は skip 表示になるのが正常**。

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
  --branch main --limit 3 --json databaseId,createdAt,event,status,conclusion,headSha
gh run list --repo cueikusuta/agricola-re-ai --workflow mode-verification.yml \
  --branch main --limit 3 --json databaseId,createdAt,event,status,conclusion,headSha
```

`event=workflow_dispatch`、結論が `success` であることを確認する。dispatch 後に main が進むのは正常な race なので、`headSha` が現在の main HEAD と一致しなくても異常扱いしない。確認時点の main HEAD ではなく、fallback が dispatch した時点の main として `createdAt` と `headSha` を記録する。claim tag は `gh api repos/cueikusuta/agricola-re-ai/git/matching-refs/tags/ci-nightly-gates` で確認できる。

## 各 workflow の期待挙動と見るべきログ

| workflow | 期待結果 | 見るべきログ / 成果物 |
| --- | --- | --- |
| `g0-gate.yml` | `gate` job success、G0 verdict `pass` | step summary の `**G0 verdict: \`pass\`**`、`g0-report` artifact。失敗時は `G0 is not pass; see the g0-report artifact for the hold/fail checks` |
| `mode-verification.yml` | `verify` matrix 全成功、`aggregate` success | ログの `verify matrix result: success`、`combined-mode-evidence.md` / `.json` artifact |
| `web-e2e.yml` | `browser-ui` job success | `Playwright browser scenarios (E2E)` と `Run actual Chromium 14-round tests (Full Game)` step が成功 |
| `ledger-daily-check.yml` | `ledger-check` job success、drift なし | ログの `LEDGER_SYNC_DAILY_CHECK rc=0`、summary の `ledger sync check clean (rc=0)`。rc=1 は drift、rc>=2 は checker error として job failure |

## 異常時の確認と引継ぎ（read-only）

この文書は観測・報告の手順であり、workflow の dispatch、rerun、claim tag の削除、設定変更を許可しない。必要な操作は管理者・運用責任者の明確な許可を得てから、別手順で行う。

- fallback が `failed to dispatch or confirm: ...` を出した場合:
  - まず fallback のログ、対象 workflow の run 一覧、claim tag の有無を確認して、run が実在するかを read-only で切り分ける。
  - `scripts/ci_nightly_fallback.py` は確認タイムアウト時も claim tag を保持して二重実行を防ぐ設計。タグの存在だけをもって失敗・再実行要と判断せず、run 一覧で存在が曖昧ならタグを維持したまま、run ID・tag・ログを管理者へ引き継ぐ。
  - 再 dispatch、タグ削除、fallback workflow の disable はこの文書の手順では行わない。管理者の判断と承認を待つ。
- `ledger-daily-check` が失敗した場合:
  - read-only のため自動 PR は作られない。summary の drift を確認し、原因・カードID・rc を T3 統合担当または Captain に報告する。台帳の修正は通常の pre-merge gate PR 経由で行い、status を手作業で書き換えない。
- `g0-gate` / `mode-verification` / `web-e2e` が失敗した場合:
  - artifact とログを read-only で確認し、失敗 job・step・run ID を記録して担当者へ引き継ぐ。同じ原因のまま無条件に再実行せず、G0/Mode の再評価をこの文書だけで起動しない。
- 共通: fallback はあくまで保険であり、必須 pre-merge gate や可視の nightly 結果を bypass するために使わない。schedule が復旧した場合は二重実行になり得るため、fallback の停止判断は管理者が行う。
