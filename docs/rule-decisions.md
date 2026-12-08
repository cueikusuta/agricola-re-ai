# ルール解釈記録

実装中に公式ルールと設計の不一致・曖昧さを発見したら、ここに典拠・候補・影響範囲・人間の決定を記録。

- 現状：未判断事項なし（2026-12-08：M8-2 時点の未判断3件を公式ルールブック・付録および BGA Wiki にて確定済み）。

## 2026-11-04 公式付録に基づく確認済み修正

- **畑の得点**：0〜1枚は-1点、2/3/4/5枚以上は1/2/3/4点（Appendix p.11、"Field Tiles"）。初期ドラフトの誤った計算を修正。
- **パン窯**：Clay Ovenは1回のパン焼きにつき穀物ちょうど1→食料5、Stone Ovenは最大2→各4（Appendix p.2、"Major Improvements"）。上限を修正。
- **調理による野菜の食料化**：暖炉は野菜1→食料2、調理場は野菜1→食料3（Appendix p.2）。フリー変換を更新。
- **追加タイル**：4択の1つを選ぶとラウンド中ほか3つも使用不可。林の木材は選ばれなくても保持（Appendix p.8）。

### 追加で公式照合が必要

- パン焼きに複数の改善を同時利用する場合の細部指定を、現在の`bake: u32`から改善ごとの割当へ拡張すること。
- 柵の内部仕切り・牧場の拡張と分割の一般形を実装すること。
- [確認済み] 動物・資源・作物の一般供給は、物理トークンが不足したら代用品を使える。ルール上の有限上限にはしない。

## 2026-11-04 M1追加検証：柵とパン焼き

- **牧場内の分割**：既存牧場を内部柵で分けることは認められる。2016年リバイズド版公式付録 p.7（Fencing）・ルールブック p.8（Animal Husbandry）。完成済みの外周柵を取り壊すことは認められない。`FenceDetailed` は分割後の牧場領域と家畜の配置を明示する。
- **パン焼き時の設備選択**：公式ルールブック p.10・付録 p.2。交換はいつでも自由な「パン焼き」アクションがある時だけ。各Clay Ovenは1粒を食料5、Stone Ovenは最大2粒を各食料4にする。複数設備の選択は新しい `BakeAllocation` で外部ポリシーから明示できるようにする。
- **追加したモデル**：`SowDetailed`・`BuyDetailed`。旧来の整数 `bake` はテスト互換のため残し、決定的な割当を実行する。
- **未解決**：入手した動物をどの牧場に割り当てるかと繁殖後の移動のルール細部、カードフックと収穫ポリシーのログ完全再現性は引き続き受け入れ前の検証対象。


## Issue #27: 大きな進歩の購入方法（2016改訂版）

- 公式付録 p.2「Major Improvements」：全10枚の建築費・得点・工房変換。かまど（Fireplace）を保有していても、調理場（Cooking Hearth）を**建築費で購入**できる。既存のかまどを返却するのは代替手段であり強制ではない。
- 新しい `Detail::BuyWithMode` は `PurchaseMode::Pay` と `PurchaseMode::Exchange(Fireplace2/Fireplace3)` を明示できる。従来の `Detail::Buy` は互換性のため自動交換を継続。
- 2016年版の付録 p.2 は https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf 。カード本文や画像を公開リポジトリへ含めない。

## 2026-11-04 公式ルールブックp.12：一般供給の有限性

- 公式ルールブック末尾の「Number of Components」は、各プレイヤーの**人5、厩4、柵15**だけを意図的な個数上限とし、それ以外の共有トークンが不足した場合はgoods tilesまたは代用品を使用できると明記する。
- よって羊18/猪15/牛13、木30/粘土24等は同梱の物理的なコマの数であり、ゲーム内の獲得数の上限ではない。シミュレーターでは一般供給を有限化しない。Game::validate は個人コマの上限をチェックする。
- 根拠：https://lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf p.12、Number of Components。

## Issue #45: 厩の設置場所（2016版ルールブック p.8）

- 「Farm Expansion」で新しい厩を建設できるのは、部屋・畑・牧場タイルのない農場マスだけ。すでに牧場になったマスに厩を後付けするのは不可。
- 逆方向（先にタイルのないマスに厩を建て、後からそのマスを柵で囲う）は合法。囲いの中の厩はその牧場の収容能力を倍増する。
- `build_stable` は `Tile::Empty` のみ受け入れ、`build_pastures` は既存の厩を囲う処理を維持する。失敗時の不変性と順序の回帰テストを追加。
- 根拠： https://lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf p.8。

## 2026-11-08 M8-2 詳細操作API監査（#109）

