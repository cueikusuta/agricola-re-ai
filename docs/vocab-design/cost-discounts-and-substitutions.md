# 語彙設計：コスト割引・コスト置換・支払計画選択 API・スペース／アクション限定割引（V04）

## 1. 対象範囲・基準コミット・実測方法

- **対象テーマ**：V04（`V04_COST_EXCHANGE`）のうち、**コスト割引（`discount_cost`）・固定コスト置換／上書き（`cost_override` / `fixed_cost`）・コスト置換（`substitute_cost` / 代替支払い）・プレイヤーの支払計画選択 API（#711）・スペース／アクション限定割引**を、仕様 JSON スキーマと Rust エンジン／API の両面から整理する。
- **基準コミット**：`main` = `ceb1b80d2af28378ed3bdaa254c5d4071a36b315`（2026-12-14、PR #1162 マージ時点）。作業ブランチ `docs/vocab-design-v04-cost-discounts` を同コミットから作成。
- **変更範囲（本書）**：本ファイルの新規追加のみ。既存ソースコード・`docs/design.md`・`PROGRESS.md`・`data/`・`docs/card-catalog-ae-audit.csv` は変更しない（§10 の次アクションは後続 PR の提案）。
- **境界と対象外**：
  - V04 のもう半面である「多段／可変レート交換（`multi_rate_exchange`: `D113`, `E106`, `B032` 等）」と「調理／パン焼き変換の上書き（`modify_cooking_or_baking`: `A060`, `C062`, `E063`, `E064` 等）」、および V08 のカード自体の OR プレイコスト（`play.cost_expr`）は、本書の支払計画モデル（B2 共通基盤）との接続境界のみ記し、個別の交換レート表設計は別設計書の範囲とする。
  - 小進歩アクションでの大進歩購入読み替え権限自体は [`docs/vocab-design/improvement-action-remapping.md`](improvement-action-remapping.md) が正本であり、本書は `C027`・`E109` 等の**コスト割引／コスト上書き側**の合成規則を接続する。
  - 改築禁止・部屋定員例外は [`docs/vocab-design/housing-and-renovation-exceptions.md`](housing-and-renovation-exceptions.md) に委ねる。
- **正本の順序**：ルール解釈は 2016 年改訂版 Lookout 公式ルール（出典が食い違う場合は 2026-12-04 人間決定により BGA を優先、`docs/rule-decisions.md`）、基本設計は `docs/design.md`、運用規則は `AGENTS.md`。推測で確定できない論点は §9「未確定事項」に選択肢・根拠の強さ・影響を分けて残す。
- **実測方法**：
  1. `data/bga-card-specs/*.json` 全 840 件を走査し、`operation: "discount_cost"` 全 21 ステップ（17 枚）、`substitute_cost` / `build_stable_alternate_cost` / `substitute` パラメータ全 11 ステップ（10 枚）、`cost_override` / コスト上書き全 3 件、および V04 該当 38 件（`docs/needs-resolution-vocabulary-gap-summary.md`）を抽出した。
  2. 実装有無は台帳 `implementation_status` に頼らず、`src/cards/*.rs`・`src/model.rs`・`src/engine.rs`・`src/engine/construction.rs`・`src/engine/fencing.rs` の本番コード定義と消費箇所を直接照合した。
  3. 検証ゲートは §10.4 に記録する（`validate_bga_card_specs.py`、`card_verification_blockers.py`、`validate_card_catalog.py`）。

> 証拠の強さの注記：仕様 JSON の `review.status = bga_checked` は第三者 BGA 向け Wiki との照合済みを意味し、Lookout 公式照合済み（`verified`）とは別軸である。本書のカード効果要約は仕様 JSON とテスト契約の自前の言い換えであり、公式原文・カード画像は含まない（`AGENTS.md` §6）。

---

## 2. 全体サマリー

### 2.1 コーパス実測と分類別内訳

`main`（`ceb1b80`）時点の仕様コーパス全 840 件の内訳は `bga_checked` 522 件、`needs_resolution` 313 件、`partial` 5 件。コスト割引・固定コスト置換・コスト置換に関わるカード群の分類は次のとおりである。

| 分類 | 代表カード（ID） | 特徴・構造 | 現行 Rust 本番の対応状況 |
|---|---|---|---|
| **D1. 定額・全域割引** | `A075`, `A088`, `A143`, `D081`, `D154` | 対象カテゴリの特定資源を定額減算（0 下限） | `A075`/`A088`/`A143`/`D081` は専用 `Player` 欄で実装済み。`D154`（石改築のみ石−2）は未実装 |
| **D2. スコープ細分化・比率・上限付き割引** | `C027`, `C088`, `C122`, `D074`, `B095`, `C013` | 特定大進歩3種のみ（`C027`）、支払木材2につき1（`D074`）、3/4棟目厩・13〜15本目柵（`C088`）、小進歩/大進歩/改築/部屋の個別割引（`C122`） | `B095`/`C013` のみ専用欄で実装済み。`C027`/`C088`/`C122`/`D074` は未実装 |
| **D3. 固定コスト置換（上書き）** | `B013`, `B126`, `C128`, `D121`, `E109` | 印刷コスト自体を固定値へ置換。ラウンド帯別（`C128`）、非併用制約（`D121`）、小進歩経由限定（`E109`）を含む | `B013`/`B126` のみ `wooden_room_cost`/`room_material_cost` で実装済み。`C128`/`D121`/`E109` は未実装 |
| **D4. スペース／アクション／トリガー限定割引** | `B128`, `D082`（柵側）, `D096`, `E130`, `A014`, `D015`, `A149` | 特定のアクションスペース使用時・改築後段・部屋建設後・カード付与アクション内だけに効く一時／局所割引 | `A149`（`build_room_with_reed_discount`）と `A013`/`E087`（`RenovateCost`）＋`B128`（`RenovateCost::MaterialDiscount`）のみ局所実装。他は未実装 |
| **S1. 1:1 資材置換（無制限／合計上限）** | `A016`, `A028`, `D088`, `D117` | 1対1で別資源へ置換。任意（`may`）で混合支払い可。`D088` は 4 アクション横断・1アクション最大 2 個 | `A016`/`D117` は `CostSubstitutionRule` で実装済みだが**自動フォールバックのみ**（選択 API なし）。`A028`/`D088` は未実装 |
| **S2. 種別ごと上限・非 1:1 比率・建設1回限定置換** | `C056`, `D082`（進歩側）, `D095`, `E060`, `B030`, `B145` | 各種1つまで（`D095`）、食料2→資材1の比率（`E060`）、1建設1回（`C056`）、外周柵2木→1柵+1点（`B030`）、改築後段進歩のみ（`D082`） | `B030` のみ自動最大化で実装済み（選択不可）。`C056`/`D082`/`D095`/`E060`/`B145` は未実装 |

### 2.2 結論（設計上の要点）

1. **現行 `CostSubstitutionRule` は「自動フォールバック専用」であり、プレイヤー選択権を満たさない（#711）。** `Player::resolve_cost_with_substitutions`（`src/model.rs:615-666`）は常に元の資源（`material_from`）を在庫から優先消費し、不足分だけ `material_to` で補う貪欲アルゴリズムである。しかし `A016`（踏み粘土）・`D088`（石臼職人）・`D095`（現場監督）・`D117`（木材の専門家）・`E060`（軍手）・`C056`（給餌柵）はいずれも「代用してもよい（may）」であり、**元の資源を温存して代替資源を先に払う混合支払い**が合法手でなければならない。`docs/bga-card-effect-vocabulary.md:531` の実装ゲートに従い、プレイヤーが選んだ支払計画（`PaymentPlan`）をアクション詳細に載せ、**同一の計画を合法性検査と実支払いの両方に使う単一経路**が必須である。
2. **割引・上書き・置換の適用順序（合成パイプライン）がエンジン内で未統一である。** 現行エンジンは `room_build_cost`（`src/engine/construction.rs:158-167`）、`renovation_payment`（同 `58-111`）、`card_costs`（`src/cards/mod.rs:3259-3286`）、`payable_major_cost`（`src/engine.rs:3966`）、`build_pastures`（`src/engine/fencing.rs:298-345`）の 5 箇所に計算が分散しており、固定コスト置換と割引とコスト置換の重畳順序が共通定義されていない。`C128`（木の家増築士）や `D121`（左官）のような「他の基本コスト置換とは併用不可だが、割引とは併用可」というルールを破綻なく扱うには、**4 段階パイプライン（基礎コスト → 置換選択 → 割引減算 → 支払計画置換）**を単一の純関数群として定義する必要がある。
3. **仕様 JSON 側で割引・上書き・置換の語彙が 4 系統に分裂している。** 同じ「コスト置換／上書き」が `other{kind: substitute_cost}`・`other{kind: build_stable_alternate_cost}`・`discount_cost{cost_override / max_food_substitution}`・`modify_capacity{scope: wood_room_cost}`（`C128`）・`allow_major_via_minor{cost}`（`E109`）に分散し、`scope` の命名も 15 種以上が乱立している（§4）。
4. **スペース／アクション限定修飾の仕組みが存在しない。** 現行 `Player` の割引欄はすべて「プレイヤー全域・永続」であり、`D082`（`HouseRedevelopment` の後段進歩のみ / `FarmRedevelopment` の後段柵のみ）や `E130`（`FamilyGrowthWithRoom` 使用時の進歩のみ）、`D095`（自身の `on_play` 建設のみ）、`D096`（部屋建設後の 1 枚のみ）を表現すると他経路へ割引が漏れる。修飾子の評価時に **`CostContext`（アクション種別・盤面スペース・対象カード／大進歩・イベント由来）** を渡す設計へ移行すべきである。
5. **非 1:1 比率・任意資材選択・種別上限が `CostSubstitutionRule` の型に収まらない。** 現行 `CostSubstitutionRule`（`src/model.rs:113-121`）は単一の `material_from: Good` → 単一の `material_to: Good`、1:1 固定、`max_per_action: Option<u32>` のみであり、`D088`（任意の建築資材4種から合計2まで→小麦）、`D095`（4種それぞれ1つまで→食料）、`E060`（食料2→任意建築資材1の2:1比率）、`C056`（1回の厩建設で1棟のみ木2→粘土1、あるいは木1→粘土1：U-3）を表現できない。

