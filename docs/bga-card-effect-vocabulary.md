## 2026-12-02追補：ラウンド開始時効果カードの現行 main 棚卸し

`data/bga-card-specs/` で `trigger: "round_start"` を持つカードは、main `6650320` 時点で **46枚**である
（2026-11-22 追補の7枚時点から、C074 / C077 / C079 / C103 / C111 / C118 / E102 / E111 / E119 / E120 が追加）。
分類の全表は [`bga-card-round-start-inventory.md`](bga-card-round-start-inventory.md) に置いた。
本節は語彙の観点だけを記す。

### 「定義あり」と「稼働」を混同しない
- 前節の「7枚分完了」は**語彙マッピングと dispatch 配線**の完了であり、効果の解決完了ではない。
  同節が書くとおり A090 / A151 / A152 / B097 / B135 / C064 の6枚は dormant で、`effect_condition_holds` が
  `false` を返す。**この6枚を「実装済み」に数えない。**
- 逆に、`StartRoundGainIfFamilyAndRooms` / `StartRoundGainIfLessonsOccupants` /
  `StartRoundGainIfAccumulationGrew` / `StartRoundGainIfAccumulationAtLeast` /
  `StartRoundGainIfNoHarvestAndAnimals` / `StartRoundGainIfNoMinorPlayed` は
  `trigger.site == EventKind::RoundStart` だけで発火し、条件は handler 側で判定する。
  こちらは**稼働**である（B106 と同じ設計）。
- 前節の `B106` の記述は「条件充足時に無条件で獲得できる唯一のカード」だが、現行 main では
  `StartRoundGainIfFamilyAndRooms` 等の6 variant も同じ性質（プレイヤー決定を要さない）を持つ。
  「唯一」は 2026-11-22 時点の記述であり、現在は当てはまらない。

### ラウンドスペース予約（`place_on_round_spaces`）の現状
- 語彙 `OnPlayPlaceOnRoundSpaces` / `StartRoundCollectOwnRoundSpace` と、
  公開台帳 `Player::round_space_deliveries` は main にある。
- 対応しているのは **on_play から置く経路だけ**である。`after_stables_built` /
  `after_room_construction` / `after_renovation` から置く経路は無く、対応する `EventKind` も無い（29e7f2f 時点）。
- `rounds` は基準リビジョン 6650320 では `RoundSpaceTargets` が `Offsets(Vec<u8>)` と `PerFenceBuilt` のみで `"remaining_even"` / `"remaining_odd"` の解決は未実装だった。**現行 main（29e7f2f）では `Absolute` / `ConstructionMaterialsInStock` / `ChooseOffsets` / `ChooseConsecutive` / `ChooseFutureOdd` / `NextOdd` が追加され8種に拡張**されている。これにより B096 の `next_2_odd`（`NextOdd { count: 2 }`）は解消し、B093 / B096 の `grant_action`（`Sow` / `Fence` / `MinorImprovement`）も `RoundSpaceGrantedAction` で表現可能になっている。C074 / C079 の `remaining_even` / `remaining_odd` は依然未対応である。
- 回収側は「そのカードが置いた配送だけを取る」実装で、`round_space_has_placed_good` を条件にした
  variant は無い。C074 / C077 / C079 / B125 の round_start 側は、`StartRoundCollectOwnRoundSpace` と
  同じ「置いた本人の分だけ取る」意味論で表現できる見込みが高い（判定は実装 Issue 側で行う）。

### カード上在庫（A081 型）は別語彙
- PR #505 が追加する `AfterWorkerStackOnCard` / `StartRoundReleaseCardGoods` は、
  カード上に品物を積んで後で受け取る型の語彙であり、上記の予約配置とは別機構である。
- この型は Issue #595（カード上カウンター蓄積・補充・消費 21枚）が共通基盤として扱う。
  単独カードの語彙追加ではなく、同 Issue のバッチに合わせる。

## 2026-12-04追補：未解決（`needs_resolution`）全346件に対する語彙・基盤追加案

本節は、`data/bga-card-specs/*.json` のうち `review.status == "needs_resolution"` 全346件の `review.unresolved_fields` を全件集計（詳細は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md)）したうえで、実装側がそのままデータ契約・エンジン仕様として採用できる語彙追加案を定義する。

- **出典優先規則**: BGA と他出典（Compendium / 英語版一覧等）が食い違う場合は **BGA の記述を優先**する（2026-12-04 人間の決定）。
- **実装ゲート**: 本節への追記は語彙のデータ契約案であり、Rust エンジン側の実装完了を意味しない。各カードの `review.status` はエンジン実装と回帰テストが揃うまで `needs_resolution` のまま維持する。

### 共通化できる仕組み（6つの共通基盤）

以下の14種類（V01〜V14）は、エンジン側では6つの共通基盤に統合して実装できる。

| 共通基盤 | 統合対象 | 共通化の構造 |
|---|---|---|
| **B1. イベント・述語・スペース参照基盤** | `V01` + `V02` + `V03` | イベントペイロード（`actor`, `space`, `taken_amount`, `built_count`, `renovated_to`）と統一 `SpaceSelector`・汎用比較述語を共通化 |
| **B2. 統一コスト・交換・変換エンジン** | `V08` + `V04` | `CostExpr`（OR選択・動的式・非資源返却）と `RateTable` / `SubstituteRule`（上限付き置換・複数レート・調理/パン焼き上書き）を単一モデル化 |
| **B3. カード付属状態・仮想ゾーン基盤** | `V07` + `V14` + `V13` | カードローカル保管（品物/家畜/部屋/畑/人物）と、カード自体を畑またはアクションスペースとして登録する仮想ゾーンAPIを共通化 |
| **B4. 未来ラウンド予約・遅延実行基盤** | `V09` | `place_on_round_spaces` のスケジュール指定（相対オフセット・固定残ラウンド・交互列・14超過破棄）を品物・マーカー・人物配置で共有 |
| **B5. 手番フロー・フリーアクション受付窓基盤** | `V10` + `V05` | `anytime` フリーアクション、手番外アクション、アクション置換、人物帰還/追加配置、フェイズスキップを共通の `ActionWindow` / `TurnFlowHook` で制御 |
| **B6. プレイヤー横断ターゲット・集計基盤** | `V12` + `V06` | `PlayerSelector`（`acting_player`, `affected_player`, `all_tied_most`, `sole_most`）とプレイヤー間資源移転・比較集計を共通化 |

---

### V01. トリガー・フェイズ境界・頻度制限の追加案（関与133件 / 単独13件）

#### 新しい `trigger`

