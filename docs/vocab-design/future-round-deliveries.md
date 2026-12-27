# 語彙設計：未来ラウンドスペース予約配置と遅延受取（V09）

## 0. 対象範囲・基準・実測方法

- **対象テーマ**：V09（未来ラウンドスペースへの予約配置・遅延受取）。具体的には、(1) トリガー駆動の未来ラウンド配置（`after_worker_space` / `after_renovation` / `after_wood_gain` / `anytime` 等）、(2) 同一ラウンドへの複数回スタック（multi-use stacking）、(3) ラウンド14超過時の破棄規則（round-14 overflow discard rule）、(4) ラウンド開始時の回収セマンティクス（自動回収・選択アクション・左隣渡しカード・フェイズ順序）の語彙・エンジン契約・保存再演の設計。
- **基準コミット**：`origin/main` = `ceb1b80d2af28378ed3bdaa254c5d4071a36b315`（2026-12-14 時点で取得・確認）。作業ブランチ `docs/vocab-design-v09-future-rounds`。
- **変更範囲（本書）**：本ファイル（`docs/vocab-design/future-round-deliveries.md`）の新規追加のみ。既存ソースコード（`src/*.rs`）・`data/`・`docs/design.md`・`PROGRESS.md`・`docs/card-catalog-ae-audit.csv` は変更しない（§6 の次アクションは後続 PR の提案）。
- **対象外**：対戦 AI の探索・評価関数の設計（`src/policy.rs` は既存の詳細生成・価値見積もりの接続面のみ触れる）、および「カード上への品物蓄積」（V07・Issue #595 系統）と「井戸（Well）専用スケジュール」（`delayed_well`）の書き換え。
- **実測方法（再現手順）**：
  1. `data/bga-card-specs/*.json` 全840件を走査し、`place_on_round_spaces` / `round_space_has_placed_good` / `round_space_has_marker` / `take_all_goods_from_round_space` / `resources_by_round_offset` / `schedule_future_round` / `reveal_round_14` / `goods_on_upcoming_round_spaces` のいずれかを含むカード、および `docs/needs-resolution-vocabulary-gap-summary.md` の `V09_ROUND_RESERVATION` 25件＋`E047` を全件抽出した（計68件）。
  2. 実装有無は `data/bga-card-base-ledger.csv` の `implementation_status` ではなく、`src/**/*.rs` の本番コード（`#[cfg(test)]` 外）のカード ID 定義と、`src/model.rs` / `src/cards/mod.rs` / `src/card_events/` / `src/engine.rs` / `src/policy.rs` / `src/registry.rs` の配線を直接照合した。
  3. 検証ゲート（Python 3本）の結果は §7 に記録した。
- **典拠の限界**：リポジトリ内に Lookout 公式原文の転載はなく、仕様 JSON の `bga.references` は第三者 BGA wiki（日本語・英語）および Unofficial Compendium v4.1・公式 Rules/Appendix PDF への参照で構成される。本書はカード原文・画像を転載せず、要約・構造化・ファイル:行番号参照で述べる。未確定の規則解釈は §5 に「未確定」として残す。

## 1. 全体サマリー

### 1.1 核心対象（V09 ギャップ25件＋代表トリガー駆動カード `E047`）

`docs/needs-resolution-vocabulary-gap-summary.md` が `V09_ROUND_RESERVATION` に分類する **25件**（A帯1・B帯6・C帯4・D帯12・E帯2）と、トリガー駆動配置の代表例である **`E047`（樹液採取器）** の計 **26件** を核心対象として整理した。

| 分類軸 | 内訳（核心26件） |
|---|---|
| 発動契機（トリガー） | `on_play` 19件（A089, B014, B023, B044, B046, B065, C065, C078, C118, C166, D022, D040, D041, D044, D045, D067, D069, E119, E120）／`after_worker_space` 系 2件（B043, D147）／`after_renovation` 1件（D111）／`after_wood_gain` 1件（E047）／`anytime` 2件（D046, D106 ※D106仕様は暫定 `on_play` 表記で不整合あり）／特殊（R14早期公開）1件（B023 ※上記 `on_play` と重複計上のため実体26件） |
| スケジュール形 | 相対オフセット列 `offsets` 5件（A089, B044, C078, C166, D091 ※D069含む6件）／連続次Nラウンド `next_n` 6件（B046, C118, D046, D111, D147, E047）／固定残ラウンド `fixed_remaining` 3件（B014, C065, E119）／交互列 `alternating` 3件（D040, D041, E120）／動的カウント・式 4件（B065, D022, D044, D045）／指定集合から次N件 1件（D067）／トリガー別定数 1件（B043）／単発オフセット+2 1件（D106）／早期公開 1件（B023） |
| 配置物の種類 | 資源のみ 15件／資源＋家畜混在 3件（D040, D041, D147）／家畜のみ 1件（C166）／厩マーカー 1件（A089）／条件付き石部屋マーカー 1件（B014）／畑タイルマーカー 1件（D091）／一時人物マーカー 1件（D022）／任意購入付き野菜 1件（D069）／R14カード早期公開 1件（B023） |
| プレイ後移動先（`post_play`） | `played_area` 18件／`left_neighbor_hand`（左隣へ渡す）8件（D022, D040, D041, D044, D045, D046, D067, D069） |
| 仕様レビュー状態 | `bga_checked` 2件（A089, C166）／`needs_resolution` 24件（うち `effects: null` の未構造化 7件：D040, D041, D044, D045, D046, D067, D069） |
| 本番コード実装 | 核心26件はいずれも本番未実装（0件）。隣接する既存実装済みカードは §1.2 の12件 |

### 1.2 隣接対象（既存実装済み・他バッチのラウンドスペース配置カード 42件）

全840件走査で抽出した68件から核心26件を除いた **42件** は、既存 `place_on_round_spaces` 系または関連述語を使うカード群である。うち本番コードに定義があるのは **12件**（`src/cards/band_a.rs` の A019, A044, A045, A047, A069, A120、`src/cards/band_b.rs` の B020, B041, B047, B060, B066、`src/cards/band_d.rs` の D043）。

| 区分 | 代表カード | 本書との関係 |
|---|---|---|
| 実装済み `on_play` 配置（9件） | A019, A044, A047, A069, B020, B041, B066, D043（＋A045/A120は改築後） | 現行 `OnPlayPlaceOnRoundSpaces` / `StartRoundCollectOwnRoundSpace` / `OnPlayPlaceAlternatingPayloads` の基準実装。互換維持対象 |
| 実装済みトリガー駆動（3件） | A045, A120（`AfterRenovationPlaceOnRoundSpaces`）、B047, B060（労働スペース後） | A045/A120 は `once_per_game` 固定のため、複数回スタックする D111 へそのまま流用できない（F2） |
| 未実装トリガー駆動（7件） | A043, A046, A074, A111, C043, C045, E108（＋B069 anytime） | 本書 §4.3 の汎用トリガー駆動配置＋複数回スタック設計の直接の恩恵を受ける |
| 未実装 `remaining_even` / `remaining_odd` 等（10件） | C074, C079, D047, D057, E041, E044, E045, C047, E043, D120 等 | `RoundSpaceTargets` の残ラウンド系・動的カウント拡張（§4.2）で統合可能 |
| 関連参照・別機構（残余） | A022（電報・追加人物）、B106（`goods_on_upcoming_round_spaces` 判定）、A081系（カード上在庫 V07） | B106 はラウンド開始時の参照順序（§4.5）に影響。カード上在庫（V07）は別基盤であり混ぜない |