---

## 3. 全対象詳細一覧（代表 6 枚および周辺 V04 カード）

凡例：仕様 = `data/bga-card-specs/<ID>.json` の `review.status`。Rust = 本番コード実測（`#[cfg(test)]` 外）。

### 3.1 重点対象 6 枚（V04 代表スペック）

| ID | 種別・名前（日 / 英） | 区分 | 仕様の現行符号化（要約） | 仕様 status | Rust 本番 | テスト契約 |
|---|---|---|---|---|---|---|
| **C056** | 小進歩 給餌柵 / Feed Fence | S2（建設1回限定代替） | `passive` + `other{kind: build_stable_alternate_cost, pay_good: clay, pay_amount: 1, once_per_build: true}`（＋ `after_stable_built` 食料報酬） | `needs_resolution`（V02 残：最後の厩判定） | 未実装 | `C056-normal`, `C056-clay-build`, `C056-clay-limited`, `C056-timing-pending` |
| **D082** | 小進歩 狩りの記念品 / Hunting Trophy | S2 ＋ D4（スペース限定置換・割引） | `passive` + `substitute_cost{scope: renovation_improvements, material_from: any_building_resource, material_to: clay, amount: 1}` ＋ `substitute_cost{scope: farm_redevelopment_fences, material_from: wood, material_to: wood, amount: 3}`（＋ V08 猪 OR コスト） | `needs_resolution`（V08 ＋ V04） | 未実装 | `D082-pay-return-boar`, `D082-pay-cook-boar`, `D082-renovation-discount`, `D082-fence-discount` |
| **D088** | 職業 石臼職人 / Millwright | S1（合計上限＋任意資材置換） | `on_play` 小麦+1 ＋ `passive` `substitute_cost{scope: fence_stable_room_renovation, material_from: any_building_resource, material_to: grain, amount: 1, max_substitutions: 2}`、`decision_owner: owner` | `needs_resolution`（#711 支払計画選択） | 未実装 | `D088-on-play-gain-grain`, `D088-substitute-fence-1-grain`, `D088-substitute-stable-2-grain`, `D088-substitute-room-2-grain-max`, `D088-substitute-renovation-2-grain-max` |
| **D095** | 職業 現場監督 / Site Manager | S2 ＋ D4（プレイ時限定・種別ごと上限） | `on_play` `build_improvement{options: any_major_improvement, cost: original}` ＋ `substitute_cost{material_from: [wood,clay,reed,stone], material_to: food, scope: one_each_per_type}` | `needs_resolution`（V04 単独） | 未実装 | `D095-build-major-improvement-substitute-wood`, `D095-substitute-all-four-materials`, `D095-cannot-substitute-more-than-one-per-type` |
| **E060** | 小進歩 軍手 / Working Gloves | S2（非 1:1 比率・職業コスト置換） | `on_play` 食料+1 ＋ `trigger: pay_occupation_cost` `discount_cost{max_food_substitution: 2, substitute_with: building_material, ratio: {food: 2, material: 1}}`、`optional: true` | `needs_resolution`（V01 残：`pay_occupation_cost`） | 未実装 | `E060-on-play`, `E060-cost-sub` |
| **E109** | 職業 編みひも作り / Braid Maker | D3 ＋ D4（小進歩経由限定コスト上書き） | `passive` `allow_major_via_minor{improvements: [basketry], cost: [reed 1, stone 1]}`（＋収穫 1葦→2食料） | `needs_resolution`（V01 ＋ V04） | 未実装 | `E109-reed-to-food`, `E109-no-reed-no-conversion`, `E109-basketry-via-minor-action` |

### 3.2 関連する割引・上書き・置換カード一覧（設計の網羅性確認）

| ID | 種別・名前 | 区分 | 要約（仕様 JSON ベース） | 仕様 status | Rust 本番 |
|---|---|---|---|---|---|
| `A016` | 小進歩 踏み粘土 / Rammed Clay | S1 | 柵建設で木→粘土（1:1、上限なし） | `bga_checked` | **実装済み**（`band_a.rs:53-74`、自動フォールバックのみ） |
| `A028` | 小進歩 森の学校 / Forest School | S1 | 職業コストで食料→木（1:1） | `bga_checked` | 未実装（`CostSubstitutionScope::OccupationCost` のみ定義済み） |
| `D117` | 職業 木材の専門家 / Wood Expert | S1 | 進歩コストで木→食料（1:1、最大2） | `bga_checked` | **実装済み**（`band_d.rs`、自動フォールバックのみ） |
| `A075` | 小進歩 木工道具箱等 / Improvement Wood Discount | D1 | 進歩の木コスト −1 | `bga_checked` | **実装済み**（`presets.rs`、`ImprovementWoodDiscount(1)`） |
| `A088` | 職業 柵立て / Fence Builder | D1 | 柵の木コスト −3（上限3） | `bga_checked` | **実装済み**（`presets.rs:2307`、`FenceWoodDiscount(3)`） |
| `A143` | 職業 石切り / Stonecutter | D1 | 進歩・部屋・改築の石コスト −1 | `bga_checked` | **実装済み**（`StoneDiscount(1)`） |
| `B013` | 小進歩 木造小屋等 | D3 | 木の部屋の固定コスト上書き（木2+葦2） | `bga_checked` | **実装済み**（`presets.rs:2301`、`WoodenRoomCost(2)`） |
| `B095` | 職業 レンガ積みの親方 / Master Bricklayer | D2 | 大進歩の石コストを「増築部屋数」ぶん軽減 | `bga_checked` | **実装済み**（`presets.rs:2313`、`MajorStoneDiscountByRooms`） |
| `B126` | 職業 建築家系 | D3 | 部屋建設の固定コスト上書き（現在材質3+葦2） | `bga_checked` | **実装済み**（`presets.rs:2319`、`RoomCost(3)`） |
| `B030` | 小進歩 棒杭柵 / Wood Palisades | S2 | 農場外周の柵1本につき2木支払い＋終了時1点 | `bga_checked` | **実装済み**（`fencing.rs:325-339`、自動最大化のみ） |
| `C013` | 小進歩 木製スライドハンマー | D2 | 木5室以上の初回改築で石直通＋石−2 | `bga_checked` | **実装済み**（`presets.rs:2325`、`FirstRenovationStoneDiscount`） |
| `D081` | 小進歩 屋根梯子 / Roof Ladder | D1 | 改築の葦 −1（＋改築後石+1） | `bga_checked` | **実装済み**（`RenovationReedDiscount(1)`） |
| `C027` | 小進歩 建築設計図 / Blueprint | D2 | 家具製作所・製陶所・カゴ製作所の石 −1 | `bga_checked` | 未実装 |
| `C088` | 職業 材木屋系 | D2 | 木部屋木−2、3/4棟目厩木−1、13〜15本目柵木−1 | `bga_checked` | 未実装 |
| `C122` | 職業 レンガ貼り / Bricklayer | D2 | 進歩・改築の粘土−1、部屋建設の粘土−2 | `bga_checked` | 未実装 |
| `C128` | 職業 木の家増築士 / Wooden Hut Extender | D3 | 木の部屋コストを R1-5:5木1葦 / R6-7:4木1葦 / R8+:3木1葦に置換（他置換と併用不可、割引と併用可） | `needs_resolution` | 未実装 |
| `D074` | 小進歩 王家の木材 / Royal Wood | D2 | 農場拡張・進歩で支払う木材2につき1割引 | `needs_resolution` | 未実装 |
| `D096` | 職業 家具調達人 / Furnisher | D4 | 部屋建設後、大小進歩1枚の木 −1 | `needs_resolution` | 未実装 |
| `D121` | 職業 左官 / Clay Plasterer | D3 | 粘土改築を 1粘土+1葦、粘土部屋を 3粘土+2葦に置換（レンガの柱と併用不可） | `needs_resolution` | 未実装 |
| `D154` | 職業 煙突掃除人 / Chimney Sweep | D1 | 石の家への改築コスト石 −2（＋他者石家得点） | `needs_resolution` | 未実装 |
| `E130` | 職業 やり手 / Overachiever | D4 | 「子供がほしい」使用時、大小進歩を任意資材1軽減で追加建設 | `needs_resolution` | 未実装 |
| `B128` | 職業 改築割引系 | D4 | 特定スペース後の改築で粘土/石 −2 | `bga_checked` | `RenovateCost::MaterialDiscount` で実装済み（§6.4 の `local_modifiers` 統一対象） |
| `B145` | 職業 葦置換系 | S2 | 葦コスト 1/2 を木 1 で代替（`substitute_reed_with_wood`） | `bga_checked` | 未実装 |

