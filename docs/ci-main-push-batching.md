# main push Rust CI の実測とバッチ化設計

2026-12-31 時点の `ci.yml` は main への push ごとに Rust CI（`changes` → `lint` → `cargo test (unit)` → `CI required`）を起動する。マージのたびに同じ検証が走り、大半はキャンセルまたは直後の変更で上書きされている。本書は 49 時間の実測と、スケジュール不発の環境でも成立するバッチ化案・見積もり・リスクを記録する。実装は未着手（構造的ワークフロー変更のため承認後に別 PR）。

## 1. 実測（main push の Rust CI）

- 計測窓: 2026-12-29T11:06Z〜2026-12-31T11:55Z（push run ベースで 49.1 時間）、取得 2026-12-31T12:10Z。
- 対象: Actions Runs API（workflow `ci.yml`、`event=push`、`branch=main`）の全 224 run。runner 分は各 run の jobs API の `started_at`〜`completed_at` の合計（1x runner、skipped job は 0 分）。
- 期間平均: **109.6 push/日**、**435.1 runner 分/日**（224 run / 889.3 分）、平均 3.97 分/run。

### 結果と「最終的に使われた量」

| 分類 | run | runner 分 | 分の占比 |
| --- | ---: | ---: | ---: |
| 合計 | 224 | 889.3 | 100% |
| success | 134 | 716.8 | 80.6% |
| cancelled | 89 | 170.9 | 19.2% |
| failure | 1 | 1.5 | 0.2% |
| 15 分以上の間隔で区切ったバーストの最終 run（検証結果が main の状態として残ったもの） | 75 | 402.9 | 45.3% |
| 最終 run 以外（同一バースト内で追い越されたもの） | 149 | 486.4 | 54.7% |

- cancelled 89 run（39.7%）はすべて、完了前に次の push が開始した追い越しだった（キャンセル 1 件あたり平均 1.92 分を消費）。
- 完了した 134 run のうち 60 run も 15 分以内に次の push で上書きされており、**実際に main の最終状態を検証したのは 75 run / 402.9 分（45.3%）** にとどまる。
- push 間隔は median 9.3 分、全体の 66.8%（149/223）が 15 分以内。同時並行マージのバーストが常態。

### ジョブ別の内訳

| job | 実行数 | runner 分 | 平均 |
| --- | ---: | ---: | ---: |
| cargo test (unit)（旧名と `unit 1/1` の合計） | 213 | 587.6 | 2.76 |
| rustfmt & clippy | 215 | 231.6 | 1.08 |
| cargo test（data specs 経路） | 215 | 36.2 | 0.17 |
| Detect changed files | 215 | 27.1 | 0.13 |
| CI required | 215 | 11.8 | 0.05 |

- 重いのは unit テスト（66%）と clippy（26%）。`changes` と `CI required` は合わせて 38.9 分（4.4%）で、ゲートを足しても軽い。
- main push の Rust CI は PR の `pull_request` / `merge_group` で実行済みの lint と unit テストを、マージ後の main に対してもう一度実行している。PR 側の必須チェック `CI required` とテストトポロジ（split/split3）はこのバッチ化の対象外とし、弱めない。

## 2. 設計案: push を心拍にした 4 時間バケット検証

`schedule` は 2026-12-28 の #4175 で不発（schedule イベント 0 件）が確認され #4202 で撤去された経緯があるため使わない。main push イベント自体を心拍にして、4 時間ごとに 1 回だけ検証する。

### 動作

1. `ci.yml` の `pull_request` / `merge_group` / `workflow_dispatch` 経路は変更しない。
2. main push の `changes` ジョブに軽量ゲート（gh api 2 回、数秒）を追加する。
   - **現在 HEAD ガード**: `repos/{repo}/git/ref/heads/main` の SHA が `github.sha` と違えば skip（追い越された push を起動しない）。
   - **バケット確認**: UTC 4 時間バケット `refs/tags/ci-main-batch/<YYYY-MM-DD>T<00|04|08|12|16|20>` が既に存在すれば skip。無ければ `main_verify_due=true` にする。
   - `changes` の既存 outputs（`rust` / `runtime`）に `main_verify_due` を AND で足し、`lint`・`cargo test (unit)`・`CI required` が従来どおり実行される。
3. バケットタグの記録は `CI required`（`gate`）ジョブの最後のステップが、検証成功後に `contents: write` で行う。キャンセル・失敗した run はタグを記録しないため、同じバケットの次の push が再試行する。
4. 手動の即時検証は従来どおり `gh workflow run ci.yml --ref main`（`workflow_dispatch`）。

### 代替案との比較

| 案 | 判定 | 理由 |
| --- | --- | --- |
| `schedule` で 1 日数回 | 不可 | 当リポジトリで schedule イベントが発火しない実績（2026-12-28） |
| `workflow_run` で別ワークフローから dispatch | 不要 | 心拍は push イベントであり、`changes` 内ゲートなら追加ワークフロー・追加 dispatch 権限なしで同等 |
| push 後 3〜5 分の debounce sleep でバーストをまとめる | 不採用 | 打ち切り待ちの runner 時間が 110 push/日 × 3 分 ≒ 330 分/日 で、現状 435 分/日にほぼ収束しない |
| main push の Rust CI を全面撤去し PR 検証のみ | 不採用 | 最大の削減だが main 上の検証が 0 になり、`nightly-gates-fallback` の起動契機も失う |
| **4 時間バケット + 現在 HEAD ガード（成功後にタグ記録）** | **推奨** | 追加基盤なしで 88% 削減、PR 検証は不変、手動検証も維持 |

