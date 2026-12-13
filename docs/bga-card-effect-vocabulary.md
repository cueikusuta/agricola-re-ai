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
| `after_stable_built` | 自分の手番で厩を建設した直後（`stables_built_on_own_turn` と併用可） | 所有者 |
| `anytime` | 手番内の任意の合法時点で発動できるフリーアクション（V10。受付窓・連続実行・取消境界の定義が必須） | 所有者 |
| `after_improvement` | 大小進歩を建設した後（このカード自身を含む場合は `include_this_card`） | 所有者 |
| `after_improvement_declined` | 進歩アクションを得たが使わないことを選んだとき | 所有者 |
| `after_renovation` | 改築後 | 所有者 |
| `after_upgrade_fireplace` | かまどを調理場へ改良した後 | 所有者 |
| `after_fence_build` | 柵の建設後 | 所有者 |
| `after_sow` | 「種をまく」アクション後 | 所有者 |
| `after_occupation` | 職業カードを出した後 | 所有者 |
| `after_animal_acquisition` | 家畜を取得した後 | 所有者 |
| `when_buying` | 進歩・部屋・改築の支払い時（割引の適用） | 所有者 |
| `end_scoring` | 最終得点計算時（`B133` のような資源付与・状態更新は最終収穫と保留効果完了後の**得点集計前**に解決し、ボーナス点算出より先に反映する。詳細は `docs/rule-decisions.md` Issue #699） | 所有者（他プレイヤーに及ぶ場合は `target`） |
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
| `gain_points` | `points`（式可） |
| `plow_field` | `amount`, `adjacent`（省略可） |
| `build_stable` | `amount`, `wood_cost`（0で無料） |
| `build_room` | `amount`, `house` |
| `renovate` | `free_building_resources` |
| `move_card` | `from`, `to` |
| `modify_capacity` | `scope`, `animal`, `animal_capacity`, `any_type`, `ignore_stables` |
| `discount_cost` | `good`, `amount`, `scope`, `segment_cap` |
| `grant_action` | `action`, `must_pay_cost`, `without_room` など。`reed_discount_per_room` は A149 の追加「Build Rooms」アクション内で、建てる各部屋の葦コストから減らす量。 |
| `exchange` | `give`, `receive` |
| `other` | `kind` で下記の特殊操作を識別 |

### `operation: other` の `kind`

| kind | 用途 |
|---|---|
| `choice` | `options` から1つを選ぶ。選択者は `decision_owner` |
| `substitute_cost` | `material_from` / `material_to` / `scope`。支払い材料の置換権限 |
| `ignore_occupation` | `space`, `occupied_by_others`, `except_space`。占有されていても使える権限 |
| `forbid_renovation` | 以後の改築を禁止する継続効果 |
| `build_improvement` | `options`（カード名配列）, `cost`。指定コストで大進歩を建設 |
| `fence_pasture` | `spaces`, `wood_cost`, `must_be_adjacent`。柵で牧場を作る |
| `rebuild_fences` | `add_up_to`, `keep_animals`。全柵を撤去して建て直す |
| `place_on_round_spaces` | `good`, `amount` または `amounts`, `rounds`, `marker_kind`。以後のラウンドスペースに品物・しるしを置く。`rounds` は整数 / `"remaining"` / `"remaining_even"` / `"remaining_odd"` / 閾値表 |
| `stack_goods_on_card` | `goods`（下から順）。カード上に品物を積む |
| `take_top_good_from_card` | カード上の一番上の品物を得る |
| `gain_matching_improvement` | `pairs`。対応する大進歩を所有していれば品物を得る |
| `capacity(scope="card", per_type=True)` | カード上に種別ごとに家畜を収容 |
| `count_as_field` | `amount`。カード自体を畑として数える |
| `gain_each_with_at_least` | `goods`, `threshold`, `amount`。所持数が閾値以上の品物を各1つ得る |
| `add_good_to_single_good_fields` | `amount`, `same_type`。品物がちょうど1つの畑へ同種を追加 |
| `forbid_house_animals` | 家に家畜を収容できなくする継続効果 |
| `allow_major_via_minor` | `improvements`（配列または `"any"`）。「小さい進歩」アクションでも大進歩を建設できる |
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
| `pick_random_from_hand` | `pool`, `sample_size`, `then`。手札から `pool` のカードを `sample_size` 枚無作為に引く。`then` は後続指示（`play_free`＝無料でプレイ / `play_for_2_food_or_pass_left`＝飯2でプレイ、払えなければ左隣の手札へ渡す）。A003/B003 で使用。決定主体は `decision_owner: "random"`。|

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
`stable` `room` `clay_room` `person` `occupation` `improvement` `major_improvement` `minor_improvement` `major_improvement_bottom_row`
`person_on_accumulation_space` `hand_occupation_count` `remaining_rounds` `fence`
`vegetable_taken_from_field` `sheep` `boar` `cattle` `completed_harvest`
`grain_in_supply` `unused_farmyard_space` `sown_field` `stone_in_supply`
`column_with_room` `wood_on_card`