| trigger | タイミング・意味 | 引数 / `conditions`・`snapshot` 要点 | 根拠カードと記述（BGA準拠） |
|---|---|---|---|
| `after_field_phase` | 各収穫の畑フェイズ終了直後（給餌フェイズ開始前） | `snapshot=after_event` | `C054` 露店「各収穫の畑フェイズの後」、`C110` 自家醸造師「各収穫の畑フェイズの後」 |
| `harvest_feeding_start` | 各収穫の食料供給（給餌）フェイズ開始時 | `snapshot=live_state` | `E052` 小部屋「食料供給フェイズのはじめに」、`C109` シュナップス蒸留者「各収穫の給餌フェイズ」 |
| `harvest_feeding_end` | 各収穫の食料供給フェイズ終了直後（食料支払い完了後） | `snapshot=after_event` | `D076` 生活保護「給餌フェイズ後に食料が0」 |
| `harvest_breeding_phase` | 各収穫の繁殖フェイズ中（繁殖結果確定時） | `snapshot=after_event` | `C071` 液体肥料「各収穫の繁殖フェイズに2種類以上の家畜を繁殖させた」、`D115` 飼い葉の栽培人「繁殖フェイズ」 |
| `before_final_harvest` | ラウンド14の労働フェイズ後・最終収穫開始直前 | `snapshot=before_event` | `D098` 交渉使節「最終収穫の直前にゲームボード上の建設資材を得る」 |
| `after_returning_home` | 帰宅フェイズの直後（収穫のないラウンドも含む） | `snapshot=after_event` | `D018` 蒸気鋤「帰宅フェイズの直後に木材2と食料1を払って農地を使用」 |
| `on_turn_end` | 自分の1手番（人物配置＋アクション解決）の終了時 | `conditions` に当該手番内の実施イベントを指定 | `B027` 工具箱「部屋/厩/柵の建設後、手番の終わりに大進歩を建設」、`D027` 再教育「改築した手番の終わりに施設を交換」 |
| `before_worker_placement` | 自分が人物をアクションスペースに配置する直前 | `snapshot=before_event` | `C158` 森林活動家「人物を置く前、累積スペースに木材合計8以上なら食料1」、`E062` 発酵生地「労働フェイズの自分の手番」 |
| `before_renovation` | 改築のコスト支払い・実行の直前 | `conditions` に `renovation_target` 指定可 | `D014` ハンマー破砕機「石の家に改築する直前にレンガ2と葦1を得る」 |
| `before_improvement` | 進歩の建設コスト支払い・実行の直前 | `conditions` に `improvement_kind` / `improvement_names` 指定可 | `C075` 薪「かまど・調理場・窯を建てる直前にカード上から木材4まで移動」 |
| `after_take_from_accumulation` | いずれかのプレイヤーが累積スペースから品物を取得した直後 | `any_player` / `other_player_only`、`snapshot=before_event` で取得前在庫を参照 | `C081` 資源拠点「木5/レンガ4/葦3/石3以上の取得を監視」、`C163` 素材運び「累積スペースから5/6/7/8以上を取るたび」、`D140` 大口たたき、`D143` 木材裁断師、`D146` 荷物運搬人 |
| `after_cooking_conversion` | 家畜または野菜を食料に変換（調理）した直後 | `conditions` に `cooking_conversion_goods` 指定 | `C053` 三つ足やかん「調理変換の直後」 |
| `after_good_gain` | 資源・家畜・作物を獲得した直後（汎用獲得イベント） | `conditions` に `good` / `exclude_sources`（例 `harvest_breeding`） | `C120` 農作業従事者「小麦を獲得するたび」、`E053` ボアスピア「収穫の繁殖フェイズ以外で猪を得るたび」、`E103` 狼「カード最上段と同じ品物を得るたび」 |
| `before_pay_occupation_cost` | 職業カードのプレイコスト支払い直前 | `snapshot=before_event` | `D152` パトロン「職業を出すたびコスト支払い前に食料を得る」、`E060` 軍手「職業コスト支払い時に食料2までを建築資材1で代用」 |
| `after_field_plowed` | 「畑を耕す」操作で畑タイルを得た直後（非耕作の畑獲得と区別） | `after_field_gained`（全獲得）と使い分け | `E164` 山の耕作者「畑を耕すたびに」、`D104` 耕作者「新しい畑タイル1枚につき」 |

#### 既存 `trigger` のスコープ・頻度拡張

- `after_renovation` / `after_improvement`: `conditions` の `any_player` / `other_player_only` との併用を正式許可（根拠: `C149` 資材再生業者、`C153` 原型製作者、`D077` 再生レンガ、`D163` 旅する壁職人、`E154` 辺境伯、`E156` 粘土坑所有者）。
- `frequency`: `once_per_work_phase`（1労働フェイズにつき1回まで。根拠: `B124` 整地人、`D093` 羊調査員）および `once_per_harvest`（1収穫につき1回まで。根拠: `C124` 石材輸入業者、`D133` ビール露店経営者、`D155` 黒檀細工職人、`E109` 編みひも作り、`E153` 石の彫刻家）を追加。

- **この語彙のみで確定可能になるカード（単独13件）**: `B027` 工具箱 / `B124` 整地人 / `C110` 自家醸造師 / `C153` 原型製作者 / `C155` 食料供給人 / `D089` 厩番 / `D104` 耕作者 / `D123` 改築準備 / `D129` 材木の名手 / `D133` ビール露店経営者 / `D155` 黒檀細工職人 / `D160` 助産師 / `D163` 旅する壁職人。複合関与を含む全133件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V02. 条件述語・カウント源・数量式の追加案（関与123件 / 単独14件）

#### 新しい `predicate`

