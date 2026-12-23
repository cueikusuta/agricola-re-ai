# arena-3カード仕様修正の残りチェックリスト53枚の棚卸し（Issue #2351・分割1/2）

- 対象: PR #785本文の残りチェックリスト53枚（後継Issue #2269の分割1/2）。53枚の一覧は
  PR #801 §1「53枚の棚卸し」表（`docs/open-pr-triage-2026-12-04.md` §3 の保留90件のうち #785 が触れた53枚）と一致する。
- 判定基準: 台帳 `data/bga-card-base-ledger.csv` の `card_text`／`prerequisite` 列を正とし、
  仕様JSON `data/bga-card-specs/<ID>.json` と Rust 実装（`src/cards/` 配下の定義とハンドラ）の一致を1枚ずつ確認した。
- 確認時点: 作業ブランチ HEAD（= origin/main `aff25db1`、2026-12-23時点）。
- 範囲: 読み取りのみ。仕様JSON・台帳・カード定義・テストは一切変更していない（修正自体は分割2/2）。
- 判定の比較先: PR #785（部分適用で未マージ）と、53枚を棚卸しした PR #801 §1〜§7 のカード別修正内容。
  #801 も未マージのため、その修正内容のうち現行 main に反映された項目と未反映の項目が混在する。本書はそれを区別する。
- 表記: 「仕様」= 仕様JSON、「Rust」= Rust実装。「未適用」= #801 チェックリストの修正項目のうち
  現行 main に反映されていないもの。印刷テキスト（台帳 `card_text`）と現状が一致していて #801 案と
  形だけ異なるものは「等価」と記し、語彙更新で不要になった項目は §2 にまとめる。

## 1. サマリ

| 分類 | 枚数 | カード |
|---|---|---|
| A. 仕様・Rustとも #801 チェックリスト反映済み | 18 | A042 A045 A046 A065 A069 A146 A150 A152 A156 B008 C010 D005 D047 D078 E043 E044 E046 E113 |
| B. 仕様のみ未適用（Rustは適用済み・等価または据え置き判断） | 13 | A010 A061 B107 C055 C106 C142 D006 D007 D009 D019 D081 E041 E042 |
| C. 仕様・Rustとも未適用あり | 21 | A022 A039 A040 A043 A049 A062 A151 A154 A157 A158 A159 B018 B019 B021 C017 C073 D004 D026 D028 D035 E038 |
| D. 仕様は適用済み・Rust未実装 | 1 | B069 |

残チェックリストの大半は #801 案のまま未反映。特に P0（効果の向き・対象が逆）系は
A039（得点の受け取り手）・A158（対象と交換の中身）・A159（木材と食料の向き）が
仕様・Rust とも旧形のまま残っている。A154 は #801 で Issue #787 §4 に切り分けられた対象外だが、
割り当て時点の指摘（対象に集会所が欠ける・得点の受け取り手）は現行でも未適用である。

## 2. 語彙・基盤の変化で #801 案が陳腐化した項目（分割2/2でそのまま適用しないこと）

- `boar` → `wild_boar`（D009）: Issue #423 の語彙統一以降、`docs/bga-card-effect-vocabulary.md` は
  `wild_boar`・`brick`・`wheat` を「仕様JSON・テスト契約で使わない別表記」とし `boar` を正本としている。
  D009 現行仕様の `boar` は正であり、#801 案のこの置換は適用不要。
- 帰宅フェイズ基盤（A151/A152/A157）: #801 時点は「spec のみ・エンジン dormant」だったが、
  `src/returning_home.rs` と帰宅フェイズ配線が着地し、A152 は実装済み
  （`ReturningHomePlayOccupationIfLessonsEmpty { food_cost: 1 }`、src/returning_home.rs）。
  A151 も `ReturningHomeCopyEffect` を定義に持つが、copy 自体は未接続（dormant、§3 の A151 行参照）。
  A157 は `StartRoundGainIfLessonsOccupants { min: 1 }` のまま（条件逆転・ラウンド開始トリガー）。
- B008 露店の「2麦二重計上」疑い（#801時点は Issue #556 P1-2 で判断待ち）: 現行 main は
  play.cost 小麦1＋野菜1獲得で spec・Rust（src/cards/band_b.rs、cost: vec![(Good::Grain, 1)]）・
  テストが一致しており解決済み。
