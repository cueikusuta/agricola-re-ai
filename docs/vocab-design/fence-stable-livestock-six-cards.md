# 語彙設計：柵建設・厩・家畜収容関連6枚の共通基盤と選択経路

Issue #807 の6枚（`A083` 羊飼いの杖 / `A167` 種畜買い付け人 / `B149` 屋外飼育人 /
`C085` ねぐら作り / `E076` 材木の山 / `E090` 肥料収集家）を、仕様 JSON の語彙
（`data/bga-card-specs/<ID>.json`）、テスト契約（`data/bga-card-tests/<ID>.json`）、
Rust エンジン（`src/`）、語彙正本（`docs/bga-card-effect-vocabulary.md`）、
基本ルール仕様（`docs/base-rules-spec.md`）の間で一貫して表現するための設計書。

- **本書の範囲**: 設計と実測のみ。`src/`・`tests/`・`data/`・`schemas/`・`.github/workflows/` は
  変更しない。仕様 JSON の書き換えは、そのファイルを所有する進行中 PR（A167 は #975、
  E076 の `post_play` は #715 / #1144）と、後続の実装 PR に割り当てる。
- **正本の順序**: ルールは 2016 年改訂版 Lookout 公式ルール、基本設計は `docs/design.md`、
  運用規則は `AGENTS.md`。カード効果の要約は台帳 `card_text` と各仕様 JSON の
  `review.notes` の言い換えであり、公式原文・カード画像・原文データは含まない（`AGENTS.md` 6 項）。
- **基準コミット**: `main` = `f7c5676c47b6af2f8afe0c1302843c713dc638c3`
  （2026-12-13、PR #1141 マージ時点）。行番号はこの時点の実測値で、以後ずれるため
  括弧内のアンカー（関数名・フィールド名）で再探索する。

## 1. 実測方法

1. **対象カードの現状**: 6 枚の仕様 JSON・テスト契約・台帳行（`implementation_status`・`card_text`）を全文確認した。
2. **実装の判定**: 台帳の `implementation_status` は巻き戻り例があるため判定に使わず、
   `src/` 全体のカード ID リテラルと効果ハンドラの到達性で判定した。再現は `grep -rn '"A083"' src/` 等（付録 A）。
3. **語彙の実測**: 全 840 件の `data/bga-card-specs/*.json` を走査し、`trigger` ごとの件数、
   `after_fence_build` / `after_stable_built` / `breeding` の利用カード、建設系述語
   （`*_built_this_turn*`）の利用カードを抽出した（付録 A の 2 本目）。
4. **仕様の整合**: `tests/test_bga_card_vocabulary.py` の検査関数（`walk` / `is_prose` /
   `TOKEN_ALIASES`）をそのまま読み込み、仕様 JSON に適用して alias 残存を機械確認した（§5.3）。
5. **他 PR との衝突**: オープン PR 全件の変更ファイルを REST API で取得し、本設計が触れる
   `docs/` と 6 枚の `data/bga-card-specs|tests` の重複を実測した（§9）。

## 2. 全体サマリー

| ID | カード | 種別 | 人数適格 | 実装 | 仕様の状態 | 本設計での主要な欠落 |
|---|---|---|---|---|---|---|
| A083 | 羊飼いの杖 | 小進歩 | 2/3/4 | **なし** | `bga_checked`、未解決欄 0 | 柵建設イベントがエンジンに無い。「新規牧場」判定と牧場ごとの反復配置が未定義 |
| A167 | 種畜買い付け人 | 職業 | **4 のみ** | **なし** | `bga_checked`（**PR #975 が改稿中**） | 「同一手番の部屋＋厩」を数える状態が無い。材質→家畜の対応を部屋タイルから読めない |
| B149 | 屋外飼育人 | 職業 | **4 のみ** | **あり（本文と相違）** | `bga_checked`・`implemented` | 実装が「農場の厩を撤去」しており、本文の「個人ストックの厩3軒を除去」と一致しない。柵上限・動物の扱いも迂回 |
| C085 | ねぐら作り | 職業 | 2/3/4 | **なし** | `bga_checked`（タイミングを狭めている） | プレイ時限定の符号化。カード住居ラッチと、支払い可否を表す選択経路が未整備 |
| E076 | 材木の山 | 小進歩 | 不明 | **なし** | `bga_checked`、`post_play` は #715 / #1144 が担当 | 厩の撤去（農場→供給）操作と、撤去セル・動物・牧場容量の再調整を一体で扱う決定型が無い |
| E090 | 肥料収集家 | 職業 | 不明 | **なし** | `bga_checked` | 繁殖イベントのトリガーが無く、収穫中の任意支払いは `pause_permitted = false` の経路で表現できない |

進捗の要点：Issue #807 の最大の前提（「家畜収容基盤が未マージ」）は **PR #599 のマージで解消済み**である。
`src/card_animal_hold.rs`、`AnimalPlan::to_cards`、`AnimalLocation::Card`、`BirthDestination::Card`、
`FreeAction::PlaceWoodOnCard`、トランザクション境界の `enforce_capacity` が `main` に存在する。
したがって本 Issue の残作業は「収容基盤待ち」ではなく、**イベント・決定・台帳の3点の語彙不足**に絞られた。

## 3. 現状アーキテクチャ（実測）

### 3.1 イベントと発動サイト

- `EventKind`（`src/registry.rs:174`）は 12 種（`WorkerPlaced` が既定）。柵・厩・部屋・繁殖の
  専用イベントは存在しない。列挙子の追加は serde 安定性のため**末尾追加**が慣例。
- 柵・厩・部屋の建設はすべて**労働アクションの後処理チェーン**で完結する：
  `execute_work`（`Space::Fencing` → `src/engine.rs:2724`/`:2728`、`Space::FarmRedevelopment` →
  `:3162`/`:3181`、`Space::FarmExpansion` → `:2708`）→ `apply_post_work_card_effects`
  （`src/engine.rs:391`）→ `dispatch_after_worker_with_board_context_and_accumulations`
  （`src/engine.rs:483`）→ `PhaseTriggerData` の site は `EventKind::WorkerPlaced`。