対象：`Game::validate_action` / `Game::apply` / `Game::apply_free` と `SimpleDetails` の候補集合。
回帰テスト：`tests/m8_detail_api_audit.rs`（18件、`cargo test --test m8_detail_api_audit`）。

- **確認できた受理**：`SimpleDetails` が作らない詳細も、共通検証器が受理することを確認した。柵の複数牧場（1アクションで2牧場）、畑の任意マス・2マス目以降の隣接要求、部分播種と作物混在、2室+厩の同時建設、牧場/厩/ペット/調理/破棄の混在配置、炉→かまどの順の明示パン焼き、かまどを購入費で買う選択、給餌順序の明示、収穫前の作業取消不能性、フリーアクションの変換・調理・破棄・再配置、播種のみ／新規開墾マスへの播種。
- **確認できた拒否**：重複・非連結・重なり牧場、未接続の2枚目畑、種不足・重複播種、厩の部屋マス設置、牧場の異種混在・頭数不一致、設備の重複使用・炉の能力超過、非炉への即時パン焼き、不正な給餌順序、家畜を増やす再配置。いずれも状態ハッシュ・ログ・使用済みスペースを変えない。
- **回帰**：非既定詳細を含む操作列が `save_json`/`load_json` と `Game::replay` で同一ハッシュになることを確認（状態を改変しない自然な対戦列で検証）。

## 2026-12-08 M8-2 未判断3件の公式出典照合・確定

M8-2（#109）時点で未判断として残っていた3件を、2016年改訂版 Lookout 公式ルールブック・公式付録および BGA Wiki と照合し確定した（いずれも現行エンジンの挙動と一致するため、本記録では実装変更を行わない）。

1. **同一アクションでの非隣接な複数牧場：不可（確定）**
   - **判断**：1つの「柵（Build Fences）」アクションで、互いに隣接していない複数の牧場を建てることはできない。最初の牧場は空いた連続マスであれば農場ボード上のどこにでも建てられるが、2つ目以降の牧場は（同一アクション内で建てる場合を含め）既存牧場に辺で直交隣接（共通の柵スペースを挟んで隣接）していなければならない。
   - **出典・根拠**：
     - 公式ルールブック（2016年改訂版・英語）p.4「General Overview > What Happens on Your Farmyard Board」：`"Components in the same area of responsibility must be adjacent to one another: rooms to rooms, fields to fields, and pastures to pastures."`
     - 公式ルールブック p.8「Animal Breeding > Animal Husbandry Options」：`"In a single action, you can fence as many pastures as you can afford. You can build your first pasture anywhere on your farmyard board—as long as the spaces are empty and contiguous. Any pasture you build after that must be adjacent to an existing one. Fences may only be built if they will create a fully enclosed pasture, with fences on all sides."`／同「Details on Fencing」：`"Adjacent pastures share fences that are bordering them."`／同「Details on Building Stables」：`"Rooms, fields, and pastures must be adjacent to other rooms, fields, and pastures, respectively. This rule does not apply to stables."`
     - 公式付録（2016年改訂版・英語）p.5「5 Terms and Phrases > Farm and Farmyard Board > Adjacent farmyard spaces, connected fence spaces」：`"Farmyard spaces are considered adjacent if they have a common fence space between them, i.e. if they are orthogonally adjacent to the same fence space."`／p.7「6 Action Spaces > Fencing」：`"How to build fences is explained on page 8 of the rule book."`
     - BGA Wiki（`https://en.doc.boardgamearena.com/Gamehelpagricola`、§3.2 Actions In Phase 1 - Fencing）：柵による完全閉鎖のみを要約し隣接条件の独自例外は記載しておらず、公式ルールと矛盾しない。
   - **現行実装との整合**：`src/engine.rs` の `build_pastures` が新規牧場に既存牧場（または同一アクション内の他牧場）との辺隣接を要求している仕様は、公式ルールに基づく意図的な制約であり妥当。

