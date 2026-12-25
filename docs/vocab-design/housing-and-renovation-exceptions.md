# 語彙設計：改築禁止・部屋数上限例外・条件付き特殊住居化

## 1. 対象範囲・基準コミット・実測方法

- **対象**: 改築不可制約（`forbid_renovation` 系）、部屋数と収容人数（住居定員）の例外、カード自体が人物1人の住居になる条件付き／無条件の特殊住居化を、仕様 JSON スキーマと Rust 状態モデルの両面から整理する。
- **基準コミット**: `main` = `2cd95f770532cf68e980952d6d011074650e87f3`（2026-12-10、PR #636 マージ時点）。作業ブランチ `docs/vocab-design-housing-exceptions` を同コミットから作成。
- **正本の順序**: ルール解釈は 2016 年改訂版 Lookout 公式ルール、基本設計は `docs/design.md`、運用規則は `AGENTS.md`。本書は新規のルール確定を行わず、推測で決められない論点は第 9 節「未確定事項」に選択肢・根拠の強さ・影響を分けて残す。
- **実装済み判定の方法（必須条件への対応）**: `data/bga-card-base-ledger.csv` の `implementation_status` 列は巻き戻っているため使わない（実測例: 台帳で `not_started` の D081・A085 は Rust 本番コードに実装済みだった。§7.3 参照）。判定は `main` の実コード `src/cards/*.rs` 本番コード（`#[cfg(test)] mod` を除く）でのカード ID リテラルと登録関数（`src/cards/presets.rs` の `verified_*_cards()` 群、`src/cards/mod.rs:3737` の `verified_basic_card_set()`、`src/registry.rs:1153-1202` の収集経路）を確認し、`src/engine.rs` / `src/model.rs` / `src/card_events.rs` の執行箇所まで追跡した。
- **仕様側の走査方法**: `data/bga-card-specs/*.json` 全 840 件（A〜E 各 168 件）を走査し、`modify_capacity` ステップ全 29 件、`person_capacity` を含むステップ、`operation: other` の `kind` 全種、述語 `room_count` / `room_count_in` / `rooms_exceed_people` / `has_empty_room`、`renovat` を含む 55 件を分類した。テスト契約は `data/bga-card-tests/<ID>.json` を併せて確認した。
- **検証ゲート（本書作成前後で同一結果、エラー 0 件）**: `scripts/validate_bga_card_specs.py`、`scripts/card_verification_blockers.py`、`scripts/validate_card_catalog.py --report <一時ファイル>` がすべて終了コード 0。なお本作業環境では `python3` が Windows ストアのスタブを指すため、実体である `python`（3.12）で実行した（ゲートスクリプト自体は無改変）。

> 証拠の強さの注記: 仕様 JSON の `review.status = bga_checked` は「第三者 BGA 向け Wiki との照合済み」を意味し、Lookout 公式照合済み（`verified`）とは別軸である（`docs/bga-card-specification.md`）。本書のカード効果の要約は仕様 JSON とテスト契約の自前の言い換えであり、公式原文・カード画像は含まない（`AGENTS.md` 6 項）。

## 2. 全体サマリー

### 2.1 分類別の内訳（実測）

| 分類 | 件数 | 内訳（ID） | Rust 本番実装 |
|---|---|---|---|
| R 改築禁止（`forbid_renovation` を実際に符号化） | 2 | A010（小屋化と複合）、B033 | 0 / 2（機構そのものが未存在） |
| R' 隣接する禁止語彙（改築禁止ではない） | 3 | D012（家畜を家に入れない）、E101（職業追加禁止）、E155（家族増員禁止） | D012 は部分実装、他 2 件なし |
| H 本人の住居定員 +1 に直接効く効果 | 9 | A010, A085, A127, B010, B085, C010, C085, D085, E085 | 2 / 9（B010, A085） |
| H の内訳: 家全体 +1（無条件・恒常） | 1 | B010 | 実装済み |
| H の内訳: 家全体 +1（条件を毎回再評価） | 3 | A085（条件付き部屋）、C010（部屋数ちょうど4）、D085（職業6枚） | A085 のみ |
| H の内訳: カード自体が住居（無条件） | 2 | A010, A127（ラウンド9で失効） | なし |
| H の内訳: カード自体が住居（条件付きで発動） | 2 | C085（支払い）、E085（食料蓄積＝部屋数。住居化の持続は U-4 未確定） | なし |
| H の内訳: 厩が人物を住まわせる | 1 | B085 | なし |
| 隣接: 部屋なし家族増員（定員を増やさず要件を迂回） | 5 | B021, B127, C127, C129, E092（符号化は `kind:"family_growth_without_room"` / `grant_action{without_room:true}` / `other{action:"may_use_family_growth_without_room"}` の 3 系統） | なし（C127, C129 は `needs_resolution`、他 3 件は `bga_checked` だが未登録） |
| 隣接: 空き部屋／部屋数超過を「読む」だけの述語 | 9 述語発生箇所群 | `has_empty_room` 4件、`rooms_exceed_people` 4件＋`stone_rooms_exceed_people` 1件 | 定員とは別概念（§6.4） |
| 隣接: 改築の常時型「特例許可・割引」（禁止の対極） | 3 | A087（木→石を直接）、C013（初回改築で石直通＋割引）、D081（葦1減） | 3 / 3 実装済み |
| 隣接: 改築アクションを貸与するカード（常時修飾ではない） | 4 | B001, B128（割引＋貸与）、D002, E013 | なし |

仕様コーパス全体: 840 件中 `bga_checked` 489 件、`needs_resolution` 346 件、`partial` 5 件。`modify_capacity` ステップは全 29 件で、そのうち人物定員に効くのは 6 ステップ（A010, A085, A127, B010, C010, C085）だけであり、残り 23 件は家畜・費用・ラウンドスペース等の別意味に同じ `operation` 名が流用されている（§4.2）。

### 2.2 結論（設計上の要点）