- **手番前スナップショット**が既に配線されている：`src/engine.rs:1505` で
  `previous_player = players[player].clone()` を取り、`Some(previous.clone())` を
  `PhaseTriggerData.previous_player`（`src/card_events.rs:926`）へ渡す。
  既存の利用例は 2 つ：
  - 粘土建設の部屋数比較 `current.rooms() > prev.rooms()`（`src/card_events.rs:1687`）
  - A068 の柵本数比較 `player.fences.len() - previous.fences.len()`（`src/card_events/conditions.rs:40`、
    関数 `a068_fence_count_reaches_round`）。呼び出し側は `trigger.site == EventKind::WorkerPlaced`
    を要求する（fail closed）。
- `PhaseTriggerData`（`src/card_events.rs:918`）は **`Serialize` のみ派生**で、`Deserialize` は
  同ファイルの `Helper` 経由。フィールド追加時は `Helper` の読み取りも同時に更新が必要
  （`#[serde(default)]` を付ければ旧セーブは読める）。

### 3.2 決定プロトコル

- `PendingKind`（`src/pending.rs:136`）は 13 種、`Continuation`（`:118`）は
  `None` / `PostWork{..}` / `RoundSpace` の 3 種のみ。**収穫の途中で中断・再開する継続型は無い**。
- 型付き決定の先例：
  - `BuildStable { valid_sites, wood_cost, trigger_space }`（`src/pending.rs:192`、生成
    `src/card_events/worker.rs:985`、解決 `src/model.rs:3552`）。**空選択＝辞退**の意味論を持つのは
    `PlowFields`（`:203`、解決 `src/model.rs:3575`、`site_indices` 空＝辞退）。
  - `ChooseAnimalPlacement { .. }`（`src/pending.rs:183`/`:327`）は `AnimalPlan` をそのまま受け取る
    家畜配置の汎用型（C147）。
  - `default_resolution()`（`src/pending.rs:382`）は `BuildStable` / `PlowFields` /
    `ImprovementAction` / `BakeBread` / `AfterRenovationBuildStable` / `RoundSpace` /
    `BuildRooms` に既定値を持つ。**任意効果の既定は辞退**（B016 の先例、`:407`）。
- **プレイ時割り込みの壁**（#268 R2-P0-2）：`dispatch_play` は `pause_permitted = false`
  （`src/card_events/dispatch.rs:455`）で実行され、カードの Before フェイズで `Pending` を返すと
  `Err` になる（同 `:496`-`508`、メッセージ「play-time interrupt during a card's Before phase …」）。
  プレイ時の選択は **アクションデータ**（`Detail::PlayMinorChoice { card_id, option }`、
  `src/engine.rs:139`）として持たせるのが現行の唯一の安全な経路である。

### 3.3 収穫経路

- `Game::next_worker_or_round`（`src/engine.rs:2291`）→ `harvest()`（`src/harvest.rs:267`）。
- 収穫の内部順：畑フェイズ（`harvest_fields`、`src/harvest.rs:168`）→ 給餌
  （`feed_after_fields`）→ 繁殖の適用 `plan.apply(player)`（`:356`）→
  `award_animal_acquisition_bonuses`（`:362`）→ `dispatch_after_harvest_complete_with_accumulations`
  （`:380`、`pause_permitted = false` は `src/card_events/dispatch.rs:1778`）→
  `enforce_capacity` / `post_breeding_food`（`:403`）。
- 収穫中の任意選択は、**プレイヤーが提出する計画オブジェクトのフィールド**として表現する先例がある：
  `FeedingPlan::a118_wood_buys`（`src/harvest.rs:60`、上限検証 `:129`、実行 `:331`）。
  「プラン駆動・検証付き・決定を発生させない」方式で、ヘッドレス実行と再演を壊さない。

### 3.4 予算台帳・状態・ハッシュ

- 個人コマ上限：厩 4（`stable_site_available` が `stables_committed() < 4`、
  `src/engine/construction.rs:205`）、柵 15（`validate_player_state`、`src/model.rs:3901` の 15 本検査）。
  `stables_committed()`（`:712`）は**建てた厩＋ラウンドスペースで予約した厩**の合計、
  `occupied_stables()`（`:763`）は農場上の厩の実数。
- 「カード効果が予算を消費する」台帳の**未マージ先例**が PR #1138（A034 剪定ばさみ）にある：
  `Player::fences_paid` ＋`fence_budget_used()` ＋`pay_fence_material()`。
  `fences.len() + fences_paid <= 15` を単一ヘルパーに集約し、`serde(default, skip_serializing_if = 0)`
  と `PlayerHashMaterialV5` の同名 skip で **v5 のハッシュ値を不変**に保つ。
- v5 ハッシュ材は固定 7 項目（`PlayerHashMaterialV5`、`src/model.rs:1246`）。新規フィールドは
  serde 既定＋skip で束から外し、`integrity_hash`（`:1732`）側で担保するのが既存パターン
  （`bonus_points`、`field_goods_before_final_harvest`）。
- 牧場容量 `pasture_capacity`（`src/model.rs:821`）は
  `2 * 牧場セル数 × 2^(牧場内の厩数)` にカード補正を加える。`build_pastures`
  （`src/engine/fencing.rs:170`）は柵 15 上限（`:296`）、柵の撤去禁止（`:290`）、
  牧場容量超過の拒否（`:416`）、動物の保存（`:421`）を検査する。
  一方 `build_specified_pasture`（`:20`）は**合法性検査を持たない**（呼び出し側責任）。

### 3.5 カード登録と人数適格

- `new_mechanism_card_definitions(players)`（`src/cards/mod.rs:4831`）は
  `let no_2p = |id| players == 2 && matches!(id, "B149" | "C132")`（`:4849`）で 2 人戦のみ除外する。
  3 人除外の仕組みは無く、`verified_basic_card_set` 側で A145/A157 を個別 `filter` している
  （`:4985`）。**A167 は 2 人・3 人とも不可**なので、除外表を人数別に一般化する必要がある。
- 2 人プリセットの `content_hash` は固定値でアサートされている（`src/cards/mod.rs` の
  プリセットテスト）。カードを 1 枚追加するたびに再計測が要る。

## 4. 設計決定（共通基盤）

### D-1 柵・厩・部屋の「建設イベント」は手番前スナップショット差分で判定する

