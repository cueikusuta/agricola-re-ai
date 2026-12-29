# data-specs-only 経路の Rust テストと Python 契約チェック: 重複分析と縮小見積り（2026-12-28）

## 対象

`data/bga-card-specs/**` のみを変更した PR では `ci.yml` の `changes` が `rust=false` / `data_specs=true` を返し、`cargo test` ジョブが `scripts/run_spec_tests.py` を実行する。本稿はこの経路の費用と、Python 側 `bga-spec-contract` との検証重複を切り分け、縮小できる範囲を見積もる。

## 24h の実測

- 2026-12-27〜12-28 にマージされた PR の Actions API 実測。`data/bga-card-specs/**` を触り、`src/`・`tests/`・`scripts/`・`Cargo.toml` を触らない PR の `cargo test` は **48 実行・合計 18,462 job 秒（5.1 job 時間/日）・平均 385 秒/回**。非 src PR の重いジョブの中で最大。
- 1 実行の内訳（job 161379347131 のログ、ジョブ全体 527 秒）:

| フェーズ | 秒 | 内容 |
| --- | ---: | --- |
| 統合テスト 5 ターゲットのビルド | 173 | 変更前の実行は `a006_storage_barn`・`ch02_b_onplay_simple`・`ch03_onplay_per_count`・`ch07_animal_holding_contracts`・`e078_sleight_of_hand_activation` の 5 ターゲット。after の実行（#4183 以降）は `b048_forest_stone` が加わり 6 ターゲットになった |
| 統合テストの実行 | 0.8 | 118 tests |
| `--lib` ユニットテストのビルド | 270 | `cargo nextest run --lib` |
| `--lib` ユニットテストの実行 | 81.4 | 4,558 tests |
| セットアップ・後処理 | ~2 | checkout / rust-cache / nextest |

**費用の支配要因はテスト実行ではなくビルド（443 秒 / 527 秒）** で、テストを何本落としてもビルドが残る限り削減幅は小さい。

## Python 側 `bga-spec-contract` との検証範囲

Python 側（`scripts/validate_bga_card_specs.py` は Pipeline Gates と `bga-card-contract` の push で実行、`test_bga_card_specs_builder.py` は後者）:

- spec JSON の JSON Schema 検証、base ledger 840 行との整合（ID・名称・kind・cost・printed_points・eligibility・review_status）
- `review.test_case_ids` の参照整合、`bga_checked` の未解決フィールド禁止
- `check_implementation_status`: base ledger・spec・Rust ソースの `implementation_status` 三者一致
- builder の再現性

Rust 側:

- `--lib` 4,558 件（うち spec 名を含むテスト 298 件、`const SPEC = include_str!(…/bga-card-specs/…)` 30 か所）: Rust の `CardDefinition`（cost / prerequisites / points / effects）と spec JSON の一致を assert
- 統合テスト 5〜6 ターゲット（変更前 118 件、after 実行時 6 ターゲットで 154 件）: ゲームプレイ実行に加え、spec JSON の値（eligibility・printed_points・cost parity など）を直接 assert

重複の切り分け:

| 検証項目 | Python | Rust |
| --- | --- | --- |
| schema・型・必須フィールド | ○ | − |
| cost vs base ledger | ○ | − |
| eligibility | ○（ledger 照合） | 統合テストが同じ値をハードコードで二重に固定 |
| test_case_ids の参照 | ○ | lib テストが spec と contract のケース一致を assert |
| `implementation_status` の整合 | ○（Rust ソースを読む） | lib テストが `== "tested"` 等を直接 assert |
| Rust の `CardDefinition` vs spec のゲームデータ | − | ○ |
| ゲームプレイ挙動 | − | ○（統合・lib） |

Python と完全に重複するのは「spec JSON の値をそのまま固定する assert」だけで、それらは 6 ファイルの統合テストと多数の per-card lib テストに散在する。**テスト本数を絞ってもビルド 443 秒は変わらないため、重複削除による費用対効果はほぼない。**

## 縮小案と実測（2026-12-28）

実測は `data/bga-card-specs/A006.json` の空白のみの変更（意味的差分なし）で data-specs 経路を起動して取った（実験 PR #4185、クローズ済み）。

| 構成 | ビルド | 実行 | ステップ計 |
| --- | ---: | ---: | ---: |
| 変更前（2 回呼び出し・`ci-test`） | 173 + 270 = 443 秒 | 0.8 + 81.4 = 82 秒 | 527 秒 |
| #4183（1 回呼び出し・`ci-test`） | 261 秒 | 59.8 秒 | 322 秒 |
| 1 回呼び出し・`ci-test-unit`（本 PR） | 93 秒 | 112.5 秒 | 207 秒 |

- 1 回の呼び出しでは 6 つの統合テストターゲット（`a006_storage_barn`・`b048_forest_stone`・`ch02_b_onplay_simple`・`ch03_onplay_per_count`・`ch07_animal_holding_contracts`・`e078_sleight_of_hand_activation`）と `--lib` がまとめてビルドされ、4,712 テスト（7 バイナリ）が 1 回のテスト実行になる。変更前の 527 秒の実行は 5 ターゲット（`b048_forest_stone` を除く）だったため、after は対象が 1 ターゲット多い。ビルドログの `Compiling agricola-re-ai` は 1 回だけなので、ターゲットを 1 バイナリに統合して削れるのはリンク時間だけであり、**ターゲット統合の削減効果はほぼない**。
- `[features]`（`perf-count-alloc` はベンチ用）はこの経路のビルド条件に影響しない。
- 最大の削減はプロファイル: `ci-test-unit`（opt-level 0、codegen-units 64）は実行が 59.8→112.5 秒に伸びるが、ビルドが 261→93 秒になる。`cargo test (unit)` ジョブと同じ狙い（`Cargo.toml` のコメント参照）。
- 24h 換算は同一ランナーでの独立反復ではなく、step 実測の比率（527→207 秒、0.393）を 24h の実測合計 18,462 job 秒に当てた試算: 約 7,250 job 秒/日になり、**削減は約 11,200 job 秒（3.1 job 時間）/日** の見込み（日々の所要変動を含まない）。#4183 分（322 秒、比率 0.611）だけでも約 7,200 job 秒/日。

その他の案（採用せず）:

| 案 | 削減/回 | 評価 |
| --- | ---: | --- |
| `--lib` を落とす | 351 秒 (66.6%) | Rust 定義 vs spec の一致が PR で走らなくなる。`tests/test_ci_data_specs_unit_tests.py` の回帰契約（#3681→#3690 の main 失敗）に反するため不可 |
| 統合テスト（5〜6 ターゲット）を落とす | 174 秒 (33.0%) | ゲームプレイ・spec parity が PR で走らなくなるため不可 |

## 本 PR の変更

`scripts/run_spec_tests.py` の `__main__` の cargo profile を `ci-test` から `ci-test-unit` に変更する。実行対象テスト・回帰契約（`--lib` と `--test` を両方含む）は変えない。選択ロジックは `tests/test_run_spec_tests.py`、回帰契約は `tests/test_ci_data_specs_unit_tests.py` で確認する。
