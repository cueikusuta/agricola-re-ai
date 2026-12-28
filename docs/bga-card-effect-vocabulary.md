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
| `anytime` | 解決中のアクションを除く任意の合法時点で発動できるフリーアクション（自手番・他者手番・収穫中・ラウンド間を含む。V10 の受付窓・連続実行・取消境界の定義が必須。現行エンジンの ActionWindow は自手番前後のみで、他者手番・収穫・ラウンド間の窓は未配線） | 所有者 |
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
| `choice` | `options` から1つを選ぶ。選択者は `decision_owner`。E102の条件付き購入は下記の `pay` を使う。 |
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
| `play_occupation_from_hand` | `count`, `occupation_food_cost`, `trigger_played_occ_on_current_space`。手札から職業を `count` 枚（C131 は1枚）プレイし、`occupation_food_cost`（C131 は食料1）を職業の通常コストに追加で払う。`trigger_played_occ_on_current_space: true` は、プレイした職業自身の現在スペースのトリガー（C131 は「小麦の種」）を同じ行動で発動させること。C131 個人教師で使用。|
| `pick_random_from_hand` | `pool`, `sample_size`, `then`。手札から `pool` のカードを `sample_size` 枚無作為に引く。`then` は後続指示（`play_free`＝無料でプレイ / `play_for_2_food_or_pass_left`＝飯2でプレイ、払えなければ左隣の手札へ渡す）。A003/B003 で使用。決定主体は `decision_owner: "random"`。|

#### 支払いを伴う `choice`（E102）

`params.pay` がある場合、選択者は `pay.good` を `pay.amount`（数量式）だけ支払えるときに限り、
選んだ品物を購入できる。在庫が必要数と同数でも購入できる。支払いと獲得は一組で、先払いはしない。
`if_cannot_pay: "no_spend_no_gain"` は支払い不足時に支出も獲得もないことを表す。
`optional: true` で辞退した場合も同じ。`kind` は `choice` のままとし、別の `action` は加えない。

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
`column_with_room` `wood_on_card` `unused_spaces_adjacent_to_house`
 `farm_spaces_with_cattle`

- `unused_spaces_adjacent_to_house`（D033）は、縦横いずれかで部屋に接する未使用区画の数。複数の部屋に接する区画も1つとし、斜めのみの隣接、厩、畑、牧場は数えない。通常の未使用区画の減点は別に計算する。

- `major_improvement` は所有し自分の場にある大きい進歩の枚数（交換で市場へ返却済みは除く）、`minor_improvement` は自分の場に出ている小さい進歩のみの枚数（大進歩・未プレイ手札・左隣移動済みは除く、`B133` 等で使用）、`improvement` は両者の合計、`occupation` は場に出ている職業（`B133` 自身も含む）を指す。

家畜名と品物名は**エンジンの serde 名**を正本とする（`src/model.rs` の `Animal` は
`sheep` / `boar` / `cattle`、`Good` は `wood` / `clay` / `reed` / `stone` / `food` / `grain` / `vegetable`）。
`wild_boar`・`brick`・`wheat` は同義の別表記であり、仕様JSON・テスト契約では使わない（Issue #423 で統一）。
`pig` は `pig_market` スペースの略記として使わない。

## 条件（`effects[].conditions[]`）

| predicate | params | 意味 |
|---|---|---|
| `improvement_matches` | `cost_includes_good`, `cost_min_amount`（既定1） | 大小進歩の印刷コストで指定資源が下限以上かを判定する。固定分に選択肢ごとの合計の最大値を加え、実際の支払いや割引には依存しない。D080 はレンガ2以上（#2596）。 |
| `worker_space_used` | `space` または `spaces` | 対象スペースが使われた |
| `action_space_occupied` | `space`（`lessons_any`） | 指定のアクションスペースがラウンド中に誰か（自分・他者を問わない）が使用済みかを判定する。`lessons_any` は基本の「授業」と3人以上で加わる「授業」の両方を指す。C131 個人教師で使用（実装は `card_events::resolve::on_play::handle_after_worker_space_play_occupation_if_lessons_occupied` が `space_use_extra_action_ops::is_lessons_space` で確認）。 |
| `is_space_revealed_before_latest_completed_harvest` | なし | 使用マスが、直近に完了した収穫のラウンドで公開されたカードかを判定する。最初の収穫前は偽（B112）。 |
| `any_player` | — | 発動主体を全プレイヤーに広げる |
| `other_player_only` | — | 所有者以外のプレイヤーに限定 |
| `house_is` | `house`（`wood` / `clay` / `stone` または配列） | 家の材質 |
| `room_count` | `n` | 部屋数がちょうど `n` |
| `room_count_in` | `values` | 部屋数がいずれか |
| `rooms_exceed_people` | — | 部屋数 > 人物数 |
| `occupation_count` | `n` / `max` | 出している職業数 |
| `building_materials_count` | `n` | ストックの建設資材（木材・レンガ・石・葦の合計）が `n` 以上（D022 労働許可証の前提。B018 草地鍬と同じ読み） |
| `improvement_count` | `n` | 出している進歩数 |
| `cards_in_front` | `n` | 自分の前に出している職業・進歩カードの合計枚数が `n` 枚以上（D047 教会墓地の「あなたの前のカード*10枚」＝職業と進歩の合計、E041 泥水の「あなたの前にカードが5枚ある」に対応） |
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

- `frequency`: `once_per_play` / `every_improvement`（進歩の取得ごと） / `every_use` / `once_per_round` / `once_per_game` / `end_of_game` / `always`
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
- `A089` は2026-12-04の出典照合で `bga_checked`（+3/+6/+9のうち14以下のみ、`overflow: "ignore"`）へ昇格し、Issue #1969 / PR #2911 で印刷本文準拠の各スペース任意（部分集合選択 `optional: true` / `decision_owner: "owner"` / `selection: "any_subset"`、0〜3個）として確定済み。未知のラウンド15以降を生成しない。

## 2026-11-09追補：Issue #226 A091〜A114の追加語彙

この節はカード仕様JSONの新規語彙を定義する。**本節の存在はRustエンジンでの実装完了を意味しない**。各カードの `review.status=needs_resolution` は仕様の未解決を示す記録であり、確定済み範囲の実装を止める理由にはしない（AGENTS.md 第3項）。未確定部分は `unresolved_fields` に残す。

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
| `grant_action` | action: `minor_improvement` / `major_or_minor_improvement`。手札/市場を合法なものに限定。`counts_as_minor_improvement_action: false` は「小進歩アクション」扱いを外す（B131） |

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
- `A071` と `C018` と `C057` の「いつでも（anytime）」トリガーは、2026-12-11追補（本ファイル末尾）で語彙を整理したが、受付窓の境界は未確定である。
- `C018`（2026-12-17 Update）: V10 フリーアクション基盤（`AnytimeSpec` + `legal_anytime_actions` / `apply_free`）で `AnytimeActionKind::ClearFieldAndPlow { requires_cultivated_fields, fields_to_clear, plow_amount }` として実装し、`tests/c018_roll_over_plow.rs` で通常・境界・再演を固定した。受付窓は自ターンの `OwnTurnBeforeWork` / `OwnTurnAfterWork` のみで、収穫中の anytime は窓モデルで表現できないため `review.status: needs_resolution` を維持する。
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
- 第2章（ch07）: `EventKind::WorkPhaseStart`（`dispatch_work_phase_start_with_accumulations`）を新設し、`WorkPhaseStartOptionalExchange`（A076）、`StartRoundGainIfStoneStock`（B110）、`StartRoundGainIfStoneSpaceRevealed`（A096）、`StartRoundGainIfReedBedReceivedReed`（B116）、`StartRoundBuyCropsIfHarvestRound`（B070）、`StartRoundBuildStableIfStoneHouse`（B089）、`StartRoundChooseExchange`（C103）、`StartRoundBuyGoodForFamilyFood`（E102）を追加。`verified_round_start_phase_cards()` から既定レジストリへ登録済み。詳細な発火タイミング対応・任意選択の固定ポリシー・対象外 7 枚の理由は `docs/round-start-phase-chapter.md`。
- **B106** は条件充足時に無条件で獲得できる唯一のカードとして実適用。エンジンの `accumulations` はベースアクションスペースも含むため、revealed ラウンドカードのスペースのみを検査する。解釈注記（第三者のWiki記載を基にするが「開始前」の読みに替代案あり）は実装PRに記録し、人間確認を待つ。
- **A090 / A151 / A152 / B097 / B135 / C064** は dormant（発火しない）。round start で生成する PendingDecision には解決窓がなく（`GameState::start_round` は dispatch の Transition を破棄し、次ラウンド境界で pending をエラーにする）、複数所有者が共有 pending を上書きし合う。プレイヤー決定チャネル（耕す畑の位置・手札カードの選択・与える家畜・grain 消費の可否）を導入するまで適用しない。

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
- #1491 以降、C074 と C079 の `rounds: "remaining_even"` は `RoundSpaceTargets::RemainingEven` で扱う。現在のラウンドは含めない。一般の `remaining_odd` とは別で、B096 の `next_2_odd` は `NextOdd { count: 2 }` を使う。
- C077 の `rounds: 3`、C078 の `schedule.mode: "offsets"`、C118 の `schedule.mode: "next_n"` は `Offsets` で表せる。いずれもR14を超えた配置は破棄する。
- 上記5枚の `round_space_has_placed_good` は、該当するプレイヤーが該当するカードで置いた分だけを `StartRoundCollectOwnRoundSpace` で受け取ることで満たす。判定のための別台帳は作らない。[典拠と井戸との順序](future-round-reservation-foundation.md)を参照。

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
| `before_pay_occupation_cost` | 職業カードのプレイコスト支払い直前。任意交換は職業プレイより先に選択・適用し、交換後の食料を同じ支払いに利用できる | `snapshot=before_event` | `D049` 本棚・`D152` パトロンの食料付与、`B063` 味見の任意交換、`E060` 軍手の費用代用 |
| `after_field_plowed` | 「畑を耕す」操作で畑タイルを得た直後（非耕作の畑獲得と区別） | `after_field_gained`（全獲得）と使い分け | `E164` 山の耕作者「畑を耕すたびに」、`D104` 耕作者「新しい畑タイル1枚につき」 |

