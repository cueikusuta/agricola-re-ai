# Issue #2650: 語彙の実装：建設時の軽減（discount_cost）の基盤を作る

## 完了条件と対応状況

Issue #2650 の完了条件: 「建設時軽減を要するカード（#787 の調査で基盤ごとに分けたうち建設時軽減に属するもの）が、軽減できる場合・できない場合のテストで固定されること。現行mainで既に実装済みの部分は証拠を残して除外すること。」

本PRでの対応:

1. `src/engine/discount_cost_boundary_tests.rs`（新規, `src/engine.rs` に `#[cfg(test)] mod` 登録）に、建設時軽減カードの can/cannot 境界テスト14本を追加した。`tests/` は本タスクで保護パスのため、既存の統合テスト `tests/t_d9a0173b_cost_discounts.rs` は変更せず、src 側のテストモジュールとして追加した。
2. 既に main に実装済みのカードについては、下記の既存テスト名を除外根拠（証拠）として列挙する。
3. CI（`Rust CI` ワークフロー = cargo fmt --check / clippy / test）が最終ゲート。ローカルでの cargo 実行は禁止のため、fmt/clippy/test の最終確認は PR の GitHub Actions に委ねる。

## 対象カードと実装状況（証拠付き除外）

| カード | 効果（抜粋） | 状態 | 証拠（テスト） |
|---|---|---|---|
| A075 木挽水車 | 進歩購入時 木材-1 | 実装済み | `src/engine/m6_passive_engine_tests.rs::a075_discount_wood_in_major_cost` ほか `a075_*`（改善のみ・柵/職業/他プレイヤーには効かないことを含む） |
| A088 生け垣管理人 | 柵の建設 木材-3/手番 | 実装済み | `m6_passive_engine_tests.rs::a088_fence_discount_per_action`、`audit_p2_1_exhaustive_tests.rs`（free_fence_wood）、本PR `c088_stable_discount_requires_two_existing_stables`（stable 側の境界） |
| B013 大工の会合室 | 木造部屋が木2+葦2で固定 | 実装済み | `b013_b126_room_cost_replacement_tests.rs`（7本、base cost 2/3 での境界・ clay 除外・支払い前後・素材不変） |
| B095 レンガ積み職人 | 大進歩/改築の石 -1/超過部屋数 | 実装済み | `b095_major_stone_discount_boundary_tests.rs`（0/1/3 部屋境界・改築に漏れない・購入経路）、`m6_passive_engine_tests.rs::b095_stone_cost_tracks_new_rooms` |
| B126 大工 | 部屋が現在の家資材×3+葦2で固定 | 実装済み | `b013_b126_room_cost_replacement_tests.rs::b126_*`、`m6_passive_engine_tests.rs::b126_clay_room_cost_three` |
| C013 木製スライドハンマー | 初回の改築: 木造5室以上→直石・石-2 | 実装済み | 本PR `discount_cost_boundary_tests.rs::c013_*`（5室境界・木造以外除外） |
| C014 わらぶき屋根 | 部屋・改築の葦コスト0 | 実装済み | `tests/t_d9a0173b_cost_discounts.rs::c014_straw_thatched_roof_waives_reed_on_room_and_renovation` |
| C088 見習い大工 | 木造部屋 木-2、3-4本目の厩 -1、13-15本目の柵無料 | 実装済み | `tests/t_d9a0173b_cost_discounts.rs::c088_carpenters_apprentice_discounts_rooms_stables_and_late_fences`、本PR `c088_*`（部屋・厩の境界） |
| C122 レンガ貼り | 改築/進歩 粘土-1、部屋 粘土-2 | 実装済み | `tests/t_d9a0173b_cost_discounts.rs::c122_bricklayer_discounts_clay_improvements_rooms_and_renovation`、本PR `c122_*`（非粘土除外・D121との重積・改築境界） |
| C128 木の家増築士 | ラウンド別の木部屋固定コスト | 実装済み | `tests/t_d9a0173b_cost_discounts.rs::c128_wooden_hut_extender_scales_by_round` |
| D081 屋根梯子 | 改築ごとに葦-1（+石1） | 実装済み | `src/renovation_followup_tests.rs::d081_*`（0葦での飽和・部屋追加では非発動・粘土→石にも適用） |
| D082 狩りの記念品 | HouseRedevelopment進歩 -1、FarmRedevelopment柵 -3木 | 実装済み | `field_sow_occ_ops.rs::d082_space_scoped_discounts_apply_only_on_matching_redevelopment_space`（MajorImprovementでは効かないことを含む）、`tests/t_d9a0173b_cost_discounts.rs::d082_hunting_trophy_boar_cost_and_redevelopment_discounts` |
| D121 左官 | 粘土改築 1粘土+1葦、粘土部屋 3粘土+2葦 | 実装済み | 本PR `d121_*`（粘土改築固定費・石改築に漏れない・木部屋不変）、`tests/t_d9a0173b_cost_discounts.rs::d121_clay_plasterer_sets_clay_renovation_and_room_costs` |
| D154 煙突掃除人 | 石改築 石-2、他プレイヤーの石の家ごとに+1点 | 実装済み | 本PR `d154_*`（石改築境界・粘土改築に漏れない・0で飽和）、`tests/t_d9a0173b_cost_discounts.rs::d154_chimney_sweep_*` |

