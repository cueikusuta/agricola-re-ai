# BGAカード効果語彙（Issue #202）

`data/bga-card-specs/<ID>.json` の `effects[]` が使う語彙の一覧。`schemas/bga-card-spec.schema.json` は
`trigger` / `predicate` を自由文字列で受けるため、**綴りの揺れを防ぐ正本はこの文書**とする。新しい語を
追加したらこの表に追記する。語彙はBGA向けWikiの第三者の説明文を、実装AIが機械処理できる粒度に
言い換えたものであり、Lookout公式の原文ではない。

## 発動イベント（`effects[].trigger`）

| trigger | 意味 | 発動主体 |
|---|---|---|
| `on_play` | カードを使用したとき（その解決中） | 所有者 |
| `passive` | 常時有効。イベントではなく状態・権限の付与 | 所有者 |
| `round_start` | ラウンド開始時 | 所有者 |
| `round_end` | ラウンド終了時（帰宅フェイズを含む） | 所有者 |
| `harvest_field_phase` | 収穫の畑フェイズ | 所有者 |
| `after_harvest` | 収穫の解決後 | 所有者 |
| `after_bake_bread` | 「パンを焼く」アクション解決後 | 所有者 |
| `before_bake_bread` | 「パンを焼く」アクションの直前 | 所有者 |
| `after_room_construction` | 部屋が建設された後（他プレイヤーを含む場合は `any_player`） | 所有者 |
| `after_worker_space` | いずれかのプレイヤーが特定のアクションスペースを使った後 | `conditions` の `any_player` / `other_player_only` で限定 |
| `after_improvement` | 大小進歩を建設した後（このカード自身を含む場合は `include_this_card`） | 所有者 |
| `after_improvement_declined` | 進歩アクションを得たが使わないことを選んだとき | 所有者 |
| `after_renovation` | 改築後 | 所有者 |
| `after_upgrade_fireplace` | かまどを調理場へ改良した後 | 所有者 |
| `after_fence_build` | 柵の建設後 | 所有者 |
| `after_sow` | 「種をまく」アクション後 | 所有者 |
| `after_occupation` | 職業カードを出した後 | 所有者 |
| `after_animal_acquisition` | 家畜を取得した後 | 所有者 |
| `when_buying` | 進歩・部屋・改築の支払い時（割引の適用） | 所有者 |
| `end_scoring` | 最終得点計算時 | 所有者（他プレイヤーに及ぶ場合は `target`） |
| `after_animal_accommodation` | 累積スペースから得た家畜を農場に収容した後 | 所有者 |
| `after_work_phase` | 労働フェイズ終了時 | 所有者 |
| `before_worker_space` | 特定のアクションスペースを使う直前（割引・追加建設） | 所有者 |
| `before_sow` | 「種をまく」アクションの直前 | 所有者 |
| `work_phase_start` | 各ラウンドの労働フェイズ開始時 | 所有者 |
| `harvest_start` | 各収穫の開始時（畑フェイズより前） | 所有者 |
| `after_renovation` | 改築後（`house_is` + `negate` で「木の家でなくなった」を表す） | 所有者 |

## 原子操作（`effects[].steps[].operation`）

`schemas/bga-card-spec.schema.json` の `$defs.step.operation` のenumに一致させる。

| operation | params の要点 |
|---|---|
| `gain_resource` | `good`, `amount`（式可）, `target`（他者へ渡す場合は `all_other_players`） |
| `spend_resource` | `good`, `amount`, `otherwise`（払えない場合の代替。例 `begging_marker`） |
| `gain_points` | `points`（式可）。`once_per_card` / `exclusive_group` で1カード内・カード間の重複を制御する |
| `plow_field` | `amount`, `adjacent`（省略可） |
| `build_stable` | `amount`, `wood_cost`（0で無料） |
| `build_room` | `amount`, `house` |
| `renovate` | `free_building_resources` |
| `move_card` | `from`, `to` |
| `modify_capacity` | `scope`, `animal`, `animal_capacity`, `any_type`, `ignore_stables` |
| `discount_cost` | `good`, `amount`, `scope`, `segment_cap` |
| `grant_action` | `action`, `must_pay_cost`, `without_room` など |
| `exchange` | `give`, `receive` |
| `other` | `kind` で下記の特殊操作を識別 |

### `operation: other` の `kind`