#### 既存 `trigger` のスコープ・頻度拡張

- `after_renovation` / `after_improvement`: `conditions` の `any_player` / `other_player_only` との併用を正式許可（根拠: `C149` 資材再生業者、`C153` 原型製作者、`D077` 再生レンガ、`D163` 旅する壁職人、`E154` 辺境伯、`E156` 粘土坑所有者）。
- `frequency`: `once_per_work_phase`（1労働フェイズにつき1回まで。根拠: `B124` 整地人、`D093` 羊調査員）および `once_per_harvest`（1収穫につき1回まで。根拠: `C124` 石材輸入業者、`D133` ビール露店経営者、`D155` 黒檀細工職人、`E109` 編みひも作り、`E153` 石の彫刻家）を追加。
- **実装着地（Issue #2165）**: `after_renovation` + `other_player_only` + `renovation_target_is: {house}` は共通語彙 `CardEffect::AfterOtherPlayerRenovationToHouseGain { house, good, amount }`（改築1回につき1回。木の家からの石の家への直接改築も含み、所有者自身の改築と別材質への改築では発火しない）に、`after_room_construction` + `other_player_only` + `house_is: {house}` は `CardEffect::AfterOtherPlayerRoomBuildGain { house, good, amount }`（建設した部屋数ぶん、部屋ごとに発火。改訂版英文 "builds a stone room" の読みで `docs/rule-decisions.md` 2026-12-14 D162-D166 バッチ案Aに従う）に着地した。両語彙とも `D163` 専用ではなく指定材質・品物・数量をパラメタ化した共通語彙で、`card_events::dispatch_other_player_renovation`（通常の clay-construction 経路と保留チェーン再開経路の双方）および pending 付与の Build Rooms 経路（`dispatch_other_player_room_build_gains`）から解決される。`D163` のカード定義・仕様JSONの確定は本語彙の利用側であり本項の範囲外。

- **この語彙のみで確定可能になるカード（単独13件）**: `B027` 工具箱 / `B124` 整地人 / `C110` 自家醸造師 / `C153` 原型製作者 / `C155` 食料供給人 / `D089` 厩番 / `D104` 耕作者 / `D123` 改築準備 / `D129` 材木の名手 / `D133` ビール露店経営者 / `D155` 黒檀細工職人 / `D160` 助産師 / `D163` 旅する壁職人。複合関与を含む全133件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V02. 条件述語・カウント源・数量式の追加案（関与123件 / 単独14件）

#### 新しい `predicate`

| predicate | params | 意味・評価 | 根拠カードと記述（BGA準拠） |
|---|---|---|---|
| `round_lte` / `round_gte` / `round_is` | `n`（整数） | 現在ラウンドが `<= n` / `>= n` / `== n` | `B014` 鷹の塔（R7以前）、`B023` 最終章（R13以前）、`B038` 建設予定地（R4以前）、`C020` もぐら鋤（R9以降）、`C100` 使用人頭（R11以前）、`E119` 土地相続人（R4以前・R9） |
| `resource_at_most` | `good`, `n`（整数または式） | ストックの `good` が `n` 以下（`0` で未所持を表現） | `C058` 木彫「手元の木材が5以下」、`D076` 生活保護「食料0」、`C125` 夜間労働者 / `E162` 起業家「所持していない建築資材」 |
| `resource_at_least_expr` | `good`, `expr` | ストックの `good` が数量式 `expr` 以上 | `C111` 小動物飼育員「食料 >= 現在ラウンド番号」 |
| `family_size_compare` | `op` (`lte`/`eq`/`gte`), `n`, `scope`（省略時 `owner`） | 家族人数が `n` と指定関係。D157は増員直後の当人を `acting_player`、終了時に所有者以外の各人すべてを `all_other_players` として比較 | `B022` 旅行靴（4人以下）、`D024` 兄弟愛（ちょうど4人）、`D157` パーティー主催者（5人目） |
| `has_unplaced_person` | `scope` (`owner`/`all_other_players`/`all_players`), `min` | 指定主体に未配置人物が `min` 人以上残っている | `C003` 馬車旅行、`C093` 内地管理者、`E062` 発酵生地「全プレイヤーが未配置人物1人以上」 |
| `worker_placement_ordinal` | `n`（整数または `"last"`）, `scope` (`owner`/`round`) | 当該ラウンドで自分の `n` 番目（または最後）の人物配置 | `D094` 恐妻家（2人目）、`D150` 信仰深い配偶者（2人目）、`E056` ローマ土器、`E116` もみの木切り、`E131` 市場長 |
| `minor_improvement_count` | `op` (`eq`/`lte`/`gte`), `n` | 出している**小進歩のみ**の枚数（大進歩を含まない） | `E111` 世捨て人「自分の前に小進歩がない（`eq: 0`）」 |
| `improvement_matches` | `kind` (`minor`/`major`/`cooking`/`baking`), `names`, `cost_includes_good`, `cost_min_amount`, `played_from_hand` | 印刷コストの2引数は上表に登録済み。その他は種別・カテゴリ・手札プレイ判定の案 | `C115` 種まき人（大進歩）、`C137` 炭焼き（パン焼き進歩）、`D080` レンガハンマー（レンガ2以上）、`E054` 密輸品、`E156` 粘土坑所有者、`E165` 熟練猟師 |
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
| カテゴリセレクタ | `any_accumulation_space`, `any_non_accumulation_space`, `any_wood_accumulation`, `any_clay_accumulation`, `any_reed_accumulation`, `any_stone_accumulation`, `any_food_accumulation`, `any_building_resource_accumulation`, `any_animal_accumulation` | `A146` 倉庫管理係、`C148` 泥だらけの入居者、`D105` 彫刻家、`E116` もみの木切り、`E129` 模倣者、`E158` 石材保管人 |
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
| `grant_action` 拡張 (`operation`) | `without_person` (bool: 人物未配置で実行), `timing` (`immediate` / `deferred_token`), `free_cost` (bool), `source` (`hand_only` / `market_only` / `any`), `counts_as_minor_improvement_action` (bool: false で小進歩アクション扱いを外す) | `C094` 厩掃除人、`D018` 蒸気鋤、`D087` 建築士、`D097` 無心する学生、`D130` 日曜大工、`E115` 種の下僕、`B131` 装備品揃え |
| `skip_phase` (`operation: other`) | `scope` (`entire_next_harvest` / `field_and_breeding_this_harvest`), `waive_feeding` (bool) | `C108` 居候（次の収穫スキップ・給餌不要）、`E058` 昼どきのビール（畑・繁殖フェイズスキップ） |
| `forbid_action` (`operation: other`) | `action` (`play_occupation` / `family_growth` / `discard_goods`), `goods`, `until_round`, `escape_condition` | `D050` 対外援助（R12〜14制限）、`E101` はみだし者（職業禁止）、`E124` 市長候補者（木・石廃棄禁止）、`E155` 空想家（家族増員禁止＋解除条件） |

- **この語彙のみで確定可能になるカード（単独6件）**: `A092` 養父母 / `A094` 怠惰な種まき / `B024` 投げ縄 / `C140` 包装の達人 / `C168` 動物捕り / `E115` 種の下僕。複合関与を含む全39件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

---

### V06. 最終得点計算の拡張案（関与34件 / 単独4件）

| 語彙（種別） | 引数・意味 | 根拠カードと記述 |
|---|---|---|
| `target: all_tied_most` / `sole_most` | `metric`（`rooms`, `vegetables_on_fields`, `fenced_stables`, `pastures`, `animal_capacity`, `family_size`）。全プレイヤー中で最多（タイ全員含む `all_tied_most`、単独のみ `sole_most`）のプレイヤー全員に `gain_points` を適用 | `B136` 執事（部屋最多タイ全員3点）、`C136` 牧場長（収容力最多タイ）、`D135` 園芸事務長（畑野菜最多タイ）、`D136` 家畜活動家（柵内厩最多タイ）、`D157` パーティー主催者（単独5人）、`E135` ピクルス作り（野菜最多タイ）、`E136` 畜産労働者（牧場最多タイ） |
| `ceil_div` (`expression.op`) | `[expr, n]`。切り上げ除算（`0.5点切り上げ` = `ceil_div(pair_count, 2)`） | `D031` 貯蔵部屋（小麦＋野菜ペアごとに0.5点切り上げ）、`E133` チャンピオンブリーダー（0.5点） |
| `per_entity_threshold_sum` (`expression.op`) | `[entity_collection, metric, threshold_table]`。各畑・各牧場・各柵外厩ごとに個別に閾値表を評価して合算 | `C099` ガーデンデザイナー（各畑の食料1/4/7→1/2/3点） |
| `species_with_one_unfenced_singleton_stable` (`count` の対象) | 羊・猪・牛のうち、その種を1頭だけ飼う柵外厩がちょうど1つある種の数（0～3）。同種の該当厩が複数ならその種だけ除外 | `D029` 畜糞用くまで |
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
#687 で確認した実装済みの範囲は、C078 の `offsets` と C118 の `next_n`（いずれも `overflow: "discard"`）。下表の他の指定やカードの実装状況とは区別する。