---

## 4. 仕様 JSON 側の指摘（語彙の不統一）

### 4.1 コスト修飾の表現が 5 系統に分裂している

`schemas/bga-card-spec.schema.json` は `step.params` の中身を自由オブジェクトとして受けるため、同種のコスト修飾が次の 5 系統に分裂している。

| 現行の表現系統 | 使用カード例 | 問題点 |
|---|---|---|
| `operation: "discount_cost"` | `A075`, `C027`, `C122`, `B013`, `E060` | 通常の減算（`A075`）、固定コスト上書き（`B013`: `mode: fixed_cost`）、比率付きコスト置換（`E060`: `max_food_substitution`）が同じ `discount_cost` に混在している |
| `operation: "other", kind: "substitute_cost"` | `A016`, `A028`, `D082`, `D088`, `D095`, `D117` | 上限パラメータ名が `max_substitutions`（`D088`）・`segment_cap`（`D117`）・`amount`（`D082`）・`scope: "one_each_per_type"`（`D095`）の 4 通りに分裂している |
| `operation: "other", kind: "build_stable_alternate_cost"` / `"substitute_reed_with_wood"` | `C056`, `B145` | 汎用 `substitute_cost` の特化別名がカード単位で新設されている |
| `operation: "modify_capacity", scope: "wood_room_cost"` | `C128` | 容量変更ではなく部屋コスト置換なのに `modify_capacity` へ流用されている（`housing-and-renovation-exceptions.md` §4.2 の指摘と同根） |
| `operation: "other", kind: "allow_major_via_minor", cost: [...]` | `E109` | 読み替え権限の中に裸の `cost` 配列が埋め込まれ、固定上書きか差引割引かが型で判別できない |

### 4.2 `scope` 文字列の乱立と軸の混同

実測した `scope` / `cost_type` / `target_action` には少なくとも 15 種類以上の表記が混在している：
- アクション種別軸：`improvements` / `improvement_cost` / `minor_improvement` / `major_improvement_only` / `room_building` / `room` / `wood_room_construction` / `fence_building` / `renovation` / `occupation_cost` / `fence_stable_room_renovation` / `farm_expansion_and_improvements` / `improvement_or_renovation`
- 盤面スペース軸：`renovation_improvements`（`D082`: 改築＋進歩マスの後段進歩）、`farm_redevelopment_fences`（`D082`: 農場再開発マスの後段柵）、`action_space_name: "子供がほしい"`（`E130`）
- 対象カード名軸：`joinery,pottery,basketmakers_workshop`（`C027` カンマ区切り文字列）
- 上限モード軸：`one_each_per_type`（`D095` — スコープではなく上限規則が `scope` 欄に入っている）
- 建設順序軸：`stable_construction_3rd_or_4th` / `fence_construction_13th_to_15th`（`C088`）

これらを単一のフラット文字列 `scope` に詰め込むと、機械処理側で正規表現や個別分岐が爆発する。§6.1 のとおり、**対象アクション集合（`actions`）・盤面スペース制約（`spaces`）・対象カード／材質フィルタ（`target_filter`）・上限規則（`cap`）**を直交するフィールドへ分離すべきである。

### 4.3 `D082` の柵軽減が `substitute_cost` として誤分類されている

`data/bga-card-specs/D082.json:64-73` は農場再開発時の柵コスト軽減を `kind: "substitute_cost", material_from: "wood", material_to: "wood", amount: 3` と符号化している。同種資源 `wood -> wood` の置換は意味論上「置換」ではなく**スペース限定割引（`discount_cost`、`spaces: ["farm_redevelopment"]`、`actions: ["fence_building"]`、`good: "wood", amount: 3`）**である。正規語彙では割引と置換を明確に分離すべきである。

### 4.4 `E060` のトリガーと `optional` / `decision_owner` の不統一

- `E060`（軍手）は `trigger: "pay_occupation_cost"` + `operation: "discount_cost"` だが、V01 語彙案（`docs/bga-card-effect-vocabulary.md:441`）の正本名は `before_pay_occupation_cost` であり、効果の実体は `substitute_cost`（`food: 2 -> any_building_resource: 1`）である。
- `D088`・`D095`・`A016`・`D117`・`C056` のコスト置換はルール上いずれも「代用してよい（任意）」だが、仕様 JSON では `optional: false`（常時ルールとしての付与自体は強制、適用判断は実行時）と `optional: true`（`E060`）が混在している。`passive` 権限の付与自体は `optional: false` とし、**「支払時の適用選択が任意であること」は `substitute_cost` の意味論（および `decision_owner: "owner"`）として固定する**のが安全である。

---

## 5. Rust 状態モデル・エンジン側の指摘

### 5.1 現行のコスト計算 5 経路の分散と不整合

現行 `main` では、コスト計算・割引・置換が次の 5 箇所に独立して実装されている。

| 支払い対象 | 現行の実装箇所 | 適用中の割引／置換 | 欠落している機能 |
|---|---|---|---|
| **小進歩・職業カード** | `src/cards/mod.rs:3259-3303`（`card_costs` / `payable_costs`） | 小進歩：`improvement_wood_discount`, `stone_cost_discount` ＋ `CostSubstitutionScope::ImprovementCost`。<br>職業：`extra_food`（授業料）＋ `CostSubstitutionScope::OccupationCost` | スペース文脈なし（`D082`/`E130`/`D096` 不可）、粘土割引なし（`C122`）、比率割引なし（`D074`）、支払計画選択なし（`D117`/`A028`/`E060`） |
| **大進歩（市場購入）** | `src/engine.rs:3920-3991`（`buy_improvement` → `payable_major_cost`） | 全域木割引・全域石割引・`major_stone_discount_by_rooms` ＋ `ImprovementCost` 置換 | 対象大進歩限定割引なし（`C027`）、コスト上書きなし（`E109`）、カード駆動限定置換なし（`D095`）、スペース限定なし（`D082`/`E130`）、支払計画選択なし |
| **部屋建設** | `src/engine/construction.rs:158-167, 217-243, 326-346`（`room_build_cost` / `build_room`） | `wooden_room_cost`, `room_material_cost`, `stone_cost_discount`, 局所 `reed_discount_per_room`（`A149`） | **コスト置換を一切呼ばない**（`D088` 不可）、ラウンド依存置換なし（`C128`）、粘土部屋割引／置換なし（`C122`/`D121`）、比率割引なし（`D074`） |
| **厩建設** | `src/engine/construction.rs:284-291, 348-366`（`build_stable` / `build_stable_with_wood`） | 固定 2 木（またはカード指定の固定木数）のみ | **割引もコスト置換も一切呼ばない**（`C056`/`C088`/`D074`/`D088` 不可） |
| **柵建設** | `src/engine/fencing.rs:298-345`（`build_pastures`） | `free_field_fences_once`, `free_outer_edge_fences`, `palisade_perimeter_fences`, `free_fence_wood` ＋ `pay_with_substitutions(FenceBuilding)` | `B030` が自動最大化（プレイヤー選択不可）、`pay_with_substitutions` が自動フォールバック（`A016`/`D088` 選択不可）、`FarmRedevelopment` 限定割引なし（`D082`） |
| **改築** | `src/engine/construction.rs:58-130, 388-419`（`renovation_payment` / `renovate_with_cost`） | `stone_cost_discount`, `first_renovation_stone`, `renovation_reed_discount`, `RenovateCost` | **コスト置換を一切呼ばない**（`D088` 不可）、粘土改築固定上書きなし（`D121`）、石改築限定割引なし（`D154`）、`DiscountOneBuildingResource` が材質優先で自動決定（選択不可） |

