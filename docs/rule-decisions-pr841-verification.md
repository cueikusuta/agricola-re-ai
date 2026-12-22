# PR #841（M8-2 未判断3件の公式出典照合）独立検証記録

- **検証日**: 2026-12-08
- **検証対象**: PR #841（`docs(rules): M8-2未判断3件（非隣接牧場・部屋数上限・設備なし野菜変換）の公式出典照合と判断記録の更新`、ブランチ `docs/resolve-rule-decisions-3-items`、着手時点で `OPEN`・未マージ）
- **検証範囲**: PR #841 が `docs/rule-decisions.md` へ提案した M8-2（#109）未判断3件の確定内容について、Lookout Spiele 公式サイト公開の2016年改訂版（Revised Edition）公式 PDF に直接当たって独立に検証した。実装コードおよび `docs/rule-decisions.md`・PR #841 自体は変更していない。
- **使用した公式一次資料**:
  - Lookout Games 公式ルールブック（2016年改訂版・英語版・全12ページ）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Lookout Games 公式付録（2016年改訂版・英語版・全12ページ）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

## 検証結果サマリー

| # | 論点 | PR #841 の結論 | 独立検証の判定 | 修正案 |
|---|---|---|---|---|
| 1 | 同一アクションでの非隣接な複数牧場 | 不可（確定） | **正しい**（公式一次資料で裏付けあり） | なし（補強出典1件を追記） |
| 2 | 部屋数の上限 | コンポーネント由来の独立上限なし、基本ルール上は農場ボード全15マスが上限（確定） | **正しい**（公式一次資料で裏付けあり） | なし |
| 3 | 調理設備なしの野菜→食料 | 可能、任意のタイミングで手元の野菜1→食料1（確定） | **正しい**（公式一次資料で裏付けあり） | なし（小見出し・手元限定根拠を補足） |

---

## 1. 同一アクションでの非隣接な複数牧場

- **PR #841 の結論**: 不可（確定）。最初の牧場は空いた連続マスであればどこにでも建てられるが、2つ目以降の牧場は同一アクション内で建てる場合を含め、既存牧場に辺で直交隣接（共通の柵スペースを共有）していなければならない。
- **独立検証の判定**: **正しい**。PR #841 が挙げた公式ルールブック・公式付録のページ番号、章見出し、引用文はいずれも公式 PDF 原文と一致しており、結論に誤りはない。修正案は不要。

### 公式出典の照合

1. **公式ルールブック p.4** — `General Overview > What Happens on Your Farmyard Board`
   > "Components in the same area of responsibility must be adjacent to one another: rooms to rooms, fields to fields, and pastures to pastures."
   - PR #841 の引用と完全一致。
2. **公式ルールブック p.8** — `Animal Breeding > Animal Husbandry Options`
   > "In a single action, you can fence as many pastures as you can afford. You can build your first pasture anywhere on your farmyard board—as long as the spaces are empty and contiguous. Any pasture you build after that must be adjacent to an existing one. Fences may only be built if they will create a fully enclosed pasture, with fences on all sides."
   - PR #841 の引用と完全一致。1アクションで複数牧場を建てる場合も、2つ目以降（"Any pasture you build after that"）は既存牧場に隣接しなければならないことが明記されている。
3. **公式ルールブック p.8** — `Animal Breeding > Details on Fencing`
   > "Adjacent pastures share fences that are bordering them."
   - PR #841 の引用と完全一致。
4. **公式ルールブック p.8** — `Animal Breeding > Details on Building Stables`
   > "Rooms, fields, and pastures must be adjacent to other rooms, fields, and pastures, respectively. This rule does not apply to stables."
   - PR #841 の引用と完全一致。
5. **公式付録 p.5** — `5 Terms and Phrases > Farm and Farmyard Board > Adjacent farmyard spaces, connected fence spaces`
   > "Farmyard spaces are considered adjacent if they have a common fence space between them, i.e. if they are orthogonally adjacent to the same fence space."
   - PR #841 の引用と完全一致。隣接が「共通の柵スペースを挟んだ直交隣接」であることを定義している。
6. **公式付録 p.7** — `6 Action Spaces > Fencing`
   > "How to build fences is explained on page 8 of the rule book."
   - PR #841 の引用と完全一致。
7. **（本検証での補強出典）公式付録 p.9** — `7 Variants > House Rules`
   > "Another popular house rule allows for incomplete pastures when building fences or ignoring the adjacency rule for pastures."
   - 牧場の隣接ルールを無視する扱いは明示的に「ハウスルール」として区別されており、基本ルールでは隣接が必須であることを裏付けている。

---

## 2. 部屋数の上限

- **PR #841 の結論**: コンポーネント由来の独立上限なし、基本ルール上は農場ボード全15マスが上限（確定）。部屋タイルの同梱数は意図的上限ではなく、レンガ部屋（1点/室）・石部屋（2点/室）の得点にも上限規定はない。
- **独立検証の判定**: **正しい**。PR #841 が挙げた公式ルールブック・公式付録のページ番号、章見出し、引用文はいずれも公式 PDF 原文と一致しており、結論に誤りはない。修正案は不要。

### 公式出典の照合

1. **公式ルールブック p.12** — `Number of Components`
   > "The only components that are intentionally limited in number are your five people, four stables, and 15 fences. If any other component that is available to all players runs out, use the goods tiles or improvise."
   - PR #841 の引用と完全一致。意図的に個数制限があるのはプレイヤーごとの人5・厩4・柵15のみであり、p.2 `Components > Tiles` の `23 wood room/field tiles` および `16 clay/stone room tiles` は共有コンポーネントであって上限ではない。