| predicate | params | 意味・評価 | 根拠カードと記述（BGA準拠） |
|---|---|---|---|
| `round_lte` / `round_gte` / `round_is` | `n`（整数） | 現在ラウンドが `<= n` / `>= n` / `== n` | `B014` 鷹の塔（R7以前）、`B023` 最終章（R13以前）、`B038` 建設予定地（R4以前）、`C020` もぐら鋤（R9以降）、`C100` 使用人頭（R11以前）、`E119` 土地相続人（R4以前・R9） |
| `resource_at_most` | `good`, `n`（整数または式） | ストックの `good` が `n` 以下（`0` で未所持を表現） | `C058` 木彫「手元の木材が5以下」、`D076` 生活保護「食料0」、`C125` 夜間労働者 / `E162` 起業家「所持していない建築資材」 |
| `resource_at_least_expr` | `good`, `expr` | ストックの `good` が数量式 `expr` 以上 | `C111` 小動物飼育員「食料 >= 現在ラウンド番号」 |
| `family_size_compare` | `op` (`lte`/`eq`/`gte`), `n` | 家族人数が `n` と指定関係 | `B022` 旅行靴（4人以下）、`D024` 兄弟愛（ちょうど4人）、`D157` パーティー主催者（5人目） |
| `has_unplaced_person` | `scope` (`owner`/`all_other_players`/`all_players`), `min` | 指定主体に未配置人物が `min` 人以上残っている | `C003` 馬車旅行、`C093` 内地管理者、`E062` 発酵生地「全プレイヤーが未配置人物1人以上」 |
| `worker_placement_ordinal` | `n`（整数または `"last"`）, `scope` (`owner`/`round`) | 当該ラウンドで自分の `n` 番目（または最後）の人物配置 | `D094` 恐妻家（2人目）、`D150` 信仰深い配偶者（2人目）、`E056` ローマ土器、`E116` もみの木切り、`E131` 市場長 |
| `minor_improvement_count` | `op` (`eq`/`lte`/`gte`), `n` | 出している**小進歩のみ**の枚数（大進歩を含まない） | `E111` 世捨て人「自分の前に小進歩がない（`eq: 0`）」 |
| `improvement_matches` | `kind` (`minor`/`major`/`cooking`/`baking`), `names`, `cost_includes_good`, `cost_min_amount`, `played_from_hand` | 対象進歩の種別・カテゴリ・印刷コスト・手札プレイ判定 | `C115` 種まき人（大進歩）、`C137` 炭焼き（パン焼き進歩）、`D080` レンガハンマー（レンガ2以上）、`E054` 密輸品、`E156` 粘土坑所有者、`E165` 熟練猟師 |
| `occupation_played_from_hand` | `after_this_card` (bool) | 手札から職業カードを出したイベント | `E163` 女パトロン、`D152` パトロン |
| `renovation_target_is` | `house` (`clay`/`stone`) | 当該改築イベントの改築先が指定材質 | `C149` 資材再生業者、`D077` 再生レンガ、`D163` 旅する壁職人、`E154` 辺境伯 |
| `stable_ordinal_built` | `values` (整数配列) / `is_last_stable` (bool) | 建設された厩が `n` 棟目（または農場/手元最後の厩） | `C056` 給餌柵（最後の厩）、`D168` 家畜の世話人（2/3/4棟目）、`E114` 物置小屋作り（1〜4棟目） |
| `no_livestock_on_farm` / `no_animals_in_home` | — | 農場全体または家に家畜が1頭もいない | `B034` 特別な餌、`D164` ペット育成人 |
| `field_state_count` | `state` (`empty`/`cultivated`/`vegetable`/`grain`/`exact_goods`), `exact_n`, `min` | 畑の状態別枚数が `min` 以上 | `C161` 芋掘り（空畑2/4/5）、`D008` シダの胞子（空畑1＋栽培畑2）、`D070` わら肥料、`D071` 植え替え（残1品畑） |
| `animal_types_bred_at_least` | `n` | 当該繁殖フェイズで繁殖した家畜種類数が `n` 以上 | `C071` 液体肥料「2種類以上の家畜を繁殖」 |
| `farmyard_goods_placed_this_phase` | `min` | 当該労働フェイズに農場へ新規配置（種まき・外部家畜）された品物数が `min` 以上 | `B140` 農場労働者 |
| `compare_with_other_players` | `metric`, `op` (`gt`/`lt`/`gte`), `scope` (`all_other`/`any_other`), `min_distinct_types` | 他プレイヤーとの指標比較（建築資材・部屋数・家族増員済み等） | `C157` 資源分析者（建築資材2種以上が他全員より多い）、`D127` 稼ぎ頭（他全員の部屋数が多い）、`E155` 空想家（他全員が家族増員済み） |
| `game_history_constraint` | `metric` (`sheep_acquired_non_breeding`, `sheep_cooked`, `used_space_this_round`), `op`, `n` | ゲーム中/ラウンド中の履歴制約 | `D036` 品種登録（繁殖以外の羊取得<=2、羊調理0）、`D130` 日曜大工（今ラウンド集会所未使用） |
| `grain_converted_at_least` | `n` | 当該パン焼きで変換した小麦が `n` 以上 | `E057` チーズフォンデュ「小麦1以上をパンに換えるたび」 |

#### 新しいカウント源（`count` / `per` の `source`）と式

| source / op | 意味 | 根拠カード |
|---|---|---|
| `current_round` / `completed_rounds` / `remaining_stages` / `remaining_harvests` | 現在ラウンド番号 / 完了ラウンド数 / 残ステージ数（`5 - completed_harvest`）/ 残収穫数 | `B052` 成育農場、`C165` 獲物捕り、`C168` 動物捕り、`E065` お布施袋、`E101` はみだし者 |
| `fences_built_this_event` / `rooms_renovated_this_event` / `stables_built_this_turn` / `baby_animals_gained` | 当該イベント/手番で建設・改築・繁殖した個数 | `D077` 再生レンガ、`D115` 飼い葉の栽培人、`D166` 厩の乳搾り、`E108` ブラックベリー農家 |
| `empty_wood_rooms` / `empty_clay_rooms` / `empty_stone_rooms` | 人物が住んでいない材質別空き部屋数 | `E168` 見習い調教師 |
| `unfenced_stables` / `baking_improvements` / `occupations_without_animal_capacity` | 柵外の厩数 / パン焼き進歩数 / 家畜収容能力のない職業数 | `C101` 屋台の所有者、`D086` 羊仲介者、`E067` 穀物袋 |
| `all_occupations_in_play_excluding_this` / `players_with_house_type` | 全プレイヤーの場にある職業総数（自身除く）/ 指定材質の家のプレイヤー数 | `D154` 煙突掃除人、`E154` 辺境伯、`E157` 使用権利人 |
| `person_on_accumulation_space`（PublicState公開） | 累積スペースに配置中の自分の人物数（エンジン公開必須） | `B004` 薪の山 |
| `space_use_count_this_game` | 指定アクションスペースのゲーム内使用回数 | `C104` コレクター |

- **この語彙のみで確定可能になるカード（単独14件）**: `B052` 成育農場 / `B140` 農場労働者 / `C020` もぐら鋤 / `C100` 使用人頭 / `C111` 小動物飼育員 / `C137` 炭焼き / `C157` 資源分析者 / `C161` 芋掘り / `D145` 屋根点検者 / `E061` 揚げ床 / `E065` お布施袋 / `E157` 使用権利人 / `E163` 女パトロン / `E165` 熟練猟師。複合関与を含む全123件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V03. アクションスペース識別・累積スペース参照・スペース間移動の追加案（関与58件 / 単独5件）