- `major_improvement` は所有し自分の場にある大きい進歩の枚数（交換で市場へ返却済みは除く）、`minor_improvement` は自分の場に出ている小さい進歩のみの枚数（大進歩・未プレイ手札・左隣移動済みは除く、`B133` 等で使用）、`improvement` は両者の合計、`occupation` は場に出ている職業（`B133` 自身も含む）を指す。

家畜名と品物名は**エンジンの serde 名**を正本とする（`src/model.rs` の `Animal` は
`sheep` / `boar` / `cattle`、`Good` は `wood` / `clay` / `reed` / `stone` / `food` / `grain` / `vegetable`）。
`wild_boar`・`brick`・`wheat` は同義の別表記であり、仕様JSON・テスト契約では使わない（Issue #423 で統一）。
`pig` は `pig_market` スペースの略記として使わない。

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
| `occupation_count` | `n` / `max` | 出している職業数 |
| `improvement_count` | `n` | 出している進歩数 |
| `grain_field_count` | `n` | 小麦畑の数 |
| `field_count` | `n` | 畑タイル数 |
| `empty_field_count` | `n` | 何も植えていない畑の数 |
| `pasture_count` | `n` | 牧場の数 |
| `stable_count` | `n` | 厩の数 |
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
| `round_in` | `values` | 現在のラウンドが `values`（1〜14）のいずれか。共通基盤として `RoundFilter`・`CardRequirement::RoundIn` および `CardEffect::{AfterRenovationInRounds, OnPlayGainInRounds, StartRoundGainInRounds, AfterWorkerGainInRounds}` で再利用可能（適用例: B134 名家録の編纂者。B051 はオープンPR #775 と重複するため本基盤適用から除外、A126 は実カード本文がラウンドスペース 1〜4 参照のため別仕様扱い） |
| `has_empty_room` | — | 家に空き部屋がある |
| `stone_rooms_exceed_people` | — | 石の部屋数 > 人物数 |
| `goods_in_fields_before_final_harvest_at_least` | `n` | 最後の収穫前に畑上にあった品物が `n` 以上 |
| `accumulation_at_least` | `space`, `n` | 対象の累積スペースに品物が `n` 以上ある |
| `cards_in_play_at_least` | `n` | 自分の前のカード（職業＋進歩）が `n` 枚以上 |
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
| `action_space_name` | `space` | 使用されたアクションスペースが指定IDと一致（複数は `spaces`） |
| `action_space_name_in` | `spaces` | 使用されたアクションスペースが `spaces` のいずれか |
| `accumulation_space_name` | `space` | 使用された累積スペースが指定IDと一致 |
| `is_action_space` | `space` | そのスペースがアクションスペースである（IDで限定する場合に併用） |
| `is_cumulative_space` | `space` | そのスペースが累積スペースである（同上） |

スペースを指す predicate のパラメータ名は `space` / `spaces` に統一し、`space_name` や `name` は使わない。

## 発動頻度・持続・状態参照

- `frequency`: `once_per_play` / `every_use` / `once_per_round` / `once_per_game` / `end_of_game` / `always`
  および実使用のある `every_round` / `every_harvest` / `once_per_harvest` / `per_round` / `once_per_event` /
  `per_phase` / `unlimited` / `every_turn` / `once`（語義保留・下記運用ルール6）
- `duration`: `instant` / `permanent` / `per_round` / `until_next_harvest`
  および実使用のある `while_wood_on_spaces` / `while_food_on_spaces` / `while_in_stone_house` /
  `while_condition_met` / `delayed_3_rounds`（期間モデル未定義のため語義保留）
- `snapshot`: `before_event` / `before_effect` / `live_state` / `after_event`
  （数量計算がどの時点の状態を見るか。二重付与の防止に必須）
- `decision_owner`: `none` / `owner` / `affected_player` / `random` / `other`

## 別名の統一方針（Issue #423）

