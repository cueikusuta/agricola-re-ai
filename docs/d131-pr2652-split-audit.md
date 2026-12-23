# D131 職人技術奨励者 — PR #2652 切り分け監査（main は本文どおり実装済み）

監査日: 2026-12-21 (UTC)

対象: PR #2652 からのカード **D131 職人技術奨励者 (Craftsmanship Promoter)** の切り分け。GitHub上の現行タイトルは「台帳更新の機械処理: implementation_status をコード実態へ同期する」であり、D131 は複数カードの状態同期対象の1枚として含まれる。

監査対象 `main`: `39a5e5c3626390e8bd5171c10d8fee545446f02e`

## 結論

- 現在の `main` には D131 の本番カード定義があり、印刷本文と照合した発動条件・対象範囲・カード自身のコスト・対象となる大進歩の支払いに食い違いは **0 件**。
- PR #2652 から移植する D131 のコード差分は **0 件**。ページング取得した PR ファイル一覧で確認できた D131 仕様 JSON の差分は `review.implementation_status` の `implemented` → `not_started` だけで、カード定義やルールの変更ではない。PR #2652 のブランチは現在の `main` と分岐しており、compare API は `diverged`（`main` より28コミット遅れ、3コミット先行、merge base `cdec988d4517e06d5778cb37dc51c7a81cea00fa`）。この古いブランチの状態変更は取り込まず、現在の `main` の実コードを基準にした。
- 本 PR はコード・仕様 JSON・台帳・テストを変更せず、この監査記録だけを追加する。

## 印刷本文との照合

印刷本文は `data/bga-card-base-ledger.csv` の D131 行にある許可済み `card_text` 転記と、`data/bga-card-specs/D131.json` の構造化仕様を照合した。原文全文やカード画像は本書に複製しない。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
|---|---|---|---|
| 種別・プレイコスト・印刷点 | 職業。プレイコストなし、0点 | `src/cards/band_d.rs` の `card("D131", CardKind::Occupation, vec![], …)`。同ファイルのヘルパーは `points: 0`・`PlayedArea` を設定 | 一致 |
| プレイ時の発動 | 出したとき、所有者が石材1をすぐ得る | `CardEffect::OnPlayGain { good: Good::Stone, amount: 1 }`。`data/bga-card-tests/D131.json` の `D131-on-play-gain-stone` も石材0から1への変化を契約化 | 一致 |
| 常時効果の条件 | D131を出した後、実際の「小さい進歩」アクションを行うときに適用 | `PassiveRule::AllowMajorViaMinorScoped` はプレイ済みカードの効果として解決される。対象アクションは `MinorImprovement`。カード効果による単なる「小さい進歩のプレイ」は別の `PlayMinorEffect` として扱われ、D131の条件にならない | 一致 |
| 対象範囲 | サプライボード下段の大きい進歩 | `MajorViaMinorScope::SupplyBoardBottomRow` はレンガ窯・石窯・家具製作所・製陶所・カゴ製作所の5枚に一致。上段のかまど2/3・調理場4/5・井戸は対象外 | 一致 |
| 大進歩の支払い | 対象大進歩は通常のコストを支払う。D131による割引・無料化はない | D131の `cost_override` は `None`。`src/engine/improvements.rs::major_cost_with_cards` は上書きがない場合 `Improvement::cost()` を使う。実エンジンテストではレンガ窯の通常費用（粘土3・石材1）を差し引く | 一致 |

## `main` の照合箇所と既存テスト