- D005 の実装 hold（#801 §8）: `CardRequirement::MinimumSownFields` が存在し、
  spec（`cultivated_fields_at_least: 1`）・Rust（`MinimumSownFields(1)`）とも前提を表現済み。
- A151/A152/A157/D009/D005/B008 の確定記録として #801 が `docs/rule-decisions.md` への
  2026-12-07 追記を予定していたが、現行 main の rule-decisions.md に当該エントリは存在しない（#801 未マージのため）。
  分割2/2で修正を適用する場合は改めて確定記録を残すこと。

## 3. カード別詳細（53枚）

「台帳の正」は判定に使った台帳列の要約。前提の修正要求は台帳 `prerequisite` 列、
効果の修正要求は `card_text` 列（#801 §1〜§6 の各カード行）に基づく。

### A帯（22枚）

| カード | 台帳の正 | 仕様現状 → 未適用 | Rust現状 → 未適用 |
|---|---|---|---|
| A010 板張りの小屋 | 前提「まだ木の家」 | `play.prerequisites: []` → **前提なし** | `Prerequisite HouseIs(Wood)` あり（src/cards/per_card/A010.rs） |
| A022 電報 | 前提「ストックに柵が1本以上ある」 | 前提なし・`bga_checked` → **前提なし**（#801案: 柵在庫述語が無いため raw_text＋`needs_resolution`） | **定義なし**（未実装カード） |
| A039 礼拝所 | 前提「職業2」。「ここを使ったプレイヤーはボーナス3点」 | 前提なし＋得点ステップ `target: owner` → **前提なし・得点の受け取り手が所有者のまま**（#801案: スペース使用者 `acting_player`） | **定義なし**（未実装カード） |
| A040 陶工の中庭 | 前提「未使用の農場が7スペース以下」 | 前提なし・`bga_checked` → **前提なし**（#801案: raw_text＋`needs_resolution`。未使用農場スペース上限の述語なし） | legacy 定義あり（`PlaceClayOnUnusedFarmyard`、src/cards/mod.rs）→ **前提なし** |
| A042 森の湖畔荘 | 漁→木材／森林→食料 | effects[1] の対象 `forest` のみ（#801案どおり） | `gain(Fishing→Wood, Forest→Food)`（presets.rs）→ 適用済み（小さな森・林に拡大していない） |
| A043 堆肥 | 前提「家畜1」。厩1軒以上建設ごとに先3ラウンド食料1 | 前提なし → **前提なし**（#801案: raw_text＋`needs_resolution`。家畜頭数の述語なし） | 効果は印刷どおり（`AfterStableBuildPlaceFoodOnRoundSpaces`）→ **前提なし** |
| A045 防火用貯水池 | 前提「まだ木の家」 | `house_is: wood` あり → 適用済み | `HouseIs(Wood)` あり → 適用済み |
| A046 蹄ナイフ | 前提「ちょうど牧場1」 | `pasture_count n=1 max=1` → 適用済み | `ExactPastureCount(1)` → 適用済み |
| A049 営巣地 | 前提「職業1」 | 前提なし → **前提なし** | 効果は印刷どおり（葦原の葦置きごとに食料1、`StartRoundGainIfAccumulationGrew`）→ **前提なし** |
| A061 箕 | 前提「パン焼き進歩」。パンマーク進歩のレートで小麦1を食料に | 前提なし＋`food_per_grain: 2` 固定 → **前提なし・レート固定のまま**（#801案: 使用した進歩のレート参照） | 実装済み（src/cards/per_card/a061.rs）: 焼き印進歩ゲート（`can_bake_bread` 系）＋レート1→2。レート2は実装側コメントで Consul Dirigens 出典と契約ケースにより確定記録済み |
| A062 樽詰ビール | 前提「ストックに小麦2」 | 前提なし → **前提なし** | 交換表は印刷どおり（小麦1/2/3→食料3＋ボーナス0/1/2点）→ **前提なし** |
| A065 ペレット種子 | 前提「畑3」 | `field_count: 3` → 適用済み | `MinimumFields(3)` 系あり → 適用済み |
| A069 大温室 | 前提「職業2」 | `occupation_count_gte: 2` → 適用済み | `MinimumOccupations(2)` あり → 適用済み |
| A146 倉庫管理係 | 食料の累積スペースからちょうど2/3/4/5取るごとに石材/葦/レンガ/木材 | `any_food_accumulation`＋`food_taken` 表 → 適用済み | `AccumulationMatcher::Food`＋Exact モード（src/cards/band_a.rs）→ 適用済み（小劇場・集会所も含む） |
| A150 舞台の裏方 | 他プレイヤーが小劇場を使うたび柵/厩/部屋の建設から1つ | 対象 `traveling_players`＋3択 → 適用済み | `A150Stagehand`（TravelingPlayers＋柵/厩/部屋の選択、src/other_player_interrupt_t3_ops.rs）→ 適用済み |
| A151 吟遊楽人 | 各帰宅フェイズのはじめに、ラウンド1〜4のスペースが1か所だけ空いていれば効果 | `trigger: round_start`＋`optional: false`＋`round_space_unused` に件数指定なし → **トリガー・任意性・ちょうど1か所の3点とも旧形** | `StartRoundCopyUnusedRoundSpace`（round start copy）は dormant no-op（src/card_events/round.rs、ラウンドスペース効果の no-worker 実行は語彙なし）。`ReturningHomeCopyEffect` は定義に含むが A151 用の帰宅フェイズ配線なし → **copy 効果自体が未接続** |
| A152 夜学生 | 帰宅フェイズに授業から戻したプレイヤーが0人なら食料1で職業1枚 | `returning_home_phase`＋`lessons_returned_count equals 0`＋`needs_resolution` → 適用済み | 実装済み（src/returning_home.rs、4人限定は `MinimumPlayers(4)`） → 適用済み |
| A154 主計官 | 他プレイヤーが食料の累積スペースを使うたび、そのプレイヤーに小麦1を渡せばボーナス1点 | 対象 `[fishing, traveling_players]`＋得点 `target: owner` → **集会所（meeting_place）が欠ける・得点の受け取り手が所有者のまま** | `A154Quartermaster`（`Fishing|TravelingPlayers` 限定＋`owner.bonus_points += 1`、src/other_player_interrupt_t3_ops.rs）→ **同じ2点が未適用**。#801では Issue #787 §4 担当として対象外（仕様JSONは1バイトも変更しない方針）。割り込み基盤自体は着地済み |
| A156 買い付け人 | 葦/石材/羊/猪の累積スペース。食料1を渡せば同じ品物1を共通ストックから | 対象5スペース＋食料1→使用者＋同品物を共通ストックから → 適用済み | `A156Buyer`（`A156GainedItem::from_space`: 葦/石材/羊/猪、src/other_player_interrupt_t3_ops.rs）→ 適用済み |
| A157 ボヘミアン | 帰宅フェイズのはじめに授業が1か所以上空いていれば食料1 | `trigger: round_start`＋条件 `lessons_occupants_at_least n=1` → **トリガー旧形＋条件が逆（占有あり→空きあり）** | `StartRoundGainIfLessonsOccupants { min: 1 }`（src/cards/presets.rs）→ **同じく条件逆転・ラウンド開始トリガーのまま**（#801案: 帰宅フェイズ＋`lessons_space_unoccupied: 1`） |
| A158 台所の芸術家 | 他プレイヤーが小劇場を使うたび小麦/羊/野菜1→食料4/5/7の任意選択1つ | 対象 `forest`＋交換「食料4→木材1」 → **対象・交換の中身とも別効果のまま** | `a158_on_other_forest`（forest・食料4→木材1、src/other_player_interrupt_t3_ops.rs）→ **同じく別効果のまま**（#801案: 対象 `traveling_players`＋`optional_exchange`） |
| A159 海の指物師 | 他プレイヤーが漁/葦原を使うたび、所有者の木材1を渡せば共通ストックから食料2/3 | 対象 `[fishing, clay_pit]`＋木材の受け渡し方向が逆＋食料の供給元が逆 → **対象・双方の向きとも旧形** | **定義なし**（未実装カード） |