| kind | 用途 |
|---|---|
| `choice` | `options` から1つを選ぶ。選択者は `decision_owner` |
| `substitute_cost` | `material_from` / `material_to` / `scope`。支払い材料の置換権限。任意で `granularity`（例: `per_fence_segment`）、`mixed_payment_allowed`、`owner_choice` を付し、置換の単位・混合可否・所有者の選択可否を明示する（A016 で使用） |
| `ignore_occupation` | `space`, `occupied_by_others`, `except_space`。占有されていても使える権限 |
| `forbid_renovation` | 以後の改築を禁止する継続効果 |
| `build_improvement` | `options`（カード名配列）, `cost`。指定コストで大進歩を建設 |
| `fence_pasture` | `spaces`, `wood_cost`, `must_be_adjacent`。柵で牧場を作る |
| `rebuild_fences` | `add_up_to`, `keep_animals`。全柵を撤去して建て直す |
| `place_on_round_spaces` | `good`, `amount` または `amounts`, `rounds`, `marker_kind`。以後のラウンドスペースに品物・しるしを置く。`rounds` が `"remaining_even_alternating"` の場合、残りの偶数ラウンドに `amounts` の先頭から順に1項目ずつ置く。ほかに整数、`"remaining"`、`"remaining_even"`、`"remaining_odd"`、閾値表を使用する |
| `stack_goods_on_card` | `goods`（下から順）。カード上に品物を積む |
| `take_top_good_from_card` | カード上の一番上の品物を得る |
| `gain_matching_improvement` | `pairs`。対応する大進歩を所有していれば品物を得る |
| `capacity(scope="card", per_type=True)` | カード上に種別ごとに家畜を収容 |
| `count_as_field` | `amount`。カード自体を畑として数える |
| `gain_each_with_at_least` | `goods`, `threshold`, `amount`。所持数が閾値以上の品物を各1つ得る |
| `add_good_to_single_good_fields` | `amount`, `same_type`。品物がちょうど1つの畑へ同種を追加 |
| `forbid_house_animals` | 家に家畜を収容できなくする継続効果 |
| `allow_major_via_minor` | `improvements`（配列または `"any"`）。「小さい進歩」アクションでも大進歩を建設できる。Rust 側は `PassiveRule::AllowMajorViaMinor`（D026/E024）と、家具製作所だけに絞った `PassiveRule::JoineryViaMinor`（E091） |
| `discard_field_grain` | `wood_per_grain`。1つの畑の小麦を捨てて木材に交換 |
| `take_from_accumulations` | `count`, `distinct_types`。累積スペースから建築資材を取る |
| `free_outer_edge_fences` | 農場外周の柵を無料にする継続効果 |
| `place_food_on_card` | `any_amount`。食料をカード上に置く |
| `run_field_phase` | `only_owner`。畑フェイズを即座に実行 |
| `place_reed_for_point` | `max`。葦を置いて得点（上限あり） |
| `disable_one_stable_pasture` | 厩つき牧場1つを使えなくする |
| `require_empty_pasture` | `count`。空の牧場を維持する制約 |
| `place_up_to_two_wood_on_card` | カード上に木材を置く |
| `use_two_spaces_one_person` | `spaces`, `order`, `requires_both_unoccupied`。隣接する2つのスペースが両方未占有なら、1人の人物で順に両方を使用できる。C023 で使用。|
| `forbid_round_spaces` | `rounds`。指定ラウンドのアクションスペースをゲーム終了まで使用禁止にする継続効果。スペースはそのラウンドのカードが公開されて初めて存在するため、公開後に出てくる（D050 で使用）|
| `forbid_family_growth` | `until_round`, `unless`。`until_round` を含むラウンドまで所有者の家族の増員を禁止する継続効果。`unless: all_other_players_grew_family` で、他のプレイヤー全員が既に増員済みなら禁止が解ける（E155 で使用）|

## 数量式（`amount` / `points` に入る式木）

| op | args | 意味 |
|---|---|---|
| `count` | `[source]` | 下記カウント源の個数 |
| `per` | `[source, n]` | カウント源1つにつき `n` |
| `resource_count` | `[good]` | ストックの資源数 |
| `floor_div` | `[expr, n]` | 切り捨て除算 |
| `table` | `[key, {map}]` | キーの値で表を引く（`0-4` のような範囲キーも可） |
| `if_else` | `[cond_expr, a, b]` | 条件式で分岐 |
| `played_on_space` | `[space]` | そのカードを出したアクションスペース |
| `player_count_table` | `[{map}]` | 人数別の値 |
| `custom` | `["threshold_table", key, {threshold, amount}...]` | 閾値表。所持数が閾値以上なら対応する値（`A057` など） |

### カウント源（`count` / `per` の `source`）

`grain_field` `vegetable_field` `field` `empty_field` `unplanted_field` `pasture` `pasture_at_max_capacity`
`stable` `room` `clay_room` `person` `occupation` `improvement` `major_improvement_bottom_row`
`person_on_accumulation_space` `hand_occupation_count` `remaining_rounds` `fence`
`vegetable_taken_from_field` `sheep` `wild_boar` `cattle` `completed_harvest`
`grain_in_supply` `unused_farmyard_space` `sown_field` `stone_in_supply`
`column_with_room` `wood_on_card` `stone_room`

`stone_room` は石の家に住んでいる間の部屋数（木の家・レンガの家では0）。`gain_points` の
`exclusive_group` は同じグループの終了時ボーナスを合算せず、各カードの候補点から最高点だけを
自動採用することを表す。C030 / D034 の `stone_house_bonus` では同点時 C030 を採用し、
プレイ順は影響しない（`docs/rule-decisions.md` の 2026-12-06 項）。

## 条件（`effects[].conditions[]`）

