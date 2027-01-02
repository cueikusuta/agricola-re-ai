# arena/* PR の CI 順序ゲート（fail-fast ordering）設計

2027-01-01 時点の 24h 計測に基づき、`arena/*` ブランチの PR で消費している runner 分を
「検証能力を落とさずに」削る設計。2027-01-01 に承認され、`arena/*` PR 限定で実装した
（[実装方針](#実装方針承認後)・[検証計画](#検証計画実装-pr)）。

## 前提

- arena は外部サイト「arena ai」で、自前の Rust ツールチェーンと cargo を持たない。
  そのため PR の検証は GitHub ホストランナー上の Actions が唯一のフィードバック経路であり、
  push ごとに run が増えること自体は避けられない。
- したがって「重いジョブを消す」「arena PR を draft 運用に変える」では、arena が失敗を
  自力で直すループを壊す（draft は arena 側の運用変更でもあり、本リポジトリだけでは決められない）。
- 削減対象は **走らなくてよかった run の分** に限る。テストの削除・条件の緩和・必須チェックの
  意味の変更は行わない。

## 24h 計測（2027-01-01 04:07Z 直近 24h、`arena/*` のみ）

計測方法: GitHub Actions API（workflow ごとに `created` で run を取得し、`head_branch` が
`arena/` で始まるものを集計）。分数はジョブごとに start→complete を 1 分単位で切り上げ加算
（GitHub の課金と同じ数え方）。以下すべて runner 分。

| workflow | runs | jobs | billed 分 | 内訳（job 結果） | 完了 run の結果 |
| --- | ---: | ---: | ---: | --- | --- |
| Rust CI (`ci.yml`) | 211 | 2,375 | 3,381 | success 1,160 / skipped 829 / failure 263 / cancelled 123 | success 88 / failure 93 / cancelled 29 |
| Browser UI E2E + Full Game (`web-e2e.yml`) | 168 | 891 | 2,019 | success 749 / failure 75 / cancelled 67 | success 71 / failure 73 / cancelled 23 |
| Script test suites | 160 | 160 | 213 | success 152 / failure 4 / cancelled 4 | 同左 |
| Ledger pre-merge gate | 183 | 183 | 183 | success 181 / cancelled 2 | 同左 |
| Pipeline Gates | 183 | 183 | 183 | success 181 / cancelled 2 | 同左 |
| Card and player audits | 128 | 128 | 128 | success 127 / cancelled 1 | 同左 |
| Card Japanese Effect Labels | 54 | 54 | 57 | success 54 | 同左 |
| その他（BGA Card Spec Contract, D001 Debug, Ledger gate override） | 57 | 57 | 18 | ほぼ skipped | — |
| **合計** | **1,144** | **4,031** | **6,182** | | |

- 対象 PR は 24h に作成・更新された `arena/*` PR 28 本。**すべて non-draft**（draft で開かれたものは 0）。
- 同時刻の全リポジトリは 2,699 runs で、arena が runs の 42%。分数では 6,182 分と、直近の
  1 日総量（約 1.1 万分規模）の過半を占める。
- 重い 2 workflow（Rust CI + E2E）で 6,182 分の 87%。この 2 つが失敗する割合が高い
  （Rust CI 完了 run の 44%、E2E 43% が failure）。

重いジョブ（billed 分の上位）:

| ジョブ | n | billed 分 | 平均分 | 結果 |
| --- | ---: | ---: | ---: | --- |
| Rust CI: cargo test (integration 1/1) | 126 | 599 | 4.2 | success 103 / cancelled 15 / failure 8 |
| Rust CI: cargo test (unit 1/1) | 124 | 515 | 3.7 | success 64 / failure 46 / cancelled 14 |
| Rust CI: M1/M2/M7 seeded performance | 211 | 400 | 1.6 | success 114 / skipped 81 / cancelled 16 |
| E2E: 4 shard 合計 | 516 | 1,480 | 2.3 | success 419 / failure 53 / cancelled 44 |
| Rust CI: rustfmt & clippy | 211 | 321 | 1.0 | success 147 / failure 53 / cancelled 10 |
| E2E: Build web server for E2E | 168 | 316 | 1.3 | success 158 / cancelled 10 |
| Rust CI: integration 1/2 + 2/2 | 100 | 410 | 3.6 | success 95 |
| Rust CI: unit 1/2 + 2/2 | 120 | 329 | 2.3 | success 99 / failure 16 |
| Script test suites: Python unittest discovery | 160 | 213 | 0.9 | success 152 / failure 4 |

### 無駄の内訳（順序を変えるだけで消える分）

| 現象 | 対象 runs | 消える billed 分 |
| --- | ---: | ---: |
| clippy / lint が落ちた run で、並走していた heavy ジョブ（unit/integration/benchmark） | 53 | 409 |
| 同一 HEAD の Rust CI が success でないまま走った E2E（failure 63 + cancelled 24） | 88 | 1,030 |
| **合計** | | **1,439（arena 分の 23.3%）** |

内訳の補足:

- Rust CI の失敗 93 run のうち、`rustfmt & clippy` の失敗が 46 run。その間 heavy ジョブは
  並走のまま完走している。
- E2E は `pull_request` で Rust CI と並走するため、Rust CI が赤（またはキャンセル）の push でも
  build-server + 4 shard を走らせている。E2E 168 run のうち同一 SHA の Rust CI が success
  だったのは 80 run（975 分）だけ。
- 参考: 同一 run 内で unit が落ちた run の integration + benchmark は 494 分。ただし
  integration を unit の後段に置くと green run の critical path が約 3.5 分伸びるため、
  今回は採用しない（後述「今回の設計に含めないもの」）。

## 採用した設計: 順序ゲート（fail-fast ordering）

**安いゲートが通ったあとにだけ重いジョブを走らせる。** 消すのは無駄な実行だけ。

1. **clippy を heavy ジョブの前提条件にする（`ci.yml`）**
   - 現状: `changes`（rustfmt 高速チェック）→ `lint`（rustfmt + clippy）と
     `test` / `test-unit` / `test-integration` / `build-unit-archive` / `benchmark` が並列。
   - 変更: heavy ジョブを `needs: [changes, lint]` とし、`lint` が success のときだけ実行する。
     `lint` 自体が `if` で skip される経路（main push の `main_verify_due=false`、docs-only、
     `data_specs_only` dispatch）は、heavy ジョブ側の既存 `if` で元から skip されており、
     `needs.*.result == 'skipped'` を「成功扱いにしない」条件付けにする。
   - `merge_group` / `workflow_dispatch` / main push の条件は変えない。
   - 効果: 409 分 / 24h。代償は green run の critical path +約 1.7 分（`lint` の平均実行時間）。
2. **同一 HEAD の Rust CI が success のときだけ E2E を開始する（`web-e2e.yml`）**
   - 現状: `pull_request`（opened/synchronize/reopened/ready_for_review + `paths:`）で
     Rust CI と並走。
   - 変更: PR 向けの起動を `workflow_run`（`workflows: ["Rust CI"]`, `types: [completed]`）に移し、
     `conclusion == 'success'` かつ同一リポジトリの PR で、draft でないときだけ実行する。
     `paths:` 相当の判定（web 関連パスの変更有無）は `select` に持たせる。
     `workflow_dispatch` と nightly fallback は現状どおり。
   - 効果: 1,030 分 / 24h。代償は web PR の初回 green までの待ち時間で、E2E 開始が
     Rust CI 完了後になる（green な Rust CI の中央値 5.1 分・p90 8.3 分）。
     ただし Rust CI が赤の push では E2E がそもそも走らないので、反復の wall はむしろ短くなる。

合計: **6,182 → 約 4,740 分 / 24h（−1,439 分、−23.3%）**。arena 以外の PR も同じ経路なので
全体でも同等以上に効く（arena は全 run の 42%）。

## 変わらないもの（arena の想定を壊さないための確認）

- **必須チェック `CI required` の意味**: `ci.yml` の集約チェックは従来どおり全 non-draft PR で
  報告され、lint / test / benchmark の結果を集約する。集約ジョブの条件は変えない。
- **failing WIP PR の扱い**: 失敗は今までどおり `CI required` を赤にする。むしろ clippy /
  書式の失敗は今までより早く（heavy ジョブ 0 分で）返る。
- **検証範囲**: テストの削除・skip・対象縮小は一切しない。green になる PR は従来どおり
  unit / integration / benchmark / E2E を全件通る。
- **draft 運用**: draft の間は runner を使わない既存動作を維持（arena は現状 non-draft なので影響なし）。
- **手動実行**: `gh workflow run web-e2e.yml --ref <branch>`、`workflow_dispatch`、
  `merge_group`、nightly fallback は従来どおり。
- **`CI required` が skipped になるケース**: `changes` が走る条件（非 draft の PR）は不変。

## 採用しなかった案とその数字

| 案 | 想定削減 | 却下理由 |
| --- | --- | --- |
| `arena/*` は重いジョブ（unit/integration/benchmark/E2E）を既定 skip し、ラベルまたは `workflow_dispatch` で実行 | 最大 5,400 分 / 24h（−87%） | arena にはローカル cargo がないため、これが唯一の検証手段。skip すると failing WIP PR でも `CI required` が通ってしまい、integration / E2E は main の 4 時間バケット検証にも入らない（main push の検証は lint + unit のみ）ので、壊れた変更がそのまま main に入る。 |
| arena PR を draft で開き、ready にしたときだけ CI を回す | ほぼ全量 | 起票側（外部サイト arena ai）の運用変更であり本リポジトリでは制御できない。また `CI required` が ready まで生成されず、arena の「赤を見て直す」反復が成立しない。今回の 28 PR はすべて non-draft。 |
| push 連打の抑止（一定時間デバウンス） | 数百〜千分 | GitHub Actions にデバウンス機構がなく、既に workflow 単位の `concurrency: cancel-in-progress` で追い越された run は止めている（24h で Rust CI 285 分 + E2E 163 分がすでにキャンセル済み）。 |
| unit 失敗時に integration + benchmark を止める | 494 分 / 24h | 効果はあるが integration が unit の後段になり green run の critical path が約 3.5 分伸びる。今回の設計に含めない。 |

## 実装方針（承認後）

承認（2027-01-01）は **`arena/*` PR 限定**。通常 PR の並列実行・`CI required` の意味・
検証範囲は変えない。

- `ci.yml`: lint のチェック本体を `.github/workflows/rust-lint.yml`（`workflow_call`）へ切り出し、
  2 つの呼び出しジョブに分けた。
  - `lint`: `pull_request` かつ `github.head_ref` が `arena/` で始まるときだけ実行。heavy ジョブの
    前提になる。
  - `lint-parallel`: それ以外の全イベント（通常 PR・main push・`merge_group`・`workflow_dispatch`）。
    従来どおり heavy ジョブと並列。
  - heavy ジョブ（`test` / `test-unit` / `test-integration` / `build-integration-lib` /
    `build-unit-archive` / `benchmark`）の `needs` に `lint` を追加。arena PR では `lint` が
    success のときだけ流れ、通常 PR では `lint` が skip されるので追加の待ちは生じない
    （`test-integration` は `always()` 条件のため `lint` の failure / cancelled を明示的に除外）。
  - `gate`: `LINT_EFFECTIVE` は `lint` / `lint-parallel` のうち実行された側（もう一方は skipped）。
    両方 success や両方 skipped の想定外状態は gate を失敗させる。
  - `rustfmt-autofix`: `lint` と `lint-parallel` のどちらの failure からも起動する。
- `web-e2e.yml`:
  - `pull_request` トリガは残し、`arena/*` の PR では `select` を skip する。
  - `workflow_run`（`Rust CI` / `completed`）を追加。`event == 'pull_request'`、`conclusion == 'success'`、
    同一リポジトリ（`head_repository.full_name == repository`）、`head_branch` が `arena/` で
    始まるときだけ `select` を実行する。
  - `select` では `workflow_run` のとき PR の draft / base を API で解決し、merge base と head の
    diff が web-e2e の `paths:`（`web/**`、`src/web.rs`、`src/web/**` ただし `src/web/tests.rs` を除く、
    `tests/e2e/**`、`package.json`、`.github/workflows/web-e2e.yml`）に触れていなければ
    `mode=none` で終了する。触れていれば従来のセレクタで対象を絞る。
  - `concurrency` グループは `github.event.pull_request.number` が無いとき
    `workflow_run.pull_requests[0].number` を使う。
- 契約テスト: `tests/test_ci_arena_ordering.py`（順序ゲートの条件）と
  `tests/test_workflow_push_contract.py`（autofix の needs）を更新。
- `docs/ci-performance.md` の早見表（`ci.yml` / `web-e2e.yml` の行）を更新。

## 検証計画（実装 PR）

1. 実装直後の 24h で arena の run を再集計し、このドキュメントの表を before/after で並べる。
2. `CI required` の意味が保たれていること: 非 draft PR のすべてで `CI required` が生成され、
   failure の PR では赤であることを確認。
3. green になった PR では E2E が必ず 1 回走って success であること（workflow_run 経路の
   取りこぼしが無いこと）を、green run 全件で確認。
4. PR critical path p90 の悪化幅が想定内（+1〜2 分、web PR は E2E 開始が後ろにずれる分）であること。
5. 手動 `workflow_dispatch` と nightly、`merge_group` 経路の回帰確認。

再計測は `scripts/ci_metrics.py --hours 24` と、このドキュメントの計測方法（workflow 別 run
取得 → job の start/complete から 1 分切り上げ集計）を併用する。

## 実装時の検証結果（2027-01-01）

- `ci.yml` の arena 経路は `arena/ci-ordering-probe`（一時 PR #4735）で確認した。
  `Detect changed files` → `rustfmt & clippy`（arena 側。`rustfmt & clippy (parallel)` は skip）→
  success 後に `cargo test (unit)` / `cargo test (integration)` が開始され、`CI required` は success。
- 通常 PR の経路は #4732 で確認した。`lint` は skip、`rustfmt & clippy (parallel)` と heavy ジョブが並列に走り、
  すべて success。
- `web-e2e.yml` の `workflow_run` トリガは default branch の定義で評価されるため、マージ前のブランチでは
  発火しない（プローブでは発火を確認できず、`pull_request` 側の `select` skip だけを確認）。
  マージ直後に arena ブランチで 1 回確認する。
- `build-server` は `pull_request` の draft に加えて `arena/*` でも skip する（旧条件では
  `select` が skip されてもサーバービルドだけ約 1.3 分走っていた）。

## 残余リスク

- `workflow_run` トリガは default branch の定義でのみ評価されるため、マージ前のブランチでは
  動作確認できない。マージ後に最初の arena PR で発火を確認し、発火しない場合は即 revert する
  （その間 arena PR の E2E は走らない）。
- `workflow_run` は fork PR でも base リポジトリの権限で走る。対象を同一リポジトリ
  （`head_repository.full_name == repository`）に限定する。現状の arena PR はすべて同一リポジトリ。
- `workflow_run` 化により、E2E の check が PR 上に出るタイミングが Rust CI 完了後にずれる。
  arena の「全チェック green を待つ」ロジックが `CI required` と E2E の両方を見ている場合、
  E2E チェックの出現が遅れる分だけ待ち時間が伸びる（E2E が赤のときも同様）。
- clippy gate により green run の critical path が約 1.7 分伸びる。60 秒目標からは遠ざかるが、
  1 日 409 分の削減と引き換えに選択した。

## マージ後実測（2027-01-02 JST）

`#4732`（2027-01-01T10:08:59Z）と `#4739`（2027-01-01T10:38:43Z）のマージ後、`#4688` の
fail-fast も含めて Actions API（workflow runs / jobs）の読み取りだけで再集計した。
分数は設計時と同じくジョブごとの start→complete を 1 分単位で切り上げて加算している。

- **post-gate**: `2027-01-01T10:40:00Z〜2027-01-01T23:41:01Z`（13.0h）
- **pre-gate**: `2026-12-31T23:41:01Z〜2027-01-01T10:40:00Z`（11.0h、同じ直近 24h の前半）
- **直近 24h**: `2026-12-31T23:41:01Z〜2027-01-01T23:41:01Z`
- 設計時の before は本文冒頭の 24h（`2027-01-01T04:07Z` 直近 24h）。
- `workflow_run` 経由の `web-e2e.yml` は run の `head_branch` が `main` になるため、
  branch ではなくトリガ元（arena）で帰属させて arena 分に合算した。

### arena/* 合計

| 期間 | arena runs | billed 分 | 24h 換算 | うち Rust CI | うち E2E | うちその他 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 設計時 before 24h（本文） | 1,144 | 6,182 | 6,182 | 3,381 | 2,019 | 782 |
| pre-gate 11.0h | 349 | 1,938 | 4,236 | 1,211 | 526 | 201 |
| post-gate 13.0h | 214 | 661 | **1,219** | 534 | 27 | 100 |
| 直近 24h | 563 | 2,599 | 2,599 | 1,745 | 553 | 301 |

- post-gate 13h の実測は 661 分で、24h 換算 1,219 分。設計時の見込み（6,182 → 4,743 分）を
  大きく下回った。
- ただし活動量も落ちている（arena ブランチ数 pre-gate 11/11h → post-gate 6/13h、runs/h
  31.7 → 16.4、設計時 before は 28 PR/24h・47.7 runs/h）。1 run あたりでは
  5.40 分（before）→ 5.55 分（pre-gate）→ **3.09 分（post-gate、−44%）**、
  1 ブランチあたり 221 分 → 176 分 → **110 分**。総量差の全部をゲートに帰属はできない。

### 無駄の内訳（ゲートが直接消した分）

| 現象 | 設計時の見込み | pre-gate 11h 実測 | post-gate 13h 実測 |
| --- | ---: | --- | --- |
| clippy / lint が落ちた run の heavy 並走（arena PR） | 409 分/24h | 8 run / 129 heavy 分（24h 換算 281 分） | **0 run / 0 分** |
| 同一 HEAD の Rust CI が success でない E2E（arena PR） | 1,030 分/24h | 28 run / 306 分（24h 換算 668 分） | **0 run / 0 分** |

- post-gate の arena `pull_request` Rust CI は 30 run。lint 失敗の 17 run は lint で停止し
  （run 壁 7〜10 分、heavy 10〜11 ジョブはすべて skip）、heavy 並走は 0 run。
  lint が success だった 12 run のうち 5 run が success、6 run は heavy 側で failure、
  1 run は途中キャンセルだった。
- arena `pull_request` の E2E は 30 run すべてで job が skip（0 分）。ゲート前は Rust CI が
  非 success の SHA でも 28 run / 306 分走っていた。
- 新しく増えた `workflow_run` E2E は post-gate に 35 run / 14 分。green な arena Rust CI 6 run
  （`10:38:48Z` 作成の 1 本を含む）のそれぞれに 1 本ずつ起動し、うち 6 run は select + build-server
  だけ実行して browser shard を skip した（web パス非該当のため mode=none、約 2〜3 分/run）。
  失敗 Rust CI に対する 29 run は全 job skip で 0 分。
- ゲート対象外の `workflow_dispatch` の arena Rust CI が post-gate に 12 run / 171 分
  （arena 消費の 26%）あり、設計どおり lint と heavy は並列のまま。12 run はすべて failure。

### 失敗 run の消費（全ブランチ、Rust CI + E2E）

| 期間 | failed run 数 | 失敗 run 消費（分） | 24h 換算 |
| --- | ---: | ---: | ---: |
| 設計時 before 24h（AGRI-183） | 251 | 2,735.5 | 2,735.5 |
| pre-gate 11.0h | 88 | 1,251 | 2,734 |
| post-gate 13.0h | 71 | 752 | **1,387** |
| 直近 24h | 159 | 2,003 | 2,003 |

- 直近 24h の CI + E2E 総消費は 6,923 分（CI 5,236 + E2E 1,687）で、設計時窓の 9,917.3 分から
  −30%。失敗 run 消費は 2,735.5 分から −27%、post-gate 換算では −49%。
- 失敗 run 消費のうち arena 分は直近 24h で 1,415 分（70.6%）、post-gate 換算で 767 分/24h。
- `#4688` の matrix fail-fast は post-gate でも動いている。`#4688` マージ後
  （`2027-01-01T04:07:28Z`〜`23:41:01Z`、19.6h）の失敗 run 28 件で、兄弟 shard 40 ジョブが
  cancelled され **84 分**（24h 換算 103 分）。設計時の見込み −105.5 分/24h とほぼ一致した。
  E2E 4 shard の兄弟キャンセルが 8 run（45 分）、split3 の unit 2 shard が 19 run（38 分）、
  integration 2 shard が 1 run（1 分）。`Full Game` の停止パスはジョブ API では判別できないため
  今回も未検証。

### 検証計画の結果

1. **24h 再集計**: 上記。13h の post-gate 窓と直近 24h を before と並べた。
2. **`CI required` の意味**: post-gate の arena PR Rust CI 30 run すべてで `CI required` が生成され、
   run が failure の 23 run と cancelled の 2 run では `CI required` も failure、success 5 run では
   success だった。draft / skip で欠ける run は無い。
3. **green な arena PR の E2E**: green になった arena Rust CI 6 run すべてで `workflow_run` の E2E が
   完了から 2〜3 秒後に 1 本ずつ起動した（取りこぼしなし）。対象 PR は web パスを触っておらず select が
   mode=none と判定して browser shard を skip した。別途手動 dispatch 1 run は full 4 shard success。
   green な arena PR で browser shard まで走る例はこの窓では発生しなかった。
4. **PR critical path**: post-gate 窓の `python scripts/ci_metrics.py` では対象 9 PR（完了 3）。
   中央値 4.3 分・p90 6.0 分で悪化の兆候は無い。サンプルが小さいため、設計時の見込み +1〜2 分の
   影響は判定できていない。
5. **dispatch / nightly / merge_group**: arena の `workflow_dispatch` は CI 12 run / E2E 1 run が
   通常どおり実行された。`merge_group` は窓内で発火なし。nightly fallback は通常どおり。
   通常 PR（非 arena）は `lint-parallel` のまま並列で走っている。