**決定**: 第 1 段階では `EventKind` を増やさない。建設イベントは
`EventKind::WorkerPlaced` サイトで、`PhaseTriggerData::previous_player` と現在状態の差分として評価する。
評価は**手番前スナップショット → 手番後状態**の 1 回だけ行い、サイト不一致（`site != WorkerPlaced`）および
スナップショット欠落時は**発動しない**（fail closed）。

- 根拠: (a) 柵・厩・部屋の建設は現状すべて労働アクション内で完結する（§3.1 の 4 経路で
  `build_pastures` / `build_room` / `build_stable` が呼ばれる）。(b) 同じ形の判定が A068
  （`src/card_events/conditions.rs:40`）と粘土建設（`src/card_events.rs:1687`）で既に本番稼働しており、
  セーブ・再演の経路も含めて検証済み。(c) `EventKind` の追加は「発火サイトの増設」を意味し、
  `dispatch.rs` の 10 か所以上に新しい `pause_permitted` 判断を要求するため、費用対効果が逆転する。
- 影響: 同一手番中に複数回「建設」しても、イベントは 1 回（手番単位）である。カード本文が
  「たびに」と言う場合でも、カード実装側が対象集合（新規牧場の本数など）を列挙して反復する（D-2）。
- 将来: カード効果による建設（`BuildFenceFreeFromCard`、B149 の印刷された牧場建設、
  B002 の無料単セル牧場）を「柵を建てる」に含めるかは **U-1** として未確定に置く。
  第 1 段階の実装はアクション由来の建設のみを対象とし、この限定を実装コメントと `review.notes` に明記する。

### D-2 「新規牧場」述語 `new_pasture_created{min_spaces}` の定義を 1 つに固定する

**決定**: 仕様語彙 `new_pasture_created`（A083 の `min_spaces: 4`、B124 の `min_spaces: 1`）は
次の式で評価する。

```
prev_cells = previous_player.pastures の全 cells の和集合
新規牧場    = current.pastures のうち、cells のすべてが prev_cells に含まれないもの
条件成立    = 新規牧場のうち cells.len() >= min_spaces を満たすものが 1 つ以上
```

- **分割・拡張を除外できる理由**: `build_pastures` は既存牧場の全セルが 1 つの領域に包含されるとき
  旧 `id` を引き継ぎ（`src/engine/fencing.rs` の id 決定部）、分割で生まれる新しい `id` の領域は
  **旧牧場のセルを含む**。拡張は `id` が変わらない。したがって
  「全セルが新規セル」＝印刷された「新たに作る」と一致し、`id` の新旧では判定しない。
- **反復**: 条件を満たす牧場が複数ある場合（A083 テスト `A083-boundary`：1 アクションで 4 マス牧場 2 つ）、
  効果は**牧場ごとに 1 回**適用する。仕様の `frequency: every_use` は
  「アクションごと 1 回」ではなく「対象ごと」に読む必要があるため、実装側で明示ループを持つ。
- **共有**: A083（4 マス）と B124（1 マス）は同一述語を共有する。B124 は未実装だが、
  実装時はこの式をそのまま使う。

### D-3 同一手番の建設カウンタ（A167）は同じスナップショット差分で数える

**決定**: A167 の `rooms_built_this_turn_at_least{n}` と `stables_built_this_turn_at_least{n}` は
D-1 と同じ材料で評価する。

```
rooms_built   = current.rooms()               - prev.rooms()
stables_built = current.occupied_stables()    - prev.occupied_stables()
```

- `rooms()` は `Tile::Room` の枚数（`src/model.rs:729`）、`occupied_stables()` は農場上の厩の実数
  （`:763`）である。**ラウンドスペースに予約した厩（`stables_committed()` の予約分）は含めない**
  （まだ建っていないため）。
- 「同じ手番」は 1 回の労働アクションに対応する。`Space::FarmExpansion` の
  `Detail::Build { rooms, stables }` は 1 アクションで両方を建てられる（`src/engine.rs:2708`-`2723`）ので、
  この経路だけで本文の条件を満たせる。
- **アクション種別でゲートしない**（`space == Some(FarmExpansion)` を要求しない）。カード効果で
  同じ手番中に部屋・厩が建つ場合も差分に現れるため、本文の「同じ手番中に」に素直に一致する。
  ただし「カード効果の建設を数えるか」は U-1 と同じ論点を含むため、**導出**として記録し、
  実装時に `review.notes` へ明記する。

### D-4 厩の予算は「農場の厩」と「ストックの厩」を分けて台帳化する

6 枚のうち 2 枚が厩の個数を動かすが、**方向が逆**である。1 つの台帳で兼用すると必ず壊れる。

| カード | 印刷された操作 | 変化する量 | 現在の実装 |
|---|---|---|---|
| B149 屋外飼育人 | **個人ストック**の厩 3 軒をゲームから除去（以後その厩は使えない） | 使える厩の総数 −3 | 農場の厩を 3 つ未構築に戻す（**本文と不一致**） |
| E076 材木の山 | **農場**の厩を最大 3 つ供給へ返す（1 つにつき木 3） | 農場の厩 −n、使える厩の総数 +n | 未実装 |

**決定**: 台帳を次の 3 量に分け、単一ヘルパーで不変条件を課す。

```
stables_committed()        = 農場の厩 + 予約済み厩            （既存）
stables_removed_from_stock = カード効果で永久に失ったストック厩 （新規・B149）
不変条件: stables_committed() + stables_removed_from_stock <= 4
```

- **B149 の修正方針**: 現行ハンドラ（`src/card_events.rs:1602` `handle_open_air_farmer`）は
  `occupied_stables() >= 3` を要求し、農場の `cell.stable = false` と `cell.stable_animal = None` を
  行う。これは (a) 本文の「ストックの厩」と異なり、(b) **厩にいた動物を消す**、(c) 柵内の厩を消すと
  牧場容量が縮んで容量超過を起こしうる、という 3 点で危険である。修正は
  `stables_removed_from_stock += 3`（上限検査つき）＋印刷された 2 木材の支払い＋2 セル牧場の建設へ置き換える。
  仕様 JSON の `remove_stables_from_stock{count: 3}` は既にこの意味であり、**実装側を仕様に合わせる**。