| predicate | params | 意味 |
|---|---|---|
| `worker_space_used` | `space` または `spaces` | 対象スペースが使われた |
| `any_player` | — | 発動主体を全プレイヤーに広げる |
| `other_player_only` | — | 所有者以外のプレイヤーに限定 |
| `house_is` | `house`（`wood` / `clay` / `stone` または配列） | 家の材質 |
| `room_count` | `n` | 部屋数がちょうど `n` |
| `room_count_in` | `values` | 部屋数がいずれか |
| `rooms_exceed_people` | — | 部屋数 > 人物数 |
| `occupation_count` | `n` / `max` | 出している職業数の下限・上限。両方が同じ値ならちょうどその枚数 |
| `improvement_count` | `n` | 出している進歩数 |
| `grain_field_count` | `n` | 小麦畑の数 |
| `field_count` | `n` | 畑タイル数 |
| `empty_field_count` | `n` | 何も植えていない畑の数 |
| `pasture_count` | `n` | 牧場の数 |
| `stable_count` | `n` | 農場の厩の数の下限。柵内と柵外の両方を数える（E043） |
| `farmyard_all_used` | — | 農場スペースが全て使用済み |
| `all_animal_types` | — | 全種類の家畜を飼っている |
| `round_has_no_harvest` | — | 収穫のないラウンド |
| `round_number` | `n` / `min` | ラウンド番号 |
| `fence_count_at_least_round` | — | 建設本数がラウンド数以上 |
| `harvests_equal_occupations` | — | 終了した収穫数と出した職業数が同数 |
| `improvements_equal_occupations` | — | 前にある進歩数（基礎進歩＋プレイ済み小進歩）と出した職業数が同数。配置イベント後の状態で判定する（B049 で使用） |
| `animal_count_at_least` | `animal`, `n` | 家畜数が `n` 以上 |
| `declined_improvement` | `kind`（`minor` / `major`） | 進歩アクションを使わなかった |
| `sow_unconditional` | — | 制約のない「種をまく」アクション |
| `raw_text` | `text` | 上記で表現できない前提条件。原文の要約を保持し、`review.status` を `needs_resolution` にする |
| `has_improvement` | `kind` | 指定の進歩を所有している |
| `all_accumulated_animals_accommodated` | — | 累積スペースから得た家畜を全て収容できた |
| `round_space_has_placed_good` | `good` | 対象ラウンドスペースに置かれた品物が残っている |
| `resource_greater_than` | `good`, `than` | ストックの `good` が `than` より多い |
| `unused_farmyard_spaces_at_least` | `n` | 未使用の農場スペースが `n` 以上 |
| `animal_count_less` | `animal`, `n` | 家畜数が `n` 未満 |
| `round_in` | `values` | 現在のラウンドが `values` のいずれか |
| `has_empty_room` | — | 家に空き部屋がある |
| `stone_rooms_exceed_people` | — | 石の部屋数 > 人物数 |
| `goods_in_fields_before_final_harvest_at_least` | `n` | 最後の収穫前に畑上にあった品物が `n` 以上 |
| `accumulation_at_least` | `space`, `n` | 対象の累積スペースに品物が `n` 以上ある |
| `cards_in_play_at_least` | `n` | プレイ前に自分の前にある職業・小進歩・大進歩が合計 `n` 枚以上。手札や左隣に渡した進歩は含めない |
| `fences_built_at_least` | `n` | 建設済みの柵が `n` 本以上 |
| `worker_on_space` | `space` | 自分の人物がそのスペースに置かれている |
| `grain_harvested_at_least` | `n` | 畑フェイズで収穫した小麦が `n` 以上 |
| `wood_rooms_built_at_least` | `n` | 木の部屋が `n` 部屋以上建設された |
| `pasture_size` | `n` | 指定サイズの牧場がある（`A001` はちょうど1） |
| `fenced_stable_count` | `n` | 柵内の厩が `n` 以上 |
| `animal_count_at_most` | `animal`, `n` | 家畜数が `n` 以下 |
| `round_space_in` | `rounds` | 対象ラウンド番号の範囲内（例 A151 の 1-4 ラウンド） |
| `round_space_unused` | — | そのラウンドのラウンドスペースが未使用 |
| `lessons_used_by_fewer_players` | — | 「授業」スペースを使ったプレイヤー数が他のスペースより少ない |
| `has_stone_house` | — | 所有者が石の家に住んでいる |
| `goods_on_upcoming_round_spaces` | — | 開始前のラウンドスペースのいずれかに所有者が受け取る品物がある |
| `round_at_most` | `max` | 現在ラウンドが `max` 以下。「ラウンドN以前に出す」形式のプレイ窗口（A020/D050 で使用） |
| `max_cards_in_play_any_player` | `max_cards` | いずれかのプレイヤー（所有者を含む）の前に出しているカード（プレイ済みの職業・小進歩＋購入済みメジャー改良。`improvement_count_in_front` と同じ数え方）が `max_cards` 枚以下であること。`max_cards`+1 枚に達したプレイヤーがいると出せない（C032 で使用） |
| `unplayed_rounds_exceed_unused_farmyard_spaces` | — | 完了していない残りラウンド数（14-現在ラウンド）が未使用の農場スペース数より多い。同数では出せず、最終ラウンドにも出せない（D037 で使用） |

## 発動頻度・持続・状態参照

- `frequency`: `once_per_play` / `every_use` / `once_per_round` / `once_per_game` / `end_of_game` / `always`
- `duration`: `instant` / `permanent` / `per_round` / `until_next_harvest`
- `snapshot`: `before_event` / `before_effect` / `live_state` / `after_event`
  （数量計算がどの時点の状態を見るか。二重付与の防止に必須）
- `decision_owner`: `none` / `owner` / `affected_player` / `random` / `other`

## 運用ルール

1. 1カードの効果が独立した複数の処理に分かれる場合は `effects[]` を複数要素にし、`order` で順序を明示する。
2. 任意発動は `optional: true` とし、`decision_owner` を必ず埋める。
3. 他プレイヤーに影響する `step` は `target` を `all_other_players` などにし、所有者以外へ勝手に加算しない。
4. 数値が式で決まる場合、`snapshot` を `before_effect` にして「効果適用前」を参照することを明示する。
5. 語彙で表現できない効果は `effects: null` のまま `review.status` を `needs_resolution` とし、`unresolved_fields` に理由を書く。無効果のダミーにしない。

## 2026-11-09追補：Issue #226 A070〜A090の追加語彙

本表はBGA向け第三者Wikiから起こした**データ契約**であり、Rustの効果実装済みを意味しない。
通常アクションの成果をすべて解決した後で `after_worker_space` を通知する。
ただし「そのスペースを使ったときの累積数」を条件とするカードは、使用前のイベント値を保持し、`snapshot=after_event` の現在の空スペースを参照してはいけない。

### 新しいtrigger
| trigger | params/タイミング |
|---|---|
| `after_stables_built` | 自分の手番で厩を建て終えたイベント単位、`stables_built_on_own_turn` と併用 |
| `returning_home_phase` | 収穫のないラウンドも含め、人物を帰宅させるフェイズ |
| `after_worker_space` | 使用した通常アクションが完了した後。直前のスペースが集積スペースなら**通常取得済み** |