1. **改築禁止は仕様語彙にはあるが Rust には機構が皆無である。** `forbid_renovation` は語彙表（`docs/bga-card-effect-vocabulary.md:67`「以後の改築を禁止する継続効果」）と仕様 2 件にだけ存在し、`PassiveRule`／`CardEffect` には変種がなく、`Player` に禁止フラグもなく、改築ゲート（`can_renovate`）にも検査がない。A010・B033 は現状のまま実装登録できない。
2. **住居定員は「恒常加算（`extra_housing`）」と「毎回再評価の派生値（A085）」の 2 方式が既に併存するが、定員を計算する単一の関数が存在しない。** 同じ式 `部屋数 + extra_housing + homekeeper 派生値` が `src/engine.rs` の 3 箇所（1120–1135、3718–3727）に手書きされ、条件付き住居化（C010 等）をこの式へ足す場所が定義されていない。
3. **人物定員の符号化形が 7 通りある**（§4.1 の表の 7 行と対応）。`scope:"card"`／`"house"`＋`person_capacity`、`scope:"room_capacity"`＋`extra_persons_per_room`（A085）、B010 の `capacity_type:"housing"`、D085 の `kind:"grant_residence_slot"`、E085 のカスタム trigger/action 文字列、B085 の `build_stable` パラメータ、である。`docs/bga-card-effect-vocabulary.md` に `person_capacity`・`capacity_type`・`grant_residence_slot`・`extra_persons_per_room` は 1 件も文書化されていない。
4. **カード住居化の「失効」 semantics は未定義のまま仕様に埋め込まれている。** A127 はラウンド9帰宅時に住居を失い「住まいがなければ人物を除去」とテスト契約まで書かれているが、Rust に人物除去の機構も、定員超過状態を検出する不変条件もない。E085 は「食料が部屋数と等しくなった時点」で住居化し、その後の部屋数変化・食料の消費で住居化が剥がれるのか書かれていない。
5. **部分実装の落とし穴が実在する。** D012（隣接分類 R'）は Rust では利益部分だけが登録され、禁止部分はコメントで「モデル化されていない」と明記されている（`src/cards/band_d.rs:190-205`）。A010／B033 を同じ形で先に登録すると、禁止が静かに欠落した半実装がプールに入る危険がある。禁止機構を先行実装することが前提条件である。

## 3. 全対象詳細一覧

凡例: 仕様 = `data/bga-card-specs/<ID>.json` の `review.status`。Rust = 本番コード実測（`src/cards/*.rs` の `#[cfg(test)]` 外）。台帳 `implementation_status` は判定に使わない。

| ID | 種別・名前（`name_en`） | 分類 | 仕様の符号化（要約） | 仕様 status | Rust 本番 | テスト契約 |
|---|---|---|---|---|---|---|
| A010 | 小改善 Wooden Shed | R ＋ H（カード住居） | `passive`×3: `modify_capacity{scope:card, person_capacity:1}`、別 `other{kind:forbid_renovation}`、主改善経由のみ。コスト木2・葦1 | `bga_checked` | **なし**（ID・名前とも `src/cards` に 0 件） | `housing_capacity:3`、`renovation_allowed:false`、`play_rejected` |
| B033 | 小改善 Mantlepiece | R | `on_play` で残りラウンド数ぶん得点（印刷 −3）、`passive other{kind:forbid_renovation}`。コスト石1、前提は粘土／石の家 | `bga_checked` | **なし** | 得点デルタ、`renovation_allowed:false` |
| C010 | 小改善 Bunk Beds | H（家+1、条件再評価） | `passive`、条件 `room_count{n:4}` の間だけ `modify_capacity{scope:house, person_capacity:1}`。コスト木1 | `bga_checked` | **なし** | 部屋4→定員5、部屋3→定員3、部屋5→定員5（U-1 裁定済み・Issue #2014） |
| C085 | 職業 Den Builder | H（カード住居、支払いラッチ） | `on_play`・条件 `house_is[clay,stone]`・任意支払い（穀物1＋食料2）を済ませた場合のみ `modify_capacity{scope:card, person_capacity:1}` | `bga_checked` | **なし** | 粘土／石では容量1、木の家・辞退では容量0・穀物無支払い（食料デルタは契約で固定されていない） |
| E085 | 職業 Master Tanner | H（カード住居、閾値到達型。持続は U-4 未確定） | `modify_capacity` なし。`convert_animal_to_food` でカード上に食料を置く任意ステップと、食料＝部屋数で住居化するカスタム `check_card_becomes_room` | `bga_checked`（適格は人数別すべて `unknown`） | **なし** | `is_room` の真偽、食料カウンタ（部屋1・2・3の境界あり） |
| A127 | 職業 Lodger | H（カード住居、期限付き） | `modify_capacity{scope:card, person_capacity:1, until_round:9}`＋ラウンド9帰宅時の `remove_person_if_no_housing`。2人戦不可 | `bga_checked` | **なし** | 定員3、期限切れで人物除去、住まいがあれば残留 |
| B010 | 小改善 Caravan | H（家+1、恒常） | `modify_capacity{target:owner, capacity_type:housing, amount:1}`（他と形が違う） | `bga_checked` | **実装済み** `HousingSpace(1)`（`presets.rs:2771`、`verified_extra_simple_cards()`） | `extra_housing:1` |
| A085 | 職業 Homekeeper | H（家+1、条件再評価） | `modify_capacity{scope:room_capacity, room_materials:[clay,stone], require_adjacent:[field,pasture], rooms_counted:1, extra_persons_per_room:1}` | `bga_checked` | **実装済み**（`presets.rs:2318`、`HomekeeperRoomCapacity`、`model.rs:690`） | 適格1室で+1、木室・隣接不足で0、2室適格でも+1まで |
| B085 | 職業 Farm Hand | H（厩が人物定員） | `build_stable` のパラメータ `person_capacity:1, animal_capacity:0`（2×2畑の中心、ゲームに1回） | `bga_checked` | **なし** | 中央に厩、`person_capacity:1`、1回限り |
| D085 | 職業 Reader | H（家+1、条件再評価） | `other{kind:grant_residence_slot, slots:1}`、条件 `occupation_count{min:6}` | `needs_resolution`（unresolved 3件: 語彙未定義・タイミング・ドラフト変種の7枚） | **なし** | 職業5→0、6→1、ドラフト変種では6で0 |
| D012 | 小改善 Milking Place | R'（家畜禁止） | 毎収穫給餌で食料+1、`other{kind:forbid_house_animals}` | `bga_checked` | **部分**（利益のみ `band_d.rs:197`、禁止は「家畜状態が無く未モデル化」） | `D012-house-animals` |
| E101 | 職業 Blighter | R'（職業禁止） | `gain_points`＋`other{kind:forbid_occupation_play}` | `needs_resolution`（unresolved が `forbid_renovation` を先例として言及） | なし | 職業追加不可の契約あり |
| E155 | 職業 Visionary | R'（増員禁止） | `other{kind:forbid_family_growth, until_round:11, unless:all_other_players_grew_family}` | `needs_resolution`（unresolved が `forbid_renovation`/`forbid_house_animals` を最近傍先例として言及） | なし | 制限・逃避条件の契約あり |
| C127 | 職業 Lover | 隣接（部屋なし増員） | `other{kind:family_growth_without_room, cost.food:"rounds_remaining"}` | `needs_resolution` | なし | なし相当の契約あり（金額計算が未確定） |
| C129 | 職業 Second Spouse | 隣接（部屋なし増員） | `other{kind:family_growth_without_room, cost.food:2}`＋占有時でも使える拡張 | `needs_resolution` | なし | `C129-normal`, `C129-urgent-child-wish` |
| B021 | 小改善 Hayloft Barn | 隣接（部屋なし増員、カード上食料が尽きたら） | `grant_action{action:family_growth, without_room:true}`（条件: カード上食料が空） | `bga_checked` | なし | `B021-normal`, `B021-gain`, `B021-family` |
| B127 | 職業 Seducer | 隣接（部屋なし増員、ラウンド5以降） | `grant_action{action:family_growth, without_room:true}`＋品物4種の支払い | `bga_checked` | なし | `B127-round5-plus`, `B127-before-round5`, `B127-declined` |
| E092 | 職業 Field Doctor | 隣接（部屋なし増員、ゲームに1回） | `other{action:"may_use_family_growth_without_room"}`（条件: ちょうど2室・畑4つに囲まれた家） | `bga_checked` | なし | `E092-normal`, `E092-wrong-house`, `E092-used-once` |
| C024 | 小改善 Bed in the Grain Field | 隣接（部屋必須の増員許可） | `grant_action{action:family_growth, requires_newborn_room:true}` | `bga_checked` | なし | 部屋なしでは不発火の契約あり |
| A087 | 職業 Conservator | 対極（改築特例） | `other{kind:allow_wood_to_stone_renovation}` | `bga_checked` | **実装済み** `ConservatorWoodToStone`（`presets.rs:2325`） | 3室境界の契約あり |
| C013 | 小改善 Wood Slide Hammer | 対極（改築特例） | 初回木家改築の石割引＋石直通は Rust 側 `FirstRenovationStoneDiscount`（`model.rs:201-214`） | `bga_checked` | **実装済み**（`presets.rs:2280`） | 2回目不発火の契約あり |
| D081 | 小改善 Roof Ladder | 対極（改築割引） | 改築の葦−1＋改築後石+1 | `bga_checked` | **実装済み**（`presets.rs:1428`、`verified_round_and_harvest_cards()`）※台帳・仕様の `implementation_status` は `not_started` と巻き戻っている | `D081-normal`, `D081-stone-house` |