### B帯（6枚）

| カード | 台帳の正 | 仕様現状 → 未適用 | Rust現状 → 未適用 |
|---|---|---|---|
| B008 露店 | 小麦1→野菜1（cost grain:1）。手札に回す | cost 小麦1＋野菜1獲得・`left_neighbor_hand` → 適用済み（#801時点の判断待ち項目は §2 のとおり解決済み） | `cost: vec![(Grain,1)]`＋`OnPlayGain vegetable`（src/cards/band_b.rs）→ 適用済み |
| B018 草地鍬 | 前提「職業2と建設資材1」。ラウンド数を建設資材ぶん足し畑1を置き、そのラウンドのはじめに耕せる | 前提2件あり（職業2＋raw_text建設資材1）だが ①ラウンド開始の耕作が `optional: false`（#801案: `optional: true`） ②raw_text前提があるのに `bga_checked`（#801案の fail-closed 規則は現行 builder に未導入） | 前提2件あり（`MinimumOccupations(2)`＋`MinimumBuildingMaterials(1)`、src/cards/per_card/b018.rs）→ 適用済み。耕作は自動実行（任意選択チャネルなし・置けない畑は何もしない） |
| B019 突き鋤 | 前提「職業1」。ゲーム中2回 | 前提なし＋`frequency: once_per_game` → **前提なし・回数が旧形** | `use_limit: Some(2)` で回数は適用済み（src/cards/counter_cards.rs）→ **前提なし** |
| B021 干し草小屋 | 前提「職業1」。小麦1以上を入庫するたびカード上の食料1を得る | 前提なし＋`trigger: after_wood_gain` → **前提なし・トリガー旧形**（#801案: 小麦の入庫 `after_good_gain`） | `AfterWorkerGainFromCard { space: GrainUtilization }`（src/cards/counter_cards.rs）→ **労働スペース使用トリガーで入庫トリガーと不一致**＋前提なし |
| B069 陶工市 | いつでもレンガ3＋食料2でこの先2ラウンドへ野菜1 | `trigger: anytime`＋`optional: true`＋`played_area` → 適用済み。`needs_resolution` は V10 anytime 窓契約（allowed_windows・undo 境界等）が語彙/エンジンで未確定のため | **定義なし**（未実装カード。V10 語彙未確定に依存） |
| B107 召使 | 石の家に住み次第、残り全ラウンドスペースに食料3ずつ置く | `round_start`＋`house_is stone`＋食料3獲得の旧等価形 → **印刷形（残りラウンドスペースへの配置）の仕様修正は未適用** | `StartRoundGain { food 3, house: Stone }`（src/cards/presets.rs）→ 等価実装。#801 §6-4 で「結果は同じなので据え置き」と判断済み |