### 1.3 結論要旨

1. 本番エンジンには既に `Player::round_space_deliveries: BTreeMap<u8, Vec<RoundSpaceDelivery>>`（`src/model.rs:443`）、`RoundSpaceTargets` 8変種（`src/cards/mod.rs:1561-1581`）、`RoundSpacePayload` 6変種・`RoundSpaceAction` 4変種（`src/model.rs:481-523`）、およびラウンド開始時の `PendingKind::RoundSpace` キュー（`src/model.rs:2310-2342`）が実装されている。
2. しかし、(a) **トリガー駆動配置の汎用経路が無い**（`AfterRenovationPlaceOnRoundSpaces` は `once_per_game` かつ非木家条件に固定、労働スペース後・木材獲得後・厩/部屋/柵建設後・`anytime` は未統一）、(b) **左隣渡しカード（8件）の自動回収が `StartRoundCollectOwnRoundSpace` では発火しない**（カードが所有者の `played_area` から去るため、F1）、(c) **仕様 JSON の `amounts` が「各ラウンド1対1対応（B046）」と「単一ラウンドへの複数品物束（E119）」で多義的**（F4）、(d) **`overflow` に `discard` / `ignore` / `clamp_14` の表記揺れ**がある（F5）、という4つの構造ギャップが存在する。
3. 本書 §4 では、`place_on_round_spaces` の仕様 JSON 正規形を統一し、Rust 側では **(1) 既存の `round_space_deliveries` 台帳を正本として維持**しつつ、**(2) 自動回収をカード走査からプレイヤー台帳走査（ledger-driven）へ移行**し、**(3) トリガー駆動配置を共通のスケジュール解決＋スタック投入ヘルパーに集約**する設計を提案する。

## 2. 代表カード・パターン別の詳細分析

### 2.1 代表V09カード6件の対照表

| ID（種別） | 発動契機 | スケジュール | 配置物 | 14超過 | 回収方法・特記 | レビュー |
|---|---|---|---|---|---|---|
| **B044** ひな小屋（小進歩） | `on_play` | `offsets: [3, 4]` | 食料2×各R | `discard` | 自動回収。プレイ費用は OR コスト（木1/レンガ1、V08） | `needs_resolution` |
| **B046** 会館（小進歩） | `on_play` | `next_n: 5` | R+1〜4: 食料1、R+5: 石1（`amounts` 5要素） | `discard` | 自動回収。位置ズレ禁止（R11プレイ時はR12〜14の食料1のみ、石1は破棄）。OR コスト（V08） | `needs_resolution` |
| **C065** 穀物倉庫（小進歩） | `on_play` | `fixed_remaining: [8, 10, 12]` | 小麦1×各R | `discard` | 自動回収。現在ラウンドより大きい要素のみ配置（R8プレイ時は10, 12のみ）。OR コスト（V08） | `needs_resolution` |
| **D106** ウイスキー蒸留者（職業） | `anytime`（※仕様は暫定 `on_play`） | `offsets: [2]` | 食料4（コスト：小麦1支払） | `discard` | 自動回収。同ラウンド内で複数回発動可能→同一 R+2 に複数エントリがスタック（V10依存） | `needs_resolution` |
| **D147** 罠づくり（職業） | `after_worker_space`（`day_laborer`） | `next_n: 3`（現行仕様は独自 `resources_by_round_offset`） | R+1: 食料1、R+2: 食料1、R+3: 猪1 | `discard` | 自動回収。複数ラウンドで日雇い労働者を使うと重なった未来ラウンドにスタック。猪の収容/調理あり | `needs_resolution` |
| **E047** 樹液採取器（小進歩） | `after_wood_gain`（アクションスペースから木1+） | `rounds: 1`（`next_n: 1` / `offsets: [1]`） | 食料1 | `discard` | 自動回収。同ラウンドで木スペースを複数回使うと R+1 に複数個スタック。コスト表記未確定（V08） | `needs_resolution` |

### 2.2 `on_play` 固定・相対オフセット・残ラウンド型

- **B044（ひな小屋）**：`offsets: [3, 4]`、`good: food, amount: 2`、`overflow: discard`。R12 プレイ時は R15/R16 がともに14超で0件配置。現行の `RoundSpaceTargets::Offsets(vec![3, 4])` でそのまま表現可能であり、残ブロッカーは V08 OR コストとテスト配線。
- **B046（会館）**：`next_n: 5` と5要素の `amounts`（食料×4・石×1）。現行の `OnPlayPlaceOnRoundSpaces` は `payloads.len() == targets.len()` の1対1対応（`src/card_events/on_play.rs:738-748`）と `resolve()` の `Vec<Option<u8>>` による位置保持（`src/cards/mod.rs:1584-1587`）を備えているため、R10〜R13 プレイ時に R15 以降の石が前のラウンドへズレ込む事故は構造上起きない。
- **C065（穀物倉庫）**：`fixed_remaining: [8, 10, 12]`。現行 `RoundSpaceTargets::Absolute(vec![8, 10, 12])` が `round > current && round <= 14` でフィルタするため（`src/cards/mod.rs:1588-1601`）、既に仕様と一致している（B066 の `Absolute(vec![5, 8, 11, 14])` と同型）。
- **C078（ヒキガエル）・C118（木材集め）・C166（牛使い）**：それぞれ `offsets: [5, 7, 9, 11, 13]`（葦1）、`next_n: 5`（木1）、`offsets: [5, 8]`（牛1）。C078・C166 は `needs-resolution-vocabulary-gap-summary.md` 上の V09 単独ブロッカー2件であり、C166 は既に `bga_checked`（`overflow: "ignore"` 記載）。ただし C166 は家畜（牛）のラウンド開始時取得を伴う（§3.2 F7）。
- **E119（土地相続人）**：R4以前プレイ条件（`current_round_lte: 4`）で、R9 に「木4**かつ**レンガ4」を配置。現行 `E119.json` は `amounts: [{wood: 4}, {clay: 4}]` と `rounds: [9]` を組にしており、B046 の「ラウンドごとの並列リスト」と衝突する（F4）。単一ラウンドへの複数品物束は `bundle` または複数ステップへ分離する必要がある。

### 2.3 交互列・動的カウント・集合抽出型

- **D040（汚水溜め）・D041（馬力船）・E120（くず回収者）**：
  - E120 は `alternating_next_n`（`n: 6`、木1→レンガ1の反復、`played_area`）。
  - D040（レンガ1・猪1の交互）・D041（食料1・羊1の交互）は「**残り全ラウンド**」対象かつ `post_play: left_neighbor_hand`（現行仕様は `effects: null`）。現行 `OnPlayPlaceAlternatingPayloads`（B041用）はプレイヤーが開始品物を選ぶ4ラウンド固定型であり（`src/cards/mod.rs:1089-1093`）、固定開始順かつ残り全ラウンド／任意Nラウンドの交互列は未対応。