### 新しいpredicate
| predicate | params・期待値 |
|---|---|
| `farmyard_unused_became_used` | `n`：当該イベントにより未使用→使用済みになった農場マス数 |
| `new_pasture_created` | `min_spaces`：その柵建設で新規成立した牧場の最小セル数 |
| `resource_at_least` | `good,n`：支払前の所有資源の下限 |
| `stables_built_on_own_turn` | `min`：自分の手番で新規建設した厩数 |
| `vegetables_planted` | `min`：その種まきイベントで野菜を植えた畑の個数 |
| `round_space_has_marker` | `kind`：指定ラウンド上のマーカー識別（使用時に原子的に消去） |
| `accumulation_at_least` | `space=any_building_resource_space,n`：**通常アクション解決後**も指定資材スペースがn以上保持している |

### 新しい `operation:other` のkind・既存kind拡張
| kind | params・意味 |
|---|---|
| `move_field_good_to_supply` | `good,good_amount,max_source_fields,counts_as_field_phase`。指定畑から一般ストックへ戻す（収穫ではない） |
| `move_crop_to_empty_field` | `crop_amount,source_field_min_crops,counts_as_sow,counts_as_harvest`。**A071はフリーアクションの受付窓・保存再演が未規定のため`needs_resolution`かつ`effects=null`** |
| `add_good_to_single_crop_type_fields` | `same_type,amount_per_field,scope`。同種作物だけの畑へ追加 |
| `stack_goods_on_card` | `mapping,amount_per_use` を追加。アクションスペースと積載資源の対応 |
| `move_all_goods_on_card_to_supply` | カード上の全資源を一度に所有者へ移す |
| `take_good_from_accumulation` | `good_type=building_resource,amount`。通常取得後に残り4以上のスペース**1か所**から任意に1個取得。空の使用済み累積スペースから二重取得しない |
| `place_animals_on_fenced_pasture` | `animal,amount,destination=newly_fenced_pasture`。新規牧場の収容可能性も検証 |
| `breed_animal` | `animal_types`。支払後に指定家畜種を繁殖。収容/調理/廃棄は既存エンジンの合法性で判断 |
| `allow_wood_to_stone_renovation` | `cost_unchanged`。石の家への改築経路を拡張する権限。通常の資源費用を省略しない |

### 参照時点・保留
- `A082` の閾値4以上は通常アクション解決**後**。同じ累積スペースの通常取得品を2回数えない。`A082-normal-action-drains-space` の回帰テストを参照。
- `A071` の「いつでも」は `passive` だけでは人物を置かない合法な操作として確定できない。フリーアクションAPIで手番境界、連続実行、取消、再演ハッシュを定義するまで実装禁止。
- `A089` のラウンド14を超えるマーカーは既存の`needs_resolution`のままとし、未知のラウンド15以降を生成しない。

## 2026-11-09追補：Issue #226 A091〜A114の追加語彙

この節はカード仕様JSONの新規語彙を定義する。**本節の存在はRustエンジンでの実装完了を意味しない**。各カードの `review.status=needs_resolution` は、他の記述に優先する実装停止ゲートである。

### 発動イベント
| trigger | 意味・参照時点 |
|---|---|
| `after_family_growth` | 家族増員後。A092は同ラウンドの別人物行動・食料支払い窓が未確定なので実行ゲート停止 |
| `sow_action_declined` | 制約なし種まき権限を辞退したイベント。A094は辞退できる権限源/タイミング未確定 |
| `stone_accumulation_space_revealed` | ラウンド準備中に石の累積スペースを新規公開 |
| `after_field_gained` | 同一イベントで獲得・耕作した畑が確定した時点 |

### 述語
| predicate | パラメータ・評価 |
|---|---|
| `accumulation_at_most` | `space,n`（`good`だけではスペースを同定できない）。**使用前**の累積個数で評価する。A095 `Fishing` は2以下 |
| `accumulation_exactly` | `n`。**使用前**の指定した資材累積スペースの個数を用いる（A107） |
| `own_placement_index_this_round` | `index`。自分の1/2/3番目の人物かを行動開始時に記録 |
| `persons_returned_from_accumulation_at_least` | 累積スペースで働いた人物の帰宅数閾値 |
| `improvement_played_from_hand` | `via_major_or_minor_action`。自身の手札から該当進歩を使用したイベント |
| `round_space_has_placed_good` | `good`：カード/所有者ごとに分離されたラウンドマーカー集合の有無。単純なboolを取得数量と混同しない |

### 特殊操作kind・数量
| kind/式 | params・安全な意味 |
|---|---|
| `allow_family_member_to_act` | 増員人物ID、ラウンド、合法な配置窓、食料支払・新生児状態を一貫して記録（A092は未解決のため実行不可） |
| `place_unplaced_person` | `amount,destination,allow_occupied`。既存手番キューに対し未配置人物を一度だけ合法配置 |
| `gain_good_by_food_tier` | `tiers,amount,mode`。A103の閾値対応が未確定のため`effects=null`で実行不可 |
| `add_good_to_matching_fields` | `field_match,placement`で対象畑と既存品物の下位置を指定 |
| `take_all_goods_from_round_space` | `good,source=this_card_round_markers,consume_markers=true,amount=all`。同一ラウンドに重なったマーカーを**カード所有者ごと**に数えて全量取得・原子的に除去（A111） |
| `custom(["count",source])` | source: `pastures_at_least_3_spaces`, `cooking_improvements`, `wood_accumulation_spaces_with_exactly_2`, `wood_accumulation_spaces_with_at_least_3`, `fields_gained_this_event`, `fields_harvested_last_grain`, `fields_harvested_last_vegetable` |
| `grant_action` | action: `minor_improvement` / `major_or_minor_improvement`。手札/市場を合法なものに限定 |