### C帯（6枚）

| カード | 台帳の正 | 仕様現状 → 未適用 | Rust現状 → 未適用 |
|---|---|---|---|
| C010 二段ベッド | 前提「大きい進歩2」 | `major_improvement_count: 2` → 適用済み | `MinimumMajorImprovements(2)`（src/cards/per_card/c010.rs）→ 適用済み |
| C017 新しい畑 | 前提「ちょうど畑タイル3」。出したときすぐ畑1を耕せる（任意） | `field_count n=3` のみ（max なし）＋耕作 `optional: false` → **ちょうど3の表現・任意化の2点が未適用** | `ExactFieldCount(3)`（ちょうど3は適用済み、src/cards/band_c.rs）。耕作は `auto_plow_fields` の自動実行 → **任意選択チャネルなし** |
| C055 アトリエ | 食料供給フェイズに木材/レンガ/石材1→食料2/2/3を**ちょうど1つ**選ぶ | 3つの交換が1効果内の直列ステップ → **「ちょうど1つ」の制約が未表現**（#801案: `choice max_choices: 1`） | `HarvestFeedingOptionalExchange` の3択（src/cards/band_c.rs）→ 適用済み |
| C073 海藻肥料 | 毎回小麦1。ラウンド11以降は代わりに野菜1でもよい（= R11以降は小麦または野菜の選択） | 効果1が `round_in [1..10]` の小麦＋効果2が R11以降の野菜任意 → **R11以降に小麦の選択肢が残らない**（#801案: 選択、野菜は `from_round: 11`） | `AfterSowGainWithRoundAlternative`: R11以降は野菜固定（src/card_events/action_handlers.rs）。after-sow dispatcher が選択で停止できない制約を変種コメントに記録 → **選択は未実装（記録済みのエンジン制約）** |
| C106 じゃがいも収穫者 | 畑フェイズに畑から得た野菜1につき食料1 | 効果2が `amount: 1` 固定 → **野菜ごとの式が未表現**（#801案: `per(count(vegetable_taken_from_field), 1)`） | `HarvestFieldGain { rule: VegetablesHarvested }`（src/cards/band_c.rs）→ 適用済み |
| C142 てき屋 | そうするなら他のプレイヤーは全員小麦1を得る | steps[2] の `all_other_players` が params 内（#801案: step 直下の target） → **表現位置が未修正** | `AfterWorkerOptionalBundleGain` で他プレイヤー全員に小麦1（src/cards/band_c.rs）→ 適用済み |