| パラメータ / 新操作 | 構造・意味・エッジケース規則 | 根拠カードと記述 |
|---|---|---|
| `schedule`（`rounds` の統一拡張） | `{"mode": "offsets", "offsets": [3, 6, 9], "overflow": "discard"}`（現在ラウンド+k、**14を超えるラウンドは生成せず破棄**） / `{"mode": "next_n", "n": 6, "overflow": "discard"}` / `{"mode": "next_n_from_set", "rounds": [4,7,9,11,13,14], "n": 3, "overflow": "discard"}`（指定集合のうち現在ラウンドより後の近い n ラウンド、D067 刈り取りフック） / `{"mode": "fixed_remaining", "rounds": [8, 10, 12]}` / `{"mode": "alternating_next_n", "sequence": ["wood","clay","wood","clay","wood","clay"]}` / `{"mode": "offset_expr", "expr": {"op":"add","args":["current_round","building_materials_count"]}}` | `A089` 厩設計士（+3/+6/+9）、`C065` 穀物倉庫（8/10/12の残り）、`C078` ヒキガエル（+5/7/9/11/13）、`C166` 牛使い（+5/+8）、`D022` 労働許可証（現在R+資材数）、`D091` 鋤手（+4/+7/+10）、`D111` 内装業者（次6R、複数改築時は重複積載）、`D147` 罠づくり、`E120` くず回収者（木/レンガ交互6R） |
| `selection`（任意配置の部分集合選択） | `"any_subset"`（`offsets` のうち 14 以下の候補から 0〜`offsets.len()` 個を所有者が個別に選択。供給上限がある場合は残り個数まで。`optional: true` / `decision_owner: "owner"` と併用。エンジン側は `RoundSpaceTargets::ChooseOffsets { offsets, min: 0, max }` に対応） | `A089` 厩設計士（+3/+6/+9 の部分集合選択。現行 `A089.json` は `offsets` / `relative_to` / `max_round: 14` / `overflow: "ignore"` と併用し、`ignore` と `discard` の表記統一は `docs/vocab-design/future-round-deliveries.md` の U1 に残す） |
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
| `card_as_field` (`operation: other`、`count_as_field` の上位互換) | `counts_as_fields`（得点・畑数カウント上の枚数、既定1）, `plants_as_fields`（播種時の畑数換算、既定1、石の庭は3）, `allowed_crops`（`["grain","vegetable"]` / `["vegetable"]` / `["wood"]` / `["stone"]`）, `sow_harvest_like`（`"grain"` / `"vegetable"`）, `is_farmyard_tile: false` | `C070` レタス畑（野菜専用）、`D025` 魔女の踊り場（畑＋職業＋無効果大進歩かまど）、`D075` 樹木畑（木を小麦同様に播種・畑1扱い/播種2扱い）、`E068` サクランボ果樹園（木を小麦同様に播種）、`E069` スイカ畑（野菜専用）、`E070` 輪作畑（通常畑）、`E072` アーティチョーク畑（通常畑）、`E080` 石の庭（石を野菜同様に播種・畑1扱い/播種3扱い） |
| `on_card_field_harvest` / `on_card_field_last_good_removed` (`trigger`) | 当該カード畑から品物を収穫したとき（`on_card_field_harvest`）、または収穫に限らず最後の品物を取り除いたとき（`on_card_field_last_good_removed`） | `C070` レタス畑（収穫野菜→4食料）、`E068` サクランボ果樹園（最後の木収穫→野菜1）、`E069` スイカ畑（最後の野菜収穫→畑1耕作）、`E070` 輪作畑（最後の小麦/野菜除去→自動再種まき）、`E072` アーティチョーク畑（1品以上収穫→食料1） |

- **この語彙のみで確定可能になるカード（単独3件）**: `C070` レタス畑 / `D075` 樹木畑 / `E080` 石の庭。複合関与を含む全8件は [`docs/needs-resolution-vocabulary-gap-summary.md`](needs-resolution-vocabulary-gap-summary.md) を参照。

## 2026-12-05追補：ラウンド境界トリガーの語彙補完（PR #600 レビュー起点）

`data/bga-card-specs/*.json` が既に使っているのに、上の「発動イベント（`effects[].trigger`）」表へ未掲載だった語を追記する。意味は各 spec の `review.notes` / `effects[].notes` の要約であり、**新しいルール解釈の決定ではない**。エンジン側の実装完了を意味しない点も従来どおり。

| trigger | 意味 | 発動主体 |
|---|---|---|
| `setup_phase_end` | ラウンド準備フェイズの終わり。累積スペースの補充が済み、労働フェイズが開く直前の時点。`B110` 路面舗装工で使用。 | 所有者 |
| `reed_bed_cumulative_space_receives_reed` | 累積スペース「葦原」が空の状態から葦を受け取ったとき（準備フェイズの1個補充がこれにあたる）。`B116` 岸辺の林業者で使用。 | 所有者 |

- 既存表にある関連語: `round_start`（C103/E102）、`work_phase_start`（A076）、`harvest_start`（B070）、`stone_accumulation_space_revealed`（A096、2026-11-09追補）。
- **未解決（一次出典で確定できず）**: `B070` 新規購入は spec の `trigger` が `harvest_start`（＝各収穫の開始時、畑フェイズ前）だが、同じ spec の `notes` と実装（PR #600）は「収穫のある各ラウンドの前／ラウンド開始時」として扱っている。参照時点が収穫の開始時とラウンド開始時で異なり、購入した穀物をそのラウンドの労働フェイズで種まきできるかが変わる。一次出典で参照時点を確定できるまで、`harvest_start` の意味を「ラウンド開始前」へ広げない（PR #600 レビューの P1、および Issue #712 を参照）。
- `B089` 馬手の「石の家でのラウンド開始・木材1で厩1」は spec の `effects[]` に独立効果として構造化されておらず、`on_play` 効果の `operation: other` 説明文にのみ書かれている。データ契約としては未確定のため、この表への追加もしない（PR #600 レビューの P2、および Issue #712 を参照）。

## 2026-12-08追補：C帯職業12枚（C109/C124/C125/C126/C127/C129/C137/C153/C154/C158/C160/C163）の仕様確定に伴う追加語彙

本節は仕様JSONで使用する語彙を正本表へ追記したものであり、**Rustエンジンでの実装完了を意味しない**。

### 新しいtrigger

| trigger | 意味・参照時点 |
|---|---|
| `harvest_feeding` | 各収穫の給餌フェイズ。C059 / C109 などで使用。 |
| `harvest_breeding` | 各収穫の繁殖フェイズ。C124 などで使用。 |

### 新しいpredicate

| predicate | パラメータ・評価 |
|---|---|
| `harvest_number` | `n`：何回目の収穫か（1〜6）。C124 で使用。 |
| `improvement_is_baking` | —：対象の大進歩・小進歩が「パンを焼く（Bake Bread）」シンボルを持つパン焼き設備である（大進歩：かまど2/3、調理場4/5、レンガ窯、石窯；小進歩：Bake Bread シンボルを持つ小進歩すべて）。C137 で使用。 |
| `accumulation_matches_sibling_same_good_count` | `non_empty, match_mode, compare_actual_placed_goods`：使用前時点（`snapshot=before_event`）で実際に置かれている品物の種類と数が一致する別の累積スペースが1つ以上存在する（同数1組で成立、3スペース同数も可）。C154 で使用。 |
| `total_goods_on_accumulation_spaces_at_least` | `good, n`：ボード上の全累積スペースにある指定品物の合計数が `n` 以上（`snapshot=before_event`）。C158 で使用。 |
| `worker_space_is_current_round_space` | —：使用対象スペースが現ラウンドで最も新しく公開されたラウンドスペース（アクションスペースカード）である。C160 で使用。 |
| `accumulation_taken_goods_at_least` | `n`：累積スペースから取得した品物（資源・家畜・食料）の総数が `n` 以上（`snapshot=before_event`）。C163 で使用。 |

### 新しい `operation:other` のkind

| kind | params・意味 |
|---|---|
| `place_worker_on_accumulation_space` | `resource_types, requires_supply_zero, uses_own_person, before_start_player`：労働フェイズ開始前に、ストックにない建築資材の累積スペースへ自分の通常人物1人を配置する。C125 で使用。 |
| `gain_good_by_taken_count_tier` | `tiers`（`{min, max, good, amount}` 配列）：累積スペースから取得した品物数に対応する単一帯の品物を一般供給から得る。C163 で使用。 |

## 2026-12-09追補：C125 夜間労働者の Rust 実装への写像

C125 夜間労働者 (Nightworker) の「各作業フェイズ開始時」の任意配置効果は、上記 `place_worker_on_accumulation_space`（2026-12-08追補で確定）として Rust エンジンに実装された。印刷解釈は仕様 JSON `data/bga-card-specs/C125.json` の確定どおり：建築資材は木材・粘土・葦・石材の4種、「在庫にない」は所有者のパーソナルサプライ内の当該資材個数が 0 であること、タイミングは各作業フェイズ開始時にそのフェイズの通常配置より前で、配置後は開始プレイヤーから通常の手番が続行され、追加配置した人物は通常の労働者数（work quota）を消費する。

### Rust 実装への写像（`src/cards/types.rs` / `src/pending.rs` / `src/engine.rs` / `src/model.rs`）
| 語彙 | Rust |
|---|---|
| 継続効果 | `PassiveRule::BeforeWorkPhaseWorkerPlacement`（プレイ済みカード走査で参照、プレイ時にはプレイヤーへ何も格納しない） |
| 提示 | 作業フェイズ開始時（`Game::finish_round_opening`、`Game::start_round` の末尾）で `PendingKind::BeforeWorkPhaseWorkerPlacement { source_card, options }` を作成（`Continuation::None`）。`options` は在庫 0 の建築資材（`card_effect_special_ops::is_building_material`）の累積スペースのうち未使用・公開済みのもの |
| 解決 | `PendingResolution::BeforeWorkPhaseWorkerPlacement { space: Option<Space> }`。`None` は辞退で状態無変化。`Some(space)` はそのスペースの累積全体を取得し通常の労働者数を消費して配置する（`active_player` は開始プレイヤーのまま） |
| ヘッドレス規定 | `default_resolution` は辞退を返す（B016 の任意効果と同じ規約）。ワンショット実行経路と AI の自動解決は辞退し、配置する場合は `Game::resolve_pending_and_resume` で明示的に解決する |