同じ意味に複数の綴りがあると、仕様JSONを機械処理する側で取りこぼしが出る。下表の**左は使わず右に統一**する。
2026-12-11 の Issue #423 対応で、`data/bga-card-specs/` と `data/bga-card-tests/` の全件を右側へ置換した
（`scripts/build_bga_card_specs.py` の生成値も同時に更新したため、再生成一致テストは通る）。

| 使わない綴り | 正本 | 備考 |
|---|---|---|
| `scoring` / `final_scoring` / `game_end_scoring` / `end_game_scoring` | `end_scoring` | 最終得点計算。`end_of_game` は頻度側の語で、trigger には使わない |
| `ongoing` / `continuous` | `passive` | イベントではなく状態・権限の付与 |
| `any_time` | `anytime` | V10 のフリーアクション受付窓 |
| `after_play_occupation` | `after_occupation` | |
| `end_of_work_phase` | `after_work_phase` | |
| `after_stable_construction` / `after_stables_built` | `after_stable_built` | G-05 の二重登録を解消 |
| `each_field_phase` | `harvest_field_phase` | |
| `each_time`（頻度） | `every_use` | |
| `once_per_trigger`（頻度） | `once_per_event` | |
| `continuous`（頻度） | `always` | |
| `persistent`（期間） | `permanent` | |
| `wild_boar` | `boar` | エンジン `Animal` の serde 名。G-01（docs とエンジンの正本矛盾）は“エンジン名を正本”として決着 |
| `brick` | `clay` | エンジン `Good` の serde 名。日本語「レンガ」の訳語揺れ |
| `wheat` | `grain` | エンジン `Good` の serde 名。日本語「小麦」の訳語揺れ |

- スペース名の日本語表記（`羊市場`・`柵の建設`・`小麦の種`・`野菜の種`・`日雇い労働者`・`小劇場`）は
  エンジン `Space` の snake_case ID に統一する。ただし `small_theater` は `src/model.rs` の `Space` に
  未登録で、E帯スペースの正式IDは未決のまま（G-06）。仕様側の統一先をここに固定し、エンジン登録は別Issueとする。
- スペースを指す predicate のパラメータは `space` / `spaces` に統一する（`space_name`・`name` は使わない）。
- `gain_points` の数量キーは `points` に統一する（`amount` は使わない）。`grant_action` の対象は
  `action` に統一する（`action_type` は使わない。`actions`（配列）は複数付与の表現として残す）。
- **触らないもの**: 上記以外の未登録 trigger・predicate・`other.kind`、`cost` の家畜表記（`D009`）は、
  エンジン側の語彙整備（G-02 / G-03 / G-08）が決まるまで現状のまま保持する。推測で機械置換しない。

## 運用ルール

1. 1カードの効果が独立した複数の処理に分かれる場合は `effects[]` を複数要素にし、`order` で順序を明示する。
2. 任意発動は `optional: true` とし、`decision_owner` を必ず埋める。
3. 他プレイヤーに影響する `step` は `target` を `all_other_players` などにし、所有者以外へ勝手に加算しない。
4. 数値が式で決まる場合、`snapshot` を `before_effect` にして「効果適用前」を参照することを明示する。
5. 語彙で表現できない効果は `effects: null` のまま `review.status` を `needs_resolution` とし、`unresolved_fields` に理由を書く。無効果のダミーにしない。
6. 意味が一意に決まらない値（`once`、`harvest_end`、`on_use_*`、`once_at_scoring` など）は、
   上の別名表に無い限り置換しない。`review.unresolved_fields` に残し、`review.notes` の散文は
   **逐語保持**する（監査の根拠を消さない）。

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
| `improvement_played_from_hand` | `via_major_or_minor_action`。自身の手札から該当進歩を使用したイベント。`via_major_or_minor_action: true` は**アクション名が Major or Minor Improvement のとき**だけ成立させ、Minor Improvement のみの付与（集会所・家族成長・カード付与）や職業アクション、市場からの大進歩購入は含めない（2026-12-12 決定。`docs/rule-decisions.md` の Issue #390 節） |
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
- `C020` のラウンド依存プレイ制限（ラウンド9以降）、`C054` の柵支払いと after_field_phase トリガー、`C056` の last-stable 判定と per-build 代替支払い、`C003` の未配置人物前提、`C009` の購入時間窓は語彙外のため `needs_resolution` 保持。推測で確定しない。`C054` の厩返却コストは V08 の `play.cost_expr`（`return_stable`）で記録済み。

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
- 第2章（ch07）: `EventKind::WorkPhaseStart`（`dispatch_work_phase_start`）を新設し、`WorkPhaseStartOptionalExchange`（A076）、`StartRoundGainIfStoneStock`（B110）、`StartRoundGainIfStoneSpaceRevealed`（A096）、`StartRoundGainIfReedBedReceivedReed`（B116）、`StartRoundBuyCropsIfHarvestRound`（B070）、`StartRoundBuildStableIfStoneHouse`（B089）、`StartRoundChooseExchange`（C103）、`StartRoundBuyGoodForFamilyFood`（E102）を追加。`verified_round_start_phase_cards()` から既定レジストリへ登録済み。詳細な発火タイミング対応・任意選択の固定ポリシー・対象外 7 枚の理由は `docs/round-start-phase-chapter.md`。
- **B106** は条件充足時に無条件で獲得できる唯一のカードとして実適用。エンジンの `accumulations` はベースアクションスペースも含むため、revealed ラウンドカードのスペースのみを検査する。解釈注記（第三者のWiki記載を基にするが「開始前」の読みに替代案あり）は実装PRに記録し、人間確認を待つ。
- **A090 / A151 / A152 / B097 / B135 / C064** は dormant（発火しない）。round start で生成する PendingDecision には解決窓がなく（`GameState::start_round` は dispatch の Transition を破棄し、次ラウンド境界で pending をエラーにする）、複数所有者が共有 pending を上書きし合う。プレイヤー決定チャネル（耕す畑の位置・手札カードの選択・与える家畜・grain 消費の可否）を導入するまで適用しない。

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