### 5.2 `resolve_cost_with_substitutions` が抱える 4 つの構造的欠陥

`src/model.rs:615-666` の現行実装は次の 4 点で V04 の実装ゲート（`docs/bga-card-effect-vocabulary.md:531`、Issue #711）を通過できない。

1. **自動フォールバック固定（選択権の欠落）**：`primary = amount.min(avail)` で元資源を可能な限り全消費してから不足分だけ置換するため、「木が 4 あるが、次の部屋建設のために木を 2 残し、柵 2 本を粘土 2（`A016`）や小麦 2（`D088`）で払いたい」という合法手が表現できない。
2. **単一 `material_from` / `material_to`・1:1 固定**：`CostSubstitutionRule`（`src/model.rs:113-121`）は 1 対 1 の単一資源ペアしか表せず、`D088`（任意の建築資材4種→小麦、**4種共有の合計上限2**）を 4 本の独立ルールに展開すると「各種2個＝合計最大8個」に誤動作する。また `E060` の「食料2→任意建築資材1（2:1）」は整数 1:1 では表せない。
3. **複数ルール競合時の順序依存**：`cost_substitutions: Vec<CostSubstitutionRule>` をプレイ順の線形走査で貪欲消費するため、複数の置換カード（例：`A016` 粘土置換＋`D088` 小麦置換）を同時に持つとき、どちらを何個使うかをプレイヤーが選べず、プレイ順で勝手に決まってしまう。
4. **事前合法性検査と実支払いの分離リスク**：`fencing.rs:143` の `single_cell_pasture` は `p.fence_material_budget()` を参照して簡易判定している一方、`build_pastures` は `pay_with_substitutions` を呼ぶ。複数資源にまたがる上限・比率置換が入ると、単純なスカラー `budget` 関数では判定が破綻し、合法性検査と実支払いが乖離する危険がある。

### 5.3 `Detail` 列挙型と `PendingResolution` に支払計画を運ぶ枠がない

`src/engine.rs:110-204` の `Detail` には、パン焼き配分（`BakeAllocation`）や購入モード（`PurchaseMode`）のようにプレイヤーの細部選択を運ぶ先例があるが、**コスト支払計画を運ぶフィールドはどの `Detail` 変種にも無い**。また、`on_play` のカード駆動建設（`D095` の大進歩建設や `A013`/`E087` の `PendingKind::Renovate`）でも、支払計画を運ぶ `PendingResolution` フィールドが無い。

### 5.4 `B013` / `B126` の固定置換と `C128` / `D121` の相互作用

`src/engine/construction.rs:158-167` の `room_build_cost` は `normal.min(p.wooden_room_cost.unwrap_or(5))` と書き、石の家の場合だけ `normal.saturating_sub(p.stone_cost_discount)` を引く。ここには 2 つの課題がある：
- `C128`（木の家増築士）はラウンド番号（R1-5 / R6-7 / R8+）によって木の部屋の木材数が 5 / 4 / 3 に変わるうえ、**葦も 1 に減る**（現行 `build_room` は葦を `2` 固定でハードコード：`construction.rs:342`）。
- `C128` と `B013`（木2+葦2）や `B126`（材質3+葦2）のような**複数の基本コスト置換カードが同居した場合**、「他の基本コスト置換とは併用不可（どちらか有利な方を選ぶ）」かつ「割引（`C088` 等）とは併用可」という規則を `Option<u32>` の単一フィールドでは表現できない（`D121` 左官とレンガの柱の非併用も同型）。

### 5.5 セーブ互換・`LOG_VERSION=5` ハッシュ・観測の制約

現行の `Player::cost_substitutions`（`src/model.rs:474-475`）は `#[serde(default, skip_serializing_if = "Vec::is_empty")]` で、`PlayerHashMaterialV5` 外に置かれている（既存セーブおよび v5 ハッシュのバイト一致を維持）。新設する支払計画フィールド（`Detail` / `PendingResolution` / `RecordedAction`）も、`#[serde(default, skip_serializing_if = "Option::is_none")]` を徹底すれば、置換を使わない既存ログ・リプレイ・セーブとの後方互換を完全に保てる。

---

## 6. 設計提案

### 6.1 D-1 仕様 JSON の正規語彙（V04 割引・上書き・置換の統一形）

現行の 5 系統を以下の **3 操作** に整理し、`docs/bga-card-effect-vocabulary.md` の V04 節を厳密化する（本書では仕様 JSON を変更せず、後続 PR で適用する）。

#### (a) 共通の適用範囲オブジェクト `CostTarget`

割引・上書き・置換のすべてで共通の `target_scope` 構造を使い、フラット文字列 `scope` の乱立を解消する。

```json
{
  "actions": ["fence_building", "stable_building", "room_building", "renovation"],
  "spaces": ["house_redevelopment"],
  "house_materials": ["clay"],
  "improvement_filter": {
    "kind": "major_only",
    "ids": ["joinery", "pottery", "basketmakers_workshop"]
  },
  "trigger_local_only": false
}
```

- `actions`（必須・配列）：`minor_improvement` / `major_improvement` / `occupation_cost` / `room_building` / `stable_building` / `fence_building` / `renovation` の閉じた enum 集合。
- `spaces`（省略可・配列）：指定時は該当盤面スペース上でのアクションに限定（例：`D082` の `["house_redevelopment"]`・`["farm_redevelopment"]`、`E130` の `["family_growth_with_room"]`）。省略時は全スペース（およびカード付与アクション。ただし U-6 参照）。
- `house_materials`（省略可）：部屋建設時の家の材質、または改築先の家の材質（例：`C128` は `["wood"]`、`D121` は `["clay"]`、`D154` は `["stone"]`）。
- `improvement_filter`（省略可）：特定の大進歩 ID 集合（`C027`, `E109`）や `minor_only` / `major_only`。
- `trigger_local_only`（省略可、既定 `false`）：`true` のとき、そのステップを内包するイベント／カード付与アクション（例：`D095` の `on_play` 建設、`D096` の部屋建設後 1 枚、`E130` の追加進歩）の支払い**だけ**に効く。

#### (b) `operation: "discount_cost"` の正規形（減算と固定コスト置換を `mode` で分離）

```json
// 1. 定額／比率割引（例: D074 王家の木材）
{
  "operation": "discount_cost",
  "target": "owner",
  "params": {
    "mode": "reduce",
    "target_scope": { "actions": ["room_building", "stable_building", "minor_improvement", "major_improvement"] },
    "good": "wood",
    "amount": 1,
    "per_paid": 2,
    "segment_cap": null
  }
}

// 2. 固定コスト置換／上書き（例: C128 木の家増築士、D121 左官）
{
  "operation": "discount_cost",
  "target": "owner",
  "params": {
    "mode": "replace_base",
    "target_scope": { "actions": ["room_building"], "house_materials": ["wood"] },
    "by_round": [
      { "max_round": 5, "cost": [{ "good": "wood", "amount": 5 }, { "good": "reed", "amount": 1 }] },
      { "max_round": 7, "cost": [{ "good": "wood", "amount": 4 }, { "good": "reed", "amount": 1 }] },
      { "max_round": 14, "cost": [{ "good": "wood", "amount": 3 }, { "good": "reed", "amount": 1 }] }
    ],
    "non_stacking_group": "base_cost_replacement",
    "non_stacking_with": []
  }
}
```

- `mode: "reduce"` は減算（`amount` 固定、`per_paid` 比率、`per_count` 部屋数等の式、`chosen_resource: true` の任意資材 1 軽減〔`E130`・`E087`〕）。
- `mode: "replace_base"` は印刷コストの基礎値置換（`cost` または `by_round`）。既定で他の `replace_base` とは併用不可（複数所持時はプレイヤーまたは有利側を選択、U-2）、`mode: "reduce"` とは併用可。特定カードとの明示非併用は `non_stacking_with: ["<card_id>"]`（`D121` のレンガの柱）で記す。