- **E076 の実装方針**: 農場の厩を選んで `cell.stable = false` にし、`cell.stable_animal` を空にし、
  1 つにつき木 3 を得る。**選んだ厩が牧場内なら `pasture_capacity` が下がる**ため、
  選択後に全牧場が容量内に収まることを検証し、収まらない選択は解決時に拒否する（fail closed。
  別の厩を選び直せるため、本文の「3 つまで」の自由度を損なわない）。
- **ハッシュ規約**: `stables_removed_from_stock` は `serde(default, skip_serializing_if = "…_is_zero")`
  とし、`PlayerHashMaterialV5` に同名 skip 付きで追加する（0 の状態は v5 バイト列と同一）。
  先例は `bonus_points`（`src/model.rs`）と、未マージだが PR #1138 の `fences_paid`。
- **柵側との対称性**: PR #1138 の `fences_paid`（支払った柵素材）と本項の
  `stables_removed_from_stock`（失った厩）は同じ「予算台帳」パターンである。
  `fences_paid` を再定義・複製しない（#1138 の `fence_budget_used()` を正とする）。

### D-5 収穫中の選択は「計画フィールド」で表し、決定型を増やさない（E090）

**決定**: 繁殖フェイズ連動の任意支払い（E090：子 2 頭以上で食料 1 → 畑 1）は、
`BreedingPlan`（`src/breeding.rs:38`）に検証付きフィールドを追加して表現する。

```
BreedingPlan {
    births, before_birth,
    #[serde(default)] e090_plows: u32,   // 0..=3、0 = 辞退
}
```

- **理由**: (a) 収穫は `next_worker_or_round` の内側で走り、`Continuation` に収穫用の再開型が無い
  （§3.2）。ここで `Pending` を返すと `pause_permitted = false`
  （`src/card_events/dispatch.rs:1778`）に阻まれて `Err` になる。(b) `FeedingPlan::a118_wood_buys`
  （`src/harvest.rs:60`、上限検証 `:129`、実行 `:331`）が「プラン駆動・検証付き・決定なし」の
  完成した先例であり、再演・保存・AI 観測の扱いがそのまま流用できる。(c) 人間用 UI でも
  「収穫計画を出す」という既存の操作単位に収まる。
- **検証**: 0..=3（1 収穫あたり最大 3 種の繁殖）に加え、各回について (i) 条件成立（子 2 頭以上）、
  (ii) 食料が足りる、(iii) 畑を置ける空きマスがある、を解決時に順に検査し、満たさない要求は
  `Err`（黙って減らさない）。
- **畑の配置**: `plow` / `plow_at`（`src/engine.rs:3421`/`:3429`）は非公開関数なので
  `pub(crate)` 化して再利用する。**隣接条件は Farmland と同じ**（既存の畑に隣接）を用いる。
  なお A018 の `PlowFields` 解決（`src/model.rs:3575`-`3599`）はタイルを直接書き換えており
  隣接検査を行っていない。E090 はこの経路を複製せず `plow_at` を使い、
  A018 側の統一は別 Issue（§8 の後続）に分離する。
- **代替案（不採用）**: 収穫中に本物の `PendingDecision` を出す案は `Continuation::Harvest` の新設と
  `harvest()` の再入可能化を要求するため、本設計では採らない（§7 U-9 に記録）。

### D-6 C085 はプレイ時限定ではなく「支払い成立時に住居化するラッチ」とし、起動窓は V10 待ち

**決定**: C085 の符号化は既存の `docs/vocab-design/housing-and-renovation-exceptions.md` の
D-2 / D-3 / D-4 を正とし、本節は C085 固有の 3 点だけを決める。

1. **ラッチの内容**: 支払いが成立した時点で `card_housing` 集合（D-4 の `BTreeSet<String>`）に
   `"C085"` を入れる。以後、家がレンガ／石である限り有効。**失効条件は設けない**
   （木の家へ戻る操作が存在しないため。A127 の期限失効とは別型）。
2. **タイミング**: 本文はプレイ時に限定していないため、**目標は「手番内の任意の時点で支払える」**。
   ただし `anytime` は語彙上のフリーアクション受付窓（V10 / 基盤 B5）が未定義で、
   `apply_free` にも受付窓の概念が無い（`src/engine.rs:1679` `apply_free` は受け付ける
   `FreeAction` を列挙するだけで、タイミングを検証しない）。したがって
   **V10/B5 の設計が入るまで `trigger: on_play` の現行符号化を「近似」として維持**し、
   仕様の `review.notes` に近似であることを明記する（近似を確定扱いしない）。
   なお C085 の仕様はビルダー（`scripts/build_bga_card_specs.py:1750`）が生成しており、
   再生成一致テストがあるため、変更はビルダー経由で行う。
3. **支払い可否の選択経路**: プレイ時に支払う／辞退する選択は、Before フェイズの `Pending` では
   表現できない（§3.2）。**`Detail::PlayMinorChoice` と同じ形の職業版**
   （例：`Detail::PlayOccupationOption { card_id, option }`）を新設し、選択をアクションデータとして
   受け取る。代替案（After フェイズへ移して pause で受ける）は `dispatch_play` の pause 契約
   （`pause_permitted = false`）を変更する必要があるため採らない。
4. **容量の数え方**: 定員は単一関数（`Player::housing_capacity()`、D-3）に集約し、
   `rooms() + extra_housing + homekeeper` を手書きしている 3 か所
   （`src/engine.rs:704`-`716`、`:3495` の `grow` ほか）を置き換える。
   `has_room_for_family_growth` という関数は存在しない（実測 0 件。Issue 本文の記述を訂正）。

### D-7 仕様語彙とエンジン評価式の対応表

実装 PR はこの表を唯一の対応表として使う（述語名・パラメータ名は仕様側の現行値を維持する）。

