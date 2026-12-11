# 実装済みカード残余112枚の独立検証（part 2）

担当: Freebuff。ブランチ `docs/freebuff-impl-source-check-part2`、基点 `origin/main` = `2cd95f77`（2026-12-10）。
**コード・`data/`・`tests/`・既存文書は変更しない。** 成果物は本レポートのみ。

## 第0章 目的・範囲・方法

### 0.1 対象の同定

`main` の本番コード（`src/cards/*.rs`、`#[cfg(test)] mod` を除く）からカードIDを機械抽出した。

1. 各ファイルから `#[cfg(test)] mod <name> { ... }` ブロック（波括弧の対応で切り出し）とコメント（`//` 行、`/* */`）を除去した。
2. 残った本番コードから `CardDefinition` ブロック内の `id: "<ID>"` と、定義ヘルパ呼び出し `minor("<ID>", ...)` / `card("<ID>", ...)` / `scoring("<ID>", ...)` の第1引数を拾った。
3. 結果は **187枚**。依頼の前提（main 実装済み187枚）と一致した。
4. 既存の独立検証記録 [`docs/impl-source-check.md`](../impl-source-check.md)（PR #387、75枚）との差集合が **112枚**。75枚はすべて現行コードにも存在した（欠落0）。

| 帯 | A | B | C | D | E | 合計 |
|---|---:|---:|---:|---:|---:|---:|
| 対象 | 38 | 33 | 15 | 17 | 9 | **112** |

`data/bga-card-base-ledger.csv` の `implementation_status` は対象同定に使っていない。112枚の内訳は
`not_started` 111枚、`implemented` 1枚で、実コードと一致しない（依頼の前提どおり）。

### 0.2 突き合わせたもの

1枚ごとに次の3層を突き合わせた。

| 層 | 内容 |
|---|---|
| 文献層（リポジトリ内） | `data/bga-card-base-ledger.csv` の `card_text`（BGA向けwiki日本語の転記、`source_url` 付き）、`cost`、`prerequisite`、`printed_points`、`eligible_2/3/4`、`ban` |
| 仕様層 | `data/bga-card-specs/<ID>.json` の `play`（費用・前提・印刷点）、`effects`（トリガー・条件・手順・任意性）、`post_play`、`review` |
| 実装層 | `src/cards/*.rs` の `CardDefinition`（種類・費用・点数・effect 変種のパラメータ・前提・`post_play`）と、`src/card_events.rs` / `src/engine.rs` / `src/cards/mod.rs` のハンドラ（休眠実装、スコア計算規則を含む） |

112枚はすべて仕様JSONを持つ（part 1 で欠落していたカードは、その後の PR で追加済み）。
仕様JSONの `review.status` は `bga_checked` 102枚、`needs_resolution` 9枚、`partial` 1枚。

### 0.3 典拠の等級

| 出典 | 等級 | 使い方 |
|---|---|---|
| 2016年改訂版 Lookout 公式ルール | A | フェイズ・得点・用語の前提。**カード固有の裁定は含まない** |
| `data/bga-card-specs/*.json`、`src/` の実装 | B | 照合される側（リポジトリ正本・実コード） |
| 台帳 `card_text` の転記元 BGAアグリコラカード情報wiki（`?p=NNNN`） | C | 効果文・費用・前提。BGA向けの二次情報 |
| 実装内コメントの「人間確認待ち」注記 | D | 未確定事項の手がかり。裁定ではない |

カード固有の公式FAQ・公式裁定文書は今回も確認できていない。したがって本レポートの「文献」は
主に等級Cで、確定できない論点は第7章の質問に残す。

### 0.4 判定の区分

| 判定 | 意味 |
|---|---|
| 一致 | 実装が本文・台帳の効果・費用・前提・点数・人数条件と実質同じ |
| 仕様の表現不足・欠落 | 実装は本文どおりだが、仕様JSON（または実装の前提）が本文の条件を表していない |
| 食い違い（重大） | カードを出しても効果がまったく発動しない（休眠ハンドラ・空の効果） |
| 食い違い（中） | 対象・範囲・前提・置き場所が本文と異なる |
| 食い違い（軽微） | 判定の仕方・選択の作り方などが本文と厳密には一致しない |
| 文献で未確定 | 等級Cでも扱いが決まらず、実装の解釈を確定できない |

### 0.5 集計

| 判定 | 枚数 |
|---|---:|
| 一致 | 77 |
| 食い違い（重大） | 8 |
| 食い違い（中） | 13 |
| 食い違い（軽微） | 4 |
| 仕様の表現不足・欠落 | 9 |
| 文献で未確定 | 1 |
| **合計** | **112** |

## 第1章 実装状況の機械実測