- **この語彙のみで確定可能になるカード（単独9件）**: `C062` 調理場の拡張 / `D088` 石臼職人 / `D095` 現場監督 / `D096` 家具調達人 / `D113` 食料商人 / `D121` 左官 / `D125` 森林交易人 / `D131` 職人技術奨励者 / `E106` 急ぎの売り手。複合関与を含む全38件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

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

### V08. プレイコストの拡張（関与27件 / 単独14件・即効性1位）

**本章は「追加案」から「確定した語彙契約」へ昇格した正本**（2026-12-05 human decision: BGA priority for cost interpretation）。
`play.cost`（固定資源のAND配列）と `play.cost_expr`（構造化式）の **二表現** を許し、両者は排他（同時に存在しない）で、
`cost_expr` が `cost` より強い（primacy）。JSON へ書く場合は **本章の `cost_expr` 文法に厳密に従う**こと
（Rust 側の内部型名ではなく JSON トークンが正本である）。

#### V08-1. 決定すべき5語彙（この章で確定する語彙）

| 語彙 | 所在 | 意味・型 | 根拠カードと記述（BGA準拠） |
|---|---|---|---|
| `alternative_cost_notes` | `play.alternative_cost_notes` | `string` または `null`。**リソースコストではない代替コストの説明文**。`play.cost` が `null`（費用未確定）のとき、この文が存在することで「代替費用の表示が取得済み」を示す。`play.cost` が非 `null` のときはこの欄は「台帳・出典の原文表記の写し」であり、**AND と OR を区別しない**（区別は `cost_expr` 側が行う）。`"ー"` は「費用無し」のプレースホルダであり、代替費用的表現ではない | `A060` 東洋かまど「かまどか調理場を返す」、`A064` 大麦製粉機「1 木,4 レンガ/2 石」、`D082` 狩りの記念品「猪1頭を返すか調理する」、`D080` レンガハンマー「1 木/1 飯」 |
| `cost` | `play.cost` | `[]`（**コストなし**と確認済み）または `[[良好, 量]]` のリスト（**AND 結合**）。`null` は費用未確定。要素は `{"good": <資源名>, "amount": <1以上の整数>}`。同一 `good` の重複は禁止 | 全840枚（`A097` 新入生 `[]`、`A009` 子供の動物市場 `1 羊`、`A064` 大麦製粉機 `1木,4レンガ`） |
| **ORコスト** | `play.cost_expr` の `one_of` | 複数のコストから **1つを選択** して支払う。分岐は `one_of` の `options` 配列。複合（`(2木 OR 2レンガ) + 1葦`）は `all_of` と `one_of` の入れ子で表現する。**どの分岐を支払ったかは所有者の選択**であり、エンジンは選択の根拠を推測しない | `A004` 幅木（2飯/1小麦）、`A064` 大麦製粉機（1木4レンガ/2石）、`B043` 料理店、`B044` ひな小屋、`B046` 会館、`B048` 森の石、`B065` 小麦貯蔵庫、`C040` ズタ袋、`C044` 鶏小屋、`C065` 穀物倉庫、`D080` レンガハンマー、`D083` 残飯、`E002` 改築資材、`E021` 羊皮の絨毯、`E030` 子供のおもちゃ、`E047` 樹液採取器、`E048` 町役場 |
| **動的コスト** | `play.cost_expr` の `by_round` / `amount.source` | **ラウンドや状況に応じて変化するコスト**。ラウンド別は `by_round` の `bands`（`min_round`〜`max_round` の閉区間、`cost` を持つ）。数量式は `amount` の `{"source": <ソース名>}`。ソース名は `family_count` / `remaining_harvests` / `room_count` / `current_round` / `completed_harvests` / `harvested_grain_count` に限る | `A020` 畝立て鋤（R1-3: 小麦1 / R4-5: 小麦1+食料1）、`B036` ガラスビン（家族1人につきレンガ1+食料1）、`B044` ひな小屋（残収穫数分の木材）、`C165` 獲物捕り（残収穫数分の食料） |
| **非資源コスト** | `play.cost_expr` の `item.kind` | **食木石墨竜以外のリソースをコストとする表現**。`good` 以外の `kind` を使う: `animal`（家畜1頭）/`return_improvement`（進歩を供給へ返却）/`return_stable`（厩を供給へ返却）/`spend_fence`（手元の柵を消費）/`return_or_cook_animal`（家畜を返却または調理）。**返却・消費対象の所在と個数はカード固有で未確定のものは `needs_resolution` のまま** | `A060` 東洋かまど（かまど/調理場返却）、`A009` 子供の動物市場（1羊）、`C054` 露店（厩1返却・柵1支払）、`C060` 陶工の小窯（レンガ窯/石窯返却）、`D082` 狩りの記念品（猪1返却/調理）、`D102` 厩の見本作り（厩1返却） |