参照のみ（定員に直接効かない述語の利用者）: `has_empty_room`（C021, C092, D021, D092）、`rooms_exceed_people`（A004, A021, C100, D010）、`stone_rooms_exceed_people`（D034）、条件・前提としての `room_count`（A013 前提、A125, B088, B118, B151, C010）、`room_count_in`（B073, D087）。`operation:renovate` を持つカードは A013, B088, E002, E087×2, E094 の 5 件で、いずれも Rust 本番に登録がない（§5.3 のチョークポイント設計の前提）。

## 4. 仕様 JSON 側の指摘（語彙の不統一）

### 4.1 「人物定員」を表す形が 7 通りある

スキーマ（`schemas/bga-card-spec.schema.json`）は `step.params` を自由なオブジェクトとして受け、`operation` の enum（13種）と `target` の enum（8種）だけを固定する。したがって `params` の形はスキーマでは検証されず、正本は語彙文書とされるが（`docs/bga-card-effect-vocabulary.md` 冒頭）、人物定員まわりの語彙は文書化されていない。実測では次の 6 形が混在する。

| 形 | 使用カード | `target` | 問題点 |
|---|---|---|---|
| `{scope:"card", person_capacity:1}` | A010, C085、A127（`until_round` 付加） | `board` | `scope` の値域（`card`/`house`/`room_capacity`/`room`…）が定義されていない |
| `{scope:"house", person_capacity:1}` | C010 | `board` | 「家全体 +1」か「カード1枚の容量」かが `scope` の文字列だけに依存 |
| `{scope:"room_capacity", room_materials, require_adjacent, rooms_counted, extra_persons_per_room}` | A085 | `board` | `person_capacity` を使わず別フィールド名群。一度きりの部屋限定という意味論がパラメータ名から読み取れない |
| `{capacity_type:"housing", amount:1}` | B010 | `owner` | `scope` も `person_capacity` も無く、`target` だけ `owner`。Rust の `HousingSpace(n)` に一番近い形だが仕様間の一貫性がない |
| `other{kind:"grant_residence_slot", slots:1}` | D085 | `owner` | `modify_capacity` でなく `other`。D085 自身の `unresolved_fields` が「語彙に無い」と自己申告している |
| `build_stable` パラメータ `{person_capacity:1, animal_capacity:0}` | B085 | `owner` | 定員が「建てる厩セル」に付く形で、住居定員（家）とは別系統 |
| （`modify_capacity` なし）`other{action:"card_becomes_room_when_food_equals_rooms"}` 等 | E085 | `owner` | trigger 側も `convert_animal_to_food`／`check_card_becomes_room` とカスタム文字列で、語彙文書に皆無 |

加えて `target` の不統一がある: A010/A085/A127/C010/C085 は `board`、B010/D085/B085 は `owner`。Rust ではいずれも所有者 `Player` の状態に書かれる（§5.1）ため、機械変換の観点からは `target:owner` に統一するのが安全である（提案 D-2）。

### 4.2 `modify_capacity` の意味の過積載

全 29 ステップのうち人物定員以外の 23 ステップには、(a) 家畜容量（正当な主用途、例 A011, A012, C011, C012, E011, E012）、(b) 牧場容量の微調整（B115, D011, D148）、(c) **容量と無関係な意味に流用されたもの**（C043, C044, C045, C047 は `rounds_ahead`＋`resource:food`＋`amount` で将来ラウンドへの食料配置を、C128 は `scope:wood_room_cost` で部屋建設費用を、E068/E069 は畑様追加をそれぞれ表している）が含まれる。同じ `operation` 名に定員・費用・配置が同居しているため、「`modify_capacity` を見たら容量」と仮定する変換は壊れる。少なくとも人物定員については、`params` に判別子を持たせる設計（提案 D-2）か、専用 `operation` の新設かを決める必要がある。