適用カード: `C125` 夜間労働者 (Nightworker, 職業, コスト0, 0点)。

## 2026-12-11追補：カード付属ゾーン（保管・畑化・アクションスペース）の語彙（V07/V13/V14 系）

本節は `B055` / `C070` / `D075` / `E070` / `E072` / `E080` / `E110` / `E161` の仕様確定と同時に
追加した語彙である。**本節の追記はデータ契約の定義であり、Rust エンジンでの実装完了を意味しない**
（各カードの `review.implementation_status` は全件 `not_started` のまま、`src/` は本追補では変更しない）。
`D116` は蓄積スペースの身分が未決のため `needs_resolution` を維持し、`effects[0]`（`grant_personal_accumulation_space`）は暫定記載にとどめ、確定した破棄規則（`effects[1]`）と区別している。

### 追加 `trigger`

| trigger | 意味・参照時点 | 使用カード |
|---|---|---|
| `harvest_feeding` | 各収穫の食料供給（給餌）フェイズ。`snapshot` は `live_state`（支払い前の手元を参照）。既存17枚と同じ綴り（`harvest_feeding_phase` は使わない） | `E110` |
| `when_last_crop_removed_from_card` | 当該カード上の最後の小麦または最後の野菜が**取り除かれた**とき（収穫に限らない）。収穫時は `harvest_field_phase` と併用し、`snapshot=after_event` | `E070` |

### 追加 `operation: other` の `kind`

| kind | params | 意味・契約 | 使用カード |
|---|---|---|---|
| `place_food_on_card` | `good`, `amount` | 一般供給からカード上へ食料を置く（既存 `B048` と同綴り）。上限3枚の管理はカード側契約 | `B055` |
| `restock_food_on_card` | `good`, `refill_to` | カード上の食料を `refill_to` まで**補充**する。超過補充はしない（満杯時に増えない）。上限到達後の再補充は無変化 | `B055` |
| `place_wood_on_card` | `good`, `amount`, `source`, `irretrievable` | 指定 `source`（`owner_supply`）からカード上へ置く。`irretrievable: true` は取り出し禁止を表す。供給が無い場合は配置自体が不成立（拒否） | `E110` |
| `card_as_field` | `counts_as_fields`, `plants_as_fields`, `allowed_crops`, `sow_harvest_like`, `is_farmyard_tile` | カード自体を畑として登録する。`counts_as_fields` は得点・畑数、`plants_as_fields` は播種・収穫時の畑数換算、`allowed_crops` は植えられる作物、`sow_harvest_like` は播種・収穫レートの参照先（`grain` / `vegetable` / `normal`）、`is_farmyard_tile: false` は耕作隣接判定に含めないことを表す。既存 `count_as_field` の上位互換 | `C070` `D075` `E070` `E072` `E080` |
| `resow_opposite_crop_on_card` | `removed_goods`, `resow`, `source` | `removed_goods` のいずれかがカードから尽きたとき、`resow: opposite_of_removed_good` の作物を `source` から即座に1つ播く。任意効果（`optional: true`, `decision_owner: owner`） | `E070` |
| `grant_virtual_action_space` | `space_id`, `access`, `fee_to_owner`（任意）, `payload`, `rounds`（任意）, `activation`（任意） | カード自体をアクションスペースにする統合 kind。`docs/vocab-design/virtual-action-spaces.md` §7.1 の設計案を正本とし、暫定 kind `grant_private_action_space` / `grant_public_action_space` は新規仕様で使わない。`space_id` は英小文字 snake_case の安定 ID | `E161` |
| `grant_personal_accumulation_space` | `space_id`, `visibility`, `good`, `amount_per_round` | 所有者専用の累積置き場を登録する（労働配置を伴わない置き場）。身分が未決のカードは `needs_resolution` を維持し、本 kind を確定符号化に使わない | （`D116` は `needs_resolution` の暫定記載・未確定） |

### 追加 `predicate`

| predicate | params | 意味 | 使用カード |
|---|---|---|---|
| `harvested_this_card_at_least` | `n` | 当該収穫の畑フェイズで、このカード（カード畑）から `n` 個以上の品物を収穫した。収穫量が閾値を超えても効果量は増えない | `C070` `E072` |

### 運用上の注意

- 「カード畑」は農場グリッドのタイルではないため、`is_farmyard_tile: false` のカードは新規畑の耕作隣接判定に使わない（`Player::fields()` 相当の枚数・播種・収穫には算入する）。
- `card_as_field` の `allowed_crops` は BGA Wiki の記述のみを写す。原典が作物を限定しない場合は `["any"]` とし、推測で絞らない。
- `B055` の補充は「+3」ではなく「3 まで補充」である。満杯時の再補充が無変化であることをテスト契約に固定する。

## 2026-12-11追補：B5 V05/V10（いつでも・フリーアクション窓 / 手番フロー）の仕様語彙

PR #681（B5 V05/V10 基盤 + 対象9枚）の差分から **Rust 実装を除いた仕様語彙部分だけ** を現行 `main` に移植した際に確定した語彙である。**本節の存在はRustエンジンでの効果適用完了を意味しない。** エンジン側の実装（`src/turn_flow.rs` ほか）は PR #681 では未統合であり、Issue #714 で管理する。

### `effects[].trigger` の語彙整理

| trigger | 意味 | 使用カード |
|---|---|---|
| `anytime` | 所有者が任意の時点で使える恒久能力（V10 のいつでも・フリーアクション）。Issue #423 の統一方針に従い `anytime` に統一する（旧表記 `any_time` は使わない）。 | `C018`, `C057`, `C069`, `C094`（`A071` は `effects: null` のため未使用） |
| `your_turn_in_work_phase` | 所有者自身の労働フェイズ中の手番（他プレイヤーの手番ではない）。既存語彙。 | `B024` |
| `replace_action` | アクション置換（V05 `ReplaceAction`）。元のアクションを得るたび、代わりに別アクションを取れる権限。`params.original` / `params.replacement` を使う既存の `substitute_action` と同系だが、**ターン的境界ではなく「アクションを得るたび」**を表す。 | `C140` |

### `operation: other` の `kind` 新語

| kind | params・意味 | 使用カード |
|---|---|---|
| `place_multiple_persons` | `count`, `timing`, `next_turn_skipped`, `constraint`, `market_spaces`, `requires_remaining_workers`, `requires_livestock_market_available`。所有者の手番で複数人を連続配置する。`timing: "two_person_turns_in_a_row"` は「2人で1アクション」ではなく「所有者の2手番連続」を表し、カードのプレイ自体の手番を加えて**3人連続配置にしてはならない**。 | `B024` |
| `skip_next_harvest` | `scope`, `skips_field_phase`, `skips_feeding_phase`, `skips_breeding_phase`, `feeding_not_required`, `consumed_after_one_harvest`。所有者だけ次の収穫を丸ごと飛ばす。 | `C108` |
| `move_crop_between_fields` | `min_source_crops`, `amount`, `exclude_vegetable_only_fields`, `counts_as_sow`, `counts_as_harvest`。畑から畑へ農作物を移す。 | `A071` の候補（`effects: null` のため未使用） |
| `field_internal_exchange` | `give_good`, `give_amount`, `receive_good`, `receive_amount`, `same_field`, `requires_exactly_three_grain`。同一畑内での置換。 | `C069` |
| `grant_anytime_build_stables_without_person` | `stable_cost`, `max_stables_per_use`, `placement_scope`。人物を置かずに厩を建てる恒久権限。 | `C094` |

### 共通パラメータ（`steps[].params`）

| 語 | 意味 |
|---|---|
| `window: "anytime"` | その効果が「いつでも」窓に属することを明示する。エンジン側で窓判定に使う想定で、未実装の間は仕様データの注記にとどまる。 |
| `frequency: "unlimited"` | 同一窓内で回数制限なく使える。 |
| `take_top_of_stack: true` | 畑の最上段の品物だけを対象にする。 |

### 仕様データのステータス方針

- 対象9枚は `review.status: "needs_resolution"`（現状すべて未解決のエンジン・タイミング項目を残しているため fail-closed 維持）とし、**`implementation_status` はすべて `not_started`** とする。`main` にRust実装が存在しないため `tested` / `implemented` へは昇格させない。
- `A071` は既存の回帰テスト（`tests/test_bga_card_batch1_review.py`）が「いつでも自由アクション契約が未確定」であることを固定しているため、本追補でも `effects: null` / `needs_resolution` のまま fail-closed を維持する。仕様本文（コスト・本文・参照URL）は台帳と一致していることを確認済みである。
- `unresolved_fields` には、エンジン未統合・ハーベスト中のいつでも窓・状態ハッシュ保護など、PR #681 レビュー（Issue #714）の未解決点を明示的に残す。

## 2026-12-08追補：E144・E146の追加語彙

本節は E144（セールスマン）・E146（転売人）の仕様JSONで使用する語彙を定義する。**本節の存在はRustエンジンでの効果実装完了を意味しない**。

### 新しいtrigger
| trigger | 意味・参照時点 |
|---|---|
| `after_card_played_or_built` | 職業・小進歩・大進歩のいずれかのカードがプレイまたは建設された直後。`any_player` と併用可。E144 で使用。 |

### 新しいpredicate
| predicate | パラメータ・評価 |
|---|---|
| `card_converts_building_resource_to_food` | —：プレイ／建設されたカードが建築資材（木・レンガ・葦・石）を食料に変換する効果を持つ（BGA実装の27枚一覧に準拠）。E144 で使用。 |

### 新しい `operation:other` のkind
| kind | params・意味 |
|---|---|
| `gain_corresponding_building_resource` | `amount`, `choice_when_multiple`：トリガー元カードが変換対象とする建築資材を `amount` 個得る。`choice_when_multiple: true` の場合、複数資材対応カードでは所有者が対象資材からちょうど1種を選択する。E144 で使用。 |
| `gain_improvement_printed_cost` | `source`, `includes_food_cost`, `cooking_hearth_upgrade_grants_clay_cost`：直前にプレイ／建設した進歩の印刷コストを一般ストックから得る（調理場のかまど返却アップグレード時はレンガ4/5、食料コストも対象）。E146 で使用。 |

