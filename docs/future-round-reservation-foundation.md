# 未来ラウンド予約基盤（Issue #629）

対象7枚は能力の検証例であり、カード定義の追加は対象外。以下のテストは
既存カードをそのまま変更して実装するものではなく、同じ能力を持つ試験用定義を使う。

| 対象 | 配置・発火に対応する能力 | テスト |
|---|---|---|
| A089 | `ChooseOffsets` で +3/+6/+9 の部分集合を選択。`Stable` を供給から隔離し、`BuildStable` で無料建設または辞退 | `fixture_a089_owner_selects_stables_and_replay_recreates_selection`、`reserved_stables_are_not_available_for_normal_building` |
| B014 | `Absolute` で12を指定し、`Room` と石の家条件付き `BuildRoom` を予約。条件不成立なら破棄 | `fixture_b018_target_uses_stock_snapshot_and_b014_uses_absolute_round`、`fixture_b014_stone_room_builds_without_materials_when_condition_holds`、`round_space_condition_is_checked_at_resolution_and_goods_return_on_decline` |
| B018 | `ConstructionMaterialsInStock` で配置時の木・葦・粘土・石の合計を加算。`FieldTile` と無料の `Plow` を予約 | `fixture_b018_target_uses_stock_snapshot_and_b014_uses_absolute_round`、`fixture_round_space_decision_survives_save_resume_and_replay` |
| B093 | `ChooseConsecutive` で2〜4ラウンドの連続した範囲を選択し、食料をストックから予約。回収後 `ChooseAction` の播種か柵建設を選択 | `fixture_b093_consecutive_food_reservations_recover_independently`、`round_space_recovered_food_precedes_fence_or_sow_action` |
| B096 | `NextOdd { count: 2 }` で直近の将来の奇数ラウンド2つに銀行の木材を予約。回収後に小進歩を実行 | `fixture_b096_places_on_next_two_odd_rounds_at_play`、`fixture_b096_wood_then_minor_improvement` |
| D091 | `Offsets` で +4/+7/+10 を指定し、`FieldTile` と食料1を伴う `Plow` を予約 | `fixture_d091_paid_field_and_simultaneous_stable_resolve_in_chosen_order` |
| E028 | `Offsets` で +3 を指定し、`Marker` と `FreeOccupation` を予約。職業の個別コストは通常どおり支払う | `fixture_e028_free_occupation` |

予約先と予約物は既存の `Player::round_space_deliveries` に格納する。絶対・
相対・盤面計算の結果が現在以前または14を超える場合は配置しない。選択式は
プレイ詳細で指定し、重複・対象外・範囲外を拒否する。予約済みの食料と厩は
それぞれストックと厩の供給から隔離される。配置後、対象7枚の効果には予約を
早期に取り消す操作がないため、そのAPIは提供しない。到達時の行動は辞退可能、
条件不成立の部屋は破棄する。

ラウンド開始時は開始プレイヤーから席順に所有者を処理し、同じ所有者の複数の
予約は所有者が解決順を選ぶ。`round_space_players_resolve_in_start_player_order` と
`fixture_d091_paid_field_and_simultaneous_stable_resolve_in_chosen_order` が固定する。
従来の自動回収による開始時効果は既存ディスパッチで解決され、その後に選択付き
予約を解決する。一般的な同時効果すべての順序を選択できるという意味ではない。

`apply_with_decisions` は保留中の決定を返し、`resolve_pending_and_resume` で
解決する。従来の一括実行APIは辞退を既定として棋譜に記録する。公開観測には
予約台帳が入り、解決済みの予約は棋譜の `pending_resolution` にラウンドと
出典カード・予約物を記録する。保存時の `integrity_hash` に台帳と保留決定を
含め、アクション付き予約は再演結果とも照合する。保留中の保存復元と再演は
`fixture_round_space_decision_survives_save_resume_and_replay` が検証する。
ブラウザーの選択画面と CPU の発火時アクション選択は未接続で、7枚のカードを
後続で利用可能にするときに呼び出し側を接続する必要がある。CPU のカードプレイ時
の予約先選択は対応し、費用割引も共通の支払い計算を使う。

正本の参照先は Lookout 2016年改訂版ルール pp.2、6〜9 と付録 pp.3〜4、6。
配置済み予約と他のカードによる任意割り込みの厳密な相対順、および最終盤に
指定された個数の選択肢が残らない場合の各カード固有の扱いは、この基盤だけでは
裁定しない。カード実装側で公式典拠を確認し、決まらない場合は Issue に残す。

## 2026-12-11 追記：V09 スケジュール適用の記録（PR #660 非Rust移植）

PR #660 のレビュー指摘（新語彙が語彙正本に未追記）に対し、
[`docs/bga-card-effect-vocabulary.md`](bga-card-effect-vocabulary.md) の
「2026-12-11追補：V09 予約配置（`place_on_round_spaces`）のスケジュール語彙」節へ
`schedule` の仕様と適用記録を追加した。**本ドキュメントは `RoundSpaceTargets` の
エンジン基盤の記述**、語彙表の追補節は**仕様JSON側 `schedule` のデータ契約**であり、
両者は同じカードでも別の層を扱う。この移植では Rust 側の variant を追加していないため、
`schedule` の各 mode とエンジン型の対応は未確定（Rust 実装PRで決める）。
`D111`（改築後・次6ラウンド、重複積載）と `E120`（次の6ラウンドへ木/レンガ交互）は
この基盤の利用例として仕様JSONに記録しているが、**データ契約のみ**で、Rust の
`RoundSpaceTargets` 追加 variant と回帰テストは含まない。対象カードの `review.status` は
実装と実行テストが揃うまで `needs_resolution` のまま維持する。
上表の対象7枚（A089/B014/B018/B093/B096/D091/E028）の記述は変更しない。
