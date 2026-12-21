# 実装×台帳 一対一差分レポート（Issue #115 / M10-DATA）

再生成:

```sh
python3 scripts/card_impl_diff.py \
  --json docs/card-implementation-diff.json \
  --markdown docs/card-implementation-diff.md
```

**自動突合レポート。片側が正しいと断定せず、`verified` へ昇格させない。**

公式原文・カード画像・カード全文は収録しない。台帳の `preliminary`（自動一次分類）と`unverified`（公式照合未了）は本レポートでは変更しない。差分は監査の入力であり、コードと台帳のどちらかを正しいと確定するものではない。

## 1. 数え方（構造検証と照合は別）

| 項目 | 値 |
|---|---:|
| 台帳の行数 | 840 |
| 一次台帳の行数 | 840 |
| `src/cards/*.rs` が定義するカードID | 540 |
| 同・定義の総数（人数別バリアントを含む） | 542 |
| 既定レジストリに登録されたID | 528 |
| 一次台帳が「実装済み」と主張するID | 52 |
| 差分が1件以上あるカード | 509 |
| うち**重い差分**（下記3節） | 13 |
| 情報提供の差分だけのカード | 495 |
| パーサ限界だけのカード（効果を判定していない） | 1 |

定義数はコードにある `CardDefinition` を数える。**配布可能でも公式照合済みでもない。**
JSONの `implemented` は対局向けの既定レジストリへの接続を示す。
`build_default_registry()` から到達できない定義は `not-in-default-registry` として別に数える。

## 2. 台帳とコードの整合性

- コードにあり台帳に無いID: 0 件
- 一次台帳が実装済みと主張してコードに無いID: 0 件
- コードにあるが一次台帳が未実装と主張するID: 488 件
- `build_default_registry()` に未接続のID: A036, B149, C016, C035, C117, C132, D009, D036, E016, E033, E036, E096
- うち旧A/B固定回帰用のみ: B149

全登録数は人数条件を適用した実対局の配布枚数とは異なる。公式照合の状態で配布セットを分けない。

Issue #115 が名指しした高リスクカードの在処:

| ID | 状態 |
|---|---|
| A005 | コードに定義あり |
| D159 | 台帳のみ（コードに定義なし） |

一次台帳の `implementation_reference` は 34 件のまま更新されていないため、
実際に定義があるカードが「未実装」と表示される。**台帳側の追従は本PRの範囲外**であり、
本レポートは推測で `implementation_reference` を書き換えない。

## 3. 差分の内訳（重い差分と情報提供を分離）

仕様JSONのトリガー語彙（`on_use_grain_utilization` など）は `src/cards` の効果語彙より細かく、
1対1に対応しない。家族レベルの相違は**監査の材料**であって実装誤りの証明ではないため、
次の3種類に分けて数える。

- **重い差分**: 実装または台帳の不整合を具体的に示すもの
- **情報提供**: 語彙の粗さに由来する可能性があるもの（`preliminary-says-unimplemented` など）
- **パーサ限界**: 本スクリプトが式を読めず、効果について何も主張しないもの

| 差分 | 種別 | 件数 |
|---|---|---:|
| `cost-differs-from-spec` | **重い** | 8 |
| `cost-modelled-as-requirement` | 情報提供 | 2 |
| `effect-hook-differs-from-spec` | 情報提供 | 192 |
| `effect-hook-not-modelled-in-parser` | パーサ限界 | 1 |
| `effect-hook-unresolved-in-code` | **重い** | 2 |
| `effect-wired-outside-definition` | 情報提供 | 1 |
| `kind-differs-from-audit-ledger` | **重い** | 1 |
| `kind-differs-from-preliminary-ledger` | **重い** | 1 |
| `kind-differs-from-spec` | **重い** | 1 |
| `not-in-default-registry` | 情報提供 | 12 |
| `player-count-variants` | 情報提供 | 1 |
| `points-differ-from-spec` | **重い** | 4 |
| `preliminary-says-unimplemented` | 情報提供 | 488 |
| `spec-cost-not-comparable` | 情報提供 | 10 |
| `spec-points-pending-official-source` | 情報提供 | 1 |

### 3.1 重い差分の全件

| ID | 日本語名 | 差分 | コード側の根拠 |
|---|---|---|---|
| A037 | 大枠のこぎり | `effect-hook-unresolved-in-code` | presets.rs / pool=verified_round_and_harvest_cards |
| B048 | 森の石 | `points-differ-from-spec` | counter_cards.rs / pool=verified_band_b_counter_cards |
| B055 | 整備保証 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_b_counter_cards |
| C075 | 薪 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_c_counter_cards |
| C117 | 補助作業員 | `kind-differs-from-audit-ledger`, `kind-differs-from-preliminary-ledger`, `kind-differs-from-spec` | mod.rs / 未登録=new_mechanism_card_definitions |
| C120 | 農作業従事者 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_c_counter_cards |
| D020 | 折り返し鋤 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_d_counter_cards |
| E021 | 羊皮の絨毯 | `cost-differs-from-spec` | band_e.rs / pool=verified_band_e_cards |
| E031 | 室内装飾品 | `cost-differs-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E038 | 釣竿集め | `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E052 | 小部屋 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E056 | ローマ土器 | `cost-differs-from-spec`, `points-differ-from-spec` | counter_cards.rs / pool=verified_band_e_counter_cards |
| E072 | アーティチョーク畑 | `effect-hook-unresolved-in-code` | band_e.rs / pool=verified_band_e_cards |

各項目は `src/cards` を直接読んで確認した上で掲載している。
**修正はカード効果エンジン側（`src/`）の範囲なので本PRでは行わない。**
記録のみ行い、後続Issueの入力とする。

## 4. カード別の一対一差分（全件）

費用は `資源+数量` の連結。`未記録` は仕様JSONまたは台帳に値が無い、
`未解析` はコードから機械的に読めなかったことを示す。
`effects_state` の `empty` はコードが `vec![]` を積んでいる、`unresolved` は
本スクリプトが式を読めていないことを示す。

