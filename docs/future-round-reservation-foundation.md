# 未来ラウンド予約基盤（Issue #629）

対象7枚は能力の検証例であり、通常の配札対象への追加は対象外。A089は
通常配札に入らない専用の職業定義を使い、ほかの例は同じ能力を持つ試験用定義を使う。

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

## 2026-12-16: Cデッキの自動資材予約（#687）

### 配置先と受け取り

[Lookout 2016年改訂版ルール p.6](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=6)
は、ラウンドを公開した時点でそのラウンドに予約した品物を受け取り、その後に累積スペースを補充すると定める。井戸の例も次の5回の開始時に各1食料である。個別の置き先と数量は各印刷面を確認し、第三者のBGA向けWikiと照合した。BGAの実対局を観測したものではない。

| カード（印刷面 / Wiki） | プレイ時に予約するラウンド | 1回の受取 |
|---|---|---|
| [C074 私有林](https://agricola.cloudfree.jp/wp-content/uploads/C074.jpg) / [Wiki](https://agricola.cloudfree.jp/?p=3015) | 未プレイの偶数ラウンド | 木材1 |
| [C077 粘土補給](https://agricola.cloudfree.jp/wp-content/uploads/C077.jpg) / [Wiki](https://agricola.cloudfree.jp/?p=3012) | 次の3ラウンド | レンガ1 |
| [C078 ヒキガエル](https://agricola.cloudfree.jp/wp-content/uploads/C078.jpg) / [Wiki](https://agricola.cloudfree.jp/?p=3011) | 現在から +5、+7、+9、+11、+13 | 葦1 |
| [C079 石車](https://agricola.cloudfree.jp/wp-content/uploads/C079.jpg) / [Wiki](https://agricola.cloudfree.jp/?p=3010) | 未プレイの偶数ラウンド | 石材1 |
| [C118 木材集め](https://agricola.cloudfree.jp/wp-content/uploads/C118.jpg) / [Wiki](https://agricola.cloudfree.jp/?p=2971) | 次の5ラウンド | 木材1 |

現在のラウンドは含めず、14を超える分は置かない。例えばC078をR1に出すとR6からR14までの偶数5回、R6に出すとR11とR13だけになる。C074とC079は `RemainingEven`、C077、C078、C118は `Offsets`。仕様JSONの `schedule.mode=next_n` は +1 から +n までの列として扱う。

### 既存の予約・井戸との関係

#1491 で実装した5枚は、所有者の `round_space_deliveries` にプレイしたカードIDと資材を記録する。相手の観測にも同じ予約が見える。開始時に、その所有者がそのカードで置いた分だけを一度回収する。#321 の別台帳は使わない。

実装上、`Game::start_round` は盤上の補充量を先に更新し、その後に自動回収を処理する。上の5枚は累積量も食料も参照せず、変更するのは所有者の建設資材だけなので、この内部順とルールの順で結果は変わらない。[C111の開始前判定](rule-decisions.md)は井戸の食料を足す前の食料で行う。これを他の割り込みや選択付き予約の一般的な優先順位とはしない。

#1548 と `tests/ch04_round_space_e2e.rs` は、R4のC074・C118と別席のC077、R6のC078・C118・C079の同時回収、R14までの再演、井戸の判定境界を検証する。保存の形式とv5の両ハッシュは変えない。復元時は、銀行から同じ建設資材を繰り返し受け取る自動予約について、保存された所有者・ラウンド・カード・給付内容と件数をプレイ履歴から再現した結果に照合する。

## 2026-12-23 追記：動物コスト将来ラウンドスペース配置バリアント（Issue #2283 / 旧 #2077 の 2/3）

B157 塩作り（Salter）「いつでも、農場に飼っている羊/猪/牛を1頭払える。そうしたなら、その先3/5/7ラウンドスペースに食料1ずつ置く。各ラウンドのはじめにその食料を得る。」を支える語彙として、`AnytimeActionKind` に `PlaceOnFutureRoundSpacesAnimalCost { animal_choices, payload, targets, allow_batch_quantity }` を追加した（`src/cards/types.rs`）。

- **ペイロード**: `AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal }`（`src/engine/types.rs`）。選択した家畜1頭を運ぶ。
- **可用性判定** (`legal_anytime_actions`): `targets.resolve` が現在より後のラウンド（≤14）を1つ以上解決し、かつ `animal_choices` のいずれかを農場（牧場/厩舎）に1頭以上飼っている場合に、各家畜ごとに `FreeAction::CardAnytime` を生成する。
- **適用** (`execute_card_anytime`): ペイロードから家畜を取り出し、`animal_choices` に含まれることを確認した上で `remove_one_animal_from_farm` で農場から1頭除去し、`targets` の各ラウンドに `schedule_round_space_delivery` で `payload` を配置する。`qty` は常に1（カード文「1頭払える」）。

### OSS 公式資料との照合（同種の仕組み）

| 項目 | 内容 |
|---|---|
| 参照先 | titanxxh/open-agricola（Apache-2.0、全888枚 Revised Edition 対応のオープンソースAgricola実装）B157 Salter: https://github.com/titanxxh/open-agricola/blob/main/shared/cards/B/B157_Salter.ts |
| 同種の仕組み | いつでも農場の羊/豚/牛を1頭払い、将来ラウンドスペースに食料を配置し、ラウンド開始時に受け取る |
| 採用した点 | 家畜コスト支払い → ラウンドスペース配置 → ラウンド開始受取という一連の流れ；配置先の解決は既存の `RoundSpaceTargets`（オフセット3/5/7 ＝ ラウンド+3/+5/+7）に寄せて配送メカニズムを共用 |
| 採用しなかった点①（理由） | open-agricolaは選んだ家畜種ごとに配置ラウンドを分離（sheep→+3, boar→+5, cattle→+7 の `SCHEDULE` テーブル）。当実装ではどの家畜を払っても3/5/7の全スペースに各1食料を配置。理由：カード原文「その先3/5/7ラウンドスペースに食料1ずつ置く」は配置先スペースを3つ列挙したもので、家畜の種類で配置先を変える記述はなく、家畜選択はコストの支払いのみ。 |
| 採用しなかった点②（理由） | open-agricolaはノードツリー＋リスナー＋アドホックアクションのカードごと命令型実装。当実装は既存の宣言的 `AnytimeSpec` / `FreeAction::CardAnytime` 語彙と、同基盤の `PlaceOnFutureRoundSpaces`（B069）と同じ engine の match アーム群に寄せる。理由：エンジンの再設計は本語彙追加のスコープ外であり、既存バリアントとの語彙整合を優先。 |
| ルール典拠 | Lookout 2016年改訂版ルール pp.2、6–9 と付録 pp.3–4, 6（ラウンドスペースへの配置とラウンド開始時の受取）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf ; B157カード原文（BGA台帳）: https://agricola.cloudfree.jp/?p=3100 |

## 2026-12-23 追記：A089 の各スペース任意確定と対応表・仕様・実装の整合確認（Issue #1969）

印刷本文（`data/bga-card-base-ledger.csv` A089 行の原文転記および `bga.references[1]` の日本語印刷カード画像）に基づき、A089 厩設計士の +3/+6/+9 ラウンドスペース配置は**各スペース任意（部分集合選択、0〜3個、14以下、手元の残り厩数まで）**と確定している。上表の他6枚（B014/B018/B093/B096/D091/E028）の記述・仕様・実装は変更しない。

- **先行統合済み（PR #2911、`Refs #1969`）**:
  - `data/bga-card-specs/A089.json`: `effects[0]` を `optional: true` / `decision_owner: "owner"` / `selection: "any_subset"`（`offsets: [3, 6, 9]`, `relative_to: "current_play_round"`, `max_round: 14`, `overflow: "ignore"`）へ更新し、`review.test_case_ids` に `A089-decline-all` を追加。`review.status` は `bga_checked`、通常配札対象外。
  - `data/bga-card-tests/A089.json`: `A089-normal`（部分集合 `[5, 11]`）、`A089-boundary`（`[9, 12]`、15無視）、`A089-decline-all`（`[]`）。
  - `docs/rule-decisions.md`: 2026-12-04 節の A089 確定解釈を任意部分集合選択へ更新（14超非配置・手番外裁定は維持）。
  - 実装・テスト: `src/hard_cluster_2_ops.rs`（`RoundSpaceTargets::ChooseOffsets { offsets: [3, 6, 9], min: 0, max: 3 }`、`on_play` の自動全件予約をエラー拒否）、`src/round_boundary.rs`、`src/web.rs`、`web/index.html`、`tests/ch04_round_space_e2e.rs`（`fixture_a089_owner_selects_stables_and_replay_recreates_selection`）。A089 についてはブラウザー UI の授業選択とラウンド開始時の無料建設・辞退オファーが接続済み（通常配札対象外のまま）。
- **今回の非 Rust 補足整備**:
  - `data/bga-card-specs/A089.json` の `review.checked_by` / `review.checked_on` を `bga.references[1]`（`A089.jpg`, `2026-12-23`）と同期（`implementation_status: "not_started"` は通常配札対象外のため `data/bga-card-base-ledger.csv` と一致させたまま維持）。
  - `docs/bga-card-effect-vocabulary.md` の古い `needs_resolution` 記述を更新し、V09 節に `selection: "any_subset"` の契約（`ChooseOffsets` との対応）を追記。
- **残論点・本 PR 対象外**:
  - `docs/vocab-design/future-round-deliveries.md` の U4（4棟上限チェック時点）および U1（`overflow: "ignore"` と `"discard"` の表記統一）は既存のまま維持。
  - `src/future_round_policy_ops.rs`（Issue #635 由来の `OffsetPlacementPolicy` パラメータ化ヘルパー）の doc コメント整理等は非 Rust PR の対象外として未変更。