| 仕様の述語 / 数量源 | エンジンでの評価 | 数え方 | 使用カード |
|---|---|---|---|
| `new_pasture_created{min_spaces}` | D-2 の式 | 手番前スナップショット差分。分割・拡張は除外 | A083、B124 |
| `rooms_built_this_turn_at_least{n}` | `current.rooms() - prev.rooms() >= n` | 同上（`Tile::Room`） | A167 |
| `stables_built_this_turn_at_least{n}` | `current.occupied_stables() - prev.occupied_stables() >= n` | 同上 | A167 |
| `fences_built_this_event` | `current.fences.len() - prev.fences.len()` | 同上（A068 で実装済みの式） | A068、E108（未実装） |
| `offspring_at_least{n}` | `BreedingPlan.births.len() >= n` | 適用される出生計画の本数（全種合計） | E090 |
| （数量式）`return_stables{max_stables}` | 選択されたセル数 `n <= 3` に `gain_per_stable` を掛ける | 決定の解決値 | E076 |
| （数量式）`remove_stables_from_stock{count}` | `stables_removed_from_stock += 3` | 固定 3 | B149 |

`fences_built_this_event` は語彙未定義（E108 の `unresolved_fields` が明示）だが、式は A068 の
実装と同一なので、**語彙文書へ追加する候補**として本設計で確定形を与える（文書の変更は語彙担当 PR）。

### D-8 追加状態の封じ込め規約（すべての実装 PR に適用）

新規フィールド・新規列挙子を追加するときは次の 4 点を同時に満たす。

1. 新フィールドは `#[serde(default)]`＋（0/空で意味がないものは）`skip_serializing_if` を付ける。
2. v5 ハッシュ材（`PlayerHashMaterialV5`）へ入れる場合も**同じ skip** を付け、
   0/空の状態で保存・再生したハッシュが現行とバイト一致することをテストで固定する。
   入れるか外すかは「その値が将来の合法手を変えるか」で決める（変える＝入れる）。
3. `integrity_hash`（`src/model.rs:1732`）の経路が新フィールドを覆うことを確認する。
4. 新しい `PendingKind` / `PendingResolution` / `Detail` は列挙子の**末尾追加**とし、
   `default_resolution()`・`validate`・`validate_action`・再演の 4 経路に腕を追加する。

### D-9 人数適格の一般化（A167）

**決定**: `no_2p`（`src/cards/mod.rs:4849`）の個別クロージャを、**カード ID → 適格人数の表**へ一般化する。
最低限、A167（4 のみ）を 2 人・3 人で除外し、既存の B149/C132（2 人不可）と A145（3 人以上）/
A157（4 のみ）の扱いを 1 か所に寄せる。追加・除外のたびに 2 人プリセットの `content_hash` を
再計測する運用は維持する。

## 5. カード別詳細

### 5.1 A083 羊飼いの杖（小進歩・コスト木 1・0 点）

- **仕様**: `after_fence_build` ＋ 条件 `new_pasture_created{min_spaces: 4}` → 新規牧場へ羊 2 頭。
  `optional: false`、`decision_owner: none`、`snapshot: after_event`。テスト 3 件
  （4 マス→2 頭、2 マス→0、4 マス牧場 2 つ→各 2 頭）。
- **実装経路**: `CardEffect` の新変種（例 `AfterFenceBuildPlaceOnNewPasture { animal, amount, min_spaces }`）＋
  `EventKind::WorkerPlaced` への登録＋条件関数 D-2 ＋ ハンドラ。ハンドラは
  `PhaseTriggerData::previous_player` から新規牧場を列挙し、各牧場について
  `pasture_capacity` の範囲で家畜を置く。
- **配置の検証**: 新規牧場は（全セルが新規なので）既存の動物を含まないが、**未囲いの厩にいた動物**
  だけは `build_pastures` が牧場へ畳み込むため、新規牧場が別種の動物を持つ場合がありうる。
  その場合の扱いは **U-2**。
- **語彙**: 仕様の `kind: place_animals_on_fenced_pasture` は
  `docs/bga-card-effect-vocabulary.md:272` に既に記載がある（エンジン消費側だけが無い）。
  `destination: newly_fenced_pasture` はステップの対象を指す文字列として維持できる。

### 5.2 A167 種畜買い付け人（職業・コストなし・4 人専用）

- **仕様**: `after_worker_space` ＋ 条件 `rooms_built_this_turn_at_least{1}` かつ
  `stables_built_this_turn_at_least{1}` → 家の材質に応じて羊／猪／牛 1 頭
  （現行 JSON は `good: {op: table, args: ["house", {wood: sheep, clay: boar, stone: cattle}]}`）。
  テスト 3 件（木→羊、石→牛、部屋 0→0）。
- **実装経路**: D-3 の差分条件 ＋ 「家の材質 → 家畜」の表引き。**部屋タイルに材質フィールドは無い**
  （`Tile::Room` は無引数。`src/model.rs`）ため、材質は `Player::house` を読む。
  1 アクションで改築と部屋建設は併用できない（`Detail` の組合せ上）ので、手番後の `house` で一意に決まる。
- **人数適格**: D-9。2 人・3 人で登録しない。
- **PR #975 との関係（重要）**: #975 は A167 の仕様を `conditions: []` ＋
  `other{kind: "after_room_and_stable_gain_animal", clay: "wild_boar", …}` に改稿し、
  `implementation_status` を `implemented` に変えている。#975 は 2026-12-10 から
  `CONFLICTING` で、次の 3 点を解消する必要がある（本 PR は仕様を触らない）。
  1. `wild_boar` は廃止別名で、`tests/test_bga_card_vocabulary.py` の `TOKEN_ALIASES` が
     `boar` を要求する（本節の検証で機械確認済み：`('steps', 0, 'params', 'clay') = 'wild_boar'`）。
  2. 独自 `kind` は語彙文書に未記載であり、運用ルール 5 により `needs_resolution` が正しい。
     条件を消すと D-3 の判定式が仕様から読み取れなくなる。
  3. `implemented` は本設計の実装（`CardEffect` 新変種）より前に立てられている。

### 5.3 B149 屋外飼育人（職業・4 人専用・**実装済みだが本文と相違**）

- **仕様**: `on_play` で「個人ストックの厩 3 軒をゲームから除去」→ 木材 2 を支払い、
  農場 2 マスを囲む牧場 1 つを建設。テスト 1 件（`stables_removed_from_stock: 3`、`wood_spent: 2`、
  `pasture_built: 1`）。
