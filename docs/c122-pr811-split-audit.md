# C122 レンガ貼り — PR #811 切り分け監査

## 結論

現行 `main`（監査時点 `35246789de9c9a4b56a3f26ff62de91b542b7443`）の C122 は、印刷本文で確認できる費用軽減の範囲・条件と一致しており、本文に対する修正は不要だった。発動条件・対象範囲・コストの食い違いは確認されなかった。この PR は監査記録のみを追加し、既存の実装・仕様・台帳を変更しない。

## 印刷本文との照合

照合した本文の転記は `data/bga-card-base-ledger.csv` の C122 行（`card_text`）で、進歩と改築の粘土コストを1、部屋建設の粘土コストを2軽減する内容。構造化記録 `data/bga-card-specs/C122.json` は職業・プレイコストなし・前提なし・印刷点0を記録し、効果を `when_buying` の持続的な費用軽減としてモデル化している。仕様記録が参照する BGA カード情報wiki（日本語カードページ）と Unofficial Compendium v4.1 は二次資料であり、公式印刷物そのものとは区別する。Compendium の注記は、進歩（大小）・改築が各粘土1減、部屋が粘土2減、下限0、他の「減少」と併用可としており、仕様メモ・プロジェクト決定記録と整合する。

| 項目 | 印刷本文・確認済み解釈 | `main` の定義と処理 | 判定 |
| --- | --- | --- | --- |
| カード・プレイ条件 | 職業、プレイ費用なし、前提なし、0点 | `src/cards/band_c.rs` の C122 は `CardKind::Occupation`、空の `cost`、0点、前提効果なし | 一致 |
| 発動条件・持続 | カードを出した後、所有者の該当支払いに恒常的に適用 | `PassiveRule::Bricklayer` はカードプレイ時に登録され、各費用計算は所有者の `played_cards` に C122 がある場合に割引 | 一致 |
| 進歩の対象範囲 | 小・大進歩の粘土コストを1軽減 | `src/engine.rs` の大進歩費用処理と `src/cards/mod.rs` の進歩費用処理が粘土を1減額 | 一致 |
| 改築の対象範囲 | 改築の粘土コストを1軽減 | `src/engine/construction.rs` の改築費用経路が C122 の粘土割引を適用 | 一致 |
| 部屋の対象範囲 | 部屋建設の粘土コストを2軽減 | `src/engine/construction.rs::room_build_cost_for_round` は粘土家の部屋費用から2を減算 | 一致 |
| 下限・重複 | 費用は0未満にならず、他の割引と併用 | 費用計算は `saturating_sub` を用い、他の費用修正の後にも下限0を維持 | 一致 |

## 照合対象の実装箇所

- `data/bga-card-specs/C122.json` — 条件・割引量・対象範囲・持続性と、参照資料を記録。
- `data/bga-card-base-ledger.csv` — カード本文の転記とプレイ条件。
- `src/cards/band_c.rs` — C122 の職業定義および `PassiveRule::Bricklayer` 登録。
- `src/cards/mod.rs`, `src/engine.rs`, `src/engine/construction.rs` — 進歩・改築・部屋の費用計算。
- `docs/rule-decisions.md` の C122 項 — 0下限と他割引との重複を含む解釈記録。
- `data/bga-card-tests/C122.json` — 通常・進歩割引・部屋割引の既存ケースIDを仕様が参照。

## PR #811 の切り分け

PR #811 のファイル一覧は `gh api repos/cueikusuta/agricola-re-ai/pulls/811/files` をページングして取得し、`main...arena/13b29d6d-agricola-re-ai` は compare API で比較した。PR #811 の大きな共通変更をカード C122 の個別実装として持ち込むことはせず、上記の現行 `main` 実装と本文の照合結果に基づき監査のみを記録する。

## 重複確認・運用

- 着手時に PR #811 へ REST API で `atelier:external` を付与した。解除しない。
- 着手時に open PR の本文から `Part of #811` と `C122` の両方を含む切り分け PR を検索し、該当なし。
- 実行中 GitHub Actions を確認し、実行中の workflow 名に Hermes と識別できるものはなかった。Actions 外の Hermes 実行基盤の状態はこの GitHub API 確認からは断定しない。
- `.github/workflows/`、`Cargo.toml`、`tests/` は変更しない。新しい artifact は追加しない。

## 検証

- `python3 scripts/validate_bga_card_specs.py` — 成功、`errors: []`。
- Rust を含む検証は指示に従いローカル導入・実行せず、PR HEAD `84d2c7b7146f069b83bc985a3961d838f80b3b4d` の GitHub Actions `Rust CI` は **success**、`CI required` は **success**（[run](https://github.com/cueikusuta/agricola-re-ai/actions/runs/50546988159)）。ドキュメントのみの変更のため `cargo test`・性能確認・`rustfmt`・`clippy` は path filter により skipped。