#### 正規 `SpaceSelector`（`worker_space_used` / `space_is` / 累積参照で共通利用）

| 指定形式 | 意味 | 根拠カード |
|---|---|---|
| 正規スペースID | `forest`, `clay_pit`, `reed_bank`, `fishing`, `day_laborer`, `grain_seeds`, `vegetable_seeds`, `farmland`, `grain_utilization`, `cultivation`, `sheep_market`, `boar_market`, `cattle_market`, `western_quarry`, `eastern_quarry`, `meeting_place`, `small_theater`（BGA「小劇場」= Traveling Players）等 | `B048`, `D073`, `D090`, `D101`, `D103`, `D105`, `D137`〜`D144`, `D149`, `E055`, `E059`, `E066`, `E067`, `E166` |
| カテゴリセレクタ | `any_accumulation_space`, `any_non_accumulation_space`, `any_wood_accumulation`, `any_clay_accumulation`, `any_stone_accumulation`, `any_building_resource_accumulation`, `any_animal_accumulation` | `C148` 泥だらけの入居者、`D105` 彫刻家、`E116` もみの木切り、`E129` 模倣者、`E158` 石材保管人 |
| 盤面位置・公開順セレクタ | `most_recently_revealed_round_space`, `round_slot_space(slot=13)`, `round_slot_range(8..11)`, `adjacent_vertical_spaces`, `other_of_pair([s1, s2])`, `right_neighbor_last_used_space` | `B129` 隣り合わせた人、`C145` 森林評論家、`C150` オウムブリーダー、`C160` 先行騎手、`D055` 新しい市場、`D165` 猪追い、`E105` 開拓者 |

#### 累積スペース参照述語・操作

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `board_accumulation_total` (predicate/expr) | `good`（または `non_wood`）, `op` (`eq`/`gte`/`lte`), `n`。盤面全累積スペース上の合計（`eq: 0` で空判定） | `B139` 森林科学者「累積スペースに木材が1つもない」、`C158` 森林活動家「累積スペースに木材合計8以上」 |
| `accumulation_space_count_compare` (predicate) | `space_a`, `space_b`, `op` (`gt`/`eq`)。2つの累積スペース上の品物数を比較（差分は式 `diff_accumulation(a, b)`） | `C154` 双子の研究者「同種品物が同数の2累積スペース」、`C159` 漁師の友人「小劇場 > 漁の差分食料を得る」 |
| `accumulation_per_good_threshold` (predicate) | `thresholds: {wood:5, clay:4, reed:3, stone:3}` 等の種別別閾値判定 | `C081` 資源拠点、`D110` 養魚家（葦1+/レンガ2+/森林3+）、`D143` 木材裁断師（木以外の品物3+、食料含む） |
| `accumulation_resource_count` (expr) | `space`（または `used_space`）, `good`。指定累積スペース上の品物数 | `E059` 刃付き櫛「羊市場の羊数」、`E158` 石材保管人「石がある石材累積スペース数」 |
| `same_good_as_taken` (expr/param) | 直前の累積取得で得た資源/家畜種別を参照 | `D138` 動物好き、`D146` 荷物運搬人 |
| `add_good_to_accumulation` (`operation: other`) | `space`, `good`, `amount`, `source` (`supply`/`owner`)。累積スペースへ品物を追加 | `B028` 林学教育（森林へ木材2戻す）、`C093` 内地管理者（対の累積スペースへ石1）、`C156` 装蹄師（牛市場へ牛1追加）、`D101` 菓子職人（穀物活用へ食料配置） |
| `move_good_between_accumulations` (`operation: other`) | `from_space`, `to_space`, `good`, `amount`。累積スペース間で品物を移動 | `E166` 肉焼き名人「使用した累積スペースから他方へ食料移動」 |

- **この語彙のみで確定可能になるカード（単独5件）**: `C154` 双子の研究者 / `C156` 装蹄師 / `C159` 漁師の友人 / `D101` 菓子職人 / `D105` 彫刻家。複合関与を含む全58件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V04. 割引・コスト置換・多段/可変レート交換・調理/パン焼き拡張の追加案（関与38件 / 単独9件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `discount_cost` 拡張 (`operation`) | `scope` に `minor_improvement_only`, `major_improvement_only`, `farm_expansion_and_improvements`, `brick_renovation`, `brick_room` を追加。`per_paid`（例: 支払木材2につき1割引）、`cost_override`（固定コスト上書き）、`non_stacking_with`（併用不可カードID）をサポート | `C122` レンガ貼り、`C128` 木の家増築士、`D074` 王家の木材、`D096` 家具調達人、`D121` 左官（レンガの柱と併用不可）、`E130` やり手 |
| `substitute_cost` 拡張 (`operation: other`) | `max_per_good_type`（各種1つまで）、`max_total`（1アクション合計2つまで）、`ratio`（例: `food:2 -> building_material:1`）、`once_per_build`（1建設1回）、`scope` を正式定義 | `B030` 棒杭柵、`C056` 給餌柵、`D082` 狩りの記念品、`D088` 石臼職人（2つまで小麦代用）、`D095` 現場監督（各種1つまで食料1代用）、`E060` 軍手（食料2を資材1で代用） |
| `multi_rate_exchange` (`operation: other`) | `rates: [{give, receive, points?}]`, `shared_cap_expr`（共有上限式、例 `family_count`）, `max_distinct_types`, `variable_up_to`（手持ち上限まで可変）, `last_unit_override`（最後の1個だけ別レート） | `A060` 東洋かまど、`B032` 煮沸釜（小麦1/3/5）、`D113` 食料商人（通常3飯・最後2飯）、`D119` 森の労役者（木2まで葦1:1）、`D125` 森林交易人、`D137` 交易教師、`E106` 急ぎの売り手（家族人数共有上限・木/レンガ2飯・葦/石3飯） |
| `modify_cooking_or_baking` (`operation: other`) | `mode` (`cooking_conversion` / `bake_bread`), `rates`, `exclude_goods`（例 `["wild_boar"]`）, `multiplier`（2倍）, `per_improvement_once_per_harvest`（調理進歩ごとに各収穫1回） | `A060` 東洋かまど（猪不可）、`C062` 調理場の拡張（調理進歩ごとに1回2倍）、`D056` 屠畜場、`D059` 掘り土窯、`E063` 鉄窯（1小麦→6食料）、`E064` 簡易窯 |
| `allow_major_via_minor` 拡張 (`operation: other`) | `cost_override`（建設コスト上書き）および `supply_region`（`"lower_row"` 等）を追加 | `D131` 職人技術奨励者（下段大進歩）、`E109` 編みひも作り（葦1+石1で建設） |
| `buy_good_or_animal` (`operation: other`) | `options: [{good, cost}]`, `max_total`, `requires_capacity`（家畜は収容必須） | `C167` 家畜買い取り人（食料1/2/2で羊/猪/牛1購入）、`D161` キャベツ買い |