### 時点・保存の契約
- `A095` および `A107`: `trigger=after_worker_space` の効果でも `snapshot=before_event` とし、**通常アクションで取り除く前の累積数**を判定。発動時の資源/食料は通常アクション完了後に増減。未公開・未来情報を参照しない。
- `A111`: `after_room_construction` で各イベント1回だけ置く。複数イベントが同じラウンドに重なれば各マーカーを別々に記録し、`round_start` で**自分のカードが置いた全個数**を得る。他カード由来マーカーは保持する。
- `A092` と `A103`: 不明点を推測実装しない。両者とも`review.status=needs_resolution`かつ`effects=null`でフェイルクローズ。定義された語彙は将来の設計候補である。
## 2026-11-16追補：C帯 001-069 第1弾の追加語彙（Issue #225 / PR #323）

### 新しいtrigger
| trigger | 意味・参照時点 |
|---|---|
| `after_stable_built` | 自分の手番で厩を建設した直後。`stables_built_on_own_turn` と併用可。C056 で使用。 |

### 新しいpredicate
| predicate | パラメータ・評価 |
|---|---|
| `field_vegetable_stacked` | `min_stack`：畑に指定個数以上の野菜が重なっている（最上段が対象）。C057 で使用。 |
| `cultivated_fields_at_least` | `n`：栽培中の畑が n 個以上。C018 で使用。 |

### 新しい `operation:other` のkind
| kind | params・意味 |
|---|---|
| `discard_field_goods_plow_one` | `requires_cultivated_fields, fields_to_clear, plow_amount`。指定畑の全品物を捨てて畑1を耕す。C018 で使用。 |
| `buy_animal` | `animal[], food_cost{animal:amount}, requires_capacity`。家畜を食料で購入する権限。収容可能性を必須条件とする。C009 で使用。 |
| `place_unplaced_person` | `amount, destination, immediately`。未配置の人物を即座に合法なスペースへ配置。C003 で使用。 |
| `build_stable_alternate_cost` | `pay_good, pay_amount, once_per_build`。厩建設時に指定資源で代替支払い（1回の建設アクションで1棟まで）。C056 で使用。 |

### 未解決・保留
- `A071` と `C018` と `C057` の「いつでも（anytime）」トリガーは語彙未定義のため `needs_resolution` のまま。フリーアクションAPI（手番境界・連続実行・取消・再演ハッシュ）が定義されるまで実装禁止。
- `C020` のラウンド依存プレイ制限（ラウンド9以降）、`C054` の厩返却コスト、柵支払い、after_field_phase トリガー、`C056` の last-stable 判定と per-build 代替支払い、`C003` の未配置人物前提、`C009` の購入時間窓は語彙外のため `needs_resolution` 保持。推測で確定しない。

## 2026-11-22追補：ラウンド開始時獲得カード7枚（A090/A151/A152/B097/B106/B135/C064）

本節はカード仕様JSONの新規語彙を定義する。**本節の存在はRustエンジンでの効果適用完了を意味しない**。エンジン側の状態は各カードの spec JSON `review.notes` と実装PRの記述を正本とし、以下は要約である。

### 新しいpredicate
| predicate | パラメータ・評価 |
|---|---|
| `round_space_in` | `rounds`：対象がそのラウンド番号の範囲内。A151 で使用。 |
| `round_space_unused` | —：そのラウンドのラウンドスペースが未使用。A151 で使用。 |
| `lessons_used_by_fewer_players` | —：「授業」スペースを使ったプレイヤー数が他のいずれのスペースより少ない。A152 で使用。 |
| `has_stone_house` | —：所有者が石の家に住んでいる。B097 で使用（A090 は既存の `house_is` を使用）。 |
| `goods_on_upcoming_round_spaces` | —：開始前のラウンドスペースのいずれかに所有者が受け取る品物がある。B106 で使用。 |

### エンジン実装状態（Rust）
- 語彙マッピング（`CardEffect::StartRound*`）と `round_start` トリガーの dispatch 配線は7枚分完了。`verified_round_start_cards()` から既定レジストリへ登録済み。
- **B106** は条件充足時に無条件で獲得できる唯一のカードとして実適用。エンジンの `accumulations` はベースアクションスペースも含むため、revealed ラウンドカードのスペースのみを検査する。解釈注記（第三者のWiki記載を基にするが「開始前」の読みに替代案あり）は実装PRに記録し、人間確認を待つ。
- **A090 / A151 / A152 / B097 / B135 / C064** は dormant（発火しない）。round start で生成する PendingDecision には解決窓がなく（`GameState::start_round` は dispatch の Transition を破棄し、次ラウンド境界で pending をエラーにする）、複数所有者が共有 pending を上書きし合う。プレイヤー決定チャネル（耕す畑の位置・手札カードの選択・与える家畜・grain 消費の可否）を導入するまで適用しない。

## Issue #580: アクションスペース使用時トリガー（追加/代替アクション）の語彙

Effect operations (all `trigger: after_worker_space` on `EventKind::WorkerPlaced`, fired by
`dispatch_after_worker` unless noted):

- `after_worker_space_sow` — `AfterWorkerSpaceSow { spaces, gain_grain }`:
  追加の「種をまく」アクション（SowAction pending；`gain_grain` は事前獲得小麦、D112）。
- `after_worker_space_build_rooms` — `AfterWorkerSpaceBuildRooms { spaces, reed_discount_per_room }`:
  追加の「部屋の建設」アクション（BuildRoomsAction pending、A149 の葦1安/部屋）。
- `after_worker_space_build_room_or_renovate` — `AfterWorkerSpaceBuildRoomOrRenovate { spaces }`:
  「部屋建設または改築」の選択（BuildRoomOrRenovate pending、B087）。
- `after_worker_space_renovate_discount` — `AfterWorkerSpaceRenovateDiscount { spaces, discount_amount }`:
  資材支払いを割り引いた「改築」（RenovateDiscount pending、B128）。