#### V08-2. `cost_expr` の JSON 文法（正本）

外側ノードの `type` で識別する。`type` 以外のキーは許されない。

| `type` | キー | 意味 |
|---|---|---|
| `item` | `item`（1個） | 単一の支払い単位。下記「`item` の `kind`」を参照 |
| `all_of` | `items`（1個以上） | すべて支払う（AND） |
| `one_of` | `options`（2個以上） | **いずれか1つ**を支払う（OR）。**2個未満は不正**（分岐の意味がない） |
| `by_round` | `bands`（1個以上） | `min_round`（1〜14）〜`max_round`（1〜14、`min_round` 以上）の `cost` をラウンドで切り替える。**帯は重ならない** |

`item` の `kind` と対応するキーは次のとおり（`kind` 以外のキーは許されない）。

| `kind` | キー | 値 |
|---|---|---|
| `good` | `good` / `amount` | `good` は `food`/`wood`/`clay`/`reed`/`stone`/`grain`/`vegetable`。`amount` は 1以上の整数、または `{"source": <ソース名>}` |
| `animal` | `animal` / `amount` | `animal` は `sheep`/`boar`/`cattle`。`amount` は 1以上の整数 |
| `return_improvement` | `options` | 返却できる進歩の型名配列（`fireplace2`/`fireplace3`/`hearth4`/`hearth5`/`clay_oven`/`stone_oven`/`well`/`joinery`/`pottery`/`basketry`）。**1個以上** |
| `return_stable` | `amount` | 1以上の整数 |
| `spend_fence` | `amount` | 1以上の整数 |
| `return_or_cook_animal` | `animal` / `amount` | `animal` は `sheep`/`boar`/`cattle`。`amount` は 1以上の整数 |

#### V08-3. 表現の優先関係と禁止事項

- `play.cost` と `play.cost_expr` は **排他**。両方が同時に存在する仕様は不正。
- `review.status == "bga_checked"` のカードは `cost` と `cost_expr` の **どちらか一方** で費用が決まっている必要がある（両方 `null` は不正）。
- `play.cost` に OR を **和无_resource配列で代用しない**。OR は必ず `cost_expr` の `one_of` で表現する。`alternative_cost_notes` に `/` や `OR` があっても、`play.cost` が非 `null` のときは **AND 配列**を意味しない（`cost` は台帳の `cost` 欄一致的固定費用だけを持つ）。
- 動的・非資源・OR を含むカードは `review.status` を `needs_resolution` から `bga_checked` へ **上げない**。エンジン実装と回帰テストが揃うまで fail-closed を維持する（`docs/bga-card-effect-vocabulary.md` 冒頭の実装ゲート規則）。
- **`alternative_cost_notes` は機械可読ではない**。人による説明であり、構文の根拠にしない。機械可読な根拠は `cost_expr` のみ。