2. **部屋数の上限：コンポーネント由来の独立上限なし、基本ルール上は農場ボード全15マスが上限（確定）**
   - **判断**：部屋タイルの同梱数による意図的な上限は存在しない。基本ルール上、資源と既存部屋に直交隣接する合法な空きマスがある限り何部屋でも増築でき、農場ボードの総マス数（初期の木の部屋2マス＋空きマス13マス＝**最大15室**）が事実上の上限となる。レンガ部屋（1点/室）・石部屋（2点/室）の得点にも上限規定はない（家族数は5人上限だが、部屋数は5室を超えてよい。なお特殊カードが盤面外・追加部屋等を定める場合はカードテキストが優先）。
   - **出典・根拠**：
     - 公式ルールブック（2016年改訂版・英語）p.12「Number of Components」：`"The only components that are intentionally limited in number are your five people, four stables, and 15 fences. If any other component that is available to all players runs out, use the goods tiles or improvise."`（p.2「Components > Tiles」の `23 wood room/field tiles`・`16 clay/stone room tiles` は共有タイルであり意図的上限ではない。）
     - 公式ルールブック p.7「House Building and Family Planning > Adding Rooms > Details on Building a Room」：`"In a single action, you can build as many rooms as you can afford, one after another."`／`"If there is no legal space for a room on your farmyard board, you cannot add any more rooms."`
     - 公式付録（2016年改訂版・英語）p.5「5 Terms and Phrases > Farm and Farmyard Board > Farmyard spaces in rows and columns」：`"There are 15 spaces on your farmyard board: 2 spaces are wood rooms at the start of the game; the other 13 can be used however you like. These spaces are organized in three rows and five columns, including your initial wood rooms."`
     - 公式付録 p.6「6 Action Spaces > Farm Expansion: Build Rooms and/or Build Stables」：`"You can build as many rooms and/or stables as you want. ... Each new room must be orthogonally adjacent to an existing one."`
     - 公式付録 p.12「10 The Scoring in Detail」：`"Clay rooms are worth 1 point each. For instance, if you have 4 clay rooms, you get 4 points."`／`"Stone rooms are worth 2 points each. For instance, if you have 4 stone rooms, you get 8 points."`（直後の家族得点には `"you can score at most 15 points for people, because you can have at most 5 people in play"` と上限が明記されているが、部屋得点には上限なし。）
     - BGA Wiki（`https://en.doc.boardgamearena.com/Gamehelpagricola`、§3.1 Starting Actions - Farm Expansion / §5 Scoring）：部屋数・部屋得点の上限を制限する記載はなく、公式ルールと一致する。
   - **現行実装との整合**：`build_room` および `Game::validate` が部屋タイル数の独立上限を持たず農場15マスの空きスペース・隣接制約のみで判定し、部屋数に比例して得点計算している現行仕様は妥当。

3. **調理設備なしの野菜→食料：可能、任意のタイミングで野菜1→食料1（確定）**
   - **判断**：暖炉（Fireplace）や調理場（Cooking Hearth）などの調理設備を持たない場合でも、手元（supply）にある野菜は任意のタイミング（At any time）で1個あたり1食料に変換できる（畑の上の野菜は不可）。調理設備は家畜の食料化を解禁するとともに野菜の変換効率を1→2／3へ引き上げるものであり、野菜の素の食料化（1→1）に設備は不要。
   - **出典・根拠**：
     - 公式ルールブック（2016年改訂版・英語）p.9「Harvest > Feeding Phase」：`"Grain and vegetables in your supply are worth 1 food each."`、イラスト注記：`"You can make millet gruel from grain …"`／`"… and eat your vegetables uncooked."`、同「Details on the Feeding Phase」：`"Crops can provide a lot more food if you have [cooking] and [baking] improvements, which will be addressed in the next section. Animals can only be turned into food via [cooking] improvements. They do not provide food per se."`
     - 公式ルールブック p.10「Major Improvements > Fireplaces and Cooking Hearths」：`"At any time, you can exchange grain—and vegetables—in your supply for 1 food each (see page 9), but you will get more food out of each grain if you take a “Bake Bread” action: each grain you bake turns into 2 food via a Fireplace and into 3 food via a Cooking Hearth."`
     - 公式付録（2016年改訂版・英語）p.2「3 Major Improvements > Fireplaces and Cooking Hearths」：`"Having a Fireplace or Cooking Hearth increases the food value of vegetables and allows you to turn animals into food (how much food you get is printed on the card)."`
     - BGA Wiki（`https://en.doc.boardgamearena.com/Gamehelpagricola`、§3.8 Harvest - FEEDING PHASE）：`"Players may freely perform any free actions or exchanges to meet this cost."`（個別レートの記載は省略だが公式ルールと矛盾なし。BGA フォーラム `https://hu.boardgamearena.com/forum/viewtopic.php?p=160646` でも BGA の Exchange Center に `Grain -> 1 food (at any time)`・`Vegetable -> 1 food (at any time)` が常設されていることを確認。）
   - **現行実装との整合**：`FreeAction::ConvertCrop` が調理設備なしで野菜1→食料1を許可している現行仕様は妥当。

- **参照 URL**：
  - Lookout Games 公式ルールブック（2016年改訂版・英語）：https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Lookout Games 公式付録（2016年改訂版・英語）：https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - BGA Wiki（Agricola）：https://en.doc.boardgamearena.com/Gamehelpagricola