### 4.3 `forbid_renovation` のパラメータが空で意味論が半分残る

A010・B033 の該当ステップは `params:{"kind":"forbid_renovation"}` のみで、対象（誰の改築か）、範囲（木→粘土と粘土→石の両方か、直通改築 A087／C013 経由も含むか）、カード駆動の改築（`operation:renovate`、A013 等）も止めるのか、持続（permanent の宣言はある）が型として表現されていない。両カードの自己要約ノート（「may no longer renovate」）からは無条件・永久・全改築の読みが自然だが、仕様として固定するにはパラメータ側に明記すべき情報である（提案 D-1）。隣接する禁止系も同じ欠落を抱え、E101 は「先例なし」、E155 は「禁止の符号化先例なし」と `unresolved_fields` に明記している。つまり `forbid_*` ファミリー全体で「誰を・何を・いつまで・逃避条件つきか」を表す共通形が未設計であり、改築禁止だけを先に固めるのが費用対効果が良い（E101/E155 はこの形を再利用できる）。

### 4.4 台帳との静かな乖離（検証器が検出しない項目）

検証器 `scripts/validate_bga_card_specs.py` は台帳との突合を名称・種別・コスト・印刷得点・BGA フラグに限っており、**前提条件（prerequisite）は突合していない**。実測で 2 件の乖離があった:

- A010: 台帳の前提は木の家である旨の記述がある一方、仕様 `play.prerequisites` は空。
- C010: 台帳の前提に大進歩2の記述がある一方、仕様の前提は空。

どちらが正かは本書では判定しない（公式確認が必要）。ただし「ゲートがエラー0」であることと「前提が台帳と一致すること」は別であり、この種の乖離は黙って進行する。今後の仕様改訂時に前提条件の突合を検証器に加えるか、乖離を `unresolved_fields` に落とす運用を提案する（P2、§10）。

### 4.5 仕様側で「決まっていること」と「決まっていないこと」の混在

- A127 は `bga_checked` で `unresolved_fields` が空だが、「期限切れで人物除去」という帰結は §9 の U-3 のとおり意味論未確定であり、現状は「決まったこと」に見えてしまう。決まっていない帰結は `needs_resolution` か `unresolved_fields` への降格を検討すべきである。
- E085 も `bga_checked` だが適格性は 2/3/4 人戦すべて `unknown` で、住居化後のラッチ条件（剥がれるか）も書かれていない。テスト契約は「食料＝部屋数で `is_room:true`」までしか規定していない。
- C010 は U-1 を裁定済み（2026-12-23、Issue #2014。`docs/rule-decisions.md` の C010 節参照）: 台帳 `card_text` が結果の定員5を述べるため「ちょうど4」で+1 が消え、部屋5の契約ケース `C010-five-rooms`（定員5）を追加した。
- B033 の得点契約（`points_delta`）が印刷得点 −3 を含む純増なのか、効果分の獲得量なのかがテストファイルだけからは一意に読めない（仕様の効果式は残りラウンド数ぶんの獲得を表す）。

## 5. Rust 状態モデル側の指摘

### 5.1 住居定員の現行計算式とその重複

現在の定員は `部屋タイル数 + extra_housing + homekeeper 派生値` であり、次の 3 箇所に手書きされている（いずれも `src/engine.rs`）:

| 箇所 | 用途 |
|---|---|
| 1120–1126 | アクションスペース `FamilyGrowthWithRoom` の合法性（`family < 5` かつ定員 > 家族数） |
| 1128–1135 | `ModestFamilyGrowth`（ラウンド5以降）の合法性（同じ式） |
| 3718–3728 `grow()` | 増員実行時の最終検査（`room_only` の判定） |

状態の持ち方は性質の異なる 2 方式が併存する:

- **恒常加算方式**: `Player.extra_housing: u8`（`src/model.rs:281`）。B010 の `PassiveRule::HousingSpace(n)`（`src/cards/mod.rs:1436`）がプレイ時に `+= n` される（適用箇所は `cards/mod.rs:2843` のプレイ投影、`src/card_events.rs:3368` の `handle_passive`、同 7734 の別経路の 3 箇所に鏡写しされており、排他経路であることの確認が将来の変更時の安全弁になる）。いったん増えると減らない。
- **派生値方式**: `Player.has_homekeeper: bool`（`model.rs:287`）と `homekeeper_extra_capacity()`（`model.rs:690-711`）。フラグはプレイ時に立ち、値は毎回盤面から再計算されるため、条件（粘土／石の部屋が畑と牧場に隣接）が崩れれば自動的に 0 に戻る。

この 2 方式の使い分け自体は妥当だが、**新しい住居化カードを足すたびに「3 箇所の式をすべて直す」ことを強いられる**構造である。C010・D085 のような派生値カードや、カード住居ラッチ（§6.3）をこの式へ足すには、まず `Player::housing_capacity()` のような単一定義を作り、3 箇所をそれに置き換えるのが最小の安全な順序である（提案 D-3）。あわせて「空きがあるか」の述語（§6.4 の `has_empty_room` 相当）をこの関数で定義し直す必要がある。

### 5.2 改築禁止の機構が無いことの確認範囲

`src/cards/mod.rs` の `PassiveRule`（1428–1479）に禁止系の変種は存在せず、`Player`（`model.rs:224`〜）にも禁止フラグは無い。改築の入口は `engine.rs` の次の系統に集約されている:

- `next_house()`（594）→ `renovation_target()`（614、C013 の石直通を解決）→ `can_renovate()`（627、ゲート）と `renovate()`（3730、支払いと材質変更）→ 合法性列挙は `legal_spaces` の 1137 行目で `can_renovate` を参照。
- `evaluation.rs` も `renovation_target` を直接参照する（611 行目付近）ため、**ゲートを `renovation_target` の頭に置けば、合法性・実行・AI 評価の 3 経路を同時に止められる**。逆に `can_renovate` だけに置くと評価経路が残る。

改築禁止は演算子として「`renovation_target` が常に `None`」と等価であり、禁止フラグはここで 1 回だけ参照すればよい。ただし `enum` の拡張は末尾追加が慣例化している（B151 の注記、`cards/mod.rs:1470-1478`）ため、新変種は末尾に追加し、3 箇所の適用鏡写し（§5.1）も同時に追加すること。適用は網羅マッチによりコンパイラが強制するはずだが、鏡写しの漏れは「コンパイルは通るが一部のプレイ経路でフラグが立たない」形で残るため、経路ごとのテストが要る（P0 項目のテスト設計を§8 に示す）。