#### V08-4. エンジン実装状態（Rust）

- 統一 `CostExpr` モデル（OR選択・動的式・非資源返却）は **PR #662**（`feat/cost-exchange-engine-v04-v08`）で実装済み。`src/cost_exchange.rs` の `CostExpr` / `PaymentItem` / `QuantityExpr` / `RoundCostBand` が相当する。
- **PR #662 の JSON 文法と Rust 型は token が一致していない**。Rust 側は `#[serde(rename_all="snake_case")]` の素の derive のため `CostExpr::Item` は `{"item": {...}}` としてのみデコードされ、`Improvement` の serde token は `fireplace2` 系で本章の `fireplace2` 系と一致する一方、`return_improvement` の `options` に `fireplace_2` 表記を用いた specs とは食い違う。**本章の JSON 文法が正本**であり、実装へ反映する差分は別PRで扱う。
- A060 東洋かまど・A097 新入生のカード実装は `t_4f0de19c`（Batch 3: Play cost and identity implementation）に委譲済み。

- **この語彙のみで確定可能になるカード（単独14件）**: `A004` 幅木 / `A009` 子供の動物市場 / `A020` 畝立て鋤 / `A064` 大麦製粉機 / `B036` ガラスビン / `C040` ズタ袋 / `C044` 鶏小屋 / `C165` 獲物捕り / `D083` 残飯 / `E002` 改築資材 / `E021` 羊皮の絨毯 / `E030` 子供のおもちゃ / `E047` 樹液採取器 / `E048` 町役場。複合関与を含む全27件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V09. 予約配置（未来ラウンドスペース配置）と遅延発動の追加案（関与25件 / 単独2件）

既存の `place_on_round_spaces` を以下のスケジュール仕様で統一拡張する。

| パラメータ / 新操作 | 構造・意味・エッジケース規則 | 根拠カードと記述 |
|---|---|---|
| `schedule`（`rounds` の統一拡張） | `{"mode": "offsets", "offsets": [3, 6, 9], "overflow": "discard"}`（現在ラウンド+k、**14を超えるラウンドは生成せず破棄**） / `{"mode": "next_n", "n": 6, "overflow": "clamp_14"}` / `{"mode": "fixed_remaining", "rounds": [8, 10, 12]}` / `{"mode": "alternating_next_n", "sequence": ["wood","clay","wood","clay","wood","clay"]}` / `{"mode": "offset_expr", "expr": {"op":"add","args":["current_round","building_materials_count"]}}` | `A089` 厩設計士（+3/+6/+9）、`C065` 穀物倉庫（8/10/12の残り）、`C078` ヒキガエル（+5/7/9/11/13）、`C166` 牛使い（+5/+8）、`D022` 労働許可証（現在R+資材数）、`D091` 鋤手（+4/+7/+10）、`D111` 内装業者（次6R、複数改築時は重複積載）、`D147` 罠づくり、`E120` くず回収者（木/レンガ交互6R） |
| `marker_kind` 拡張 | 既存品物に加え `stone_room_conditional`（R12開始時に石の家なら無料建設・そうでなければ破棄）、`field_tile`（無料耕作マーカー）、`person_from_supply`（指定ラウンドのみ使用可能な人物） | `B014` 鷹の塔、`D022` 労働許可証、`D091` 鋤手 |
| `reveal_round_space_early` (`operation: other`) | `round: 14`。ラウンド14のアクションスペースカードを早期公開する | `B023` 最終章 |

- **この語彙のみで確定可能になるカード（単独2件）**: `C078` ヒキガエル / `C166` 牛使い。複合関与を含む全25件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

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

本節は、`data/bga-card-specs/*.json` のうち `review.status == "needs_resolution"` 全346件（2026-12-04 時点のスナップショット。現行 main は 342 件で、差はその後 `bga_checked` へ進んだカード）の `review.unresolved_fields` を全件集計（詳細は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md)）したうえで、実装側がそのままデータ契約・エンジン仕様として採用できる語彙追加案を定義する。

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
| `modify_cooking_or_baking` (`operation: other`) | `mode` (`cooking_conversion` / `bake_bread`), `rates`, `exclude_goods`（例 `["boar"]`）, `multiplier`（2倍）, `per_improvement_once_per_harvest`（調理進歩ごとに各収穫1回） | `A060` 東洋かまど（猪不可）、`C062` 調理場の拡張（調理進歩ごとに1回2倍）、`D056` 屠畜場、`D059` 掘り土窯、`E063` 鉄窯（1小麦→6食料）、`E064` 簡易窯 |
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

