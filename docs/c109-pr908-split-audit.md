# C109 シュナップス蒸留者 — PR #908 切り分け監査

日付: 2026-12-19  
対象: PR #908 の C109。比較した main: `35246789de9c9a4b56a3f26ff62de91b542b7443`。

## 結論

C109 のカード定義と収穫時の交換処理は main に既にある。既存のフェイズ裁定に従えば、発動条件・対象・交換コストに修正を要する食い違いは見つからなかったため、コードは変更しない。PR #908 の同カードの定義も同じ交換内容であり、移植は不要。

| 項目 | 仕様・台帳の要点 | main の実装 |
| --- | --- | --- |
| 種別・カード自体のコスト・点数 | 職業、追加コスト・前提なし、0点 | `src/cards/band_c.rs` の C109 は `occupation`、空のコスト、前提効果なし。共通 `card` ヘルパーが 0 点・プレイ済み領域を設定 |
| 発動 | 各収穫の給餌フェイズ、任意、収穫ごと最大1回 | `HarvestFeedingOptionalExchange` を定義。`src/harvest.rs` の `finish_harvest_feeding` が給餌前に交換を処理し、`FeedingPlan.c109_cook` は真偽値なので1回の処理で最大1回 |
| 対象・交換 | 自分の野菜ちょうど1を食料5に交換 | 各プレイヤーの計画と本人の `played_cards`・`supply.vegetable` を照合。選択時かつ C109 所有かつ野菜1以上の場合に野菜1を引き食料5を加える。畑の上の作物や他プレイヤーの備蓄は使用しない |
| 未選択・不足 | 効果は任意。交換の支払いができなければ実行しない | フラグなし・カード未所有・備蓄野菜なしでは C109 の交換を行わない |

定義を確認する既存テストは `src/cards/band_c.rs` の `c109_schnapps_distiller_definition_and_feeding_exchange`。これは種別・カードコスト・点数・野菜1対食料5の定義を検査するが、実際の収穫実行や境界条件を検証するものではない。`data/bga-card-tests/C109.json` の normal / edge は選択・不選択の**仕様契約**であり、この監査で実行した Rust シナリオではない。既存処理の上記条件はコードを静的に確認した。

## 時点の相違と典拠

- `data/bga-card-base-ledger.csv` の C109 行に収録された日本語本文は畑フェイズと記載する。一方 `data/bga-card-specs/C109.json` は給餌フェイズを指定し、`docs/rule-decisions.md` の 2026-12-04 の決定は英語原文と BGA #72527 を根拠として給餌フェイズを採用している。本監査はその既存のプロジェクト決定に従う。日本語本文だけから給餌フェイズと断定したわけではない。
- 仕様 JSON の参照先には [日本語カードページ](https://agricola.cloudfree.jp/?p=2980)、[英語一覧](https://agricola.cloudfree.jp/cardlist_en/)、[Unofficial Compendium v4.1](https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1)、[BGA #72527](https://en.boardgamearena.com/bug?id=72527) が記録されている。これらは二次資料または実装側報告であり、公式正誤表ではない。今回の環境ではこれら外部ページや実物カードを再取得しておらず、過去の照合・裁定の記録を参照した。公式印刷物の独立した再検証はしていない。
- 仕様と台帳の `implementation_status` は共に `not_started` のままだが、実際には定義・処理が存在する。ステータス同士の整合検査が成功することは、コードの有無とステータスの一致を意味しない。本監査では定義修正に関係しない状態データを変更しない。

## PR #908 との差分と検証

PR #908 のファイル一覧は `gh api repos/cueikusuta/agricola-re-ai/pulls/908/files` をページングして取得した。C109 定義は野菜1から食料5への任意交換で、main の定義と同じ。仕様 JSON の同 PR 側の変更はレビュー・実装状態等であり、交換パラメータの移植は不要。compare API の merge base は `cc0220f944d2aa5a9c1e6a1f075a2234f1bba77b`（main と PR head は分岐）。

ローカルの `python3 scripts/validate_bga_card_specs.py`、`python3 scripts/check_bga_card_status_consistency.py`、`python3 scripts/card_verification_blockers.py`、`python3 scripts/validate_card_catalog.py` はエラーなし。これらは構造・状態等の検査であり、C109 の収穫動作を実行した結果ではない。Rust は指示に従いローカルで実行しない。ドキュメントのみの PR の Rust CI では変更パスにより Rust ジョブがスキップされ得るため、実際のチェック結果は PR で確認する。