- **D044（森の井戸）・D045（羊の井戸）・B065（小麦貯蔵庫）**：
  - D044 はプレイ時の手元木材数、D045 は所有羊数と同数の連続する次ラウンド（最大R14、選択不可）へ食料1ずつ配置（いずれも `left_neighbor_hand`、`effects: null`）。現行 `RoundSpaceTargets::PerFenceBuilt`（A047用、`src/cards/mod.rs:1568`）と同系統だが、カウント源をハードコードせず動的式（`DynamicNextN`）に一般化すべきである。
  - B065 は支払った OR コストの資材（木/レンガ/石）に応じて次 2/3/4 ラウンドへ小麦1を配置（V08 支払選択の参照に依存）。
- **D067（刈り取りフック）**：固定集合 `{4, 7, 9, 11, 13, 14}` のうち「これから訪れる次の3ラウンド」へ自動で小麦1を配置（`left_neighbor_hand`、`effects: null`）。`Absolute` の全件配置ではなく「フィルタ後の先頭 `count` 件」を取る `NextNFromSet` が必要。

### 2.4 トリガー駆動配置と複数回スタック型

- **D147（罠づくり）**：`day_laborer` 使用のたびに R+1 食料1・R+2 食料1・R+3 猪1を配置。現行 `D147.json` は正規語彙 `place_on_round_spaces` を使わず、`trigger: on_action_use` ＋独自キー `resources_by_round_offset` で書かれている（正規化が必要）。R2 と R3 で連続して日雇い労働者を使うと、R4 には「R2由来の食料1」と「R3由来の食料1」が重なり、R5 には「R2由来の猪1」と「R3由来の食料1」が重なる。
- **B043（料理店）**：`grain_seeds` 使用で次3R、`vegetable_seeds` 使用で次2Rに食料1ずつ配置（`frequency: every_use`）。同一ゲーム内で複数回発動し、重なったラウンドでは食料が合算される。
- **D111（内装業者）**：`after_renovation`（`frequency: every_use`）で改築のたびに次6Rへ食料1ずつ配置。木→レンガ改築とレンガ→石改築の2回で重なったラウンドには食料2がスタックする。現行 `AfterRenovationPlaceOnRoundSpaces`（`src/card_events.rs:1848-1875`）は `card_uses_game >= 1` で1回打ち切りになっているため流用できない（F2）。
- **E047（樹液採取器）**：アクションスペースから木材を1以上得るたびに、次の1ラウンド（R+1）へ食料1を配置（`frequency: every_use`）。同じラウンド内に森林・雑木林など複数の木材アクションスペースを使用した場合、**同一ラウンド R+1 に対して同一カード E047 から複数の食料1がスタック**する。
- **隣接トリガー駆動カード**：A043/A074（厩建設後）、A111（部屋建設後、`take_all_goods_from_round_space` 明記）、C043（大進歩建設後）、C045/A046（特定スペース使用後）、E108（柵建設後・建設本数分の次ラウンド）も同一のトリガー駆動スタック機構に収まる。
- **回収側仕様の記述ゆれ（要注意）**：`D111.json`・`E047.json` の `round_start` 効果は `predicate: round_space_has_placed_good` ＋ `gain_resource(amount: 1)` と書かれているが、スタック時に1個しか取らないと誤りになる。A111 のように「当該ラウンドに積まれた**全エントリを回収・消費**する」意味論を正本としなければならない（§4.5）。

### 2.5 `anytime` フリーアクション駆動型

- **D106（ウイスキー蒸留者）**：`anytime`（いつでも）小麦1を支払って R+2 に食料4を配置（回数制限なし）。同一ラウンド内で小麦を3回払えば R+2 に食料4×3＝12がスタックする。**仕様不整合**：現行 `D106.json:42` は暫定的に `trigger: "on_play"` と `frequency: "once_per_play"` で書かれており、`notes` の「Anytime free action: pay 1 grain...」と矛盾する（F6）。配置スケジュール自体は V09 だが、発動窓とコスト支払いは V10（`anytime`）基盤の整備を待つ。
- **D046（ペレット圧縮機）**：各ラウンド1回までいつでも任意に葦1を支払い、次4Rに食料1ずつ配置（`left_neighbor_hand`、`effects: null`）。前ラウンドと現ラウンドで連続発動すれば重なった未来ラウンドにスタックする。
- **B069（陶工市・隣接）**：`anytime` でレンガを支払い R+2 へ配置する同型カード。

### 2.6 非資源マーカー・条件付きアクション・早期公開型

- **A089（厩設計士）**：`on_play` で `offsets: [3, 6, 9]` に厩マーカーを配置（`overflow: ignore`、Official Appendix p.2 準拠）。各開始時に無料で厩1を建設可能（任意、手番外）。現行エンジンの `RoundSpacePayload::Stable` ＋ `RoundSpaceAction::BuildStable`（`src/model.rs:491, 504`）と `stables_committed() >= 4` 制約（`src/model.rs:729, 845-853`）に一致する。
- **B014（鷹の塔）**：R7以前プレイで R12 に `stone_room_conditional` を配置。R12開始時に石の家なら無料で部屋1建設可、そうでなければ破棄。現行 `RoundSpacePayload::Room` ＋ `RoundSpaceAction::BuildRoom { required_house: Some(House::Stone) }`（`src/model.rs:493, 505-507`, `src/engine.rs:2407-2418`）がほぼ対応済み。
- **D091（鋤手）**：`offsets: [4, 7, 10]` に `field_tile` を配置。各開始時に「食料1を払って畑1を耕す」か「辞退」（いずれでもマーカー消費）。現行 `RoundSpacePayload::FieldTile` ＋ `RoundSpaceAction::Plow { food_cost: 1 }`（`src/model.rs:489, 508-510`, `src/engine.rs:2467-2471`）が対応済み。
- **D069（小温室）**：`offsets: [4, 7]` に野菜1を配置し、各開始時に「食料1を支払ってその野菜を購入できる（辞退可）」（`left_neighbor_hand`）。現行 `RoundSpaceAction` に「条件付き有償購入（`BuyPayload { cost }`）」変種が無く、未対応（F8）。
- **D022（労働許可証）**：`offset_expr`（`current_round + building_materials_count`）に `person_from_supply` を配置し、そのラウンドのみ使用可能な追加人物を得る。現行 `RoundSpaceTargets::ConstructionMaterialsInStock` と `Game::start_round` の actionless Marker 昇格により、対象ラウンド開始時に `work_quota` と `PublicState::temporary_workers`（`ReturnToSupply`）へ反映される（A022 電報と共通）。
- **B023（最終章）**：R13以前プレイで「ラウンド14のアクションスペースカードを早期公開し盤面へ追加」。未来ラウンドへの「配置・受取」ではなく、ラウンドデッキ（`hidden_round_deck`）の早期公開操作であり、`round_space_deliveries` 台帳とは別機構（§4.2 の境界分離対象、U7）。

## 3. 現行エンジン語彙の棚卸しと指摘