なお `renovate()` は材質の更新と費用支払いだけを行い、部屋タイル自体は変更しない（`engine.rs:3730-3744`）。したがって「改築禁止」は「部屋建設の禁止」ではない。この区別を仕様語彙に明記することが、D-1 提案の一部である。

### 5.3 `operation:renovate`（カード駆動改築）の扱い

仕様側には A013・B088・E002・E087・E094 のように「プレイ直後／任意タイミングで改築する」カードが 5 件あり、現状はいずれも Rust 未登録である。将来これらを実装する際、経路がアクションスペース経由（`can_renovate`）と異なるため、改築禁止の検査を `legal_spaces` にだけ置くとカード駆動の改築が素通りする。§5.2 のとおり `renovation_target` に置くことで両経路を止められる（カード駆動改築も「改築」であるため禁止の対象に含めるのが自然だが、公式確認は §9 U-2 に残す）。

### 5.4 カード上の資源カウンタの基盤はあるが書き手がいない

E085 の「食料をカード上に置く」には `PublicState.card_accumulations`（`model.rs:1045`、プレイヤー→カードID→資源→数量の台帳）が用意されているが、本番コードにこれを書き込むカードは存在せず、テスト（`tests/card_accumulation_state.rs`）が既に「再生では復元されない」ことを注記している。v5 ハッシュからは意図的に外され（`model.rs:1096` 付近の注記）、完全性ハッシュ側で担保される設計である。E085 を実装するには変換イベントの列挙（調理変換の箇所として `engine.rs:3552` 付近を確認）と、変換のたびの任意配置判断を割り込ませる決定窓の設計が先行して必要になる（任意タイミング操作一般の未定義問題と同型であり、`docs/bga-card-effect-vocabulary.md` の A071 の扱いが先例になる）。

### 5.5 セーブ互換とハッシュの既存パターン

新しい `Player` 欄を追加する際の流儀は確立している: `#[serde(default)]` ＋、恒常量でない場合は `skip_serializing_if` により旧セーブとバイト一致を保つ（例: `renovation_reed_discount`、`model.rs:296-305`）。ハッシュ材料 `PlayerHashMaterialV5`（`model.rs:1065`〜）への収録は二分されており、`extra_housing` は収録される一方、`has_homekeeper` や `first_renovation_stone` は収録されない（後者は「プレイ済みカードがハッシュ側にあるため区別可能」という注記つき、`model.rs:290-295`）。禁止フラグはプレイ済みカードから派生可能であるため、後者の扱い（収録しない）に寄せるのが一貫する。逆に住居ラッチの集合は「どのカードが住居化したか」を保持しないと再現できないため、ハッシュへの収録可否を個別に判断する必要がある（提案 D-4）。

### 5.6 スコアリングと部屋述語への影響の分離

最終得点の「部屋」カテゴリは `rooms()`（部屋タイル数）に材質倍率を掛けたもののみであり（`src/score.rs:92` 付近）、`extra_housing` は加算されない。つまり現行モデルでは「定員を得ること」と「部屋コマとして数えること」が既に分離されている。この分離は妥当であり、新しい住居化も**定員だけを増やし、`rooms()` には一切影響させない**のが既存の一貫性に沿う（ただし E085 の「部屋になる」という表現が得点上の部屋も意味するのかは未確定、§9 U-4）。同様に、改築費用の基礎も `rooms()` であり（`engine.rs:631, 3732`）、住居化カードは改築費用を変えない。

## 6. 設計提案

### 6.1 D-1 改築禁止の語彙と状態（P0）

**仕様側の提案形**（現行の空パラメータから拡張する案）:

```json
{ "operation": "other", "target": "owner",
  "params": { "kind": "forbid_renovation" } }
```
に意味論を文書化する: 対象は所有者本人、範囲は材質遷移の全形態（木→粘土、粘土→石、A087/C013 型の直通を含む）およびカード駆動の `renovate` 操作、持続は永久（`duration: permanent` と整合）、部屋建設は禁止しない。ただしカード駆動改築まで止めるかは未確定（U-2）のため、決定後にこの範囲の確定版を書く。パラメータを追加する場合は将来の禁止系（E101 の職業禁止など）と共用できるよう `{"kind":"forbid_renovation","scope":"self","until":null}` 程度の形を先に定義し、語彙文書に追記する（本書では仕様 JSON を変更しない）。

**Rust 側の提案**:

1. `PassiveRule` 末尾に `ForbidRenovation` を追加（serde 互換の慣例に従う）。
2. `Player` に `renovation_forbidden: bool` を、`renovation_reed_discount` の流儀で `#[serde(default)]` ＋偽のときに省略する述語関数付きで追加する。`PlayerHashMaterialV5` には収録しない（根拠は §5.5）。
3. 適用を 3 つの鏡写し箇所すべてに追加する（`cards/mod.rs` のプレイ投影、`card_events.rs` の `handle_passive` と別経路）。
4. 検査は `renovation_target()` の先頭に 1 箇所置く: フラグが立てば `None` を返す。これにより `can_renovate` / `renovate` / `legal_spaces` / 評価経路が同時に閉じる（§5.2）。`renovate()` 側は `ok_or` の失敗として伝播するため二重の防御は不要だが、戻りメッセージを「改築不可（禁止カード）」と区別できるようにすると診断が容易になる。
5. 半実装の禁止: フラグ機構が入るまでは A010／B033 を `verified_*` に登録しない（D012 の半実装の再演防止、§2.2-5）。

### 6.2 D-2 人物定員の仕様パラメータ統一形（P1）

新設する `operation` ではなく、既存の `modify_capacity` に判別子を持たせる形を提案する。というのも Rust 側に `HousingSpace(n)`（恒常加算）と派生値（A085）の 2 実装が既にあるため、仕様側で新設 `operation` を作ると写像表が増えるだけになるからである。提案形:

```json
{ "operation": "modify_capacity", "target": "owner",
  "params": { "capacity": "person", "scope": "house" | "card" | "room" | "stable",
              "amount": 1,
              "activation": { "kind": "always" | "live_condition" | "on_play_paid" | "threshold_latch" | "until_round" },
              /* kind ごとに必要なフィールドだけを添える */ } }
```

既存 9 件への写像は次のとおりで、意味を変えずに移行できる。