- `after_worker_space_play_occupation` — `AfterWorkerSpacePlayOccupation { spaces, food_cost,
  require_lessons_occupied, only_last_person }`: 定額食料での職業1枚出し
  （PlayOccupationAction pending、C028/D028/C131/E131）。
- `after_worker_space_build_fences` — `AfterWorkerSpaceBuildFences { spaces, free_fences,
  max_gained_wood }`: 追加の「柵の建設」アクション（BuildFencesAction pending、
  C015/B026/B015。`free_fences` は無料柵数、`max_gained_wood` は獲得木材限定上限）。
- 拡張パラメータ: `AfterWorkerSpacePlowFields { food_cost, first_person_only, once_per_game }`
  （C020/C090/C091/D090 の有料/1人目限定/1回限定耕作）、
  `AfterWorkerSpaceBakeBread { any_accumulation }`（C025 の任意累積スペース）、
  `AfterWorkerSpaceImprovementAction { cost_discount, minor_card_ids, max_food_gain }`
  （E130 の任意資材1安、B131/A095/E141 の手札小進歩/大小進歩選択、A095 の漁食料2以下条件）。

Predicates: `first_person_of_round`（actor == start_player、C091）、`only_last_person`
（その配置がラウンド定員を満たす、E131・エンジン計算）、`require_lessons_occupied`
（授業スペースがそのラウンドに使用済み、C131）、`max_food_gain`（直前のスペース使用で得た
資材量の上限、A095）。
## 2026-12-08追補：D帯 3+/4+人専用カード6枚（D133/D144/D155/D160/D163/D166/D168）と未実装2枚（D129/D165）

本節はカード仕様JSONと Rust 実装の対応を記録する。**本節の存在は「未実装2枚が実装済み」を意味しない**。

### 新しい `CardEffect` バリアント
| variant | フィールド | 意味・参照時点 |
|---|---|---|
| `AfterWorkerGainAnySpace` | `spaces: Vec<Space>, good, amount` | 所有者が `spaces` のいずれかを使用するたび `amount` を得る。1 効果で複数スペースを列挙できる（`AfterWorkerGain` は 1 スペース固定）。D144。 |
| `AfterWorkerGainIfSpaceRevealedInRound` | `revealed_in_round: u8, good, amount` | 所有者が「`revealed_in_round` ラウンド目に公開されたラウンドカードのアクションスペース」を使用するたび `amount` を得る。`PublicState::revealed[n-1]` を読む（公開情報のみ）。ラウンド番号ではなくスペース名指しなので、後のラウンドで再利用しても発火する。D144。 |
| `AfterOtherPlayerFirstPersonFamilyGrowthGain` | `good, amount` | **他プレイヤー**がそのラウンド最初の人物で子を産むアクションを行ったとき、カード所有者が `amount` を得る。any-player スキャンが解決し、`workers_placed[actor] == 0` を配置コミット前に読む。D160。 |
| `AfterOtherPlayerStoneConstructionGain` | `good, amount` | **他プレイヤー**が石の家へ改築するか石の部屋を建てたとき、所有者が `amount` を得る（影響アクション毎に1回、部屋数比例ではない）。行動前 `Player` スナップショットと現在値の差で判定。D163。 |
| `AfterStableBuildGainAnimal` | `min_stables_built: u32, animal` | 1 アクションで厩を `min_stables_built` 棟以上建てたとき `animal` 1 を得る。行動前スナップショットとの `occupied_stables()` 差分で判定。D166（2棟→牛）。 |
| `AfterStableOrdinalGainAnimal` | `stable_ordinal: u32, animal` | 自分の `stable_ordinal` 棟目の厩を建てたとき `animal` 1 を得る。1 アクションで複数棟建てれば跨いだ順位すべてが発火（同時建設の累積）、カードプレイ前の厩は遡及しない。D168（2/3/4棟目→牛/猪/羊）。 |

### 新しい `PhaseTriggerData` 実行時フィールド（いずれも `#[serde(skip)]`）
| field | 意味 |
|---|---|
| `actor_workers_placed: Option<u8>` | 配置コミット前の当該プレイヤーのラウンド内配置順（`0` = そのラウンド最初の人物）。D160 が読む。 |
| `house_after: Option<House>` | 行動完了後の家の材質。D163 が読む。 |
| `rooms_after: Option<u32>` | 行動完了後の部屋数。D163 が読む。 |
| `revealed_round_cards: Vec<RoundCard>` | 公開済みラウンドカード列（`PublicState::revealed` のコピー）。D144 が読む。 |

これらは実行時のみの情報で、シリアライズされないため既存セーブ・コンテンツハッシュは不変。供給できない呼び出し経路（ラウンド開始・収穫・旧API）では `None` / 空のままとし、**推測せずに不発**にする。

### 新しい `FeedingPlan` フィールド
| field | 意味 |
|---|---|
| `d155_wood: bool` | 収穫の食料供給フェイズで木材1→食料1+小麦1 の交換を行う（D155 黒檀細工職人）。 |
| `d133_brew: bool` | 収穫の食料供給フェイズで木材1+小麦1→ボーナス1点+食料2 の交換を行う（D133 ビール露店経営者）。点は `Player::bonus_points` に入れる（`card_points` は印刷点のみ）。 |

どちらも `#[serde(default)]` のため、これらフィールドを持たない過去の記録プランは「辞退」として復号される。食料供給フェイズは全カード交換が計画駆動（A062/C055/C059/C063/D062/D084 と同じ形）なので、新しいトリガーは追加していない。

### レジストリ/カタログ配置
- 3+/4+人専用の6枚は `verified_band_d_high_count_cards(players)` で供給し、**3人未満では空**を返す。`MinimumPlayers(4)` だけを持つカードは 2–3人で効果が空に投影され `CardSet::projected_for_players` に死カードとして拒否されるため、`verified_multiplayer_passive_cards` と同じ「人数ゲート付きビルダー」方式にした。2人プリセット・既存コンテンツハッシュは不変。
- `CardRegistry` の `effect_kind` 索引と `amount` 検査、`policy::card_priority` の全網羅マッチにも6バリアントを配線済み。