**実装ゲート:** この語彙案だけではプレイヤーの選択権を実装したことにならない。D088 の「may」置換、D113 の購入数/最終単位レート、E106 の素材別レートと共有上限について、選択された支払計画をアクション詳細に載せ、同じ計画を合法性検査・支払いに使う経路が必要。自動選択で代用せず、D088 / D113 / E106 はその経路と回帰テストが揃うまで `needs_resolution` のまま fail-closed とする（D088 の選択権は A016 の既存判断と同じく #711 で追跡）。

- **語彙集計上でV04が単独ブロッカーの候補（9件。選択API・テスト等の実装ゲート通過を意味しない）**: `C062` 調理場の拡張 / `D088` 石臼職人 / `D095` 現場監督 / `D096` 家具調達人 / `D113` 食料商人 / `D121` 左官 / `D125` 森林交易人 / `D131` 職人技術奨励者 / `E106` 急ぎの売り手。複合関与を含む全38件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V05. アクション置換・追加配置・人物帰還・手番構造変更・フェイズスキップ・禁止制約の追加案（関与39件 / 単独6件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `replace_action` (`operation: other`) | `from_action`（`bake_bread`, `grain_utilization_part`, `minor_improvement`, `day_laborer_food` 等）, `to_action`（`play_occupation_free`, `build_fences`, `bake_bread`, `gain_all_3_animals` 等）, `extra_cost_expr`, `per_turn_cap` | `A097` 新入生、`B026` 耕地の垣根、`C140` 包装の達人、`C168` 動物捕り、`E062` 発酵生地、`E063` 鉄窯、`E064` 簡易窯 |
| `place_multiple_persons` (`operation: other`) | `count` (2), `mode` (`consecutive` / `simultaneous_same_space`), `required_space_filter`（少なくとも1人を家畜市場等） | `B024` 投げ縄（連続2人・うち1人は家畜市場）、`D024` 兄弟愛（3人目・4人目を同時同スペース配置） |
| `ignore_occupation` 拡張 (`operation: other`) | `occupied_by_scope`（`"all"` / `"neighbors_only"` / `"right_neighbor_last"`）, `space_selector`（`round_slot_space(13)` 等） | `B129` 隣り合わせた人（左右隣人占有のみ無視）、`C150` オウムブリーダー（右隣直前スペース）、`D151` スピンドクター |
| `return_placed_person_home` (`operation: other`) | `person_selector`（`any_own` / `on_space(meeting_place)` / `just_placed`）, `usable_again_this_round` (bool) | `D093` 羊調査員、`D094` 恐妻家、`D150` 信仰深い配偶者 |
| `skip_next_person_placement` (`operation: other`) | `defer_to`（`"later_in_round"` / `"lost"`） | `D053` 茶屋、`D134` 牡蠣食べ |
| `grant_action` 拡張 (`operation`) | `without_person` (bool: 人物未配置で実行), `timing` (`immediate` / `deferred_token`), `free_cost` (bool), `source` (`hand_only` / `market_only` / `any`) | `C094` 厩掃除人、`D018` 蒸気鋤、`D087` 建築士、`D097` 無心する学生、`D130` 日曜大工、`E115` 種の下僕 |
| `skip_phase` (`operation: other`) | `scope` (`entire_next_harvest` / `field_and_breeding_this_harvest`), `waive_feeding` (bool) | `C108` 居候（次の収穫スキップ・給餌不要）、`E058` 昼どきのビール（畑・繁殖フェイズスキップ） |
| `forbid_action` (`operation: other`) | `action` (`play_occupation` / `family_growth` / `discard_goods`), `goods`, `until_round`, `escape_condition` | `D050` 対外援助（R12〜14制限）、`E101` はみだし者（職業禁止）、`E124` 市長候補者（木・石廃棄禁止）、`E155` 空想家（家族増員禁止＋解除条件） |

- **この語彙のみで確定可能になるカード（単独6件）**: `A092` 養父母 / `A094` 怠惰な種まき / `B024` 投げ縄 / `C140` 包装の達人 / `C168` 動物捕り / `E115` 種の下僕。複合関与を含む全39件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V06. 最終得点計算の拡張案（関与34件 / 単独4件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `target: all_tied_most` / `sole_most` | `metric`（`rooms`, `vegetables_on_fields`, `fenced_stables`, `pastures`, `animal_capacity`, `family_size`）。全プレイヤー中で最多（タイ全員含む `all_tied_most`、単独のみ `sole_most`）のプレイヤー全員に `gain_points` を適用 | `B136` 執事（部屋最多タイ全員3点）、`C136` 牧場長（収容力最多タイ）、`D135` 園芸事務長（畑野菜最多タイ）、`D136` 家畜活動家（柵内厩最多タイ）、`D157` パーティー主催者（単独5人）、`E135` ピクルス作り（野菜最多タイ）、`E136` 畜産労働者（牧場最多タイ） |
| `ceil_div` (`expression.op`) | `[expr, n]`。切り上げ除算（`0.5点切り上げ` = `ceil_div(pair_count, 2)`） | `D031` 貯蔵部屋（小麦＋野菜ペアごとに0.5点切り上げ）、`E133` チャンピオンブリーダー（0.5点） |
| `per_entity_threshold_sum` (`expression.op`) | `[entity_collection, metric, threshold_table]`。各畑・各牧場・各柵外厩ごとに個別に閾値表を評価して合算 | `C099` ガーデンデザイナー（各畑の食料1/4/7→1/2/3点）、`D029` 畜糞用くまで（柵外厩1に家畜1、最大3点） |
| `max_scoring_categories_count` (`count` source) | 通常の得点カテゴリで最大点（4点）に達しているカテゴリ数 | `D100` 君主、`E127` 勤勉な農夫 |
| `player_count_threshold` (`predicate` / `expression`) | `metric`, `thresholds_by_player_count: {"1":9,"2":8,"3":7,"4":6,"5":5,"6":5}` | `B035` 装蹄刀（人数別羊閾値） |
| `negate_unused_space_penalty` (`operation: other`) | `cost_per_space`（食料1等）, `max_spaces`（`"any"`）。未使用農場マスの-1点減点を免除（正の得点にはせず村長条件に寄与） | `D132` 隠れ農夫 |
| `override_family_scoring` (`operation: other`) | `points_per_person`（通常の1人3点を上書き） | `E159` 老いた守銭奴 |

