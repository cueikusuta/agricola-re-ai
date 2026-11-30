# アクションスペース効果の実装（区切り報告）

- ブランチ: `deepai/action-space-any-player`（起点 `origin/main` 3b3149c）
- 対象: 仕様JSON `data/bga-card-specs/` の `after_worker_space` / `on_use_*` / `on_action_space_used` / `other_player_*` を持つカードの洗い出しと、共通化できる一群の実装

## 1. 洗い出し結果

- アクションスペース関連の効果を持つカード: **171** 枚
- main で実装済み: **36** 枚
- 他セッションの未マージPRが触っている（対象外）: **10** 枚
- 本PRで実装: **4** 枚（A091 / B090 / B091 / E019）
- 残り（未着手・要判断を含む）: **121** 枚

## 2. 本PRで実装した一群（共通化）

「決まったスペースを使うたび、任意で（またはコストを払って）畑1を追加で耕す」効果を、
A018 車輪鋤の既存 `AfterWorkerSpacePlowFields` とは別の新variant
`AfterWorkerSpaceOptionalPlow { spaces, amount, cost, requires_occupied_space }` に集約した。

| ID | カード | 種類 | トリガー | コスト | 条件 |
|---|---|---|---|---|---|
| A091 | 焼畑農家 | 職業 | 森林・下草 | 食料3 | なし |
| B090 | 組合の鋤手 | 職業 | 耕作 | なし | 小麦の種がこのラウンドに使用済み |
| B091 | 鋤手助手 | 職業 | 日雇い | なし | なし |
| E019 | 牛突き棒 | 小改善（木1・1点・職業3） | 家畜市場 | 食料2 | なし |

共通化の要点:

- 畑位置の選択は既存の型付き `PendingKind::PlowFields` を再利用（A018 と同じ意思決定・同じ再開経路）。
- コストは `PlowFields` に `cost: Option<(Good, u32)>` として持たせ、**承諾したときだけ支払う**。空選択（辞退）では何も支払わない。
- A018 のハンドラから候補地列挙 `plowable_sites` と pending 生成 `queue_plow_fields_decision` を切り出し、両variantで共有。
- 何度でも発動する（A018 の「1ゲーム1回」「最初の手番」制約は付けない）。

## 3. 残りの未実装カード（要判断・別章・他セッション）

