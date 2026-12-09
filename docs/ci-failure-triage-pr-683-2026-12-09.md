# CI失敗調査の補足: PR #683（2026-12-09）

## 結論

オープンPR [#683](https://github.com/cueikusuta/agricola-re-ai/pull/683) の失敗チェックを確認した。既存の調査 [Issue #921](https://github.com/cueikusuta/agricola-re-ai/issues/921) で扱われていなかった対象である。

現時点で失敗しているのは Rust のテスト検証（`cargo test`）であり、PRの基点コミットでは同じ検証が成功している。したがって、失敗の所在は **PR差分側（またはPR差分との組み合わせ）** と分類する。追調査で失敗ログを取得し、D025 の台帳と Rust の種別が一致しないことを確認した。ソースコードやテストの修正は行っていない。

詳細なGitHub Issue: [#927](https://github.com/cueikusuta/agricola-re-ai/issues/927)

## 調査対象と比較点

- PR: [#683](https://github.com/cueikusuta/agricola-re-ai/pull/683)
- 基点（PR作成時点の `main` のコミット）: `ec0820d33d6d980a2991638262bb8ee7fe34062a`
- head（PRの先頭コミット）: `4d9f31d71ba7578b17ab570bf6d317595c7283ec`
- 失敗した実行: [Rust CI run 47453204650](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47453204650)
- 失敗したジョブ: [`cargo test`](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47453204650/job/145460105395)
- 比較に使った基点の成功実行: [Rust CI run 47395240352](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47395240352)

CI は継続的インテグレーション（変更ごとに自動実行される検証）。`main` は統合先の主枝、PR はプルリクエスト（変更の取り込み依頼）、head はPRの先頭コミットを指す。

## 結果

| チェック | PR head の結果 | 詳細 |
|---|---|---|
| `cargo test` | 失敗 | `cargo nextest run --release --locked --all-targets` のステップが失敗 |
| `CI required` | 失敗 | 個別チェックを集約する必須ゲート |
| `clippy` | 成功 | Rustの静的検査（警告などの検出） |
| `rustfmt` | 成功 | Rustの書式検査 |
| M1/M2/M7 seeded performance | 成功 | シード固定の性能・対局検証 |
| Python unittest discovery | 成功 | Pythonテスト群 |
| BGA card spec contract | 成功 | Board Game Arena（BGA）のカード仕様契約検査 |
| Pipeline gates | 成功 | 仕様・カード台帳のゲート |

基点コミット `ec0820d` では、Rust CI の `cargo test`、`clippy`、`rustfmt`、性能検証が成功している。head `4d9f31d` では `cargo test` のみ失敗し、ほかのRustチェックは成功している。これを根拠に、`main` にすでに存在した失敗ではなく、PR差分側に由来する可能性が高いと判断した。

## 失敗ログと修正前に確認する事項

追調査で [失敗ジョブのログ](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47453204650/job/145460105395) を取得した。`tests/m10_card_pool.rs:81` の `normalized_kind_agrees_with_code_for_implemented_cards` が、D025 の不一致（コードの `minor_improvement` と監査台帳の `multi_type`）で失敗している。ここで照合しているのは `docs/card-catalog-ae-audit.csv` の種別と Rust の `CardKind`。

PR は D025 を小進歩アクションで出すために `CardKind::MinorImprovement` で登録している。一方、現行 `main` のカード仕様には、畑・職業・大進歩として扱う範囲が未確定と記録されている。プレイ経路と配置後の分類をどう対応させるかは仕様とテストで確認する必要がある。[#729](https://github.com/cueikusuta/agricola-re-ai/pull/729) にも同じ10枚の実装があるため、修正前に重複する変更を照合する。

PR本文によると、より古いheadで発生した `tests/ch07_special_fields_contracts.rs` 内の `Cell::field_stones` 初期化不足は、後続コミットで修正された。現在のheadでは `clippy` が成功している。この過去の不具合を今回の `cargo test` 失敗原因と結び付ける証拠はないため、今回の原因とは扱わない。

## 再確認手順

```bash
gh pr checks 683
gh api repos/cueikusuta/agricola-re-ai/pulls/683 --jq '.base.sha, .head.sha'
gh api repos/cueikusuta/agricola-re-ai/commits/ec0820d33d6d980a2991638262bb8ee7fe34062a/check-runs
gh run view 47453204650 --log-failed
```

本記録は失敗原因の切り分けのみを目的としており、修正案の適用やコード変更は含まない。