### 3.1 現行のデータ構造と実行経路

| 概念 | 現行表現 | 参照 |
|---|---|---|
| プレイヤー別予約台帳 | `Player::round_space_deliveries: BTreeMap<u8, Vec<RoundSpaceDelivery>>`（空時スキップ、`LOG_VERSION=5` `state_hash` 対象外） | `src/model.rs:429-443` |
| 台帳エントリ | `RoundSpaceDelivery { card_id: String, payload: RoundSpacePayload, action: Option<RoundSpaceAction> }` | `src/model.rs:527-538` |
| 配置物の型 | `RoundSpacePayload::{Animal, Good, FieldTile, Stable, Room, Marker}` | `src/model.rs:481-496` |
| ラウンド開始時アクション | `RoundSpaceAction::{BuildStable, BuildRoom { required_house }, Plow { food_cost }, ChooseAction { options }}` | `src/model.rs:503-523` |
| スケジュール登録ヘルパー | `schedule_round_space_delivery`（R0/R>14/0個を無視）、`reserve_round_space_delivery`（自ストック支払い）、`reserve_round_space_action`、`schedule_round_space_grant_action` | `src/model.rs:714-842` |
| ターゲット解決 | `RoundSpaceTargets::{Offsets, PerFenceBuilt, Absolute, ConstructionMaterialsInStock, ChooseOffsets, ChooseConsecutive, ChooseFutureOdd, NextOdd}`（`resolve()` が `Vec<Option<u8>>` で位置保持） | `src/cards/mod.rs:1561-1660` |
| 配置エフェクト（プレイ時） | `CardEffect::OnPlayPlaceOnRoundSpaces { targets, payloads, action, from_supply }`、`OnPlayPlaceAlternatingPayloads { rounds, first, second }` | `src/cards/mod.rs:1052-1093`、`src/card_events/on_play.rs:712-773` |
| 配置エフェクト（改築後） | `CardEffect::AfterRenovationPlaceOnRoundSpaces { good, amount, rounds }`（**`once_per_game`・非木家固定**） | `src/card_events.rs:1848-1875` |
| 自動回収経路 | `CardEffect::StartRoundCollectOwnRoundSpace`（`EventKind::RoundStart` で発火、`delivery.card_id == card_id && delivery.action.is_none()` を消費） | `src/cards/mod.rs:1082`、`src/card_events/round.rs:670-723` |
| アクション回収経路 | `Game::queue_due_round_space`（`start_round` 末尾で `start_player` 順に `PendingKind::RoundSpace` を起票）→ `execute_round_space_delivery` | `src/model.rs:2303, 2310-2342, 3485-3516`、`src/engine.rs:2400-2575` |
| 保存・再演検証 | `action.is_some()` エントリがある場合、`round_space_delivery_material()` と `pending` の再演一致を検証 | `src/model.rs:1929-1948, 2127-2143` |

### 3.2 指摘（F1〜F10）

- **F1 左隣渡しカードの自動回収が発火しない（致命的）**：自動回収（`handle_start_round_collect_own_round_space`、`src/card_events/round.rs:670-723`）は、`EventKind::RoundStart` で**所有者の `played_area` に残っているカード**の `CardEffect::StartRoundCollectOwnRoundSpace` を走査して起動する。しかし `D040, D041, D044, D045, D046, D067, D069, D022` の8件は `post_play: left_neighbor_hand` であり、配置したプレイヤーの場に残らない。このままでは自動回収が永遠に走らず、台帳にゴミが残る。対照的に `action.is_some()` 側は `queue_due_round_space` が `player.round_space_deliveries` を直接走査するため（`src/model.rs:2317-2324`）、場に残っていなくても動作する。両経路の設計が分裂している。
- **F2 `AfterRenovationPlaceOnRoundSpaces` が1回制限に固定**：`src/card_events.rs:1859-1862` が無条件で `card_uses_game >= 1` をチェックし、`ctx.player.house == House::Wood` を弾くため、A045/A120（`once_per_game`）専用になっており、D111（毎改築スタック）を表せない。
- **F3 トリガー駆動配置の共通語彙が欠如**：`after_worker_space`（B043, D147, A046, C045）、`after_wood_gain`（E047）、`after_stable_built`（A043, A074）、`after_room_construction`（A111）、`after_fence_build`（E108）、`major_improvement_built`（C043）、`anytime`（D106, D046, B069）から `round_space_deliveries` へ投入する共通設計が無く、カードごとの専用ハンドラ増殖を招いている。
- **F4 仕様 JSON の `amounts` が2通りの意味で衝突**：`B046.json` では `amounts`（5要素）が `next_n: 5` の各ラウンドに1対1で対応する「ラウンド列ペイロード」であるのに対し、`E119.json` では `amounts`（木4・レンガ4の2要素）が単一ラウンド `[9]` に対する「同時配置束（bundle）」として使われている。機械処理すると E119 のレンガ4が切り捨てられる危険がある。
- **F5 `overflow` 値の表記揺れと架空モード `clamp_14`**：`docs/bga-card-effect-vocabulary.md` の V09 表に `"overflow": "clamp_14"` が例示されているが、全840件の仕様 JSON に `clamp_14` を使うカードは1件も無い。一方、`A089`/`C166` は `"overflow": "ignore"`、`B044`/`B046`/`C065`/`C078`/`C118`/`D091`/`D106`/`D111`/`E119`/`E120` は `"overflow": "discard"` を使っており、同義の別表記が併存している。
- **F6 個別仕様の正規語彙からの逸脱**：`D106.json` は `anytime` なのに `trigger: "on_play"` で書かれており、`D147.json` は `place_on_round_spaces` ではなく独自キー `resources_by_round_offset` を使っている。また `D111.json`・`E047.json` の `round_start` 側は `gain_resource(amount: 1)` と書いており、スタック時の全量回収（`take_all`）と齟齬がある。
- **F7 ラウンド開始時の家畜取得が自動配置固定**：`handle_start_round_collect_own_round_space`（`src/card_events/round.rs:696-699`）および `execute_round_space_delivery`（`src/engine.rs:2428-2440`）は家畜到着時に `auto_animal_plan` を自動適用する。C166（牛）、D040（猪）、D041（羊）、D147（猪）で農場の空きが不足している場合や調理進歩で食料化したい場合にプレイヤーの選択権が失われる（U3）。
- **F8 未対応のペイロード・アクション・スケジュール変種**：
  - スケジュール：`Remaining`、`RemainingEven`、`RemainingOdd`、`NextNFromSet`（D067）、`DynamicNextN`（D044/D045/C047/E043/E108/B065）、固定開始順の `Alternating`（D040/D041/E120）。
  - アクション・ペイロード：有償購入（D069 `BuyPayload`）、単一ラウンド限定人物（D022 `TemporaryPerson`）、R14早期公開（B023、別機構）。