- **この語彙のみで確定可能になるカード（単独4件）**: `B035` 装蹄刀 / `D031` 貯蔵部屋 / `D100` 君主 / `D132` 隠れ農夫。複合関与を含む全34件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V07. カード上への品物・家畜・部屋・畑・人物の保管と操作の追加案（関与34件 / 単独5件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `add_to_card_storage` (`operation: other`) | `item_kind` (`good` / `stone_room` / `field_tile` / `person`), `good`, `amount`, `source` (`supply` / `owner`), `unique_types` (bool), `irretrievable` (bool), `restock_to` (上限補充) | `B048` 森の石、`B055` 整備保証（食料3へ補充）、`C075` 薪（帰宅ごと木1）、`C081` 資源拠点、`C087` 左官屋（石部屋1）、`C115` 種まき人、`C120` 農作業従事者、`D020` 折り返し鋤（畑タイル2）、`D103` 運河の船頭（人物配置）、`D124` 密使（ユニーク品物）、`E027` 貯金箱、`E052` 小部屋、`E056` ローマ土器、`E110` 歯医者（返却不可木材） |
| `take_from_card_storage` (`operation: other`) | `good`, `amount`（整数 / `"up_to": n` / `"all"` / `"top"`）, `destination` (`owner` / `supply`), `trigger_when_reaches`（到達時自動発火） | `C075` 薪（4木まで移動）、`C146` 工房の助手（ペア回収）、`C148` 泥だらけの入居者（レンガ4到達で即時交換）、`D126` 畑の耕作者（7品スタック順消費）、`E123` 資材ためこみ屋（最上段使用） |
| `card_animal_capacity` (`modify_capacity` 拡張) | `scope: "card"`, `capacity_expr`（式可、例 `pasture_count` や `occupations_without_animal_capacity`）, `same_type_only` (bool), `is_pasture: false`（繁殖不可明示）, `unused_capacity_count` カウント源 | `B011` 畝（牧場数容量・空き容量1につき食料1）、`B012` 家畜収容所（同種3頭・牧場ではない）、`D086` 羊仲介者（動的羊容量） |

- **この語彙のみで確定可能になるカード（単独5件）**: `B012` 家畜収容所 / `B055` 整備保証 / `D020` 折り返し鋤 / `D158` マメな会計士 / `E110` 歯医者。複合関与を含む全34件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V08. プレイコストの拡張案（関与27件 / 単独14件・即効性1位）

`play.cost` は既存の固定資源AND配列として残し、それだけで表せない選択・動的・非資源コストは `play.cost_expr` に記録する。`schemas/bga-card-spec.schema.json` は下記の `type` / `kind` / フィールドを閉じた語彙として検証し、未知の種類や余分なキーを拒否する。これはカード仕様データの契約であり、Rustエンジンの実装済みを意味しない。各カードは対応コードと実行テストが揃うまで `review.implementation_status: "not_started"` のままとする。

| 拡張形式（`play.cost_expr`） | 正規構造・意味 | 根拠カードと記述（BGA準拠） |
|---|---|---|
| 原子コスト | `{ "type": "item", "item": {"kind":"good", "good":"food", "amount":2} }`。`kind` は `good` / `animal` / `return_improvement` / `return_stable` / `spend_fence` / `return_or_cook_animal` | `A009` 子供の動物市場（1羊）、`A060` 東洋かまど（進歩返却）、`C054` 露店（厩返却）、`D102` 厩の見本作り（厩返却） |
| AND / OR コスト | `all_of` は `items`、`one_of` は `options` に再帰的なCostExpr配列を持つ。例: `{ "type":"one_of", "options":[{"type":"item","item":{"kind":"good","good":"food","amount":2}}, {"type":"item","item":{"kind":"good","good":"grain","amount":1}}] }`。複合（`(木1 + 粘土4 OR 石2)`）は `all_of` / `one_of` の入れ子 | `A004` 幅木（2飯/1小麦）、`A064` 大麦製粉機（木1+粘土4/石2）、`B043` 料理店、`B044` ひな小屋、`B046` 会館、`B048` 森の石、`B065` 小麦貯蔵庫、`C040` ズタ袋、`C044` 鶏小屋、`C065` 穀物倉庫、`D080` レンガハンマー、`D083` 残飯、`E002` 改築資材、`E021` 羊皮の絨毯、`E030` 子供のおもちゃ、`E047` 樹液採取器、`E048` 町役場 |
| ラウンド別・動的数量 | `by_round.bands` は `min_round` / `max_round` / `cost` を持ち、範囲は昇順・非重複。品物の `amount` は非負整数、`{"source":"family_count"}` などの数量源、または `{"per":{"source":"family_count","factor":1}}`。 | `A020` 畝立て鋤（R1-3: 小麦1 / R4-5: 小麦1+食料1）、`B036` ガラスビン（家族1人につきレンガ1+食料1）、`C165` 獲物捕り（残収穫数分の食料） |
| 非資源コスト | `return_improvement.options` は返却する進歩の候補、`return_stable.amount` は厩数、`spend_fence.amount` は手元柵消費、`return_or_cook_animal` は家畜種と数量を表す。 | `A060` 東洋かまど（かまど/調理場返却）、`C054` 露店（厩1返却・柵1支払）、`C060` 陶工の小窯（レンガ窯/石窯返却）、`D082` 狩りの記念品（猪1返却/調理）、`D102` 厩の見本作り（厩1返却） |
| 支払った選択肢の参照 | 将来の効果がどのコスト枝を選んだかに依存する場合は、支払選択と後続効果の対応を別途仕様化する。`cost_expr` の構造だけで暗黙の効果を推測しない。 | `B065` 小麦貯蔵庫（木2→2R / レンガ2→3R / 石2→4R） |

- **この語彙のみで確定可能になるカード（単独14件）**: `A004` 幅木 / `A009` 子供の動物市場 / `A020` 畝立て鋤 / `A064` 大麦製粉機 / `B036` ガラスビン / `C040` ズタ袋 / `C044` 鶏小屋 / `C165` 獲物捕り / `D083` 残飯 / `E002` 改築資材 / `E021` 羊皮の絨毯 / `E030` 子供のおもちゃ / `E047` 樹液採取器 / `E048` 町役場。複合関与を含む全27件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

## 2026-12-11追補：V09 予約配置（`place_on_round_spaces`）のスケジュール語彙