- **台帳 `cost` が `unknown` の行は `play.cost` を `null` のまま残す。** `cost_expr` は台帳・Wiki が報告する代替／選択コストの記録であり、確定した基本コストを意味しない。確定コストが判明するまで、該当カードの `review.status` は `needs_resolution` のままとする（`play.cost_expr` の存在だけで `bga_checked` に上げない）。
- **家畜を支払うコストは `kind: "animal"`**（`animal` / `amount`）で書き、`kind: "good"` の `good` に家畜名を入れない。

| 拡張形式（`play.cost_expr`） | 正規構造・意味 | 根拠カードと記述（BGA準拠） |
|---|---|---|
| 原子コスト | `{ "type": "item", "item": {"kind":"good", "good":"food", "amount":2} }`。`kind` は `good` / `animal` / `return_improvement` / `return_stable` / `spend_fence` / `return_or_cook_animal`。`amount` は非負整数、`{"source":"family_count"}` などの数量源、または `{"per":{"source":"family_count","factor":1}}` | `A009` 子供の動物市場（1羊）、`A060` 東洋かまど（かまど/調理場返却）、`B036` ガラスビン（家族1人につきレンガ1+食料1）、`C054` 露店（厩1返却） |
| AND / OR コスト | `all_of` は `items`、`one_of` は `options` に再帰的なCostExpr配列を持つ。例: `{ "type":"one_of", "options":[{"type":"item","item":{"kind":"good","good":"food","amount":2}}, {"type":"item","item":{"kind":"good","good":"grain","amount":1}}] }`。複合（`(木1 + 粘土4 OR 石2)`）は `all_of` / `one_of` の入れ子 | `A004` 幅木（2飯/1小麦）、`A064` 大麦製粉機（木1+粘土4/石2）、`B043` 料理店、`B044` ひな小屋、`B046` 会館、`B048` 森の石、`B065` 小麦貯蔵庫、`C040` ズタ袋、`C044` 鶏小屋、`C065` 穀物倉庫、`D080` レンガハンマー、`D083` 残飯、`E002` 改築資材、`E021` 羊皮の絨毯、`E030` 子供のおもちゃ、`E047` 樹液採取器、`E048` 町役場 |
| ラウンド別コスト | `by_round.bands` は `min_round` / `max_round` / `cost` を持ち、範囲は昇順・非重複（検証スクリプトが逆転・重複・順序外れを拒否する）。 | `A020` 畝立て鋤（R1-3: 小麦1 / R4-5: 小麦1+食料1） |
| 非資源コスト | `return_improvement.options` は返却する進歩の候補、`return_stable.amount` は厩数、`spend_fence.amount` は手元柵消費、`return_or_cook_animal` は家畜種と数量を表す。**同じ `options` に入れても1枝は1種類のみ**とし、複数種類の候補は `one_of` の枝に分ける（後述の `C054` 例）。 | `A060` 東洋かまど（かまど/調理場返却）、`C054` 露店（厩1返却）、`C060` 陶工の小窯（レンガ窯/石窯返却・要対応） |
| 支払った選択肢の参照 | 将来の効果がどのコスト枝を選んだかに依存する場合は、支払選択と後続効果の対応を別途仕様化する。`cost_expr` の構造だけで暗黙の効果を推測しない。 | `B065` 小麦貯蔵庫（木2→2R / レンガ2→3R / 石2→4R） |

- **この語彙でコスト契約を記録したカード（全20枚）**: `A004` 幅木 / `A009` 子供の動物市場 / `A020` 畝立て鋤 / `A060` 東洋かまど / `A064` 大麦製粉機 / `B036` ガラスビン / `B044` ひな小屋 / `B046` 会館 / `C040` ズタ袋 / `C044` 鶏小屋 / `C054` 露店 / `C060` 陶工の小窯 / `C065` 穀物倉庫 / `D080` レンガハンマー / `D083` 残飯 / `E002` 改築資材 / `E021` 羊皮の絨毯 / `E030` 子供のおもちゃ / `E047` 樹液採取器 / `E048` 町役場。台帳の基本コストが `unknown` のカードは `review.status` を `needs_resolution` のまま維持する。`C165` 獲物捕りは台帳 `cost: none` と本文の「残り収穫数だけ食料を支払う」が食い違うため、この語彙ではコスト契約を追加せず未解決のまま残す。複合関与を含む全27件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。
- **非資源コストの正規表現例（A060 東洋かまど）**: 返却する候補は1枝1種類に分ける。
  `{ "type": "one_of", "options": [ { "type": "item", "item": { "kind": "return_improvement", "options": ["fireplace_2"] } }, { "type": "item", "item": { "kind": "return_improvement", "options": ["fireplace_3"] } }, { "type": "item", "item": { "kind": "return_improvement", "options": ["hearth_4"] } }, { "type": "item", "item": { "kind": "return_improvement", "options": ["hearth_5"] } } ] }`