### 未実装（`needs_resolution` のまま）
| カード | 確認済みの印刷文 | 不足している機構 |
|---|---|---|
| D129 材木の名手 | 収穫のたび木材5以上なら、木材を5枚になるまで捨て、通常コストを支払って「厩の建設」か「木の部屋の建設」を行える（任意）。 | 収穫フェーズに所有者決定の窓が無く（`start_round` は持ち越し pending を拒否）、`HarvestFeedingOptionalExchange` は休眠のままでは完全な「アクション」を再開できない。加えて Build Stable / Build Wood Room の選択と通常コスト支払いを再開する `PendingKind`、および「N枚まで捨てる」プリミティブが未定義。 |
| D165 猪追い | 家畜の累積スペースを使用するたび、そのスペースの左右いずれか（JA wiki は上下）に隣接するアクションスペースを占有していれば猪1を追加で得る。 | 盤面座標が存在しない。`Space` は行/列を持たない列挙で、`src/`・`data/` にレイアウト表も無いため「左右隣接」を決定できない。所有者の占有判定側は `PublicState::space_occupant_owner` で既に可能。 |

両カードとも仕様 JSON は `review.status=needs_resolution` を維持し、`unresolved_fields` に不足機構を列挙している（推測実装は行っていない）。

## 2026-12-08追補：`operation: spend_resource` 共通基盤と適用カード4枚（A168 / B017 / B123 / E018）

`scripts/analyze_card_unlocks.py` の未実装語彙ランキング第2位（影響29枚・単独アンロック8枚）であった `operation: spend_resource`（任意または必須の資源支払いと引き換えに報酬・アクションを得る効果）を、カード固有の特例ではなく再利用可能な共通基盤として実装した。

### 追加したデータ型と `CardEffect` バリアント（`src/cards/mod.rs`）
| 型 / バリアント | 主なフィールド | 役割 |
|---|---|---|
| `CardEffect::SpendResource` | `trigger: SpendTrigger`, `optional: bool`, `options: Vec<SpendOption>` | 資源支払い→報酬/行動の汎用効果。1枚の効果に複数の支払い選択肢（例: 羊0食料 / 猪1食料 / 牛2食料）を持たせられる。 |
| `SpendTrigger` | `OnPlay` / `AfterWorkerSpaces { spaces }` / `AfterMinorImprovementPlayed` | 発火契機。カード使用時、指定アクションスペース使用後、または別の小進歩使用後に発火する。 |
| `SpendOption` | `costs: Vec<ResourceSpend>`, `reward: SpendReward` | 1つの支払い選択肢と対応する報酬の組。支払いコストが空（0食料など）の選択肢も許容する。 |
| `ResourceSpend` | `good: Good`, `amount: u32`, `destination: SpendDestination` | 支払う資源種別・数量・支払い先。 |
| `SpendDestination` | `Supply` / `UsedAccumulationSpace` | 通常のサプライ返却に加え、`B017 森林鋤` のように「使用した累積スペースへ戻して次の利用者に残す」支払い先を表現する。 |
| `SpendReward` | `Good` / `GoodPerCount { count_kind, amount_per_count }` / `Animal { animal, amount, requires_capacity }` / `PlowField { amount }` | 固定資源獲得、件数比例資源獲得（部屋数など）、家畜獲得、畑の耕作を統一的に扱う。 |
| `CountKind::Rooms` | — | 所有者の現在の部屋数（`player.rooms()`）を参照する件数種別（`B123 屋根付け` で使用）。 |

### Pending 契約と再開チェイン（`src/pending.rs` / `src/engine.rs` / `src/model.rs` / `src/card_events.rs`）
- `PendingKind::SpendResource` / `PendingResolution::SpendResource { chosen_option, plow_sites }`:
  - `chosen_option: None` は任意効果の辞退を表す（`optional == false` では拒否）。
  - 選択された選択肢の支払い可能性・耕作座標の妥当性（重複禁止・`valid_plow_sites` 内・必要数一致）を `validate_resolution` とコミット時の両方で厳格に検証し、残高不足や不正座標時は状態を変更せず `Err` で拒否する。
  - `SpendDestination::UsedAccumulationSpace` は支払い実行時に `PublicState::accumulations[trigger_space]` へ加算する。
  - 既存のワンショット実行経路（`allow_pause == false` の `Game::apply` 等）では、`default_resolution` が任意効果に対して安全な辞退を返す。
- `ChainStep::BeforePostWork`:
  - カードプレイ直後（`dispatch_play` 末尾）に `OnPlay` や `AfterMinorImprovementPlayed` が `PendingKind::SpendResource` を発生させた場合、`apply_post_work_card_effects` の先頭で一時停止し、解決後に `AfterHarvestBake -> AfterClayConstruction -> AfterWorker` の残りを順番に再開する。
- 自ターン不発ガード:
  - `A168 動物訓練士` のような `AfterWorkerSpaces` 効果は、`trigger.previous_player` のプレイ済みカード一覧に既に含まれていたカードのみ発火する（自身がプレイされたターンには発火しない）。
  - `E018 種子図鑑` の `AfterMinorImprovementPlayed` は `played_card_id != owner_card_id` を検証し、自分自身のプレイでは発火しない。