`place_on_round_spaces`（上表 `operation: other` の kind）の `rounds` 引数を置き換える
統一仕様として `schedule` を追加する。`V09` は未解決カードの語彙集計（リポジトリ未収録）における区分名である。
本節が `schedule` をリポジトリの正本に置く最初の節であり、`rounds` の旧形式も
後方互換のため引き続き受理する。

### `schedule` の形

| mode | パラメータ | 生成するラウンド | 根拠カード |
|---|---|---|---|
| `offsets` | `offsets: [u8, ...]`（現在ラウンドからの相対） | `current + k` を昇順に | `C078` +5/+7/+9/+11/+13、`D091` +4/+7/+10、`B044` +3/+4、`D106` +2 |
| `next_n` | `n: u8` | `current+1` から連続 `n` 個 | `C118` 5、`D111` 6、`B046` 5 |
| `fixed_remaining` | `rounds: [u8, ...]`（絶対ラウンド） | そのまま（現在ラウンド以前は生成しない） | `B014` [12]、`C065` [8,10,12]、`E119` [9] |
| `alternating_next_n` | `n: u8`, `sequence: [good, ...]`（**1周期**） | `current+1` から `n` 個、`sequence` を循環 | `E120` n=6、`[wood, clay]` |
| `offset_expr` | `expr`（数量式） | `current + expr` の1個 | `D022` 現在R + 建設資材数 |

- **14超は破棄のみ**。`overflow` は `"discard"` だけを許し、14へ丸める扱い
  （`clamp_14` 等）は語彙に置かない。現在ラウンド以前も生成しない。
  根拠は `docs/future-round-reservation-foundation.md` の「相対・盤面計算の結果が現在以前
  または14を超える場合は配置しない」という既存基盤の契約と、エンジンの
  `RoundSpaceTargets::resolve`（14超・現在以前を `None`）/ `Player::reserve_round_space_delivery`
  （`round > 14` を拒否）。
- `alternating_next_n` の `sequence` は循環の1周期だけを書く（6要素に展開しない）。
  周期の途中で14を超える場合は、その要素から先を破棄する。
- 複数品目は `amounts: [{good, amount}, ...]` に統一する（`resources` は使わない）。
  品物ではなくしるしを置く場合は `marker_kind` を使い、`good` / `amounts` は書かない。
  既存の `marker_kind` に加えて `field_tile`（無料耕作の予約）、
  `stone_room_conditional`（石の家なら無料の部屋建設）、
  `person_from_supply`（供給から置く人物）を追加する。
- 同じカードの `round_start` 側は `round_space_has_placed_good`（品物）または
  `round_space_has_marker`（しるし）で受ける。改築のたびに積む（`D111`）ような
  複数回の発動は、予約台帳が**加算的に積む**ことを契約とし、上書き・置換はしない。
- `stack_on_overlap`（`D111` の旧キー）は本節の「加算的に積む」が正本であり、
  個別カードの `params` に置かない。

旧形式（`rounds: 3` / `rounds: "remaining"` / `"remaining_even"` / `"remaining_odd"` /
`rounds: [{"op": "add", ...}]` / `rounds_ahead: [...]` / `rounds: "even_unstarted"`）は
既存カードのデータに残っている。**新規・改訂時は `schedule` へ寄せる**が、旧形式の
一括移行は本節の範囲外（未解決カードの再仕様時に個別に置き換える）。

### 本節の適用状況（データ契約のみ）

| カード | 記録した契約 | 残る未解決 |
|---|---|---|
| `C078` ヒキガエル | `offsets` +5/7/9/11/13、葦1 | Rust 実装と実行回帰テスト |
| `C118` 木材集め | `next_n` n=5、木材1 | 同上 |
| `D091` 鋤手 | `offsets` +4/+7/+10、`field_tile`、食料1で耕作または辞退 | Rust 実装、headless の決定経路 |
| `D111` 内装業者 | `next_n` n=6、改築ごとに積載、食料1 | Rust 実装 |
| `E120` くず回収者 | `alternating_next_n` n=6、`[wood, clay]` | Rust 実装、E帯の人数適格は `unknown` のまま |
| `B014` / `B044` / `B046` / `C065` / `E119` | 各 `schedule` と `amounts` の統一 | 石の家条件付き建設・プレイコスト・ラウンド一致述語など（各specの `unresolved_fields`） |
| `D022` 労働許可証 | `offset_expr`（現在R + 建設資材数）、`person_from_supply` | 一時的な人物アクションの接続 |
| `D106` ウイスキー蒸留者 | `offsets` +2、食料4 | 「いつでも」受付窓 |

- **実装ゲート**: 本節はデータ契約であり Rust 実装を意味しない。対象カードは
  エンジン実装と実行テストが揃うまで `review.status: needs_resolution` /
  `review.implementation_status: "not_started"` のまま維持する。

### V10. 「いつでも（`anytime`）」トリガーとフリーアクション受付窓の追加案（関与22件 / 単独1件）

| 語彙（種別） | 引数・意味・エンジン契約 | 根拠カードと記述 |
|---|---|---|
| `anytime` (`trigger`) | 手番内の任意の合法時点（労働フェイズのアクション前後・収穫中の給餌判断時等）で人物を置かずに発動できるフリーアクション。**エンジン契約**: (1) 受付窓（`allowed_windows`: `own_turn`, `feeding_phase`, `any_round_boundary`）、(2) 連続実行と状態ハッシュの決定論的記録、(3) 取消禁止境界（非公開情報公開後は不可）、(4) `frequency`（`unlimited` / `once_per_round` / `once_per_game`）を必須とする | `A071` 掘り返しシャベル、`B032` 煮沸釜、`C018` 回転鋤、`C057` 生野菜、`C069` 区画整理、`C087` 左官屋、`C094` 厩掃除人、`C101` 屋台の所有者、`C115` 種まき人、`C139` 籠造りの妻、`D013` こて、`D106` ウイスキー蒸留者、`D114` 種商人、`D122` 粘土運搬人、`D124` 密使、`D162` レンガ焼き、`E022` ゲストルーム、`E134` 総合農家 |
| `round_purchase_window` (`trigger` / `allowed_windows`) | `once_per_round` で各ラウンドの任意のタイミングに実行できる購入・交換窓 | `C009` 自動水受け皿、`C143` 石買い付け人、`C101` 屋台の所有者、`E022` ゲストルーム |