## 追補：E140 荷馬車の運転手（プレイ翌ラウンド限定・採取量比例の食料）

本節はカード仕様JSON `data/bga-card-specs/E140.json` と Rust 実装の対応を記録する。

### 新しい `CardEffect` バリアント
| バリアント | フィールド | 意味 |
|---|---|---|
| `AfterWorkerGainPerBuildingResourceTaken` | `amount_per_resource: u32` | 所有者が建築資材の累積スペースを使ったとき、その使用で実際に取った建築資材1個につき `amount_per_resource` 食料を得る。発動は「プレイしたラウンドの翌ラウンド」に限る。 |

### 語彙
- 発動条件（trigger）: `after_worker_space`（`EventKind::WorkerPlaced`、`dispatch_after_worker` から発火）。
- 条件判定（predicate）: 仕様JSONでは `next_round_after_play`（プレイ翌ラウンド限定）と `worker_space_used`（`params.space: "any_building_resource_accumulation_space"`、建築資材の累積スペース限定）を使う。
- 原子操作（operation）: `gain_resource`（食料）。獲得量は `custom` の `count` / `building_resources_taken_from_space`（その使用で取った建築資材の個数）で表す。
- 建築資材の累積スペース: `src/cards/mod.rs` の `building_resource_accumulation_spaces()` が唯一の定義で、森林（`Forest`、木3）・雑木林（`Copse`、木1）・木立（`Grove`、木2）・粘土坑（`ClayPit`、粘土1）・窪地（`Hollow`、粘土1。4人時は2）・葦原（`ReedBank`、葦1）・西部採石場（`WesternQuarry`、石1）・東部採石場（`EasternQuarry`、石1）の8スペース。資源市場（`ResourceMarket`）は建築資材を出すが、固定取引であり累積スペースではないため含めない。

### 状態の持ち方（プレイ翌ラウンドの判定）
- プレイしたラウンドは既存の `Player::played_card_rounds: BTreeMap<String, u8>`（Issue #345/D099 導入のプレイラウンド台帳、カードID → プレイしたラウンド番号）に書き込む。追加フィールドはなく、`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]` と `PlayerHashMaterialV5` から除外という既存契約をそのまま満たす。そのため E140 を使わないゲームのセーブJSONと `state_hash` は従来と1バイトも変わらない。
- 書き込みは2経路。① ゾーン移動と同一処理で行う `card_zones::play_from_hand_in_round`（エンジンのプレイ経路：手札からのプレイと、カード効果で職業を出す付与アクション経路）、② 正準プレイAPIの `apply_on_play_effects_at_round` の E140 アーム。どちらも `record_card_play_round` を使うので同一ラウンドなら冪等。どちらも E140 の効果を持つカードだけを記録するため、他のカードのプレイは台帳に現れず、完全一致する `PublicState` 比較（`tests/e029_heirloom.rs` など）は従来どおり成立する。
- 採取量は `PhaseTriggerData::previous_player`（アクション前の所有者スナップショット）との差で測る。B015 工作台と同じ計測方法で、`PublicState::accumulations` は使わない（エンジンはこの時点で既に累積を取り除いている）。木材・粘土・葦・石材の4種類だけを数える。
- プレイしたラウンドの記録が無い場合は発動しない（初期化前の状態で推測しない）。

## 2026-12-11追補：カード畑のデータ語彙（Phase 3 非Rust契約）

本節は仕様データとJSONスキーマの契約であり、**Rustエンジンでの実装完了を意味しない**。`card_as_field` と `harvested_this_card_at_least` は既存の「2026-12-11追補：カード付属ゾーン（保管・畑化・アクションスペース）の語彙（V07/V13/V14 系）」節を正本とし、本節は特殊畑クラスタ（B072 / E068 / E069 / D025 とスキーマの複合ロール語彙）で使う語彙を補う。対象カードの `review.implementation_status` は `not_started` のままとする。

### カード畑の軸を分離する
- カード畑は `FarmGrid` の `Tile::Field` ではなく、カードに結び付いた別の畑として表現する。`counts_as_fields`（通常の畑数/得点に寄与する枚数）と `plants_as_fields`（播種時に何畑相当として扱うか）は別の値であり、片方からもう片方を推定しない。
- `sowable` はそのカードで播ける品目、`sown_like` / `harvested_like`（`card_as_field` では `sow_harvest_like`）は原文上の播種・収穫ルール類似を記録する。類似ルールだけから、収穫品の `Good` 型、得点カテゴリ、既存カードの閾値判定を推定しない。
- `card_fields` の値を既存の全畑ルールへ自動的に合算する契約はまだない。隣接・耕作合法性、`FieldCountThresholds`、`HasWheatField`、収穫スナップショット、Web表示などは各呼び出し元の明示的な対応が必要であり、本差分ではRust側を変更しない。

### 追加した操作・判定語彙
| operation / predicate | params・意味 | 使用カード |
|---|---|---|
| `modify_capacity` / `kind=add_field_like` | `name`, `sowable`, `counts_as_fields`, `sown_like`, `harvested_like`, `harvest_yield`。カード畑のソース上の属性を別々に保持する。Rustランタイムの実装完了を意味しない。 | `E068` `E069` |
| `other` / `kind=b072_pasture_sowing` | `eligible_pasture_space_counts`, `also_counts_as_field`, `animal_capacity_reduction_per_space`。B072の牧場サイズ・畑扱い・減容量を構造化する。ボーナス容量/既存家畜との相互作用とRust写像は未決。 | `B072` |
| `add_occupation`（step operation、スキーマ契約） | `name`。複合カードが職業の役割も持つことをデータ化する。 | `D025`（`effects: null` のため未使用） |
| `add_major_improvement`（step operation、スキーマ契約） | `improvement`, `has_effect`。市場の大進歩を消費するかどうかを含む仮想役割の記述。D025 の `Fireplace2` は「効果なし」と記録するが、調理・改築・カウント規則は未決。 | `D025`（`effects: null` のため未使用） |
| `sow_on_card_field`（step operation、スキーマ契約） | `card_field_name`, `crop`。所有者が選択した場合に指定カード畑へ作物を直接播く。現行 `E070` は `when_last_crop_removed_from_card` + `resow_opposite_crop_on_card` で表現するため未使用。 | 未使用（スキーマ許可） |
| `field_is` | `name`。カード畑を指定する判定。 | `E068` `E069` |
| `harvested_last_grain` / `harvested_last_vegetable` / `harvested_last_wood` | 当該カード畑から対応品目の最後の1個を収穫したイベント。 | `E069`（vegetable）、`E068`（wood）、grain は語彙のみ |
| `harvested_any` | 当該カード畑からその収穫の畑フェイズ中に1個以上収穫した判定。現行 `E072` は `harvested_this_card_at_least` を使用。 | 未使用（既存節の `harvested_this_card_at_least` を参照） |

### カード別の未決事項（推測で確定しない）
- **B072**: 1または2農場スペースの牧場へ播種し、畑としても扱い、サイズに応じて家畜収容数を減らす仕様までは記録する。牧場ボーナス容量との順序・適用範囲、および播種後に既存家畜が容量超過となる場合の扱いは未決で、コードへの写像は本差分に含めない。
- **D025**: 仮想畑・職業・効果なし大進歩かまど（調理場等への返却交換可）の3役同時提供と、単一条件判定で1役のみを計上する制約は複合ロール基盤が未定義のため `effects: null` のまま。
- **E068 / E069**: カード畑のイベント配送と、`sown_like` / `harvested_like`（木を小麦同様、等）を既存の収穫・得点規則へどう伝播させるかは未実装。

## 2026-12-21追補：収穫後任意購入トリガー（B082 代表カード）

本節は収穫後の任意購入という共通語彙の記録である。代表カードは `B082` 資産価値（Asset Value）。

### 語彙
- 名称: `after_harvest_optional_purchase`（収穫後任意購入トリガー）。`after_harvest` トリガーに任意の1回限りの資源交換提示を添える形で表し、新しい `trigger` 値は増やさない。
- 意味: 各収穫の解決後に所有者に任意購入の選択を1回だけ提示する。**購入しない選択は何も起きない**（異常終了させず `Ok(None)` で正常完了）。購入は原子的で、払えない場合は支払いも獲得もしない。同一収穫で2回目の提示はエラー（静かに2回購入させない）。
- 購入オプション（代表カード B082）: 木1=食料1、レンガ1=食料1、葦1=食料2、石1=食料2。1収穫につき1回だけ1種を購入可能（max_total: 1）。

### 実装（main 済みの確認記録）
- 語彙定義: `src/harvest_and_trigger_ops.rs` の `PostHarvestPurchaseTrigger`（収穫ごとに新鮮なトリガー、1回の提示のみ）/ `PostHarvestPurchaseChoice`（`Buy(AssetValuePurchase)` / `Decline`）/ `AssetValuePurchase`（Wood/Clay/Reed/Stone、印刷コスト・獲得先の対応）。`main` 統合済み（PR #2296、commit `8ac329a05`）。
- 既存統合テスト: `tests/harvest_and_trigger_ops.rs` の `b082_asset_value_purchases_single_building_resource_after_harvest`（B082 の4購入択と食料不足時のエラーを検証。既存の確認記録とし、本追補では tests/ は変更しない）。
- 本追補で追加: `src/harvest_and_trigger_ops.rs` 内の契約JSON駆動統合テスト（`b082_contract_integration_tests`、`data/bga-card-tests/B082.json` の5ケースを `PostHarvestPurchaseTrigger` 経由で適用し、`_delta` 期待値とトリガー提示済み性を検証）と、decline→次の収穫で再提示するテスト。
- 触る範囲の明記: `B082` のカード定義・収穫処理そのものは変更しない（本語彙の限定範囲）。
- カード定義の着地（Issue #2595、2026-12-21）: `src/cards/band_b.rs` に `CardDefinition`（小進歩・コストなし・0点）を登録し、新規 `CardEffect::AfterHarvestOptionalPurchase`（enum 末尾追記）を収穫テール dispatch（`EventKind::AfterHarvestComplete`、C113 冬場の管理人と同一サイト）で解決。印刷の4択表は本語彙の `AssetValuePurchase` が単一の正。収穫テールは決定チャネルを持たないため、エンジンは C103 青果商 / E102 獲得者（B009 むち系）と同じ固定ポリシーで印刷順に最初に払える1択を買い、食料0は辞退として扱う。対話的な所有者決定は本語彙 `PostHarvestPurchaseTrigger` に残る。統合テスト: `src/card_events/b082_asset_value_scenario_tests.rs`（`tests/` は保護パスのため scenario スイートとして配置）。詳細は `docs/b082-asset-value-mechanism-2026-12-21.md`。

