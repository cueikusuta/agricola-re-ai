# ラウンド開始時効果カードの棚卸し（現行 main 基準）

`data/bga-card-specs/` の `effects` に `trigger: "round_start"` を持つカードを、
**現行 main の実コード**で分類した棚卸しである。カード実装 Issue を切る前の前提資料であり、
受け入れ基準の正本ではない。仕様の正本は `data/bga-card-specs/{ID}.json`、語彙の正本は
[`bga-card-effect-vocabulary.md`](bga-card-effect-vocabulary.md)、実装の正本は `src/` である。

- 基準リビジョン: main `6650320`（2026-12-02 時点、置換 PR 作成時に `29e7f2f` で再検証し対象46枚一致を確認）
- 対象: `trigger: "round_start"` を持つ **46枚**
- 本書はコード・仕様 JSON を変更しない。分類だけを記録する。

## 0. 前提：前回棚卸し（PR #505、基点 `1576429`）との差

PR #505 は基点 `1576429` の時点で 36枚を棚卸しし、A081 の1枚だけを実装した。
現行 main（6650320 → 29e7f2f で再検証）では次の3点が変わっており、同じ結論は使えない。

1. **対象が36枚から46枚に増えた。** main 追加分は C074 / C077 / C079 / C103 / C111 / C118 /
   E102 / E111 / E119 / E120 の10枚。
2. **ラウンドスペース予約の基盤が main に入った。** `Player::round_space_deliveries`
   （`src/model.rs`）、`CardEffect::OnPlayPlaceOnRoundSpaces` / `StartRoundCollectOwnRoundSpace`
   （`src/cards/mod.rs`）、`handle_on_play_place_on_round_spaces` /
   `handle_start_round_collect_own_round_space`（`src/card_events.rs`）が存在し、
   A019 / B020 / A044 / A047 / D043 がこの経路で稼働している。
   「置く側の機構が main に無い」という前提は現行 main では成り立たない。
3. **「main 実装済み」に dormant（発火しない）が混ざっている。** `effect_condition_holds` が
   `false` を返す、または handler が「Dormant by design」で `Resolved` を返すだけのカードがある。
   定義済み＝機能する、ではない。以下の表では `定義` と `稼働` を分けている。

## 1. 分類の定義

| 記号 | 意味 |
|---|---|
| 稼働 | main で実際に効果が解決される（handler が供給・盤面を動かす） |
| dormant | 定義はあるが `effect_condition_holds` が `false`、または handler が no-op |
| 未実装 | `id:` リテラルが `src/cards/` に無い |
| 停止 | 仕様 JSON の `review.status == needs_resolution`（実装停止ゲート） |

## 1b. A081 一時保管庫の状態（PR #505 で実装・未マージ）

| 項目 | 状態 |
|---|---|
| 仕様 JSON（main） | `review.status = bga_checked`、`implementation_status = not_started` |
| 実装（main） | なし（`id: "A081"` の定義も、`stack_goods_on_card` / `move_all_goods_on_card_to_supply` を扱う語彙も無い） |
| 実装（PR #505 head `5b15d8a`） | あり。`AfterWorkerStackOnCard` ×5、`StartRoundReleaseCardGoods { 7,11,14 }` |
| 未マージの理由 | PR #505 は 2026-12-07 にクローズ（未マージ）。独立レビューで P1 2件（棚卸しの再判定・仕様の根拠記録）を指摘済み |

A081 は「非任意（決定を要さない）ラウンド開始効果」である点で、§3 の dormant 6枚や §5 の決定チャネル系とは
性質が違う。round start に決定チャネルが無いことは A081 の実装を妨げない。
一方、A081 が使う `CardEffect::AfterWorkerStackOnCard` / `StartRoundReleaseCardGoods` は
**main に存在しない語彙**であり、§4 の予約配置（`OnPlayPlaceOnRoundSpaces`）とも別機構である。
A081 の語彙を再利用できるのは「カード上に品物を積んで後で受け取る」型のカードであり、
それらは Issue #595（カード上カウンター蓄積・補充・消費 21枚）がまとめて扱う範囲である。
## 2. 稼働しているカード（10枚）