#### (c) `operation: "other", kind: "substitute_cost"` の正規形

```json
// 例1: D088 石臼職人（4種共有の合計上限2）
{
  "operation": "other",
  "target": "owner",
  "params": {
    "kind": "substitute_cost",
    "target_scope": { "actions": ["fence_building", "stable_building", "room_building", "renovation"] },
    "from_goods": ["wood", "clay", "reed", "stone"],
    "to_goods": ["grain"],
    "ratio": { "from": 1, "to": 1 },
    "cap": { "max_total": 2, "max_per_from_good": null, "once_per_build": false }
  }
}

// 例2: D095 現場監督（各種1つまで食料1、プレイ時限定）
{
  "operation": "other",
  "target": "owner",
  "params": {
    "kind": "substitute_cost",
    "target_scope": { "actions": ["major_improvement"], "trigger_local_only": true },
    "from_goods": ["wood", "clay", "reed", "stone"],
    "to_goods": ["food"],
    "ratio": { "from": 1, "to": 1 },
    "cap": { "max_total": null, "max_per_from_good": 1, "once_per_build": false }
  }
}

// 例3: E060 軍手（食料2まで→任意建築資材1、2:1比率）
{
  "operation": "other",
  "target": "owner",
  "params": {
    "kind": "substitute_cost",
    "target_scope": { "actions": ["occupation_cost"] },
    "from_goods": ["food"],
    "to_goods": ["wood", "clay", "reed", "stone"],
    "ratio": { "from": 2, "to": 1 },
    "allow_partial_from": true,
    "cap": { "max_total_from": 2, "max_per_from_good": null, "once_per_build": false }
  }
}

// 例4: C056 給餌柵（1建設アクションにつき厩1棟だけ粘土1で代替）
{
  "operation": "other",
  "target": "owner",
  "params": {
    "kind": "substitute_cost",
    "target_scope": { "actions": ["stable_building"] },
    "from_goods": ["wood"],
    "to_goods": ["clay"],
    "ratio": { "from": 2, "to": 1 },
    "cap": { "max_applications": 1, "once_per_build": true }
  }
}
```

> 注記：`C056` の `ratio.from`（通常厩 2 木を粘土 1 で代替するのか、1 木を粘土 1 で代替するのか）は仕様 `notes` と通常厩コスト（2 木）の間に確認点が残るため §9 U-3 に切り出す。また `E060` の `allow_partial_from`（職業コストが食料 1 のときに建築資材 1 で払えるか）も §9 U-4 に切り出す。

#### (d) 重点 6 枚の正規形写像表

| ID | 現行形 | 正規語彙への写像 |
|---|---|---|
| `C056` | `other{kind: build_stable_alternate_cost}` | `substitute_cost`（`actions: ["stable_building"]`, `to_goods: ["clay"]`, `once_per_build: true`、比率は U-3） |
| `D082` | `substitute_cost`×2（うち柵側は `wood->wood`） | (1) `substitute_cost`（`spaces: ["house_redevelopment"]`, `actions: ["minor_improvement","major_improvement"]`, `from_goods: building_4`, `to_goods: ["clay"]`, `max_per_from_good: 1`）＋ (2) `discount_cost(mode: reduce)`（`spaces: ["farm_redevelopment"]`, `actions: ["fence_building"]`, `good: "wood", amount: 3`） |
| `D088` | `substitute_cost{max_substitutions: 2}` | `substitute_cost`（`actions: [fence,stable,room,renovation]`, `from_goods: building_4`, `to_goods: ["grain"]`, `cap.max_total: 2`） |
| `D095` | `substitute_cost{scope: one_each_per_type}` | `substitute_cost`（`actions: ["major_improvement"]`, `trigger_local_only: true`, `from_goods: building_4`, `to_goods: ["food"]`, `cap.max_per_from_good: 1`） |
| `E060` | `trigger: pay_occupation_cost` + `discount_cost` | `passive` `substitute_cost`（`actions: ["occupation_cost"]`, `from_goods: ["food"]`, `to_goods: building_4`, `ratio: {from:2, to:1}`, `allow_partial_from` は U-4） |
| `E109` | `allow_major_via_minor{cost: [reed 1, stone 1]}` | `allow_major_via_minor` は権限のみ持ち、コストは `discount_cost(mode: replace_base)`（`spaces: ["meeting_place"]`, `improvement_filter.ids: ["basketry"]`）として分離（U-1 の意味確定後） |

---

### 6.2 D-2 統一コスト解決パイプラインと `CostContext`（P0）

すべての支払い経路（進歩・職業・部屋・厩・柵・改築・カード駆動建設）が共有する**単一の純関数パイプライン**を提案する（`src/cost.rs` 新設または `src/engine/cost.rs`）。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostActionKind {
    MinorImprovement,
    MajorImprovement,
    OccupationCost,
    RoomBuilding,
    StableBuilding,
    FenceBuilding,
    Renovation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CostContext<'a> {
    pub action: CostActionKind,
    pub space: Option<Space>,                 // 盤面スペース由来なら Some(space)、カード駆動なら None
    pub round: u8,
    pub house_material: Option<House>,        // 部屋建設時の家材質、または改築先の家材質
    pub target_improvement: Option<Improvement>,
    pub target_card_id: Option<&'a str>,
    pub local_modifiers: &'a [CostModifier],  // D095 / D096 / E130 / A149 / E087 等の局所修飾子
}
```

#### 4 段階の決定論的解決順序

```text
[Stage 1] 基礎コスト (Base Cost)
   - 小進歩/職業: card.cost + occupation_fee (food)
   - 大進歩: Improvement::cost()
   - 部屋: 5 × house_material + 2 reed (1室あたり; 複数室は室数倍または1室ごと)
   - 厩: 2 wood (1棟あたり)
   - 柵: 新規辺数 × wood (C016/E016 の無料辺は Stage 1 幾何計算で除外)
   - 改築: rooms() × target_material + 1 reed

[Stage 2] 基本コスト置換 (Base-Cost Replacement: mode = replace_base)
   - CostContext に合致する置換候補（B013, B126, C128, D121, E109 等）を収集
   - 互いに非併用（non_stacking_group / non_stacking_with）の置換は最大 1 件のみ適用
   - 複数候補が並立する場合は PaymentPlan.base_override で明示指定（省略時は未適用または U-2 の既定規則）

[Stage 3] 割引減算 (Discounts: mode = reduce)
   - 対象スコープ（actions / spaces / house_materials / improvement_filter / local_modifiers）が合致する割引を適用
   - 定額割引（A075, A088, A143, C027, C122, D081, D154, D082柵, D096）および部屋数連動（B095, C013）を合算して 0 下限（saturating_sub）
   - 比率割引（D074: 支払木材 2 につき 1 割引）は定額割引の前後どちらで評価するか（§9 U-5）を固定したうえで減算
   - 任意資材 1 軽減（E130, E087 の DiscountOneBuildingResource）は PaymentPlan.chosen_discounts で対象資源を明示

[Stage 4] 支払計画によるコスト置換 (Substitutions + Supply 検証)
   - Stage 3 出力（post_discount_cost: BTreeMap<Good, u32>）に対して PaymentPlan.substitutions を検証・適用
   - 各置換エントリが「有効なルール（パッシブ＋local_modifiers）に一致」「ratio・max_total・max_per_from_good・once_per_build を超過しない」「post_discount_cost の元資源を超過しない」ことを検査
   - 変換後の最終支払マップ final_payment: BTreeMap<Good, u32> を生成し、player.supply で全品目が支払い可能か検証（fail-closed）
