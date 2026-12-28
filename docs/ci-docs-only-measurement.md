# ドキュメント系 PR の CI 計測と paths-ignore 検討（2026-12-28）

## 結論

直近24時間（2026-12-27〜12-28 JST、マージ済み 244 PR）を計測した結果、**ドキュメントのみ（`docs/**`・`*.md`）の PR に重いジョブはすでに走っていない**。`ci.yml` の `changes` ジョブが `dorny/paths-filter` で `docs/**`・`**/*.md`・`data/**`・`scripts/**` を除外しており、`rustfmt & clippy`・`cargo test`・`cargo test (unit)`・`cargo test (integration …)`・パフォーマンステストはすべて `skipped` になっていた。したがって、**docs-only PR 向けの追加 paths-ignore は不要**であり、`ci.yml` の `pull_request` に workflow レベルの `paths-ignore` を付けると `CI required` が報告されず必須チェックが通らなくなる（`ci.yml` 冒頭コメントのとおり、ドキュメントのみでも workflow 自体は起動させる必要がある）。

一方で、`src/` と `.github/` を含まない 85 PR には重いジョブが大量に走っていた。これはほぼすべて `data/bga-card-specs/**` 等の `data/**` 変更に由来する。追加の paths-ignore で削るべき対象があるとすれば docs-only ではなく `data/**`（specs / 台帳）側であるが、Python テスト・Rust の spec テストが実際にそれらのファイルを読むため、単純な除外は覆盖率を落とす（下記「提案」参照）。

## 計測方法

- データ源: GitHub Actions API（`gh api`）と `gh pr list`。取得した時点の実測値。
- 対象: 2026-12-27〜12-28 の24時間にマージされた PR のうち、(a) 変更ファイルが `docs/**` と `*.md` のみの 15 PR、(b) `src/` と `.github/` を含まない 85 PR。
- PR ごとに変更ファイル一覧と、その PR の head SHA（および merge commit）に対する workflow runs と各 run の jobs を取得し、job 名ごとに実行時間を集計した。`skipped` の job は除外。
- 合計値は**1日あたりの job 実行秒**（複数ランナーの実時間ではなく、job ごとの duration の合計）。

## 結果 A: docs-only（15 PR）

| workflow | 起動回数 | 実行された job |
| --- | --- | --- |
| Rust CI | 15 | `Detect changed files` 81s、`CI required` 46s のみ。`rustfmt & clippy` / `cargo test` / `cargo test (unit)` / `cargo test (integration …)` / `M1/M2/M7 seeded performance` は 15 回すべて `skipped` |
| Pipeline Gates | 15 | `Pipeline gates (spec/catalog/blockers)` 193s（合計、1 回あたり ~13s） |

- main へのマージ push でも Rust CI は `Detect changed files` と `CI required` のみが実行され、重い job は走らない。
- 2 回は concurrency により cancel された。
- 15 PR 全体の合計は job 秒 約 320s（workflow 合計実時間 ~940s）。削減余地はほぼない。

## 結果 B: `src/`・`.github/` を含まない 85 PR（375 runs）

変更種別ごとの内訳（PR 数 / runs / 合計実時間秒）:

| 変更種別 | PR | runs | 実時間秒 |
| --- | ---: | ---: | ---: |
| data のみ | 36 | 184 | 38,608 |
| data+docs | 12 | 60 | 8,650 |
| data+scripts | 2 | 10 | 1,691 |
| data+tests | 2 | 11 | 1,476 |
| data+others 混在 | 3 | 17 | 4,727 |
| docs+scripts+tests | 7 | 28 | 5,893 |
| scripts+tests | 5 | 20 | 3,621 |
| tests | 4 | 15 | 2,497 |
| docs のみ | 10 | 20 | 842 |
| docs+md | 1 | 2 | 34 |
| md のみ | 2 | 4 | 63 |
| scripts のみ | 1 | 4 | 161 |

重い job の上位（実行回数・合計 job 秒）:

| job | 回数 | 合計秒 |
| --- | ---: | ---: |
| `cargo test`（data-specs 経路） | 56 | 21,995 |
| `Python unittest discovery` | 72 | 12,364 |
| `cargo test (unit)` | 15 | 2,843 |
| `cargo test (integration …)` 全シャード計 | 21 | 4,936 |
| `rustfmt & clippy` | 20 | 1,456 |
| `bga-spec-contract` | 54 | 1,144 |
| `Player fields and card reachability audits` | 35 | 1,059 |

`data` 系 PR だけで `cargo test` 35〜36 回（約 13,775s）と `Python unittest discovery` 36 回（約 6,597s）が走っており、重いジョブの大部分は `data/bga-card-specs/**` 変更に紐づく。

## 提案（paths-ignore の可否）

| 案 | 内容 | 判断 |
| --- | --- | --- |
| P0 | `ci.yml` の `pull_request` に `paths-ignore: ['docs/**', '**/*.md']` を付ける | **不可**。`CI required` が報告されず必須チェックが満たせない。docs-only は既に `changes` フィルタで重い job を skip 済みで、追加効果もない。 |
| P1 | `pipeline-gates.yml` に docs-only 向け `paths-ignore` を付ける | 効果は 13s/PR 程度（1日 ~3 分）で、必須チェックの扱いが未確認（branch protection API は 404）。費用対効果がなく保留。 |
| P2 | `script-tests.yml` / `card-audits.yml` の `data/**` パスを「Python テストが実際に読むファイル」に限定する | テストは `data/bga-card-specs/**`、`data/bga-card-tests/**`、`data/bga-card-base-ledger.csv` 等を実際に読むため削減幅は小さい。 |
| P3 | `data/bga-card-specs/**` のみの変更で走る Rust の `cargo test`（1回 ~6 分、1日 36 回 = 約 3.8 時間/日の job 秒）を縮小・別ジョブ化する | 削減効果が最大。spec JSON の検証は Python 側の `bga-spec-contract` と重複する部分もあり、Rust 側でしか検証できない範囲を切り分けられれば、paths-ignore ではなく「data-specs 経路のテスト対象を絞る」変更が有効。要別途判断。 |

## まとめ

- docs-only PR に対する paths-ignore の追加は不要（既に効果なし、`ci.yml` ではむしろ必須チェックが壊れる）。
- 24時間の重い CI 費用はほぼ `data/**` 変更（specs / 台帳）に集中しており、削減するなら P3（data-specs 経路の Rust テスト縮小）が本命。まずは計測結果の共有とし、実装は別途判断とする。