| ID | 日本語名 | 英語名 | 種別(コード/台帳/仕様) | 費用(コード/仕様) | 点数(コード/仕様) | hook(コード/仕様) | 人数(コード/仕様) | 効果の解析状態 | 定義元 | 差分 |
|---|---|---|---|---|---|---|---|---|---|---|
| A001 | 雨除け | Shelter | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| A002 | 移動耕作 | Shifting Cultivation | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A004 | 幅木 | Baseboards | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| A005 | 粘土積み場 | Clay Embankment | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | — |
| A006 | 納屋 | Storage Barn | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A007 | 園芸用ナイフ | Gardener's Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A008 | 食材かご | Food Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A009 | 子供の動物市場 | Young Animal Market | minor_improvement/minor_improvement/minor_improvement | 0/sheep1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `cost-modelled-as-requirement` |
| A010 | 板張りの小屋 | Wooden Shed | minor_improvement/minor_improvement/minor_improvement | reed1 wood2/reed1 wood2 | 0/0 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A011 | ぬかるんだ畑 | Mud Patch | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A012 | 水飲み場 | Drinking Trough | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| A013 | 改築事業所 | Renovation Company | minor_improvement/minor_improvement/minor_improvement | wood4/wood4 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A014 | 大工の金槌 | Carpenter's Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A015 | 大工の手斧 | Carpenter's Axe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A016 | 踏み粘土 | Rammed Clay | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A017 | 開墾鋤 | Reclamation Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_animal_accommodation | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A018 | 車輪鋤 | Wheel Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A019 | 手押し鋤 | Handplow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A020 | 畝立て鋤 | Double-Turn Plow | minor_improvement/minor_improvement/minor_improvement | grain1/未記録 | 0/0 | on_play, other, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| A021 | 家族向け住宅 | Family Friendly Home | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A023 | 採石事業所 | Stone Company | minor_improvement/minor_improvement/minor_improvement | clay2 reed1/clay2 reed1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A024 | 脱穀板 | Threshing Board | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A025 | 乳母車 | Bassinet | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A026 | 寝室 | Sleeping Corner | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A027 | 窯置き場 | Oven Site | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A028 | 森の学校 | Forest School | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A030 | パン焼き天板 | Baking Sheet | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_bake_bread, prerequisite/after_bake_bread | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A031 | 担保 | Debt Security | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A032 | かいば桶 | Manger | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A033 | 新しい土地 | Big Country | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A034 | 剪定ばさみ | Loppers | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/after_fence_build | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A036 | ファサード彫刻 | Facades Carving | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; 未登録=verified_exchange_cards | `preliminary-says-unimplemented`, `not-in-default-registry` |
| A037 | 大枠のこぎり | Bucksaw | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/after_renovation | 未記録/2, 3, 4 | empty | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented`, `effect-hook-unresolved-in-code` |
| A038 | 羊の毛布 | Wool Blankets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A040 | 陶工の中庭 | Potter's Yard | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 0/0 | on_play/after_farmyard_space_used, on_play | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A041 | キッチンスライサー | Vegetable Slicer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_upgrade_fireplace | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A042 | 森の湖畔荘 | Forest Lake Hut | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A043 | 堆肥 | Farmyard Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, round_start/after_stable_built | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A044 | 池の小屋 | Pond Hut | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A045 | 防火用貯水池 | Fire Protection Pond | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | after_renovation, prerequisite, round_start/after_renovation | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A046 | 蹄ナイフ | Claw Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A047 | 格子垣 | Trellises | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A049 | 営巣地 | Nest Site | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A050 | ミルクがめ | Milk Jug | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A051 | 流し網船 | Drift-Net Boat | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A052 | 手投げ斧 | Throwing Axe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A054 | 信用貸し | Credit | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite, round_end/on_play, round_end | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A055 | 物置 | Junk Room | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 0/0 | after_improvement/after_improvement | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A056 | かご | Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | after_worker_space.rs; pool=verified_after_worker_space_cards | `preliminary-says-unimplemented` |
| A057 | 搾乳施設 | Milking Parlor | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A062 | 樽詰ビール | Beer Keg | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A063 | オランダ式風車 | Dutch Windmill | minor_improvement/minor_improvement/minor_improvement | stone2 wood2/stone2 wood2 | 2/2 | after_harvest/after_bake_bread | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | `effect-hook-differs-from-spec` |
| A064 | 大麦製粉機 | Barley Mill | minor_improvement/minor_improvement/minor_improvement | wood1/未記録 | 1/1 | harvest_field_phase, on_play/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| A065 | ペレット種子 | Seed Pellets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_sow, prerequisite/before_sow | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A066 | 餌皿 | Feeding Dish | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A067 | 穀物スコップ | Corn Scoop | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A068 | アスパラガスの贈り物 | Asparagus Gift | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_fence_build | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A069 | 大温室 | Large Greenhouse | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A071 | 掘り返しシャベル | Clearing Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/未記録 | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A075 | 木挽水車 | Lumber Mill | minor_improvement/minor_improvement/minor_improvement | stone2/stone2 | 2/2 | passive, prerequisite/when_buying | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `effect-hook-differs-from-spec` |
| A076 | わら粘土 | Cob | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | work_phase_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A077 | 背負いかご | Hod | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| A078 | カヌー | Canoe | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A079 | 園芸用くわ | Garden Hoe | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow/after_sow | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A080 | 石ばさみ | Stone Tongs | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| A083 | 羊飼いの杖 | Shepherd's Crook | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A084 | 穀物飼料 | Silage | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A085 | 家政婦 | Homekeeper | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A086 | 調教師 | Animal Tamer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A087 | 修理屋 | Conservator | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| A088 | 生け垣管理人 | Hedge Keeper | occupation/occupation/occupation | 0/0 | 0/0 | passive/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `effect-hook-differs-from-spec` |
| A090 | 鋤職人 | Plow Driver | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| A091 | 焼畑農家 | Shifting Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A093 | ベッド造り | Bed Maker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_room_construction | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A095 | 釣り師 | Angler | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A096 | 受注生産職人 | Task Artisan | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, stone_accumulation_space_revealed | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A098 | 厩建築士 | Stable Architect | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A099 | 放牧人 | Fellow Grazer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A101 | 調理器具商 | Cookery Outfitter | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A103 | 港の商人 | Portmonger | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A104 | 木材収穫者 | Wood Harvester | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A105 | 猫車押し | Barrow Pusher | occupation/occupation/occupation | 0/0 | 0/0 | passive/after_field_gained | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A106 | 液肥散布人 | Slurry Spreader | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A107 | 待ち構え | Catcher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A108 | キノコ探し | Mushroom Collector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A109 | 小商人 | Small Trader | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement/after_improvement | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A110 | 仕立屋 | Roughcaster | occupation/occupation/occupation | 0/0 | 0/0 | after_clay_construction/after_renovation, after_room_construction | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | `effect-hook-differs-from-spec` |
| A111 | 壁装飾人 | Wall Builder | occupation/occupation/occupation | 0/0 | 0/0 | other, round_start/after_room_construction, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A112 | 大鎌使い | Scythe Worker | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A114 | 季節労働者 | Seasonal Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A115 | 森林官 | Chief Forester | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A116 | 木こり | Wood Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | — |
| A117 | 木材調達人 | Wood Carrier | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A118 | 樹木庭師 | Treegardener | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A119 | 薪集め | Firewood Collector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | — |
| A120 | レンガ大工 | Clay Hut Builder | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, on_play, round_start/after_renovation, on_play, round_start | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A121 | レンガの刻印打ち | Clay Puncher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | `preliminary-says-unimplemented` |
| A122 | 鍋パン作り | Pan Baker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | `preliminary-says-unimplemented` |
| A123 | 梁打ち | Frame Builder | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A124 | 石材研磨師 | Knapper | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space/before_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A125 | 聖職者 | Priest | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | — |
| A126 | 熟練職人 | Master Workman | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space/before_worker_space | 未記録/2, 3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A128 | 岸辺の建築士 | Riparian Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A132 | 居酒屋の店主 | Publican | occupation/occupation/occupation | 0/0 | 0/0 | other/before_sow | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A133 | ほら吹き | Braggart | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| A134 | 満載畜産家 | Full Farmer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A135 | 家畜官 | Animal Reeve | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A136 | 監督官 | Drudgery Reeve | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A137 | 川辺の羊飼い | Riverine Shepherd | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A138 | もり打ち | Harpooner | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A139 | 窪地のみはり | Hollow Warden | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A140 | ショベル運搬人 | Shovel Bearer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A141 | カブ農家 | Turnip Farmer | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_end/round_end | 3, 4/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A142 | 紐編み | Cordmaker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A143 | 石切り | Stonecutter | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/when_buying | 3, 4/3, 4 | resolved | presets.rs; pool=verified_multiplayer_passive_cards | `effect-hook-differs-from-spec` |
| A145 | 綱作り | Ropemaker | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest/after_harvest | 未記録/3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A146 | 倉庫管理係 | Storehouse Steward | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A147 | 家畜追い | Animal Dealer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/3, 4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A148 | 綿羊飼い | Woolgrower | occupation/occupation/occupation | 0/0 | 0/0 | other/harvest_feeding, passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A149 | 塗装美術家 | House Artist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A150 | 舞台の裏方 | Stagehand | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A151 | 吟遊楽人 | Minstrel | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite, round_start/round_start | 4/4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A152 | 夜学生 | Night-School Student | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_end/round_end | 4/4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| A153 | 豚持ち | Pig Owner | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_animal_acquisition | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A154 | 主計官 | Paymaster | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A155 | 奇術師 | Conjurer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | — |
| A156 | 買い付け人 | Buyer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A157 | ボヘミアン | Bohemian | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| A158 | 台所の芸術家 | Culinary Artist | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A160 | リュート奏者 | Lutenist | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A161 | 菜園の世話人 | Patch Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A163 | 熟練建築家 | Building Expert | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A164 | 柴刈り | Wood Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A165 | 猪飼い | Pig Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play, round_end | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A166 | 草干し | Haydryer | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, prerequisite/harvest_start | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A167 | 種畜買い付け人 | Breeder Buyer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| A168 | 動物訓練士 | Animal Teacher | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_a.rs; pool=verified_band_a_cards | `preliminary-says-unimplemented` |
| B001 | 裕福な生活 | Upscale Lifestyle | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B002 | 小牧場 | Mini Pasture | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B003 | 密造酒 | Moonshine | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B004 | 薪の山 | Wood Pile | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B005 | 経験の蓄積 | Store of Experience | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B006 | 採石場見学 | Excursion to the Quarry | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B007 | 賃金 | Wage | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B008 | 露店 | Market Stall | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B009 | むち | Beating Rod | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_onplay_simple_cards | `preliminary-says-unimplemented` |
| B010 | 移動住宅 | Caravan | minor_improvement/minor_improvement/minor_improvement | food3 wood3/food3 wood3 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | — |
| B011 | 畝 | Feedyard | minor_improvement/minor_improvement/minor_improvement | clay1 grain1/clay1 grain1 | 1/1 | other/on_play | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B012 | 家畜収容所 | Stockyard | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/stone1 wood1 | 1/1 | other/on_play | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B013 | 家具職人小屋 | Carpenter's Parlor | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/stone1 wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B016 | 解体ハンマー | Mining Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_renovation, on_play/after_renovation, on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| B017 | 森林鋤 | Forest Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B019 | 突き鋤 | Moldboard Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | — |
| B020 | 鎖状農具 | Chain Float | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B021 | 干し草小屋 | Hayloft Barn | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, on_play, other/after_wood_gain, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `effect-hook-differs-from-spec` |
| B030 | 棒杭柵 | Wood Palisades | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | end_scoring, passive/passive | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B031 | 製陶所の敷地 | Pottery Yard | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B033 | 暖炉 | Mantlepiece | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | -3/-3 | on_play, passive, prerequisite/on_play, passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B034 | 特別な餌 | Special Food | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive, prerequisite/after_animal_accommodation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B035 | 装蹄刀 | Hook Knife | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, prerequisite/after_animal_acquisition | （なし）/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B036 | ガラスビン | Bottles | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 4/4 | other/（なし） | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| B037 | 大農場の称号 | Grange | minor_improvement/minor_improvement/minor_improvement | 0/0 | 3/3 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B038 | 建設予定地 | Future Building Site | minor_improvement/minor_improvement/minor_improvement | 0/0 | 3/3 | passive/end_scoring, passive | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B039 | 機織り機 | Loom | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | end_scoring, harvest_field_phase, prerequisite/end_scoring, harvest_field_phase | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B040 | 醸造所の池 | Brewery Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | -1/-1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B041 | ハウベルグ | Hauberg | minor_improvement/minor_improvement/minor_improvement | food3/food3 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B043 | 料理店 | Chophouse | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | after_worker_space, on_play, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| B045 | イチゴ花壇 | Strawberry Patch | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 2/2 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `effect-hook-differs-from-spec` |
| B047 | ニシン鍋 | Herring Pot | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B048 | 森の石 | Forest Stone | minor_improvement/minor_improvement/minor_improvement | stone1/未記録 | 0/1 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `spec-cost-not-comparable`, `points-differ-from-spec` |
| B049 | 天秤 | Scales | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_placement, prerequisite/after_improvement, after_occupation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B050 | 撹乳器 | Butter Churn | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B051 | 採掘シャベル | Digging Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B052 | 成育農場 | Growing Farm | minor_improvement/minor_improvement/minor_improvement | clay2 reed1/clay2 reed1 | 2/2 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B053 | 彫刻学科 | Sculpture Course | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | other/round_end | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B054 | 肥料運搬車 | Tumbrel | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow, on_play/after_sow, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B055 | 整備保証 | Maintenance Premium | minor_improvement/minor_improvement/minor_improvement | stone1 wood1/0 | 0/0 | after_renovation, after_worker_space, on_play/after_renovation, after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_b_counter_cards | `preliminary-says-unimplemented`, `cost-differs-from-spec` |
| B056 | 小川 | Brook | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B057 | 食器洗い場 | Scullery | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B058 | 雑草掻き | Crack Weeder | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B059 | 食料箱 | Food Chest | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B060 | 仕込み水 | Brewing Water | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B061 | 三圃式農業 | Three-Field Rotation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B062 | フォーク型くわ | Pitchfork | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B063 | 味見 | Tasting | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | before_pay_occupation_cost/before_pay_occupation_cost | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented` |
| B064 | 水車の輪 | Mill Wheel | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_worker_bonus_cards | `preliminary-says-unimplemented` |
| B066 | 荷車 | Sack Cart | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B067 | 手押し台車 | Hand Truck | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | before_bake_bread/before_bake_bread | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B068 | マメ畑 | Beanfield | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B070 | 新規購入 | New Purchase | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | round_start/harvest_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B071 | 収穫小屋 | Harvest House | minor_improvement/minor_improvement/minor_improvement | clay1 reed1 wood1/clay1 reed1 wood1 | 2/2 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B073 | 贈り物かご | Gift Basket | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B075 | 木工作業場 | Wood Workshop | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | passive, prerequisite/before_play_improvement | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B077 | 粘土層の窪地 | Loam Pit | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_minor_worker_cards | — |
| B080 | 硬磁器 | Hard Porcelain | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B082 | 資産価値 | Value Assets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest/harvest_end | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B086 | トリュフ探し | Truffle Searcher | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B089 | 馬手 | Groom | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B090 | 組合の鋤手 | Cooperative Plower | occupation/occupation/occupation | 0/0 | 0/0 | other/on_use_farmland | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B091 | 鋤手助手 | Assistant Tiller | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B094 | 家畜警護 | Stock Protector | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, before_worker_space/after_worker_space, before_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B095 | レンガ積み職人 | Master Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B097 | 学者 | Scholar | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B098 | 有機農業者 | Organic Farmer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| B099 | 家庭教師 | Tutor | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_scoring_cards | — |
| B100 | 散らかし屋 | Clutterer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | mod.rs; pool=new_mechanism_card_definitions | `preliminary-says-unimplemented` |
| B102 | 女性顧問 | Consultant | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | `player-count-variants` |
| B103 | 畑の取引人 | Field Merchant | occupation/occupation/occupation | 0/0 | 0/0 | on_play/after_improvement_declined, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B104 | 夢羊病者 | Sheep Walker | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B105 | 箱造り | Case Builder | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B106 | 清廉潔白な人 | Moral Crusader | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B107 | 召使 | Manservant | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_simple_occupations | — |
| B109 | 紙すき | Paper Maker | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation/on_play_occupation | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B110 | 路面舗装工 | Pavior | occupation/occupation/occupation | 0/0 | 0/0 | round_start/setup_phase_end | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B111 | 純朴な人 | Rustic | occupation/occupation/occupation | 0/0 | 0/0 | build_room/build_room | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B112 | サイロ番 | Silokeeper | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/on_action_space_use | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B114 | 子なし | Childless | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| B115 | 板金工の親方 | Tinsmith Master | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive, sow | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B116 | 岸辺の林業者 | Shoreforester | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, reed_bed_cumulative_space_receives_reed | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B117 | 情報屋 | Informant | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/end_work_phase, on_play | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B118 | 小作人 | Small-scale Farmer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | — |
| B121 | 地質学者 | Geologist | occupation/occupation/occupation | 0/0 | 0/0 | （なし）/after_worker_space | 未記録/2, 3, 4 | unresolved | presets.rs; pool=verified_minor_worker_cards | `effect-hook-not-modelled-in-parser` |
| B122 | 鉱物学者 | Mineralogist | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B124 | 整地人 | Trimmer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B125 | 借地農夫 | Estate Worker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B126 | 大工 | Carpenter | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | — |
| B129 | 隣り合わせた人 | Seatmate | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B132 | 地主 | Estate Master | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B133 | 村の農婦 | Village Peasant | occupation/occupation/occupation | 0/0 | 0/0 | other/end_scoring | 未記録/3, 4 | resolved | band_b.rs; pool=verified_b_afterworker_simple_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B134 | 名家録の編纂者 | Housebook Master | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, prerequisite/after_renovation | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B135 | 栄養士 | Nutrition Expert | occupation/occupation/occupation | 0/0 | 0/0 | prerequisite, round_start/round_start | 3, 4/3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| B139 | 森林科学者 | Forest Scientist | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/round_end | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B142 | 八百屋 | Greengrocer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | — |
| B143 | 粘土守 | Clay Warden | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B144 | 坑夫 | Collier | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B145 | 柴結び | Brushwood Collector | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/after_event | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B147 | 緑衣の狩人 | Huntsman | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B148 | ペット仲買人 | Pet Broker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B149 | 屋外飼育人 | Open Air Farmer | occupation/occupation/occupation | 0/0 | 0/0 | passive/on_play | 未記録/4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-hook-differs-from-spec` |
| B151 | 小百姓 | Little Peasant | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive, prerequisite/on_play, passive | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B153 | 寮長 | Housemaster | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, prerequisite/end_scoring | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B154 | 羊持ち | Sheep Keeper | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/after_animal_acquisition | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B156 | 倉庫番 | Storehouse Keeper | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B158 | 森林地区管理 | District Manager | occupation/occupation/occupation | 0/0 | 0/0 | end_work_phase, prerequisite/end_work_phase | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B159 | 農家の大将 | Lieutenant General | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/other_player_action | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B160 | 飲み屋の亭主 | Pub Owner | occupation/occupation/occupation | 0/0 | 0/0 | end_work_phase, on_play, prerequisite/end_work_phase, on_play | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| B161 | 軟弱者 | Weakling | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/your_turn_in_work_phase | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B162 | 伐採人 | Forest Clearer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/store_from_cumulative_space | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B163 | 牧師 | Pastor | occupation/occupation/occupation | 0/0 | 0/0 | on_play/passive | 未記録/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B164 | 羊使い | Sheep Whisperer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B165 | 獲物調達人 | Game Provider | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/before_harvest | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B166 | 牛飼いの女 | Cattle Feeder | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 4/4 | resolved | band_b.rs; pool=verified_band_b_cards | `preliminary-says-unimplemented` |
| C001 | オーバーホール | Overhaul | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C002 | 厩 | Stable | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| C003 | 馬車旅行 | Carriage Trip | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C004 | 筆記板 | Writing Boards | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C005 | 改修 | Remodeling | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C006 | 石取り作業 | Stone Clearing | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C007 | 刈り鋏 | Blade Shears | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C008 | 植物性肥料 | Plant Fertilizer | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C009 | 自動水受け皿 | Automatic Water Trough | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C011 | 動物園 | Wildlife Reserve | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C012 | Cattle Farm | Cattle Farm | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C013 | 木製スライドハンマー | Wood Slide Hammer | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_passive_cards | `preliminary-says-unimplemented` |
| C014 | わら葺き屋根 | Straw-Thatched Roof | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | passive, prerequisite/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C016 | 畑の柵 | Field Fences | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | passive/on_play | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-hook-differs-from-spec` |
| C017 | 新しい畑 | Newly-Plowed Field | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C018 | 回転鋤 | Roll-Over Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C019 | 耕運鋤 | Swing Plow | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | — |
| C020 | もぐら鋤 | Mole Plow | minor_improvement/minor_improvement/minor_improvement | food1 wood3/food1 wood3 | 0/0 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C026 | 脱穀棒 | Flail | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C029 | ビアテーブル | Beer Table | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C030 | 木骨の屋敷 | Half-Timbered House | minor_improvement/minor_improvement/minor_improvement | clay1 reed1 stone2 wood1/clay1 reed1 stone2 wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C031 | 書斎 | Writing Chamber | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C033 | 緑化計画 | Greening Plan | minor_improvement/minor_improvement/minor_improvement | food3/food3 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C034 | ナピアグラス培養機 | Elephantgrass Plant | minor_improvement/minor_improvement/minor_improvement | clay2 stone1/clay2 stone1 | 0/0 | harvest_feeding, prerequisite/after_harvest | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C035 | ランタンの家 | Lantern House | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 7/7 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| C038 | キリスト教 | Christianity | minor_improvement/minor_improvement/minor_improvement | 0/0 | 2/2 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C039 | アトリエボート | Studio Boat | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C040 | ズタ袋 | Canvas Sack | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| C043 | 農舎 | Farm Building | minor_improvement/minor_improvement/minor_improvement | clay1 reed1/clay1 reed1 | 1/1 | other, round_start/major_improvement_built | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C044 | 鶏小屋 | Chicken Coop | minor_improvement/minor_improvement/minor_improvement | reed1/未記録 | 1/1 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| C045 | シチュー | Stew | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_worker_space, round_start/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C047 | 園芸用熊手 | Garden Claw | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C052 | 猟師の帽子 | Huntsman's Hat | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C055 | アトリエ | Studio | minor_improvement/minor_improvement/minor_improvement | clay1 reed1/clay1 reed1 | 1/1 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C056 | 給餌柵 | Feed Fence | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other, passive/after_stable_built, passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C058 | 木彫 | Woodcraft | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C059 | シュナップス蒸留所 | Schnapps Distillery | minor_improvement/minor_improvement/minor_improvement | stone2 vegetable1/stone2 vegetable1 | 2/2 | end_scoring, harvest_feeding/end_scoring, harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C061 | ビールジョッキ | Beer Stein | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 0/0 | after_bake_bread/after_bake_bread | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C063 | クラフトビール醸造所 | Craft Brewery | minor_improvement/minor_improvement/minor_improvement | clay1 wood2/clay1 wood2 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C064 | 穀物蒸留酒製造所 | Corn Schnapps Distillery | minor_improvement/minor_improvement/minor_improvement | clay2 wood1/clay2 wood1 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_cards | `preliminary-says-unimplemented` |
| C066 | 永遠のライ麦畑 | Eternal Rye Cultivation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest, prerequisite/after_harvest | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C067 | ミネラルフィーダー | Mineral Feeder | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C068 | 書棚 | Bookcase | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | after_occupation, prerequisite/after_occupation | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C069 | 区画整理 | Land Consolidation | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C073 | 海藻肥料 | Seaweed Fertilizer | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | after_sow/after_sow | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C074 | 私有林 | Private Forest | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, prerequisite, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C075 | 薪 | Firewood | minor_improvement/minor_improvement/minor_improvement | 0/food2 | 0/0 | other, round_start/未記録 | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `preliminary-says-unimplemented`, `cost-differs-from-spec` |
| C076 | 木材荷車 | Wood Cart | minor_improvement/minor_improvement/minor_improvement | wood3/wood3 | 0/0 | after_worker_space, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C077 | 粘土補給 | Clay Supply | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C078 | ヒキガエル | Reed-Hatted Toad | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C079 | 石車 | Stone Cart | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C082 | よろず屋 | Hardware Store | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C083 | 若牛 | Early Cattle | minor_improvement/minor_improvement/minor_improvement | 0/0 | -3/-3 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C084 | ライ麦飼料 | Perennial Rye | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C086 | 家畜の餌係 | Livestock Feeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C088 | 見習い大工 | Carpenter's Apprentice | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C095 | カゴ編み | Basket Weaver | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C098 | サイコロ彫り | Cube Cutter | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C103 | 青果商 | Green Grocer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented` |
| C105 | かご運び | Basket Carrier | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start/harvest_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C106 | じゃがいも収穫者 | Potato Harvester | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, on_play/harvest_field_phase, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C108 | 居候 | Layabout | occupation/occupation/occupation | 0/0 | 0/0 | other/on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C109 | シュナップス蒸留者 | Schnapps Distiller | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C111 | 小動物飼育員 | Small Animal Breeder | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C113 | 冬場の管理人 | Winter Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest, on_play/after_harvest, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C115 | 種まき人 | Sower | occupation/occupation/occupation | 0/0 | 0/0 | other/after_improvement | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec` |
| C116 | 調度品職人 | Furniture Maker | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation, on_play/after_occupation, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C117 | 補助作業員 | Legworker | minor_improvement/occupation/occupation | 0/0 | 0/0 | passive/after_worker_space | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `kind-differs-from-audit-ledger`, `kind-differs-from-preliminary-ledger`, `kind-differs-from-spec`, `effect-hook-differs-from-spec` |
| C118 | 木材集め | Wood Collector | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C120 | 農作業従事者 | Agricultural Labourer | occupation/occupation/occupation | food1/0 | 0/0 | after_worker_space, on_play/on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| C121 | 陶土こね | Clay Kneader | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C122 | レンガ貼り | Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | passive/when_buying | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C123 | フリーメイソン | Freemason | occupation/occupation/occupation | 0/0 | 0/0 | work_phase_start/round_start | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C124 | 石材輸入業者 | Stone Importer | occupation/occupation/occupation | 0/0 | 0/0 | other/harvest_breeding | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C126 | 発掘者 | Excavator | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C128 | 木の家増築士 | Wooden Hut Extender | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/未記録 | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C129 | 二人目の配偶者 | Second Spouse | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/passive | 3, 4/3, 4 | resolved | presets.rs; pool=verified_multiplayer_passive_cards | `preliminary-says-unimplemented` |
| C132 | こけら葺き職人 | Timber Shingle Maker | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, passive/end_scoring, passive | 未記録/3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| C133 | 兵士 | Soldier | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, prerequisite/end_scoring | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C135 | 村長 | Constable | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C136 | 牧場長 | Ranch Provost | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C139 | 籠造りの妻 | Basketmaker's Wife | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding, on_play, prerequisite/on_play, passive | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C141 | 羊の世話人 | Sheep Provider | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| C142 | てき屋 | Market Crier | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C143 | 石買い付け人 | Stone Buyer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play, passive | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C144 | 葦屋根の改装業者 | Reed Roof Renovator | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, on_play, prerequisite/after_renovation, on_play | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C145 | 森林評論家 | Forest Reviewer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite/after_worker_space | 3, 4/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C147 | 牛の飼育士 | Cowherd | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/3, 4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C148 | 泥だらけの入居者 | Mud Wallower | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, other/after_worker_space, card_clay_reaches | 未記録/4 | resolved | counter_cards.rs; pool=verified_band_c_counter_cards | `effect-hook-differs-from-spec` |
| C149 | 資材再生業者 | Resource Recycler | occupation/occupation/occupation | 0/0 | 0/0 | other/after_renovation | 未記録/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C151 | 種まきの指導者 | Sowing Director | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C158 | 森林活動家 | Forest Campaigner | occupation/occupation/occupation | 0/0 | 0/0 | before_worker_space, prerequisite/before_worker_space | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C160 | 先行騎手 | Outrider | occupation/occupation/occupation | 0/0 | 0/0 | other, prerequisite/before_worker_space | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C161 | 芋掘り | Potato Digger | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented` |
| C166 | 牛使い | Cattle Whisperer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 4/4 | resolved | band_c.rs; pool=verified_band_c_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D001 | ジグザグ鍬 | Zigzag Harrow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D002 | 住居計画 | Dwelling Plan | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D003 | あぜの溝 | Furrows | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D004 | 横挽きの木材 | Cross-Cut Wood | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| D005 | 畑の粘土 | Field Clay | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D006 | 珪化木 | Petrified Wood | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D007 | 三つ又の矛 | Trident | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | on_play, post_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D008 | シダの胞子 | Fern Seeds | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D009 | 獲物の交換 | Game Trade | minor_improvement/minor_improvement/minor_improvement | 0/sheep2 | 0/0 | on_play, prerequisite/on_play | 未記録/2, 3, 4 | resolved | presets.rs; 未登録=verified_exchange_cards | `preliminary-says-unimplemented`, `not-in-default-registry`, `cost-modelled-as-requirement` |
| D011 | 芝生用肥料 | Lawn Fertilzer | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented` |
| D012 | 搾乳所 | Milking Place | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 1/1 | harvest_feeding/harvest_feeding, passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D014 | ハンマー破砕機 | Hammer Crusher | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/未記録 | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D015 | レンガの柱 | Clay Supports | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | passive/when_buying | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D017 | ドリル鍬 | Drill Harrow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/before_sow | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D019 | 粉砕鋤 | Pulverizer Plow | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D020 | 折り返し鋤 | Turnwrest Plow | minor_improvement/minor_improvement/minor_improvement | stone1 wood2/wood3 | 0/0 | after_worker_space, on_play/未記録 | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_d_counter_cards | `preliminary-says-unimplemented`, `cost-differs-from-spec` |
| D025 | 魔女の踊り場 | Witch's Dance Floor | multi_type/multi_type/multi_type | 0/0 | 0/未記録 | （なし）/未記録 | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `spec-points-pending-official-source` |
| D026 | 大工の敷地 | Carpenter's Yard | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | passive/passive | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_extra_simple_cards | `preliminary-says-unimplemented` |
| D027 | 再教育 | Retraining | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 1/1 | prerequisite/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D029 | 畜糞用くまで | Muck Rake | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D030 | 職人地区 | Artisan District | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D032 | 木のくまで | Wood Rake | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D033 | 避暑地の別荘 | Summer House | minor_improvement/minor_improvement/minor_improvement | stone1 wood3/stone1 wood3 | 0/0 | end_scoring, prerequisite/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D034 | 豪華な宿泊所 | Luxurious Hostel | minor_improvement/minor_improvement/minor_improvement | clay2 wood1/clay2 wood1 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D035 | 飼料部屋 | Fodder Chamber | minor_improvement/minor_improvement/minor_improvement | grain3 stone3/grain3 stone3 | 2/2 | end_scoring, prerequisite/end_scoring | （なし）/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D036 | 品種登録 | Breed Registry | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | end_scoring/end_scoring, passive | 未記録/2, 3, 4 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry`, `effect-hook-differs-from-spec` |
| D037 | 彫像 | Sculpture | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 2/2 | prerequisite/（なし） | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D038 | 搾乳台 | Milking Stool | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring, harvest_field_phase, prerequisite/end_scoring, harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D040 | 汚水溜め | Cesspit | minor_improvement/minor_improvement/minor_improvement | 0/0 | -1/-1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D041 | 馬力船 | Horse-Drawn Boat | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D042 | 教育手当 | Education Bonus | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | after_occupation, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D043 | ウサギ小屋 | Hutch | minor_improvement/minor_improvement/minor_improvement | reed1 wood1/reed1 wood1 | 1/1 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D046 | ペレット圧縮機 | Pellet Press | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 0/0 | other, prerequisite, round_start/passive, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D047 | 教会墓地 | Churchyard | minor_improvement/minor_improvement/minor_improvement | reed1 stone1/reed1 stone1 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D049 | 本棚 | Bookshelf | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | passive, prerequisite/before_play_occupation | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D052 | 麺棒 | Rolling Pin | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | prerequisite, round_end/round_end | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D054 | マスの池 | Trout Pool | minor_improvement/minor_improvement/minor_improvement | clay2/clay2 | 1/1 | round_start/round_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| D055 | 新しい市場 | New Market | minor_improvement/minor_improvement/minor_improvement | clay1 wood1/clay1 wood1 | 1/1 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D056 | 屠畜場 | Fatstock Stretcher | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | （なし）/after_cooking_conversion | 未記録/2, 3, 4 | empty | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-wired-outside-definition` |
| D057 | 卸売市場 | Wholesale Market | minor_improvement/minor_improvement/minor_improvement | vegetable2 wood1/vegetable2 wood1 | 3/3 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D061 | わらのたわら | Bale of Straw | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_start/harvest_start | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented` |
| D062 | ビールタップ | Beer Tap | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_feeding, on_play/harvest_feeding, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D063 | 段地 | Lynchet | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D064 | 焼き菓子教室 | Baking Course | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/round_end | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D065 | 麦ふるい | Grain Sieve | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D066 | 陶磁器 | Potter Ceramics | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | before_bake_bread/before_bake_bread | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D068 | 小さなかご | Small Basket | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D070 | わら肥料 | Straw Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_field_phase, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D071 | 植え替え | Changeover | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other/after_harvest | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D072 | 厩舎肥料 | Stable Manure | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | other, prerequisite/harvest_field_phase | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D078 | 葦の池 | Reed Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D081 | 屋根梯子 | Roof Ladder | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_renovation, passive/after_renovation | 未記録/2, 3, 4 | resolved | presets.rs; pool=verified_round_and_harvest_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D082 | 狩りの記念品 | Hunting Trophy | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 1/1 | passive/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `spec-cost-not-comparable` |
| D083 | 残飯 | Pigswill | minor_improvement/minor_improvement/minor_improvement | 0/未記録 | 0/0 | after_worker_space, on_play/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `spec-cost-not-comparable` |
| D084 | 飼料ペレット | Feed Pellets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | harvest_feeding, on_play/harvest_feeding, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D086 | 羊仲介者 | Sheep Agent | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D088 | 石臼職人 | Millwright | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D089 | 厩番 | Stablehand | occupation/occupation/occupation | 0/0 | 0/0 | other/after_fence_build | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D091 | 鋤手 | Plowman | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D092 | 児童相談員 | Child Ombudsman | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D095 | 現場監督 | Site Manager | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D098 | 交渉使節 | Transactor | occupation/occupation/occupation | 0/0 | 0/0 | other/before_final_harvest | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D099 | 土器作り | Earthenware Potter | occupation/occupation/occupation | 0/0 | 0/0 | other/after_final_harvest, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D100 | 君主 | Lord of the Manor | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring/end_scoring | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D101 | 菓子職人 | Sugar Baker | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D105 | 彫刻家 | Sculptor | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D108 | 石工 | Stone Carver | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_feeding | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D109 | 種まきの達人 | Sowing Master | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D110 | 養魚家 | Fish Farmer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D111 | 内装業者 | Interior Decorator | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, round_start/after_renovation, round_start | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D117 | 木の専門家 | Wood Expert | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, when_buying | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D118 | 唐変木 | Bonehead | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/after_improvement, after_occupation, on_play | 未記録/2, 3, 4 | resolved | counter_cards.rs; pool=verified_band_d_counter_cards | `effect-hook-differs-from-spec` |
| D120 | 粘土配達人 | Clay Deliveryman | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D121 | 左官 | Clay Plasterer | occupation/occupation/occupation | 0/0 | 0/0 | passive/未記録 | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D123 | 改築準備 | Renovation Preparer | occupation/occupation/occupation | 0/0 | 0/0 | other/build_room | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D125 | 森林交易人 | Forest Trader | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D126 | 畑の耕作者 | Field Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/2, 3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D127 | 稼ぎ頭 | Hardworking Man | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/passive | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D131 | 職人技術奨励者 | Craftsmanship Promoter | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D135 | 園芸事務長 | Gardening Head Official | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/end_scoring, on_play | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D136 | 家畜活動家 | Animal Activist | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/passive | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D140 | 大口たたき | Loudmouth | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/未記録 | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D141 | 種屋 | Seed Seller | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play, prerequisite/after_worker_space, on_play | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D143 | 木材裁断師 | Tree Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_take_from_accumulation | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D144 | 水辺の労働者 | Water Worker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/on_action_use | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D145 | 屋根点検者 | Roof Examiner | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D146 | 荷物運搬人 | Porter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_take_from_accumulation | 未記録/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D147 | 罠づくり | Trap Builder | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, prerequisite, round_start/after_worker_space, round_start | 3, 4/3, 4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D148 | 屋内飼育の専門家 | Domestician Expert | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/4 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D152 | パトロン | Patron | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/before_play_occupation | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D154 | 煙突掃除人 | Chimney Sweep | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/未記録 | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D157 | パーティー主催者 | Party Organizer | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, other, prerequisite/after_family_growth, end_scoring | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D158 | マメな会計士 | Bean Counter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, other/未記録 | 未記録/4 | resolved | counter_cards.rs; pool=verified_band_d_counter_cards | — |
| D160 | 助産師 | Midwife | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D162 | レンガ焼き | Clay Firer | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/on_play, passive | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D163 | 旅する壁職人 | Journeyman Bricklayer | occupation/occupation/occupation | 0/0 | 0/0 | after_renovation, after_room_construction, on_play, prerequisite/after_renovation, after_room_construction, on_play | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented` |
| D164 | ペット育成人 | Pet Grower | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D165 | 猪追い | Pig Stalker | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D166 | 厩の乳搾り | Stable Milker | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| D167 | 純血種の育成者 | Pure Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other, prerequisite/on_play, round_end | 4/4 | resolved | band_d.rs; pool=verified_band_d_three_plus_player_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| D168 | 家畜の世話人 | Stockman | occupation/occupation/occupation | 0/0 | 0/0 | other/未記録 | 未記録/4 | resolved | band_d.rs; pool=verified_band_d_cards | `preliminary-says-unimplemented` |
| E001 | 簡易納屋 | Pole Barns | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_build_stable_cards | `preliminary-says-unimplemented` |
| E002 | 改築資材 | Renovation Materials | minor_improvement/minor_improvement/minor_improvement | clay3 reed1/clay3 reed1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E003 | ティータイム | Tea Time | minor_improvement/minor_improvement/minor_improvement | food1/food1 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E004 | 落雷 | Thunderbolt | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E005 | 夜の戦利品 | Night Loot | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E006 | 再集計 | Recount | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E007 | ライ麦パン | Pumpernickel | minor_improvement/minor_improvement/minor_improvement | grain1/grain1 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| E008 | 農産物直売所 | Farmers Market | minor_improvement/minor_improvement/minor_improvement | food2/food2 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | presets.rs; pool=verified_immediate_resource_cards | `preliminary-says-unimplemented` |
| E009 | 物々交換所 | Bartering Hut | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, post_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E011 | ふれあい動物園 | Petting Zoo | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E012 | 家畜の寝床 | Animal Bedding | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | passive, prerequisite/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented` |
| E016 | 茨の垣根 | Briar Hedge | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive/passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E017 | 地ならし鋤 | Skimmer Plow | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | passive, prerequisite/after_worker_space, before_sow | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E018 | 種子図鑑 | Seed Almanac | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 0/0 | other, prerequisite/after_improvement | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E019 | 牛突き棒 | Ox Goad | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | other, prerequisite/after_worker_space | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E021 | 羊皮の絨毯 | Sheep Rug | minor_improvement/minor_improvement/minor_improvement | 0/sheep1 | 1/1 | on_play, passive, prerequisite/passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| E024 | 野心 | Ambition | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | passive, prerequisite/passive | 未記録/未記録 | resolved | presets.rs; pool=verified_extra_simple_cards | `preliminary-says-unimplemented` |
| E026 | 日時計 | Sundial | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/end_work_phase | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E027 | 貯金箱 | Piggy Bank | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_harvest, other/end_work_phase, passive | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E029 | 家宝 | Heirloom | minor_improvement/minor_improvement/minor_improvement | 0/0 | 2/2 | prerequisite/（なし） | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E031 | 室内装飾品 | Upholstery | minor_improvement/minor_improvement/minor_improvement | reed1/0 | 0/0 | other/after_improvement | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec` |
| E032 | 身廊 | Nave | minor_improvement/minor_improvement/minor_improvement | reed1 stone2/reed1 stone2 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E033 | ビーバーの巣 | Beaver Colony | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | after_worker_space, passive/after_worker_space, passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E034 | 登記簿 | Land Register | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E035 | 人間不信 | Misanthropy | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | end_scoring/end_scoring | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E036 | ハーブ園 | Herbal Garden | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 2/2 | passive/passive | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E038 | 釣竿集め | Rod Collection | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/1 | after_worker_space, other/after_worker_space, end_scoring | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `points-differ-from-spec` |
| E041 | 泥水 | Muddy Waters | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E042 | 水路 | Water Gully | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 0/0 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E043 | 納屋の猫 | Barn Cats | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E044 | 飼料ビート | Fodder Beets | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E045 | 折りたたみはしご | Fruit Ladder | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 1/1 | on_play, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E046 | 睡蓮の池 | Waterlily Pond | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | on_play, prerequisite, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E048 | 町役場 | Town Hall | minor_improvement/minor_improvement/minor_improvement | clay2 wood2/clay2 wood2 | 2/2 | harvest_feeding/harvest_feeding | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E049 | 両頭つるはし | Twibil | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | other/after_room_construction | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E050 | 野草 | Wild Greens | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | after_sow/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E051 | 鯨油 | Whale Oil | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space, passive/after_worker_space, before_pay_occupation_cost | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E052 | 小部屋 | Cubbyhole | minor_improvement/minor_improvement/minor_improvement | 0/reed1 wood1 | 0/1 | other/after_room_construction | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec`, `cost-differs-from-spec`, `points-differ-from-spec` |
| E055 | 石の堰 | Stone Weir | minor_improvement/minor_improvement/minor_improvement | stone1/stone1 | 1/1 | after_worker_space, prerequisite/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E056 | ローマ土器 | Roman Pot | minor_improvement/minor_improvement/minor_improvement | 0/clay1 | 0/1 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `cost-differs-from-spec`, `points-differ-from-spec` |
| E057 | チーズフォンデュ | Cheese Fondue | minor_improvement/minor_improvement/minor_improvement | clay1/clay1 | 1/1 | after_bake_bread/after_bake_bread | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E059 | 刃付き櫛 | Comb and Cutter | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E061 | 揚げ床 | Raised Bed | minor_improvement/minor_improvement/minor_improvement | clay2 stone2/clay2 stone2 | 1/1 | harvest_start, prerequisite/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E065 | お布施袋 | Almsbag | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E066 | 穀物小屋 | Barn Shed | minor_improvement/minor_improvement/minor_improvement | wood2/wood2 | 0/0 | other, prerequisite/other_player_action | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E067 | 穀物袋 | Grain Bag | minor_improvement/minor_improvement/minor_improvement | reed1/reed1 | 1/1 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E071 | 牛糞 | Cow Patty | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | after_sow, prerequisite/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E072 | アーティチョーク畑 | Artichoke Field | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 1/1 | prerequisite/harvest_field_phase, passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-unresolved-in-code` |
| E074 | トネリコの木 | Ash Trees | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play, other/on_play, passive | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `effect-hook-differs-from-spec` |
| E076 | 材木の山 | Lumber Pile | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E077 | 根掘り鍬 | Mattock | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E079 | 土起こしシャベル | Field Spade | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | after_sow/after_sow | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E082 | 不当利得 | Profiteering | minor_improvement/minor_improvement/minor_improvement | 0/0 | 0/0 | on_play/after_worker_space, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E083 | 牧人の笛 | Shepherd's Whistle | minor_improvement/minor_improvement/minor_improvement | wood1/wood1 | 0/0 | other/breeding_phase_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E084 | ドリーの母 | Dolly's Mother | minor_improvement/minor_improvement/minor_improvement | 0/0 | 1/1 | other, passive/harvest_breeding | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E086 | 檻作り | Pen Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/passive | 未記録/未記録 | resolved | animal_holding.rs; pool=verified_animal_holding_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E089 | 厩大工 | Stallwright | occupation/occupation/occupation | 0/0 | 0/0 | after_occupation/after_occupation | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E094 | 預言者 | Prophet | occupation/occupation/occupation | 0/0 | 0/0 | on_play, prerequisite/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E096 | 長老 | Elder | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | mod.rs; 未登録=new_mechanism_card_definitions | `preliminary-says-unimplemented`, `not-in-default-registry` |
| E098 | 神童 | Prodigy | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E099 | 無関心な親 | Uncaring Parents | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest/after_harvest | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E100 | 博物館の館長 | Museum Caretaker | occupation/occupation/occupation | 0/0 | 0/0 | work_phase_start/round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E101 | はみだし者 | Blighter | occupation/occupation/occupation | 0/0 | 0/0 | on_play, passive/on_play, passive | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E102 | 獲得者 | Acquirer | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | presets.rs; pool=verified_round_start_phase_cards | `preliminary-says-unimplemented` |
| E104 | スパイス商人 | Spice Trader | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E107 | 土地調査士 | Land Surveyor | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_field_phase | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E110 | 歯医者 | Dentist | occupation/occupation/occupation | 0/0 | 0/0 | after_harvest, other/harvest_feeding, harvest_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E111 | 世捨て人 | Recluse | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase, round_start/harvest_start, round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E113 | 教母 | Godmother | occupation/occupation/occupation | 0/0 | 0/0 | after_family_growth/after_family_growth | 未記録/2, 3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E114 | 物置小屋作り | Shed Builder | occupation/occupation/occupation | 0/0 | 0/0 | other/after_stable_built | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E116 | もみの木切り | Fir Cutter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space, on_play/after_worker_space, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E117 | パイプ喫煙家 | Pipe Smoker | occupation/occupation/occupation | 0/0 | 0/0 | harvest_field_phase/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E118 | 薪切り | Kindling Gatherer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E121 | 丘の耕作者 | Hill Cultivator | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E122 | 小作農 | Cottar | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement/after_improvement_played | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E124 | 市長候補者 | Mayor Candidate | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play/end_scoring, on_play, passive | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E129 | 模倣者 | Imitator | occupation/occupation/occupation | 0/0 | 0/0 | passive, prerequisite/on_action_space_used | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E135 | ピクルス作り | Pickler | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, on_play/end_scoring, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E136 | 畜産労働者 | Animal Husbandry Worker | occupation/occupation/occupation | 0/0 | 0/0 | on_play, other/end_scoring, game_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E137 | 亜麻農家 | Flax Farmer | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E138 | 家畜の専門家 | Livestock Expert | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E139 | ウサギ飼い | Bunny Breeder | occupation/occupation/occupation | 0/0 | 0/0 | on_play, round_start/on_play, round_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E140 | 荷馬車の運転手 | Carter | occupation/occupation/occupation | 0/0 | 0/0 | after_worker_space/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E144 | セールスマン | Wares Salesman | occupation/occupation/occupation | 0/0 | 0/0 | other/after_card_played_or_built | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E145 | 成金 | Parvenu | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E147 | 家畜追い立て人 | Animal Driver | occupation/occupation/occupation | 0/0 | 0/0 | harvest_start, prerequisite/harvest_start | 3, 4/3, 4 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E150 | 石打ち | Rock Beater | occupation/occupation/occupation | 0/0 | 0/0 | passive/passive, when_buying | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E153 | 石の彫刻家 | Stone Sculptor | occupation/occupation/occupation | 0/0 | 0/0 | harvest_feeding/harvest_start | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E157 | 使用権利人 | Usufructuary | occupation/occupation/occupation | 0/0 | 0/0 | on_play/on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |
| E159 | 老いた守銭奴 | Old Miser | occupation/occupation/occupation | 0/0 | 0/0 | end_scoring, passive, prerequisite/end_scoring, harvest_feeding | 4/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E160 | 海藻集め | Kelp Gatherer | occupation/occupation/occupation | 0/0 | 0/0 | other/after_worker_space | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| E162 | 起業家 | Entrepreneur | occupation/occupation/occupation | 0/0 | 0/0 | round_start/round_start | 未記録/未記録 | resolved | counter_cards.rs; pool=verified_band_e_counter_cards | — |
| E165 | 熟練猟師 | Master Huntsman | occupation/occupation/occupation | 0/0 | 0/0 | after_improvement, on_play/after_improvement, on_play | 未記録/未記録 | resolved | band_e.rs; pool=verified_band_e_cards | `preliminary-says-unimplemented` |

## 5. 層化サンプルの整合性

- 対象: 16 件（deck (A-E) x outcome class (hard / parser-gap / hook-differs / informational / clean) round-robin over sorted ids）
- 差分あり: 12 件 → A001, A011, A037, B001, B011, B048, B121, C001, C011, C075, D012, D020
- 差分なし: 4 件 → A005, B010, C019, D158

| ID | 種別 | 重い差分 | 情報提供の差分 |
|---|---|---|---|
| A005 | clean | — | — |
| A037 | hard | `effect-hook-unresolved-in-code` | `preliminary-says-unimplemented` |
| A011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| A001 | informational | — | `preliminary-says-unimplemented` |
| B010 | clean | — | — |
| B048 | hard | `points-differ-from-spec` | `spec-cost-not-comparable` |
| B011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| B001 | informational | — | `preliminary-says-unimplemented` |
| B121 | parser-gap | — | — |
| C019 | clean | — | — |
| C075 | hard | `cost-differs-from-spec` | `preliminary-says-unimplemented` |
| C011 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |
| C001 | informational | — | `preliminary-says-unimplemented` |
| D158 | clean | — | — |
| D020 | hard | `cost-differs-from-spec` | `preliminary-says-unimplemented` |
| D012 | hook-differs | — | `preliminary-says-unimplemented`, `effect-hook-differs-from-spec` |

これは**仕様JSON・台帳・コードの三者一致率**であり、公式カードとの
偽陽性・偽陰性ではない。公式一次資料がないため、公式に対する誤り率は本環境では測れない。

## 6. このレポートが主張しないこと

- `verification_category` が未記入の 834 行を分類したこと（空欄は「未分類」であり `simple` ではない）
- カードの効果が公式ルールと一致すること（一次資料が無い）
- 台帳の `review_status` を `verified` に上げてよいこと
- 差分の解消方法（効果エンジンの変更は本PRの範囲外）