| ID | 名前 | 効果の型 | 根拠 |
|---|---|---|---|
| A019 | 手押し鋤 | 予約配置＋回収（`OnPlayPlaceOnRoundSpaces` + `StartRoundCollectOwnRoundSpace`） | `src/cards/band_a.rs`、`src/card_events.rs` の collect handler |
| B020 | 鎖状農具 | 同上（+7/+8/+9 の3ラウンド） | 同上 |
| A049 | 営巣地 | `StartRoundGainIfAccumulationGrew` | `src/cards/presets.rs`、handler が蓄積増加を判定 |
| A157 | ボヘミアン | `StartRoundGainIfLessonsOccupants` | `src/cards/presets.rs`、`ctx.used_spaces` 参照 |
| B057 | 食器洗い場 | `StartRoundGain`（家の条件） | `src/cards/presets.rs` |
| B107 | 召使 | `StartRoundGain`（石の家） | `src/cards/presets.rs` |
| B118 | 小作人 | `StartRoundGain` | `src/cards/presets.rs` |
| B106 | 清廉潔白な人 | `StartRoundGainIfGoodsOnRoundSpaces` | 発動条件が「ラウンドスペースに品物がある」だけで、プレイヤー決定を要さない |
| C067 | ミネラルフィーダー | `StartRoundGainIfNoHarvestAndAnimals` | `src/cards/presets.rs`、`HARVEST_ROUNDS` と放牧家畜数を handler で判定 |
| B114 | 子なし | `StartRoundGainIfFamilyAndRooms`（部分実装: 食料1のみ） | `src/cards/presets.rs`、仕様は食料1＋grain/vegetable選択1の2段だが定義は食料1のみ（部分実装） |

補足:
- 稼働（完全）9枚＋部分実装1枚（B114）で10枚。E111 はコードが動くが仕様側が `needs_resolution` のため、
  「実装済み」と数えるには仕様の状態を先に確定させる必要がある。
- B114 は仕様 JSON が「食料1 ＋ grain/vegetable の選択1」の2段構成だが、main の定義は食料1のみ。
  **部分実装**として扱い、`review.implementation_status` を `implemented` にする際は部分実装である旨を
  `review.notes` に残す必要がある。

## 3. dormant（定義はあるが発火しない、6枚）

| ID | 名前 | 効果の型 | dormant の理由 |
|---|---|---|---|
| A090 | 鋤職人 | `StartRoundPlowFieldIfHouse` | 耕す畑の位置決定が必要。round start に決定チャネルが無い |
| A151 | 吟遊楽人 | `StartRoundCopyUnusedRoundSpace` | スペース効果の代理実行語彙が無い |
| A152 | 夜学生 | `StartRoundPlayOccupationIfLessonsUnderused` | 手札カード選択チャネルが無い |
| B097 | 学者 | `StartRoundPlayCardIfStoneHouse` | 同上 |
| B135 | 栄養士 | `StartRoundExchangeForFoodAndPoints` | 与える家畜の選択チャネルが無い |
| C064 | 穀物蒸留酒製造所 | `StartRoundPlaceFoodOnNextRoundSpaces` | grain を払うか否かの決定チャネルが無い |

根拠: `src/card_events.rs` の `effect_condition_holds` がこれら6 variant に `false` を返し、
handler 側も「Dormant by design: … 解決窓が無い」と明記している。
`docs/bga-card-effect-vocabulary.md` の 2026-11-22 追補も同じ6枚を dormant と記録している。

**この6枚は「main 実装済み」として棚卸しから外してはならない。**
実装済みと数えると、ラウンド開始時獲得カードの到達枚数が実際より6枚多く見える。

## 4. 予約配置の基盤が既にあるのに未実装のカード

`round_space_deliveries` の「置く」側と「回収」側は main にある。不足しているのは
**on_play 以外のトリガーから予約を置く経路**と、**`round_space_has_placed_good` を条件に持つ回収**である。

> **現行 main 追記（29e7f2f 時点）:** 基準リビジョン 6650320 では `RoundSpaceTargets` は `Offsets` と `PerFenceBuilt` の2種のみだったが、現行 main では `Absolute` / `ConstructionMaterialsInStock` / `ChooseOffsets` / `ChooseConsecutive` / `ChooseFutureOdd` / `NextOdd` の8種に拡張されている。これにより B096 の `next_2_odd`（`NextOdd { count: 2 }`）のオフセット障壁は解消し、B093 / B096 の `grant_action`（`Sow` / `Fence` / `MinorImprovement`）も `RoundSpaceGrantedAction` で表現可能になっている。残る主な不足は `remaining_even` / `remaining_odd` の解決（C074 / C079）と `after_stables_built` 等の `EventKind` 追加である。