### 今回適用した検証済みカード（4枚）
| ID | カード名（英名） | 種別・前提・コスト | 印刷テキスト確認済み効果 |
|---|---|---|---|
| `B123` | 屋根付け (Roof Ballaster) | 職業 / 2〜4人 / 0 / 0点 | プレイ直後に食料1を払うことで、自分の部屋1つにつき石材1を得る（任意）。 |
| `A168` | 動物訓練士 (Animal Teacher) | 職業 / 4人専用 (`MinimumPlayers(4)`) / 0 / 0点 | 以降、「授業」系アクションスペース（`Lessons` / `ExtraLessons`）を使用するたび、0/1/2食料で羊1/猪1/牛1を購入できる（任意）。 |
| `B017` | 森林鋤 (Forest Plow) | 小進歩 / 2〜4人 / 木1 / 0点 | 木材累積スペース（`Forest` / `Copse` / `Grove`）を使用するたび、木2をその累積スペースに置いて畑1を耕せる（任意）。 |
| `E018` | 種子図鑑 (Seed Almanac) | 小進歩 / 2〜4人 / 前提: 職業4枚 / 葦1 / 0点 | 以降、小進歩をプレイするたび、食料1を払って畑1を耕せる（任意）。 |

### 仕様不一致により今回見送ったカードに関する記録
- `A166` 草干し (Haydryer): `data/bga-card-specs/A166.json` は `harvest_end`（収穫終了時）・任意家畜・所有家畜数による割引と記述しているが、Agricola Revised Edition Unofficial Compendium v4.1 の印刷テキストは「各収穫の直前（immediately before each harvest）に、牧場1つにつき1食料少ない（最小0）4食料で牛1頭を購入できる」となっており、タイミング・対象家畜・割引基準のすべてが食い違っている。仕様未確定のため本 PR では実装せず見送った。

## 2026-12-10追補：D051 アーチ道（Archway）の語彙 — `create_action_space` 窓

D051 の実装（PR: D051 アーチ道）で仕様JSONに使う新語彙と、エンジン側の実装対応を記録する。
典拠は第三者のBGA向けWikiカードページ（agricola.cloudfree.jp/?p=2870）とBGA開発者のバグ報告コメント
（pt.boardgamearena.com/bug?id=196177、公式ルールの4フェーズ順：準備→労働→帰宅→収穫）。
二次情報が食い違う場合はBGA側を採用した。

### 新しいトリガー・述語・操作（`scripts/analyze_card_unlocks.py` の `SUPPORTED_*` に登録済み）

| カテゴリ | 名前 | 意味 |
|---|---|---|
| trigger | `before_returning_home_phase` | 帰宅フェーズの直前＝労働フェーズ（とその終了時トリガー）がすべて済んだ後、収穫より前。全ラウンドに1回。 |
| predicate | `person_on_this_card` | カード定義アクションスペースの上に（カードの属するプレイヤーに限らず）誰かの家族が立っている。 |
| operation (`other.kind`) | `create_action_space` | プレイされたカードが所有者の場に、全プレイヤーが使用できるアクションスペースを1つ立ち上げる（使用効果はパラメータ `use_gain` で記述）。 |
| operation (`other.kind`) | `move_person_to_unoccupied_space` | カード上の家族を**未占有**のアクションスペースへ移動させ、そのスペースのアクションを**使用したのと同じ形で解決**する（単なる移動ではない）。 |

### 実装対応（構造的実装）

上記語彙はカード本文の記述・議論用のラベルであり、Rust エンジンは1対1の `CardEffect` 変数ではなく
**構造的な機構**で実装している。仕様JSONの `effects` はこの語彙で記述し、実装形態は以下の対応で追う：

| 語彙 | Rust 実装 |
|---|---|
| `create_action_space` | `CardEffect::CardActionSpace { space }`（カード定義の宣言用マーカー）＋ `model::CARD_ACTION_SPACES`（`PublicState` のみを持つ検証層向けのID→スペース対応表、両者の一致はユニットテストで固定）＋ `Space::Archway`（enum末尾追加）＋ `execute_work` アーム（使用した**本人**が食料1を得る）。 |
| `before_returning_home_phase` | 労働完了時（`workers_placed == work_quota`）に作動するウィンドウ：`apply_with_plans_impl`／`resume_post_work`／`resume_before_work` の完了テイル（収穫計画・ラウンド進行の直前）で `archway_window_queue` が凍結キューを作り、`PendingKind::MovePersonToUnoccupiedSpace` として停止。 |
| `person_on_this_card` | キュー生成時の `space_occupants > 0` 判定（占有者は `space_occupant_owner`）。 |
| `move_person_to_unoccupied_space` | `PendingResolution::MovePersonToUnoccupiedSpace { action: Option<Action> }`（`None` は辞退）＋ `Continuation::ArchwayWindow`（凍結キューの残りと作業完了データを運び、キュー消化後に収穫〜ラウンド進行を完了）。移動時の帳簿は `used` の解放/追加のみで `workers_placed` は触らない（ウィンドウは労働フェーズの外）。 |

境界条件（仕様JSONの `restrictions` に対応）：
- 移動先は**真に未占有**のスペースのみ（A025/A026 のような「占有したスペースにも入れる」効果とは非相合）。「未占有として扱う」効果はそのまま相合する。
- ウィンドウ開始時点（労働完了時）にカード上にいた人物だけが対象。ウィンドウ由来の移動で別のカード上スペースへ乗った人物は2度目の移動を得ない（キューを開始時に凍結するため）。
- 移動先で解決したアクションの後続効果（after_worker 系など）は通常どおり発火するが、労働フェーズ終了時トリガーは再発しない。
- ヘッドレスのワンショット実行（`Game::apply` 等）では任意の移動を `default_resolution` で辞退し、`pending_resolution` イベントとして記録する（リプレイ整合性維持）。
- 移動後の後続効果が**プレイヤー決定を伴う**場合、解決単位の中に2つ目の決定は表現できない（`execute_chosen_triggers` の「inside a pending resolution」先例と同じ）ため、状態を巻き戻して明示的なエラーで拒否する（辞退・別ターゲット選択が可能）。