- 本番コードのカードID: 187枚（`src/cards/band_a.rs`〜`band_e.rs`、`presets.rs`、`after_worker_space.rs`、`mod.rs`）
- part 1 の75枚: すべて現行コードに存在（欠落0、重複0）
- 残余112枚: A 38 / B 33 / C 15 / D 17 / E 9
- 112枚すべてに `data/bga-card-specs/<ID>.json` がある
- 台帳 `implementation_status`: `not_started` 111 / `implemented` 1（実コードと不一致。判定には未使用）
- `post_play` が `left_neighbor_hand` のカード: 14枚。うち実装が左隣へ渡すのは 10枚
  （`PostPlayPassLeft` 効果または `PostPlayDestination::LeftNeighborHand`）。残り4枚は `PlayedArea` のまま（第2章 A001/A002、第4章 C002、第5章 E001）

## 第2章 A帯（38枚）

**一致23、食い違い（重大）5、食い違い（中）2、食い違い（軽微）1、仕様の欠落7。**

| ID | カード | 実装の要点 | 台帳 `card_text` の要点 | 判定 | 根拠 |
|---|---|---|---|---|---|
| A001 | 雨除け | 1マス牧場のマスに厩1軒を無料建設 | 同。カードは左隣の手札へ | 食い違い（中）: `post_play` が `PlayedArea` | [p=3424](https://agricola.cloudfree.jp/?p=3424) |
| A002 | 移動耕作 | 畑1を耕す（隣接要） | 同。カードは左隣の手札へ | 食い違い（中）: 同上 | [p=3423](https://agricola.cloudfree.jp/?p=3423) |
| A015 | 大工の手斧 | 森林/小森/林の使用後、木材7以上なら木材1で厩1 | 同 | 一致 | [p=3410](https://agricola.cloudfree.jp/?p=3410) |
| A018 | 車輪鋤 | 農地/耕作をそのラウンド1番目の人物で使うと畑2 | 同。前提は職業2 | 仕様の欠落: 前提（職業2）がJSON・実装とも無い | [p=3407](https://agricola.cloudfree.jp/?p=3407) |
| A019 | 手押し鋤 | 5ラウンド先のスペースに畑タイル1 | 同 | 一致 | [p=3406](https://agricola.cloudfree.jp/?p=3406) |
| A021 | 家族向け住宅 | 部屋>人物で「部屋の建設」を使うたび家族増＋食料1（前提 職業1） | 同 | 一致 | [p=3404](https://agricola.cloudfree.jp/?p=3404) |
| A023 | 採石事業所 | 石切り場（西/東）の使用後に石1以上を使う進歩アクション | 同 | 一致 | [p=3402](https://agricola.cloudfree.jp/?p=3402) |
| A024 | 脱穀板 | 農地/耕作の使用後にパン焼き1回（前提 職業2） | 同 | 一致 | [p=3401](https://agricola.cloudfree.jp/?p=3401) |
| A025 | 乳母車 | `PassiveRule::BassinetFirstOccupied` | 各労働フェイズで最初に使われた非累積スペースが1人だけなら使える | 一致 | [p=3400](https://agricola.cloudfree.jp/?p=3400) |
| A026 | 寝室 | 前提 小麦畑2＋`SleepingCornerWishForChildren` | 子供がほしいスペースが他者占有でも使える | 一致 | [p=3399](https://agricola.cloudfree.jp/?p=3399) |
| A036 | ファサード彫刻 | 粘土2。食料→1点の交換（上限は完了収穫数、ハンドラで動的適用） | 同。前提は木材≧現在のラウンド数 | 仕様の欠落: 前提がJSON・実装とも無い | [p=3389](https://agricola.cloudfree.jp/?p=3389) |
| A037 | 大枠のこぎり | 費用 木1のみ。効果は空 | 改築のたび木材1で1点＋小麦1 | 食い違い（重大）: 効果未実装 | [p=3388](https://agricola.cloudfree.jp/?p=3388) |
| A044 | 池の小屋 | 以後3ラウンドに食料1ずつ | 同。前提はちょうど職業2 | 仕様の欠落: 前提が無い | [p=3381](https://agricola.cloudfree.jp/?p=3381) |
| A047 | 格子垣 | 建設済みの柵の本数ぶん、先のラウンドに食料1ずつ | 同 | 一致 | [p=3378](https://agricola.cloudfree.jp/?p=3378) |
| A049 | 営巣地 | 葦原が空でない状態で+1されたラウンド開始に食料1 | 同。前提は職業1 | 仕様の欠落: 前提が無い | [p=3376](https://agricola.cloudfree.jp/?p=3376) |
| A052 | 手投げ斧 | 森林/小森/林の使用時、猪市場に猪1以上なら食料2 | 同。前提はラウンド7以降 | 仕様の欠落: 前提が無い | [p=3373](https://agricola.cloudfree.jp/?p=3373) |
| A062 | 樽詰ビール | 食料供給フェイズに小麦1/2/3→食料3＋0/1/2点 | 同。前提は小麦2 | 仕様の欠落: 前提が無い | [p=3363](https://agricola.cloudfree.jp/?p=3363) |
| A065 | ペレット種子 | 制約なしの種まきの前に小麦1 | 同。前提は畑3 | 仕様の欠落: 前提が無い | [p=3360](https://agricola.cloudfree.jp/?p=3360) |
| A066 | 餌皿 | 羊/猪/牛市場の使用後、その家畜を1頭以上持てば小麦1 | 同（すでに飼っている種類） | 食い違い（軽微）: イベント後の所持で判定するため同市場で得た分も数える | [p=3359](https://agricola.cloudfree.jp/?p=3359) |
| A068 | アスパラガスの贈り物 | 前提 空き畑1。ラウンド数以上の柵を建設すると野菜1 | 同 | 一致 | [p=3357](https://agricola.cloudfree.jp/?p=3357) |
| A085 | 家政婦 | `PassiveRule::HomekeeperRoomCapacity` | 畑と牧場に隣接するレンガ/石の1部屋に+1人 | 一致 | [p=3340](https://agricola.cloudfree.jp/?p=3340) |
| A087 | 修理屋 | `PassiveRule::ConservatorWoodToStone` | 木の家から直接石の家へ改築できる | 一致 | [p=3338](https://agricola.cloudfree.jp/?p=3338) |
| A090 | 鋤職人 | 石の家でラウンド開始時に食料1で畑1 | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3335](https://agricola.cloudfree.jp/?p=3335) |
| A104 | 木材収穫者 | 畑フェイズに木材ちょうど2→木1、3以上→食料1 | 同 | 一致 | [p=3321](https://agricola.cloudfree.jp/?p=3321) |
| A107 | 待ち構え | 資材累積が5/4/3のとき1/2/3番目の人物で食料1 | 同 | 一致 | [p=3318](https://agricola.cloudfree.jp/?p=3318) |
| A109 | 小商人 | 進歩アクションで進歩を出したら食料3 | 同 | 一致 | [p=3316](https://agricola.cloudfree.jp/?p=3316) |
| A112 | 大鎌使い | 出した時小麦1。畑フェイズに小麦畑ごとに小麦1 | 同（畑から1つ多く収穫） | 一致 | [p=3313](https://agricola.cloudfree.jp/?p=3313) |
| A118 | 樹木庭師 | 畑フェイズに木1。食料1で木1を追加（2回まで） | 同 | 一致 | [p=3307](https://agricola.cloudfree.jp/?p=3307) |
| A134 | 満載畜産家 | 出した時 木1+レンガ1。満杯の牧場1つにつき1点 | 同 | 一致 | [p=3291](https://agricola.cloudfree.jp/?p=3291) |
| A135 | 家畜官 | 残りラウンド1/3/6/9→木1/2/3/4。全種家畜2/3/4以上で1/3/5点 | 同 | 一致 | [p=3290](https://agricola.cloudfree.jp/?p=3290) |
| A140 | ショベル運搬人 | 粘土坑/窪地の使用時に、使わなかった側のレンガ数ぶん食料 | 同 | 一致 | [p=3285](https://agricola.cloudfree.jp/?p=3285) |
| A145 | 綱作り | 収穫の終わりに葦1 | 同 | 一致 | [p=3280](https://agricola.cloudfree.jp/?p=3280) |
| A146 | 倉庫管理係 | 食料累積から2/3/4/5で石/葦/レンガ/木 | 同 | 一致 | [p=3279](https://agricola.cloudfree.jp/?p=3279) |
| A151 | 吟遊楽人 | ラウンド1-4の空きスペース効果を複製（4人用） | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3274](https://agricola.cloudfree.jp/?p=3274) |
| A152 | 夜学生 | 授業が最少利用なら食料1で職業（4人用） | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3273](https://agricola.cloudfree.jp/?p=3273) |
| A153 | 豚持ち | 猪5頭で3点（4人用） | 同 | 一致 | [p=3272](https://agricola.cloudfree.jp/?p=3272) |
| A157 | ボヘミアン | 授業に1人以上で食料1 | 同 | 食い違い（重大）: `public.used` を消去した後に判定するため本番経路で常に条件が偽 | [p=3268](https://agricola.cloudfree.jp/?p=3268) |
| A163 | 熟練建築家 | 資材市場を1/2/3/4/5番目の人物で木/レンガ/葦/石/石 | 同 | 一致 | [p=3262](https://agricola.cloudfree.jp/?p=3262) |

### 第2章の要点

- **休眠ハンドラ（A090/A151/A152/A157）**: 定義は登録されているが、`src/card_events.rs` の
  `handle_start_round_plow_field_if_house` / `handle_start_round_copy_unused_round_space` /
  `handle_start_round_play_occupation_if_lessons_underused` は「Dormant by design」の no-op。A157 は
  ハンドラ自体は正しいが、`Game::start_round` が `public.used` を先に消すため本番では発火しない
  （コード内に needs_resolution として明記）。
- **A037 大枠のこぎり**: 効果ベクタが空。コメントで「支払って点＋品物」の語彙が無いと明記されている。
- **前提の欠落7枚（A018/A036/A044/A049/A052/A062/A065）**: 台帳の `prerequisite` に前提があるが、
  仕様JSONの `play.prerequisites` は空配列で、実装にも `Prerequisite` が無い。効果の読みは一致。
- **A001/A002**: 台帳・仕様とも `left_neighbor_hand`。A002 の定義コメントは「エンジンに対応が無い」と
  しているが、`PostPlayPassLeft` と `PostPlayDestination::LeftNeighborHand` は既に存在し、
  C006/C007/D007/E006 では実装済み。**同じ処理を4枚だけ使っていない**。

## 第3章 B帯（33枚）

**一致21、食い違い（重大）2、食い違い（中）7、食い違い（軽微）2、仕様の表現不足1。**

| ID | カード | 実装の要点 | 台帳 `card_text` の要点 | 判定 | 根拠 |
|---|---|---|---|---|---|
| B002 | 小牧場 | 柵1マスの牧場を無料で作る。`post_play` は左隣の手札 | 同 | 一致 | [p=3255](https://agricola.cloudfree.jp/?p=3255) |
| B003 | 密造酒 | 手札の職業1枚を食料2で出すか左隣へ渡す。`post_play` は左隣 | 同（手札から無作為に選ぶ） | 食い違い（軽微）: 無作為選択が無く決定的 | [p=3254](https://agricola.cloudfree.jp/?p=3254) |
| B005 | 経験の蓄積 | 手札の職業0-4/5/6/7枚→石/葦/レンガ/木 | 同 | 一致 | [p=3252](https://agricola.cloudfree.jp/?p=3252) |
| B008 | 露店 | 小麦1→野菜1 | 同 | 一致 | [p=3249](https://agricola.cloudfree.jp/?p=3249) |
| B009 | むち | 葦1、または葦1→牛1 | 同 | 一致 | [p=3248](https://agricola.cloudfree.jp/?p=3248) |
| B016 | 解体ハンマー | 出した時食料1。改築ごとに厩1を無料 | 同 | 一致 | [p=3241](https://agricola.cloudfree.jp/?p=3241) |
| B017 | 森林鋤 | 森林系の使用時に木2で畑1。支払った木はそのスペースへ戻す | 同 | 一致 | [p=3240](https://agricola.cloudfree.jp/?p=3240) |
| B020 | 鎖状農具 | 7/8/9ラウンド先に畑タイル1ずつ | 同 | 一致 | [p=3237](https://agricola.cloudfree.jp/?p=3237) |
| B037 | 大農場の称号 | 出した時食料1。点数3。前提は実装していない | 同。前提は畑6＋全種の家畜 | 食い違い（中）: 前提が施行されない（JSON は `partial`） | [p=3220](https://agricola.cloudfree.jp/?p=3220) |
| B047 | ニシン鍋 | 漁の使用後に3ラウンド先まで食料1ずつ | 同 | 一致 | [p=3210](https://agricola.cloudfree.jp/?p=3210) |
| B049 | 天秤 | 前提 職業0。進歩と職業が同数になったら食料2 | 同 | 一致 | [p=3208](https://agricola.cloudfree.jp/?p=3208) |
| B051 | 採掘シャベル | 前提 ラウンド7以降。粘土坑の使用時に猪の数だけ食料 | レンガの累積スペース（粘土坑と窪地）の使用時 | 食い違い（中）: 窪地が対象外 | [p=3206](https://agricola.cloudfree.jp/?p=3206) |
| B054 | 肥料運搬車 | 出した時食料2。種まきごとに厩の数だけ食料 | 同 | 食い違い（中）: `verified_b_onplay_simple_cards_extended` 側の定義に種まき効果が無い | [p=3203](https://agricola.cloudfree.jp/?p=3203) |
| B058 | 雑草掻き | 出した時食料1。畑フェイズに収穫野菜1につき食料1 | 同 | 一致 | [p=3199](https://agricola.cloudfree.jp/?p=3199) |
| B060 | 仕込み水 | 漁の使用時に小麦1で6ラウンド先まで食料1ずつ | 同 | 一致 | [p=3197](https://agricola.cloudfree.jp/?p=3197) |
| B063 | 味見 | 授業の使用時に小麦1→食料4 | 同 | 一致 | [p=3194](https://agricola.cloudfree.jp/?p=3194) |
| B068 | マメ畑 | 前提 職業2。野菜専用の畑1を耕す | このカード自体が野菜専用の畑1になる | 仕様の表現不足: 仕様JSONの `post_play` が `left_neighbor_hand`（本文と矛盾。実装の `PlayedArea` が正しい） | [p=3189](https://agricola.cloudfree.jp/?p=3189) |
| B071 | 収穫小屋 | 出した時、完了収穫数＝職業数なら食料1+小麦1+野菜1 | 同 | 一致 | [p=3186](https://agricola.cloudfree.jp/?p=3186) |
| B073 | 贈り物かご | 2/3/4/5部屋ちょうど→野菜/食料/小麦/野菜 | 同 | 一致 | [p=3184](https://agricola.cloudfree.jp/?p=3184) |
| B097 | 学者 | 石の家でラウンド開始時に食料1で職業、またはコストで小進歩 | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3160](https://agricola.cloudfree.jp/?p=3160) |
| B105 | 箱造り | 2つ以上ある食料/小麦/野菜/葦/木を各1 | 同 | 一致 | [p=3152](https://agricola.cloudfree.jp/?p=3152) |
| B106 | 清廉潔白な人 | ラウンドスペースに品物があれば食料1 | 開始前に自分が受け取る品物があれば食料1 | 食い違い（軽微）: 条件を「スペースに品物がある」に広げている（コード内に確認待ちと明記） | [p=3151](https://agricola.cloudfree.jp/?p=3151) |
| B114 | 子なし | 部屋3以上かつ家族2なら食料1 | 同＋小麦1か野菜1 | 食い違い（中）: 選択部分が未実装（食料1のみ） | [p=3143](https://agricola.cloudfree.jp/?p=3143) |
| B117 | 情報屋 | 出した時木1。労働フェイズ後に石材>レンガなら木1 | 同 | 食い違い（中）: `extended` 側の定義に労働フェイズ効果が無い | [p=3140](https://agricola.cloudfree.jp/?p=3140) |
| B132 | 地主 | 農場が満杯なら、収穫野菜1につき1点 | 同 | 一致 | [p=3125](https://agricola.cloudfree.jp/?p=3125) |
| B135 | 栄養士 | ラウンド開始時に家畜1+小麦1+野菜1→食料5+2点 | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3122](https://agricola.cloudfree.jp/?p=3122) |
| B143 | 粘土守 | 他人が窪地を使うとレンガ1。3人で+レンガ1、4人で+食料1 | 同 | 一致 | [p=3114](https://agricola.cloudfree.jp/?p=3114) |
| B151 | 小百姓 | 4人用。出した時石1＋`IgnoreOccupationExceptMeetingPlace` | 同 | 食い違い（中）: `extended` 側の定義に `Passive` が無い | [p=3106](https://agricola.cloudfree.jp/?p=3106) |
| B153 | 寮長 | 大進歩の得点合計（最小1つを2倍）5/7/9/11→1/2/3/4点 | 同 | 一致 | [p=3104](https://agricola.cloudfree.jp/?p=3104) |
| B154 | 羊持ち | 前提 羊7頭未満。羊7頭で3点+食料2 | 同 | 一致 | [p=3103](https://agricola.cloudfree.jp/?p=3103) |
| B160 | 飲み屋の亭主 | 出した時小麦1。労働フェイズ終わりに森林/粘土坑/葦原が全部占有なら小麦1 | 同 | 食い違い（中）: `extended` 側の定義に労働フェイズ効果が無い | [p=3097](https://agricola.cloudfree.jp/?p=3097) |
| B161 | 軟弱者 | 品物5以上の累積があるのに使わなければ野菜1 | 同 | 一致 | [p=3096](https://agricola.cloudfree.jp/?p=3096) |
| B162 | 伐採人 | 木材累積2/3/4→木1+食料1/0/1 | 同 | 一致 | [p=3095](https://agricola.cloudfree.jp/?p=3095) |

### 第3章の要点

- **二重定義4枚（B054/B117/B151/B160）**: `src/cards/band_b.rs` の `verified_band_b_cards` と
  `verified_b_onplay_simple_cards_extended` の両方に同じIDがあり、後者は出した時の効果だけを持つ。
  プールによってカードの挙動が変わる。どちらを正とするかは人間の判断が要る。
- **B051 窪地**: 本文は「レンガの累積スペース」で、B122/B144 は粘土坑＋窪地を対象にしている。
  B051 だけ粘土坑に限っている。
- **B037**: 前提（畑6＋全種の家畜）を表す語彙が無く、実装も検査しない。仕様JSONも `partial` のまま。

## 第4章 C帯（15枚）

**一致11、食い違い（重大）1、食い違い（中）2、食い違い（軽微）1。**

| ID | カード | 実装の要点 | 台帳 `card_text` の要点 | 判定 | 根拠 |
|---|---|---|---|---|---|
| C002 | 厩 | 厩1を無料建設 | 同。カードは左隣の手札へ | 食い違い（中）: `post_play` が `PlayedArea` | [p=3087](https://agricola.cloudfree.jp/?p=3087) |
| C006 | 石取り作業 | 空き畑に石1。`PostPlayPassLeft` で左隣へ | 同 | 一致 | [p=3083](https://agricola.cloudfree.jp/?p=3083) |
| C007 | 刈り鋏 | 前提 牧場1。食料3か羊1頭につき食料1。左隣へ | 同 | 一致 | [p=3082](https://agricola.cloudfree.jp/?p=3082) |
| C013 | 木製スライドハンマー | `FirstRenovationStoneDiscount`（木の部屋5以上、石2割引、直接石へ） | 同 | 一致 | [p=3076](https://agricola.cloudfree.jp/?p=3076) |
| C017 | 新しい畑 | 前提 畑ちょうど3。隣接不要で畑1 | 同 | 一致 | [p=3072](https://agricola.cloudfree.jp/?p=3072) |
| C055 | アトリエ | 食料供給フェイズに木1/レンガ1→食料2、石1→食料3 | 同 | 一致 | [p=3034](https://agricola.cloudfree.jp/?p=3034) |
| C058 | 木彫 | 前提 職業1。木材累積の後、木5以下なら食料1 | 同 | 一致（JSON は needs_resolution だが述語は実装済み） | [p=3031](https://agricola.cloudfree.jp/?p=3031) |
| C059 | シュナップス蒸留所 | 食料供給フェイズに野菜1→食料5 | 同＋5・6番目の野菜それぞれに1点 | 食い違い（中）: 得点効果が無い | [p=3030](https://agricola.cloudfree.jp/?p=3030) |
| C063 | クラフトビール醸造所 | 手持ち小麦1+畑の小麦1→食料4+2点 | 同 | 一致 | [p=3026](https://agricola.cloudfree.jp/?p=3026) |
| C064 | 穀物蒸留酒製造所 | ラウンドごとに小麦1で以後4ラウンドに食料1ずつ | 同 | 食い違い（重大）: ハンドラが休眠で効果なし | [p=3025](https://agricola.cloudfree.jp/?p=3025) |
| C066 | 永遠のライ麦畑 | 収穫後に小麦2以上で食料1、3以上なら代わりに小麦1 | 同 | 一致 | [p=3023](https://agricola.cloudfree.jp/?p=3023) |
| C067 | ミネラルフィーダー | 収穫の無いラウンド開始時に羊1頭以上で小麦1 | 同 | 一致 | [p=3022](https://agricola.cloudfree.jp/?p=3022) |
| C083 | 若牛 | 出した時牛2。-3点 | 同 | 一致 | [p=3006](https://agricola.cloudfree.jp/?p=3006) |
| C142 | てき屋 | 小麦の種の使用時に小麦1+野菜1（任意）。取ると他人全員小麦1 | 同 | 一致 | [p=2947](https://agricola.cloudfree.jp/?p=2947) |
| C147 | 牛の飼育士 | 牛市場の使用時に牛1 | 同 | 食い違い（軽微）: 2人戦除外のガードが無い（台帳・仕様とも 2人=no） | [p=2942](https://agricola.cloudfree.jp/?p=2942) |

### 第4章の要点

- **C002**: A001/A002 と同じく左隣へ渡す処理が無い。C006/C007 は実装済み。
- **C064**: `handle_start_round_place_food_on_next_round_spaces` が休眠の no-op。
- **C059**: 交換は実装済みだが、5・6番目の野菜の得点（`EndGameBonus`）が定義に無い。
- **C147**: 2人戦の適格が `no` だが、`MinimumPlayers` のガードが無い（同じ台帳条件の C142 にはある）。

## 第5章 D帯（17枚）

**一致14、食い違い（中）1、仕様の欠落1、文献で未確定1。**

| ID | カード | 実装の要点 | 台帳 `card_text` の要点 | 判定 | 根拠 |
|---|---|---|---|---|---|
| D007 | 三つ又の矛 | ラウンド3/6/9/12で食料3/4/5/6。`PostPlayPassLeft` | 同。前提はラウンド3/6/9/12に出すこと | 仕様の欠落: 前提（出せるラウンド）がJSON・実装とも無い | [p=2914](https://agricola.cloudfree.jp/?p=2914) |
| D009 | 獲物の交換 | 羊2→猪1+牛1。前提 羊2。左隣へ | 同 | 一致 | [p=2912](https://agricola.cloudfree.jp/?p=2912) |
| D012 | 搾乳所 | 食料供給フェイズに食料1 | 同＋家に家畜を収容できなくなる | 食い違い（中）: 収容不可の制約が無い | [p=2909](https://agricola.cloudfree.jp/?p=2909) |
| D026 | 大工の敷地 | `AllowMajorViaMinor`（家具製作所・井戸のみ） | 同 | 一致 | [p=2895](https://agricola.cloudfree.jp/?p=2895) |
| D030 | 職人地区 | 前提 職業3。下段の大進歩3/4/5→2/5/8点 | 同 | 一致 | [p=2891](https://agricola.cloudfree.jp/?p=2891) |
| D035 | 飼料部屋 | 人数別に家畜7/5/4/3頭ごとに1点 | 同 | 一致 | [p=2886](https://agricola.cloudfree.jp/?p=2886) |
| D043 | ウサギ小屋 | 以後4ラウンドに食料0/1/2/3 | 同 | 一致 | [p=2878](https://agricola.cloudfree.jp/?p=2878) |
| D054 | マスの池 | 漁に食料3以上あれば食料1 | 同 | 一致 | [p=2867](https://agricola.cloudfree.jp/?p=2867) |
| D062 | ビールタップ | 出した時食料2。小麦2/3/4→食料3/6/9 | 同 | 一致 | [p=2859](https://agricola.cloudfree.jp/?p=2859) |
| D063 | 段地 | 家と縦横に隣接する収穫した畑1つにつき食料1 | 同 | 一致 | [p=2858](https://agricola.cloudfree.jp/?p=2858) |
| D065 | 麦ふるい | 小麦2以上を収穫したら小麦1 | 同 | 一致 | [p=2856](https://agricola.cloudfree.jp/?p=2856) |
| D081 | 屋根梯子 | 改築の葦-1。改築の終わりに石1 | 同 | 一致 | [p=2840](https://agricola.cloudfree.jp/?p=2840) |
| D084 | 飼料ペレット | 出した時羊1。食料供給フェイズに野菜1→飼っている家畜1 | 同 | 文献で未確定: 家畜の種類の選び方が `receive_animal` フラグだけで、本文の「すでに飼っている種類」をどう選ぶかが決まらない | [p=2837](https://agricola.cloudfree.jp/?p=2837) |
| D140 | 大口たたき | 資材4以上、または家畜4頭以上の累積で食料1 | 同 | 一致 | [p=2781](https://agricola.cloudfree.jp/?p=2781) |
| D143 | 木材裁断師 | 木以外が3以上ある累積で木1 | 同（食料も品物とみなす） | 一致 | [p=2778](https://agricola.cloudfree.jp/?p=2778) |
| D146 | 荷物運搬人 | 同種資材4以上でその資材1+食料1 | 同 | 一致 | [p=2775](https://agricola.cloudfree.jp/?p=2775) |
| D164 | ペット育成人 | 家畜市場の後、家に家畜がいなければ羊1 | 同 | 一致 | [p=2757](https://agricola.cloudfree.jp/?p=2757) |

### 第5章の要点

- **D012**: 「家畜を収容できなくなる」は本文の制約で、実装は食料1だけ。カードの弱点が消えている。
- **D007**: 実装はどのラウンドでも出せて、該当ラウンド以外は何も得ない。台帳は「ラウンド3/6/9/12に出す」を前提としている。
- **D084**: 交換の受け取りが「家畜1」の真偽値のみで、種類の決定規則が決まらない。

## 第6章 E帯（9枚）

**一致8、食い違い（中）1。**

| ID | カード | 実装の要点 | 台帳 `card_text` の要点 | 判定 | 根拠 |
|---|---|---|---|---|---|
| E001 | 簡易納屋 | 前提 柵15。厩3を無料建設 | 同。カードは左隣の手札へ | 食い違い（中）: `post_play` が `PlayedArea` | [p=2752](https://agricola.cloudfree.jp/?p=2752) |
| E006 | 再集計 | 4以上ある木/レンガ/葦/石を各1。`PostPlayPassLeft` | 同 | 一致 | [p=2747](https://agricola.cloudfree.jp/?p=2747) |
| E024 | 野心 | 前提 職業2。`AllowMajorViaMinor`（制限なし） | 同 | 一致 | [p=2729](https://agricola.cloudfree.jp/?p=2729) |
| E032 | 身廊 | 家を含む列1つにつき1点 | 同 | 一致 | [p=2721](https://agricola.cloudfree.jp/?p=2721) |
| E050 | 野草 | 種をまいた品物の種類1つにつき食料1 | 同 | 一致 | [p=2703](https://agricola.cloudfree.jp/?p=2703) |
| E055 | 石の堰 | 漁の累積0/1/2/3→食料4/3/2/1 | 同 | 一致 | [p=2698](https://agricola.cloudfree.jp/?p=2698) |
| E059 | 刃付き櫛 | 日雇いの使用時に羊市場の羊1頭につき食料1（最大4） | 同 | 一致 | [p=2694](https://agricola.cloudfree.jp/?p=2694) |
| E067 | 穀物袋 | 小麦の種の使用時にパン焼き進歩1つにつき小麦1 | 同 | 一致 | [p=2686](https://agricola.cloudfree.jp/?p=2686) |
| E116 | もみの木切り | 出した時食料1。1-5番目の人物で家畜市場を使って木1/1/2/2/3 | 同 | 一致 | [p=2637](https://agricola.cloudfree.jp/?p=2637) |

## 第7章 食い違い・欠落の一覧

### 7.1 効果が発動しない（重大・8枚）

| ID | カード | 状態 | 実装箇所 |
|---|---|---|---|
| A037 | 大枠のこぎり | `effects: vec![]`。支払って点＋品物の語彙が無い | `src/cards/presets.rs` |
| A090 | 鋤職人 | `handle_start_round_plow_field_if_house` が no-op | `src/card_events.rs` |
| A151 | 吟遊楽人 | `handle_start_round_copy_unused_round_space` が no-op | 同上 |
| A152 | 夜学生 | `handle_start_round_play_occupation_if_lessons_underused` が no-op | 同上 |
| A157 | ボヘミアン | `public.used` の消去順で条件が常に偽 | `src/card_events.rs` / `src/engine.rs` |
| B097 | 学者 | `handle_start_round_play_card_if_stone_house` が no-op | `src/card_events.rs` |
| B135 | 栄養士 | `handle_start_round_exchange_for_food_and_points` が no-op | 同上 |
| C064 | 穀物蒸留酒製造所 | `handle_start_round_place_food_on_next_round_spaces` が no-op | 同上 |

### 7.2 範囲・前提・置き場所の食い違い（中・13枚）

| ID | 内容 |
|---|---|
| A001 / A002 / C002 / E001 | 左隣の手札へ渡す処理が無い（`PostPlayPassLeft` は他の4枚で実装済み） |
| B037 | 前提（畑6＋全種の家畜）を施行しない |
| B051 | 「レンガの累積」の窪地が対象外 |
| B054 / B117 / B151 / B160 | プール違いの二重定義で、片方に継続効果が無い |
| B114 | 小麦1か野菜1の選択が無い |
| C059 | 5・6番目の野菜の得点が無い |
| D012 | 「家畜を収容できなくなる」制約が無い |

### 7.3 軽微な食い違い（4枚）

| ID | 内容 |
|---|---|
| A066 | 「すでに飼っている」をイベント後の所持で判定 |
| B003 | 手札からの無作為選択が無い |
| B106 | 条件を「ラウンドスペースに品物がある」に広げている |
| C147 | 2人戦除外のガードが無い |

### 7.4 仕様の表現不足・欠落（9枚）

| ID | 内容 |
|---|---|
| A018 / A044 / A049 / A052 / A062 / A065 / D007 | 台帳にある前提が、仕様JSONの `prerequisites` にも実装にも無い |
| A036 | 前提（木材≧ラウンド）が無い |
| B068 | `post_play` が `left_neighbor_hand` だが、本文は「このカードが畑になる」（実装の `PlayedArea` が正しい） |

## 第8章 人間への判断質問

- **Q-1 左隣の手札（A001/A002/C002/E001）**: `PostPlayPassLeft` を付けるべきか。付けない理由（エンジン制約）は今も成り立つか。C006/C007/D007/E006 は実装済みなので、現状は同種の効果で扱いが分かれている。
- **Q-2 休眠の7枚（A090/A151/A152/B097/B135/C064、A157 は条件）：** カードプールから外すか、休眠のまま「効果なし」として許容するか。A157 はエンジンの `start_round` の消去順を直せば動く。
- **Q-3 A037 大枠のこぎり**: 「木材1を払って1点＋小麦1」の語彙を追加する issue を立てるか。
- **Q-4 前提の欠落7枚（A018/A036/A044/A049/A052/A062/A065）と B037**: 台帳の `prerequisite` は等級Cのみを根拠にしている。2016年公式の基本情報として確定できるか。確定できるなら実装に前提を入れる。
- **Q-5 B051 窪地**: 「レンガの累積スペース」に窪地を含めるか（B122/B144 と揃えるか）。
- **Q-6 二重定義4枚（B054/B117/B151/B160）**: `verified_band_b_cards` と `verified_b_onplay_simple_cards_extended` のどちらを正とするか。プールごとに挙動が違う状態を許すか。
- **Q-7 B114**: 小麦1か野菜1の選択をどう表現するか（`PendingDecision` を使うか、既定を小麦にするか）。
- **Q-8 C059**: 得点効果（5・6番目の野菜）を `EndGameBonus` に足すか。
- **Q-9 D012**: 「家畜を収容できなくなる」を実装するか（収容数の上限を 0 にする扱いでよいか）。
- **Q-10 B106**: 条件は「自分が受け取る品物」に限定すべきか。ラウンドスペース上の他人向けの品物も数えるか。
- **Q-11 C147**: 2人戦の適格 `no` を `MinimumPlayers(3)` で表すか（C142 と同じ扱い）。
- **Q-12 A066 / D084**: A066 の「すでに飼っている」は、その市場で得た家畜を含むか。D084 の交換で得る家畜の種類は誰がどう選ぶか。

## 第9章 検証と制約

### 9.1 実行した検証

対象同定と照合は、ローカルで動かした Python 3.12.10 のスクリプト（リポジトリ外の一時ファイル、成果物に含めない）で行った。
`python3` は本機に無いため、`python` で代替した。

| ゲート | コマンド（`python` で代替） | 結果 |
|---|---|---|
| 仕様JSON検証 | `python scripts/validate_bga_card_specs.py` | `errors: []` |
| ブロッカー検証 | `python scripts/card_verification_blockers.py` | `problems: []` |
| 台帳カタログ検証 | `python scripts/validate_card_catalog.py --report /tmp/catalog-report.json` | `errors: []` |

このPRは文書1ファイルの追加だけなので、`cargo fmt` / `clippy` / `test` は対象外。GitHub Actions の結果は PR 本文に記載する。

### 9.2 制約と未確認事項

- 判定はすべて**コード読解**に基づく静的な照合である。ゲームを実行して挙動を確かめてはいない。
- ハンドラの読解は、効果の有無が疑わしいカード（休眠・条件判定・交換）に絞った。全112枚のハンドラを1行ずつ追ってはいない。
- カード固有の公式裁定は無い。台帳 `card_text` は BGA向けwikiの転記（等級C）で、公式原文ではない。
- 公式PDF・カード画像・カード原文データの取り込みは行っていない（`AGENTS.md` 6項）。
- AI（探索・評価）には触れていない。