### 著名OSS公式資料の確認と採否
- 確認先: open-agricola（Apache-2.0、`https://github.com/titanxxh/open-agricola`）と Lehi-Innovation boardgame-rules の Agricola ページ（`https://lehi-innovation.github.io/boardgame-rules/rules/agricola/`）。
- 2026-12-19 にソース内コメントで確認（2026-12-21 再確認予定であることは Issue #2591 の確認範囲）。
- 取り入れる点: 1回だけ提示、購入しない選択は正常完了（`Ok(None)`）、収穫ごとに新しいトリガーを用意する。
- 取り入れない点: 購入不可時の最適解探索や支払い不足時の部分処理は本語彙の責任外（購入不能は `apply_asset_value_purchase` がエラーとして返す）とし、収穫処理そのものとは独立に提示・解決させる。

## 2026-12-09追補：`E148 怠け者 (Lazybones)` — アクションスペースへの未建設厩予約と他プレイヤー使用時無料建設

### 追加したデータ型・状態・バリアント
| 型 / フィールド / バリアント | 定義箇所 | 役割 |
|---|---|---|
| `Player::e148_reserved_spaces: BTreeSet<Space>` | `src/model.rs` | 所有者が手元の未建設厩を置いているアクションスペース集合。`Player::stables_committed()`（築造済み厩＋ラウンドスペース予約厩＋本集合）に含まれるため、予約中の厩は他の全厩建設経路から隔離され、`occupied_stables()` は農場上の厩だけを数える。`PlayerHashMaterialV5` 外・`skip_serializing_if = "BTreeSet::is_empty"` により既存 v5 セーブと `state_hash` 互換を維持。 |
| `CardEffect::LazybonesReserveStables { spaces }` | `src/cards/mod.rs` | プレイ時の対象アクションスペース部分集合予約と、他プレイヤー使用時の無料厩建設を表す効果。汎用フェーズスキャンでは発火せず（条件スキャン `false`・ハンドラは `Resolved` 無効化）、エンジンの専用ポストワークスキャンが所有する。 |
| `PendingKind::ReserveStablesOnActionSpaces` / `PendingResolution::ReserveStablesOnActionSpaces` | `src/pending.rs` | プレイ直後（`ChainStep::AfterCardPlay`、エンジン `apply_post_work_card_effects` の新規プレイカードスキャン）に `0..=available_stables` 個の重複なし対象スペースを選択させる決定（未建設厩が `0` の場合は一時停止せず即完了）。 |
| `PendingKind::PlaceTriggeredReservedStable` / `PendingResolution::PlaceTriggeredReservedStable` | `src/pending.rs` | 他プレイヤーが予約中スペースを使用した際（使用者の `AfterWorker` チェーン完了後、`dispatch_e148_reserved_stable_trigger`）、そのスペースの予約を即座に単発消費した上で、合法な建設マス（空きマスまたは厩なし牧場）が1つ以上あるときに所有者に木材0での配置先を必須選択させる決定。合法マスが0個の場合は一時停止もエラーも起こさず、消費された厩を手元の未建設サプライへ戻す（BGA ruling #136140 準拠）。 |
| `verified_band_e_high_count_cards(players)` | `src/cards/band_e.rs` | 4人以上専用（`MinimumPlayers(4)`）の E デッキカードを人数別ビルダーで登録し、2〜3人プールの投影や既存プリセットハッシュに干渉させない。 |

### B021: one stock receipt

For B021, `acquired_good { good, n }` matches the positive amount and kind on one `after_good_gain` event, not total personal stock. Several grains in one acquisition count once. A payment, field/card placement, or forecast is not an acquisition. `card_food_just_emptied { from: 1, to: 0 }` denotes the transition caused by this acquisition; an already empty card cannot grant another worker.

## D080 の印刷コスト判定（#2596）

main の 4a5b1b231 で、所有者の進歩取得後に `AfterImprovementGainIfPrintedCost` を処理する配線と
`tests/d080_brick_hammer.rs`（大小進歩、選択払い、相手の取得、使用コスト）を確認した。
共通述語と発動処理は小進歩の `printed_minor_improvement_cost` を共有する。
A064 の固定木材と選択レンガを使い、閾値判定と D080 の石材付与を `src/predicate_expr.rs` で検証する。

[Rust 標準ライブラリの Iterator](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.max)
の最大値集約を資源ごとに採用した。選択肢のどれかが下限に達するかを判定できるためである。
排他的な選択肢を横断して sum を取ると実在しないコストになるため、合算は各選択肢の中に限る。

## 2026-12-27追補：C156 装蹄師 — 累積スペースへの家畜追加と「そのスペースに立つ家畜」カウント源

### 新しい `operation: other` の kind
- `add_animal_to_accumulation`: `space`（累積スペース。C156 は `cattle_market`）、`animal`、`add_amount`。共通ストックから指定した累積スペースへ家畜を加える。仕様JSON の `effects` には on_play の step として記入し（`kind: add_animal_to_accumulation`、`space: cattle_market`、`animal: cattle`、`add_amount: 1`）、Rust 実装は `CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal`（`src/card_events/on_play.rs` の `handle_on_play_add_animal_to_space_and_gain_per_space_animal`）で同じ操作を実行する。

### 新しいカウント源（`count` / `per` の `source`）
- `animals_on_accumulation_space`: 指定した累積スペースに立っている家畜の数（`space` と家畜種で限定）。C156 は `cattle_market` に立つ牛を数え、プレイ直前に追加した1頭も既存の牛も同じように数える。

### 実装と受け入れ
- C156 の定義は `src/cards/per_card/c156.rs`、実行テストは同ファイルの `c156_adds_one_cattle_and_grants_one_grain_and_one_food_on_empty_market` と `c156_counts_pre_existing_and_newly_added_cattle_for_both_grain_and_food`。
- 一次出典: `data/bga-card-specs/C156.json` の `bga.references`（非公式 Compendium v4.1 の照合）と台帳 `card_text`。公式裁定ではなく二次資料の照合であることは spec の `review.checked_by` に記録済み。


## 2026-12-27追補：C131 個人教師 — 授業スペース占有の述語と1食料の職業プレイ

### 追加した predicate
- `action_space_occupied`（`space: "lessons_any"`）: ラウンド中に誰かが「授業」スペース（基本の `Lessons` と3人以上で加わる `ExtraLessons`）を使ったかを判定する。C131 は「いずれかの授業スペースが使われているとき」に発動する。

### 追加した `operation: other` の kind
- `play_occupation_from_hand`（`count: 1`, `occupation_food_cost: 1`, `trigger_played_occ_on_current_space: true`）: 手札から職業1を、印刷コストに追加して食料1を払って出す。プレイした職業自身が「小麦の種」にトリガーを持つ場合は同じ行動で発動する。

### 実装と受け入れ
- 実装: `CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied { card_id, space, food_cost }` を C131 の定義に追加（`src/cards/per_card/c131.rs`）。`card_events::resolve::on_play::handle_after_worker_space_play_occupation_if_lessons_occupied` が「ラウンド共有の使用済みスペースに授業スペースがあるとき」だけ任意の食料1払いの職業プレイを提示し、ただし #4018 の実装は `cards::play` を呼ぶだけで、プレイした職業自身の小麦の種トリガーを同じ行動で再発動しない（#4018 のレビューで P2 指摘済み・未実装）。`trigger_played_occ_on_current_space: true` はその未実装の効果を仕様側で表したもの。
- 出典: `data/bga-card-specs/C131.json` の `bga.references`（非公式 Compendium v4.1、BGA wiki ?p=2958、BGA フォーラム p=119236、BGA bug #136771）。一次出典（公式裁定）は確認されておらず、取得順の細部（BGA bug #136771）は二次資料の記載に従う。


## 2026-12-27追補：C165 獲物捕り — 残り収穫数だけ食料を払って牛1と猪1を得る任意でない on_play 効果

### 追加した `operation: other` の kind
- `pay_food_per_remaining_harvest_and_gain_animals`（`food_per_remaining_harvest`、`count_source: "remaining_harvests"`、`animals`）: 印刷された通常の職業コストに追加して、残り収穫数（収穫ラウンド R4/7/9/11/13/14 のうち現在ラウンド以降の数）だけ食料を必ず支払い、指定の家畜をすぐに得る。C168 の置換食料とは別に、C165 は追加支払い。仕様JSON では支払いを `spend_resource`、家畜取得を `gain_resource` の step に分けて表す。

### 実装と受け入れ
- 実装: `CardEffect::OnPlayImmediateAction`（`ImmediateOnPlayKind::C165GameCatcher`）を `src/cards/per_card/c165.rs` に定義。支払いと家畜取得は `on_play_immediate_batch_ops::apply_c165_game_catcher`、プレイ可否のゲートは `cards/play_cost.rs` の `projected_card_supply` が `remaining_harvests` 食料を確認する（食料不足なら `cannot pay C165 remaining-harvest food`）。
- 残る未解決: 強制プレイ経路（A003 ペーパーナイフ等の `handle_moonshine` 自動プレイ）で食料が足りない場合、エンジンはカードを場に出さず隣へ渡す（`moonshine_play_affordable` が偽）。非公式 Compendium v4.1 は「出せず、ゲームから取り除く」としており、除去ゾーンの扱いが未実装なので `unresolved_fields` に残す。通常のプレイ経路（職業アクション）では食料不足のとき提示されない。