```

**不変条件（単一経路保証）**：
- `can_afford_with_plan(player, ctx, base, plan)` と `pay_with_plan(player, ctx, base, plan)` は**同一の `resolve_payment_plan` 関数**を呼ぶ。合法性検査だけを通って支払いで落ちる、あるいは支払いで別プランが実行されることを構造上禁止する。
- スコープ付き割引・置換ルールは、既存の `AllowMajorViaMinor` と同じく**プレイ済みカード定義（`card_set` + `played_cards`）からライブ導出する方式を原則**とし、`Player` へのアドホックな個別ブール／カウンタ欄の乱造を止める（既存の `Player` 欄 `improvement_wood_discount` 等は後方互換のため維持しつつ、新設 V04 カードはライブ導出側へ統一する）。

---

### 6.3 D-3 プレイヤー支払計画選択 API（#711 対応・P0）

#### (a) `PaymentPlan` データ型（serde 互換・決定論的）

```rust
/// 1 回の支払いアクションにおけるプレイヤーの明示的な支払計画。
/// 置換・任意資材割引・基本コスト上書き選択を 1 つのシリアライズ可能な構造体にまとめる。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentPlan {
    /// 複数の基本コスト置換（B013 / C128 / D121 / E109 等）が競合する場合の選択カード ID。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_override_card: Option<String>,

    /// 「任意の建築資材 1 軽減」（E130 / E087 等）でどの資源を軽減するかの選択。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen_discounts: Vec<ChosenDiscount>,

    /// コスト置換の明示割当（A016 / A028 / C056 / D082 / D088 / D095 / D117 / E060 等）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub substitutions: Vec<SubstitutionAllocation>,

    /// B030 棒杭柵のように「外周柵のうち何本に 2 木を払うか」の任意選択。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palisade_substitutions: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenDiscount {
    pub source_card: String,
    pub good: Good,
    pub amount: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstitutionAllocation {
    /// どの置換ルールを使うかをカード ID（＋効果インデックス）で一意に同定する。
    /// 複数ルール同居時（例: A016 + D088）の曖昧さを防ぐ。
    pub source_card: String,
    #[serde(default, skip_serializing_if = "u8_is_zero")]
    pub rule_index: u8,
    /// 置き換える元のコスト資源（例: Wood / Clay / Reed / Stone / Food）。
    pub from_good: Good,
    /// 元コストから差し引く数量（ratio.from の倍数、ただし allow_partial_from 時は端数許容）。
    pub from_amount: u32,
    /// 代わりに支払う資源（例: Grain / Clay / Food / Wood）。
    pub to_good: Good,
    /// 実際に支払う代替資源の数量（validator が ratio との整合を厳密検査）。
    pub to_amount: u32,
}
```

#### (b) 計画の検証規則（`resolve_payment_plan` の fail-closed 契約）

1. **ルール実在検証**：各 `SubstitutionAllocation.source_card` は、行動プレイヤーの `played_cards` に存在し（または `ctx.local_modifiers` に含まれ）、指定の `rule_index` の `CostTarget` が `ctx` に一致していなければならない。存在しない・スコープ外の指定は即 `Err`。
2. **比率・数量検証**：
   - `from_amount > 0`、`to_amount > 0`、`from_good` ∈ `rule.from_goods`、`to_good` ∈ `rule.to_goods`。
   - 1:1 ルールなら `from_amount == to_amount`。
   - 比率ルール（`ratio: {from: F, to: T}`）なら、既定では `from_amount % F == 0 && to_amount == (from_amount / F) * T`。`allow_partial_from == true`（`E060` で 1 食料を 1 建築資材で払う場合、U-4）では `to_amount == ceil(from_amount / F) * T`。
3. **上限検証（同一ルール内の合算）**：
   - 同じ `(source_card, rule_index)` に属する全エントリを集計し：
     - `max_total`（例：`D088` は 2）：`sum(from_amount) <= max_total`
     - `max_per_from_good`（例：`D095` は 1）：各 `from_good` ごとに `sum(from_amount) <= max_per_from_good`
     - `once_per_build`（例：`C056`）：適用回数 `<= 1`（厩 2 棟同時建設でも 1 棟分まで）
4. **元コスト超過の禁止**：全置換エントリを `from_good` ごとに合算し、`sum(from_amount) <= post_discount_cost[from_good]` を強制する（コスト 0 の資源を置換して別資源を捨てる不正入力を拒否）。
5. **混合支払いと元資源温存の許可**：`post_discount_cost[from_good] - sum(from_amount)` だけを元資源から引き、`to_good` の合計を代替資源から引く。**元資源が十分に残っていても、プレイヤーが明示的に置換を選べば合法として受理する**（`D088` の「木 2・小麦 2 所持で、木 1 + 小麦 1 を払って木 1 を温存する」ケースを完全サポート）。
6. **重複消費の防止**：`final_payment` の全品目を単一の `Supply` コピーから原子的に差し引き、いずれかが不足していれば `Err` で状態を変更しない。

#### (c) `Detail`・`PendingResolution` への組み込みと後方互換

既存の `Detail` 列挙型（`src/engine.rs:110-204`）の JSON 互換と既存テストを壊さないため、次の 2 案を比較したうえで **案 A（既存構造体変種への `#[serde(default)]` 任意フィールド追加）** を推奨する。

| 案 | 内容 | 長所 | 短所 |
|---|---|---|---|
| **A. 対象 `Detail` 変種に `#[serde(default, skip_serializing_if = "Option::is_none")] pub payment: Option<PaymentPlan>` を追加（推奨）** | `PlayOccupation`, `PlayMinor`, `PlayMinorChoice`, `GrowWithMinor`, `Build`, `Fence`, `FenceDetailed`, `Buy`, `BuyDetailed`, `BuyWithMode`, `Renovate`, `RenovateDetailed` および `PendingResolution` の建設／改築系に `payment: Option<PaymentPlan>` を追加 | (1) 変種数が爆発しない（`BuyWithModeAndPayment` 等の組み合わせ爆発を回避）<br>(2) `None` 省略により既存 JSON ログ・リプレイ・セーブとバイト一致<br>(3) すべての支払い経路が同一の `Option<PaymentPlan>` 契約で揃う | Rust コード内の構造体パターンマッチ箇所に `..` または `payment` の追記が必要（コンパイラが網羅検出するため安全） |
| B. 新規 `Detail::*WithPayment` 変種の追加 | 既存変種を据置き、支払い系ごとに新変種を追加 | 既存パターンマッチに触れない | `FenceDetailedWithPayment`・`BuyWithModeWithPayment`・`RenovateDetailedWithPayment` 等で変種が倍増し、保守と UI 分岐が破綻する |

**`payment: None` と `payment: Some(plan)` の意味論の分離（重要）**：
- `payment: Some(plan)`：**明示計画モード**。`plan` をそのまま `resolve_payment_plan` で検証・実行し、**自動フォールバックを一切行わない**。たとえば `D088` 所持で `payment: Some(PaymentPlan::default())`（置換 0 指定）を送り、元資源が足りなければ `Err` とする（プレイヤーが「置換しない」と明示した意思を尊重する）。
- `payment: None`：**後方互換／非置換モード**。
  - アクティブな置換ルールが 0 件なら通常支払い。
  - アクティブな置換ルールが 1 件以上あり、元資源だけで払える場合は置換なし（通常支払い）で実行。
  - アクティブな置換ルールがあり、元資源が不足している場合：
    - 既存回帰テスト互換が必要なカード（`A016`, `D117`）の旧 API 呼び出しに対しては、暫定的に決定論的フォールバックを許容するか、あるいは新設カード（`D088`, `D095`, `E060`, `C056`, `D082`）では **fail-closed（`payment: Some(...)` を要求）** とするかを §9 U-7 で判断する。少なくとも **AI ポリシー・UI・新規テストは常に `payment: Some(plan)` を明示生成する**契約とする。

#### (d) 合法手列挙・`DetailHints`・UI・探索との接続

- **合法手判定（`legal_spaces` / `can_build` / `can_fence` / `can_renovate` / `affordable`）**：
  - 「ある支払計画 `plan` が存在して `resolve_payment_plan(..., plan).is_ok()` となるか（存在量化 `∃ plan`）」を返す専用ヘルパー `can_afford_any_plan(player, ctx, base) -> bool` を提供する。
  - 単一資源の上限計算（`fence_material_budget` 等）を廃止または `can_afford_any_plan` へ集約することで、複合置換（`D088` で部屋建設時に木 3 + 葦 1 + 小麦 2 で建てる等）でも `legal_spaces` と `execute_work` が 100% 一致する。
- **`DetailHints`（`src/engine.rs:215-223`）**：
  - 既存の `minors` / `improvements` / `occupations` フィルタは `can_afford_any_plan` を使うため、置換込みで買えるカードが自動でヒントに現れる。
  - さらに UI が支払計画エディタを描画できるよう、`DetailHints` に `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub available_cost_rules: Vec<CostRuleHint>`（有効な置換・任意割引ルールの要約）を追加する案を P2 として位置づける。
- **AI 候補生成（`src/policy.rs`）**：
  - 置換ルールが無いときは `payment: None`（計算量増 0）。
  - 置換ルールが有効なときだけ、有限集合である合法 `PaymentPlan` の候補（例：`D088` なら置換 0〜2 の組合せ、`A016` なら粘土 0〜min(cost, clay)）を列挙またはヒューリスティック選出する（探索評価の詳細は本書対象外）。

---

### 6.4 D-4 スペース／アクション限定割引・置換の配線（P1）