- **現行実装**: `CardEffect::OpenAirFarmer`（`src/cards/mod.rs:865`）→
  `handle_open_air_farmer`（`src/card_events.rs:1602`）。`occupied_stables() < 3` なら `Err`、
  農場の厩を 3 つまで `stable = false`（`stable_animal = None` で**動物を消す**）、
  2 セル牧場を `build_specified_pasture`（`src/engine/fencing.rs:20`）で建設。
- **相違点（3 つ）**:
  1. 本文・仕様はストックの厩、実装は農場の厩。前者は「以後建てられる厩が減る」、後者は
     「いま建っている厩を壊す」で、対象も結果も別物。
  2. 農場の厩を消すと、その厩にいた動物が供給へ消える（本文に動物の移動は無い）。
  3. 柵内の厩を消すと `pasture_capacity` が半減し、容量超過を起こしうる。
- **決定**: D-4 の台帳へ置換する。`implemented` のまま維持せず、修正 PR で台帳と仕様の
  `implementation_status` を一度 `in_progress` 相当に戻してから再度 `implemented` にする
  （現行のままだと台帳が「本文どおり動く」と主張してしまう）。
- **その他**: 建設は `build_specified_pasture` を使うため、**柵 15 本の上限を通らない**
  （同関数は検査を持たない）。2 セル牧場は最大 6 セグメントで、既存柵が無い状態なら 15 以内だが、
  他カードで柵を使い切っている場合に 16 本目が入りうる。修正時に `fence_budget_used()`（#1138）と
  同じ上限検査を追加する。`format` 上の `post_play` は `played_area` で正しい（#715 の対象外）。

### 5.4 C085 ねぐら作り（職業・コストなし）

- **仕様**: `on_play`・条件 `house_is[clay, stone]`・任意支払い（穀物 1＋食料 2）→
  `modify_capacity{scope: card, person_capacity: 1}`。テスト 4 件（レンガ／石で成立、
  木の家で不成立、辞退で不成立）。
- **決定**: D-6。ラッチ＋単一の `housing_capacity()`＋職業版の選択 Detail。
  `scope: card` は「カード自体が住居」の意味で、`Player::extra_housing`（家全体 +1）とは別枠である
  （前者は部屋の有無と独立、後者は家に加算）。定員 1 は `FamilyGrowthWithRoom` 系のゲート
  （`src/engine.rs:704`-`716`、`:3495` の `grow`）にも効く必要がある。
- **テスト契約の含意**: `C085-declined` / `C085-wood-house` は「支払わない／条件不成立で 0」を
  要求しており、D-6 のラッチ方式でそのまま満たせる。`food_delta` は契約に無い（負の食料が
  問題化しないことを確認する意味では追加が望ましい。仕様変更はビルダー側の作業）。

### 5.5 E076 材木の山（小進歩・コストなし）

- **仕様**: `on_play`・任意・最大 3 軒の厩を農場から供給へ返し、1 軒につき木 3。
  テスト 2 件（2 軒→木 6・厩 0、5 軒中 4 軒指定→上限 3 で木 9・厩 2）。
- **決定**: D-4 の農場方向＋新しい決定型。形は `PlowFields`（`src/pending.rs:203`）に倣う。

```
PendingKind::ReturnStables { source_card: "E076", valid_sites: Vec<usize>, max: u32 }
PendingResolution::ReturnStables { site_indices: Vec<usize> }   // 空 = 辞退
default_resolution() = 空（辞退。B016 の先例に一致）
```

- **解決時の検査**: 各セルが `cell.stable` であること、重複しないこと、件数 ≤ `max`、
  撤去後の全牧場が容量内（D-4）。充足不能な要求は `Err`（状態を変えない）。
- **`post_play`**: 仕様は `left_neighbor_hand` だが #715 / #1144 が修正中で、本設計は関与しない。
  本設計の実装 PR は `post_play` の結論を待ってから着手する（どちらに転んでも E076 の効果自体は同じ）。
- **関連**: `src/cards/mod.rs:352` の「`build_free_single_cell_pasture` の逆」に相当する操作は
  まだ存在せず、`cell.stable = false` を書いている本番コードは B149 ハンドラだけである（実測）。

### 5.6 E090 肥料収集家（職業・コストなし）

- **仕様**: `breeding` ＋ `offspring_at_least{2}` → 任意で食料 1 を払い畑 1 を耕す。
  `frequency: always`、`decision_owner: owner`。テスト 3 件（2 頭→支払い成立、
  1 頭→不成立、`breed_2_offspring_again` と `pay_food_for_plow_twice` で 2 回）。
- **決定**: D-5 の `BreedingPlan::e090_plows`。`offspring_at_least` は「その収穫で適用される出生数」で数える。
  食料・空きマスは解決時に検査。
- **`frequency: always` と「たびに」の解釈（U-7）**: 1 収穫あたり何回まで認めるかは、
  「子 2 頭以上」を (a) その手番の繁殖フェイズ全体の出生数、(b) 種ごとの出生数、のどちらで数えるかで変わる。
  テスト `E090-multiple-breeding` は 2 回の支払いを含むが、2 回が同一収穫か 2 収穫かは
  ケースの記述からは判別できない。**未確定**として両案の影響を記録し、実装は (b)（種ごと、最大 3 回）を
  仮に採る場合は `review.notes` に明記する。

## 6. Issue #807 の「再開手順」への対応

| Issue #807 の項目 | 本設計での扱い |
|---|---|
| 1. 収容基盤の統合を待つ | **解消済み**（PR #599 マージ）。`src/card_animal_hold.rs` を正本とする |
| 2. B149 は別担当を優先 | #671 のマージで実装済み。ただし本設計で本文相違を検出（§5.3、修正タスクへ） |
| 3. C085 の任意起動タイミングと E076 の移動先を確定 | C085 は D-6 で「目標＝任意時点、当面は近似」、E076 の `post_play` は #715/#1144 に委譲（§5.5） |
| 4. プレイ時の決定中断再開・同一手番情報・牧場形成・出生イベントの設計 | D-1〜D-5 で決定。決定中断は「計画フィールド」方式（D-5）と「アクションデータ」方式（D-6-3）で回避 |
| 5. 統合後の基盤に 5 枚を実装し Rust シナリオを追加 | §7 の依存順で P0 → P1 に分割（本書では実装しない） |