### D帯（12枚）

| カード | 台帳の正 | 仕様現状 → 未適用 | Rust現状 → 未適用 |
|---|---|---|---|
| D004 横挽きの木材 | 前提「職業3」。左の手札へ | 前提なし（post_play `left_neighbor_hand` は適用済み）→ **前提なし** | `PostPlayDestination::LeftNeighborHand` 適用済み、効果はストックの石材数ぶん木材（src/cards/presets.rs）→ **前提なし** |
| D005 畑の粘土 | 前提「栽培中の畑1」 | `cultivated_fields_at_least: 1` → 適用済み | `MinimumSownFields(1)`（src/cards/band_d.rs）→ 適用済み（#801時点の hold は解消） |
| D006 珪化木 | 前提「職業2」 | 前提なし → **前提なし** | `MinimumOccupations(2)` あり（src/cards/band_d.rs）→ 適用済み |
| D007 三つ又の矛 | 前提「ラウンド3/6/9/12に出す」。左の手札へ | 前提なし（post_play `left_neighbor_hand` は適用済み）→ **前提なし** | `OnPlayGainIfRound`×4（3/6/9/12→食料3/4/5/6）でラウンドゲートは等価適用済み → **前提の明記なし（等価）** |
| D009 獲物の交換 | 羊2を猪1と牛1に交換。左の手札へ | cost null＋前提なし（#801案: `cost: []`＋前提 羊2。交換 give 羊2 が支払いを兼ねるため意味は等価）→ **前提の明記なし（等価）**。`boar` → `wild_boar` は §2 のとおり適用不要 | `cost: vec![]`＋`MinimumAnimals(sheep, 2)`＋`OnPlayExchange { give: [sheep, sheep], give_is_cost: false }`（src/cards/per_card/d009.rs）→ 適用済み |
| D019 粉砕鋤 | 前提「職業1」 | 前提なし → **前提なし**（#801 §6-2: 追加は1行のみ） | `MinimumOccupations(1)` あり（src/cards/band_d.rs）→ 適用済み |
| D026 大工の敷地 | 「家具製作所」か「井戸」を小進歩アクションでも建てられる。もしくは両方を大進歩1回で | 効果1（`allow_major_via_minor`）のみ → **第2効果（両方を大進歩1回で建設）が欠落** | `Passive AllowMajorViaMinor` のみ（src/cards/presets.rs）→ **同じく第2効果が欠落** |
| D028 書き机 | 前提「職業2」 | 前提なし → **前提なし** | **定義なし**（未実装カード） |
| D035 飼料部屋 | 1/2/3/4+人ゲームで家畜7/5/4/3頭ごとにボーナス1点 | `player_count_table` が `2:7 / 3:5 / 4:4 / 4+:3` → **人数キーが1人ずれのまま**（#801案: 2/3/4人 = 5/4/3 頭ごと＋端数切り捨て式） | `LivestockThresholds` が 2p:7 / 3p:5 / 4p:4（src/cards/band_d.rs）→ **同じく1人ずれ・4人用の「3」欠け** |
| D047 教会墓地 | 前提「前のカード10枚」 | `cards_in_front: 10` → 適用済み | 前提あり → 適用済み |
| D078 葦の池 | 前提「職業3」 | `occupation_count: 3` → 適用済み | 前提あり → 適用済み |
| D081 屋根梯子 | 改築のたび支払う葦1軽減。そのアクションの終わりに石材1 | 割引と石材獲得が同一 `after_renovation` 効果内 → **割引のタイミング（支払い前 `when_buying`）が未分離** | `Passive RenovationReedDiscount(1)`＋`AfterRenovationGain stone`（src/cards/presets.rs）→ 適用済み（分離形） |

### E帯（7枚）

