# 台帳のカードテキスト転記（Issue #542）

## 目的

`data/bga-card-base-ledger.csv` に `card_text` 列を追加し、各カードの**出典ページ本文どおり**の
カードテキストを転記する。仕様JSON（`data/bga-card-specs/*.json`）の要約での代用はしない。
取得できないカードは `notes` に理由を残す（本PRの実行では 840/840 枚を取得できたため
理由の記録は0件）。

## 出典と転記規則

- 出典は各行の `source_url`（BGA向けWiki <https://agricola.cloudfree.jp/> のカード詳細ページ）。
- 詳細ページの旧 `?p=` URL は301で現在の `/cardlist_N/` にリダイレクトする。リダイレクトを
  追跡し、ページ本文のテーブルにある `効果` 行の値行をそのまま転記する。
- `source_url` がBGA未実装一覧（`/unimplemented/`）の2枚（D025 魔女の踊り場 / D159 葦売り）は、
  その一覧ページの `説明文` セルを転記する。この2枚はカード一覧ページに載っていない。
- 文字は原文のまま（出典の誤字・表現ゆれも含む）。例: B058「このカードを出したときいすぐに」、
  E168「羊/猪 /牛1を得る」の空白は出典どおり。
- `<br>` による改行とHTMLのインデントは半角スペースに潰し、CSVの全フィールドを1行に保つ
  （E106 の資材変換表がこれに該当）。表意スペース（U+3000）は文字として保持する。
- BOM付きUTF-8・LF改行は台帳の既存形式を維持する。

## 使わなかったもの

- **WordPressのmeta description**: 途中で切れている（例: 「…左隣のプレイヤーの手札」で終わり
  「に入れる。」が欠ける）。PR #474 はこの切れ文を838行に載せている。PR #474（HEAD de50959）の
  `card_text` を本台帳の `card_text` と全840行で照合した内訳は、全文一致348行、前方一致の途中切れ
  459行、全文に ` 寸` の切れ残りが付いた27行、HTML実体参照 `&gt;` が未復号のまま切れた4行
  （E063/E064/E132/E142）、取得できずにテンプレートの断片 `((t=r.source` が混入した2行
  （D025/D159）。本PRで全840行を出典ページ本文から振り直した。
- 仕様JSONの効果要約（指示どおり代用しない）。

## 検証

- 詳細ページの `効果` 本文と一覧ページの `説明文` を照合: 838枚すべて一致（空白正規化後）。
  残り2枚は未実装一覧ページから取得。
- 文字 hygiene: 空文字0・前後空白0・連続空白0・HTML entity残り0・タグ残り0。
- CIゲート（`pipeline-gates.yml` の3本）をローカルで実行し全て errors: []:
  `validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py`。
- `tests/test_bga_card_spec_cost_gate.py`・`tests/test_bga_card_eligibility.py`: 12 passed。
- 台帳の行数840・列33（`card_text` は末尾）・ID重複0は validator 側でも検査される。

## 再現

```bash
python3 scripts/collect_card_text.py        # .work/card-text-cache にキャッシュ、robots.txt尊重
```

取得失敗時は `card_text` を空のまま `notes` に
`card_text_unavailable: <理由>` を追記する（今回は0件）。

## 曖昧なルール（レビュー時の確認事項）

- `AGENTS.md` §6（公式PDF・カード画像・カード原文データを入れない）および
  `docs/bga-card-specification.md` の「外部のカード説明全文・画像は収録しない」は、
  Issue #202 の仕様データ層（`data/bga-card-specs/`）と公式資料を念頭に置いた規定で、
  `scripts/collect_bga_card_data.py` も説明文をリポジトリにコピーしない設計だった。
- Issue #542 は台帳への原文転記を明示的に指示しており、PR #474 に続く今回のPRはその指示に
  従う。公式Lookoutのカード原文・PDF・画像は含まず、対象は第三者のBGA向けWikiの日本語参照文。
  台帳層での例外運用として妥当か、人間の確認を残す。
- **注記**: PR #571（AGENTS.md §6 の改訂）により、台帳 `data/bga-card-base-ledger.csv` の `card_text` 列への第三者のBGA向けWikiの日本語参照文の転記（`source_url` 付き・原文どおり）は台帳層の例外として正式に認められた。上記の旧 §6 引用は過去の文脈であり、現行ルールとは整合済み。