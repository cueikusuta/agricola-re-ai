# C133 兵士 — PR #778 切り分け監査

## 対象と結論

PR #778（終了時得点カード11枚）から `C133` 兵士だけを現行 `main` に切り分ける監査を実施した。カード仕様JSONと印刷本文を正とし、C133 専用の加点を単純に追加するだけでは「その資材は他の得点に使えない」という排他条件を満たせないため、今回の監査PRでは製品実装を行わない。必要な得点基盤を Issue #2385 に分離した。

## 重複・実行状況

- PR #778 に `atelier:external` ラベルが付与されていることは停止理由として扱わず、タスクの指示どおり維持する。
- 開いているPRを確認し、本文に `Part of #778` と `C133` の両方を含む別の切り分けPRは見つからなかった。
- GitHub Actions の in-progress workflow run 一覧は 0 件。これは確認可能な Actions 実行状況であり、外部実行環境の状態を意味しない。

## 印刷本文と現行 main の照合

現行 `main` の `data/bga-card-specs/C133.json` は、C133 を兵士 / Soldier とし、3人以上で使用可能、プレイコスト・前提なし、印刷点0、得点計算時に所有者の供給にある木材と石材のペアごとに1点、該当資材を他の得点に重複利用しない、と記録している。`review.status` は `needs_resolution`、実装状態は `not_started` であり、排他得点の語彙不足も記録済み。

同じく `data/bga-card-tests/C133.json` の例は、3石+2木から2点を得て石2・木2を使用済みとし、石1を他の得点用に残す。これは `min(wood, stone)` 組という本文解釈と整合する。

現行 main の `src/score.rs` には基本得点処理があるが、カード得点源間で資材を排他消費する共有 scoring context は確認できず、C133 の製品定義も存在しない。PR #778 の提案する Joinery との重複禁止処理も、得点源の資材割当を共有できる基盤なしに局所的な加点として移植すると一般の重複禁止条件を保証できない。したがって差分を捏造せず、基盤課題として追跡する。

## 追跡先

Issue [#2385](https://github.com/cueikusuta/agricola-re-ai/issues/2385) に scoring context/API、C133 の発動・対象範囲・コスト/プレイ条件、資材ペア計算、他得点源との排他、Joinery を含むテストの完了条件を記録した。Issue は C133 専用の後続作業で扱う。

## 参照

- 印刷本文・カード記録: `data/bga-card-specs/C133.json` と `data/bga-card-tests/C133.json`
- Lookout 2016 revised edition の印刷カード本文を仕様の正とする（公式典拠。印刷内容のカード名・本文は既存データに転記済み。公式ルールは改訂版ルールブックのスコア計算規則を参照）
- Agricola BGA Wiki C133: https://agricola.cloudfree.jp/?p=2956 （二次資料。対象範囲・効果の照合用）
- Agricola Revised Edition Unofficial Compendium v4.1 C133 entry （二次資料。資材排他の意味の補助照合。公式出典とは扱わない）

ゲームルールの不明点を推測で実装しない。今回の差分は監査記録のみで、保護対象の `.github/workflows/`, `Cargo.toml`, `tests/` は変更しない。

## Rust CI / CI required の結果（PR #2387）

- Rust CI (https://github.com/cueikusuta/agricola-re-ai/actions/runs/50518609377)
  - Detect changed files: SUCCESS
  - rustfmt: SKIPPED
  - clippy: SKIPPED
  - cargo test: SKIPPED
  - M1/M2/M7 seeded performance: SKIPPED
  - CI required: SUCCESS
- Pipeline Gates (https://github.com/cueikusuta/agricola-re-ai/actions/runs/50518609370)
  - Pipeline gates (spec/catalog/blockers): SUCCESS

SKIPPED は失敗扱いにしていません（docs のみの差分のため Rust ジョブはスキップ）。Rust 実装変更なしのためローカル cargo も未実行です。