- **この語彙のみで確定可能になるカード（単独1件）**: `A071` 掘り返しシャベル。複合関与を含む全22件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V11. 農場幾何・特殊収容・畑上特殊操作・任意繁殖の追加案（関与21件 / 単独4件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| 幾何述語・カウント源 | `orthogonally_adjacent_to(target)`、`field_shape_is("zigzag_s_z")`、`adjacent_unused_spaces_min(n)`、`unused_spaces_adjacent_to_house`、`adjacent_unused_count_as_used_if_rest_used` | `B031` 製陶所の敷地、`B038` 建設予定地、`C117` 補助作業員、`D001` ジグザグ鍬、`D033` 避暑地の別荘 |
| `modify_capacity` 拡張 | `scope: "pasture_capacity_between_rooms"`, `capacity_per_gap`（直交隣接する部屋間の隙間に収容） | `D148` 屋内飼育の専門家 |
| 畑上特殊操作 (`operation: other`) | `place_food_on_empty_fields`（空畑へ任意数の食料配置）、`discard_last_field_good_and_sow`（残1品破棄＋種まき）、`gain_grain_without_removing_from_field`（畑を減らさず収穫）、`must_sow_immediately`（獲得小麦の即時種まき義務） | `C099` ガーデンデザイナー、`D008` シダの胞子、`D070` わら肥料、`D071` 植え替え、`E112` 穀物泥棒 |
| `breed_animal` 正式仕様 (`operation: other`) | `animal_types`（`["any"]` 等）, `exact_types_count` (1), `counts_as_breeding_phase: false`（繁殖フェイズ外） | `C084` ライ麦飼料、`D167` 純血種の育成者 |
| その他農場操作 (`operation: other`) | `swap_major_improvement`（家具製作所⇔製陶所⇔カゴ製作所）、`grant_residence_slot`（部屋不要の居住枠付与）、`gain_begging_marker`（物乞いカード直接取得）、`modify_feeding_requirement`（食料要求変更）、`fence_pasture_using_only_just_gained_wood` | `B015` 工作台、`C104` コレクター、`D027` 再教育、`D085` 読書家、`E159` 老いた守銭奴 |

- **この語彙のみで確定可能になるカード（単独4件）**: `C084` ライ麦飼料 / `C117` 補助作業員 / `D148` 屋内飼育の専門家 / `D167` 純血種の育成者。複合関与を含む全21件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V12. 他プレイヤーへの課税・資源移転・行動者/影響者ターゲットの追加案（関与10件 / 単独0件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `target: acting_player` | トリガーを発生させた行動プレイヤー自身を対象とする（`owner` と `acting_player` の同時付与に対応） | `D139` 議長、`E160` 海藻集め（行動者へ付与） |
| `tax_space_use` (`operation: other`) | `payer: acting_player`, `recipient: owner`, `cost: [{good:"food", amount:1}]`, `if_cannot_pay: "illegal"`（BGA準拠：払えない場合はそのスペースを使用不可） | `B042` 森の宿屋、`B138` 森の守護者、`C051` 漁網、`E081` 錬金術師の研究室 |
| `transfer_resource` (`operation: other`) | `from` (`owner` / `acting_player`), `to` (`acting_player` / `owner`), `good`, `amount` | `D128` 建設の獅子（改築/建設した他者へ食料1支払い）、`C162` 森林所有者 |
| `decision_owner: affected_player` 解決規則 | `resolution_order: "turn_order_from_active"` を規定し、影響を受ける各プレイヤーが独立に選択する契約を確定 | `E167` 酪農家、`D159` 葦売り（他者による2食料ブロック選択） |

- **この語彙が関与するカード（単独0件・他語彙併用で全10件）**: `B042` 森の宿屋 / `B138` 森の守護者 / `C051` 漁網 / `C162` 森林所有者 / `D128` 建設の獅子 / `D139` 議長 / `D159` 葦売り / `E081` 錬金術師の研究室 / `E160` 海藻集め / `E167` 酪農家。

---

### V13. カード自体のアクションスペース化の追加案（関与9件 / 単独1件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `grant_card_action_space` (`operation: other`) | `space_id`, `visibility` (`public` / `owner_only`), `non_owner_tax`（V12 `tax_space_use` 参照）, `round_variants`（ラウンド帯ごとの効果分岐）, `compound_actions`（複合アクション、通常スペースコンボ非発火フラグ `triggers_base_space_combos: false`） | `B042` 森の宿屋（公開）、`C104` コレクター（個人専用）、`C162` 森林所有者（公開）、`D023` 開拓者の魂（個人専用・R3-5/R6-8分岐）、`D051` アーチ道（公開/永続）、`D127` 稼ぎ頭（個人専用・複合3アクション）、`E081` 錬金術師の研究室（公開）、`E161` パン職人の長老（個人専用） |
| `grant_personal_accumulation_space` (`operation: other`) | `space_id`, `visibility: "owner_only"`, `replenish_trigger`（例 `stone_accumulation_space_revealed`）, `good`, `amount` | `D116` 樹木検査人（個人累積スペース） |

- **この語彙のみで確定可能になるカード（単独1件）**: `E161` パン職人の長老。複合関与を含む全9件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V14. カード自体の畑化の追加案（関与8件 / 単独3件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `card_as_field` (`operation: other`、`count_as_field` の上位互換) | `counts_as_fields`（得点・畑数カウント上の枚数、既定1）, `plants_as_fields`（播種時の畑数換算、既定1、石の庭は3）, `allowed_crops`（`["grain","vegetable"]` / `["vegetable"]` / `["wood"]` / `["stone"]`）, `sow_harvest_like`（`"grain"` / `"vegetable"`）, `is_farmyard_tile: false` | `C070` レタス畑（野菜専用）、`D025` 魔女の踊り場（畑＋職業＋無効果大進歩かまど）、`D075` 樹木畑（木を小麦同様に播種・畑2扱い）、`E068` サクランボ果樹園（木を小麦同様に播種）、`E069` スイカ畑（野菜専用）、`E070` 輪作畑（通常畑）、`E072` アーティチョーク畑（通常畑）、`E080` 石の庭（石を野菜同様に播種・畑1扱い/播種3扱い） |
| `on_card_field_harvest` / `on_card_field_last_good_removed` (`trigger`) | 当該カード畑から品物を収穫したとき（`on_card_field_harvest`）、または収穫に限らず最後の品物を取り除いたとき（`on_card_field_last_good_removed`） | `C070` レタス畑（収穫野菜→4食料）、`E068` サクランボ果樹園（最後の木収穫→野菜1）、`E069` スイカ畑（最後の野菜収穫→畑1耕作）、`E070` 輪作畑（最後の小麦/野菜除去→自動再種まき）、`E072` アーティチョーク畑（1品以上収穫→食料1） |

- **この語彙のみで確定可能になるカード（単独3件）**: `C070` レタス畑 / `D075` 樹木畑 / `E080` 石の庭。複合関与を含む全8件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。
