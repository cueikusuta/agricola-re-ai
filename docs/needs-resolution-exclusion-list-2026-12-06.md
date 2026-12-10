# 未確定（`needs_resolution`）カード対象外一覧（エンジン基盤・語彙不足による分類）

- 集計日: 2026-12-06（`main` コミット `cb95acf` 時点）
- 母集団: 台帳（`data/bga-card-base-ledger.csv`）で `implementation_status == "not_started"` かつ仕様JSON（`data/bga-card-specs/`）で `review.status == "needs_resolution"` の **308枚**（全 `needs_resolution` 323枚のうち台帳 `implemented` の15枚 `A020/C058/C111/D050/D100/D140/D143/D146/D164/E055/E059/E067/E111/E116/E155` は未着手母集団外）
- 今回の確定対象（効果の解釈のみで停止していたカード）: **2枚**（`B131` 装備品揃え、`D107` 釣鐘鋳造師）→ 本PRで一次出典照合のうえ `bga_checked` へ更新済み（詳細は `docs/rule-decisions.md` 2026-12-06 節を参照）。
- 今回の対象外（エンジン基盤・語彙不足により停止しているカード）: **306枚**（本一覧の対象。1枚のカードが複数の基盤不足にまたがる場合は該当するすべての区分に掲出）。
- 進行中PR・Hermes束・PR #704 との非重複: 既存オープンPR（基盤PR `#660`/`#661`/`#662`/`#681`/`#682`/`#726`、Hermes束PR、台帳同期PR `#704` 等）が触っているカードには本PRでは一切触れていない。該当PR番号は参考として各行に付記する。
- 特記（`B043` 料理店・`B048` 森の石）: 効果解釈は確定済みだが、プレイコストに OR 選択を含むため、`docs/bga-card-effect-vocabulary.md` §V08-3（PR #723）の fail-closed 規定（Rust エンジン実装 PR #662 と回帰テストのマージまで `bga_checked` へ昇格させない）に従い `V08_PLAY_COST` 対象外として維持している。

## 1. 不足している基盤・語彙の種類別サマリー

| 区分ID | 不足している基盤・語彙の種類 | 該当枚数 | 主な不足理由 |
|---|---|---:|---|
| `V01_TRIGGER_PHASE` | トリガー・フェイズ境界・頻度制限の不足 | 119 | 収穫フェイズ内部（畑フェイズ後・給餌開始/終了・繁殖フェイズ・最終収穫直前）、手番終了・帰宅後・人物配置前・職業コスト支払い時、他プレイヤー行動・改築・進歩・累積取得トリガー、および `once_per_work_phase` 等の頻度制限が現行語彙・エンジンに未整備。 |
| `V02_PREDICATE_EXPR` | 条件述語・カウント源・数量式の不足 | 116 | ラウンド上限/一致比較（`round_lte`/`round_is`）、残ステージ数、家族人数・未配置人物・ラウンド内配置順（1/2/3人目）、小進歩のみ/大進歩のみ/パン焼き進歩判定、資源上限（`resource_at_most`）、イベント単位の建設/取得数、他プレイヤー比較・ゲーム履歴参照が未整備。 |
| `V03_SPACE_ACCUM` | アクションスペース識別・累積スペース参照・スペース間移動 | 49 | アクションスペース正規ID・カテゴリ判定（最新公開カード・R8-11帯・対になるスペースの他方）、累積在庫数参照・スペース間比較・盤面木材ゼロ判定、累積スペースへの品物追加/返却/移動が未整備。 |
| `V04_COST_EXCHANGE` | 割引・コスト置換・多段/可変レート交換・調理/パン焼き拡張 | 39 | 建設/改築/進歩のコスト上書き・上限付き資材置換・スコープ指定割引、共有上限付き複数レート交換、調理・パン焼き倍率上書き、多選択購入操作が未整備。 |
| `V05_ACTION_TURN_FLOW` | アクション置換・追加配置・人物帰還・手番構造変更・フェイズスキップ・禁止制約 | 39 | アクション置換、連続/同時配置・隣人限定占有無視、配置済み人物の帰還・再配置、増員人物の同ラウンド行動、人物なしアクション、手番/収穫スキップ、職業/家族増加/資源破棄禁止制約が未整備。 |
| `V06_SCORING` | 最終得点計算の拡張 | 33 | 最多タイ全員ボーナス（`all_tied_most`）、単独最多ボーナス、0.5点切り上げ端数計算、畑ごとの閾値得点、人数別閾値、カテゴリ最大4点到達数、未使用マス減点免除、家族点上書きが未整備。 |
| `V07_CARD_STORAGE` | カード上への品物・家畜・部屋・畑・人物の保管と操作 | 35 | カード上への動的品物蓄積・部分取り出し・補充・ユニーク種別制約・順序付きスタック消費、牧場ではないカード上家畜収容、カード上への石部屋/畑タイル/人物保管が未整備。 |
| `V08_PLAY_COST` | プレイコストの拡張（ORコスト・動的コスト・非資源コスト） | 26 | OR選択コスト、ラウンド/家族数/残収穫数依存の動的コスト、非資源コスト（進歩/厩返却・柵支払い・家畜返却/調理）。※語彙自体は PR #723 で追加済みだが、§V08-3 の fail-closed 規定により Rust エンジン実装（PR #662）と回帰テストのマージまで `bga_checked` へ昇格不可。 |
| `V09_ROUND_RESERVATION` | 予約配置（未来ラウンドスペース配置）と遅延発動のバリエーション | 24 | 相対オフセット（`current+k`）・固定残ラウンド・交互列・任意未来ラウンド選択・14超規則、未来ラウンドへの人物/畑タイル/石部屋マーカー配置、R14早期公開が未整備。 |
| `V10_ANYTIME_FREE_ACTION` | 「いつでも（anytime）」トリガーとフリーアクション受付窓 | 22 | `anytime` / 各ラウンドいつでも1回のフリーアクション受付窓、手番境界・連続実行・取消禁止境界・再演ハッシュ契約が未整備。 |
| `V11_FARM_GEOMETRY_OPS` | 農場幾何・畑上特殊操作・任意繁殖 | 22 | 直交隣接・Z/L字形状・家隣接未使用マス・部屋間ギャップ収容、畑上特殊操作（空畑食料配置・残1品破棄播種・畑を減らさず収穫・即時種まき義務）、非繁殖フェイズ任意繁殖、大進歩交換、居住枠付与、物乞いカード直接取得が未整備。 |
| `V12_INTERACTION` | 他プレイヤーへの課税・資源移転・行動者/影響者ターゲット | 11 | 他プレイヤーのスペース利用時課税（支払不能時使用不可）、行動者（`acting_player`）への直接付与/移転、`decision_owner: affected_player` の独立選択解決順序が未整備。 |
| `V13_CARD_ACTION_SPACE` | カード自体のアクションスペース化 | 10 | 全員利用可能な公開アクションスペース、所有者専用の個人アクションスペース（ラウンド帯分岐・複合アクション付き）、個人累積スペースの動的生成が未整備。 |
| `V14_CARD_AS_FIELD` | カード自体の畑化（特殊作物畑・カード畑収穫フック） | 8 | 小進歩カードの仮想畑化（特定作物専用・木材/石材播種・畑1扱い/播種3扱い）およびカード畑からの収穫・最終品物除去フックが未整備。 |

## 2. 基盤・語彙の種類別 対象外カード一覧（理由つき）

### V01_TRIGGER_PHASE: トリガー・フェイズ境界・頻度制限の不足（119枚）