- `src/cards/band_d.rs` — D131 は職業・コストなし・0点。出したときの石材1獲得と、下段大進歩への `AllowMajorViaMinorScoped` 権限を定義する。`cost_override: None` である。
- `src/cards/types.rs` — `SUPPLY_BOARD_BOTTOM_ROW_MAJORS` と `MajorViaMinorScope::SupplyBoardBottomRow.matches()` が、下段の5枚を同じ集合として使う。
- `src/alt_action_access.rs` — `MajorAccessRule::d131_craftsmanship_promoter()` は下段の大進歩を `MinorImprovement` 経由で許可する。`d131_allows_lower_row_majors_via_minor_action_and_rejects_upper_row_and_non_action` は下段全5枚を許可し、上段全5枚（井戸を含む）と `PlayMinorEffect` を拒否し、供給不足・市場から除かれた大進歩も拒否する。`engine_meeting_place_executes_lower_row_major_with_d131_and_rejects_upper_row` は集会所での実購入、井戸の拒否、レンガ窯の通常支払いを検証する。
- `src/improvement_acquisition_rules.rs` — `c027_and_d131_major_in_minor_slot_and_stone_discount` は D131 の石材割引を0として扱い、対象下段大進歩に別の価格を与えないことを固定する。
- `tests/e2e/d131-meeting-place.test.cjs` — 実カードを出した後の集会所 UI で、下段候補と除外対象、および購入時の支払い選択を検証する。保護対象の `tests/` は本 PR では変更していない。

## 典拠と曖昧さ

- `data/bga-card-base-ledger.csv` の D131 `card_text` は印刷本文の転記であり、AGENTS.md §6 の例外に従って照合に用いた。本文自体の全文は監査記録に再掲しない。
- `data/bga-card-specs/D131.json` は `review.status: "bga_checked"`、`unresolved_fields: []`。カードの効果・対象5枚・通常コストを記録している。`docs/rule-decisions.md` の「2026-12-14 Lane-C Batch C2-5」D131項も同じ解釈を記録する。
- Lookout Games の2016年改訂版公式ルール（[公式ルール PDF](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf)）は、基本大進歩10枚がサプライボードの2行に配置される根拠として参照した。D131固有の本文確認と条件の補助照合には、仕様 JSON が参照する非公式 Compendium v4.1 と BGA カード情報ページ（[D131](https://agricola.cloudfree.jp/?p=2790)）を用いた。これらは一次出典ではない。
- 条件と対象の補助確認には BGA の開発者回答を使った：[#73640](https://br.boardgamearena.com/bug?id=73640) は「小さい進歩をプレイする」だけの効果と実際の「小さい進歩」アクションを区別し、[#103994](https://br.boardgamearena.com/bug?id=103994) は井戸が上段であることを確認する。いずれも公式ルール本文ではなく、BGA上の裁定として扱う。
- 物理カード画像・公式 PDF はリポジトリにも PR にも追加していない。D131仕様に未解決項目はなく、発動条件・対象・費用の確定に残る曖昧さは見つからなかった。

## 着手時の重複・実行確認

- 着手時に REST API で PR #2652 に `atelier:external` を追加し、解除していない。
- open PR をページング取得し、本文に `Part of #2652` と `D131` の両方を含む既存の切り分け PR は見つからなかった。`scripts/ai_tasks.py queue` は、環境の `gh api` が `--slurp` に対応せず実行できなかったため、この条件は直接のページング REST API 検索で確認した。
- GitHub Actions の `in_progress` 一覧に Hermes と識別できる実行はなかった。PR #2652 の取得可能な最新 Atelier メタデータも `work_failed` で、`running` ではない。一方、Hermes の非公開実行盤は照会できず、`gh gist list` は `Resource not accessible by integration`、Hermes コネクタは `unsupported` だったため、非公開盤に進行中実行がないと断定はしない。確認可能な情報に停止理由となる running 実行はなかった。

## 検証

- `python scripts/card_spec_diff.py D131` — コード実装状態は台帳・仕様とも `implemented`。検出された差は台帳 `review=inventory_only` と仕様 `review=bga_checked` の記録状態だけで、今回の発動条件・範囲・費用とは無関係のため変更しない。
- 本 PR は docs-only。ローカルで Cargo / rustc は実行しない。差分整合性と GitHub Actions の `Rust CI` / `CI required` は PR の最新 HEAD で確認し、結果と run URL を PR 本文に記録する。