## 2026-12-27追補：D103 運河の船頭 — 漁・葦原の使用後に食料1でカード上へ人物配置

### 語彙の確定と実装
- `worker_space_used` の `spaces: ["fishing", "reed_bank"]` は正規スペースIDとして登録済み（2026-12-12 追補の正規スペースID表）。
- 実装: `CardEffect::AfterWorkerSpacePlacePersonOnCardForResources { card_id, spaces, food_cost: 1 }` を `src/cards/per_card/d103.rs` に定義し、`card_events::worker` の after-worker ハンドラが任意提示、解決は `model::pending_resume` の `Game::apply_d103_place_person_on_card` が食料1を払って人物を1人置き、石材3か小麦1＋野菜1を得る。
- 人物は手元の未配置人物から出し、作業割当に数え、帰宅フェイズで手元へ戻す実装（`worker_relocation::place_worker_on_card`）。
- ルール未確定: 印刷文からはカード上人物の供給源・上限・持続性が確定できない（`docs/vocab-design/card-storage-and-stacks.md` U8）。この点は spec の `unresolved_fields` に残し、`review.status` は `needs_resolution` のまま、`implementation_status` は `tested`。


## 2026-12-27追補：D113 食料商人 — 選択プラン経由の小麦収穫ごと野菜購入と最終粒の2食料

### 実装ゲートの解消
- 2026-12-12 の `multi_rate_exchange` 追補で「実装ゲート未通過のため `needs_resolution` 維持」とした D113 について、選択された購入数を `FeedingPlan::d113_vegetables` に載せ、収穫の畑フェイズで同じプランを検証してから支払う経路が実装された（`src/harvest.rs`、`crate::post_action_purchase_ops::apply_d113_food_merchant_on_grain_harvest`）。
- 価格は通常 1 小麦あたり食料 3、その畑の最終粒は食料 2。割引枠を先に支払う。回帰テストは `src/cards/per_card/d113.rs`（`D113-buy-veg-per-grain` / `D113-last-grain-discount` / `D113-no-grain-harvested`）。
- 仕様JSONの `frequency` は `every_harvest`（収穫ごとに繰り返す）へ修正した。



## 2026-12-27追補：E160 海藻集め — 他プレイヤーの漁に対し行動者へ食料1・所有者へ野菜1

### 受入同期
- `target: acting_player` は 2026-12-17 追補の受領者表に登録済み（D139 / E160）。E160 の実装は `CardEffect::OtherPlayerReactionCard { kind: E160KelpGatherer }`（`src/cards/band_e.rs`）で、反応規則は `other_player_reactions::e160_kelp_gatherer_rules` が持つ。他プレイヤーが `fishing` を使うたび、その行動者に食料1、所有者に野菜1を付与する。
- テスト: `other_player_reactions` の `e160_kelp_gatherer_grants_food_to_actor_and_vegetable_to_owner` と `e160_grants_reward_to_acting_player_not_card_owner`。
- 出典は非公式 BGA wiki（?p=2593）の照合のみで、公式 Lookout の検証はしていない（spec の `review.checked_by` に記録済み）。


## 2026-12-27追補：C134 牛の王子 — 牛が置かれた農場スペース数

### 追加したカウント源
- `farm_spaces_with_cattle`: 牛を1頭以上置いている農場スペース（15区画、部屋を含む）の数。スペースごとに最大1点で、`gain_points` の `points_per_space: 1` と対になる。C134 牛の王子で使用。
- 実装: `ScoreBonusRule::CattleOnFarmSpaceWithCattle`（`src/cards/scoring.rs`）が `stable_animal == Some(Animal::Cattle)` の区画を数え、`crate::scoring_and_pair_ops::score_c134_cattle_prince` が区画ごとの頭数から上限1点で合計する。ルール解釈は `docs/rule-decisions.md` に記録済み。


## 2026-12-28追補：D160 助産師 — 他プレイヤーのラウンド1人目の家族成長で小麦1

### 述語の適用範囲の明確化
- `own_placement_index_this_round`（`index: 1`）は、`after_worker_space` で所有者自身の配置順を表す用途（A107）に加え、`after_family_growth` + `other_player_only` と併用するときは**そのイベントの行為者（家族成長を行った他プレイヤー）の当該ラウンド内配置順**を指す。D160 は他プレイヤーがそのラウンドの1人目の人物で行う家族成長だけに反応し、行為者の2人目以降や所有者自身の家族成長では発火しない。
- `after_family_growth` は Basic Wish for Children の家族成長と Urgent Wish for Children の両方、および1人目配置で行うカード付与の家族成長（C127 の「授業」など）を含む。Basic Wish で小進歩のみを行い家族を増やさなかった場合は発火しない。

### 実装と受け入れ
- `CardEffect::OtherPlayerReactionCard { kind: D160Midwife }`（`src/cards/band_d.rs`）を `d160_midwife_rule`（`src/other_player_reactions.rs`）が `ReactionCondition::FamilyGrowthPerformed` と `FirstTurnOfRound` で評価し、`src/engine/card_hooks.rs` が `turn_index_in_round` と配置前後の `family` 比較から `performed_family_growth` を渡す。
- テスト: `src/other_player_reactions.rs` の `d160_midwife_grants_grain_only_on_other_player_first_turn_family_growth`、`src/cards/band_c_c127_tests.rs` の C127 経由の家族成長テスト。
- 出典: spec の `bga.references`（BGA wiki ?p=2761、非公式 Compendium v4.1、公式 Appendix §6）。

## 2026-12-28追補：D159 葦売り — 他者買い取り付き anytime 変換（受入同期、語彙は保留）

- `anytime`（V10）の `AnytimeActionKind::Exchange`（葦1→食料3、`Unlimited`、`OwnTurnBeforeWork` / `OwnTurnAfterWork`）として実装が先行する（`src/cards/per_card/d159.rs`、Issue #3729）。
- 他プレイヤーが食料2を所有者へ払ってその葦1を買い取り、複数名乗り出たときは所有者が1人を選ぶ V12 割り込み購入プロトコルは語彙に登録されていない。このため D159 の spec は `effects: null`・`review.status: needs_resolution` を維持し、`review.unresolved_fields` に語彙未定義として記録する。
- 実装は Custom 決定キュー（`src/engine/anytime.rs` の `declare_d159`、`src/model/pending_resume.rs` の `apply_d159_reed_seller`）でこのプロトコルを扱い、実行テストがあるため `implementation_status` は `tested` とする。

## 2026-12-28追補：E106 急ぎの売り手 — 家族人数の共有上限で建築資材を食料に替える on_play 交換

### 追加した `operation: other` の kind
- `sell_building_resources_for_food`（`shared_cap: {"source": "family_size"}`, `rates`, `optional: true`, `decision_owner: owner`）: 出したとき任意で、家族人数までの建築資材（木・レンガ・葦・石の種類合計で1つの共有上限）を食料へ替える。`rates` は木・レンガ各2食料、葦・石各3食料。選択はプレイの決定キュー（Custom `e106_emergency_seller`）で受ける。

### 実装と受け入れ
- 実装: `src/card_events/dispatch/play.rs` が E106 のプレイ時に上限と手持ちを添えた Custom 決定を立て、`src/model/pending_resume.rs` の `apply_e106_emergency_seller` が `on_play_immediate_ops::apply_emergency_seller_exchange` で支払いを検証・適用する。空の販売は辞退として扱い、headless の既定解も空の販売である。
- テスト: `src/cards/e106_emergency_seller_tests.rs`（共有上限内の混在販売、上限超過の拒否、建築資材なしでは不提示、空の販売＝辞退）。
- 出典: spec の `bga.references`（BGA wiki ?p=2647、cardlist_en）。2/3/4人用の適格性は未確認のまま（既存カードの扱いに合わせて `bga.eligibility` は unknown を維持）。

## 2026-12-28追補：D051 アーチ道 — 帰宅直前の人物移動と D130 の作業フェイズ終了トリガー順序

- 実装は `src/cards/per_card/d051.rs`（Issue #3724）: `CardSpaceEffect::FixedResources` の全員用スペース `Space::Archway`（使用で食料1）と、`ReturningHomeStart` の `ReturningHomeOp::RelocateArchwayWorker`（未占有スペースへの移動とその1回実行、辞退可、headless は辞退）で構成する。
- 順序の裁定（`docs/rule-decisions.md` 2026-12-28）: 移動先の実行は作業フェイズ終了処理の後なので、アーチ道経由で出した D130 の作業フェイズ終了トリガーはそのラウンドに発火しない。現行の「作業フェイズ終了 → 帰宅開始」の順序をそのまま正とする。
- テスト: `d051_archway_use_grants_food_and_occupies_until_round_reset`、`d051_relocation_offers_only_unoccupied_spaces_and_moves_the_worker` ほか9件。

## 2026-12-28追補：C003 馬車旅行 — 任意の即時追加配置（裁定の反映、エンジン接続は保留）

- 裁定（`docs/rule-decisions.md` 2026-12-28）: 効果の人物配置は英語 Revised の can を採って任意とする（日本語 BGA wiki の必須読みとは相違）。spec の `effects[0].optional` を true に更新した。
- 現状: `CardEffect::OnPlayCarriageTrip` は dispatch で no-op、レジストリの dormant 一覧に載っており対戦では配られない。実装は `anytime_free_action_ops::apply_carriage_trip_on_play` のヘルプと `band_c_tests` の1テストのみで、前提 `has_unplaced_person` の登録と即時追加配置のフック（`immediate_extra_worker_player` か A094 型のフォローアップ段階）は未接続のため `needs_resolution`・`implementation_status: in_progress` を維持する。