| カード | 発動の場（`CostContext`） | 必要なエンジン配線 |
|---|---|---|
| **`D082` 狩りの記念品（進歩側）** | `space == Some(Space::HouseRedevelopment)` かつ `action ∈ {MinorImprovement, MajorImprovement}` | `HouseRedevelopment` の後段進歩建設（大進歩購入および改築併用小進歩プレイ）で `CostContext.space = Some(Space::HouseRedevelopment)` を渡す |
| **`D082` 狩りの記念品（柵側）** | `space == Some(Space::FarmRedevelopment)` かつ `action == FenceBuilding` | `FarmRedevelopment` の後段柵建設で `CostContext.space = Some(Space::FarmRedevelopment)` を渡し、木−3 割引を Stage 3 で適用 |
| **`E130` やり手** | `space == Some(Space::FamilyGrowthWithRoom)` かつ追加進歩（`MinorImprovement` / `MajorImprovement`） | `FamilyGrowthWithRoom` の後段で任意資材 1 軽減の `local_modifier` を付与（大進歩も選べる点は `GrowWithMinor` 拡張と接続） |
| **`D095` 現場監督** | `on_play` による大進歩建設（`trigger_local_only: true`） | `PendingKind::BuildMajorImprovement`（または `PlayOccupation` 付随詳細）の解決時に、D095 専用の `local_modifiers`（4種各1→食料1）を `CostContext` へ注入。通常の `MajorImprovement` スペースには一切漏れない |
| **`D096` 家具調達人** | `after_room_construction` による 1 枚限定の進歩木 −1 | 部屋建設イベント後に発行される進歩アクション／一時トークンに `local_modifier`（`wood -1`, `segment_cap: 1`）を添付（持続期限は §9 U-8） |
| **`C027` 建築設計図** | `action == MajorImprovement` かつ `target_improvement ∈ {Joinery, Pottery, Basketry}` | `buy_improvement` が `CostContext.target_improvement = Some(item)` を渡すだけで、全域石割引と分離して適用可能 |
| **`E109` 編みひも作り** | `space == Some(Space::MeetingPlace)` かつ `target_improvement == Some(Basketry)` | `MeetingPlace` の `Buy` 経路が `CostContext.space = Some(Space::MeetingPlace)` を渡すことで、通常の大進歩マス購入には漏れず小進歩経路のみ 1葦+1石 上書きが効く（U-1 の確定後） |
| **`B128`（改築割引）** | 特定スペース使用後の改築 | `renovate_with_cost` へ `local_modifiers` を渡す形へ統一し、現行 `RenovateCost` enum の肥大化を防ぐ |

### 6.5 既存 `Player` 状態・`CardEffect`・V08/V04 他要素との境界

- **既存 `Player` フィールドとの共存**：`improvement_wood_discount`、`stone_cost_discount`、`free_fence_wood`、`wooden_room_cost`、`room_material_cost`、`renovation_reed_discount`、`first_renovation_stone`、`major_stone_discount_by_rooms` は既存セーブ・既存テストとの互換のため即削除せず、共通パイプライン `src/cost.rs` の入力アダプタがこれらを `CostModifier` へ変換して読み込む形にする（段階移行）。
- **V04 の多段交換（`D113`, `E106`）との共通点**：`D113`（食料商人）・`E106`（急ぎの売り手）はコスト支払いではなく「交換アクション」だが、プレイヤーが資源種別と個数配分を選んで `Action` / `PendingResolution` に載せ、同一計画を合法性検査と実行で共有する設計原則は `PaymentPlan` と完全に同型である（B2 共通基盤）。
- **V08 の OR プレイコスト（`play.cost_expr`）との接続**：将来 V08 でカード自体のコストに `one_of`（例：`A004` の 2食料 OR 1小麦）が入る場合、`PaymentPlan` に `cost_branch: Vec<usize>` を 1 欄足すだけで Stage 1（基礎コスト確定）→ Stage 2〜4（割引・置換）へシームレスに接続できる。

---

## 7. 実装状況の実測詳細（証拠）

- **`CostSubstitutionScope` / `CostSubstitutionRule`**（`src/model.rs:101-121`）：`FenceBuilding` / `ImprovementCost` / `OccupationCost` の 3 変種と、1:1 単一資源ペア＋`max_per_action: Option<u32>` のみが定義済み。`RoomBuilding` / `StableBuilding` / `Renovation` は未定義。
- **`Player::cost_substitutions` と貪欲解決器**（`src/model.rs:475, 615-680`）：`resolve_cost_with_substitutions` は `material_from` の不足分だけ `material_to` で埋める自動フォールバック実装。プレイヤー選択を受け取る引数は無い。
- **`A016` / `D117` の現行本番定義**：
  - `A016`（`src/cards/band_a.rs:53-74`）：`PassiveRule::SubstituteCost { scope: FenceBuilding, material_from: Wood, material_to: Clay, max_per_action: None }`。消費側は `src/engine/fencing.rs:342-345` の `pay_with_substitutions`。
  - `D117`（`src/cards/band_d.rs`）：`PassiveRule::SubstituteCost { scope: ImprovementCost, material_from: Wood, material_to: Food, max_per_action: Some(2) }`。消費側は `src/cards/mod.rs:3288-3299` の `payable_costs` と `src/engine.rs:3966` の `payable_major_cost`。
- **`B030` 棒杭柵の自動最大化**（`src/engine/fencing.rs:325-339`）：外周柵 1 本ごとに木材が足りる限り自動で追加 1 木を支払い `perimeter_fence_wood_substitutions` を増やす実装になっており、「今回は 2 木払わず通常 1 木で済ませる」選択ができない。
- **`RenovateCost::DiscountOneBuildingResource` の自動選択**（`src/engine/construction.rs:84-109`）：主資材（粘土／石）を 1 減らして払えるなら常に主資材を減らし、払えないときだけ葦を 1 減らす実装であり、プレイヤーが「葦を 1 減らして主資材は通常通り払う」選択ができない。
- **部屋・厩・改築の置換未配線**：`build_room`（`src/engine/construction.rs:341-342`）、`build_stable_with_wood`（同 `362`）、`renovate_with_cost`（同 `398-401`）はいずれも `p.supply.pay(...)` を直接呼んでおり、`cost_substitutions` を参照していない。
- **重点 6 枚の未実装確認**：`C056`・`D082`・`D088`・`D095`・`E060`・`E109` はいずれも `src/cards/*.rs` の本番コードに 0 件。

---

## 8. テスト設計・検証契約

後続の実装 PR で必須とする回帰テスト群を定義する。

1. **同一計画検証（合法性＝支払い一致）**：
   - `D088`（石臼職人）：木 4・小麦 2 所持で柵 4 本を建てる際、(a) 木 4 + 小麦 0、(b) 木 3 + 小麦 1、(c) 木 2 + 小麦 2 の 3 通りの `PaymentPlan` がすべて合法受理され、残高が計画どおり減ること。(d) 木 1 + 小麦 3（上限 2 超過）は拒否され状態不変であること。
   - `D088` の 4 行動横断：部屋建設（例：木 4 + 葦 1 + 小麦 2 で木 5 + 葦 2 の部屋を建てる）、厩建設（小麦 2 で 2 木の厩を建てる）、改築（石 1 + 葦 0 + 小麦 2 で 2 室石改築）のすべてで混合支払いが通ること。
   - `A016`（踏み粘土）・`D117`（木材の専門家）：元資源が十分ある状態でも、`PaymentPlan` で代替資源（粘土・食料）を先に消費して元資源を温存できること。
2. **種別ごと上限・比率・建設 1 回限定**：
   - `D095`（現場監督）：プレイ時大進歩建設で木・粘土・葦・石を各 1 まで食料 1 で置換でき、同一種を 2 個以上置換する計画は拒否されること。通常の `MajorImprovement` スペースでの購入には `D095` の置換が適用されないこと。
   - `E060`（軍手）：職業コスト 2 食料を任意建築資材 1（木／粘土／葦／石のいずれか）で置換できること。1 食料時の扱い（U-4 確定後）の境界テスト。
   - `C056`（給餌柵）：1 回の `FarmExpansion` で厩を 2 棟同時建設するとき、粘土代替は最大 1 棟分まで許可され、2 棟目の粘土代替は拒否されること。
3. **スペース／アクション限定割引・上書きと合成順序**：
   - `D082`（狩りの記念品）：`HouseRedevelopment` の後段進歩では置換が効き、通常の `MajorImprovement` スペースでは効かないこと。`FarmRedevelopment` の後段柵では木 −3 が効き、通常の `Fencing` スペースでは効かないこと。
   - `C027`（建築設計図）：Joinery / Pottery / Basketry には石 −1 が効き、Well / Stone Oven には漏れないこと。
   - `C128`（木の家増築士）・`D121`（左官）：ラウンド境界（R5→R6、R7→R8）で基礎コストが切り替わり、他の基本コスト置換とは重畳しないが通常割引とは重畳すること。