| ID | 現行形 | 提案形への写像 |
|---|---|---|
| B010 | `{capacity_type:housing, amount:1}` | `scope:house, activation:always` |
| A010 | `{scope:card, person_capacity:1}` | `scope:card, activation:always` ＋別ステップ改築禁止 |
| A127 | `{scope:card, person_capacity:1, until_round:9}` | `scope:card, activation:{kind:until_round, round:9}`（失効帰結は U-3 で別途決定） |
| C010 | `{scope:house, person_capacity:1}`＋条件 `room_count=4` | `scope:house, activation:{kind:live_condition, predicate:room_count}`（ちょうど4 で裁定済み・U-1） |
| A085 | `{scope:room_capacity, …}` | `scope:room, activation:{kind:live_condition, room_materials, require_adjacent, rooms_counted:1}` |
| D085 | `other{kind:grant_residence_slot}` | `scope:house, activation:{kind:live_condition, predicate:occupation_count>=6}`（確認タイミングとドラフト変種は U-5） |
| C085 | `{scope:card, person_capacity:1}`＋支払いステップ群 | `scope:card, activation:{kind:on_play_paid, cost:[grain:1, food:2], requires_house:[clay,stone]}` |
| E085 | カスタム文字列群 | `scope:card, activation:{kind:threshold_latch, counter:food_on_card, threshold:"room_count"}`（ラッチの持続は U-4） |
| B085 | `build_stable` パラメータ | `scope:stable` は住居定員の系統と異なるため、提案統一形には含めず別系統として残す（§6.3 注記） |

あわせて語彙文書に `person_capacity`（現行形の経過措置としての扱い）、`capacity` 判別子、`activation.kind` の値域を追記し、`target` は人物定員について `owner` に統一する。`modify_capacity` の非定員流用（C043 等、§4.2）は別途、将来ラウンド配置は `place_on_round_spaces` 語彙への寄せ直しとして切り分けることを勧める（本書の範囲外）。

### 6.3 D-3・D-4 Rust 状態モデル（P1）

**D-3 定員の単一定義**: `Player::housing_capacity()` を `model.rs` に置き、`rooms()` と同じ場所に定義する。現行 3 箇所はこれに置き換える。中身の内訳は次表のとおりで、「いつ再計算されるか（時間的意味論）」を明示する。

| 成分 | 保持形 | 時間的意味論 | 対応カード |
|---|---|---|---|
| 部屋タイル | `Tile::Room` セル（`rooms()`） | 盤面から派生（常時） | 全員 |
| 恒常ボーナス | `extra_housing`（加算） | プレイ時に確定し不変 | B010 |
| 家政婦ボーナス | `has_homekeeper` ＋派生関数 | 毎回再評価（条件が崩れれば消える） | A085 |
| 二段ベッド等の条件ボーナス | 同上（フラグ＋派生） | 毎回再評価 | C010, D085（提案） |
| カード住居ラッチ | D-4 の集合 | 発動した時点の状態を保持（ラッチ） | A010, C085, E085, A127（期限付き） |
| 厩の人物容量 | （未定、§6.3 注記） | セルへの付属情報 | B085 |

**D-4 カード住居ラッチ**: カードごとに別々のブール欄を増やす（`has_*` の流儀）よりも、`BTreeSet<String>`（住居化したカードIDの集合）を 1 つ持つ形を提案する。理由は (a) A010／C085／E085 で保持すべき情報が「そのカードが今住居か」であり、カードIDをキーにすれば種別を問わず扱える、(b) ラッチの解除（A127 の期限）を集合からの除去で一元化できる、(c) セーブは `serde(default)` で空集合を省略できるからである。カウントは `housing_capacity()` 内で集合の大きさを加算する。E085 の食料カウンタは `card_accumulations`（§5.4）を流用し、閾値到達の判定は変換イベントの直後に行い、到達したら集合へ挿入する（到達後に条件が崩れたとき集合から外すかは U-4 未確定。恒久ラッチを採る場合は挿入のみ、剥離型を採る場合は毎回再評価に切り替える）。ハッシュ収録は「集合の中身がプレイ経路から一意に再計算できない」ため収録側に倒す判断を推奨するが、v5 互換の代償（旧フィクスチャのハッシュ維持）を伴うため、採用前に §5.5 の先例（`integrity_hash` 側で担保する方式）との比較で決めること。

B085 の厩については、`Cell`（`model.rs:174-182`）に人物容量の欄が無いため、(i) セルに欄を足す（`field_stones` の先例により v5 ハッシュ外に置ける）、(ii) プレイヤー側の集合でセル番号を保持する、のいずれかが必要である。いずれにせよ「その厩には動物を入れられない」という禁止側の情報も要るため、欄は容量と禁止をセットで持つこと。頻度が 1 枚のみであることを踏まえ、優先度は低くする（P3）。

### 6.4 部屋を読む述語との境界（P2 で明文化）

`has_empty_room`（C021 等）と `rooms_exceed_people`（A004 等）は、現仕様では「部屋タイル数と家族数の比較」として書かれている。一方 §5.1 の定員（`extra_housing` 込み）とは異なる量である。たとえば部屋タイル2枚・`extra_housing` で定員3（B010 所持）・家族2 の状態では、「定員が家族を上回る（定員余りあり）」は真だが「部屋タイル数が家族を上回る」は偽であり、両量は同値ではないため、どちらの量で判定するかをカードごとに文書化すべきである。既存の Rust 実装側にもこの混同が疑われる箇所がある（`card_events.rs:1936` 付近の `rooms() > family` による条件判定。ただし今回の対象カード群の実装ではなかったため、対応付けの全体監査は別タスク）。本書の提案は、述語名の意味を「部屋タイル数ベース」に固定し、定員ベースで判定したいカードは別述語（例: `has_free_housing`）を新設して使い分けることである。最終判断は §9 U-6 として人間に残す。

## 7. 実装状況の実測詳細（証拠）

### 7.1 改築系統

- ゲートの集約点: `next_house`（`engine.rs:594`）、`renovation_target`（614、C013 の初回石割引を解決）、`can_renovate`（627）、`renovate`（3730）、合法性側の参照は 1137 行目。A087 は `has_conservator`（`model.rs:289`）経由で `next_house` に入る。C013 は `first_renovation_stone`（`model.rs:295`、`FirstRenovationStoneDiscount` は 201-214）。D081 は `renovation_reed_discount`（`model.rs:305`）を `renovation_reed_cost`（`engine.rs:644`）が参照し、ゲートと支払いの両方に同じ値が使われる（割引の片方だけという事故が起きない設計）。
- 禁止の不在: `PassiveRule` に禁止変種なし（`cards/mod.rs:1428-1479`）、`Player` に禁止欄なし、文字列 `forbid` を含む本番コードは改築文脈で 0 件。A010・B033 の ID および英名は `src/cards/*.rs` に 0 件。