- **F9 保存検証の対象が `action.is_some()` のみに偏っている**：`src/model.rs:2130-2143` は `has_reservation_actions`（`action.is_some()` がある場合）だけ `round_space_delivery_material()` を再演照合する。`action: None` の自動回収配送（食料・資材・家畜）のみのセーブは、`state_hash`（V5）にも `has_reservation_actions` 照合にも入らないため、改ざん・バグ検出の穴になり得る（F9）。
- **F10 同一ラウンド内の複数配置における `from_supply` 超過時挙動**：`handle_on_play_place_on_round_spaces`（`src/card_events/on_play.rs:736-770`）は `targets.resolve()` 済みの有効ラウンドのみループするため R>14 分の支払いは起きないが、複数ラウンド分のストック予約途中で残高不足になった場合は `player.clone()` によるロールバックで全キャンセルされる。部分配置を許すカードがある場合は別契約が要る（U5）。

## 4. 設計案（提案）

### 4.1 仕様 JSON の正規語彙（`place_on_round_spaces` 統一契約）

`docs/bga-card-effect-vocabulary.md` の `operation: other` / `kind: place_on_round_spaces` を、全V09カード（`on_play`・トリガー駆動・`anytime` 共通）で以下の正規形へ統一することを提案する。

```text
operation: other
target: owner
params:
  kind: place_on_round_spaces
  schedule:
    mode: "offsets"               # offsets: [3, 4]（現在R + k）
        | "next_n"                # n: 5（現在R + 1..=n）
        | "fixed_remaining"       # rounds: [8, 10, 12]（現在R < r <= 14 の全件）
        | "next_n_from_set"       # rounds: [4, 7, 9, 11, 13, 14], n: 3（現在R < r <= 14 の先頭n件）
        | "remaining"             # 現在R+1 ..= 14 の全件
        | "remaining_even"        # 現在R+1 ..= 14 の偶数R全件
        | "remaining_odd"         # 現在R+1 ..= 14 の奇数R全件
        | "next_odd"              # count: 2（現在Rより後の奇数Rから先頭count件）
        | "dynamic_next_n"        # count_expr: <数量式>（現在R + 1..=count_expr）
        | "offset_expr"           # expr: <数量式>（単一の絶対/相対ラウンド算出、D022）
        | "choose_offsets"        # offsets, min, max（プレイ時選択）
        | "choose_consecutive"    # min, max（プレイ時選択）
        | "choose_future_odd"     # min, max（プレイ時選択）
    overflow: "discard"           # 既定かつ正本。>14 は生成せず破棄（"ignore" は旧別名として廃止、"clamp_14" は削除）

  # 配置物の指定（下記3形のいずれか1つを排他的に使用。F4 の多義性を解消）
  placement:
    mode: "uniform"               # 全ターゲットRに同一ペイロード（例: B044, C065, D111, E047）
    payload: <Payload>            # {kind:"good", good, amount} | {kind:"animal", animal, amount} | {kind:"marker", marker_kind}
  | mode: "per_round"             # ターゲット列と1対1対応（例: B046, D147）。>14 で落ちた位置の要素も対応して破棄
    payloads: [<Payload>, ...]
  | mode: "alternating"           # ターゲット列に沿って sequence を巡回反復（例: D040, D041, E120）
    sequence: [<Payload>, ...]
    choose_start: false           # true の場合のみ開始要素をプレイヤー選択（B041）
  | mode: "bundle"                # 各ターゲットRに複数ペイロードを同時配置（例: E119 の R9 に木4+レンガ4）
    items: [<Payload>, ...]

  # 任意：ラウンド開始時に自動回収ではなく選択アクションを伴う場合
  round_start_action: null        # 既定：自動回収（全量取得・原子的消費）
                    | {kind: "build_stable", wood_cost: 0}                      # A089
                    | {kind: "build_room", required_house: "stone", free: true} # B014
                    | {kind: "plow", food_cost: 1}                              # D091
                    | {kind: "buy_payload", cost: [{good: "food", amount: 1}]}  # D069
                    | {kind: "grant_temp_person", return_at_round_end: true}    # D022
                    | {kind: "choose_action", options: [...]}                   # B093/B096
  from_supply: false              # true の場合、配置時に所有者のストック/手元から差し引く
```

- **回収側（`round_start`）の正規化**：自動回収（`round_start_action: null`）は「未来ラウンドスペースへ置いた品物は、そのラウンド開始時に置いたプレイヤーが全量受け取る」というゲーム共通ルール（Official Appendix p.2）であるため、個別の `effects[1]` に `gain_resource(amount: 1)` を重複記述する必要はない。仕様 JSON に回収ステップを明示する場合も、必ず `take_all_goods_from_round_space`（`amount: "all"`, `consume_markers: true`）または暗黙回収（B044/B046/C065 の方式）へ統一し、スタック時の過少受取バグを防ぐ。
- **D147 / D106 / E119 の正規化方針**：D147 は `trigger: after_worker_space`＋`space: day_laborer`＋`next_n: 3`＋`per_round` に統一。D106 は `trigger: anytime`＋コスト支払い（`grain: 1`）＋`offsets: [2]` に修正。E119 は `fixed_remaining: [9]`＋`bundle: [wood 4, clay 4]` に分離。
- **B023（最終章）の分離**：`reveal_round_space_early` は未来ラウンド配送台帳に載せず、独立操作として維持する。

### 4.2 Rust 語彙・データモデルの拡張案

既存の `Player::round_space_deliveries`・`RoundSpaceTargets`・`CardEffect::OnPlayPlaceOnRoundSpaces` は保存形式互換（`LOG_VERSION=5` および `CardSet::content_hash` 維持）のため破壊変更せず、**末尾追加＋共通ヘルパー集約**を採る。

| 案 | 内容 | 長所 | 短所 |
|---|---|---|---|
| A 既存変種の置換 | `OnPlayPlaceOnRoundSpaces` と `AfterRenovationPlaceOnRoundSpaces` を単一の汎用 `TriggerPlaceOnRoundSpaces` に統合置換 | 変種数が減る | 既存 serde 表現・`CardSet::content_hash`・保存データの互換を壊す |
| **B 既存据置き＋共通スケジュール仕様＋汎用トリガー変種の末尾追加（推奨）** | 既存変種は据置き、`RoundSpaceTargets` / `RoundSpacePayload` / `RoundSpaceAction` の末尾に不足変種を追加。配置処理を単一の純粋関数 `apply_round_space_placement(...)` へ集約し、トリガー別変種から共用する | 既存保存・リプレイハッシュを1バイトも壊さない（`src/cards/mod.rs` の末尾追加慣行に一致）。新規カードも既存カードも同じ配置規則を通る | 移行期間中は旧変種と新変種が併存する（内部で同一ヘルパーへ委譲して吸収） |

#### 拡張型の素案（案B）