| ID | 名前 | 置くトリガー | 回収 | 不足しているもの |
|---|---|---|---|---|
| C074 | 私有林 | on_play（`remaining_even`） | 木1 | `rounds: "remaining_even"` のオフセット解決 |
| C077 | 粘土補給 | on_play（3ラウンド） | 粘土1 | オフセット解決（`rounds: 3` の開始位置） |
| C079 | 石車 | on_play（`remaining_even`） | 石1 | 同上 |
| A074 | 厩の木 | `after_stables_built` | 木1 | 厩建設イベントの site と、その時点での予約書き込み |
| A111 | 壁装飾人 | `after_room_construction` | 食料（重複全量） | 部屋建設 site と、`take_all_goods_from_round_space` の重複合算 |
| A120 | レンガ大工 | `after_renovation` | 粘土2 | 改築 site（`EventKind` 未定義）と、一度きり判定 |
| B125 | 借地農夫 | on_play（offset 1〜4） | 木/粘土/葦/石 各1 | 4つのオフセット別ペイロードと、`source: "card"` の回収 |
| B093 | 腹心の友 | on_play（+2/+3/+4） | 食料1＋Sow か柵の付与 | 現行 main では `Offsets([2,3,4])` と `RoundSpaceGrantedAction::Sow/Fence` で表現可能（基準 6650320 では不足） |
| B096 | 養樹園の指物師 | on_play（次の奇数2回） | 木1＋小進歩アクション | 現行 main では `NextOdd { count: 2 }` と `RoundSpaceGrantedAction::MinorImprovement` で表現可能（基準 6650320 では不足） |
| B119 | 杣人 | on_play（柵の本数ぶん） | 木1 | `PerFenceBuilt` で表現可能（要確認: 柵本数ぶんのオフセット） |

C074 / C077 / C079 / B125 は、**A019/B020 と同じ語彙の組み合わせ**で表現できる見込みが高い。
残りは `EventKind` の追加（`after_stables_built` / `after_room_construction` / `after_renovation`）か
アクション付与語彙を要するため、共通語彙の追加を要するため、仕組み単位のバッチとして起票する対象である
（`docs/agents/operations-policy.md` §2）。

## 5. 決定チャネルが必要なカード（dormant と同じ制約）

| ID | 名前 | 必要な決定 |
|---|---|---|
| C046 | マンドリン | 野菜1を払うか（任意）。さらに次の2ラウンドの食料配置 |
| C103 | 青果商 | 6種の交換から1つ選ぶ（任意） |
| E028 | しおり | 職業プレイのアクション付与を行うか（任意） |
| E088 | 柵作りの達人 | 木材を払って柵を建てるか（任意） |
| E102 | 獲得者 | 家の人数ぶんの食料を払うか、払う場合どの品を取るか |
| A022 | 電報 | 柵の本数ぶんのラウンドスペースへの人物マーカー配置 |
| B018 | 草地鍬 | ラウンドスペースへの畑配置と、開始時の耕作位置 |

## 6. `needs_resolution`（実装停止ゲート、12枚）

A089 厩設計士 / C111 小動物飼育員 / C118 木材集め / D091 鋤手 / E047 樹液採取器 / E056 ローマ土器 /
E111 世捨て人 / E119 土地相続人 / E120 くず回収者 / E126 収税官 / E162 起業家 / E168 見習い調教師

**`review.status == needs_resolution` は仕様が未確定であることを示す。推測で実装しない。**
なお E111 はコード上の定義（`StartRoundGainIfNoMinorPlayed`）が存在し、handler も動くが、
仕様側は `needs_resolution` のままである。実装と仕様の状態が食い違っているので、
どちらかに寄せる判断が要る（本書では変更しない）。

## 7. 集計

| 区分 | 枚数 |
|---|---:|
| 稼働（完全） | 9 |
| 稼働（部分：B114） | 1 |
| dormant（定義あり・発火せず） | 6 |
| 未実装（予約配置の基盤で表現可能な見込み） | 4 |
| 未実装（`EventKind`／アクション付与が必要） | 6 |
| 未実装（決定チャネルが必要） | 7 |
| `needs_resolution` で停止 | 12 |
| PR #505 で実装済み（未マージ） | 1（A081） |
| **合計** | **46** |

> E111 はコードが稼働しているが仕様が `needs_resolution` のため、§6 の12枚に含め、§2 の稼働表には含めていない。
> 内訳は重複させていない（D091 は `needs_resolution` にのみ数え、決定チャネル側には数えていない；E047 も同様）。

## 8. この棚卸しから言えること

- ラウンド開始時効果カードのうち、**main で実際に効果が出るのは 10枚（部分実装1枚を含む）**である。
  「14枚実装済み」は定義ベースの数であり、機能ベースではない。
- 残りのうち **4枚（C074/C077/C079/B125）は既存語彙の組み合わせで実装できる見込み**がある。
  カード単独 Issue ではなく、`rounds` オフセット解決を共通の仕組みとしてまとめる。
- **6枚は休眠**で、解除には round start の決定チャネルが要る。A081 の実装が round start の
  獲得・解放を扱えたのは、その効果が非任意（決定を要さない）だったためである。
  A081 の成功を、任意選択系 round start カードの実装可能根拠には使えない。