## 7. 未確定事項（人間の判断が必要な点）

| # | 論点 | 選択肢 | 根拠の強さ | 影響 |
|---|---|---|---|---|
| U-1 | カード効果で作る牧場・建てる厩を「建設イベント」に含めるか（A083/B124/A068/E108/D089/A167） | (a) 労働アクション由来のみ対象（本設計の初期実装）／(b) すべて対象 | 印刷文は「柵を建てる」「牧場を作る」で、行為主体を区別しない。既存実装（A068）は (a) | カード効果由来の建設で発動しないカードが残る。B149 の牧場が A083 を誘発するかが変わる |
| U-2 | 新規牧場の効果で羊を置けない場合（容量不足・既存の別種動物）の処理 | (a) 収まる分だけ置き、余りは供給へ（決定的既定）／(b) プレイヤーが選ぶ／(c) 効果ごと不成立 | `docs/base-rules-spec.md` §15「繁殖後に置ききれない動物」が未確定。既存の `enforce_capacity` は (a) を採用 | A083・B124 の実装時に配置結果が変わる |
| U-3 | 部屋の材質をどう読むか（A167） | (a) 手番後の `Player::house`／(b) 建てた部屋の材質 | 部屋タイルに材質フィールドが無いため (b) は状態追加が必要。改築＋部屋建設の同時行動が無いので (a) で一意 | (b) を選ぶと `Tile` の拡張と v5 ハッシュ対応が増える |
| U-4 | 厩を撤去して牧場が容量超過になる場合（E076） | (a) その選択を拒否して選び直させる（本設計）／(b) 余剰動物を供給へ | 本文に動物の言及なし。(a) は状態を壊さず本文の自由度も保つ | (b) は動物が消える危険（B149 の現行実装と同型の欠陥） |
| U-5 | C085 を本当に「任意時点」にするか | (a) V10/B5 の受付窓を待って任意時点／(b) プレイ時のみで確定 | 台帳・第三者 wiki はプレイ時限定と書いていない。現行語彙に anytime の契約が無い | 実装時期と語彙文書の記述が変わる |
| U-6 | E090 の「子 2 頭以上」を種ごとか収穫全体か | (a) 収穫全体（最大 1 回）／(b) 種ごと（最大 3 回） | 印刷文は「子を 2 頭以上繁殖させるたびに」。テストは 2 回を許すが同一収穫か不明 | 1 収穫の最大耕起数（1 vs 3）と食料消費 |
| U-7 | E090 の耕起に Farmland の隣接条件を課すか | (a) 課す（`plow_at(p, i, true)`）／(b) 課さない（A018 と同様） | 付録の畑の項は隣接を要求するが、カード効果の耕起は別記述が無い。A018 実装は隣接を課していない | 畑の配置自由度と、A018 との不整合 |
| U-8 | A167 の材質が「部屋を建てた時点」か「効果解決時」か（改築を挟む場合） | (a) 効果解決時の `house`／(b) 建設時の `house` | 1 手番で改築と部屋建設は併用できないため実害が無い | 将来 `Detail` が拡張されたときに再検討 |

### 追記（Issue #3360 で解決）: E090 の U-6 / U-7

- **U-6 → (a) 収穫全体・最大 1 回**。1 収穫の繁殖フェーズは 1 回で、同種の家畜は 1 フェーズ 1 頭まで生まれるため、「子 2 頭以上」は種ごとではなくフェーズ全体の出生数で判定する。`E090_MAX_PLOWS_PER_HARVEST` は 1 に下げた（旧 3 は (b) 前提）。出典と解釈の記録は `data/bga-card-specs/E090.json` の `review.notes` を正とする（出典は非公式の二次資料のみで、2016 公式ルールは本件では再取得していない）。
- **U-7 → (a) 隣接を課す**。印刷文に「隣接しなくてよい」の記述がない（C017 とは異なる）ため、既存の畑に隣接させる（`plow_at(..., true)`）。
- 実装は `src/cards/per_card/e090.rs`（効果は空、効果は `BreedingPlan::e090_plows` が担う）。旧 `HardCluster2Card` 登録は `cluster_two_cards()` から外した。

## 8. 実装順序と依存（本 PR では実施しない）

**P0（共通基盤。1 つの PR にまとめるのが自然）**

1. 手番前スナップショット述語ヘルパー（`new_pastures`、`rooms_built`、`stables_built`、
   `fences_built`）を `src/card_events/conditions.rs` に追加し、A068 の式と共通化する。
2. 厩の予算台帳（D-4）＋ `ReturnStables` 決定型（`PendingKind`/`PendingResolution`/解決/`default_resolution`）。
3. `plow_at` の `pub(crate)` 化と `BreedingPlan::e090_plows`（検証つき）。
4. カード住居ラッチ＋`Player::housing_capacity()`（家・住居設計書 D-3/D-4 の続き）。

**P1（カード実装。依存順）**

| 順 | カード | 依存 |
|---|---|---|
| 1 | E076 | P0-2（決定型）＋ #715/#1144 の `post_play` 確定 |
| 2 | B149（修正） | P0-2（台帳）＋ 柵上限の検査追加 |
| 3 | A083 | P0-1（新規牧場述語）。B124 も同時に実装可能 |
| 4 | A167 | P0-1（建設カウンタ）＋ D-9（人数適格）＋ 2 人プリセット digest 再計測 |
| 5 | E090 | P0-3（計画フィールド）。U-6 の判断待ち |
| 6 | C085 | P0-4（ラッチ）。U-5 の判断待ち（近似実装は可能） |

**P2**: C085 の任意時点化（V10/B5 の後）、A018 `PlowFields` の `plow_at` 統一、
`fences_built_this_event` の語彙文書追記（E108 と同時）。

## 9. 他 Issue・他 PR との境界