```rust
// 1. RoundSpaceTargets の末尾追加（src/cards/mod.rs）
pub enum RoundSpaceTargets {
    // 既存8変種（Offsets, PerFenceBuilt, Absolute, ConstructionMaterialsInStock,
    // ChooseOffsets, ChooseConsecutive, ChooseFutureOdd, NextOdd）は据置き
    Remaining,
    RemainingEven,
    RemainingOdd,
    NextNFromSet { rounds: Vec<u8>, count: u8 },
    DynamicNextN(RoundCountSource), // WoodInStock(D044), SheepOwned(D045), SownFields(C047), FencesBuiltThisEvent(E108), ...
}

// 2. ペイロード展開パターンの明示化
pub enum RoundSpacePlacementPattern {
    Uniform(RoundSpacePayload),
    PerRound(Vec<RoundSpacePayload>),
    Alternating(Vec<RoundSpacePayload>), // D040/D041/E120 の固定順反復
    Bundle(Vec<RoundSpacePayload>),      // E119 の同R複数配置
}

// 3. RoundSpaceAction の末尾追加（src/model.rs）
pub enum RoundSpaceAction {
    // 既存4変種（BuildStable, BuildRoom, Plow, ChooseAction）は据置き
    BuyPayload { cost: Vec<(Good, u32)> }, // D069: 支払えば payload を獲得、辞退なら破棄
    GrantTemporaryPerson,                  // D022: 当該ラウンド限定の使用可能人物（U6確認後）
}

// 4. トリガー駆動配置の共通スペックと CardEffect 末尾追加
pub struct RoundSpacePlacementSpec {
    pub targets: RoundSpaceTargets,
    pub pattern: RoundSpacePlacementPattern,
    pub action: Option<RoundSpaceAction>,
    pub from_supply: bool,
    pub once_per_game: bool, // false で複数回スタック許可（D111/B043/D147/E047）
}

// CardEffect 末尾追加例：
// - AfterWorkerPlaceOnRoundSpaces { space: SpaceSelector, spec: RoundSpacePlacementSpec }
// - AfterRenovationPlaceOnRoundSpacesSpec { require_non_wood: bool, spec: RoundSpacePlacementSpec }
// - AfterGoodGainPlaceOnRoundSpaces { good: Good, min_amount: u32, from_action_space_only: bool, spec: RoundSpacePlacementSpec }
// - AfterBuildPlaceOnRoundSpaces { kind: BuildEventKind, spec: RoundSpacePlacementSpec } // 厩/部屋/柵/大進歩
```

- **共通配置ヘルパー `apply_round_space_placement`**：
  1. `once_per_game` かつ `card_uses_game[card_id] >= 1` なら即リターン。
  2. `targets.resolve(current_round, player)` で `Vec<Option<u8>>` を得る（`<= current_round` または `> 14` は必ず `None`）。
  3. `pattern` に従って `(index, Option<u8>)` を展開する：
     - `Uniform(p)`：`Some(r)` ごとに `p` を1件投入。
     - `PerRound(ps)`：`ps.get(index)` を対応付け、`None`（R>14）の要素は**位置を詰めずに破棄**。
     - `Alternating(seq)`：`seq[index % seq.len()]` を対応付け（`None` は破棄。`index` は `0, 1, 2, ...` の連番）。
     - `Bundle(items)`：`Some(r)` ごとに `items` の全要素を順に投入。
  4. `from_supply == true` の場合はクローンした `Player` に対して全件を原子的に予約し、不足時は状態を変更せずエラー返却。

### 4.3 トリガー駆動配置と複数回スタック（Multi-Use Stacking）の不変条件

1. **イベント単位の独立投入**：トリガーが1回発火するたびに、`apply_round_space_placement` は新しい `RoundSpaceDelivery` エントリを `player.round_space_deliveries.entry(round).or_default().push(...)` で末尾に追加する。既存エントリを上書き・重複排除しない。
2. **同一ラウンド・同一カードからの複数スタックを正式サポート**：
   - 例1（複数ラウンドにわたる重複）：`D111` で R5 改築（R6〜11に食料1）＋ R8 改築（R9〜14に食料1）→ R9〜11 には `D111` 由来の食料1エントリが2件並び、各開始時に食料2を得る。
   - 例2（同一ラウンド内の複数発火）：`E047` で R3 に森林と雑木林の両方を使用 → R4 には `E047` 由来の食料1エントリが2件並び、R4 開始時に食料2を得る。
   - 例3（`anytime` の連続発動）：`D106` で R4 に小麦を3回支払う → R6 に `D106` 由来の食料4エントリが3件並び、R6 開始時に食料12を得る。
   - 例4（異種ペイロードの混在スタック）：`D147` で R2 と R3 に日雇い労働者を使用 → R5 に `D147` 由来の「猪1（R2分）」と「食料1（R3分）」が並び、R5 開始時に両方を得る。
3. **所有者分離（Per-Owner Isolation）**：配送台帳は `Player` 構造体に紐づくため、他プレイヤーのカードが同じラウンドに配置しても混ざらない。さらに左隣渡しカード（`D040, D041, D044, D045, D046, D067, D069, D022`）が後続ラウンドで左隣プレイヤーによってプレイされても、それぞれの配送は**配置した本人の `Player::round_space_deliveries`** に記録されるため、衝突・奪取は一切起きない。
4. **上限保護（イベント暴走・資源制限）**：
   - 厩マーカー（`RoundSpacePayload::Stable`）は配置時に `stables_committed() >= 4` を検証する（現行 `src/model.rs:729` を継承。上限到達時は配置不可／破棄、U4）。
   - `amount == 0` の品物・家畜は投入しない（現行 `src/model.rs:723-728` を継承）。

### 4.4 ラウンド14超過破棄規則（Round-14 Overflow Discard Rule）

Official Revised Edition Rules p.6（全14ラウンド）および Official Appendix p.2（Well の記述）に基づき、以下の不変条件をエンジン全域で強制する。

1. **有効範囲は厳密に `current_round < r <= 14`**：現在ラウンド以前（`r <= current_round`）および最終ラウンド超過（`r > 14`）のターゲットは**一切台帳へ書き込まない**（ラウンド15以降を生成しない、R14 へ丸めない、エラーにしない）。
2. **並列ペイロード（`PerRound`）の位置保持**：`B046`（R+1..4食料・R+5石）や `D147`（R+1食料・R+2食料・R+3猪）を R12 や R13 で発動した場合、R15 以降に対応する要素（石や猪）はそのまま破棄され、R14 に繰り上がったりズレ込んだりしてはならない。`RoundSpaceTargets::resolve` が返す `Vec<Option<u8>>` のインデックス対応（`src/cards/mod.rs:1584-1587`）を全パターンで維持する。
3. **交互列（`Alternating`）の開始位相**：R11 で `E120`（木・レンガ交互6R）をプレイした場合、R12=木、R13=レンガ、R14=木となり、R15〜R17 の3件は破棄される。位相は常に先頭（index 0）から割り当てる。
4. **0件配置は合法（エラーにしない）**：R14 で `B044`（+3/+4）や `E047`（+1）や `D147`（+1/+2/+3）を発動しても、カードプレイやアクション自体は合法であり、0件配置として正常終了する（ただし `from_supply: true` や `anytime` 支払い付きカードで0件しか置けない場合に支払いが合法かは U5 で確認）。
5. **仕様語彙の正規化**：`overflow` の正本値は `"discard"` のみとする。`"ignore"` は廃止して `"discard"` に統一し、根拠カードが存在しない `"clamp_14"` は語彙表から削除する（U1）。

### 4.5 ラウンド開始時回収セマンティクス（Round-Start Collection Semantics）