2. **公式ルールブック p.7** — `House Building and Family Planning > Adding Rooms > Details on Building a Room`
   > "If there is no legal space for a room on your farmyard board, you cannot add any more rooms."
   > "In a single action, you can build as many rooms as you can afford, one after another."
   - PR #841 の引用と完全一致。
3. **公式付録 p.5** — `5 Terms and Phrases > Farm and Farmyard Board > Farmyard spaces in rows and columns`
   > "There are 15 spaces on your farmyard board: 2 spaces are wood rooms at the start of the game; the other 13 can be used however you like. These spaces are organized in three rows and five columns, including your initial wood rooms."
   - PR #841 の引用と完全一致。基本ルール上の盤面総マス数が15（初期の木部屋2＋空きマス13）であることが明記されている。
4. **公式付録 p.6** — `6 Action Spaces > Farm Expansion: Build Rooms and/or Build Stables`
   > "You can build as many rooms and/or stables as you want. You are allowed to only build rooms or only build stables. Each new room must be orthogonally adjacent to an existing one."
   - PR #841 の引用（中略あり）と一致。
5. **公式付録 p.12** — `10 The Scoring in Detail`
   > "Clay rooms are worth 1 point each. For instance, if you have 4 clay rooms, you get 4 points."
   > "Stone rooms are worth 2 points each. For instance, if you have 4 stone rooms, you get 8 points."
   > "Each person you have in play is worth 3 points. Consequently, you can score at most 15 points for people, because you can have at most 5 people in play."
   - PR #841 の引用と完全一致。直前の `Fenced Stables`（最大4点）や直後の `People`（最大15点）には明示的な上限が書かれているのに対し、レンガ部屋・石部屋には得点上限の記載がない。
6. **（補足）特殊カード優先の原則**: 公式ルールブック p.11 `Hand Cards` に `"Played cards can change the rules: the text on a card always takes precedence over this rule book."` と明記されており、PR #841 の「特殊カードが盤面外・追加部屋等を定める場合はカードテキストが優先」という留保も公式ルールに合致する。

---

## 3. 調理設備なしの野菜→食料

- **PR #841 の結論**: 可能、任意のタイミングで手元（supply）の野菜1→食料1（確定）。畑の上の野菜は不可。調理設備は家畜の食料化を解禁し野菜の変換効率を1→2／3へ引き上げるものであり、素の1→1変換に設備は不要。
- **独立検証の判定**: **正しい**。PR #841 が挙げた公式ルールブック・公式付録のページ番号、章見出し、引用文はいずれも公式 PDF 原文と一致しており、結論に誤りはない。修正案は不要。

### 公式出典の照合

1. **公式ルールブック p.9** — `Harvest > Feeding Phase`
   > "Grain and vegetables in your supply are worth 1 food each."
   - イラスト注記:
     > "You can make millet gruel from grain …"
     > "… and eat your vegetables uncooked."
   - 同 `Details on the Feeding Phase`:
     > "Crops can provide a lot more food if you have [cooking] and [baking] improvements, which will be addressed in the next section. Animals can only be turned into food via [cooking] improvements. They do not provide food per se."
     （※ `[cooking]` / `[baking]` は PDF 原文中のアイコン表記）
   - PR #841 の引用と完全一致。
2. **公式ルールブック p.10** — `Major Improvements > Fireplaces and Cooking Hearths > Details on Fireplaces and Cooking Hearths`
   > "At any time, you can exchange grain—and vegetables—in your supply for 1 food each (see page 9), but you will get more food out of each grain if you take a “Bake Bread” action: each grain you bake turns into 2 food via a Fireplace and into 3 food via a Cooking Hearth."
   - PR #841 の引用と完全一致（小見出しとしては `Details on Fireplaces and Cooking Hearths` 内の記述）。調理設備の有無にかかわらず、手元の穀物および野菜を「任意のタイミング（At any time）」で1個＝1食料に変換できることが明記されている。
3. **公式付録 p.2** — `3 Major Improvements > Fireplaces and Cooking Hearths`
   > "Having a Fireplace or Cooking Hearth increases the food value of vegetables and allows you to turn animals into food (how much food you get is printed on the card)."
   - PR #841 の引用と完全一致。動物については "allows you to turn animals into food"（解禁）とあるのに対し、野菜については "increases the food value of vegetables"（食料価値の増加）と対比されており、設備なしでも野菜自体に食料価値（1食料）があることを裏付けている。
4. **（本検証での補強出典：畑の上の野菜が不可である根拠）公式ルールブック p.9** — `Cultivation > Details on Cultivation` および **公式付録 p.6** — `5 Terms and Phrases > Goods > Costs`
   - ルールブック p.9:
     > "You have no access to the crops on your fields until you harvest them, moving them to your supply (see next section)."
   - 付録 p.6:
     > "Goods on fields and cards must first be taken from them, before you can pay them."
   - PR #841 の「（畑の上の野菜は不可）」という限定も公式一次資料で明確に裏付けられる。

---

## 公式資料での裏付けに関する特記事項

- 上記3件のルール結論は、いずれも Lookout Games 公式サイト公開の2016年改訂版ルールブックおよび付録の明文のみで独立に裏付けられた。公式資料で裏が取れないルール主張は含まれていない。
- PR #841 が補助確認として参照している BGA Wiki（`https://en.doc.boardgamearena.com/Gamehelpagricola`）および BGA フォーラム（`https://hu.boardgamearena.com/forum/viewtopic.php?p=160646`）の記載については、本検証では一次資料ではないため直接の照合対象外とした（公式一次資料のみで3件とも確定可能）。