### 既知の制約（tail 問題）

- バケット先頭の push を検証する leading edge 方式のため、同じ 4 時間バケット内の後続 push は個別検証されない。後続 HEAD は次のバケットの最初の push でまとめて検証される。
- マージが止まった場合、最後の push の HEAD は次の push（または手動 dispatch）まで main 上で検証されない。PR の必須チェックは同じツリーを検証済みであることが前提。必要なら Phase 2 として、`nightly-gates-fallback` の 24 時間ガード内で未検証 HEAD を `ci.yml` dispatch する（既存の 24 時間 claim を再利用）。
- skip された main push run も conclusion は success になるため、`nightly-gates-fallback` の `workflow_run` 起動契機は変わらず残る（実際の Rust 検証の有無は heavy gate 側の 24 時間ガードと各ゲートの検査が担保）。

## 3. 見積もり

2026-12-29〜31 の実測分布（push 109.6/日、平均検証 run 5.35 分、窓内のバケット数 × 5.35 分）から算出。ゲートの追加分は既存 `changes` + `CI required` 実測 0.18 分/push × 109.6 = 約 20 分/日。

| バケット | 検証 run/日 | 検証分/日 | ゲート分/日 | 合計/日 | 削減/日 | 削減率 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 現状 | 109.6 | 435.1 | 0 | 435.1 | — | — |
| 1 時間 | 24.0 | 128.3 | 20 | 148.3 | 286.8 | 66% |
| 2 時間 | 12.2 | 65.4 | 20 | 85.4 | 349.7 | 80% |
| 3 時間 | 8.3 | 44.5 | 20 | 64.5 | 370.6 | 85% |
| **4 時間（推奨）** | **6.4** | **34.0** | **20** | **54.0** | **381.1** | **88%** |
| 6 時間 | 4.4 | 23.6 | 20 | 43.6 | 391.5 | 90% |

- 推奨 4 時間の場合: 48 時間換算で 889.3 分 → 約 108 分（−約 780 分/48h）。直近 24 時間の全 CI（約 8,200 分）に対して約 4.6%。
- 検証 run はキャンセルされることもある（検証実行中に次の push が来た場合）が、その場合も次のバケットで最新 HEAD が検証される。

### 壁時計への影響

- PR の critical path・必須チェック・merge_group・split/split3・paths フィルタには変更なし（**0 秒の影響**）。
- 検証が走るときの main push run の所要時間は現状どおり（median 約 5.4 分、p90 約 6.6 分）。
- main 上の検証タイミングは最大 4 時間遅れ、かつ最後の push は次の push まで未検証（上記 tail 問題）。マージ判断は PR の必須チェックで行うため、マージの待ち時間は増えない。

## 4. リスクと緩和

| リスク | 緩和 |
| --- | --- |
| 最終 push の main 状態が未検証のまま残る | PR 必須チェックで同一ツリーが検証済み。必要なら Phase 2 の 24 時間 catch-up、または `gh workflow run ci.yml --ref main` |
| タグ確認・記録の失敗 | 確認 API 失敗は fail-open（検証を実行）。記録失敗は警告のみで終了し、次の push が再試行する |
| ゲート実装ミスで main 検証が永久に skip される | ゲート処理を Python スクリプト化して単体テスト、`tests/test_ci_lightweight_main.py` に契約テストを追加。`workflow_dispatch` 経路はゲートを通さない |
| skip run が `nightly-gates-fallback` を起動する | 起動契機・24 時間ガードは現状維持で heavy gate が自前で検査する。誤解を避けるため運用ドキュメントに明記 |
| 4 時間以内に複数マージした変更の main 検証がまとめて 1 回になる | 1 回の検証で最新 HEAD 全体を lint + unit テストする。PR 側の検証は各 PR で従来どおり |

## 5. 実装内容（2026-12-31）

- `.github/workflows/ci.yml`: main push の `changes` に `Main push batch gate`（HEAD ガード + UTC 4 時間バケットタグの確認）を追加した。`format-check` / `lint` / `test-unit` の実行条件に `main_verify_due` を AND で追加。`workflow_dispatch` と PR / `merge_group` 経路は対象外。`CI required` はバッチ skip を `validation_scope=main-batch-skipped` として受け入れる（全ジョブ skipped のときだけ成功）。
- タグは `gate`（`CI required`）ジョブの最後のステップが検証成功後に `contents: write` で記録する（`gate` ジョブだけに `contents: write` を付与）。初回実装ではゲート時点で claim していたが、検証中に次の push でキャンセルされた run がバケットを消費して検証が失われる挙動を main push で確認したため、成功後に記録する方式へ変更した。別ジョブ `record-main-batch` では job-level `if` が常に skip されたため、`gate` 内のステップに移した。キャンセル・失敗した run は同じバケットの次の push が再試行する。
- `scripts/ci_main_batch_gate.py`: ゲート処理（`--record` でタグ記録）。追い越された push は lookup せず skip、検証済みバケットは skip、API 失敗時は fail-open で検証を実行する。
- `tests/test_ci_main_batch_gate.py` / `tests/test_ci_lightweight_main.py`: バケット境界・追い越し・検証済みバケット・成功後のタグ記録・fail-open・workflow の契約と、`main-batch-skipped` の gate 判定をテストする。
- `docs/ci-performance.md`: 仕様表と main push のセクションを更新。

Phase 2（未検証の最終 HEAD を 24 時間ガード内で catch-up dispatch する仕組み）は今回の範囲に含めない。必要なら手動 `gh workflow run ci.yml --ref main` で即時検証できる。