#### ラウンド開始フェイズ（`Game::start_round`）の確定順序

現行 `src/model.rs:2159-2305` の構造を活かしつつ、左隣渡しカード問題（F1）を解消するため、以下の順序を正本として提案する。

```text
1. ラウンド進行：round += 1、新ラウンドカード公開、used クリア、累積スペース補充
2. ラウンド開始時・自動回収（台帳駆動：ledger-driven）：
   全プレイヤー（start_player 順）について、player.round_space_deliveries[round] のうち
   action.is_none() の全エントリを原子的（一括）に取り出して適用・消費する。
   ※ カードが played_area に残っているかを問わない（左隣渡しカード D040/D041/D044/D045/D067 を救済）。
   ※ 既存の StartRoundCollectOwnRoundSpace は、台帳駆動回収に一本化した後は二重回収防止のため no-op（互換残置）とする。
3. 井戸の遅延食料（delayed_well）の回収（既存処理）
4. ラウンド開始時カード効果（EventKind::RoundStart）の発火：
   B106 等の条件判定カード。ステップ2で round 分を回収済みだが、B106 が参照する
   「開始前のラウンドスペース（upcoming）」は strictly > round であるため、ステップ2と4の前後関係に依存せず一貫する。
5. ラウンド開始時・選択アクション付き予約の起票（queue_due_round_space）：
   start_player 順に、player.round_space_deliveries[round] に残った action.is_some() エントリを
   PendingKind::RoundSpace として起票。同一プレイヤーに複数件ある場合、本人が解決順を選択可能（既存仕様維持）。
   全プレイヤーの全予約が消費されるまで労働フェイズへ進まない。
```

#### 回収時の個別不変条件

- **原子的消費と非重複**：自動回収エントリは `round_space_deliveries` から取り出した瞬間に消費され、同一ラウンドで2回回収されることはない。アクション付きエントリも `resolve_pending` で1件ずつ取り出してから実行される（`src/model.rs:3507-3515`）。
- **辞退・条件不成立時の消費**：`B014`（石の家でない）、`D091`（食料1を払わず辞退）、`D069`（食料1を払わず辞退）、`A089`（厩建設を辞退／空きマス無し）のいずれでも、マーカーは当該ラウンド開始時に消費され、次ラウンドへ繰り越さない（Official Appendix および各仕様 JSON 準拠）。
- **「手番外」の扱い**：A089 の厩建設や D091 の畑耕作などラウンド開始時アクションは、労働フェイズの「自分の手番（on your turn）」ではない（Compendium v4.1 A089 裁定）。したがって `stables_built_on_own_turn` 等の「自分の手番中」限定トリガーを発火させない（U8）。
- **左隣渡し後の再プレイ**：左隣へ渡されたカード（例：`D044`）を別プレイヤーがプレイしても、各プレイヤーは独立した `Player::round_space_deliveries` を持つため、先に配置したプレイヤーの配送と後に配置したプレイヤーの配送は完全に分離される。

### 4.6 保管・再演・観測・ポリシー接続

- **保存・再演とハッシュ整合（F9 解消）**：`LOG_VERSION=5` の `state_hash` 互換を守るため `round_space_deliveries` 自体は引き続き `PlayerHashMaterialV5` 外・空時スキップとするが、ロード時の再演照合（`src/model.rs:2127-2143`）の対象条件を `has_reservation_actions`（`action.is_some()` 限定）から `has_any_round_space_deliveries`（`!p.round_space_deliveries.is_empty()`）へ広げることを提案する。これにより、自動回収のみの配送でもセーブ改ざん・再演乖離を確実に検出できる。
- **公開情報と観測（`Observation`）**：未来ラウンドスペース上の品物・マーカーは盤面上の公開情報である。既存の `round_space_deliveries` は `PublicState` 配下の `Player` に格納されているため、そのまま公開観測に含まれる。
- **ポリシー・UI 接続**：`src/policy.rs:330-390` の選択候補生成と `src/policy.rs:1264-1302` の価値見積もりは、新設する `RoundSpaceTargets` / `RoundSpacePlacementPattern` を網羅的にマッチするよう拡張する（探索・評価アルゴリズム自体は変更しない）。

## 5. 未確定事項（人間判断が必要）

以下は本書で確定せず、人間判断・公式照合に委ねる。

| ID | 論点 | 選択肢 | 根拠の強さ | 影響 |
|---|---|---|---|---|
| U1 | `overflow: "clamp_14"` の要否 | (a) 全カード `discard` のみとし `clamp_14` を語彙表から削除・`ignore` を `discard` へ統一 (b) 特定カードのために `clamp_14` を残す | 全840件の実測で `clamp_14` 使用0件。Official Rules p.6 / Appendix p.2 も (a) を支持 | 語彙表・スキーマ検証の単純化 |
| U2 | 自動回収の台帳駆動（ledger-driven）一本化 | (a) `start_round` で `action.is_none()` を一括自動回収し、`StartRoundCollectOwnRoundSpace` を互換 no-op 化 (b) 左隣渡しカードのみ別経路で回収 | 現行 `action.is_some()` 側が既に台帳駆動であり、(a) が設計を一本化でき左隣渡し8件（F1）も一挙に解決 | `src/model.rs`・`src/card_events/round.rs` の回収構造 |
| U3 | ラウンド開始時の家畜到着における配置・調理選択 | (a) 現行どおり `auto_animal_plan` で自動配置（収容不可分は破棄） (b) 収容余地が曖昧／調理進歩所有時は `PendingKind::RoundSpace` 等で配置・調理を選択可能にする | 現行本番は (a)。公式ルール上は到着時の牧場再配置・調理選択が許されるため (b) が厳密 | C166, D040, D041, D147 の合法手と UI/Pending 設計 |
| U4 | 厩マーカー配置時の4棟上限チェック時点（A089） | (a) 配置時に `stables_committed() >= 4` なら配置しない（現行 `src/model.rs:729`） (b) マーカー自体は配置し、建設時に4棟上限を判定 | 現行コードは (a)（手元から厩コマを置く物理モデルに忠実）。A089 仕様は `stable_marker` と記述し公式原文の「自分のストックから置くか」未照合 | A089 のプレイ時に既に厩を建てている場合の配置数 |
| U5 | 0件配置となる R13/R14 での有償発動（D106 / D046 等） | (a) R13/R14 でも資源を払って0件配置する手を合法とする (b) 配置先が1つも無い場合は発動自体を非合法とする | 公式・BGA 挙動未確認 | `anytime` 起動の合法性判定（D106, D046） |
| U6 | D022（労働許可証）の一時人物のルール細部 | (a) 供給から1人を追加し、そのラウンドの労働フェイズのみ使用可・帰宅時に供給へ返却（給餌対象か否かも要確認） (b) 既存の `A022` 電報と共通の一時人物機構にする | D022 仕様メモは「そのラウンドのみ使用可」とあるが、収穫ラウンド時の食料供給要否と A022 との異同が未確認 | D022 の `GrantTemporaryPerson` 実装と収穫給餌計算 |
| U7 | B023（最終章）の R14 早期公開の扱い | (a) V09 配送台帳とは別機構（`hidden_round_deck` から R14 カードを取り出して公開スペースへ追加、R14 開始時は重複公開しない）として別設計 (b) 特殊マーカーとして扱う | B023 の効果は「未来ラウンドへの品物配置」ではなく「アクションスペースの早期公開」であり (a) が自然 | `Game::start_round` のデッキ進行（`hidden_round_deck.pop()`）と公開順 |
| U8 | ラウンド開始時アクションが通常トリガーを発火するか | (a) ラウンド開始時の厩建設（A089）・畑耕作（D091）・部屋建設（B014）は「手番外」として `after_stable_built` / `after_field_plowed` 等のうち「自分の手番」条件付きトリガーを発火しない (b) 通常の建設イベントと同様に全トリガーを発火する | Compendium v4.1 は A089 について「not built on your turn」と明記。他カード（D091/B014）の個別裁定は未照合 | `execute_round_space_delivery` からのイベント発火有無 |
| U9 | `E047`（樹液採取器）の「アクションスペースから木材獲得」の範囲 | (a) 累積・非累積を問わず、人物を置いたアクションスペースの通常効果で木1+を得たときのみ発火 (b) カード効果や付与アクション経由の木材獲得も含む | `E047.json` の notes は「from an action space」、steps は `trigger: after_wood_gain` と広めに書かれており粒度差がある | `AfterGoodGainPlaceOnRoundSpaces` の `from_action_space_only` フラグ |
| U10 | `B106`（清廉潔白な人）の `goods_on_upcoming_round_spaces` 判定対象 | (a) `round_space_deliveries` の `round > current` に品物（`Good` / `Animal`）または任意マーカーがあること (b) 資源（`Good`）のみを対象とし、厩・畑・部屋マーカーは含めない | B106 現行実装の検査範囲と公式原文の「品物（goods）」定義の照合が必要 | マーカー系カード（A089/B014/D091）と B106 の相互作用 |

