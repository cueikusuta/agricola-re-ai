# E072 アーティチョーク畑 — 実装記録（Issue #2767）

実装対象は E072 アーティチョーク畑のみ。カード畑（card field）共通基盤
（`src/card_field.rs`、V14_CARD_AS_FIELD）を本番経路へ配線した最初のカードであり、
新規の `CardEffect` / `PassiveRule` バリアントは追加していない。

## 出典確認（出典種別・参照先・根拠）

1. **公式出版元資料（Lookout Spiele、一次出典に準ずる）**: 15周年記念ボックス付録
   `https://www.lookout-spiele.de/upload/en_15yearsofagricolaanniversarybox.html_Argicola_Aniversery_Appendix_155_EN_WEB.pdf`
   - 「Fields are field tiles as well as all cards that identify themselves as
     such」（畑とは畑タイルと、自身を畑と明示するカードの総称）、「'No Fields'
     also includes minor improvements that identify themselves as fields」、
     「Plowing a field always means taking a field tile…」という集約用語の公式定義を確認した。
   - 採用: E072を畑数カウント（`Player::fields()` の `counts_as_fields`）に含め、
     かつ農場タイル（耕作隣接・畑タイル点計算・plow対象）には含めない既存
     `card_field` 基盤の方針（`is_farmyard_tile == false`）はこの定義と一致する。
2. **仕様JSON（第三者BGA wiki照合済みの社内正本）**: `data/bga-card-specs/E072.json`
   （`card_as_field` + `harvested_this_card_at_least` n=1 → 食料1、コスト木材1、
   職業2以上、1点）およびテスト契約 `data/bga-card-tests/E072.json`。
   - 採用: 1収穫につき食料は1で固定（複数品でも加算しない）、このカード自身からの
     収穫でのみ発動、他のカード畑の収穫では発動しない。
3. **カンペ（第三者・公式tournament compendium、著者明確化を含む）**: Agricola Norge
   Compendium `https://agricola.no/wp-content/uploads/2024/07/compendium.pdf`
   - 「When you Sow, you may Sow on this card as if it were 1 field. Whenever you
     harvest 1 or more goods from this card during the Field phase of Harvest, you
     receive 1 Food.」を確認し、通常播種ルートでの播種到達性と食料1固定を裏付けた。
   - 採用: 播種は通常の播種アクションの対象として選択できる（本実装では `Plant::cell`
     によるカード畑アドレッシングで実現）。
4. **不採用の対立記述**: NamuWiki改訂版Eデッキの説明（
   `https://en.namu.wiki/w/아그리콜라(보드게임)/개정판/E덱/보조 시설`）は本カードを
   「最後の作物を収穫するたびに食料1」と意訳している。これは台帳card_text・仕様JSON・
   BGA wiki（`https://agricola.cloudfree.jp/?p=2681`）と対立し、Issue #2767 の指示
   （台帳card_textが正）に従い不採用。「1品以上の収穫で食料1（毎収穫）」を実装した。

## 著名OSSの同種仕組みの確認（取り入れた点・取り入れない点）

- **Forge（Card-Forge/forge、GPL-3.0のMTG公式外ルールエンジン、
  `https://github.com/Card-Forge/forge`）**: プレイ中のカードが別種のパーマネント
  （土地でありクリーチャーである Dryad Arbor 等）として振る舞う仕組みを参照した。
  Forge はカード自体を1つのオブジェクトとして扱い、別のトークンや独立タイルへは
  変換しない（例: 土地としてのプレイが1ターンの土地制限を消費する挙動は
  `https://github.com/Card-Forge/forge/issues/9679` で管理される）。
  - 採用: 「カード自体が追加の状態を持つ」方式。E072もプレイ領域のカードに
    `Player::card_fields` の仮想畑スロット（同一 `card_id` で紐付く）を1つ持たせ、
    別コンポーネント（畑タイル）には変換しない。Lookout付録の「畑タイル」と
    「畑カード」の区別とも整合する。
  - 採用しない点1: プレイ行為自体を別アクションとして扱う Forge の土地ドロップ相当の
    制限。E072は通常の小進歩プレイであり、追加制限はない。
  - 採用しない点2: Forge の型システム上の二重タイプ（カードが畑型そのものに変わる）
    表現。既存 `card_field` 基盤（spec + slots）が既に確定しており、型の追加変換は
    シリアライズ互換性を壊すため使わない。

## 実装の配置

- `src/cards/band_e.rs`: E072 `CardDefinition`（木材1・職業2以上・1点）。
- `src/card_zones.rs`: `play_from_hand_in_round` で E072 プレイ時に
  `CardFieldSpec::standard("E072")` を1回だけ登録（全プレイ経路の合流点）。
- `src/engine/types.rs`: `Plant::cell` のカード畑アドレッシング
  （`CARD_FIELD_CELL_BASE` = FARM_CELLS、ストライド16）。
- `src/engine.rs`: `sow` のカード畑分岐（種1支払い・通常積み（小麦3/野菜2）・B115対応）、
  `can_sow` に空きカード畑スロットを追加。
- `src/harvest.rs`: 収穫畑フェイズでカード畑収穫イベントのうち `E072` 起点のものが
  1件以上なら食料1（固定）。
- `src/cards/band_e_tests.rs`: 仕様・登録・播種・収穫4契約ケース相当のテスト。

## 既知の限定（明示）

- 播種収量修正（E017 地ならし鋤の `sow_yield_delta` や `SowFieldGoodsReduction` 系）は
  農場盤の畑にのみ適用され、カード畑の積みには現行 `card_field` 基盤の契約
  （`SowHarvestLike::base_sow_amount`）により適用されない。両者が同一プレイヤーで
  共存する場合の解釈は未確定のため、基盤契約どおり（修正なし）としており、
  必要になれば語彙・基盤タスクへ分離する。
- `DetailHints::sow_fields`（UI提案）は農場盤セルのみを列挙する（提案は合法性定義では
  ない）。AI方針がカード畑への播種を自発的に選ぶ経路は本PRの範囲外。
- `data/bga-card-specs/E072.json` の `review.implementation_status` は実装済みカードでも
  更新しないのが現行慣行（E071/E079も `not_started` のまま）のため変更していない。