4. **保存・ロード・リプレイ・ハッシュ互換**：
   - `PaymentPlan` を含む対局ログを `save_json` → `load_json` → `Game::replay` したとき、`state_hash` と全プレイヤーの `supply` が一致すること。
   - `PaymentPlan` を使わない既存対局（`payment: None`）の `LOG_VERSION=5` `state_hash` および既存 JSON フィクスチャがバイト一致を維持すること。

---

## 9. 未確定事項（人間判断が必要）

以下は本書で確定しない。実装に着手する前に判断または一次出典確認を行うこと。

| ID | 論点 | 選択肢 | 根拠の強さ | 影響 |
|---|---|---|---|---|
| **U-1** | `E109`（編みひも作り）の `1葦+1石` の意味（`improvement-action-remapping.md` U3 と連動） | (a) 印刷価格（2葦+2石）を置換し、その後に通常割引（`C027` 等）を適用 (b) 割引を受けない固定価格 (c) 印刷価格からの差引（葦−1・石−1） | 仕様 JSON は未定義と明記。テスト契約は 3 解釈を区別できない | `C027` や `A143` と併用したときの Basketry 支払額が変わる |
| **U-2** | 複数の基本コスト置換（`B013` + `C128`、`B126` + `D121` 等）が同時に有効な場合の選択 | (a) `PaymentPlan.base_override_card` でプレイヤーが明示選択（`None` 時は最もコストが低い置換または非適用） (b) 常に最小コストを自動選択 | `C128` は `docs/rule-decisions.md` 参照で「他置換とは併用不可・割引とは併用可」と記録。2 置換の資源構成が異なる場合（例：木2+葦2 vs 木3+葦1）は一意な「最小」が決まらない | `base_override_card` を必須にするか省略可能にするかが決まる |
| **U-3** | `C056`（給餌柵）の厩代替コストの元木数 | (a) 通常 2 木の厩 1 棟を粘土 1 で代替（`ratio: 2 -> 1`） (b) 1 木ぶんを粘土 1 で代替（残り 1 木は必要、`ratio: 1 -> 1`） | 仕様 `notes` は「1 clay instead of 1 wood」と書く一方、通常厩は 2 木。BGA 原文・テスト契約 `C056-clay-build` の一次再確認が必要 | `C056` の `ratio` 定義とテスト期待値 |
| **U-4** | `E060`（軍手）で職業コストが食料 1 のときの置換可否 | (a) `allow_partial_from: true`（食料 1 も建築資材 1 で払える：「食料 2 までを資材 1 で代用」） (b) `allow_partial_from: false`（食料 2 ちょうどでないと使えない） | 仕様 `notes` は「up to 2 food with 1 building material」で (a) を強く示唆するが、公式／BGA 一次確認が未完 | 1 食料授業（`Lessons` 2枚目以降）で `E060` が使えるかが決まる |
| **U-5** | `D074`（王家の木材：支払木材 2 につき 1 割引）と定額木割引（`A075` 等）・コスト置換の適用順序 | (a) 定額割引後の木材数に対して `floor(wood / 2)` を割引、その後にコスト置換 (b) 印刷木材数に対して `floor(wood / 2)` を割引 (c) コスト置換後の実支払木材数に対して割引 | 仕様 JSON は `per: 2` のみで順序未記載。一次裁定未確認 | Stage 3 内の定額割引・比率割引の順序と、Stage 4 置換との前後関係 |
| **U-6** | 盤面スペース限定（`D082`, `E130`）がカード付与アクションに適用されるか | (a) 盤面の該当アクションスペース使用時のみ（`CostContext.space == Some(...)`） (b) カードが付与した同種アクションにも適用 | `D082` は「改築（House Redevelopment）」「農場再開発（Farm Redevelopment）」、`E130` は「子供がほしい」を明記しており (a) が自然だが、一次確認未完 | `CostContext.space` のマッチング規則 |
| **U-7** | `payment: None` で元資源不足かつ置換ルール有効時の後方互換ポリシー | (a) 既存 `A016`/`D117` のみ一時的に自動フォールバックを維持し、新規 V04 カードは fail-closed（`Some(plan)` 必須） (b) 全カードで `payment: None` を置換なしに統一し、既存テストを `Some(plan)` へ同時更新 | 実装ゲート（`docs/bga-card-effect-vocabulary.md:531`）は自動選択代用を禁止。一方、既存 `A016`/`D117` テストとの移行コスト差がある | 移行 PR の変更範囲と破壊的変更の有無 |
| **U-8** | `D096`（家具調達人）の「部屋を建てるたび、進歩 1 つを木 1 安く出せる」の有効期限 | (a) その部屋建設アクションと同一手番／即時付与の進歩のみ (b) 同ラウンド中またはゲーム終了まで持ち越し可能な 1 回消費トークン | 仕様 `notes` だけでは持ち越し可否が一意に読めない。一次確認が必要 | `Player` に消費待ち割引トークン状態を持つか、`local_modifiers` のみで足りるかが決まる |
| **U-9** | `D121`（左官）と「レンガの柱（Brick Pillar）」の非併用対象 ID の特定 | リポジトリ内の該当カード ID を特定し `non_stacking_with` に記録する | `D121.json` の `unresolved_fields` が名称のみ記載し ID 未特定 | `non_stacking_with` の具体的なカード ID 登録 |

---

## 10. 優先度別次アクション（後続 PR の提案）

### P0 — 共通基盤（V04 コスト・支払計画エンジン）

1. **人間判断の回収**：§9 の U-1〜U-7 を確認し、`docs/rule-decisions.md` に記録する（特に U-2・U-7 は共通基盤 API の型に直結するため先行）。
2. **`src/cost.rs` と `PaymentPlan` 型の導入**：`CostActionKind`・`CostContext`・`CostModifier`・`PaymentPlan`・`resolve_payment_plan`・`can_afford_any_plan` を新設し、既存の部屋・厩・柵・改築・小進歩・大進歩・職業の 6 経路を単一パイプラインへ接続する。
3. **`Detail` / `PendingResolution` への `payment: Option<PaymentPlan>` 追加**：既存 serde 互換（`skip_serializing_if = "Option::is_none"`）を保ちつつ、全支払いアクションで明示支払計画を受理・保存・リプレイ可能にする。
4. **`A016`・`D117`・`B030`・`E087` の選択権対応（#711）**：自動フォールバック／自動最大化を `PaymentPlan` ベースへ移行し、混合支払い・元資源温存の回帰テストを追加する。

### P1 — 単独ブロッカーおよび代表 V04 カードの解放

1. **コスト置換バッチ**：`D088`（石臼職人）・`D095`（現場監督）・`A028`（森の学校）を共通基盤上で実装し、仕様 JSON を正規形（D-1）へ同期する。
2. **スコープ限定割引・固定コスト置換バッチ**：`C027`（建築設計図）・`C122`（レンガ貼り）・`C128`（木の家増築士）・`D121`（左官、U-9 確定後）・`D154`（煙突掃除人）を実装する。
3. **スペース限定・比率・複合バッチ**（他カテゴリ解消と連動）：`C056`（V02 併用、U-3 確定後）、`D082`（V08 併用）、`E060`（V01 併用、U-4 確定後）、`D074`（U-5 確定後）、`D096`（U-8 確定後）、`E109`（`improvement-action-remapping` および U-1 確定後）、`E130`。

### P2 — UI / `DetailHints` / スキーマ検証の強化

1. `DetailHints` に `available_cost_rules` を追加し、`web/index.html` の作業エディタでプレイヤーが支払計画（代替資源の個数配分）を操作できるようにする。
2. `docs/bga-card-effect-vocabulary.md` の V04 節へ `CostTarget`・`mode: reduce | replace_base`・`substitute_cost` 正規パラメータを反映し、`scripts/validate_bga_card_specs.py` に非推奨 `scope` 文字列の検出ルールを追加する。

### 10.4 検証ゲート記録

本ドキュメント作成後、以下の軽量 Python 検証ゲートを実行し、すべて終了コード 0 を確認したうえで PR を作成する（フル Rust テスト・Clippy・Pipeline Gates は GitHub Actions CI に委譲）。
- `python3 scripts/validate_bga_card_specs.py`
- `python3 scripts/card_verification_blockers.py`
- `python3 scripts/validate_card_catalog.py --report /tmp/card_catalog_report_d1.md`