| ID | カード | 種別 | トリガー形状 | 備考 |
|---|---|---|---|---|
| A039 | 礼拝所 | minor_improvement | `after_worker_space[worker_space_used(space=this_card)&other_player_only()]->gain_resource:grain:1:owner/gain_points` |  |
| A046 | 蹄ナイフ | minor_improvement | `after_worker_space[worker_space_used(space=sheep_market)]->other:food:1` |  |
| A056 | かご | minor_improvement | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->exchange` |  |
| A072 | 石灰肥料 | minor_improvement | `after_worker_space[worker_space_used(spaces=western_quarry,eastern_quarry)]->other` |  |
| A073 | 農業用肥料 | minor_improvement | `after_worker_space[farmyard_unused_became_used()]->grant_action` |  |
| A082 | 労働証明書 | minor_improvement | `after_worker_space[accumulation_at_least(space=any_building_resource_space)]->other:1` |  |
| A095 | 釣り師 | occupation | `after_worker_space[worker_space_used(space=fishing)&accumulation_at_most()]->grant_action` |  |
| A107 | 待ち構え | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,clay_pit,reed_bank,western_quarry,eastern_quarry)&own_placement_index_this_round()&accumulati` |  |
| A108 | キノコ探し | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->exchange` |  |
| A113 | 異端教師 | occupation | `after_worker_space[worker_space_used(space=lessons)]->other:vegetable` |  |
| A114 | 季節労働者 | occupation | `after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| A115 | 森林官 | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->grant_action` |  |
| A124 | 石材研磨師 | occupation | `before_worker_space[round_space_in()]->gain_resource:stone:1` |  |
| A126 | 熟練職人 | occupation | `before_worker_space[round_in()]->gain_resource:{'op': 'table', 'args': ['round', {'1': 'wood', '2': 'clay', '3': 'reed', '4': 'stone'}]}:1` |  |
| A128 | 岸辺の建築士 | occupation | `after_worker_space[worker_space_used(space=reed_bank)&other_player_only()]->other` |  |
| A129 | 放浪者 | occupation | `after_worker_space[worker_space_used(spaces=farm_expansion,grain_seeds)]->other` |  |
| A137 | 川辺の羊飼い | occupation | `after_worker_space[worker_space_used(spaces=sheep_market,reed_bank)]->other` |  |
| A138 | もり打ち | occupation | `after_worker_space[worker_space_used(space=fishing)]->spend_resource:wood:1/gain_resource:food:expr/gain_resource:reed:1` |  |
| A142 | 紐編み | occupation | `after_worker_space[worker_space_used(space=reed_bank)&any_player()&reed_taken_at_least()]->other` |  |
| A146 | 倉庫管理係 | occupation | `after_worker_space[worker_space_used(space=fishing)&food_taken_in()]->gain_resource:{'op': 'table', 'args': ['food_taken', {'2': 'stone', '3': 'reed',` |  |
| A147 | 家畜追い | occupation | `after_worker_space[worker_space_used(spaces=sheep_market,pig_market,cattle_market)]->spend_resource:food:1/gain_resource:{'op': 'table', 'args': ['mar` |  |
| A149 | 塗装美術家 | occupation | `after_worker_space[worker_space_used(space=farmland)]->grant_action` |  |
| A150 | 舞台の裏方 | occupation | `after_worker_space[worker_space_used(space=farmland)&other_player_only()]->other` |  |
| A156 | 買い付け人 | occupation | `after_worker_space[other_player_uses(spaces=forest,clay_pit,reed_bank,western_quarry,eastern_quarry)]->spend_resource:food:1:other_player/other` |  |
| A158 | 台所の芸術家 | occupation | `after_worker_space[other_player_uses(space=forest)]->exchange` |  |
| A159 | 海の指物師 | occupation | `after_worker_space[other_player_uses(spaces=fishing,clay_pit)]->spend_resource:wood:1:owner/gain_resource:food:2:other_player` |  |
| A160 | リュート奏者 | occupation | `after_worker_space[worker_space_used(space=traveling_players)&other_player_only()]->gain_resource:food:1/gain_resource:wood:1 ;; after_worker_space[wo` |  |
| A161 | 菜園の世話人 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)&same_good_already_taken_this_work_phase()]->gain_resource:grain:1` |  |
| A162 | 森の監督者 | occupation | `passive[]->other ;; after_worker_space[worker_space_used(space=combined_reed_clay)]->gain_resource:clay:2/gain_resource:wood:3` |  |
| A163 | 熟練建築家 | occupation | `after_worker_space[worker_space_used(space=traveling_players)]->gain_resource:{'op': 'table', 'args': ['person_number', {'1': 'clay', '2': 'wood', '3'` |  |
| A168 | 動物訓練士 | occupation | `after_worker_space[worker_space_used(space=lessons)]->spend_resource:food:expr/gain_resource:{'op': 'table', 'args': ['lessons_animal', {'sheep': 'she` |  |
| B015 | 工作台 | minor_improvement | `on_play[]->discount_cost:2 ;; on_use_wood_accumulation[]->other` |  |
| B019 | 突き鋤 | minor_improvement | `on_play[]->other:2 ;; after_worker_space[worker_space_used(space=farmland)]->other` |  |
| B026 | 耕地の垣根 | minor_improvement | `on_use_grain_utilization[]->other` |  |
| B028 | 林学教育 | minor_improvement | `on_use_forest_accumulation[]->other` |  |
| B029 | 料理教室 | minor_improvement | `on_use_lesson_and_major_improvement[]->gain_resource:bonus_points:1` |  |
| B040 | 醸造所の池 | minor_improvement | `on_use_fishing_or_reed_accumulation[]->gain_resource:grain:1/gain_resource:wood:1` |  |
| B042 | 森の宿屋 | minor_improvement | `passive[space_is(space=forest_inn)]->other ;; after_worker_space[worker_space_used(space=forest_inn)]->exchange` |  |
| B043 | 料理店 | minor_improvement | `after_worker_space[worker_space_used(spaces=grain_seeds,vegetable_seeds)]->other:food:1` |  |
| B048 | 森の石 | minor_improvement | `on_play[]->other:2 ;; after_worker_space[worker_space_used(spaces=forest,copse,grove)]->gain_resource:food:1 ;; after_worker_space[worker_space_used(s` |  |
| B055 | 整備保証 | minor_improvement | `on_play[]->other:3 ;; after_worker_space[worker_space_used(spaces=forest,copse,grove)]->gain_resource:food:1 ;; after_renovation[]->other` |  |
| B056 | 小川 | minor_improvement | `after_worker_space[custom()]->gain_resource:food:1` |  |
| B087 | 日雇い農夫 | occupation | `on_use_day_laborer[]->grant_action` |  |
| B092 | 靴下編み | occupation | `on_action_space_use[is_cumulative_space()&round_at_least()]->grant_action` |  |
| B094 | 家畜警護 | occupation | `on_action_space_use[is_action_space()]->gain_resource:wood:2/grant_action` |  |
| B108 | かまど焚き | occupation | `on_action_space_use[is_cumulative_space()]->grant_action` |  |
| B112 | サイロ番 | occupation | `on_action_space_use[is_most_recently_revealed_action_space()]->gain_resource:grain:1` |  |
| B120 | 掃除屋 | occupation | `on_action_space_use[is_action_space_above_most_recent_round_space_card()]->gain_resource:clay:2` |  |
| B128 | 配管工 | occupation | `after_worker_space[worker_space_used(space=major_improvement)]->discount_cost:clay_or_stone:2/grant_action` |  |
| B130 | 汎農 | occupation | `after_worker_space[worker_space_used(spaces=grain_utilization,fencing)]->spend_resource:food:1/other` |  |
| B131 | 装備品揃え | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->grant_action` |  |
| B137 | 卸売業者 | occupation | `on_play[]->other ;; after_worker_space[round_space_in()]->gain_resource:vegetable:1 ;; after_worker_space[round_space_in()]->gain_resource:wild_boar:1` |  |
| B138 | 森の守護者 | occupation | `on_play[]->gain_resource:wood:2 ;; before_worker_space[other_player_uses(spaces=forest,copse,grove)&accumulation_at_least()]->spend_resource:food:1:ow` |  |
| B146 | イリュージョニスト | occupation | `after_worker_space[worker_space_used(space=cumulative_resources)]->other` |  |
| B147 | 緑衣の狩人 | occupation | `after_worker_space[worker_space_used(space=cumulative_wood)]->other` |  |
| B150 | 大規模農家 | occupation | `after_worker_space[worker_space_used(space=farm_expansion_or_major_improvement)]->other` |  |
| B152 | 駆け出し画家 | occupation | `after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| B156 | 倉庫番 | occupation | `after_worker_space[worker_space_used(space=material_market)]->other` |  |
| B166 | 牛飼いの女 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)]->other` |  |
| C015 | 猟師の囲い | minor_improvement | `before_worker_space[worker_space_used(space=pig_market)]->grant_action` |  |
| C019 | 耕運鋤 | minor_improvement | `on_play[]->other:4 ;; after_worker_space[worker_space_used(spaces=farmland)]->plow_field:expr` |  |
| C020 | もぐら鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=farmland,cultivation)]->plow_field:1` |  |
| C025 | 蒸気機械 | minor_improvement | `after_worker_space[worker_space_used(space=accumulation_any)]->grant_action` |  |
| C028 | 教師机 | minor_improvement | `after_worker_space[worker_space_used(spaces=major_improvement,renovation)]->spend_resource:food:1/grant_action` |  |
| C042 | 激しい空腹 | minor_improvement | `action_space_used[action_space_name(name=野菜の種)]->grant_action/gain_resource:1` |  |
| C045 | シチュー | minor_improvement | `action_space_used[action_space_name(name=日雇い労働者)]->modify_capacity:1` |  |
| C051 | 漁網 | minor_improvement | `after_worker_space[worker_space_used(space=fishing)&other_player_only()]->other` |  |
| C052 | 猟師の帽子 | minor_improvement | `after_worker_space[worker_space_used(space=pig_market)&any_player()]->gain_resource:food:expr` |  |
| C058 | 木彫 | minor_improvement | `after_worker_space[worker_space_used(space=forest)]->other:food:1` |  |
| C060 | 陶工の小窯 | minor_improvement | `on_play[]->gain_resource:food:5 ;; after_worker_space[worker_space_used(space=bake_bread)]->other` |  |
| C061 | ビールジョッキ | minor_improvement | `after_worker_space[worker_space_used(space=bake_bread)]->exchange` |  |
| C112 | 脱穀者 | occupation | `before_worker_space[worker_space_used(spaces=grain_utilization,farmland,cultivation)]->exchange` |  |
| C114 | 土壌科学者 | occupation | `after_worker_space[worker_space_used(spaces=clay_pit)]->exchange ;; after_worker_space[worker_space_used(spaces=western_quarry,eastern_quarry)]->excha` |  |
| C117 | 補助作業員 | occupation | `after_worker_space[raw_text()]->gain_resource:wood:1` |  |
| C138 | 家畜餌やり | occupation | `on_use_day_laborer[]->other` |  |
| C140 | 包装の達人 | occupation | `on_play[]->gain_resource:grain:1 ;; on_use_minor_improvement_space[]->other` |  |
| C145 | 森林評論家 | occupation | `after_worker_space[worker_space_used(spaces=grove,forest)&any_player()&other_of_pair_occupied(spaces=grove,forest)]->gain_resource:reed:1` |  |
| C148 | 泥だらけの入居者 | occupation | `after_worker_space[is_cumulative_space()]->other:clay ;; card_clay_reaches[card_clay_at_least()]->exchange` |  |
| C151 | 種まきの指導者 | occupation | `after_worker_space[worker_space_used(space=grain_utilization)&other_player_only()]->grant_action` |  |
| C152 | 人形使い | occupation | `after_worker_space[worker_space_used(space=traveling_players)&other_player_only()]->spend_resource:food:1:other_player/grant_action` |  |
| D016 | 木製ホエイ桶 | minor_improvement | `before_worker_space[worker_space_used(space=sheep_market)]->build_stable:1 ;; before_worker_space[worker_space_used(space=cattle_market)]->build_stabl` |  |
| D019 | 粉砕鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=clay_pit)]->spend_resource:clay:1/plow_field:1` |  |
| D028 | 書き机 | minor_improvement | `after_worker_space[worker_space_used(space=lessons)]->spend_resource:food:2/grant_action` |  |
| D073 | 補給ボート | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other` |  |
| D083 | 残飯 | minor_improvement | `after_worker_space[worker_space_used(space=fencing)]->gain_resource:wild_boar:1` |  |
| D090 | 鋤鍛冶 | occupation | `after_worker_space[worker_space_used(spaces=plow_land,cultivation)]->other` |  |
| D092 | 児童相談員 | occupation | `after_worker_space[round_number()&has_empty_room()]->other/gain_points` |  |
| D101 | 菓子職人 | occupation | `after_worker_space[worker_space_used(space=grain_utilization)]->other` |  |
| D103 | 運河の船頭 | occupation | `after_worker_space[worker_space_used(spaces=fishing,reed_bank)]->other` |  |
| D110 | 養魚家 | occupation | `after_worker_space[worker_space_used(spaces=reed_bank,clay_pit,forest)&accumulation_at_least(space=fishing)]->gain_resource:food:2` |  |
| D112 | 若い農夫 | occupation | `after_worker_space[worker_space_used(space=major_improvement)]->gain_resource:grain:1/grant_action` |  |
| D119 | 森の労役者 | occupation | `before_worker_space[worker_space_used(spaces=fence_build,build_room)]->other` |  |
| D137 | 交易教師 | occupation | `on_action_use[action_space_name(name=lesson)]->gain_resource:building_material_choice:2` |  |
| D138 | 動物好き | occupation | `on_action_use[action_space_name(name=animal_accumulation)&accumulation_space_has_exactly_one()]->gain_resource:same_animal_as_space:1/gain_resource:fo` |  |
| D141 | 種屋 | occupation | `on_play[]->gain_resource:grain:1 ;; on_action_use[action_space_name(name=sow_and_or_bake_bread)]->gain_resource:grain:1` |  |
| D144 | 水辺の労働者 | occupation | `on_action_use[action_space_name_in()]->gain_resource:reed:1 ;; on_action_use[round_number()]->gain_resource:reed:1` |  |
| D147 | 罠づくり | occupation | `on_action_use[action_space_name(name=day_laborer)]->other` |  |
| D150 | 信仰深い配偶者 | occupation | `on_action_use[action_type()&person_is_second_placed_this_round()]->other` |  |
| D151 | スピンドクター | occupation | `on_action_use[action_space_name(name=small_theater)]->other` |  |
| E015 | 釘入れかご | minor_improvement | `on_use_wood_accumulation[]->spend_resource:stone:1/grant_action` |  |
| E017 | 地ならし鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=farmland,cultivation)]->plow_field:2 ;; before_sow[]->other` |  |
| E033 | ビーバーの巣 | minor_improvement | `passive[]->other ;; after_worker_space[worker_space_used(spaces=reed_bank)]->gain_points` |  |
| E038 | 釣竿集め | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other ;; end_scoring[]->gain_points` |  |
| E040 | 蜂の彫像 | minor_improvement | `on_play[]->other ;; after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| E051 | 鯨油 | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other:food ;; on_play_occupation[]->gain_resource:food:expr` |  |
| E055 | 石の堰 | minor_improvement | `on_use_fishing_or_reed_accumulation[space_is(space=fishing)]->gain_resource:food:expr` |  |
| E059 | 刃付き櫛 | minor_improvement | `on_use_day_laborer[]->gain_resource:food:expr` |  |
| E067 | 穀物袋 | minor_improvement | `on_use_grain_utilization[space_is(space=grain_seeds)]->gain_resource:grain:expr` |  |
| E075 | 石斧 | minor_improvement | `after_worker_space[worker_space_used(space=wood_accumulation)]->other` |  |
| E081 | 錬金術師の研究室 | minor_improvement | `on_use_this_card[]->other ;; on_use_this_card[user_is_not_owner()]->other:1` |  |
| E091 | 畑作り | occupation | `play_minor_improvement[improvement_is(name=joinery)]->other ;; harvest_use_joinery[]->other` |  |
| E092 | 村医者 | occupation | `use_family_growth[house_has_exactly_2_rooms()&house_surrounded_by_4_fields()]->other` |  |
| E115 | 種の下僕 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)]->grant_action ;; after_worker_space[worker_space_used(space=vegetable_seeds)]->grant_action` |  |
| E116 | もみの木切り | occupation | `on_play[]->gain_resource:food:1 ;; after_worker_space[space_is_animal_accumulation()&worker_ordinal()]->gain_resource:wood:1 ;; after_worker_space[spa` |  |
| E121 | 丘の耕作者 | occupation | `on_action_space_used[action_space_name(name=小麦の種)]->gain_resource:brick:2 ;; on_action_space_used[action_space_name(name=野菜の種)]->gain_resource:brick:3` |  |
| E129 | 模倣者 | occupation | `on_action_space_used[round_in_range()&action_space_not_accumulating()]->other` |  |
| E130 | やり手 | occupation | `on_action_space_used[action_space_name(name=子供がほしい)]->other` |  |
| E131 | 市場長 | occupation | `on_action_space_used[action_space_name(name=小劇場)&last_person_of_round()]->move_card` |  |
| E160 | 海藻集め | occupation | `after_worker_space[worker_space_used(space=fishing)&other_player_only()]->gain_resource:food:1:acting_player/gain_resource:vegetable:1` |  |
| E161 | パン職人の長老 | occupation | `passive[]->other ;; after_worker_space[worker_space_used(space=elder_baker)]->gain_resource:grain:3 ;; passive[]->other` |  |
| E166 | 肉焼き名人 | occupation | `after_worker_space[worker_space_used(spaces=small_theater,fishing)]->exchange` |  |

### 他セッションの未マージPRと重なるため触っていないカード

A001(PR #358/389), A002(PR #389), A003(PR #389), A006(PR #389), A007(PR #389), A014(PR #539), A015(PR #539), A016(PR #494), A018(PR #539), A021(PR #539), A023(PR #539), A024(PR #539), A025(PR #538), A026(PR #538), A031(PR #405), A032(PR #405), A042(PR #411), A049(PR #405), A050(PR #389/405/411), A054(PR #502), A057(PR #481), A065(PR #467), A077(PR #411), A078(PR #389/405), A081(PR #505), A088(PR #494), A092(PR #386/395/404), A093(PR #539), A098(PR #405), A099(PR #406/467), A101(PR #406/467), A103(PR #386/395/404), A106(PR #406/467), A111(PR #539), A116(PR #411), A117(PR #406/467/478), A121(PR #328/477), A123(PR #539), A133(PR #405), A134(PR #448), A139(PR #497), A140(PR #467/477/505), A143(PR #327/388/389), A155(PR #406/467/478), A165(PR #502), B001(PR #328), B006(PR #414/477), B010(PR #358/478), B017(PR #477), B025(PR #502), B031(PR #506), B047(PR #477), B050(PR #412/477), B051(PR #477), B054(PR #538), B058(PR #478), B059(PR #478), B060(PR #477), B061(PR #328/412), B063(PR #477), B064(PR #389/405), B102(PR #422), B103(PR #502), B114(PR #405), B116(PR #502), B117(PR #538), B121(PR #389/405/422), B122(PR #414/478/505), B142(PR #478), B144(PR #414/478), B151(PR #538), B155(PR #502), B160(PR #538), C004(PR #406/477), C005(PR #406/477), C006(PR #406/480), C007(PR #406), C026(PR #502), C030(PR #491), C031(PR #480), C033(PR #480), C059(PR #546), C067(PR #405), C068(PR #406), C074(PR #321), C076(PR #321/389/406/422/491), C077(PR #321), C078(PR #321), C079(PR #321), C083(PR #389/391/406/491), C086(PR #502), C106(PR #321/328/389/406/422/477/491), C111(PR #321/328/389/406/422/477/491), C116(PR #321/328/332/340/344/389/406/422/477/491), C118(PR #321), C141(PR #388/389/405/411/422), C147(PR #389/391/406/422/477/491), D002(PR #497), D003(PR #497), D004(PR #414), D005(PR #406/414/477), D015(PR #539), D034(PR #491), D038(PR #486), D060(PR #506), D061(PR #389/405), D062(PR #502), D100(PR #406), D105(PR #406), D109(PR #328/406/428/477), D117(PR #502), E001(PR #538), E034(PR #467), E035(PR #467), E049(PR #539), E050(PR #467), E052(PR #539), E061(PR #548), E077(PR #482), E082(PR #502), E098(PR #327/328/332/344), E099(PR #327/328/332/344), E100(PR #327/328/332/344), E101(PR #327/328/332/344), E107(PR #406/422/467/480), E111(PR #328/406/422/467/538), E113(PR #406/422/467), E117(PR #328/331/406/422/467), E118(PR #406/422/467), E124(PR #506), ﻿C111(PR #549)

## 4. 未解決の質問チェックリスト（推測実装しない）

### 4-1. 他プレイヤーのスペース使用に反応する効果（共通機構が未整備）

main の `dispatch_after_worker_any_player` と `AfterAnyWorkerGain` は「誰でも（自分含む）使用時に自分が得る」形で、
E066 の「他人が使ったときだけ」、E160 の「使った本人が得る」、C145 の「隣接スペースが埋まっているとき」、D160 の「その人の初手のとき」を表現できない。
拡張方針（受取人・他人限定・隣接条件・初手条件）は設計判断が必要なので、今回は実装せず質問として残す。

| ID | カード | 文献で確定した内容 | 残る論点 |
|---|---|---|---|
| E066 | 穀物小屋 | 他プレイヤーが森林を使用したとき、所有者は小麦1（自分の使用では発動しない。ソロ時のみ自分の使用で発動） | ソロ補正をどう表現するか |
| C145 | 森林評論家 | 森/林が埋まっている状態で、他方のスペースを誰かが使ったら所有者は葦1 | 「隣接スペース」の対応表と、所有者自身の使用を含むか |
| E160 | 海藻集め | 他プレイヤーが漁場を使用したら、**そのプレイヤー**が食料1、所有者が野菜1 | 受取人が「行為者」になる新語彙が必要 |
| D160 | 助産師 | 他プレイヤーがそのラウンド最初の手番で家族を増やしたら所有者は小麦1 | 「初手」判定をどこで持つか |

文献: agricola.cloudfree.jp の各カードページ（E066 p=2687 / C145 p=2944 / E160 p=2593 / D160 p=2761）を日本語で要約したもの。

### 4-2. 今回の一群の周辺で残した判断

- C020 もぐら鋤: 印刷条件「ラウンド9以降にしか出せない」に対応するプレイ条件語彙が無いため未実装（仕様JSONも `needs_resolution`）。
- E017 地ならし鋤: 「畑2に置き換え（＝追加1）」に加えて「播種時に各畑へ置く数を1減らす」副作用があり、播種側の変更が必要なため未実装。
- D019 粉砕鋤: 支払った粘土を採取スペースへ戻す処理（累積への加算）が必要なため未実装。
- C019 耕運鋤: カード上に畑タイルを4枚置く機構（カード上スタック）が必要なため未実装。
- B090/B091/A091/E019 はすべて「任意」。空選択で辞退でき、辞退時はコストも発生しない（テストで担保）。

## 5. テスト

- `tests/ch03_optional_plow_cards.rs`: 9件（登録・形状、各カードの発動/不発動、コストが承諾時のみ引かれること、辞退で何も起きないこと、繰り返し発動）
- 既存の `tests/ch03_afterworker_space_cards.rs` 45件（A018 の回帰含む）と `verified_band_b_tests` 22件が緑

## 6. 現在地

- 実装・テスト・仕様JSONの `implementation_status` 更新まで完了。
- 次の候補: 4-1 の他プレイヤー反応系（受取人語彙の設計から）。