---

### V09. 予約配置（未来ラウンドスペース配置）と遅延発動の追加案（関与25件 / 単独2件）

既存の `place_on_round_spaces` を以下のスケジュール仕様で統一拡張する。

| パラメータ / 新操作 | 構造・意味・エッジケース規則 | 根拠カードと記述 |
|---|---|---|
| `schedule`（`rounds` の統一拡張） | `{"mode": "offsets", "offsets": [3, 6, 9], "overflow": "discard"}`（現在ラウンド+k、**14を超えるラウンドは生成せず破棄**） / `{"mode": "next_n", "n": 6, "overflow": "clamp_14"}` / `{"mode": "fixed_remaining", "rounds": [8, 10, 12]}` / `{"mode": "alternating_next_n", "sequence": ["wood","clay","wood","clay","wood","clay"]}` / `{"mode": "offset_expr", "expr": {"op":"add","args":["current_round","building_materials_count"]}}` | `A089` 厩設計士（+3/+6/+9）、`C065` 穀物倉庫（8/10/12の残り）、`C078` ヒキガエル（+5/7/9/11/13）、`C166` 牛使い（+5/+8）、`D022` 労働許可証（現在R+資材数）、`D091` 鋤手（+4/+7/+10）、`D111` 内装業者（次6R、複数改築時は重複積載）、`D147` 罠づくり、`E120` くず回収者（木/レンガ交互6R） |
| `marker_kind` 拡張 | 既存品物に加え `stone_room_conditional`（R12開始時に石の家なら無料建設・そうでなければ破棄）、`field_tile`（無料耕作マーカー）、`person_from_supply`（指定ラウンドのみ使用可能な人物） | `B014` 鷹の塔、`D022` 労働許可証、`D091` 鋤手 |
| `reveal_round_space_early` (`operation: other`) | `round: 14`。ラウンド14のアクションスペースカードを早期公開する | `B023` 最終章 |

- **この語彙のみで確定可能になるカード（単独2件）**: `C078` ヒキガエル / `C166` 牛使い。複合関与を含む全25件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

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

## 2026-12-05追補：ラウンド境界トリガーの語彙補完（PR #600 レビュー起点）

`data/bga-card-specs/*.json` が既に使っているのに、上の「発動イベント（`effects[].trigger`）」表へ未掲載だった語を追記する。意味は各 spec の `review.notes` / `effects[].notes` の要約であり、**新しいルール解釈の決定ではない**。エンジン側の実装完了を意味しない点も従来どおり。

| trigger | 意味 | 発動主体 |
|---|---|---|
| `setup_phase_end` | ラウンド準備フェイズの終わり。累積スペースの補充が済み、労働フェイズが開く直前の時点。`B110` 路面舗装工で使用。 | 所有者 |
| `reed_bed_cumulative_space_receives_reed` | 累積スペース「葦原」が空の状態から葦を受け取ったとき（準備フェイズの1個補充がこれにあたる）。`B116` 岸辺の林業者で使用。 | 所有者 |

- 既存表にある関連語: `round_start`（C103/E102）、`work_phase_start`（A076）、`harvest_start`（B070）、`stone_accumulation_space_revealed`（A096、2026-11-09追補）。
- **未解決（人間確認待ち）**: `B070` 新規購入は spec の `trigger` が `harvest_start`（＝各収穫の開始時、畑フェイズ前）だが、同じ spec の `notes` と実装（PR #600）は「収穫のある各ラウンドの前／ラウンド開始時」として扱っている。参照時点が収穫の開始時とラウンド開始時で異なり、購入した穀物をそのラウンドの労働フェイズで種まきできるかが変わる。どちらを正とするかを決めるまで、`harvest_start` の意味を「ラウンド開始前」へ広げない（PR #600 レビューの P1、および Issue #712 を参照）。
- `B089` 馬手の「石の家でのラウンド開始・木材1で厩1」は spec の `effects[]` に独立効果として構造化されておらず、`on_play` 効果の `operation: other` 説明文にのみ書かれている。データ契約としては未確定のため、この表への追加もしない（PR #600 レビューの P2、および Issue #712 を参照）。