- **対象外理由**: 収穫フェイズ内部（畑フェイズ後・給餌開始/終了・繁殖フェイズ・最終収穫直前）、手番終了・帰宅後・人物配置前・職業コスト支払い時、他プレイヤー行動・改築・進歩・累積取得トリガー、および `once_per_work_phase` 等の頻度制限が現行語彙・エンジンに未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `A060` | 東洋かまど / Oriental Fireplace | #662 | play.cost: cost is "return かまど or 調理場" not a standard resource cost; exact exchange timing and supply-return rules need formalization / effects: multi-type c... |
| `B011` | 畝 / Feedyard | — | effects[0].steps[0].operation: exact mechanics of livestock placement on card and capacity tracking need formalization / effects[0].steps[0].params: food gai... |
| `B014` | 鷹の塔 / Hawktower | #660, #661 | effects[0].steps[0].operation: round 12 delayed trigger and conditional free build need formalization / prerequisites[0]: round_lte predicate needs implement... |
| `B015` | 工作台 / Carpenter's Bench | — | effects[1].trigger: on_use_wood_accumulation needs formal trigger definition / effects[1].steps[0].operation: building pasture with only newly gained wood ne... |
| `B026` | 耕地の垣根 / Agrarian Fences | — | effects[0].trigger: on_use_grain_utilization needs formal trigger definition / effects[0].steps[0].operation: action substitution mechanic needs formalization |
| `B027` | 工具箱 / Toolbox | — | effects[0].trigger: on_build_room_stable_fence needs formal trigger definition / effects[0].steps[0].operation: delayed major improvement build at turn end n... |
| `B028` | 林学教育 / Forestry Studies | — | effects[0].trigger: on_use_forest_accumulation needs formal trigger definition / effects[0].steps[0].operation: returning resources to accumulation space and... |
| `B029` | 料理教室 / Cookery Lesson | #726 | effects[0].trigger: on_use_lesson_and_major_improvement needs formal trigger definition (detecting Lesson + pot-symbol major improvement in same turn) / effe... |
| `B030` | 棒杭柵 / Wood Palisades | #671 | effects[0].trigger: on_build_fence needs formal trigger definition / effects[0].steps[0].operation: wood-for-fence substitution and bonus point tracking need... |
| `B032` | 煮沸釜 / Kettle | — | effects[0].trigger: any_time needs formal trigger definition / effects[0].steps[0].operation: multi-tier exchange (1/3/5 grain -> different food/points) need... |
| `B034` | 特別な餌 / Special Food | #661 | prerequisites[0]: no_livestock predicate needs implementation / effects[0].trigger: first_time_all_livestock_fed_from_accumulation needs formal trigger defin... |
| `B039` | 機織り機 / Loom | #726 | prerequisites[0]: occupation_count_gte predicate needs implementation / effects[0].trigger: each_field_phase needs formal trigger definition / effects[0].ste... |
| `B124` | 整地人 / Trimmer | #661 | effects.0.frequency: the wiki caps the effect at once per work phase; no established frequency token expresses a once-per-work-phase cap (established: every_... |
| `C018` | 回転鋤 / Roll-Over Plow | #681 | effects[0].trigger: 'anytime' (いつでも) trigger not in vocabulary; free-action API for hand-boundary, consecutive execution, cancellation, replay hash undefined |
| `C051` | 漁網 / Fishing Net | #661 | effects[0].steps[0].params.kind: 'tax_space_use' operation kind not in vocabulary / effects[0].notes: returning-home-phase refill (帰宅フェイズ補充) not expressible ... |
| `C053` | 三つ足やかん / Gypsy's Crock | #661 | effects[0].trigger: 'after_cooking_conversion' trigger not in vocabulary / effects[0].conditions[0].predicate: 'cooking_conversion_goods' predicate not in vo... |
| `C054` | 露店 / Market Stall | #661, #662 | play.cost: stable return (厩ひとつ) not expressible in standard cost vocabulary / effects[0].trigger: 'after_field_phase' (各収穫の畑フェイズの後) not in vocabulary; modele... |
| `C057` | 生野菜 / Crudite | #681 | effects[1].trigger: 'anytime' (いつでも) trigger not in vocabulary; free-action API for hand-boundary, consecutive execution, cancellation, replay hash undefined |
| `C060` | 陶工の小窯 / Small Potter's Oven | #662 | play.prerequisites: the wiki requires returning the Clay Oven or Stone Oven major improvement; 'return an owned major improvement' has no established prerequ... |
| `C069` | 区画整理 / Land Consolidation | #681 | effects.0.timing: いつでも (at any time) exceeds the established trigger vocabulary; execution windows and replay ordering are not specified (same class as C018/... |
| `C071` | 液体肥料 / Slurry | #473, #661 | effects[0].trigger: the breeding phase of a harvest is not an event in the trigger vocabulary (wiki: 各収穫の繁殖フェイズに) / effects[0].conditions: '2 種類以上の家畜を繁殖させた' ... |
| `C075` | 薪 / Firewood | #473, #661 | effects[0].trigger: a per-round returning-home placement of exactly 1 wood is not represented by any existing spec combination (stack_goods_on_card needs a f... |
| `C081` | 資源拠点 / Material Hub | #473, #661 | effects[0].steps: material markers stacked on this card have no vocabulary representation (stack_goods_on_card needs a fixed goods list) / effects[1].trigger... |
| `C087` | 左官屋 / Mason | #473 | effects[0].steps: a stone room carried on the card (このカードの上に石の部屋1を置く) has no vocabulary representation / effects[1].trigger: 'any time' (いつでも) triggers are u... |
| `C094` | 厩掃除人 / Stable Cleaner | #681 | effects[0].trigger: いつでも (at any time) exceeds the established trigger vocabulary; execution window, chaining, cancellation and replay hashing are undefined ... |
| `C101` | 屋台の所有者 / Stall Holder | — | effects[0].trigger: 'once per round at any time' is not in the trigger vocabulary; modeled as passive with frequency once_per_round (same gap as C009/C018) /... |
| `C108` | 居候 / Layabout | #681 | effects: 「次の収穫をスキップする（その収穫では給餌も不要）」を表す既存の trigger/operation 語彙がない。フェイズ全体のスキップはゲーム状態の大変更であり E058 と同様に formal engine definition が必要。語彙運用規則5に従い effects: null のま... |
| `C110` | 自家醸造師 / Home Brewer | #661 | effects.0.trigger: 「各収穫の畑フェイズの後」を表す trigger は語彙外（doc で after_field_phase は使用禁止、C054 と同一状況）。C054 の先例に従い harvest_feeding で近似し、phase 確定まで未解決 |
| `C115` | 種まき人 / Sower | #661 | effects.0.conditions: 「大進歩を建設したとき」に絞る既存 predicate がない（after_improvement は大小両進歩で発火）。raw_text で保持し未解決 / effects.1 (削除): 葦がカード上に蓄積し、いつでも供給へ移動または「種まき」アクションと交換可能。... |
| `C120` | 農作業従事者 / Agricultural Labourer | — | effects.0.modeling: カード上に8レンガを蓄積するモデリング未確定 / effects.1 (削除): 小麦獲得時のトリガー粒度（1粒ごと vs バッチ）とカード上在庫からの取り出し上限。「小麦を獲得するたび」に発火する既存 trigger がなく effect を削除し未解決 |
| `C124` | 石材輸入業者 / Stone Importer | — | effects: harvest breeding-phase trigger and harvest-ordinal cost table (2/2/3/3/4/1 food for 2 stone in harvests 1-6, once per harvest) lack vocabulary in do... |
| `C130` | 郊外指導者 / Outskirts Director | — | effects: placing 2 reed from general supply onto the other space of Grove/Hollow pair and immediately placing another person lacks inter-space placement oper... |
| `C132` | こけら葺き職人 / Timber Shingle Maker | #671 | effects: placing up to 1 wood from personal supply onto each room during stone renovation and scoring 1 pt per such wood lacks room-stored-resource vocabular... |
| `C139` | 籠造りの妻 / Basketmaker's Wife | — | effects.1.timing: the at-any-time reed-to-food conversion exceeds the established trigger vocabulary; execution windows and replay ordering are not specified... |
| `C148` | 泥だらけの入居者 / Mud Wallower | — | effects.0.predicate: is_cumulative_space is generalized from the space-name/resource-scoped precedents (B092/B108) to any accumulation space; the generalized... |
| `C149` | 資材再生業者 / Resource Recycler | #661 | effects.0.renovation_to_stone: observing that another player renovated to stone needs the room type of another player's renovation event; room_type_is (B111)... |
| `C153` | 原型製作者 / Pattern Maker | — | effects: trigger 'other player renovates' (after_renovation + other_player_only) for exchanging exactly 2 wood -> 1 grain + 1 food + 1 bonus point is not in ... |
| `C155` | 食料供給人 / Food Distributor | — | effects.1.vocabulary: rule semantics are resolved from official sources (Round 1-14 action space cards occupied by any player, counted per card at returning ... |
| `C158` | 森林活動家 / Forest Campaigner | — | effects: trigger 'before_person_placement' and board-wide sum predicate 'total wood across all accumulation spaces >= 8' are not in docs/bga-card-effect-voca... |
| `C160` | 先行騎手 / Outrider | — | effects: predicate 'is_most_recently_revealed_action_space' (before using the newest round card) is not registered in docs/bga-card-effect-vocabulary.md (sam... |
| `C163` | 素材運び / Material Deliveryman | — | effects: predicate 'any player takes 5/6/7/8+ goods from an accumulation space' with positional 1 wood/clay/reed/stone reward is not in docs/bga-card-effect-... |
| `C167` | 家畜買い取り人 / Cattle Buyer | — | effects: reaction to other player using Fencing space with 3-way choice purchase (1/2/2 food -> 1 sheep/wild boar/cattle) lacks buy_animal-on-other-player-sp... |
| `D014` | ハンマー破砕機 / Hammer Crusher | — | effects: 語彙・基盤不足 — 石の家への改築直前トリガー（before_renovation_to_stone）と、同イベント内での追加の部屋建設アクション付与（extra_room_build_action）が語彙・エンジンに未定義 |
| `D018` | 蒸気鋤 / Steam Plow | — | effects: "帰宅フェイズの直後に、木材2と食料1を払って、人物を配置せずにアクションスペース農地を使用できる" - trigger timing (after return-home phase) and grant of plow-field without person need definition... |
| `D023` | 開拓者の魂 / Pioneering Spirit | — | effects: 語彙・基盤不足 — 所有者専用アクションスペース（owner_only_action_space）の動的生成およびラウンド帯別効果（R3-5: 改築、R6-8: 野菜/猪/牛1）が語彙・エンジンに未定義 |
| `D027` | 再教育 / Retraining | — | effects: 語彙・基盤不足 — 改築した手番終了トリガー（end_of_renovation_turn）および所有大進歩の交換操作（exchange_major_improvement: 家具製作所→製陶所 / 製陶所→カゴ製作所）が語彙・エンジンに未定義 |
| `D042` | 教育手当 / Education Bonus | — | effects: 語彙・基盤不足 — プレイした職業の累計順位（1〜6枚目）に応じた個別報酬付与（特に6枚目での畑1獲得）と非遡及カウンタが語彙・エンジンに未定義 |
| `D049` | 本棚 / Bookshelf | — | effects: 語彙・基盤不足 — 職業プレイのコスト支払い直前トリガー（before_occupation_cost_payment）が語彙・エンジンに未定義 |
| `D058` | 種子散布機 / Gritter | — | effects: 語彙・基盤不足 — 野菜を種まきしたアクション終了時トリガー（end_of_vegetable_sow_action）と新規畑を含む野菜畑数参照が語彙・エンジンに未定義 |
| `D070` | わら肥料 / Straw Manure | #661 | effects[0].steps[0].params.options[0].effect: add_good_to_single_crop_type_fields with max_fields=2 needs vocabulary confirmation / effects[0].trigger: harve... |
| `D071` | 植え替え / Changeover | #661 | effects[0].conditions: predicate for 'field with exactly 1 good after harvest' not in vocabulary / effects[0].steps[0].params.options[0].effect: compound ope... |
| `D074` | 王家の木材 / Royal Wood | #662 | effects[0].steps[0].params.scope: 'farm_expansion_and_improvements' not in vocabulary - needs formal definition / effects[0].steps[0].params.per: discount pe... |
| `D076` | 生活保護 / Social Benefits | #661 | effects[0].conditions: 'food count = 0 after feeding phase' needs precise timing - after_harvest vs dedicated feeding_end trigger / effects[0].conditions: re... |
| `D077` | 再生レンガ / Recycled Brick | #661 | effects[0].conditions: any_player for '誰か（自分を含む）' needs confirmation / effects[0].steps[0].params.amount: count of 'rooms newly renovated this event' not in ... |
| `D080` | レンガハンマー / Brick Hammer | #661, #662 | play.cost: OR cost (wood 1 / food 1) needs formal representation in cost array / effects[0].conditions: predicate for 'improvement costs 2+ clay' not in voca... |
| `D082` | 狩りの記念品 / Hunting Trophy | — | play.cost: 語彙・基盤不足 — ORコスト（猪1をストックに返す OR 調理して食料にする）の表現が語彙に未定義 / effects: 語彙・基盤不足 — 改築時の進歩コスト置換（建設資材各1→レンガ代替）および農場再開発時の柵コスト置換（木材軽減）のコスト置換語彙が未定義 |
| `D085` | 読書家 / Reader | #661 | effects[0].conditions: occupation_count min=6 for '職業が6枚' - draft variant 7枚 is separate flag / effects[0].steps[0].params.kind: grant_residence_slot not in ... |
| `D087` | 建築士 / Master Builder | #661 | effects[0].conditions: room_count_in for '家が5部屋以上になったら' - needs >= 5 not exactly 5 / effects[0].steps[0].params.kind: grant_action with once_per_game and fre... |
| `D089` | 厩番 / Stablehand | — | effects: 語彙・基盤不足 — 柵建設イベント終了トリガー（after_fence_build_action）および木材コスト0の厩建設（build_stable wood_cost=0）の標準語彙化が未完了 |
| `D092` | 児童相談員 / Child Ombudsman | — | effects[0].steps[0]: allow_family_member_to_act の詳細仕様（食料支払い窓・新生児状態・同ラウンド内の他人物行動との整合）が未確定 / effects[0].trigger: after_worker_space で「人物のアクション終了時」をどう表現するか（人物単位... |
| `D093` | 羊調査員 / Sheep Inspector | #661 | effects[0].steps[0].params.kind=other: return_placed_person_home の詳細仕様（対象人物の選択制約・同一人物の複数回使用可否・コスト支払い不可時の挙動）が未確定 / effects[0].trigger: after_work_phase で『各労働フ... |
| `D097` | 無心する学生 / Begging Student | — | effects: 語彙・基盤不足 — プレイ時の物乞いカード1枚獲得（gain_begging_card）および各収穫開始時に手札から職業コストなしで職業1枚プレイ（play_occupation_without_cost）が語彙・エンジンに未定義 |
| `D098` | 交渉使節 / Transactor | #661 | effects[0].trigger: before_final_harvest は語彙に無い。round_number=14 かつ after_harvest 直前のタイミングをどう表現するか / effects[0].steps[0].params.kind=other: take_from_accumula... |
| `D102` | 厩の見本作り / Sample Stable Maker | #661, #662 | effects[0].trigger: returning_home_phase は語彙に追加されたが、『各帰宅フェイズの開始時』の正確なタイミング（収穫のないラウンドも含むか、人物帰還前か後か） / effects[0].steps[0].params.kind=other: return_stable_for... |
| `D106` | ウイスキー蒸留者 / Whisky Distiller | #660 | effects: anytime trigger window undefined (free action API not specified); classification stage 4 P7 round reservation + start of round gain |
| `D114` | 種商人 / Seed Trader | — | effects: anytime free action trigger window undefined (like A071/D106); on_play stacking goods on card expressible but anytime purchase requires free action ... |
| `D115` | 飼い葉の栽培人 / Fodder Planter | #661 | effects: baby_animals_gained count source not in vocabulary; breeding phase trigger timing (part of harvest_start); field_constraint 'exactly_one_empty_field... |
| `D119` | 森の労役者 / Wood Barterer | #662 | effects: exchange up to 2 wood for reed 1:1 with variable amount based on available wood not fully expressible; before_worker_space timing with choice |
| `D123` | 改築準備 / Renovation Preparer | — | effects: trigger on room build (wood vs brick) with different rewards needs conditional step formalization / effects: 'per room' scaling for multi-room build... |
| `D126` | 畑の耕作者 / Field Cultivator | — | effects: stateful stack of 7 specific goods with ordered consumption needs persistent card-state formalization / effects: triggers only on field-tile harvest... |
| `D127` | 稼ぎ頭 / Hardworking Man | — | effects: card becomes exclusive action space with compound action (3 actions in one) needs action-space formalization / effects: condition 'every other playe... |
| `D128` | 建設の獅子 / Building Tycoon | #726 | effects: reaction to opponent's build with immediate build action needs trigger formalization / effects: payment to specific player (not supply) and 'exactly... |
| `D129` | 材木の名手 / Lumber Virtuoso | — | effects: harvest-time trigger with stock wood condition and discard-down-to-5 needs precise timing and resource manipulation / effects: choice between Build ... |
| `D130` | 日曜大工 / Recreational Carpenter | #679 | effects: end-of-work-phase trigger with negative condition (did not use Meeting Place) needs phase timing formalization / effects: 'without placing a person'... |
| `D133` | ビール露店経営者 / Beer Tent Operator | — | effects: feeding-phase conversion with specific resource costs (1 wood + 1 grain) for 1 VP + 2 food needs phase-scoped action formalization / effects: 'use t... |
| `D134` | 牡蠣食べ / Oyster Eater | — | effects: trigger on any player's use of Fishing space (not just owner) needs trigger scope clarification / effects: mandatory skip of next person placement w... |
| `D139` | 議長 / Chairman | #726 | effects: 語彙・基盤不足 — 他プレイヤーの会合場所使用のアクション解決前トリガー（before_other_player_worker_space）および双方同時食料1獲得が語彙・エンジンに未定義 |
| `D142` | じゃがいも植え / Potato Planter | #661, #679 | effects[0].trigger: end_of_work_phase needs to be in vocabulary and precisely timed / effects[0].conditions: occupies_accumulation_space and accumulation_spa... |
| `D144` | 水辺の労働者 / Water Worker | — | effects: 語彙・基盤不足 — 漁および隣接3スペース（葦原・日雇い労働者・ラウンド4のアクションスペースカード）を判定する述語（round_4_action_space_card）が語彙に未定義 |
| `D147` | 罠づくり / Trap Builder | — | effects: 語彙・基盤不足 — 日雇い労働者使用時に次3ラウンドスペースへ（食料1・食料1・猪1）を予約配置する操作（schedule_future_round_resources）が語彙・エンジンに未定義 |
| `D152` | パトロン / Patron | — | effects: 語彙・基盤不足 — 以降の任意の職業プレイ時のコスト支払い直前トリガー（before_occupation_cost_payment）が語彙・エンジンに未定義 |
| `D153` | 裕福な男 / Wealthy Man | #726 | effects: 語彙・基盤不足 — 第1〜6収穫開始時に収穫番号以上の小麦畑数（grain_field_count >= harvest_index）を判定しボーナス1点を得る語彙・エンジンが未定義 |
| `D155` | 黒檀細工職人 / Ebonist | — | effects: 語彙・基盤不足 — 各収穫に1回までの任意変換（once_per_harvest: 1木→1食料+1小麦）が語彙・エンジンに未定義 |
| `D157` | パーティー主催者 / Party Organizer | #726 | effects: 語彙・基盤不足 — 他プレイヤーが次に5人目に到達した際の1回限りトリガー（+8食料）および終了時の単独5人条件（sole_5_people -> +3点）が語彙・エンジンに未定義 |
| `D160` | 助産師 / Midwife | — | effects: 語彙・基盤不足 — 他プレイヤーの「1人目の人物」による家族を増やすアクション使用トリガー（other_player_first_worker_family_growth）が語彙・エンジンに未定義 |
| `D161` | キャベツ買い / Cabbage Buyer | — | effects: 語彙・基盤不足 — いずれかのプレイヤーの「改築＋同時進歩建設（なし/小進歩/大進歩）」種別に応じた野菜購入価格変動（3/2/1食料）トリガーが語彙・エンジンに未定義 |
| `D163` | 旅する壁職人 / Journeyman Bricklayer | — | effects: 語彙・基盤不足 — 他プレイヤーの石の家への改築または石の部屋建設トリガー（other_player_stone_renovation_or_room）が語彙・エンジンに未定義 |
| `D166` | 厩の乳搾り / Stable Milker | — | effects: 語彙・基盤不足 — 同一手番中に厩を2つ以上建設した条件トリガー（stables_built_this_turn >= 2）が語彙・エンジンに未定義 |
| `D168` | 家畜の世話人 / Stockman | — | effects: 語彙・基盤不足 — プレイ後の非遡及な2/3/4つ目の厩建設イベント順序トリガー（nth_stable_built: 2->cattle, 3->boar, 4->sheep）が語彙・エンジンに未定義 |
| `E022` | ゲストルーム / Guest Room | — | effects.1.timing: the card is usable once per round at any time, which the trigger vocabulary cannot express; modeled as a round-end action |
| `E052` | 小部屋 / Cubbyhole | #661 | effect: '食料供給フェイズのはじめに、このカードに置かれたものと同じ数の食料を得る' — the feeding-phase gain is a second trigger not fully captured in a single effect entry / effect: food placem... |
| `E053` | ボアスピア / Boar Spear | #661 | predicate 'animal_is' and 'not_harvest_breeding' need formal definitions / effect: '収穫の繁殖フェイズ以外で猪を得るたび' — needs to distinguish harvest breeding phase from ot... |
| `E056` | ローマ土器 / Roman Pot | #661 | trigger 'round_start' with condition 'own_placement_index_this_round' - needs formal definition of turn order check / resource 'food' on card itself needs en... |
| `E057` | チーズフォンデュ / Cheese Fondue | — | predicate 'grain_converted_at_least' needs formal definition / wiki cost shows '1 レンガ' (brick) but ledger shows clay:1 - using clay:1 from ledger with altern... |
| `E058` | 昼どきのビール / Lunchtime Beer | #661 | operation 'skip_field_and_breeding_for_food' needs formal engine definition - skipping entire phases is a major game state change / effect says '各収穫の開始時に' - ... |
| `E060` | 軍手 / Working Gloves | #661, #662 | trigger 'pay_occupation_cost' needs formal definition with access to payment context / operation 'discount_cost' with substitution logic needs engine support... |
| `E062` | 発酵生地 / Sour Dough | #661 | trigger 'your_turn_in_work_phase' needs formal definition / predicate 'all_other_players_have_unplaced_people' needs formal definition - 'すべてのプレイヤーが配置していない人物... |
| `E063` | 鉄窯 / Iron Oven | #662 | trigger 'before_bake_bread' needs formal definition to intercept bake bread action / exchange operation replaces normal bake bread conversion - needs engine ... |
| `E064` | 簡易窯 / Simple Oven | #662 | trigger 'before_bake_bread' needs formal definition / exchange modifies bake bread action permanently while card is in play / cost: wiki '2 レンガ' (2 brick) vs... |
| `E066` | 穀物小屋 / Barn Shed | — | trigger 'other_player_action' with conditions needs formal definition / predicate 'action_space_is' and 'is_cumulative_space' need formal definitions / wiki:... |
| `E068` | サクランボ果樹園 / Cherry Orchard | #683, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition - this creates a virtual field on the card / trigger 'harvest_field_phase' w... |
| `E069` | スイカ畑 / Melon Patch | #683, #727, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition / trigger 'harvest_field_phase' with predicate 'harvested_last_vegetable' ne... |
| `E070` | 輪作畑 / Crop Rotation Field | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary; whether/how a minor improvement acts as a farmyard field is... |
| `E072` | アーティチョーク畑 / Artichoke Field | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary (BQ-7 / R-C1). Re-checked 2026-11-24: JA p=2681 + EN list co... |
| `E103` | 狼 / Wolf | #661 | effects[1].trigger: 'each time you get a good matching the top item' is a generic gain event, but the vocabulary only defines good-specific gain triggers (af... |
| `E109` | 編みひも作り / Braid Maker | — | effects: 語彙・基盤不足 — 各収穫に1回の変換（once_per_harvest: 1葦→2食料）および小進歩アクション経由での特定大進歩（カゴ製作所）の代替コスト建設（1葦+1石）が語彙・エンジンに未定義 |
| `E112` | 穀物泥棒 / Grain Thief | — | effects.0.trigger: exact trigger name for 'harvesting a grain field' not in vocabulary; 'harvest_field_phase' used provisionally / effects.0.conditions: pred... |
| `E114` | 物置小屋作り / Shed Builder | #661 | effects[0-3].conditions: predicate 'stable_number_built' is custom; engine must track ordinal stable count per player / effects[0-3].frequency: 'once_per_pla... |
| `E119` | 土地相続人 / Land Heir | #660, #661 | effects[0].conditions: predicate 'current_round_lte' is custom; engine must evaluate round number at play time / effects[0].steps[0].operation: 'other' with ... |
| `E120` | くず回収者 / Scrap Collector | #660 | effects[0].steps[0].operation: 'other' with 'place_alternating_on_next_round_spaces' is custom; engine must support placing alternating resources on sequenti... |
| `E140` | 荷馬車の運転手 / Carter | — | effects: 語彙・基盤不足 — プレイ翌ラウンド限定の持続効果（next_round_only）として、建築資材累積スペースから取った建築資材1個につき食料1を得る機構が語彙・エンジンに未定義 |
| `E143` | 炭鉱夫 / Hewer | #679 | effects: 語彙・基盤不足 — R3以降の労働フェイズ終了時に全レンガ累積スペースが未使用（all_clay_accum_unoccupied）なら石1・食料1を得るトリガーが語彙・エンジンに未定義 |
| `E144` | セールスマン / Wares Salesman | — | effects: 語彙・基盤不足 — いずれかのプレイヤーが「建築資材を食料に変換するカード」をプレイ/建設したトリガー（any_player_plays_building_resource_to_food_card）が語彙・エンジンに未定義 |
| `E146` | 転売人 / Reseller | — | effects: 語彙・基盤不足 — ゲーム中1回限り、直前にプレイ/建設した進歩の印刷コストと同量の資材を一般ストックから得る操作（refund_printed_cost_once_per_game）が語彙・エンジンに未定義 |
| `E147` | 家畜追い立て人 / Animal Driver | — | effects: 語彙・基盤不足 — 収穫開始時に柵内の厩数1/2/3以上に応じて単一段階で羊1/猪1/牛1を得る段階報酬が語彙・エンジンに未定義 |
| `E153` | 石の彫刻家 / Stone Sculptor | — | effects: 語彙・基盤不足 — 各収穫に1回限り石1→食料1＋ボーナス1点（once_per_harvest_exact_one）の複合変換操作が語彙・エンジンに未定義 |
| `E154` | 辺境伯 / Margrave | — | effects.0.conditions: the card reacts to renovations by every player ('あなたを含むプレイヤーが改築するたび'); after_renovation is documented for the owner's renovation only a... |
| `E156` | 粘土坑所有者 / Claypit Owner | — | effects.0.conditions: predicate 'improvement_cost_includes' has no precedent; identifying improvements whose printed cost includes clay (base cost vs alterna... |
| `E164` | 山の耕作者 / Mountain Plowman | — | effects: 語彙・基盤不足 — 耕作（plow）による畑タイル獲得のみに限定したトリガー（after_plow_field_only、非耕作の畑獲得は除外）の区別が語彙・エンジンに未定義 |

### V02_PREDICATE_EXPR: 条件述語・カウント源・数量式の不足（116枚）

- **対象外理由**: ラウンド上限/一致比較（`round_lte`/`round_is`）、残ステージ数、家族人数・未配置人物・ラウンド内配置順（1/2/3人目）、小進歩のみ/大進歩のみ/パン焼き進歩判定、資源上限（`resource_at_most`）、イベント単位の建設/取得数、他プレイヤー比較・ゲーム履歴参照が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B004` | 薪の山 / Wood Pile | #661 | person_on_accumulation_space の累積スペース別人数が PublicState に露出していない（Issue #347） |
| `B014` | 鷹の塔 / Hawktower | #660, #661 | effects[0].steps[0].operation: round 12 delayed trigger and conditional free build need formalization / prerequisites[0]: round_lte predicate needs implement... |
| `B022` | 旅行靴 / Walking Boots | #661 | prerequisites[0]: family_size_lte predicate needs implementation / effects[0].steps[1].operation: family_growth resource type needs definition |
| `B023` | 最終章 / Final Scenario | — | prerequisites[0]: round_lte predicate needs implementation / effects[0].steps[0].operation: round 14 action space reveal mechanic needs formalization |
| `B031` | 製陶所の敷地 / Pottery Yard | — | prerequisites[0]: has_pottery_or_upgrade predicate needs implementation / effects[0].steps[0].operation: adjacency check for 2+ unused farm spaces needs form... |
| `B034` | 特別な餌 / Special Food | #661 | prerequisites[0]: no_livestock predicate needs implementation / effects[0].trigger: first_time_all_livestock_fed_from_accumulation needs formal trigger defin... |
| `B038` | 建設予定地 / Future Building Site | #671 | prerequisites[0]: round_lte predicate needs implementation / effects[0].steps[0].operation: conditional farm space scoring (adjacent unused count as used whe... |
| `B039` | 機織り機 / Loom | #726 | prerequisites[0]: occupation_count_gte predicate needs implementation / effects[0].trigger: each_field_phase needs formal trigger definition / effects[0].ste... |
| `B052` | 成育農場 / Growing Farm | #661 | play.prerequisites: the wiki says 'pasture spaces >= completed rounds'; modeled as custom predicate 'pasture_spaces_at_least_completed_rounds' with no establ... |
| `B056` | 小川 / Brook | — | effects.0.conditions: identifying the dynamically shuffled Round 1 action space card by board position (alongside forest, clay_pit, reed_bank) has no establi... |
| `B136` | 執事 / House Steward | #726 | effects.1.award: the rule 'each player with the most rooms gets 3 bonus points' is a global scoring bonus to all tied players; no established gain_points tar... |
| `B139` | 森林科学者 / Forest Scientist | — | effects.0.condition: 'board_wood_empty' scope remains unresolved by primary FAQ; English wording says 'on the game board' (official Appendix p.3-4 defines ga... |
| `B140` | 農場労働者 / Farmyard Worker | #661, #679 | effects.0.condition: the wiki requires at least 1 new good placed on a farmyard space (sowing, animals from outside, etc., excluding animal moves); no establ... |
| `C003` | 馬車旅行 / Carriage Trip | #661 | play.prerequisites: unplaced-person requirement (未配置の人物1) not expressible in current vocabulary / effects[0].params.requires_unplaced_person: not in vocabulary |
| `C020` | もぐら鋤 / Mole Plow | #661 | play.prerequisites: round gate (round 9 or later) not expressible in current vocabulary; not enforced in prerequisites array |
| `C025` | 蒸気機械 / Steam Machine | — | effects[0]: 「労働フェイズで使った最後のアクションスペースが累積スペースなら」を判定する語彙（最終配置限定条件）が未確定（現行は worker_space_used(accumulation_any) + every_use）。また英語原文 "you can ... take" と日本語訳「アクション... |
| `C039` | アトリエボート / Studio Boat | — | effects[]: 「1〜3人プレイではこのカードを『小劇場』（『漁』と同じ効果）と見なす」追加アクションスペース化の効果が語彙未定義で未構造化（notes 記載のみ）。あわせて前提条件名が非標準の occupations_played_count になっている。 |
| `C053` | 三つ足やかん / Gypsy's Crock | #661 | effects[0].trigger: 'after_cooking_conversion' trigger not in vocabulary / effects[0].conditions[0].predicate: 'cooking_conversion_goods' predicate not in vo... |
| `C056` | 給餌柵 / Feed Fence | #661, #662 | effects[0].params: 'last stable' detection (no farmyard space remains / last in game) not in vocabulary / effects[1].params.kind: 'build_stable_alternate_cos... |
| `C060` | 陶工の小窯 / Small Potter's Oven | #662 | play.prerequisites: the wiki requires returning the Clay Oven or Stone Oven major improvement; 'return an owned major improvement' has no established prerequ... |
| `C071` | 液体肥料 / Slurry | #473, #661 | effects[0].trigger: the breeding phase of a harvest is not an event in the trigger vocabulary (wiki: 各収穫の繁殖フェイズに) / effects[0].conditions: '2 種類以上の家畜を繁殖させた' ... |
| `C081` | 資源拠点 / Material Hub | #473, #661 | effects[0].steps: material markers stacked on this card have no vocabulary representation (stack_goods_on_card needs a fixed goods list) / effects[1].trigger... |
| `C093` | 内地管理者 / Inner Districts Director | #661 | effects[0].steps[0].params: setting a stone from the general supply onto the other accumulation space has no established encoding (E166 provisional sibling m... |
| `C099` | ガーデンデザイナー / Garden Designer | #726 | effects[0].params.kind 'place_food_on_empty_fields': no vocabulary kind covers putting an arbitrary amount of food onto empty fields (place_food_on_card targ... |
| `C100` | 使用人頭 / Butler | #661 | effects[0].conditions[0]: 'played in round 11 or before' has no established predicate (vocabulary round_number supports n/min only; D099 uses max for an on-p... |
| `C101` | 屋台の所有者 / Stall Holder | — | effects[0].trigger: 'once per round at any time' is not in the trigger vocabulary; modeled as passive with frequency once_per_round (same gap as C009/C018) /... |
| `C104` | コレクター / Collector | — | effects[0].params.kind 'grant_private_action_space': an owner-only card action space has no established encoding (E161 and D023 stay needs_resolution for the... |
| `C115` | 種まき人 / Sower | #661 | effects.0.conditions: 「大進歩を建設したとき」に絞る既存 predicate がない（after_improvement は大小両進歩で発火）。raw_text で保持し未解決 / effects.1 (削除): 葦がカード上に蓄積し、いつでも供給へ移動または「種まき」アクションと交換可能。... |
| `C125` | 夜間労働者 / Nightworker | — | effects: before-work-phase extra placement trigger and 'building resource not in owner supply' predicate are not in docs/bga-card-effect-vocabulary.md (rule ... |
| `C127` | 愛人 / Lover | — | effects: dynamic food payment equal to complete rounds remaining (mandatory; card discarded if forced-play and unaffordable) lacks dynamic cost expression vo... |
| `C129` | 二人目の配偶者 / Second Spouse | — | effects: ignore_occupation restricted to 'first person another player placed on Urgent Wish for Children' lacks per-space occupant-count predicate (rule sema... |
| `C135` | 村長 / Constable | #695 | effects.1: global end-scoring award (+3 pts to each player with zero negative points including begging cards, negative printed VP, category negatives, unused... |
| `C136` | 牧場長 / Ranch Provost | #726 | effects.1: global end-scoring award (+3 pts to each player tied for highest single-pasture capacity) lacks all-players max-comparison target/predicate (rule ... |
| `C137` | 炭焼き / Charcoal Burner | — | effects.0.conditions: predicate filtering 'baking improvement' (any major or minor improvement with Bake Bread icon converting 1 grain -> >=2 food per Offici... |
| `C145` | 森林評論家 / Forest Reviewer | #661 | effects.0.pair_condition: 'while the other of the two is occupied' needs a relational occupancy predicate tied to the used space; space_occupied (A141) is ab... |
| `C148` | 泥だらけの入居者 / Mud Wallower | — | effects.0.predicate: is_cumulative_space is generalized from the space-name/resource-scoped precedents (B092/B108) to any accumulation space; the generalized... |
| `C149` | 資材再生業者 / Resource Recycler | #661 | effects.0.renovation_to_stone: observing that another player renovated to stone needs the room type of another player's renovation event; room_type_is (B111)... |
| `C150` | オウムブリーダー / Parrot Breeder | — | effects.0: predicate identifying 'action space just used by right neighbor on their turn' (excluding empty accumulation spaces) lacks turn-history vocabulary... |
| `C157` | 資源分析者 / Resource Analyzer | — | effects: trigger 'before_round_start' and cross-player comparison predicate 'strictly more of at least 2 building resource types than every other player' are... |
| `D001` | ジグザグ鍬 / Zigzag Harrow | — | effects: zigzag/L-shape field-placement condition (テトリスS/Z形) needs precise geometry formalization / effects[0].steps: plow_field amount and adjacency/scope p... |
| `D008` | シダの胞子 / Fern Seeds | #661 | effects: "この小麦はすぐにまかなければならない" - the immediate-sow obligation on the gained grain is a follow-up action that needs formalization / play.prerequisites: 空の畑1と栽培... |
| `D022` | 労働許可証 / Work Permit | #660, #661 | effects: "現在のラウンド数に持っている建設資材の数を加え、対応するラウンドにストックの人物を1人置く" - round+material arithmetic and future-round person placement need formalization / effects: whether ... |
| `D024` | 兄弟愛 / Brotherly Love | — | effects: 語彙・基盤不足 — 人物数ちょうど4人の継続条件（exact_people_count == 4）および3人目・4人目の同時配置・同一スペース配置許可（simultaneous_worker_placement / allow_same_space）が語彙・エンジンに未定義 |
| `D029` | 畜糞用くまで / Muck Rake | #726 | effects: "柵で囲われていない厩ちょうど1に羊ちょうど1" - unfenced-stable and exactly-1-animal conditions need formalization / effects: applies separately to boar and cattle in ot... |
| `D033` | 避暑地の別荘 / Summer House | #661 | effects: "石の家に住んでいれば" - stone-house condition needs formalization / effects: "家と縦横に隣接する未使用スペースそれぞれにつきボーナス2点" - adjacency and empty-space counting need geomet... |
| `D036` | 品種登録 / Breed Registry | #661, #671 | effects: "繁殖フェイズで得たものを除いて羊を2頭までしか得ておらず" - sheep-acquisition limit excluding breeding needs tracking across the whole game / effects: "ゲーム中羊を食料に換えていなければ" - no... |
| `D037` | 彫像 / Sculpture | — | play.prerequisites: 語彙・基盤不足 — 未使用農場スペース数 < 未プレイラウンド数（unused_farm_spaces < remaining_rounds）の比較述語が語彙に未定義 |
| `D039` | トリュフスライサー / Truffle Slicer | — | effects: 語彙・基盤不足 — 木材累積スペース使用＋猪所有条件での任意「食料1→ボーナス点1」変換操作（gain_bonus_points）が語彙に未定義 / play.prerequisites: 語彙不足 — ラウンド8以降（round_at_least: 8）の標準述語適用が必要 |
| `D048` | 市民のはりぼて / Civic Facade | — | effects: 語彙・基盤不足 — 手札の未プレイ職業枚数 > 未プレイ小進歩枚数（hand_occupation_count > hand_minor_improvement_count）の比較述語が語彙に未定義 |
| `D070` | わら肥料 / Straw Manure | #661 | effects[0].steps[0].params.options[0].effect: add_good_to_single_crop_type_fields with max_fields=2 needs vocabulary confirmation / effects[0].trigger: harve... |
| `D071` | 植え替え / Changeover | #661 | effects[0].conditions: predicate for 'field with exactly 1 good after harvest' not in vocabulary / effects[0].steps[0].params.options[0].effect: compound ope... |
| `D072` | 厩舎肥料 / Stable Manure | #661 | effects[0].steps[0].params.amount: count of stables as dynamic amount per harvest not fully formalized / effects[0].steps[0].params.good: 'any_harvested' mea... |
| `D076` | 生活保護 / Social Benefits | #661 | effects[0].conditions: 'food count = 0 after feeding phase' needs precise timing - after_harvest vs dedicated feeding_end trigger / effects[0].conditions: re... |
| `D077` | 再生レンガ / Recycled Brick | #661 | effects[0].conditions: any_player for '誰か（自分を含む）' needs confirmation / effects[0].steps[0].params.amount: count of 'rooms newly renovated this event' not in ... |
| `D080` | レンガハンマー / Brick Hammer | #661, #662 | play.cost: OR cost (wood 1 / food 1) needs formal representation in cost array / effects[0].conditions: predicate for 'improvement costs 2+ clay' not in voca... |
| `D085` | 読書家 / Reader | #661 | effects[0].conditions: occupation_count min=6 for '職業が6枚' - draft variant 7枚 is separate flag / effects[0].steps[0].params.kind: grant_residence_slot not in ... |
| `D086` | 羊仲介者 / Sheep Agent | — | effects[0].steps[0].params: capacity with scope='card' and per_type for sheep based on count of occupations that cannot hold animals - not in vocabulary / ef... |
| `D087` | 建築士 / Master Builder | #661 | effects[0].conditions: room_count_in for '家が5部屋以上になったら' - needs >= 5 not exactly 5 / effects[0].steps[0].params.kind: grant_action with once_per_game and fre... |
| `D094` | 恐妻家 / Henpecked Husband | #661 | effects[0].conditions: worker_on_space に 'second_person_this_round' という述語は語彙に無い。ラウンド内の行動順序（1人目/2人目）をどう判定するか / effects[0].steps[0].params.kind=other: place_un... |
| `D098` | 交渉使節 / Transactor | #661 | effects[0].trigger: before_final_harvest は語彙に無い。round_number=14 かつ after_harvest 直前のタイミングをどう表現するか / effects[0].steps[0].params.kind=other: take_from_accumula... |
| `D099` | 土器作り / Earthenware Potter | #726 | effects[0].steps[0].params.kind=other: stack_goods_on_card で『ラウンド4以前に出していれば』という条件を記録するマーカーの仕様 / effects[1].steps[0].params.points: custom threshold_table で人物... |
| `D110` | 養魚家 / Fish Farmer | #661 | effects: conditional thresholds per target space (Reed 1+, Clay 2+, Forest 3+) not fully expressible with single accumulation_at_least predicate; wiki descri... |
| `D111` | 内装業者 / Interior Decorator | #660 | effects: place_on_round_spaces rounds parameter - 'next 6 rounds' needs specific round number calculation (current_round+1 to current_round+6, clamped at 14)... |
| `D115` | 飼い葉の栽培人 / Fodder Planter | #661 | effects: baby_animals_gained count source not in vocabulary; breeding phase trigger timing (part of harvest_start); field_constraint 'exactly_one_empty_field... |
| `D126` | 畑の耕作者 / Field Cultivator | — | effects: stateful stack of 7 specific goods with ordered consumption needs persistent card-state formalization / effects: triggers only on field-tile harvest... |
| `D127` | 稼ぎ頭 / Hardworking Man | — | effects: card becomes exclusive action space with compound action (3 actions in one) needs action-space formalization / effects: condition 'every other playe... |
| `D135` | 園芸事務長 / Gardening Head Official | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多野菜畑タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `D136` | 家畜活動家 / Animal Activist | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多柵内厩タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `D137` | 交易教師 / Trade Teacher | — | effects: 語彙・基盤不足 — 授業使用後（自身のプレイ時除く）に異なる品物最大2種を指定価格（小麦/石/羊/猪=食料1、牛/野菜=食料2）で購入する多選択交換操作が語彙・エンジンに未定義 |
| `D138` | 動物好き / Pet Lover | — | effects: 語彙・基盤不足 — 家畜累積スペースに家畜がちょうど1頭ある条件での「スペース上の家畜を残したままストックから同種1頭＋食料3＋小麦1獲得」置換処理が語彙・エンジンに未定義 |
| `D139` | 議長 / Chairman | #726 | effects: 語彙・基盤不足 — 他プレイヤーの会合場所使用のアクション解決前トリガー（before_other_player_worker_space）および双方同時食料1獲得が語彙・エンジンに未定義 |
| `D142` | じゃがいも植え / Potato Planter | #661, #679 | effects[0].trigger: end_of_work_phase needs to be in vocabulary and precisely timed / effects[0].conditions: occupies_accumulation_space and accumulation_spa... |
| `D144` | 水辺の労働者 / Water Worker | — | effects: 語彙・基盤不足 — 漁および隣接3スペース（葦原・日雇い労働者・ラウンド4のアクションスペースカード）を判定する述語（round_4_action_space_card）が語彙に未定義 |
| `D145` | 屋根点検者 / Roof Examiner | — | effects: 語彙・基盤不足 — プレイ時の所有大進歩枚数1/2/3/4以上に応じた単一段階報酬テーブル（tiered_gain_by_count: 2/3/4/5葦）が語彙に未定義 |
| `D149` | 臨時労働者 / Casual Worker | — | effects: 語彙・基盤不足 — 他プレイヤーの石切り場使用時トリガーでの排他選択（食料1 OR 無料厩建設）が語彙・エンジンに未定義 |
| `D150` | 信仰深い配偶者 / Godly Spouse | #661 | effects[0].conditions: action_type and person_is_second_placed_this_round predicates need formalization / effects[0].steps[0].operation: return_person_to_hom... |
| `D151` | スピンドクター / Spin Doctor | — | effects: 語彙・基盤不足 — 小劇場使用直後に別の人物を任意アクションスペース（使用済み・同一スペース含む）へ追加配置する操作（place_worker_ignore_occupied）が語彙・エンジンに未定義 |
| `D152` | パトロン / Patron | — | effects: 語彙・基盤不足 — 以降の任意の職業プレイ時のコスト支払い直前トリガー（before_occupation_cost_payment）が語彙・エンジンに未定義 |
| `D154` | 煙突掃除人 / Chimney Sweep | #726 | effects: 語彙・基盤不足 — 石改築コスト2石軽減（discount_cost）および終了時の他プレイヤーの石の家軒数×1ボーナス点（other_players_stone_house_count）が語彙・エンジンに未定義 |
| `D156` | 小売業者 / Retail Dealer | — | effects: 語彙・基盤不足 — プレイ時にカード上へ小麦3・食料3を保管し、資材市場（Resource Market）使用ごとにカード上から小麦1・食料1を獲得する保管トークン基盤が未定義 |
| `D157` | パーティー主催者 / Party Organizer | #726 | effects: 語彙・基盤不足 — 他プレイヤーが次に5人目に到達した際の1回限りトリガー（+8食料）および終了時の単独5人条件（sole_5_people -> +3点）が語彙・エンジンに未定義 |
| `D166` | 厩の乳搾り / Stable Milker | — | effects: 語彙・基盤不足 — 同一手番中に厩を2つ以上建設した条件トリガー（stables_built_this_turn >= 2）が語彙・エンジンに未定義 |
| `D168` | 家畜の世話人 / Stockman | — | effects: 語彙・基盤不足 — プレイ後の非遡及な2/3/4つ目の厩建設イベント順序トリガー（nth_stable_built: 2->cattle, 3->boar, 4->sheep）が語彙・エンジンに未定義 |
| `E053` | ボアスピア / Boar Spear | #661 | predicate 'animal_is' and 'not_harvest_breeding' need formal definitions / effect: '収穫の繁殖フェイズ以外で猪を得るたび' — needs to distinguish harvest breeding phase from ot... |
| `E054` | 密輸品 / Contraband | — | effect: 'コストに含まれる種類の建築資材を1つ追加で支払う' - the extra material type depends on the newly played card's cost, which varies. Need to formalize how to determine which ... |
| `E056` | ローマ土器 / Roman Pot | #661 | trigger 'round_start' with condition 'own_placement_index_this_round' - needs formal definition of turn order check / resource 'food' on card itself needs en... |
| `E057` | チーズフォンデュ / Cheese Fondue | — | predicate 'grain_converted_at_least' needs formal definition / wiki cost shows '1 レンガ' (brick) but ledger shows clay:1 - using clay:1 from ledger with altern... |
| `E062` | 発酵生地 / Sour Dough | #661 | trigger 'your_turn_in_work_phase' needs formal definition / predicate 'all_other_players_have_unplaced_people' needs formal definition - 'すべてのプレイヤーが配置していない人物... |
| `E065` | お布施袋 / Almsbag | #661 | operation uses 'round_number' expression - needs engine support for current round query / prerequisite '職業なし' = 0 occupations - using occupation_count with n... |
| `E066` | 穀物小屋 / Barn Shed | — | trigger 'other_player_action' with conditions needs formal definition / predicate 'action_space_is' and 'is_cumulative_space' need formal definitions / wiki:... |
| `E068` | サクランボ果樹園 / Cherry Orchard | #683, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition - this creates a virtual field on the card / trigger 'harvest_field_phase' w... |
| `E069` | スイカ畑 / Melon Patch | #683, #727, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition / trigger 'harvest_field_phase' with predicate 'harvested_last_vegetable' ne... |
| `E101` | はみだし者 / Blighter | #693 | effects[0].steps[0].params.points: the source counts 'complete stages left to play' (a stage is the harvest-delimited period; 6 stages per game), and no coun... |
| `E103` | 狼 / Wolf | #661 | effects[1].trigger: 'each time you get a good matching the top item' is a generic gain event, but the vocabulary only defines good-specific gain triggers (af... |
| `E105` | 開拓者 / Pioneer | #661 | effects[1].conditions: predicate 'is_most_recently_revealed_action_space' has no entry in docs/bga-card-effect-vocabulary.md and no in-vocabulary predicate e... |
| `E108` | ブラックベリー農家 / Blackberry Farmer | #661 | effects[0].steps[0].params.rounds: the count source 'fences_built_this_event' (fences built in the current fence-building event) has no vocabulary precedent;... |
| `E112` | 穀物泥棒 / Grain Thief | — | effects.0.trigger: exact trigger name for 'harvesting a grain field' not in vocabulary; 'harvest_field_phase' used provisionally / effects.0.conditions: pred... |
| `E114` | 物置小屋作り / Shed Builder | #661 | effects[0-3].conditions: predicate 'stable_number_built' is custom; engine must track ordinal stable count per player / effects[0-3].frequency: 'once_per_pla... |
| `E119` | 土地相続人 / Land Heir | #660, #661 | effects[0].conditions: predicate 'current_round_lte' is custom; engine must evaluate round number at play time / effects[0].steps[0].operation: 'other' with ... |
| `E135` | ピクルス作り / Pickler | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多野菜タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `E136` | 畜産労働者 / Animal Husbandry Worker | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多家畜種別/頭数タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `E138` | 家畜の専門家 / Livestock Expert | — | effects: 語彙・基盤不足 — プレイ時（R11以前）に任意家畜1種を選択し現在の農場保有頭数を2倍にする動的獲得操作（double_animal_count）が語彙・エンジンに未定義 |
| `E144` | セールスマン / Wares Salesman | — | effects: 語彙・基盤不足 — いずれかのプレイヤーが「建築資材を食料に変換するカード」をプレイ/建設したトリガー（any_player_plays_building_resource_to_food_card）が語彙・エンジンに未定義 |
| `E145` | 成金 / Parvenu | — | effects: 語彙・基盤不足 — プレイ時（R7以前）にレンガまたは葦を選択し個人ストックの保有数を2倍にする動的獲得操作（double_resource_count）が語彙・エンジンに未定義 |
| `E146` | 転売人 / Reseller | — | effects: 語彙・基盤不足 — ゲーム中1回限り、直前にプレイ/建設した進歩の印刷コストと同量の資材を一般ストックから得る操作（refund_printed_cost_once_per_game）が語彙・エンジンに未定義 |
| `E147` | 家畜追い立て人 / Animal Driver | — | effects: 語彙・基盤不足 — 収穫開始時に柵内の厩数1/2/3以上に応じて単一段階で羊1/猪1/牛1を得る段階報酬が語彙・エンジンに未定義 |
| `E151` | 分娩看護師 / Delivery Nurse | — | effects: 語彙・基盤不足 — ゲーム中1回限り、3種全家畜所有条件で空き部屋なしに「家族を増やす」を実行可能にするルール上書き（once_per_game_wish_for_children_without_room）が語彙・エンジンに未定義 |
| `E154` | 辺境伯 / Margrave | — | effects.0.conditions: the card reacts to renovations by every player ('あなたを含むプレイヤーが改築するたび'); after_renovation is documented for the owner's renovation only a... |
| `E156` | 粘土坑所有者 / Claypit Owner | — | effects.0.conditions: predicate 'improvement_cost_includes' has no precedent; identifying improvements whose printed cost includes clay (base cost vs alterna... |
| `E157` | 使用権利人 / Usufructuary | #661 | effects.0.amount: the count source for 'all occupations in play by any player, excluding this card' is not established (nearest: own-only 'occupation' count;... |
| `E158` | 石材保管人 / Stone Custodian | #661, #679 | effects.0.amount: count source 'stone_accumulation_spaces_with_stone' has no precedent (nearest custom sources: clay_on_other_accumulation, A140); the number... |
| `E160` | 海藻集め / Kelp Gatherer | #726 | effects.0.steps[0]: recipient 'そのプレイヤー' (the acting player) has no established encoding (A050 passes a gain to all_other_players via nested 'target' param; n... |
| `E162` | 起業家 / Entrepreneur | — | effects: 語彙・基盤不足 — 所有者の個人ストックからカード上への食料保管移動（move_food_supply_to_card）および引き出し機構が語彙・エンジンに未定義 |
| `E163` | 女パトロン / Patroness | #661 | effects.0.conditions: predicate 'occupation_played_from_hand' has no precedent (E018's improvement_played_from_hand covers improvements only); the after_this... |
| `E165` | 熟練猟師 / Master Huntsman | — | effects.1.conditions: using improvement_played_from_hand with kind=major follows E018's pattern (kind=minor) and B103's precedent for 'kind: major' in declin... |
| `E168` | 見習い調教師 / Animal Tamer's Apprentice | — | effects: 語彙・基盤不足 — ラウンド開始時の空き部屋（unoccupied_room）材質に応じた家畜獲得（木→羊、レンガ→猪、石→牛）が語彙・エンジンに未定義 |

### V03_SPACE_ACCUM: アクションスペース識別・累積スペース参照・スペース間移動（49枚）

- **対象外理由**: アクションスペース正規ID・カテゴリ判定（最新公開カード・R8-11帯・対になるスペースの他方）、累積在庫数参照・スペース間比較・盤面木材ゼロ判定、累積スペースへの品物追加/返却/移動が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B004` | 薪の山 / Wood Pile | #661 | person_on_accumulation_space の累積スペース別人数が PublicState に露出していない（Issue #347） |
| `B026` | 耕地の垣根 / Agrarian Fences | — | effects[0].trigger: on_use_grain_utilization needs formal trigger definition / effects[0].steps[0].operation: action substitution mechanic needs formalization |
| `B028` | 林学教育 / Forestry Studies | — | effects[0].trigger: on_use_forest_accumulation needs formal trigger definition / effects[0].steps[0].operation: returning resources to accumulation space and... |
| `B048` | 森の石 / Forest Stone | — | play.cost: OR-choice cost (2 wood OR 1 stone) cannot be expressed in play.cost schema (stone space scope resolved in docs/rule-decisions.md) |
| `B056` | 小川 / Brook | — | effects.0.conditions: identifying the dynamically shuffled Round 1 action space card by board position (alongside forest, clay_pit, reed_bank) has no establi... |
| `B129` | 隣り合わせた人 / Seatmate | #661 | effects.0.space_identity: the action space on round space 13 is determined by the deck order (Cultivation or FamilyGrowthNoRoom); no established vocabulary i... |
| `B138` | 森の守護者 / Forest Guardian | #726 | effects.1.tax: mandatory pre-use 1-food tax paid by another player to owner (blocking use if 0 food) has no established vocabulary (same gap as C051; interpr... |
| `B139` | 森林科学者 / Forest Scientist | — | effects.0.condition: 'board_wood_empty' scope remains unresolved by primary FAQ; English wording says 'on the game board' (official Appendix p.3-4 defines ga... |
| `C081` | 資源拠点 / Material Hub | #473, #661 | effects[0].steps: material markers stacked on this card have no vocabulary representation (stack_goods_on_card needs a fixed goods list) / effects[1].trigger... |
| `C093` | 内地管理者 / Inner Districts Director | #661 | effects[0].steps[0].params: setting a stone from the general supply onto the other accumulation space has no established encoding (E166 provisional sibling m... |
| `C129` | 二人目の配偶者 / Second Spouse | — | effects: ignore_occupation restricted to 'first person another player placed on Urgent Wish for Children' lacks per-space occupant-count predicate (rule sema... |
| `C130` | 郊外指導者 / Outskirts Director | — | effects: placing 2 reed from general supply onto the other space of Grove/Hollow pair and immediately placing another person lacks inter-space placement oper... |
| `C131` | 個人教師 / Private Teacher | — | effects: predicate 'any Lessons action space is occupied (by any player)' is not registered in docs/bga-card-effect-vocabulary.md (rule semantics confirmed i... |
| `C145` | 森林評論家 / Forest Reviewer | #661 | effects.0.pair_condition: 'while the other of the two is occupied' needs a relational occupancy predicate tied to the used space; space_occupied (A141) is ab... |
| `C148` | 泥だらけの入居者 / Mud Wallower | — | effects.0.predicate: is_cumulative_space is generalized from the space-name/resource-scoped precedents (B092/B108) to any accumulation space; the generalized... |
| `C150` | オウムブリーダー / Parrot Breeder | — | effects.0: predicate identifying 'action space just used by right neighbor on their turn' (excluding empty accumulation spaces) lacks turn-history vocabulary... |
| `C154` | 双子の研究者 / Twin Researcher | — | effects: predicate 'using one of two same-good accumulation spaces holding the exact same number of goods' is not in docs/bga-card-effect-vocabulary.md |
| `C156` | 装蹄師 / Hoof Caregiver | — | effects: operation 'add 1 cattle from general supply to Cattle Market accumulation space' and count source 'cattle currently on Cattle Market' are not in doc... |
| `C158` | 森林活動家 / Forest Campaigner | — | effects: trigger 'before_person_placement' and board-wide sum predicate 'total wood across all accumulation spaces >= 8' are not in docs/bga-card-effect-voca... |
| `C159` | 漁師の友人 / Fisherman's Friend | — | effects: arithmetic expression 'max(0, food_on(traveling_players) - food_on(fishing))' for round-start food gain is not in docs/bga-card-effect-vocabulary.md |
| `C160` | 先行騎手 / Outrider | — | effects: predicate 'is_most_recently_revealed_action_space' (before using the newest round card) is not registered in docs/bga-card-effect-vocabulary.md (sam... |
| `C163` | 素材運び / Material Deliveryman | — | effects: predicate 'any player takes 5/6/7/8+ goods from an accumulation space' with positional 1 wood/clay/reed/stone reward is not in docs/bga-card-effect-... |
| `D055` | 新しい市場 / New Market | — | effects: 語彙・基盤不足 — ラウンド8〜11に配置されたアクションスペースカード全般（累積スペース含む）を判定する述語（action_space_round_range: 8..11）が語彙に未定義 |
| `D068` | 小さなかご / Small Basket | — | effects: 語彙・基盤不足 — 4人以上ゲーム時に支払った葦を葦原累積スペースへ戻す操作（place_resource_on_space: reed_bank）が語彙・エンジンに未定義 |
| `D098` | 交渉使節 / Transactor | #661 | effects[0].trigger: before_final_harvest は語彙に無い。round_number=14 かつ after_harvest 直前のタイミングをどう表現するか / effects[0].steps[0].params.kind=other: take_from_accumula... |
| `D101` | 菓子職人 / Sugar Baker | #661 | effects[0].conditions: worker_space_used で 'grain_utilization'（穀物活用）スペースをどう特定するか / effects[0].steps[0].params.kind=other: buy_point_with_food で『食料はそのスペースに置く』... |
| `D103` | 運河の船頭 / Canal Boatman | #661 | effects[0].conditions: worker_space_used で 'fishing' と 'reed_bank'（漁・葦原）スペースをどう特定するか / effects[0].steps[0].params.kind=other: place_person_on_card_for_resour... |
| `D110` | 養魚家 / Fish Farmer | #661 | effects: conditional thresholds per target space (Reed 1+, Clay 2+, Forest 3+) not fully expressible with single accumulation_at_least predicate; wiki descri... |
| `D116` | 樹木検査人 / Tree Inspector | #682 | effects: personal_accumulation_space not in standard vocabulary; stone_accumulation_space_revealed is in vocabulary (2026-11-09 supplement); move_all_goods_o... |
| `D137` | 交易教師 / Trade Teacher | — | effects: 語彙・基盤不足 — 授業使用後（自身のプレイ時除く）に異なる品物最大2種を指定価格（小麦/石/羊/猪=食料1、牛/野菜=食料2）で購入する多選択交換操作が語彙・エンジンに未定義 |
| `D138` | 動物好き / Pet Lover | — | effects: 語彙・基盤不足 — 家畜累積スペースに家畜がちょうど1頭ある条件での「スペース上の家畜を残したままストックから同種1頭＋食料3＋小麦1獲得」置換処理が語彙・エンジンに未定義 |
| `D139` | 議長 / Chairman | #726 | effects: 語彙・基盤不足 — 他プレイヤーの会合場所使用のアクション解決前トリガー（before_other_player_worker_space）および双方同時食料1獲得が語彙・エンジンに未定義 |
| `D142` | じゃがいも植え / Potato Planter | #661, #679 | effects[0].trigger: end_of_work_phase needs to be in vocabulary and precisely timed / effects[0].conditions: occupies_accumulation_space and accumulation_spa... |
| `D144` | 水辺の労働者 / Water Worker | — | effects: 語彙・基盤不足 — 漁および隣接3スペース（葦原・日雇い労働者・ラウンド4のアクションスペースカード）を判定する述語（round_4_action_space_card）が語彙に未定義 |
| `D149` | 臨時労働者 / Casual Worker | — | effects: 語彙・基盤不足 — 他プレイヤーの石切り場使用時トリガーでの排他選択（食料1 OR 無料厩建設）が語彙・エンジンに未定義 |
| `D151` | スピンドクター / Spin Doctor | — | effects: 語彙・基盤不足 — 小劇場使用直後に別の人物を任意アクションスペース（使用済み・同一スペース含む）へ追加配置する操作（place_worker_ignore_occupied）が語彙・エンジンに未定義 |
| `D156` | 小売業者 / Retail Dealer | — | effects: 語彙・基盤不足 — プレイ時にカード上へ小麦3・食料3を保管し、資材市場（Resource Market）使用ごとにカード上から小麦1・食料1を獲得する保管トークン基盤が未定義 |
| `D165` | 猪追い / Pig Stalker | — | effects: 語彙・基盤不足 — ボード上で使用した家畜累積スペースに上下（垂直）隣接するアクションスペースに自分の人物がいる条件（own_worker_vertically_adjacent）が語彙・エンジンに未定義 |
| `E066` | 穀物小屋 / Barn Shed | — | trigger 'other_player_action' with conditions needs formal definition / predicate 'action_space_is' and 'is_cumulative_space' need formal definitions / wiki:... |
| `E105` | 開拓者 / Pioneer | #661 | effects[1].conditions: predicate 'is_most_recently_revealed_action_space' has no entry in docs/bga-card-effect-vocabulary.md and no in-vocabulary predicate e... |
| `E129` | 模倣者 / Imitator | — | effects: 語彙・基盤不足 — 日雇い労働者に自分の人物がある条件で、R1〜9の既占有非累積スペースを使用許可するルール上書き（allow_occupied_non_accum_r1_9）が語彙・エンジンに未定義 |
| `E131` | 市場長 / Market Master | — | effects: 語彙・基盤不足 — そのラウンドにおける所有者自身の最後の人物（own_last_worker_of_round）による小劇場（3人戦推奨エラッタは資材市場）使用時の食料1での職業プレイが語彙・エンジンに未定義 |
| `E140` | 荷馬車の運転手 / Carter | — | effects: 語彙・基盤不足 — プレイ翌ラウンド限定の持続効果（next_round_only）として、建築資材累積スペースから取った建築資材1個につき食料1を得る機構が語彙・エンジンに未定義 |
| `E143` | 炭鉱夫 / Hewer | #679 | effects: 語彙・基盤不足 — R3以降の労働フェイズ終了時に全レンガ累積スペースが未使用（all_clay_accum_unoccupied）なら石1・食料1を得るトリガーが語彙・エンジンに未定義 |
| `E148` | 怠け者 / Lazybones | — | effects: 語彙・基盤不足 — 特定4スペース（小麦の種・農地・日雇い・農場の拡充）上への厩トークン配置と、他プレイヤー使用時の無料厩建設トリガーが語彙・エンジンに未定義 |
| `E150` | 石打ち / Rock Beater | — | effects: 語彙・基盤不足 — 「石と別の建築資材を与えるアクションスペース」での既占有無視配置（ignore_occupied_on_stone_and_other_resource）と石の部屋コスト2石軽減が語彙・エンジンに未定義 |
| `E152` | バーゲンハンター / Bargain Hunter | — | effects: 語彙・基盤不足 — ラウンド開始時に個人ストックから食料1を小劇場スペース上へ移して小進歩1枚を通常コストでプレイする操作が語彙・エンジンに未定義 |
| `E158` | 石材保管人 / Stone Custodian | #661, #679 | effects.0.amount: count source 'stone_accumulation_spaces_with_stone' has no precedent (nearest custom sources: clay_on_other_accumulation, A140); the number... |
| `E166` | 肉焼き名人 / Roastmaster | — | effects: 語彙・基盤不足 — 小劇場（Traveling Players）および漁（Fishing）の使用前食料数>=1条件（space_food_at_least: 1）の判定が語彙に未定義 |

### V04_COST_EXCHANGE: 割引・コスト置換・多段/可変レート交換・調理/パン焼き拡張（39枚）

- **対象外理由**: 建設/改築/進歩のコスト上書き・上限付き資材置換・スコープ指定割引、共有上限付き複数レート交換、調理・パン焼き倍率上書き、多選択購入操作が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `A060` | 東洋かまど / Oriental Fireplace | #662 | play.cost: cost is "return かまど or 調理場" not a standard resource cost; exact exchange timing and supply-return rules need formalization / effects: multi-type c... |
| `B030` | 棒杭柵 / Wood Palisades | #671 | effects[0].trigger: on_build_fence needs formal trigger definition / effects[0].steps[0].operation: wood-for-fence substitution and bonus point tracking need... |
| `B032` | 煮沸釜 / Kettle | — | effects[0].trigger: any_time needs formal trigger definition / effects[0].steps[0].operation: multi-tier exchange (1/3/5 grain -> different food/points) need... |
| `C056` | 給餌柵 / Feed Fence | #661, #662 | effects[0].params: 'last stable' detection (no farmyard space remains / last in game) not in vocabulary / effects[1].params.kind: 'build_stable_alternate_cos... |
| `C062` | 調理場の拡張 / Cooking Hearth Extension | #662 | effects.0.scope: the wiki lets each of your cooking improvements convert 1 animal or vegetable to double food once per harvest; a per-improvement once-per-ha... |
| `C128` | 木の家増築士 / Wooden Hut Extender | — | effects: base wood-room cost replacement (1 reed + 5/4/3 wood in rounds 1-5/6-7/8+; does not stack with other base-cost replacements, stacks with reductions)... |
| `C167` | 家畜買い取り人 / Cattle Buyer | — | effects: reaction to other player using Fencing space with 3-way choice purchase (1/2/2 food -> 1 sheep/wild boar/cattle) lacks buy_animal-on-other-player-sp... |
| `D013` | こて / Trowel | #662 | effects: stone-renovation cost structure differs by current house (wood house: stone1 reed1 food1 per room; brick house: stone1 per room) needs formalization... |
| `D039` | トリュフスライサー / Truffle Slicer | — | effects: 語彙・基盤不足 — 木材累積スペース使用＋猪所有条件での任意「食料1→ボーナス点1」変換操作（gain_bonus_points）が語彙に未定義 / play.prerequisites: 語彙不足 — ラウンド8以降（round_at_least: 8）の標準述語適用が必要 |
| `D056` | 屠畜場 / Fatstock Stretcher | — | effects: 語彙・基盤不足 — 調理進歩（ボウルアイコンを持つ大小進歩）による羊・猪の食料変換イベントトリガー（on_cooking_conversion）が語彙・エンジンに未定義 |
| `D059` | 掘り土窯 / Earth Oven | #662 | whether conversion is once per turn or unlimited / exact bake bread interaction with existing ovens |
| `D074` | 王家の木材 / Royal Wood | #662 | effects[0].steps[0].params.scope: 'farm_expansion_and_improvements' not in vocabulary - needs formal definition / effects[0].steps[0].params.per: discount pe... |
| `D082` | 狩りの記念品 / Hunting Trophy | — | play.cost: 語彙・基盤不足 — ORコスト（猪1をストックに返す OR 調理して食料にする）の表現が語彙に未定義 / effects: 語彙・基盤不足 — 改築時の進歩コスト置換（建設資材各1→レンガ代替）および農場再開発時の柵コスト置換（木材軽減）のコスト置換語彙が未定義 |
| `D088` | 石臼職人 / Millwright | #662 | effects[1].steps[0].params.scope: 'fence_stable_room_renovation' not in vocabulary - needs formal definition / effects[1].steps[0].params.max_substitutions: ... |
| `D095` | 現場監督 / Site Manager | — | effects: 語彙・基盤不足 — プレイ時大進歩建設（build_major_improvement）に付随する「建設資材各種1つまで食料1で代用（最大4種各1）」のコスト置換語彙・エンジンが未定義 |
| `D096` | 家具調達人 / Furnisher | — | effects: 語彙・基盤不足 — 部屋建設後トリガー（after_room_construction）での大小進歩1枚の木材1割引（discount_cost scope=any_improvement）が語彙・エンジンに未定義 |
| `D113` | 食料商人 / Food Merchant | #662, #710 | effects: per-grain purchase with tiered pricing (3 food normally, 2 food for last grain) not expressible with current vocabulary; requires custom logic for '... |
| `D119` | 森の労役者 / Wood Barterer | #662 | effects: exchange up to 2 wood for reed 1:1 with variable amount based on available wood not fully expressible; before_worker_space timing with choice |
| `D121` | 左官 / Clay Plasterer | — | effects: cost replacement for renovation (brick house 1 brick+1 reed) needs formal discount_cost params / effects: cost replacement for building brick room (... |
| `D122` | 粘土運搬人 / Clay Carrier | — | effects[1]: repeatable exchange action (2 food -> 2 brick) once per round needs grant_action or other formalization / effects[1]: 'anytime' timing scope need... |
| `D125` | 森林交易人 / Forest Trader | — | effects: modification of accumulation space action with purchase option needs integration with action resolution / effects: 'exactly 1 building material' cho... |
| `D131` | 職人技術奨励者 / Craftsmanship Promoter | — | effects: rule modification allowing Major Improvements to be built via Minor Improvement action needs action-type remapping formalization / effects: 'lower s... |
| `D137` | 交易教師 / Trade Teacher | — | effects: 語彙・基盤不足 — 授業使用後（自身のプレイ時除く）に異なる品物最大2種を指定価格（小麦/石/羊/猪=食料1、牛/野菜=食料2）で購入する多選択交換操作が語彙・エンジンに未定義 |
| `D149` | 臨時労働者 / Casual Worker | — | effects: 語彙・基盤不足 — 他プレイヤーの石切り場使用時トリガーでの排他選択（食料1 OR 無料厩建設）が語彙・エンジンに未定義 |
| `D154` | 煙突掃除人 / Chimney Sweep | #726 | effects: 語彙・基盤不足 — 石改築コスト2石軽減（discount_cost）および終了時の他プレイヤーの石の家軒数×1ボーナス点（other_players_stone_house_count）が語彙・エンジンに未定義 |
| `D159` | 葦売り / Reed Gourd Merchant | #726 | effects: 語彙・基盤不足 — いつでも葦1→食料3変換に対し他プレイヤーが食料2支払い（うち所有者が受領）で阻止できる交渉・妨害プロトコルが語彙・エンジンに未定義 / bga.base_2016: BGA未実装・永久無効化カードのため印刷カード確認待ち（公式英名は Compendium v4.1 で Re... |
| `D161` | キャベツ買い / Cabbage Buyer | — | effects: 語彙・基盤不足 — いずれかのプレイヤーの「改築＋同時進歩建設（なし/小進歩/大進歩）」種別に応じた野菜購入価格変動（3/2/1食料）トリガーが語彙・エンジンに未定義 |
| `D162` | レンガ焼き / Clay Firer | — | effects: 語彙・基盤不足 — いつでも任意変換（2レンガ→1石 / 3レンガ→2石）の常時変換能力（anytime_conversion）が語彙・エンジンに未定義 |
| `E054` | 密輸品 / Contraband | — | effect: 'コストに含まれる種類の建築資材を1つ追加で支払う' - the extra material type depends on the newly played card's cost, which varies. Need to formalize how to determine which ... |
| `E060` | 軍手 / Working Gloves | #661, #662 | trigger 'pay_occupation_cost' needs formal definition with access to payment context / operation 'discount_cost' with substitution logic needs engine support... |
| `E063` | 鉄窯 / Iron Oven | #662 | trigger 'before_bake_bread' needs formal definition to intercept bake bread action / exchange operation replaces normal bake bread conversion - needs engine ... |
| `E064` | 簡易窯 / Simple Oven | #662 | trigger 'before_bake_bread' needs formal definition / exchange modifies bake bread action permanently while card is in play / cost: wiki '2 レンガ' (2 brick) vs... |
| `E106` | 急ぎの売り手 / Emergency Seller | #662 | effects[0].steps[0].params.give: the cap on the number of converted materials (equal to the family size and shared across wood/clay/reed/stone) cannot be exp... |
| `E109` | 編みひも作り / Braid Maker | — | effects: 語彙・基盤不足 — 各収穫に1回の変換（once_per_harvest: 1葦→2食料）および小進歩アクション経由での特定大進歩（カゴ製作所）の代替コスト建設（1葦+1石）が語彙・エンジンに未定義 |
| `E128` | 馬具屋 / Saddler | — | effects: 語彙・基盤不足 — 大進歩建設後トリガー（after_major_improvement_built）での任意「食料1→畑1耕作」が語彙・エンジンに未定義 |
| `E130` | やり手 / Overachiever | — | effects: 語彙・基盤不足 — 家族を増やす（Wish for Children）使用時に大小進歩を任意資材1軽減で追加プレイ/建設する複合操作が語彙・エンジンに未定義 |
| `E142` | 密輸業者 / Smuggler | — | effects: 語彙・基盤不足 — 各収穫の食料供給フェイズ中に合計2回までの変換（1木→1小麦 / 1小麦→1石の組み合わせ可）が語彙・エンジンに未定義 |
| `E146` | 転売人 / Reseller | — | effects: 語彙・基盤不足 — ゲーム中1回限り、直前にプレイ/建設した進歩の印刷コストと同量の資材を一般ストックから得る操作（refund_printed_cost_once_per_game）が語彙・エンジンに未定義 |
| `E150` | 石打ち / Rock Beater | — | effects: 語彙・基盤不足 — 「石と別の建築資材を与えるアクションスペース」での既占有無視配置（ignore_occupied_on_stone_and_other_resource）と石の部屋コスト2石軽減が語彙・エンジンに未定義 |

### V05_ACTION_TURN_FLOW: アクション置換・追加配置・人物帰還・手番構造変更・フェイズスキップ・禁止制約（39枚）

- **対象外理由**: アクション置換、連続/同時配置・隣人限定占有無視、配置済み人物の帰還・再配置、増員人物の同ラウンド行動、人物なしアクション、手番/収穫スキップ、職業/家族増加/資源破棄禁止制約が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `A092` | 養父母 / Adoptive Parents | — | engine_foundation: allow_family_member_to_act lacks a formal per-member action-window, 1-food payment timing, and newborn-flag clearing contract in the engin... |
| `A097` | 新入生 / Freshman | — | effects[0].steps[0].params.kind: 'play_occupation_without_cost' action-replacement operation is not yet registered in docs/bga-card-effect-vocabulary.md (rul... |
| `B022` | 旅行靴 / Walking Boots | #661 | prerequisites[0]: family_size_lte predicate needs implementation / effects[0].steps[1].operation: family_growth resource type needs definition |
| `B024` | 投げ縄 / Lasso | #681, #716 | effects[0].steps[0].operation: double placement with market constraint needs formalization |
| `B129` | 隣り合わせた人 / Seatmate | #661 | effects.0.space_identity: the action space on round space 13 is determined by the deck order (Cultivation or FamilyGrowthNoRoom); no established vocabulary i... |
| `C003` | 馬車旅行 / Carriage Trip | #661 | play.prerequisites: unplaced-person requirement (未配置の人物1) not expressible in current vocabulary / effects[0].params.requires_unplaced_person: not in vocabulary |
| `C093` | 内地管理者 / Inner Districts Director | #661 | effects[0].steps[0].params: setting a stone from the general supply onto the other accumulation space has no established encoding (E166 provisional sibling m... |
| `C094` | 厩掃除人 / Stable Cleaner | #681 | effects[0].trigger: いつでも (at any time) exceeds the established trigger vocabulary; execution window, chaining, cancellation and replay hashing are undefined ... |
| `C108` | 居候 / Layabout | #681 | effects: 「次の収穫をスキップする（その収穫では給餌も不要）」を表す既存の trigger/operation 語彙がない。フェイズ全体のスキップはゲーム状態の大変更であり E058 と同様に formal engine definition が必要。語彙運用規則5に従い effects: null のま... |
| `C131` | 個人教師 / Private Teacher | — | effects: predicate 'any Lessons action space is occupied (by any player)' is not registered in docs/bga-card-effect-vocabulary.md (rule semantics confirmed i... |
| `C140` | 包装の達人 / Packaging Artist | #681, #716 | effects.1.substitution: taking Bake Bread instead of the Minor Improvement action is an action-substitution mechanic with no established formalization (same ... |
| `C150` | オウムブリーダー / Parrot Breeder | — | effects.0: predicate identifying 'action space just used by right neighbor on their turn' (excluding empty accumulation spaces) lacks turn-history vocabulary... |
| `C168` | 動物捕り / Animal Catcher | — | effects: replacing Day Laborer's 2 food with 1 sheep + 1 wild boar + 1 cattle plus mandatory payment of 1 food per remaining harvest lacks action-reward-repl... |
| `D014` | ハンマー破砕機 / Hammer Crusher | — | effects: 語彙・基盤不足 — 石の家への改築直前トリガー（before_renovation_to_stone）と、同イベント内での追加の部屋建設アクション付与（extra_room_build_action）が語彙・エンジンに未定義 |
| `D018` | 蒸気鋤 / Steam Plow | — | effects: "帰宅フェイズの直後に、木材2と食料1を払って、人物を配置せずにアクションスペース農地を使用できる" - trigger timing (after return-home phase) and grant of plow-field without person need definition... |
| `D024` | 兄弟愛 / Brotherly Love | — | effects: 語彙・基盤不足 — 人物数ちょうど4人の継続条件（exact_people_count == 4）および3人目・4人目の同時配置・同一スペース配置許可（simultaneous_worker_placement / allow_same_space）が語彙・エンジンに未定義 |
| `D053` | 茶屋 / Tea House | — | effects: 語彙・基盤不足 — 2人目の人物配置スキップ（skip_nth_worker_placement: n=2）と後続手番での再配置維持（Appendix p.5 Skipping）が語彙・エンジンに未定義 |
| `D087` | 建築士 / Master Builder | #661 | effects[0].conditions: room_count_in for '家が5部屋以上になったら' - needs >= 5 not exactly 5 / effects[0].steps[0].params.kind: grant_action with once_per_game and fre... |
| `D092` | 児童相談員 / Child Ombudsman | — | effects[0].steps[0]: allow_family_member_to_act の詳細仕様（食料支払い窓・新生児状態・同ラウンド内の他人物行動との整合）が未確定 / effects[0].trigger: after_worker_space で「人物のアクション終了時」をどう表現するか（人物単位... |
| `D093` | 羊調査員 / Sheep Inspector | #661 | effects[0].steps[0].params.kind=other: return_placed_person_home の詳細仕様（対象人物の選択制約・同一人物の複数回使用可否・コスト支払い不可時の挙動）が未確定 / effects[0].trigger: after_work_phase で『各労働フ... |
| `D094` | 恐妻家 / Henpecked Husband | #661 | effects[0].conditions: worker_on_space に 'second_person_this_round' という述語は語彙に無い。ラウンド内の行動順序（1人目/2人目）をどう判定するか / effects[0].steps[0].params.kind=other: place_un... |
| `D097` | 無心する学生 / Begging Student | — | effects: 語彙・基盤不足 — プレイ時の物乞いカード1枚獲得（gain_begging_card）および各収穫開始時に手札から職業コストなしで職業1枚プレイ（play_occupation_without_cost）が語彙・エンジンに未定義 |
| `D128` | 建設の獅子 / Building Tycoon | #726 | effects: reaction to opponent's build with immediate build action needs trigger formalization / effects: payment to specific player (not supply) and 'exactly... |
| `D130` | 日曜大工 / Recreational Carpenter | #679 | effects: end-of-work-phase trigger with negative condition (did not use Meeting Place) needs phase timing formalization / effects: 'without placing a person'... |
| `D134` | 牡蠣食べ / Oyster Eater | — | effects: trigger on any player's use of Fishing space (not just owner) needs trigger scope clarification / effects: mandatory skip of next person placement w... |
| `D150` | 信仰深い配偶者 / Godly Spouse | #661 | effects[0].conditions: action_type and person_is_second_placed_this_round predicates need formalization / effects[0].steps[0].operation: return_person_to_hom... |
| `D151` | スピンドクター / Spin Doctor | — | effects: 語彙・基盤不足 — 小劇場使用直後に別の人物を任意アクションスペース（使用済み・同一スペース含む）へ追加配置する操作（place_worker_ignore_occupied）が語彙・エンジンに未定義 |
| `E058` | 昼どきのビール / Lunchtime Beer | #661 | operation 'skip_field_and_breeding_for_food' needs formal engine definition - skipping entire phases is a major game state change / effect says '各収穫の開始時に' - ... |
| `E062` | 発酵生地 / Sour Dough | #661 | trigger 'your_turn_in_work_phase' needs formal definition / predicate 'all_other_players_have_unplaced_people' needs formal definition - 'すべてのプレイヤーが配置していない人物... |
| `E063` | 鉄窯 / Iron Oven | #662 | trigger 'before_bake_bread' needs formal definition to intercept bake bread action / exchange operation replaces normal bake bread conversion - needs engine ... |
| `E064` | 簡易窯 / Simple Oven | #662 | trigger 'before_bake_bread' needs formal definition / exchange modifies bake bread action permanently while card is in play / cost: wiki '2 レンガ' (2 brick) vs... |
| `E101` | はみだし者 / Blighter | #693 | effects[0].steps[0].params.points: the source counts 'complete stages left to play' (a stage is the harvest-delimited period; 6 stages per game), and no coun... |
| `E115` | 種の下僕 / Seed Servant | #681 | effects[0].steps[0].operation: 'grant_action' used; whether granted action is immediate additional action or a token for later use needs engine mapping / eff... |
| `E124` | 市長候補者 / Mayor Candidate | — | effects: 語彙・基盤不足 — 資材の任意破棄禁止制約（forbid_discard: wood/stone、コスト支払いは可）および終了時の個人ストック木・石1個につき-1点計算が語彙・エンジンに未定義 |
| `E125` | 遅れてきた旅人 / Delayed Wayfarer | — | effects: 語彙・基盤不足 — 全プレイヤーの人物配置完了後（労働フェイズ末尾）に一般ストックから1人物を追加配置する操作（after_all_workers_placed_extra_worker）が語彙・エンジンに未定義 |
| `E136` | 畜産労働者 / Animal Husbandry Worker | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多家畜種別/頭数タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `E150` | 石打ち / Rock Beater | — | effects: 語彙・基盤不足 — 「石と別の建築資材を与えるアクションスペース」での既占有無視配置（ignore_occupied_on_stone_and_other_resource）と石の部屋コスト2石軽減が語彙・エンジンに未定義 |
| `E151` | 分娩看護師 / Delivery Nurse | — | effects: 語彙・基盤不足 — ゲーム中1回限り、3種全家畜所有条件で空き部屋なしに「家族を増やす」を実行可能にするルール上書き（once_per_game_wish_for_children_without_room）が語彙・エンジンに未定義 |
| `E152` | バーゲンハンター / Bargain Hunter | — | effects: 語彙・基盤不足 — ラウンド開始時に個人ストックから食料1を小劇場スペース上へ移して小進歩1枚を通常コストでプレイする操作が語彙・エンジンに未定義 |

### V06_SCORING: 最終得点計算の拡張（33枚）

- **対象外理由**: 最多タイ全員ボーナス（`all_tied_most`）、単独最多ボーナス、0.5点切り上げ端数計算、畑ごとの閾値得点、人数別閾値、カテゴリ最大4点到達数、未使用マス減点免除、家族点上書きが未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B029` | 料理教室 / Cookery Lesson | #726 | effects[0].trigger: on_use_lesson_and_major_improvement needs formal trigger definition (detecting Lesson + pot-symbol major improvement in same turn) / effe... |
| `B030` | 棒杭柵 / Wood Palisades | #671 | effects[0].trigger: on_build_fence needs formal trigger definition / effects[0].steps[0].operation: wood-for-fence substitution and bonus point tracking need... |
| `B031` | 製陶所の敷地 / Pottery Yard | — | prerequisites[0]: has_pottery_or_upgrade predicate needs implementation / effects[0].steps[0].operation: adjacency check for 2+ unused farm spaces needs form... |
| `B034` | 特別な餌 / Special Food | #661 | prerequisites[0]: no_livestock predicate needs implementation / effects[0].trigger: first_time_all_livestock_fed_from_accumulation needs formal trigger defin... |
| `B035` | 装蹄刀 / Hook Knife | #726 | effects[0].steps[0].params: sheep threshold varies by player count (1p:9, 2p:8, 3p:7, 4p:6, 5p:5, 6p:5) needs formalization / effects[0].steps[0].params: bon... |
| `B038` | 建設予定地 / Future Building Site | #671 | prerequisites[0]: round_lte predicate needs implementation / effects[0].steps[0].operation: conditional farm space scoring (adjacent unused count as used whe... |
| `B039` | 機織り機 / Loom | #726 | prerequisites[0]: occupation_count_gte predicate needs implementation / effects[0].trigger: each_field_phase needs formal trigger definition / effects[0].ste... |
| `B136` | 執事 / House Steward | #726 | effects.1.award: the rule 'each player with the most rooms gets 3 bonus points' is a global scoring bonus to all tied players; no established gain_points tar... |
| `C099` | ガーデンデザイナー / Garden Designer | #726 | effects[0].params.kind 'place_food_on_empty_fields': no vocabulary kind covers putting an arbitrary amount of food onto empty fields (place_food_on_card targ... |
| `C132` | こけら葺き職人 / Timber Shingle Maker | #671 | effects: placing up to 1 wood from personal supply onto each room during stone renovation and scoring 1 pt per such wood lacks room-stored-resource vocabular... |
| `C133` | 兵士 / Soldier | — | effects: supply stone-wood pair scoring with exclusive-use exclusion ('cannot score additional points for those resources') lacks scoring-exclusion vocabular... |
| `C134` | 牛の王子 / Cow Prince | #726 | effects: count source 'farmyard spaces (including rooms) containing at least 1 cattle' is not in docs/bga-card-effect-vocabulary.md (rule semantics confirmed... |
| `C135` | 村長 / Constable | #695 | effects.1: global end-scoring award (+3 pts to each player with zero negative points including begging cards, negative printed VP, category negatives, unused... |
| `C136` | 牧場長 / Ranch Provost | #726 | effects.1: global end-scoring award (+3 pts to each player tied for highest single-pasture capacity) lacks all-players max-comparison target/predicate (rule ... |
| `D029` | 畜糞用くまで / Muck Rake | #726 | effects: "柵で囲われていない厩ちょうど1に羊ちょうど1" - unfenced-stable and exactly-1-animal conditions need formalization / effects: applies separately to boar and cattle in ot... |
| `D031` | 貯蔵部屋 / Storeroom | #726 | effects: "小麦と野菜のペアごとにボーナス0.5点（切り上げ）" - pair counting (min of grain and vegetable totals) and half-point rounding up need formalization / effects: "ストックと畑の上にあ... |
| `D033` | 避暑地の別荘 / Summer House | #661 | effects: "石の家に住んでいれば" - stone-house condition needs formalization / effects: "家と縦横に隣接する未使用スペースそれぞれにつきボーナス2点" - adjacency and empty-space counting need geomet... |
| `D036` | 品種登録 / Breed Registry | #661, #671 | effects: "繁殖フェイズで得たものを除いて羊を2頭までしか得ておらず" - sheep-acquisition limit excluding breeding needs tracking across the whole game / effects: "ゲーム中羊を食料に換えていなければ" - no... |
| `D060` | 大製陶所 / Large Pottery | #726 | effects: 語彙・基盤不足 — 任意タイミングでの無制限変換（1レンガ→2食料）と終了時段階的支払いボーナス点（3/5/6/7レンガ→1/2/3/4点）、およびプレイ時の製陶所返却コストが語彙・エンジンに未定義 |
| `D099` | 土器作り / Earthenware Potter | #726 | effects[0].steps[0].params.kind=other: stack_goods_on_card で『ラウンド4以前に出していれば』という条件を記録するマーカーの仕様 / effects[1].steps[0].params.points: custom threshold_table で人物... |
| `D132` | 隠れ農夫 / Hide Farmer | #726 | effects: scoring-phase optional food payment to negate unused-farm-space penalties needs scoring integration / effects: 'any number' choice per space needs d... |
| `D135` | 園芸事務長 / Gardening Head Official | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多野菜畑タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `D136` | 家畜活動家 / Animal Activist | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多柵内厩タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `D153` | 裕福な男 / Wealthy Man | #726 | effects: 語彙・基盤不足 — 第1〜6収穫開始時に収穫番号以上の小麦畑数（grain_field_count >= harvest_index）を判定しボーナス1点を得る語彙・エンジンが未定義 |
| `D154` | 煙突掃除人 / Chimney Sweep | #726 | effects: 語彙・基盤不足 — 石改築コスト2石軽減（discount_cost）および終了時の他プレイヤーの石の家軒数×1ボーナス点（other_players_stone_house_count）が語彙・エンジンに未定義 |
| `D157` | パーティー主催者 / Party Organizer | #726 | effects: 語彙・基盤不足 — 他プレイヤーが次に5人目に到達した際の1回限りトリガー（+8食料）および終了時の単独5人条件（sole_5_people -> +3点）が語彙・エンジンに未定義 |
| `E124` | 市長候補者 / Mayor Candidate | — | effects: 語彙・基盤不足 — 資材の任意破棄禁止制約（forbid_discard: wood/stone、コスト支払いは可）および終了時の個人ストック木・石1個につき-1点計算が語彙・エンジンに未定義 |
| `E127` | 勤勉な農夫 / Diligent Farmer | #726 | effects: 語彙・基盤不足 — 得点カテゴリ3つ以上で最大4点到達（柵内厩を独立カテゴリ扱い）の条件判定および無料部屋建設付与が語彙・エンジンに未定義 |
| `E132` | 野菜愛好家 / Veggie Lover | #726 | effects: 語彙・基盤不足 — 収穫時の1小麦+1野菜→6食料変換および終了時の非累積段階ボーナス（1/2/3組→2/4/6点）が語彙・エンジンに未定義 |
| `E133` | チャンピオンブリーダー / Champion Breeder | #726 | effects: 語彙・基盤不足 — 繁殖フェイズで農場に配置された新生家畜頭数（newborn_animals_placed: 2頭→1点 / 3頭以上→2点）のカウントトリガーが語彙・エンジンに未定義 |
| `E135` | ピクルス作り / Pickler | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多野菜タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `E136` | 畜産労働者 / Animal Husbandry Worker | #726 | effects: 語彙・基盤不足 — プレイ時残り完全ラウンド数3/6/9に応じた単一段階木材獲得（2/3/4）および終了時最多家畜種別/頭数タイ全員2点（most_category_tie_all_score）が語彙に未定義 |
| `E159` | 老いた守銭奴 / Old Miser | #726 | effects.0 kind 'feeding_requirement_modifier' has no precedent (nearest requirement modifier: E030 newborn_food_requirement) / effects.1 kind 'family_score_o... |

### V07_CARD_STORAGE: カード上への品物・家畜・部屋・畑・人物の保管と操作（35枚）

- **対象外理由**: カード上への動的品物蓄積・部分取り出し・補充・ユニーク種別制約・順序付きスタック消費、牧場ではないカード上家畜収容、カード上への石部屋/畑タイル/人物保管が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B011` | 畝 / Feedyard | — | effects[0].steps[0].operation: exact mechanics of livestock placement on card and capacity tracking need formalization / effects[0].steps[0].params: food gai... |
| `B012` | 家畜収容所 / Stockyard | — | effects[0].steps[0].operation: exact mechanics of livestock placement (same type only) and capacity limit (3) need formalization / effects[0].steps[0].params... |
| `B048` | 森の石 / Forest Stone | — | play.cost: OR-choice cost (2 wood OR 1 stone) cannot be expressed in play.cost schema (stone space scope resolved in docs/rule-decisions.md) |
| `B055` | 整備保証 / Maintenance Premium | #682 | effects.2.restock: 'restock_food_on_card' kind has no established encoding; modeled provisionally |
| `B137` | 卸売業者 / Wholesaler | — | effects.1-4.steps: removing a specific named good (rather than top-of-stack) from goods placed on this card has no dedicated operation kind in docs/bga-card-... |
| `C075` | 薪 / Firewood | #473, #661 | effects[0].trigger: a per-round returning-home placement of exactly 1 wood is not represented by any existing spec combination (stack_goods_on_card needs a f... |
| `C081` | 資源拠点 / Material Hub | #473, #661 | effects[0].steps: material markers stacked on this card have no vocabulary representation (stack_goods_on_card needs a fixed goods list) / effects[1].trigger... |
| `C087` | 左官屋 / Mason | #473 | effects[0].steps: a stone room carried on the card (このカードの上に石の部屋1を置く) has no vocabulary representation / effects[1].trigger: 'any time' (いつでも) triggers are u... |
| `C099` | ガーデンデザイナー / Garden Designer | #726 | effects[0].params.kind 'place_food_on_empty_fields': no vocabulary kind covers putting an arbitrary amount of food onto empty fields (place_food_on_card targ... |
| `C115` | 種まき人 / Sower | #661 | effects.0.conditions: 「大進歩を建設したとき」に絞る既存 predicate がない（after_improvement は大小両進歩で発火）。raw_text で保持し未解決 / effects.1 (削除): 葦がカード上に蓄積し、いつでも供給へ移動または「種まき」アクションと交換可能。... |
| `C118` | 木材集め / Wood Collector | #660 | effects.0.modeling: カード上に5ラウンド分の木材を予約配置するモデリング未確定（ラウンドスペースへの配置） |
| `C120` | 農作業従事者 / Agricultural Labourer | — | effects.0.modeling: カード上に8レンガを蓄積するモデリング未確定 / effects.1 (削除): 小麦獲得時のトリガー粒度（1粒ごと vs バッチ）とカード上在庫からの取り出し上限。「小麦を獲得するたび」に発火する既存 trigger がなく effect を削除し未解決 |
| `C146` | 工房の助手 / Workshop Assistant | — | effects: placing unique pairs of different building resources from general supply onto each improvement and retrieving 1 pair when another player renovates l... |
| `C148` | 泥だらけの入居者 / Mud Wallower | — | effects.0.predicate: is_cumulative_space is generalized from the space-name/resource-scoped precedents (B092/B108) to any accumulation space; the generalized... |
| `D020` | 折り返し鋤 / Turnwrest Plow | — | effects: 語彙・基盤不足 — カード上への畑タイル2枚保管（card_field_tile_storage）および農地/耕作使用時にカード上の畑タイルを消費して追加耕作する操作が語彙・エンジンに未定義 |
| `D086` | 羊仲介者 / Sheep Agent | — | effects[0].steps[0].params: capacity with scope='card' and per_type for sheep based on count of occupations that cannot hold animals - not in vocabulary / ef... |
| `D091` | 鋤手 / Plowman | #660 | effects[0].steps[0].params.amounts: round_plus_4/7/10 for '現在ラウンドに4・7・10を足したスペース' needs dynamic round calculation formula / effects[0].steps[0].params.good: ... |
| `D099` | 土器作り / Earthenware Potter | #726 | effects[0].steps[0].params.kind=other: stack_goods_on_card で『ラウンド4以前に出していれば』という条件を記録するマーカーの仕様 / effects[1].steps[0].params.points: custom threshold_table で人物... |
| `D103` | 運河の船頭 / Canal Boatman | #661 | effects[0].conditions: worker_space_used で 'fishing' と 'reed_bank'（漁・葦原）スペースをどう特定するか / effects[0].steps[0].params.kind=other: place_person_on_card_for_resour... |
| `D114` | 種商人 / Seed Trader | — | effects: anytime free action trigger window undefined (like A071/D106); on_play stacking goods on card expressible but anytime purchase requires free action ... |
| `D116` | 樹木検査人 / Tree Inspector | #682 | effects: personal_accumulation_space not in standard vocabulary; stone_accumulation_space_revealed is in vocabulary (2026-11-09 supplement); move_all_goods_o... |
| `D124` | 密使 / Emissary | — | effects: anytime exchange with uniqueness constraint on placed goods needs stateful tracking formalization / effects: 'food counts as a good' expands good ty... |
| `D126` | 畑の耕作者 / Field Cultivator | — | effects: stateful stack of 7 specific goods with ordered consumption needs persistent card-state formalization / effects: triggers only on field-tile harvest... |
| `D156` | 小売業者 / Retail Dealer | — | effects: 語彙・基盤不足 — プレイ時にカード上へ小麦3・食料3を保管し、資材市場（Resource Market）使用ごとにカード上から小麦1・食料1を獲得する保管トークン基盤が未定義 |
| `D158` | マメな会計士 / Bean Counter | — | effects: 語彙・基盤不足 — R1〜8アクションスペースカード使用ごとにカード上へ食料1を積み、3食料溜まるたびに個人ストックへ移すカウンタ基盤が未定義 |
| `E027` | 貯金箱 / Piggy Bank | — | effects: 語彙・基盤不足 — 労働フェイズ終了時に個人ストックからカード上へ食料を不可逆移動する保管機構（card_food_bank）およびいつでもカード上の食料6破棄で無料大進歩獲得する操作が語彙・エンジンに未定義 |
| `E052` | 小部屋 / Cubbyhole | #661 | effect: '食料供給フェイズのはじめに、このカードに置かれたものと同じ数の食料を得る' — the feeding-phase gain is a second trigger not fully captured in a single effect entry / effect: food placem... |
| `E056` | ローマ土器 / Roman Pot | #661 | trigger 'round_start' with condition 'own_placement_index_this_round' - needs formal definition of turn order check / resource 'food' on card itself needs en... |
| `E086` | 檻作り / Pen Builder | — | effects: 語彙・基盤不足 — カード上への木材不可逆配置（card_wood_storage）および配置木材数×2頭の混在可能家畜収容枠（dynamic_mixed_animal_capacity = 2 * wood_on_card）が語彙・エンジンに未定義 |
| `E103` | 狼 / Wolf | #661 | effects[1].trigger: 'each time you get a good matching the top item' is a generic gain event, but the vocabulary only defines good-specific gain triggers (af... |
| `E110` | 歯医者 / Dentist | #682 | effects[0].steps[0].params.kind=other: 'place_wood_on_card' with an explicit amount and an owner-supply source has no vocabulary precedent (place_up_to_two_w... |
| `E123` | 資材ためこみ屋 / Resource Hoarder | — | effects: 語彙・基盤不足 — カード上への順序付き資材スタック保管（下から石・レンガ・石・葦・木・レンガ）と部屋/進歩/改築時の最上位1個消費機構（card_resource_stack）が語彙・エンジンに未定義 |
| `E134` | 総合農家 / Omnifarmer | — | effects: 語彙・基盤不足 — 各収穫で収穫作物または新生家畜1個をカード上へ保管し、ゲーム中1回限り保管した異なる種別数2/3/4/5種に応じて3/5/7/9点を得る機構が語彙・エンジンに未定義 |
| `E148` | 怠け者 / Lazybones | — | effects: 語彙・基盤不足 — 特定4スペース（小麦の種・農地・日雇い・農場の拡充）上への厩トークン配置と、他プレイヤー使用時の無料厩建設トリガーが語彙・エンジンに未定義 |
| `E162` | 起業家 / Entrepreneur | — | effects: 語彙・基盤不足 — 所有者の個人ストックからカード上への食料保管移動（move_food_supply_to_card）および引き出し機構が語彙・エンジンに未定義 |

### V08_PLAY_COST: プレイコストの拡張（ORコスト・動的コスト・非資源コスト）（26枚）

- **対象外理由**: OR選択コスト、ラウンド/家族数/残収穫数依存の動的コスト、非資源コスト（進歩/厩返却・柵支払い・家畜返却/調理）。※語彙自体は PR #723 で追加済みだが、§V08-3 の fail-closed 規定により Rust エンジン実装（PR #662）と回帰テストのマージまで `bga_checked` へ昇格不可。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `A004` | 幅木 / Baseboards | #662, #710 | play.cost: the wiki shows only alternative costs (2 food / 1 grain); the base resource cost is not stated |
| `A009` | 子供の動物市場 / Young Animal Market | #662 | play.cost: the wiki shows only the alternative cost (1 sheep); the base resource cost is not stated |
| `A060` | 東洋かまど / Oriental Fireplace | #662 | play.cost: cost is "return かまど or 調理場" not a standard resource cost; exact exchange timing and supply-return rules need formalization / effects: multi-type c... |
| `A064` | 大麦製粉機 / Barley Mill | #662 | play.cost: the wiki shows only alternative costs (1 wood + 4 clay / 2 stone); the base resource cost is not stated |
| `B036` | ガラスビン / Bottles | #662 | play.cost: cost is not fixed but scales with family size (1 clay + 1 food per person) - needs special cost handling / effects[0].steps[0].operation: dynamic ... |
| `B043` | 料理店 / Chophouse | — | play.cost: OR-choice cost (2 wood OR 2 clay) cannot be expressed in play.cost schema (effect 3/2 space mapping resolved in docs/rule-decisions.md) |
| `B044` | ひな小屋 / Chick Stable | #660, #662 | play.cost: the wiki shows only the alternative cost (1 wood / 1 clay); the base resource cost is not stated |
| `B046` | 会館 / Club House | #660, #662 | play.cost: the wiki shows only the alternative cost (3 wood / 2 clay); the base resource cost is not stated |
| `B048` | 森の石 / Forest Stone | — | play.cost: OR-choice cost (2 wood OR 1 stone) cannot be expressed in play.cost schema (stone space scope resolved in docs/rule-decisions.md) |
| `B065` | 小麦貯蔵庫 / Grain Depot | — | play.cost: OR-choice cost (2 wood OR 2 clay OR 2 stone) and paid-material-dependent effect lookup are not expressible in current schema/vocabulary (2/3/4 map... |
| `C040` | ズタ袋 / Canvas Sack | #662 | play.cost |
| `C044` | 鶏小屋 / Chicken Coop | #662 | play.cost |
| `C054` | 露店 / Market Stall | #661, #662 | play.cost: stable return (厩ひとつ) not expressible in standard cost vocabulary / effects[0].trigger: 'after_field_phase' (各収穫の畑フェイズの後) not in vocabulary; modele... |
| `C060` | 陶工の小窯 / Small Potter's Oven | #662 | play.prerequisites: the wiki requires returning the Clay Oven or Stone Oven major improvement; 'return an owned major improvement' has no established prerequ... |
| `C065` | 穀物倉庫 / Granary | #660, #662 | play.cost: the wiki shows the alternative cost 3 木/3 レンガ (3 wood OR 3 clay); a choice cost has no established encoding — modeled as alternative_cost_notes wi... |
| `C165` | 獲物捕り / Game Catcher | — | effects: dynamic on-play food cost equal to remaining harvests (excluding current harvest if played during harvest per Compendium v4.1) lacks dynamic cost vo... |
| `D080` | レンガハンマー / Brick Hammer | #661, #662 | play.cost: OR cost (wood 1 / food 1) needs formal representation in cost array / effects[0].conditions: predicate for 'improvement costs 2+ clay' not in voca... |
| `D082` | 狩りの記念品 / Hunting Trophy | — | play.cost: 語彙・基盤不足 — ORコスト（猪1をストックに返す OR 調理して食料にする）の表現が語彙に未定義 / effects: 語彙・基盤不足 — 改築時の進歩コスト置換（建設資材各1→レンガ代替）および農場再開発時の柵コスト置換（木材軽減）のコスト置換語彙が未定義 |
| `D083` | 残飯 / Pigswill | #662 | play.cost: the wiki shows only alternative costs (2 food / 1 grain); the base resource cost is not stated |
| `D102` | 厩の見本作り / Sample Stable Maker | #661, #662 | effects[0].trigger: returning_home_phase は語彙に追加されたが、『各帰宅フェイズの開始時』の正確なタイミング（収穫のないラウンドも含むか、人物帰還前か後か） / effects[0].steps[0].params.kind=other: return_stable_for... |
| `E002` | 改築資材 / Renovation Materials | #662 | play.cost: the wiki shows only the alternative cost (3 clay + 1 reed); the base resource cost is not stated |
| `E021` | 羊皮の絨毯 / Sheep Rug | #662 | play.cost: the wiki shows only the alternative cost (1 sheep); the base resource cost is not stated |
| `E030` | 子供のおもちゃ / Child's Toy | #662 | play.cost: the wiki shows a choice cost of 1 wood or 1 clay; a choice cost has no established encoding - modeled as alternative_cost_notes with cost=null |
| `E047` | 樹液採取器 / Syrup Tap | #662 | play.cost: the wiki shows only the alternative cost (1 wood + 1 stone); the base resource cost is not stated |
| `E048` | 町役場 / Town Hall | #662 | play.cost: the wiki shows only the alternative cost (2 wood + 2 clay); the base resource cost is not stated |
| `E075` | 石斧 / Stone Axe | #662 | play.cost: ledger cost=unknown (R-2); re-checked 2026-11-24, JA page still shows only '1 木, 1_レンガ' and the EN list row carries no cost column, so no base-cos... |

### V09_ROUND_RESERVATION: 予約配置（未来ラウンドスペース配置）と遅延発動のバリエーション（24枚）

- **対象外理由**: 相対オフセット（`current+k`）・固定残ラウンド・交互列・任意未来ラウンド選択・14超規則、未来ラウンドへの人物/畑タイル/石部屋マーカー配置、R14早期公開が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B014` | 鷹の塔 / Hawktower | #660, #661 | effects[0].steps[0].operation: round 12 delayed trigger and conditional free build need formalization / prerequisites[0]: round_lte predicate needs implement... |
| `B023` | 最終章 / Final Scenario | — | prerequisites[0]: round_lte predicate needs implementation / effects[0].steps[0].operation: round 14 action space reveal mechanic needs formalization |
| `B043` | 料理店 / Chophouse | — | play.cost: OR-choice cost (2 wood OR 2 clay) cannot be expressed in play.cost schema (effect 3/2 space mapping resolved in docs/rule-decisions.md) |
| `B044` | ひな小屋 / Chick Stable | #660, #662 | play.cost: the wiki shows only the alternative cost (1 wood / 1 clay); the base resource cost is not stated |
| `B046` | 会館 / Club House | #660, #662 | play.cost: the wiki shows only the alternative cost (3 wood / 2 clay); the base resource cost is not stated |
| `B065` | 小麦貯蔵庫 / Grain Depot | — | play.cost: OR-choice cost (2 wood OR 2 clay OR 2 stone) and paid-material-dependent effect lookup are not expressible in current schema/vocabulary (2/3/4 map... |
| `C065` | 穀物倉庫 / Granary | #660, #662 | play.cost: the wiki shows the alternative cost 3 木/3 レンガ (3 wood OR 3 clay); a choice cost has no established encoding — modeled as alternative_cost_notes wi... |
| `C078` | ヒキガエル / Reed-Hatted Toad | #473, #660 | effects[0].steps.rounds: place_on_round_spaces accepts a fixed count, remaining/remaining_even/remaining_odd or a threshold table; offsets from the current r... |
| `C118` | 木材集め / Wood Collector | #660 | effects.0.modeling: カード上に5ラウンド分の木材を予約配置するモデリング未確定（ラウンドスペースへの配置） |
| `D022` | 労働許可証 / Work Permit | #660, #661 | effects: "現在のラウンド数に持っている建設資材の数を加え、対応するラウンドにストックの人物を1人置く" - round+material arithmetic and future-round person placement need formalization / effects: whether ... |
| `D040` | 汚水溜め / Cesspit | — | effects: 語彙・基盤不足 — 残り全ラウンドスペースへレンガ1と猪1を交互に自動予約配置する操作（schedule_alternating_all_remaining_rounds）が語彙・エンジンに未定義 |
| `D041` | 馬力船 / Horse-Drawn Boat | — | effects: 語彙・基盤不足 — 残り全ラウンドスペースへ食料1と羊1を交互に自動予約配置する操作（schedule_alternating_all_remaining_rounds）が語彙・エンジンに未定義 |
| `D044` | 森の井戸 / Forest Well | — | effects: 語彙・基盤不足 — 所持木材数と同数の連続する次ラウンドスペース（最大R14）へ食料1を自動予約配置する操作が語彙・エンジンに未定義 |
| `D045` | 羊の井戸 / Sheep Well | — | effects: 語彙・基盤不足 — 所有羊数と同数の連続する次ラウンドスペース（最大R14）へ食料1を自動予約配置する操作が語彙・エンジンに未定義 |
| `D046` | ペレット圧縮機 / Pellet Press | — | effects: 語彙・基盤不足 — 1ラウンド1回の任意タイミング発動（once_per_round_anytime）で葦1を支払い次4ラウンドスペースへ食料1を予約配置する操作が語彙・エンジンに未定義 |
| `D067` | 刈り取りフック / Reap Hook | — | effects: 語彙・基盤不足 — 指定ラウンド集合（4,7,9,11,13,14）のうち次の3ラウンドへ自動予約配置する操作（schedule_next_n_from_set）が語彙・エンジンに未定義 |
| `D069` | 小温室 / Small Greenhouse | — | effects: 語彙・基盤不足 — 現在ラウンド+4/+7（14超は無視）への野菜予約配置と、該当ラウンド開始時の任意購入（食料1支払いで予約野菜を獲得）が語彙・エンジンに未定義 |
| `D091` | 鋤手 / Plowman | #660 | effects[0].steps[0].params.amounts: round_plus_4/7/10 for '現在ラウンドに4・7・10を足したスペース' needs dynamic round calculation formula / effects[0].steps[0].params.good: ... |
| `D106` | ウイスキー蒸留者 / Whisky Distiller | #660 | effects: anytime trigger window undefined (free action API not specified); classification stage 4 P7 round reservation + start of round gain |
| `D111` | 内装業者 / Interior Decorator | #660 | effects: place_on_round_spaces rounds parameter - 'next 6 rounds' needs specific round number calculation (current_round+1 to current_round+6, clamped at 14)... |
| `D147` | 罠づくり / Trap Builder | — | effects: 語彙・基盤不足 — 日雇い労働者使用時に次3ラウンドスペースへ（食料1・食料1・猪1）を予約配置する操作（schedule_future_round_resources）が語彙・エンジンに未定義 |
| `E119` | 土地相続人 / Land Heir | #660, #661 | effects[0].conditions: predicate 'current_round_lte' is custom; engine must evaluate round number at play time / effects[0].steps[0].operation: 'other' with ... |
| `E120` | くず回収者 / Scrap Collector | #660 | effects[0].steps[0].operation: 'other' with 'place_alternating_on_next_round_spaces' is custom; engine must support placing alternating resources on sequenti... |
| `E139` | ウサギ飼い / Bunny Breeder | — | effects: 語彙・基盤不足 — プレイ時に任意の未来ラウンドスペース1か所を選択し（対象ラウンド - 現在ラウンド）個の食料を予約配置する操作が語彙・エンジンに未定義 |

### V10_ANYTIME_FREE_ACTION: 「いつでも（anytime）」トリガーとフリーアクション受付窓（22枚）

- **対象外理由**: `anytime` / 各ラウンドいつでも1回のフリーアクション受付窓、手番境界・連続実行・取消禁止境界・再演ハッシュ契約が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `A071` | 掘り返しシャベル / Clearing Spade | #681 | anytime_free_action_window_and_deterministic_replay |
| `B032` | 煮沸釜 / Kettle | — | effects[0].trigger: any_time needs formal trigger definition / effects[0].steps[0].operation: multi-tier exchange (1/3/5 grain -> different food/points) need... |
| `C018` | 回転鋤 / Roll-Over Plow | #681 | effects[0].trigger: 'anytime' (いつでも) trigger not in vocabulary; free-action API for hand-boundary, consecutive execution, cancellation, replay hash undefined |
| `C046` | マンドリン / Mandoline | — | effects[0].trigger: 「各ラウンドに1度（Once per round）」の任意タイミング・フリーアクション受付窓の語彙が未確定（現行は round_start に限定されており、ラウンド開始後に野菜を獲得して支払うケースを表現できない）。 |
| `C057` | 生野菜 / Crudite | #681 | effects[1].trigger: 'anytime' (いつでも) trigger not in vocabulary; free-action API for hand-boundary, consecutive execution, cancellation, replay hash undefined |
| `C069` | 区画整理 / Land Consolidation | #681 | effects.0.timing: いつでも (at any time) exceeds the established trigger vocabulary; execution windows and replay ordering are not specified (same class as C018/... |
| `C087` | 左官屋 / Mason | #473 | effects[0].steps: a stone room carried on the card (このカードの上に石の部屋1を置く) has no vocabulary representation / effects[1].trigger: 'any time' (いつでも) triggers are u... |
| `C094` | 厩掃除人 / Stable Cleaner | #681 | effects[0].trigger: いつでも (at any time) exceeds the established trigger vocabulary; execution window, chaining, cancellation and replay hashing are undefined ... |
| `C101` | 屋台の所有者 / Stall Holder | — | effects[0].trigger: 'once per round at any time' is not in the trigger vocabulary; modeled as passive with frequency once_per_round (same gap as C009/C018) /... |
| `C104` | コレクター / Collector | — | effects[0].params.kind 'grant_private_action_space': an owner-only card action space has no established encoding (E161 and D023 stay needs_resolution for the... |
| `C115` | 種まき人 / Sower | #661 | effects.0.conditions: 「大進歩を建設したとき」に絞る既存 predicate がない（after_improvement は大小両進歩で発火）。raw_text で保持し未解決 / effects.1 (削除): 葦がカード上に蓄積し、いつでも供給へ移動または「種まき」アクションと交換可能。... |
| `C139` | 籠造りの妻 / Basketmaker's Wife | — | effects.1.timing: the at-any-time reed-to-food conversion exceeds the established trigger vocabulary; execution windows and replay ordering are not specified... |
| `C143` | 石買い付け人 / Stone Buyer | — | effects.1.trigger: once-per-round anytime exchange window (2 food -> 1 stone from next round on) lacks anytime free-action API vocabulary (timing confirmed i... |
| `D013` | こて / Trowel | #662 | effects: stone-renovation cost structure differs by current house (wood house: stone1 reed1 food1 per room; brick house: stone1 per room) needs formalization... |
| `D106` | ウイスキー蒸留者 / Whisky Distiller | #660 | effects: anytime trigger window undefined (free action API not specified); classification stage 4 P7 round reservation + start of round gain |
| `D114` | 種商人 / Seed Trader | — | effects: anytime free action trigger window undefined (like A071/D106); on_play stacking goods on card expressible but anytime purchase requires free action ... |
| `D122` | 粘土運搬人 / Clay Carrier | — | effects[1]: repeatable exchange action (2 food -> 2 brick) once per round needs grant_action or other formalization / effects[1]: 'anytime' timing scope need... |
| `D124` | 密使 / Emissary | — | effects: anytime exchange with uniqueness constraint on placed goods needs stateful tracking formalization / effects: 'food counts as a good' expands good ty... |
| `D130` | 日曜大工 / Recreational Carpenter | #679 | effects: end-of-work-phase trigger with negative condition (did not use Meeting Place) needs phase timing formalization / effects: 'without placing a person'... |
| `D162` | レンガ焼き / Clay Firer | — | effects: 語彙・基盤不足 — いつでも任意変換（2レンガ→1石 / 3レンガ→2石）の常時変換能力（anytime_conversion）が語彙・エンジンに未定義 |
| `E022` | ゲストルーム / Guest Room | — | effects.1.timing: the card is usable once per round at any time, which the trigger vocabulary cannot express; modeled as a round-end action |
| `E134` | 総合農家 / Omnifarmer | — | effects: 語彙・基盤不足 — 各収穫で収穫作物または新生家畜1個をカード上へ保管し、ゲーム中1回限り保管した異なる種別数2/3/4/5種に応じて3/5/7/9点を得る機構が語彙・エンジンに未定義 |

### V11_FARM_GEOMETRY_OPS: 農場幾何・畑上特殊操作・任意繁殖（22枚）

- **対象外理由**: 直交隣接・Z/L字形状・家隣接未使用マス・部屋間ギャップ収容、畑上特殊操作（空畑食料配置・残1品破棄播種・畑を減らさず収穫・即時種まき義務）、非繁殖フェイズ任意繁殖、大進歩交換、居住枠付与、物乞いカード直接取得が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B015` | 工作台 / Carpenter's Bench | — | effects[1].trigger: on_use_wood_accumulation needs formal trigger definition / effects[1].steps[0].operation: building pasture with only newly gained wood ne... |
| `B031` | 製陶所の敷地 / Pottery Yard | — | prerequisites[0]: has_pottery_or_upgrade predicate needs implementation / effects[0].steps[0].operation: adjacency check for 2+ unused farm spaces needs form... |
| `B038` | 建設予定地 / Future Building Site | #671 | prerequisites[0]: round_lte predicate needs implementation / effects[0].steps[0].operation: conditional farm space scoring (adjacent unused count as used whe... |
| `C099` | ガーデンデザイナー / Garden Designer | #726 | effects[0].params.kind 'place_food_on_empty_fields': no vocabulary kind covers putting an arbitrary amount of food onto empty fields (place_food_on_card targ... |
| `C104` | コレクター / Collector | — | effects[0].params.kind 'grant_private_action_space': an owner-only card action space has no established encoding (E161 and D023 stay needs_resolution for the... |
| `C117` | 補助作業員 / Legworker | #671 | effects.0.conditions: orthogonal adjacency predicate between board action spaces (including expansion board edges per Appendix p.4) is not in docs/bga-card-e... |
| `D001` | ジグザグ鍬 / Zigzag Harrow | — | effects: zigzag/L-shape field-placement condition (テトリスS/Z形) needs precise geometry formalization / effects[0].steps: plow_field amount and adjacency/scope p... |
| `D008` | シダの胞子 / Fern Seeds | #661 | effects: "この小麦はすぐにまかなければならない" - the immediate-sow obligation on the gained grain is a follow-up action that needs formalization / play.prerequisites: 空の畑1と栽培... |
| `D027` | 再教育 / Retraining | — | effects: 語彙・基盤不足 — 改築した手番終了トリガー（end_of_renovation_turn）および所有大進歩の交換操作（exchange_major_improvement: 家具製作所→製陶所 / 製陶所→カゴ製作所）が語彙・エンジンに未定義 |
| `D033` | 避暑地の別荘 / Summer House | #661 | effects: "石の家に住んでいれば" - stone-house condition needs formalization / effects: "家と縦横に隣接する未使用スペースそれぞれにつきボーナス2点" - adjacency and empty-space counting need geomet... |
| `D070` | わら肥料 / Straw Manure | #661 | effects[0].steps[0].params.options[0].effect: add_good_to_single_crop_type_fields with max_fields=2 needs vocabulary confirmation / effects[0].trigger: harve... |
| `D071` | 植え替え / Changeover | #661 | effects[0].conditions: predicate for 'field with exactly 1 good after harvest' not in vocabulary / effects[0].steps[0].params.options[0].effect: compound ope... |
| `D072` | 厩舎肥料 / Stable Manure | #661 | effects[0].steps[0].params.amount: count of stables as dynamic amount per harvest not fully formalized / effects[0].steps[0].params.good: 'any_harvested' mea... |
| `D085` | 読書家 / Reader | #661 | effects[0].conditions: occupation_count min=6 for '職業が6枚' - draft variant 7枚 is separate flag / effects[0].steps[0].params.kind: grant_residence_slot not in ... |
| `D148` | 屋内飼育の専門家 / Domestician Expert | — | effects[0].steps[0].operation: modify_capacity with scope 'pasture_capacity_between_rooms' needs formalization - this is a novel capacity type / effects[0].s... |
| `D165` | 猪追い / Pig Stalker | — | effects: 語彙・基盤不足 — ボード上で使用した家畜累積スペースに上下（垂直）隣接するアクションスペースに自分の人物がいる条件（own_worker_vertically_adjacent）が語彙・エンジンに未定義 |
| `D167` | 純血種の育成者 / Pure Breeder | #672 | effects: 語彙・基盤不足 — 非収穫ラウンド終了時トリガー（end_of_non_harvest_round）での任意1種家畜繁殖（breed_one_animal_type、繁殖フェイズ扱いではない）が語彙・エンジンに未定義 |
| `E070` | 輪作畑 / Crop Rotation Field | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary; whether/how a minor improvement acts as a farmyard field is... |
| `E112` | 穀物泥棒 / Grain Thief | — | effects.0.trigger: exact trigger name for 'harvesting a grain field' not in vocabulary; 'harvest_field_phase' used provisionally / effects.0.conditions: pred... |
| `E138` | 家畜の専門家 / Livestock Expert | — | effects: 語彙・基盤不足 — プレイ時（R11以前）に任意家畜1種を選択し現在の農場保有頭数を2倍にする動的獲得操作（double_animal_count）が語彙・エンジンに未定義 |
| `E149` | 真夜中の柵作り / Midnight Fencer | — | effects: 語彙・基盤不足 — 最終収穫開始時に他プレイヤーの未建設柵を各最大2本取得し無料建設（上限15本超過可）する操作が語彙・エンジンに未定義 |
| `E159` | 老いた守銭奴 / Old Miser | #726 | effects.0 kind 'feeding_requirement_modifier' has no precedent (nearest requirement modifier: E030 newborn_food_requirement) / effects.1 kind 'family_score_o... |

### V12_INTERACTION: 他プレイヤーへの課税・資源移転・行動者/影響者ターゲット（11枚）

- **対象外理由**: 他プレイヤーのスペース利用時課税（支払不能時使用不可）、行動者（`acting_player`）への直接付与/移転、`decision_owner: affected_player` の独立選択解決順序が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B042` | 森の宿屋 / Forest Inn | #726 | effects.0.public_space: 'grant_public_action_space' and mandatory pre-use 1-food tax by non-owner users are not yet in docs/bga-card-effect-vocabulary.md (3-... |
| `B138` | 森の守護者 / Forest Guardian | #726 | effects.1.tax: mandatory pre-use 1-food tax paid by another player to owner (blocking use if 0 food) has no established vocabulary (same gap as C051; interpr... |
| `C051` | 漁網 / Fishing Net | #661 | effects[0].steps[0].params.kind: 'tax_space_use' operation kind not in vocabulary / effects[0].notes: returning-home-phase refill (帰宅フェイズ補充) not expressible ... |
| `C162` | 森林所有者 / Forest Owner | #726 | effects: 'grant_public_action_space' (acting player gets 3 wood + owner 1 wood; owner using gets 4 wood) and acting_player recipient are not in docs/bga-card... |
| `D128` | 建設の獅子 / Building Tycoon | #726 | effects: reaction to opponent's build with immediate build action needs trigger formalization / effects: payment to specific player (not supply) and 'exactly... |
| `D139` | 議長 / Chairman | #726 | effects: 語彙・基盤不足 — 他プレイヤーの会合場所使用のアクション解決前トリガー（before_other_player_worker_space）および双方同時食料1獲得が語彙・エンジンに未定義 |
| `D159` | 葦売り / Reed Gourd Merchant | #726 | effects: 語彙・基盤不足 — いつでも葦1→食料3変換に対し他プレイヤーが食料2支払い（うち所有者が受領）で阻止できる交渉・妨害プロトコルが語彙・エンジンに未定義 / bga.base_2016: BGA未実装・永久無効化カードのため印刷カード確認待ち（公式英名は Compendium v4.1 で Re... |
| `E081` | 錬金術師の研究室 / Alchemists Lab | #726 | effects: no established modeling for a card acting as a universal action space usable by every player (not a farmyard space). Source rule text confirmed by J... |
| `E149` | 真夜中の柵作り / Midnight Fencer | — | effects: 語彙・基盤不足 — 最終収穫開始時に他プレイヤーの未建設柵を各最大2本取得し無料建設（上限15本超過可）する操作が語彙・エンジンに未定義 |
| `E160` | 海藻集め / Kelp Gatherer | #726 | effects.0.steps[0]: recipient 'そのプレイヤー' (the acting player) has no established encoding (A050 passes a gain to all_other_players via nested 'target' param; n... |
| `E167` | 酪農家 / Dairy Crier | #726 | effects.0.steps[0]: 'each player chooses' — the decision belongs to each affected player (decision_owner affected_player has no usage precedent; E009-style c... |

### V13_CARD_ACTION_SPACE: カード自体のアクションスペース化（10枚）

- **対象外理由**: 全員利用可能な公開アクションスペース、所有者専用の個人アクションスペース（ラウンド帯分岐・複合アクション付き）、個人累積スペースの動的生成が未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `B042` | 森の宿屋 / Forest Inn | #726 | effects.0.public_space: 'grant_public_action_space' and mandatory pre-use 1-food tax by non-owner users are not yet in docs/bga-card-effect-vocabulary.md (3-... |
| `C039` | アトリエボート / Studio Boat | — | effects[]: 「1〜3人プレイではこのカードを『小劇場』（『漁』と同じ効果）と見なす」追加アクションスペース化の効果が語彙未定義で未構造化（notes 記載のみ）。あわせて前提条件名が非標準の occupations_played_count になっている。 |
| `C104` | コレクター / Collector | — | effects[0].params.kind 'grant_private_action_space': an owner-only card action space has no established encoding (E161 and D023 stay needs_resolution for the... |
| `C162` | 森林所有者 / Forest Owner | #726 | effects: 'grant_public_action_space' (acting player gets 3 wood + owner 1 wood; owner using gets 4 wood) and acting_player recipient are not in docs/bga-card... |
| `D023` | 開拓者の魂 / Pioneering Spirit | — | effects: 語彙・基盤不足 — 所有者専用アクションスペース（owner_only_action_space）の動的生成およびラウンド帯別効果（R3-5: 改築、R6-8: 野菜/猪/牛1）が語彙・エンジンに未定義 |
| `D051` | アーチ道 / Archway | — | effects: 語彙・基盤不足 — 全員使用可能なカード上アクションスペース生成（public_action_space）および帰宅フェイズ直前の未使用スペースへの再配置アクション（relocate_worker_before_return_home）が語彙・エンジンに未定義 |
| `D116` | 樹木検査人 / Tree Inspector | #682 | effects: personal_accumulation_space not in standard vocabulary; stone_accumulation_space_revealed is in vocabulary (2026-11-09 supplement); move_all_goods_o... |
| `D127` | 稼ぎ頭 / Hardworking Man | — | effects: card becomes exclusive action space with compound action (3 actions in one) needs action-space formalization / effects: condition 'every other playe... |
| `E081` | 錬金術師の研究室 / Alchemists Lab | #726 | effects: no established modeling for a card acting as a universal action space usable by every player (not a farmyard space). Source rule text confirmed by J... |
| `E161` | パン職人の長老 / Elder Baker | #682 | effects.0 kind 'grant_private_action_space' has no precedent (D023 owner-only action space is needs_resolution; B042 covers a public space only) / effects.0.... |

### V14_CARD_AS_FIELD: カード自体の畑化（特殊作物畑・カード畑収穫フック）（8枚）

- **対象外理由**: 小進歩カードの仮想畑化（特定作物専用・木材/石材播種・畑1扱い/播種3扱い）およびカード畑からの収穫・最終品物除去フックが未整備。

| カードID | カード名（日 / 英） | 進行中PR | 仕様JSON上の不足理由（要約） |
|---|---|---|---|
| `C070` | レタス畑 / Lettuce Patch | #682 | effects.0.modeling: this card itself becomes a field that can only grow vegetables; a minor improvement acting as a farmyard field has no established modelin... |
| `D025` | 魔女の踊り場 / Witch's Dance Floor | #683, #729 | identity.kind: multi_type (field + occupation + big-improvement oven); exact kind assignment not confirmed / play.cost: unknown (unimplemented card) / play.p... |
| `D075` | 樹木畑 / Wood Field | #682, #683, #729 | effects[0].steps[0].params: count_as_field with crop_type='wood' and sow_harvest_like='grain' needs vocabulary confirmation / effects[0].steps[0].params.amou... |
| `E068` | サクランボ果樹園 / Cherry Orchard | #683, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition - this creates a virtual field on the card / trigger 'harvest_field_phase' w... |
| `E069` | スイカ畑 / Melon Patch | #683, #727, #729 | operation 'modify_capacity' with 'add_field_like' needs formal engine definition / trigger 'harvest_field_phase' with predicate 'harvested_last_vegetable' ne... |
| `E070` | 輪作畑 / Crop Rotation Field | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary; whether/how a minor improvement acts as a farmyard field is... |
| `E072` | アーティチョーク畑 / Artichoke Field | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary (BQ-7 / R-C1). Re-checked 2026-11-24: JA p=2681 + EN list co... |
| `E080` | 石の庭 / Rock Garden | #682, #683, #729 | effects: card-as-field modeling ('this card is a field') is not covered by the effect vocabulary (R-C1). Re-checked 2026-11-24: JA p=2673 + EN list confirm '... |