| カード | 台帳の正 | 仕様現状 → 未適用 | Rust現状 → 未適用 |
|---|---|---|---|
| E038 釣竿集め | 前提「職業3」 | 前提なし → **前提なし** | 効果は印刷どおり（漁ごとに木2まで置き、1/4/7/10本目を除き1点、src/cards/counter_cards.rs）→ **前提なし** |
| E041 泥水 | 前提「前のカード5枚」。偶数ラウンドへ食料1とレンガ1を交互（食料から） | 前提あり（適用済み）。効果が食料・レンガの両ステップとも `remaining_even` 全体 → **交互配置が未表現** | 交互 payloads（食料から始まり食料/レンガ交互、src/cards/band_e.rs）→ 適用済み |
| E042 水路 | 前提「大きい進歩の井戸」。牛1・小麦1・牛1を次の3ラウンドへこの順で | 前提あり（適用済み）。`amounts` の順序は正しいが `rounds: 3` が未明示 → **ラウンド数の明示が未適用** | `Offsets [1,2,3]`＋牛/小麦/牛（src/cards/band_e.rs）→ 適用済み |
| E043 納屋の猫 | 前提「厩1」。厩1/2/3/4→この先2/3/4/5ラウンド | `stable_count: 1`＋閾値表 → 適用済み（閾値表は #801 も印刷どおりで妥当と判断） | `MinimumStables(1)`＋`ByStableCountThresholds [(1,2),(2,3),(3,4),(4,5)]`（src/cards/band_e.rs）→ 適用済み |
| E044 飼料ビート | 前提「畑タイル3」。未プレイの奇数ラウンド全てに食料1 | `at_least_fields: 3`＋`remaining_odd` → 適用済み（述語名は #801 案と異なるが同義） | 前提あり → 適用済み |
| E046 睡蓮の池 | 前提「ちょうど職業2」。次の2ラウンドへ食料1 | `occupation_count n=2 max=2`＋`rounds: 2` → 適用済み | 前提あり → 適用済み |
| E113 教母 | 「家族を増やす」アクションのたび野菜1（強制） | `after_family_growth`＋`optional` 未指定（= 強制）→ 適用済み | 実装・テスト済み → 適用済み |

## 4. 分割2/2への申し送り（メカニズム別の残り作業のあたり）

1. **前提（play.prerequisites）の追加のみで完結するカード**（台帳 `prerequisite` 列との機械的差分）:
   A010 A022 A039 A040 A043 A049 A062 B019 B021 C017 D004 D006 D007 D019 D028 E038
   （Rust側も前提を持たないのは A022 A039 A040 A043 A049 A062 B019 B021 D004 D028 E038）。
   A022/A040/A043/B018 は対応述語が語彙に無いため #801 §4-1 の raw_text＋fail-closed 方針が前提
   （現行 builder には同規則が未導入で、`bga_checked` のままになっている点も未適用）。
2. **効果の向き・対象の修正（P0系）**: A039（得点を使用者へ）・A154（集会所を対象へ＋得点を使用者へ、#787 §4との調整要）・
   A158（対象を小劇場へ＋交換を小麦/羊/野菜→食料4/5/7へ）・A159（対象を漁/葦原へ＋木材・食料の向き）。
   A158/A159 の Rust 側ハンドラ（src/other_player_interrupt_t3_ops.rs）も同時に要修正。
3. **帰宅フェイズ（A151/A157）**: A151 は spec の trigger/任意性/ちょうど1か所に加え、Rust の copy 効果の接続が残る。
   A157 は spec・Rust とも条件の逆転修正＋帰宅フェイズ移行が残る（基盤は A152 で実績あり）。
4. **選択系の表現と実装**: C055（仕様を choice 1つに）・C073（R11以降の選択、Rust は記録済みの dispatcher 制約）・
   C017/B018（耕作の任意化、Rust は自動耕作）。
5. **効果量・人数キー**: D026（第2効果の追加、spec・Rust 両方）・D035（人数キーの1人ずれ、spec・Rust 両方）。
6. **Rust 未実装の仕様適用済みカード**: B069（V10 anytime 窓契約の確定が先行条件）。
7. **Rust 未実装カード（定義ごと無い）**: A022 A039 A159 B069 D028。A040 は legacy 定義あり（前提なし）。

## 5. 検証

- 本書は読み取りのみの棚卸しであり、データ変更を含まない（`git status` では本書の追加のみ）。
- `python scripts/validate_card_catalog.py`、`python scripts/validate_bga_card_specs.py` を実行し
  エラーがないことを確認した（ローカル cargo は本ホストで無効のため、Rust の確認は読み取りによる
  定義・ハンドラの目視照合。cargo 関係は GitHub Actions に委任、AGENTS.md §18・
  `agricola-local-cargo-limits` スキルの制約に従う）。
- 引き継ぎ元: PR #785（部分適用・未マージ）、PR #801（53枚の棚卸し・未マージ）。
  両 PR の修正内容のうち現行 main に反映された項目は §1〜§3 の「適用済み」判定のとおり。