### 7.2 住居定員系統

- B010: `presets.rs:2771` で `HousingSpace(1)` として登録され、`verified_extra_simple_cards()`（2767）→ `verified_basic_card_set`（`cards/mod.rs:3762`）および `registry.rs:1182` の両経路に入る。テスト契約の期待値 `extra_housing:1` と写像が一致する唯一の全整合カード。
- A085: `presets.rs:2318`（`verified_passive_cards()`、2215）→ 登録経路は上記と同様。派生関数は `model.rs:690`、消費者は §5.1 の 3 箇所。テスト契約の境界（適格2室でも+1まで）と実装の「最初の1室で即1を返す」早期リターンが一致する。
- C010/C085/E085/A127/B085/D085: ID・英名とも `src/cards/*.rs` に 0 件。関連する汎用基盤として、`card_accumulations`（`model.rs:1045`、E085 用）、`Cell.stable`（`model.rs:176`、B085 用の欄は無し）だけが存在する。
- 家族数の上限: 増員の実行と合法性の双方で `family < 5` が独立に検査される（`engine.rs:1121, 1130, 3719`）。住居定員がいかに大きくても家族は5人までであり、C010 の「部屋5で定員が下がるか」の問題は取り得る家族数（最大5）には触れないが、合法性の判定値自体には影響する。

### 7.3 台帳・仕様フィールドが実装状況を表していない実測例

| カード | 台帳 `implementation_status` | 仕様 `implementation_status` | Rust 本番の実態 |
|---|---|---|---|
| A085 | `not_started` | `implemented` | 実装済み |
| D081 | `not_started` | `not_started` | 実装済み（`presets.rs:1428`） |
| D012 | `not_started` | `in_progress` | 部分実装（利益のみ） |
| B010 | `implemented` | `implemented` | 実装済み |

したがって本書および今後の監査では、台帳列・仕様欄のどちらも実装判定に使わず、§1 の方法で実測すること。

## 8. テスト設計への反映（提案）

仕様テスト契約（`data/bga-card-tests/`）は既に存在するが、Rust 側の回帰テストへの写像時に次の欠落を補うことを勧める。番号は §10 のアクションと対応する。

1. **改築禁止（D-1）**: 契約 A010-renovation／B033-renovation に対応する Rust テストを、(a) 木→粘土の段で禁止、(b) 粘土→石の段で禁止、(c) A087 所持時でも禁止、(d) 部屋建設は可能（禁止の非対象の確認）、(e) `legal_spaces` に改築スペースが出ないこと、(f) 保存・復元でフラグが保持されること、の 6 観点で置く。特に (a)(b) は段階ごとに独立している。
2. **定員の単一定義（D-3）**: 置き換え前後で 3 箇所の判定が一致する既存テスト（A085 のエンジン経路テスト等）が全て通ることを移行条件とし、加えて「部屋2＋B010＋家族2で増員合法」「部屋2＋C010（部屋4条件未達）で増員不可」等の境界を `housing_capacity()` の単体テストとして固定する。
3. **条件の再評価（C010）**: U-1 を「ちょうど4で消える」に裁定し、部屋5の契約（定員5）を追加した（2026-12-23、Issue #2014）。
4. **カード住居ラッチ（D-4）**: C085 の辞退経路は契約済み。加えて「ラッチ後に部屋を増やしても定員が二重に増えない」「E085 で食料が閾値を超えても住居は1つだけ（恒久ラッチを採る場合。U-4 決定後に確定）」を固定する。
5. **失効（A127）**: 帰結の決定（U-3）の後でないとテストが書けない。決定までは契約を保留扱いとして明示する。
6. **スコア非干渉の確認**: B010 等の住居化後も得点の部屋カテゴリが部屋タイル数ベースのままであること（§5.6）を回帰として置く。

## 9. 未確定事項・人間判断が必要な点

いずれも本書では決定しない。候補と影響を示す。

| 番号 | 論点 | 候補 | 根拠の強さ | 影響範囲 |
|---|---|---|---|---|
| U-1 | C010 は部屋「ちょうど4」で+1 か「4以上」で+1 か | (a) ちょうど4（現仕様の述語どおり）、(b) 4以上 | **裁定済み (a)**（2026-12-23、Issue #2014、`docs/rule-decisions.md` C010 節）: 台帳 `card_text` は定員+1でなく結果の定員5を述べ、BGA wiki `?p=3079` で同文を確認。部屋5契約 `C010-five-rooms` を追加 | C010 の実装形（派生値の条件）。家族上限5のため実戦差はないが定員値は5で固定 |
| U-2 | 改築禁止はカード駆動の改築（`operation:renovate`）も止めるか | (a) 全経路を止める、(b) 改築アクションのみ | 両カードの自己要約は無条件に読めるが、公式未照合。現仕様テストはアクション経路しか見ていない | D-1 の検査位置（`renovation_target` に置くかどうか）と将来のカード駆動改築 5 件 |
| U-3 | A127 のラウンド9失効時の帰結 | (a) 定員だけ失効し家族超過を許容、(b) 住まい無き人物を除去、(c) 家族を盤に戻す等の別処理 | 仕様テストは (b) を前提に書かれているが、Rust に人物除去・定員超過検出の双方が無く、公式未照合。弱い | A127 実装の可否自体。`family>=2` の不変条件（`model.rs:3652`）との整合も要判断。2人戦不可のため検証プールへの影響は限定的 |
| U-4 | E085 の住居化は「定員+1」のみか「得点上の部屋も+1」か。閾値到達後のラッチは恒久か | (a) 定員のみ・恒久ラッチ、(b) 部屋数にも算入、(c) 条件が崩れれば剥離 | 仕様ノートは「1人分の部屋」とだけ書き、テストは `is_room` の真偽しか見ていない。弱い | スコア（`score.rs` の部屋カテゴリ）、改築費用の基礎、部屋数述語への波及。既存モデルの分離（§5.6）に沿うのは (a) |
| U-5 | D085 の閾値「職業6枚（ドラフト変種では7枚）」の変種扱いと、条件充足の確認タイミング | (a) 6で固定し変種は対象外、(b) ゲーム設定のフラグで切替。確認タイミングは派生値として常時再評価するのが素直だが仕様は未規定 | 仕様自身が `needs_resolution` で「閾値・語彙・タイミング確認」の3件を未解決と明記。ドラフト変種のエンジン側表現は未確認 | D085 の実装範囲。変種フラグの新規導入の要否と、提案形 `live_condition` の妥当性 |
| U-6 | `has_empty_room`／`rooms_exceed_people` は部屋タイル数で判定するか定員で判定するか | (a) 部屋タイル数（現行仕様どおり）、(b) 定員ベース | 述語名は (a) を示唆する一方、プレイヤー感覚は (b)。公式未照合で弱い | 対象 9 件群の意味論と、Rust 側既存判定（`card_events.rs:1936` 付近）との対応付け |
| U-7 | 部屋数の上限自体があるか（`docs/rule-decisions.md:59` の既存未決事項） | (a) 上限なし（現行実装）、(b) 公式コンポーネント数に上限 | 既に未決として記録済み。本書の調査では新規の一次資料に当たっていないため判断材料なし | `build_room` と検証器の不変条件。C010 の U-1 判断の前提にもなる |
| U-8 | B033 の得点契約 `points_delta` が印刷 −3 を含む純増かどうか | (a) 効果分の獲得量（現仕様の式どおり）、(b) 印刷点込みの純増 | テストファイルだけでは一意に読めない。弱い | B033 実装時の期待値の置き方のみ（ゲーム仕様自体ではなくテスト契約の読み） |
| U-9 | A010 の前提（台帳の木の家条件）と C010 の前提（台帳の大進歩2）の真否 | (a) 台帳が正、(b) 仕様の前提なしが正 | 検証器は前提を突合しないためゲートでは検出不能。公式未照合で弱い | 両カードを実装する際の可否判定。A010 は「主改善経由のみ」の第三の制約との整合も含む |