## 2026-12-28追補：D124 密使 — 供給品物だけを置く anytime の石材1獲得

- 裁定（`docs/rule-decisions.md` 2026-12-28）: カード上に置けるのは供給の品物（木・レンガ・葦・石・小麦・野菜・食料）のみで、石材も品物として置ける。農場の家畜（羊・猪・牛）は置けない（公式 2016 Rules p.4 / Appendix §5 で家畜は農場ボード）。
- 表現: `anytime` トリガー + `add_to_card_storage`（`item_kind: good`, `amount: 1`, `source: supply`, `unique_types: true`, `irretrievable: true`, `allowed_goods` に上記7品目）+ `gain_resource` 石材1。
- 実装: `src/cards/per_card/d124.rs` の `AnytimeActionKind::PlaceUniqueGoodOnCardForGain`（Issue #3517、`OwnTurnBeforeWork` / `OwnTurnAfterWork`、Unlimited、HardCommitImmediate）と実行テスト群。自手番外の anytime ウィンドウは V10 の共有境界として未解決のまま。

## 2026-12-28追補：D129 材木の名手 — 収穫開始時の木材5まで捨てて建てる二択

### 追加した `operation: other` の kind
- `discard_down_to_then_build_choice`（`discard: {good, down_to}`, `options`, `exclusive: true`, `normal_cost: true`, `rooms_require_house`）: 収穫開始時に木材5以上で発動し、木材を5まで捨てて（ちょうど5なら0枚）`build_stables` か `build_wood_rooms` の一方だけを通常コストで行える。`rooms_require_house: "wood"` は木の家に住んでいるときだけ部屋の選択肢を出す。

### 実装と受け入れ
- 裁定（`docs/rule-decisions.md` 2026-12-28）: 発火は `harvest_start`（畑フェイズ前の収穫開始時）、木の部屋建設には木の家条件が必要。
- 実装: `src/cards/per_card/d129.rs` の定義（3人以上前提）と harvest エンジンの収穫窓（`maybe_pause_harvest_window` / `apply_harvest_window_resolution`）。実行テスト9件。
- 出典: BGA wiki ?p=2792、Unofficial Compendium v4.1、BGA bug #162615、BGA forum t=51060（いずれも非公式）。

## 2026-12-28追補：E154 辺境伯 — 改築ごとの食料2と木・レンガの家の人数だけ得点

- 裁定（`docs/rule-decisions.md` 2026-12-28）: 所有者自身が石の家へ改築したその改築でも after_event として食料2を得る（日本語 BGA の「あなたを含む」に整合）。
- 実装: `CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse`（`src/card_events/dispatch/construction.rs` の改築ディスパッチ、`src/renovation_reaction_ops.rs`）と `ScoreBonusRule::StoneHouseWoodClayOpponents`（`src/cards/scoring.rs` のプレイヤー横断カウント）。`src/cards/per_card/e154.rs` に実行テスト9件（他者改築・石到達前・自己改築・カード不在時・家変なし・得点2種）。
- 出典: BGA wiki ?p=2599、Unofficial Compendium v4.1（いずれも非公式）。

## 2026-12-28追補：A060 東洋かまど・E054 密輸品・E097 受益者 — status を bga_checked へ昇格

- `E054` と `E097` は `review.unresolved_fields` が空で実装と実行テストが main に揃っていたため、`review.status` のみ `needs_resolution` から `bga_checked` へ変更した（`implementation_status` は `tested`、台帳も `tested` のまま）。
- `A060` は `effects: null` のままではバリデータが `bga_checked` を許さないため見送り（effects の記入が別途必要）。
- 見送り: `C060` は card_tags（「かまど」タグ）を表す語彙フィールドが無く、`D151` は pending resume が入れ子の対話決定を持てない実装差が残るため `needs_resolution` を維持。

## 2026-12-28追補：A060 東洋かまど — effects 記入と bga_checked 昇格

### 追加した `operation: other` の kind
- `minor_baking_slot`（`name`, `grain_to_food`, `batch`）: 小進歩のパン焼き設備。パン焼きアクションで小麦を換える（`MinorBakingSlot::OrientalFireplace` / `EarthOven` は無制限・1小麦→食料2、`IronOven` / `SimpleOven` は1小麦まで）。2026-12-28 追補（Issue #4150）で E063 鉄窯・E064 簡易窯 も通常配布に戻り、全4スロットが live 経路に乗った。
- `card_roles`（`roles`, `one_role_per_check`）: multi_type カードの役割。1回の判定につき小進歩1枚または大進歩1枚のどちらかだけとして数え、2枚分には数えない。

### 実装と受け入れ
- effect は anytime の `exchange` 3本（野菜1→食料4、羊1→食料3、牛1→食料5。猪は対象外）、`passive` の `minor_baking_slot` と `card_roles`。
- `play.cost` は資源費用なしの `[]`、返還コストは `play.cost_expr` の `return_improvement`（fireplace_2 / fireplace_3 / hearth_4 / hearth_5）で表す。
- 実装: `src/cards/per_card/a060.rs`（Issue #3125）。実行テスト4件（A060-conversion / A060-bread / A060-boar-excluded / A060-play-via-major-or-minor）。

## 2026-12-28追補：C060 陶工の小窯 — card_tags（カード属性タグ）の追加

### 追加した spec フィールド `card_tags`
- 位置: spec の最上位 `card_tags`（オブジェクト、省略可）。
- `tags`: 文字列配列。カード自体が持つ属性（例: `oven` は「かまど」扱い）。
- `upgrade`: bool。改良進歩（upgrade）として扱うかどうか。
- `can_bake`: bool。パン焼き設備として使えるかどうか。
- `notes`: 任意の補足。
- 例: `C060` は `{"tags": ["oven"], "upgrade": false, "can_bake": false}`（C075 薪でかまど扱い、改良進歩ではない、パン焼き不可）。

### 受け入れ
- 実装: `src/cards/per_card/c060.rs`（Issue #3512）。実行テスト4件（C060-normal ほか）。
- 出典: Compendium v4.1 脚注25 と BGA wiki ?p=3029（いずれも非公式）。

## 2026-12-28追補：A130 ママっ子 — 2人目スペース再使用の語彙

### 追加した `passive` 語彙
- `PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound`（`CardEffect::Passive`）: ラウンドに1回、自分の3番目以降の人物を配置するとき、同じラウンドに自分の2番目の人物を置いたアクションスペース（使用済み・自占有）をもう一度使える。
- spec の `operation: other` / `reuse_second_person_space`（`once_per_round: true`）がこの語彙に対応する。
- 状態は `RoundPlacementHistory` から導出する（2番目の配置スペース＝対象、それ以降の自分の同スペース配置＝使用済み）。専用の Player フラグは持たない。
- ゲート: `engine::a130_shared_space` が対象を返し、`available_spaces_with_sharing`・配置の apply ゲート・`passive_shared_space_allowed` が同じ判定を使う。Meeting Place と仮想スペースは対象外（C150 と同じ読み）。
- 実装: `src/cards/per_card/a130.rs`（Issue #3532 の blocked を解消）。実行テスト4件（3番目の再使用／1番目スペース不可／2人未満では不可／カード無しでは不可）。

## 2026-12-28追補：D059 掘り土窯 — MinorBakingSlot::EarthOven の追加

### 追加した語彙
- `BakingSource::Minor(MinorBakingSlot::EarthOven)`（external id `D059`）を追加（`src/baking_capability.rs`）。プロファイルは小麦無制限・1 小麦→食料 2・cooking symbol あり（いつでも野菜・家畜を食料に替える施設である点を A060 `OrientalFireplace` と同じ読みで揃えた）。
- `spec` の `operation: other` / `minor_baking_slot`（`name: earth_oven`, `grain_to_food: 2`, `unlimited_grain: true`, `counts_as_baking_improvement: true`）が対応する。
- D059 の定義（`src/cards/per_card/d059.rs`）に `CardEffect::Passive { rule: PassiveRule::MinorBakingSlot(MinorBakingSlot::EarthOven) }` を追加し、`quote_baking` の `BakingSource::Minor` 経路に載せた。
- E063/E064 は MinorBakingSlot の登録・quote・on-play grant が main に揃っていたが、registry の通常配布 hold と保護 fixture の整理は別スコープとして残していた（以下で解除）。

## 2026-12-28追補：E063 鉄窯・E064 簡易窯 — MinorBakingSlot 配布 hold の解除（Issue #4150）

### 解除した保留
- `src/registry.rs` の `has_unwired_gameplay_effect` が `PassiveRule::MinorBakingSlot(_)` を理由に E063/E064 を通常配布から保留していた枠を解除し、両カードを通常の配札プールへ戻した（A060 東洋かまど・D059 掘り土窯はそもそもこの枠の対象外だった）。
- 保護 fixture を「通常セットに含まれる」前提へ更新: `src/baking_capability.rs` の `real_oven_game_for_owner`・A024 真対局・B130 系 fixture と `src/web/tests.rs` の E064 手動 push 3 箇所（B130 系・oven purchase 系・major-via-minor-oven 系）で、手動 push をやめて通常セットからの取得に改めた。

### 追加したテストと受入同期
- per-card テストを追加: `e063_definition_matches_the_ledger_and_the_spec` / `e063_is_collected_and_dealt_through_the_normal_pool` / `e063_quote_baking_caps_one_grain_per_action`、`e064_*` も同等（定義・通常配札・`quote_baking` の上限1小麦/アクション）。
- `data/bga-card-specs/E063.json` / `E064.json` を `bga_checked`・`unresolved_fields: []`・`implementation_status: tested` に同期し、台帳 `data/bga-card-base-ledger.csv` も `tested` へ同期した。V04 パン焼き施設語彙は `MinorBakingSlot` の登録・`quote_baking` 経路・on-play grant が engine に確定したことで解消する。