- **#975（A167 の仕様改稿・`CONFLICTING`）**: 本設計は A167 の仕様を触らない。§5.2 の 3 点を #975 側で解消する。
- **#715 / #1144（小進歩 39〜42 枚の `post_play`）**: E076 の `post_play` は譲る。本設計の E076 実装 PR は確定後に着手。
- **#1138（A034 剪定ばさみ）**: `fences_paid` / `fence_budget_used()` / `AfterFenceBuildExchange` と
  「`WorkerPlaced` サイト＋手番前スナップショット」という判定方式を共有する。本設計は A034 の
  ファイル（`src/engine/fencing.rs` の柵上限の式、`src/registry.rs`、`src/policy.rs`、台帳）を触らない。
  A034 の柵イベントも U-1 の対象である。
- **#978（`after_room_construction` 系。A014/A093/A111/E049）**: 部屋建設イベントを専用に設ける案とは
  別方式（D-1 のスナップショット差分）。E049 は本 Issue の6枚に含まれない。
- **#583（柵・厩建設トリガー7枚）／#590（収穫・繁殖12枚）／#573（`on_play` 即時17枚）**:
  本設計の A083/B124・E090・E076/C085 と範囲が重なる。実装は上表の依存順で分割し、
  これらの Issue 側の記述を正として重複起票しない。
- **#874（E077/E089）**: E076/E090 を「基盤不足」として挙げている。#807 の本設計がその基盤設計を兼ねる。
- **#920（A083 の実装可能性調査・残 22 枚で実装可能 0）**: 本設計の D-1/D-2 で A083 の経路が具体化した。
- **#1145（B133・`docs/rule-decisions.md` を編集）／#1148（採点コンテキスト・`docs/vocab-design/` に新規ファイル）**:
  本 PR は `rule-decisions.md` の**末尾に追記**し、`docs/vocab-design/` には**別名の新規ファイル**を置くため、
  本文の同一行を奪い合わない。
- **`docs/vocab-design/housing-and-renovation-exceptions.md`**: C085 の符号化（D-2/D-3/D-4）の正本。
  本設計は C085 固有の 3 点だけを追加決定する。

## 10. 検証

本設計書の追加のみで、`src/`・`tests/`・`data/`・`schemas/` は無変更。

```bash
# 1) パイプラインゲート3本（CI の Pipeline Gates と同じ）
python3 scripts/validate_bga_card_specs.py
python3 scripts/card_verification_blockers.py
python3 scripts/validate_card_catalog.py --report /tmp/card-catalog-audit-report.json

# 2) 語彙の機械検査（alias 残存が無いこと）
python3 -m unittest discover -s tests -p test_bga_card_vocabulary.py -v

# 3) 6枚が実装されていないこと（B149 以外は 0 件）
grep -rn '"A083"\|"A167"\|"C085"\|"E076"\|"E090"' src/
grep -rn '"B149"' src/cards/mod.rs src/card_events.rs      # B149 のみ実装あり
```

結果：

- 1) `validate_bga_card_specs.py` = 終了コード 0（`errors: []`）、`card_verification_blockers.py` = 0
  （`problems: []`）、`validate_card_catalog.py` = 0（`error_count: 0`）。
- 2) 9 テストすべて OK。
- 3) A083/A167/C085/E076/E090 は `src/` に 0 件、B149 のみ `src/cards/mod.rs:4875` と
  `src/card_events.rs:1602` に存在（後述のとおり本文と相違）。
- 台帳と仕様の `implementation_status` は 6 枚とも一致（`check_bga_card_status_consistency.py` で
  `disagreements: 0`）。B149 は両方 `implemented` であり、本設計は**内容の相違**を指摘するものであって
  状態の不整合ではない（修正 PR で両方を戻す）。

## 11. 参照したファイル・典拠

- 仕様・契約: `data/bga-card-specs/{A083,A167,B149,C085,E076,E090,B124,D089,E108,A068}.json`、
  `data/bga-card-tests/{A083,A167,B149,C085,E076,E090}.json`、`data/bga-card-base-ledger.csv`（当該 6 行）。
- 語彙・設計: `docs/bga-card-effect-vocabulary.md`（`:23` の `anytime`、`:272` の
  `place_animals_on_fenced_pasture`、運用ルール 1-6）、`docs/vocab-design/housing-and-renovation-exceptions.md`
  （D-2/D-3/D-4）、`docs/needs-resolution-vocabulary-gap-summary.md`（V02/V05/V10）、
  `docs/base-rules-spec.md` §8/§9/§15、`docs/same-shape-remainder-ledger.md`（E076）、
  `docs/agents/card-worker.md`（レーンBの禁止事項＝本書の実装はレーンB対象外）。
- エンジン: `src/registry.rs`（`EventKind`）、`src/pending.rs`（`PendingKind`/`Continuation`/
  `default_resolution`）、`src/card_events.rs`（`PhaseTriggerData`、`handle_open_air_farmer`、
  粘土建設の部屋数比較）、`src/card_events/conditions.rs`（A068 の柵差分）、
  `src/card_events/dispatch.rs`（`dispatch_play` の `pause_permitted`）、
  `src/card_events/worker.rs`（`BuildStable` の生成）、`src/engine.rs`（`previous_player`、
  建設の 4 経路、`grow`、`plow`/`plow_at`、`apply_free`）、`src/engine/fencing.rs`
  （`build_specified_pasture`/`build_pastures`/上限・容量・動物保存の検査）、
  `src/engine/construction.rs`（`stable_site_available`）、`src/model.rs`（`Pasture`/`Tile`/
  `stables_committed`/`occupied_stables`/`pasture_capacity`/`validate_player_state`/
  `PlayerHashMaterialV5`/`integrity_hash`、`PlowFields` の解決）、`src/harvest.rs`（収穫の順序、
  `FeedingPlan::a118_wood_buys`）、`src/breeding.rs`（`BreedingPlan`）、`src/cards/mod.rs`
  （`new_mechanism_card_definitions`、`no_2p`、プリセット digest）、
  `scripts/build_bga_card_specs.py`（A167/C085 の生成元）。
- 官公典拠: 2016 年改訂版 Lookout 公式ルールブック／付録（URL は `docs/rule-decisions.md` の
  「出典一覧」に既出）。第三者 BGA 向け wiki は既に各仕様 JSON の `bga.references` に記録済みの
  URL を参照し、**本設計では新規に外部ページを取得していない**（`docs/card-text-transcription.md` の
  台帳 `card_text` 優先に従う）。