## 6. 優先度別次アクション（後続 PR の提案）

### P0 — 人間判断・仕様正規化（実装の前提）

1. U1（`overflow: "discard"` 統一・`clamp_14` 削除）、U2（自動回収の台帳駆動一本化）、U3（家畜到着時の選択可否）を確定する。
2. `docs/bga-card-effect-vocabulary.md` の V09 節に §4.1 の正規形（`placement: uniform / per_round / alternating / bundle`、`next_n_from_set`、`dynamic_next_n`、`overflow: "discard"` 統一）を反映する。
3. 仕様 JSON の不整合を修正する：`D106.json`（`trigger: anytime` へ修正＋小麦1コスト明記）、`D147.json`（`place_on_round_spaces` へ正規化）、`E119.json`（`bundle` 形へ分離）、`D111.json` / `E047.json`（スタック回収の明示）、および `effects: null` の7件（`D040, D041, D044, D045, D046, D067, D069`）の正規化。

### P1 — エンジン基盤拡張（`src/` 側、別 PR）

4. 自動回収の台帳駆動一本化（F1 解消、U2 確定後）と、ロード時再演照合の `action: None` 配送への拡大（F9 解消）。
5. `RoundSpaceTargets` 末尾追加（`Remaining`, `RemainingEven`, `RemainingOdd`, `NextNFromSet`, `DynamicNextN`）＋ `RoundSpacePlacementPattern` ＋共通配置ヘルパー `apply_round_space_placement` の実装。
6. 汎用トリガー駆動配置変種（`AfterWorkerPlaceOnRoundSpaces`, `AfterRenovationPlaceOnRoundSpacesSpec`, `AfterGoodGainPlaceOnRoundSpaces`, `AfterBuildPlaceOnRoundSpaces`）の追加。これにより D111（複数改築スタック）・B043・D147・E047・A043・A074・A111・C043・C045・E108 の共通受け皿が完成する。
7. `RoundSpaceAction::BuyPayload`（D069）の追加。`D022`（一時人物）と `B023`（R14早期公開）は U6・U7 確定後に個別基盤 PR とする。

### P2 — カード実装バッチ・テスト

8. 単独ブロッカー・`on_play` 完了群の先行実装バッチ：`C078`（ヒキガエル）、`C166`（牛使い、U3確定後）、`C118`（木材集め）、`E120`（くず回収者）、`C065`/`B044`/`B046`（V08 OR コスト基盤と合流）。
9. トリガー駆動スタック回帰テスト群の追加：同一ラウンド複数発火（E047型）、複数ラウンド重複発火（D111/D147型）、R14超過時の並列ペイロード位置保持（B046/D147型）、左隣渡しカードの配置者本人回収と隣人再プレイ分離（D040/D044/D067型）、セーブ・リプレイハッシュ一致。
10. `D106`・`D046`・`B069` は V10（`anytime` フリーアクション受付窓）基盤 PR の完了後に接続する。

## 7. 本書 PR の検証

- 変更は本ファイル（`docs/vocab-design/future-round-deliveries.md`）のみ（`git status` でコード・`data/`・他文書に変更なしを確認）。
- 軽量 Python ゲート3本（フル Rust ビルド・テストおよび全体パイプラインは GitHub Actions CI へ委譲）：

| ゲート | 結果 |
|---|---|
| `python3 scripts/validate_bga_card_specs.py` | 実行確認済み（エラー0件） |
| `python3 scripts/card_verification_blockers.py` | 実行確認済み（問題0件） |
| `python3 scripts/validate_card_catalog.py --report /tmp/catalog-report.json` | 実行確認済み（エラー0件） |

- 数値の出典：全840件の仕様 JSON 走査（68件抽出、うち V09 ギャップ25件＋`E047` の26件を核心対象）と `src/**/*.rs` 本番コードの実測は §0 の手順で再現可能。

## 8. 参照（リポジトリ内）

- `AGENTS.md`、`docs/design.md`
- `docs/bga-card-effect-vocabulary.md`（`place_on_round_spaces` は :73、`take_all_goods_from_round_space` は :312、2026-12-02 棚卸しは :384-398、V09 節は 2026-12-04 追補）
- `docs/needs-resolution-vocabulary-gap-summary.md`（`V09_ROUND_RESERVATION` 25件一覧 :153-165）
- 代表仕様 JSON：`data/bga-card-specs/{B044,B046,C065,D106,D147,E047}.json`
- その他 V09 仕様 JSON：`data/bga-card-specs/{A089,B014,B023,B043,B065,C078,C118,C166,D022,D040,D041,D044,D045,D046,D067,D069,D091,D111,E119,E120}.json`
- 既存本番配線：`src/model.rs`（:429-443, :481-538, :714-853, :1929-1948, :2127-2143, :2159-2342, :3485-3516）、`src/cards/mod.rs`（:1034-1093, :1557-1660）、`src/card_events/on_play.rs`（:695-773）、`src/card_events/round.rs`（:660-723）、`src/card_events.rs`（:1848-1875）、`src/engine.rs`（:2400-2575, :3672-3735）、`src/policy.rs`（:306-390, :1264-1302）、`src/cards/band_a.rs`（:765-870）、`src/cards/band_b.rs`（:625-702）、`src/cards/band_d.rs`（:441-464）