## 10. 優先度別の次アクション（本書では実施しない）

| 優先度 | アクション | 内容 |
|---|---|---|
| P0 | 改築禁止の機構先行実装 | D-1（`PassiveRule::ForbidRenovation`、プレイヤーフラグ、`renovation_target` での検査、3 適用箇所の鏡写し、§8-1 のテスト）。機構が入るまで A010／B033 は登録しない |
| P0 | 人間判断の回収 | U-2（禁止の適用範囲）と U-3（A127 の帰結）を公式ルールで確認し、`docs/rule-decisions.md` への追記または仕様 `unresolved_fields` への降格で記録する |
| P1 | 定員の単一定義の抽出 | D-3（`housing_capacity()` への統一と既存テストの一致確認）。純粋なリファクタであり振る舞いを変えない |
| P1 | 仕様パラメータ統一形の採用 | D-2 を語彙文書へ追記し、対象 9 件の仕様を新形へ寄せる独立PR（本書は変更を含む・含まない）。あわせて `target:owner` 統一 |
| P1 | C010 の実装 | U-1 の決定後、派生値方式で実装し、部屋5の契約テストを追加する（§8-3）**実施済み**（実装 PR #2879、部屋5契約の追加は Issue #2014 追随） |
| P2 | 述語境界の明文化 | U-6 の決定を語彙文書に書き、`has_empty_room` 等の意味を固定する |
| P2 | 台帳との前提乖離の扱い | U-9 の確認と、検証器へ前提突合を加えるかどうかの判断（§4.4） |
| P2 | カード住居ラッチの基盤 | D-4（集合の保持形とハッシュ扱いの決定）。E085 の変換イベント列挙と決定窓の設計を含むため、A010／C085 より後でよい |
| P3 | B085 の厩人物容量 | セルへの付属情報の設計（§6.3）。対象1件のみのため後回しでよい |
| P3 | `modify_capacity` の非定員流用の寄せ直し | C043 等の別意味ステップを本来の語彙へ移す（本書の範囲外、別テーマと調整） |

## 11. 参照したファイル・典拠

- 設計・運用: `docs/design.md`（特に 92 行目の増員条件、106 行目のテスト方針）、`AGENTS.md`、`docs/rule-decisions.md`（59 行目の部屋数上限の未決事項）、`docs/bga-card-specification.md`（`bga_checked` と公式 `verified` の区別）。
- 語彙・スキーマ: `docs/bga-card-effect-vocabulary.md`（67 行目の `forbid_renovation` の定義など）、`schemas/bga-card-spec.schema.json`（`step.params` は自由オブジェクト）、`scripts/validate_bga_card_specs.py`（突合項目の範囲）。
- 仕様・テスト契約: `data/bga-card-specs/`（§3 の各 ID）、`data/bga-card-tests/`（同）、`data/bga-card-base-ledger.csv`（実装列は判定に不使用。前提の乖離確認にのみ使用）、`scripts/build_bga_card_specs.py`（仕様生成側の同語彙。例として A010 は 2993 行目付近、B033 は 742 行目付近、C010 は 2718 行目付近、C085 は 1570 行目付近に定義がある）。
- Rust 本番コード: `src/cards/mod.rs`（`PassiveRule` 1427–1479、`HousingSpace` の適用 2843、`verified_basic_card_set` 3737）、`src/cards/presets.rs`（D081 1428、A085/A087/C013/A026 を含む `verified_passive_cards` 2215〜、B010 2771）、`src/cards/band_d.rs`（D012 の部分実装の明記 190–205）、`src/card_events.rs`（適用の鏡写し 3368・7734、`handle_passive` 3352）、`src/model.rs`（`Cell` 174、`Player` の関連欄 281–305、`rooms()` 591、`homekeeper_extra_capacity()` 690、`card_accumulations` 1045、ハッシュ材料 1065〜）、`src/engine.rs`（改築系統 594–645、定員の消費箇所 1120–1137 と `grow()` 3718・`renovate()` 3730）、`src/score.rs`（部屋得点 92 付近）、`src/registry.rs`（登録収集 1153–1202）、`tests/card_accumulation_state.rs`（カウンタ基盤の現状注記）。
- 公式典拠について: 本書の調査範囲では Lookout 公式ルール本文への直接照合は行っていない。U-1〜U-9 は公式確認によってのみ確定できる論点として残し、既存記録（`docs/rule-decisions.md` の各項が引用する公式ルールブック／付録の参照）以上のページ引用は本書では行わない。