エンジン基盤: `src/construction_cost_pipeline.rs`（`compute_construction_cost`: 固定置換→Unitあたり軽減→Actionあたり軽減、0で飽和）と単体テスト（`fixed_override_plus_additive_discounts_and_floor_zero` ほか）。

## 未実装（未着手・別タスク）

以下は本PRの対象外。spec の `implementation_status` は `not_started` のままで、実装を主張しない。

- D015 粘土支え、D015 系のコスト上書き、D096 家具調達人、E150 岩砕き、C027、D074 王家の木材、E130 やり手、A143（spec上 implemented の記載はあるが本PRでは触れず）、A014（in_progress）。
- コスト代用（substitute_cost: B145 柴結び、D088 石臼職人、D095 現場監督、D117 木の専門家）は別タスク。基盤 `construction_cost_pipeline.rs` の代用関数は既存（`b145_*`/`d088_*` 単体テストあり）だが、選択UIを要する部分は本PRの範囲外。
- 職業コスト支払い直前トリガー（before_pay_occupation_cost: D049/D152）も別タスク。

## 出典

一次出典は2016年改訂版 Lookout 公式ルールおよび公式カード印刷。二次資料として BGA ウィキ（agricola.cloudfree.jp）の各カードページを参照（各 spec JSON の `bga.references` に URL・確認日を記録済み）:

- A075 https://agricola.cloudfree.jp/?p=3350 / A088 https://agricola.cloudfree.jp/?p=3337 / B013 https://agricola.cloudfree.jp/?p=3244
- B095 https://agricola.cloudfree.jp/?p=3162 / B126 https://agricola.cloudfree.jp/?p=3131
- C013 https://agricola.cloudfree.jp/?p=3076 / C014 https://agricola.cloudfree.jp/?p=3075 / C088 https://agricola.cloudfree.jp/?p=3001
- C122 https://agricola.cloudfree.jp/?p=2967 / C128 https://agricola.cloudfree.jp/?p=2961
- D081 https://agricola.cloudfree.jp/?p=2840 / D082 https://agricola.cloudfree.jp/?p=2839 / D121 https://agricola.cloudfree.jp/?p=2800 / D154 https://agricola.cloudfree.jp/?p=2767

BGA ウィキはコミュニティによる二次資料であり、公式ルールとの差異が疑われる場合は公式ルールを優先する。出典間の不一致は `data/bga-card-specs/*.json` の `review.unresolved_fields` と `docs/rule-decisions.md` に記録する運用（AGENTS.md §3）。本PRでは出典間の新規不一致は検出していない。

## 検証

- `python scripts/validate_card_catalog.py` / `python scripts/validate_bga_card_specs.py` … PASS（errors 0 件）
- ローカルでの cargo 実行はリポジトリ方針により禁止。`Rust CI`（fmt / clippy / test）は PR の GitHub Actions で確認する。テストは `src/engine/discount_cost_boundary_tests.rs` を含め lib テストとして `cargo test` で実行される。
- 既存テスト `tests/t_d9a0173b_cost_discounts.rs` は保護パスのため未変更。

## 既知の注記

- 本ブランチには同一メッセージのコミットが2件（460132010 → 1e8c49785）ある。履歴の書き換えは行わず、本コミットで内容を確定させた。
- spec JSON の `implementation_status` は実装の実態より遅れている（例: C088/C122/D121/D154 は本体実装・テスト済みだが `not_started` のまま）。仕様JSONの更新は本PRの範囲外とし、別途 spec 更新タスクで扱うこと。
