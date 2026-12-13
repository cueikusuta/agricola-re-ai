# 語彙設計：カードローカル保管・順序付きスタック・不可逆バンク・閾値フラッシュ（V07）

## 0. 対象範囲・基準コミット・実測方法

- **対象テーマ**：`docs/bga-card-effect-vocabulary.md` の **V07（カード上への品物・家畜・部屋・畑・人物の保管と操作）** に対応する共通基盤と語彙の設計。特に以下の5領域を統一的に扱う。
  1. **カードローカル資源保管**（非順序カウント／上限補充／枯渇処理）
  2. **順序付き LIFO スタック**（下から上への固定順積載と最上段参照・消費）
  3. **不可逆バンク・供託**（個人ストックからカード上への不可逆移動、破棄消費・継続収入・得点換算）
  4. **閾値フラッシュ・空化トリガー**（一定数到達時の自動掃き出し・変換、残高0到達時の1回発火）
  5. **得点・サプライ除外規則**（カード上保管物と `Player::supply`・通常得点計算・`CardAnimalHolding` との境界）
- **基準コミット**：`origin/main` = `ceb1b80d2af28378ed3bdaa254c5d4071a36b315`（2026-12-14 時点、`feat(cards): implement operation: renovate foundation and A013 Renovation Company (#1162)`）。作業ブランチ `docs/vocab-design-v07-card-storage`。
- **変更範囲（本書）**：本ファイル（`docs/vocab-design/card-storage-and-stacks.md`）の新規追加のみ。既存の Rust コード、`data/`、`docs/design.md`、`PROGRESS.md`、`docs/card-catalog-ae-audit.csv`、`docs/bga-card-effect-vocabulary.md` は変更しない（§6 の次アクションは後続 PR の提案）。
- **対象外**：対戦 AI の探索・評価関数の設計、V10（`anytime` フリーアクション受付窓）自体のプロトコル設計、V13（カード上アクションスペース）・V14（カード自体の畑化）の詳細設計（ただし境界と接続面は明示する）。
- **実測方法（再現手順）**：
  1. `data/bga-card-specs/*.json` 全840件を走査し、`docs/needs-resolution-vocabulary-gap-summary.md` で `V07_CARD_STORAGE` に分類された **34件** に加え、カード上保管・スタック・不可逆配置に言及する **追加20件**（計54件）を抽出・照合した。
  2. 本番コードでの実装有無は台帳（`data/bga-card-base-ledger.csv`）の `implementation_status` を使わず、`src/cards/counter_cards.rs`・`src/card_events/counters.rs`・`src/card_animal_hold.rs`・`src/cards/animal_holding.rs`・`src/model.rs` の本番コード（`#[cfg(test)]` 外）を直接照合した。
  3. 検証ゲートは §7 に記録した。
- **典拠の限界**：リポジトリ内に Lookout 公式原文やカード画像は含まれず、仕様 JSON の `bga.references` は第三者 BGA Wiki（日英）および Unofficial Compendium v4.1 に基づく。本書はカード原文・画像を転載せず、自作の要約・構造化・ファイル:行番号参照で述べる。公式確認が未了の論点は §5（U1〜U10）に「未確定」として隔離する。

## 1. 全体サマリー

### 1.1 対象母数と6つの保管アーキタイプ

V07 ギャップ集計の **34件**（単独ブロッカー5件：`B012`, `B055`, `D020`, `D158`, `E110`）と、全840件走査で抽出した追加のカード上保管カード **20件** を、状態モデルと操作特性によって6つのアーキタイプに分類した。

| アーキタイプ | 状態モデルの特徴 | 代表カード（V07 34件内） | 関連・隣接カード（34件外） | 現行 Rust 実装 |
|---|---|---|---|---|
| **A. 非順序カウント保管** | 一般サプライから積載し、条件で個人ストックへ移動または上限補充 | `B048`, `B055`, `C075`, `C081`, `C115`, `C120`, `D114`, `D156`, `E051`, `E052`, `E056` | `A081`, `A144`, `B137`, `D118` | `counter_cards.rs` に部分実装あり（ただし一部近似・未配線） |
| **B. 順序付き LIFO スタック** | 底→頂上の固定順リスト。常に最上段（top）を参照・消費 | `D126`, `E103`, `E123` | `A102`, `E040` | **0件**（順序を保持する器が未存在） |
| **C. 不可逆バンク・供託** | 個人ストックからカード上へ移し、通常回収不可（破棄消費・継続収入・得点化） | `E027`, `E110`, `E162`, `D124`, `E086`(木) | `E022`, `E031`, `E038` | `E086` は `CardAnimalHolding::stored_wood` で実装済み。`E027`/`E110`/`E162` 等は `counter_cards.rs` に暫定実装あるがサプライ控除や選択が未完（F3, F6） |
| **D. 閾値フラッシュ・空化トリガー** | 残高が閾値 `N` 到達で即時掃き出し／変換、または `0` 到達で1回発火 | `C148`, `D158` | `B021`, `E085` | `B021`/`C148`/`D158` が `counters.rs` にあるが反復フラッシュと家畜表現に欠陥（F2, F4） |
| **E. 異種コレクション・ペア保管** | 各種1回限りの一意集合、または異種ペア単位での積載・回収 | `C146`, `D124`, `E134` | — | **0件**（一意集合・ペア型が未存在） |
| **F. 非資源トークン・家畜収容境界** | 畑タイル・柵・石部屋・人物の保管、および牧場外の家畜収容 | `B011`, `B012`, `C087`, `D020`, `D086`, `D103`, `E086` | `B019`, `C019`, `E074` | 家畜収容（`B011`/`B012`/`D086`/`E086`）は `card_animal_hold.rs` で稼働。畑・柵は `Good::Food`/`Good::Wood` への型流用（F2） |

※ V07 ギャップ34件のうち、`C099`（空畑への食料配置＝V11 農場幾何/畑上操作）、`C118`・`D091`（未来ラウンドスペースへの予約配置＝V09）、`D099`（R4以前プレイの条件フラグ）、`D107`（帰宅時の全レンガ判定）、`D116`（個人累積スペース＝V13）は、カードローカル資源保管と隣接するが主機構が別基盤にある。本書では境界のみ整理し、別基盤の設計へ委ねる。

### 1.2 結論要旨

1. **家畜収容基盤と資源カウンタ基盤の到達点に大きな差がある**：カード上家畜収容は `src/card_animal_hold.rs`（`CardAnimalHolding` / `SlotKind` / `SlotCapacity`）として独立・完成しており、`B011`・`B012`・`D086`・`E086` が `bga_checked` かつ本番稼働している。一方、資源保管側は `PublicState::card_accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>`（`src/model.rs:1358-1359`）という単一の無順序 `(Good -> u32)` マップに全機能を押し込めている。
2. **現行 `src/card_events/counters.rs` には基盤の型不足に起因する明確な欠陥が複数ある**：
   - `handle_card_threshold_trigger`（`:263-347`）は残高を0にフラッシュした後も `fired_key` を `current / threshold`（=1）に固定するため、**`D158`（マメな会計士）の2回目以降の3食料フラッシュが永遠に発火しない**（F4）。
   - `handle_after_harvest_place_on_card`（`:449-466`）は `optional` を無視し、所有者の `player.supply` から控除せず一般サプライから生成するため、**`E027`（貯金箱）と `E110`（歯医者）の「個人ストックから不可逆移動」に違反する**（F3）。
   - 非資源トークンを `Good::Food`（畑タイル `B019`/`C019`/`D020`）・`Good::Wood`（柵 `E074`）・合成キー `"{card_id}_boar_on_card"`（`C148` の猪）へ型流用し、発火済みフラグ（`_empty_fired`・`_threshold_N_fired`）まで同じ資源マップに混載している（F2, F8）。
3. **順序付き LIFO スタック（`A102`/`D126`/`E040`/`E103`/`E123`）と異種コレクション（`D124`/`E134`/`C146`）は現行エンジンに器が存在しない**（F1, F7）。
4. **提案**：既存 `card_accumulations` の保存互換を維持しつつ、型安全な **`CardStorageState`**（`bag` / `stack` / `irretrievable_bank` / `unique_types` / `tokens` / `pairs` と分離された発火状態）を新設し、仕様 JSON 側も `add_to_card_storage` / `take_from_card_storage` / `card_storage_threshold_trigger` へ正規化する（§4）。また、カード上保管物を `Player::supply` および通常得点計算から原則除外する契約（§4.5）を明文化する。

## 2. 代表カード6件と全 V07 対象の詳細整理

### 2.1 代表6件の深掘り分析

| ID | カード名 | 種別 | アーキタイプ | 仕様レビュー | 本番コード（実測） | 核心論点 |
|---|---|---|---|---|---|---|
| `D156` | 小売業者 (Retail Dealer) | 職業 | A（非順序カウント） | `needs_resolution` | 未実装（`src/` なし） | プレイ時2種同時積載（小麦3・食料3）＋特定スペースで2種同時回収。4人戦限定 |
| `D158` | マメな会計士 (Bean Counter) | 職業 | D（閾値フラッシュ） | `needs_resolution` | `counter_cards.rs:335-355`（欠陥あり） | 3食料到達ごとの**反復**フラッシュ（F4）。対象スペース範囲（U4） |
| `E027` | 貯金箱 (Piggy Bank) | 小進歩 | C（不可逆バンク）＋V10 | `needs_resolution` | `counter_cards.rs:369-384`（暫定近似） | 労働フェイズ終了時の**個人ストック控除**（F3, F5）＋いつでも6食料破棄で無料大進歩（F6, U9） |
| `E123` | 資材ためこみ屋 (Resource Hoarder) | 職業 | B（順序付き LIFO） | `needs_resolution` | 未実装（`src/` なし） | 底→頂上6個固定スタック＋建設/進歩/改築支払い統合。1回1個か複数可か（U1） |
| `E134` | 総合農家 (Omnifarmer) | 職業 | E（異種コレクション） | `needs_resolution` | 未実装（`src/` なし） | 作物＋新生家畜の混載一意集合＋異種数得点表。家畜の通常得点除外（U2）・発動窓（U3） |
| `E162` | 起業家 (Entrepreneur) | 職業 | C（不可逆バンク＋破棄選択） | `needs_resolution` | `counter_cards.rs:516-527`（自動決着） | ラウンド開始時の3択（移動／破棄／何もしない）＋未所持建築資材のプレイヤー選択（F6） |

#### D156 小売業者（Retail Dealer）
- **仕様要点**（`data/bga-card-specs/D156.json`）：`effects: null`、`review.notes` に解釈確定と記載。プレイ時にカード上へ小麦3・食料3を置き、`Resource Market`（資材市場）を使用するたびカード上から小麦1・食料1を個人ストックへ移す。4人戦のみ適格（`eligibility: 2=no, 3=no, 4=yes`）。
- **設計上の意味**：1枚のカードが複数品目（`grain: 3`, `food: 3`）を同時に保持し、1回のトリガーでペア消費する最小モデル。カード上の小麦3は通常の小麦得点・種まき原資に含めない（§4.5）。
- **残論点**：片側のみ残存する状況は通常起きないが、他効果等で不均衡が生じた場合の挙動と任意/強制の明示（U5）。

#### D158 マメな会計士（Bean Counter）
- **仕様要点**（`data/bga-card-specs/D158.json`）：`effects: null`、解釈確定。ラウンド1〜8のアクションスペースカードを使用するたびカード上に食料1を置き、3個溜まるたびに個人ストックへ移す。4人戦のみ適格。
- **現行コードの実測**：`src/cards/counter_cards.rs:335-355` に `AfterAnyWorkerPlaceOnCard { good: Food, amount: 1, until_round: Some(8) }` と `CardThresholdTrigger { good: Food, threshold: 3, effect: MoveAllCardCounterToSupply { good: Food } }` が定義されている。
- **重大な欠陥（F4）**：`src/card_events/counters.rs:275-345` は `current >= 3` のときに `MoveAllCardCounterToSupply` でカウンタを `0` へ戻した後、`fired_key` に `current / threshold`（`= 1`）を書き込む。次に食料が3個溜まったとき `current / threshold = 1`、`last_fired_count = 1` となり `times_to_fire = 0` で **2回目以降が発火しない**。
- **残論点**：仕様は「ラウンド1〜8のアクションスペースカード」と述べるが、現行実装は `until_round: Some(8)` で「R1〜8期間中の全スペース（基本スペース含む）」に発火している（U4）。

#### E027 貯金箱（Piggy Bank）
- **仕様要点**（`data/bga-card-specs/E027.json`）：労働フェイズ終了時（`after_work_phase`）に任意で**所有者の個人ストックから**食料1をカード上へ不可逆移動する。いつでも（`anytime`）カード上の食料6を破棄して大進歩1枚を無料で建設できる。
- **現行コードの実測**：`src/cards/counter_cards.rs:369-384` に定義があるが、以下の3点で仕様と乖離している。
  1. トリガーが `AfterHarvestPlaceOnCard` であり、収穫のないラウンド（R1〜3, 5〜6 等）の労働フェイズ終了時に発火しない（F5）。
  2. `handle_after_harvest_place_on_card`（`src/card_events/counters.rs:449-466`）が `optional` を無視して自動積載し、**所有者の `supply.food` を減算しない**（一般サプライから無料生成してしまう。F3）。
  3. `handle_major_improvement_free_from_card`（`:546-579`）が `anytime` ではなく `ClayConstruction` 時に発火し、市場の最安大進歩を自動取得する（F6）。

#### E123 資材ためこみ屋（Resource Hoarder）
- **仕様要点**（`data/bga-card-specs/E123.json`）：プレイ時に下から `[stone, clay, stone, reed, wood, clay]` の6個を順序付きでカード上に積む。部屋建設・進歩プレイ/建設・改築の支払い時に、最上段の資源から順に使用できる。
- **設計上の意味**：**LIFO スタック＋支払い統合**の代表例。単なる「ストックへの取り出し」ではなく、支払いイベントの最中に最上段を直接コスト充当する（支払いを取り消せばスタックも消費されない原子性が必要）。
- **残論点**：`effects[0].params` には `multiple_allowed: true`（1回の支払いで上から複数個連続使用可）とある一方、`review.notes` と `unresolved_fields` には「最上位1個を使用できる」と記載されており、仕様 JSON 内部で矛盾している（U1）。

#### E134 総合農家（Omnifarmer）
- **仕様要点**（`data/bga-card-specs/E134.json`）：各収穫で収穫した作物（小麦・野菜）または新生家畜（羊・猪・牛）1個をカード上に置ける。ゲーム中1回限り、カード上にある異なる2/3/4/5種を3/5/7/9ボーナス点に換算する。
- **設計上の意味**：品物（`Good`）と家畜（`Animal`）を同一のカード上コレクションへ混載し、**重複を許さない（または種別数 `distinct_types` を数える）**型が必要。
- **残論点**：(1) カード上に置いた作物・新生家畜は通常の最終得点計算（小麦/野菜/家畜カテゴリ）や繁殖・調理から除外されるか（U2）、(2) 換算は `end_scoring` 固定か、ゲーム中 `anytime` に実行できるか（`effects[1].trigger` は `end_scoring` だが `notes` は「ゲーム中1回限り」、`needs-resolution-vocabulary-gap-summary.md` では V10 にも計上。U3）。

#### E162 起業家（Entrepreneur）
- **仕様要点**（`data/bga-card-specs/E162.json`）：各ラウンド開始時に任意で「個人ストックから食料1をカード上へ移動」または「カード上の食料1を破棄」を行い、どちらかを行えば現在所持していない建築資材（木・レンガ・葦・石）1個を得る。
- **現行コードの実測**：`src/cards/counter_cards.rs:516-527` と `src/card_events/counters.rs:791-840` に `StartRoundCardChoice` が実装済み。個人ストックからの食料減算自体は正しく行われているが、**プレイヤー選択が無く**、食料があれば必ず移動（破棄やスキップを選べない）、獲得資材も `[Wood, Clay, Reed, Stone]` の先頭未所持を自動選択する（F6）。また、カード上の食料は「破棄専用（不可逆バンク）」であり個人ストックへ戻してはならない。

### 2.2 V07 ギャップ34件および隣接保管カードの分類一覧

#### V07 ギャップ34件（`docs/needs-resolution-vocabulary-gap-summary.md` 準拠）

| 帯 | ID（カード名） | アーキタイプ | 本番コード（実測） | 主な残課題・境界メモ |
|---|---|---|---|---|
| B | `B011` 畝 / `B012` 家畜収容所 | F（家畜収容） | **稼働済み**（`card_animal_hold.rs`） | `bga_checked` 済み。牧場外収容の基準実装 |
| B | `B048` 森の石 | A（カウント） | `counter_cards.rs:56-94` | 保管自体は動作。ORプレイコスト（V08）が未解決 |
| B | `B055` 整備保証 | A（上限補充） | `counter_cards.rs:98-130` | `restock_food_on_card` 語彙の正規化のみ |
| C | `C075` 薪 | A（カウント＋上限回収） | `counter_cards.rs:162-177` | 帰宅フェイズ積載が `StartRoundGainFromCard` で近似（F5） |
| C | `C081` 資源拠点 | A（複数種カウント） | 未実装 | 4種各2個保管＋他者含む累積取得閾値監視（V01/V03） |
| C | `C087` 左官屋 | F（石の部屋保管） | 未実装 | 非資源トークン（石部屋1）＋`anytime` 建設（V10） |
| C | `C099` ガーデンデザイナー | （V11 境界） | 未実装 | カード上ではなく**空畑上**への食料配置＋畑別得点（V06/V11） |
| C | `C115` 種まき人 | A（カウント＋V10） | `counter_cards.rs:184-195` | 積載のみ実装。`anytime` 回収/種まき交換が未実装（V10） |
| C | `C118` 木材集め | （V09 境界） | 未実装 | カード上ではなく未来5ラウンドスペース予約（V09） |
| C | `C120` 農作業従事者 | A（カウント） | `counter_cards.rs:198-216` | 実装は `GrainUtilization` 限定。汎用「小麦獲得ごと」（V01）が未対応 |
| C | `C146` 工房の助手 | E（ペア保管） | 未実装 | 建築資材の異種ペアを各進歩へ配置→他者改築で1ペア回収 |
| C | `C148` 泥だらけの入居者 | D（閾値交換） | `counter_cards.rs:220-283` | 猪を `boar_slot_key` で型流用（F2）。`CardAnimalHolding` 未接続（U7） |
| D | `D020` 折り返し鋤 | F（畑タイル保管） | `counter_cards.rs:294-312` | 畑タイルを `Good::Food` へ型流用し、実畑耕作を行っていない（F2） |
| D | `D086` 羊仲介者 | F（家畜収容） | **稼働済み**（`card_animal_hold.rs`） | `bga_checked` 済み。動的容量の基準実装 |
| D | `D091` 鋤手 | （V09 境界） | 未実装 | 未来ラウンドへの畑タイル予約配置（V09） |
| D | `D099` 土器作り | （条件マーカー） | 未実装 | R4以前プレイ記録フラグ＋最終収穫後の人物数上限レンガ支払い |
| D | `D103` 運河の船頭 | F（人物保管） | 未実装 | カード上への人物配置（供給源・上限・持続性が未確定、U8） |
| D | `D107` 釣鐘鋳造師 | （除外境界） | 未実装 | 「すべてのレンガ」にカード上レンガを含むか未確定（U6） |
| D | `D114` 種商人 | A（カウント＋V10） | 未実装 | 小麦2・野菜2積載＋`anytime` 食料購入（V10） |
| D | `D116` 樹木検査人 | （V13 境界） | 未実装 | 個人累積スペース＋採石場公開で全回収（V13） |
| D | `D124` 密使 | C＋E（不可逆一意集合） | 未実装 | `anytime` で個人ストックから各種1回限り配置→石1（食料も品物扱い） |
| D | `D126` 畑の耕作者 | B（順序付き LIFO） | 未実装 | 7品スタック（木/レンガ/葦/石/葦/レンガ/木）＋畑タイル収穫限定で最上段取得 |
| D | `D156` 小売業者 | A（2種カウント） | 未実装 | §2.1 参照 |
| D | `D158` マメな会計士 | D（閾値フラッシュ） | `counter_cards.rs:335-355` | §2.1 参照（F4 反復フラッシュ不全、U4） |
| E | `E027` 貯金箱 | C（不可逆バンク） | `counter_cards.rs:369-384` | §2.1 参照（F3, F5, F6, U9） |
| E | `E052` 小部屋 | A/C（参照専用カウンタ） | `counter_cards.rs:442-456` | 部屋建設ごとに食料1積載、給餌フェイズに同数獲得（カード上は減らない） |
| E | `E056` ローマ土器 | A（カウント＋手番順） | `counter_cards.rs:459-477` | `LastInTurnOrder` が2人戦固定式（F9） |
| E | `E086` 檻作り | C＋F（不可逆木＋家畜） | **稼働済み**（`card_animal_hold.rs`） | `bga_checked` 済み。`stored_wood` による不可逆木配置の先例 |
| E | `E103` 狼 | B（順序付き LIFO） | 未実装 | 下から `[clay, wood, grain]`。最上段と同種獲得で回収＋猪1 |
| E | `E110` 歯医者 | C（不可逆バンク） | `counter_cards.rs:494-512` | `AfterHarvestPlaceOnCard` がサプライ未控除・位相ズレ・任意無視（F3, F5, F6） |
| E | `E123` 資材ためこみ屋 | B（順序付き LIFO） | 未実装 | §2.1 参照（U1） |
| E | `E134` 総合農家 | E（異種コレクション） | 未実装 | §2.1 参照（U2, U3） |
| E | `E162` 起業家 | C（不可逆＋破棄選択） | `counter_cards.rs:516-527` | §2.1 参照（F6） |

#### 全840件走査で確認した主要隣接カード（V07 34件外・15件）

- **順序付き LIFO スタック（`bga_checked` だが未実装）**：`A102` 小売人（8品スタック、`anytime` 食料1で最上段購入）、`E040` 蜂の彫像（5品スタック、日雇い使用ごとに最上段取得）。
- **非順序カウント／全量フラッシュ**：`A081` 一時保管庫（R7/11/14開始時に全回収）、`A144` 係争物取り扱い人（他者含む達成者が回収）、`B137` 卸売業者（R8〜11公開対応の4種保管）、`D118` 唐変木（`counter_cards.rs:315-332`）、`E051` 鯨油（`counter_cards.rs:424-439`）。
- **不可逆バンク・得点化**：`E022` ゲストルーム（任意食料配置→ラウンド1回破棄で配置）、`E031` 室内装飾品（`counter_cards.rs:387-399`、葦1で1点）、`E038` 釣竿集め（`counter_cards.rs:402-421`、木1/4/7/10個目除外で得点）。
- **空化・閾値トリガー**：`B021` 干し草小屋（`counter_cards.rs:28-52`、食料0で部屋不要家族増員）、`E085` 皮なめし職人（食料＝部屋数到達で居住枠化）。
- **非資源トークン保管**：`B019` 突き鋤（`counter_cards.rs:10-24`）、`C019` 耕運鋤（`counter_cards.rs:141-155`）、`E074` トネリコの木（`counter_cards.rs:480-491`）。

## 3. 現行エンジンの棚卸しと指摘

### 3.1 現行のデータ構造と実行経路

| 部品 | 現行表現 | 場所 | 役割・制約 |
|---|---|---|---|
| カード上資源台帳 | `PublicState::card_accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>` | `src/model.rs:1358-1359` | `(player_idx, card_id, Good) -> u32`。`serde(default, skip_serializing_if = "BTreeMap::is_empty")` |
| 状態ハッシュ保護 | `PublicStateHashMaterialV5`（`card_accumulations` は意図的に除外し `integrity_hash` で検証） | `src/model.rs:1405-1427` | 旧 v5 セーブとのハッシュ互換を維持する規約 |
| カウンタカード定義 | `verified_band_{b,c,d,e}_counter_cards`（計21枚） | `src/cards/counter_cards.rs:5-529` | B019/B021/B048/B055, C019/C075/C115/C120/C148, D020/D118/D158, E027/E031/E038/E051/E052/E056/E074/E110/E162 |
| カウンタ実行ハンドラ | `get/set/add/remove_card_counter` および各種 `handle_*` | `src/card_events/counters.rs:32-840` | 積載・回収・補充・空化・閾値・選択の実行本体 |
| カード上家畜収容 | `CardAnimalHolding { card_id, kind, capacity, animals, stored_wood, unused_food_yield }` | `src/card_animal_hold.rs:76-92` | `Player::animal_count` へ算入。容量縮小時の即時返却を `enforce_capacity` で保証 |
| 頻度台帳 | `PublicState::card_uses` / `card_uses_game` | `src/model.rs:1346-1351` | ラウンド内／ゲーム中の使用回数管理 |

### 3.2 指摘（F1〜F9）

- **F1 順序付き LIFO スタックの器が無い**：`card_accumulations` は `BTreeMap<Good, u32>`（品目別の数量合計）であり、積載順序を保持できない。`A102`, `D126`, `E040`, `E103`, `E123` のいずれも表現不可能である。
- **F2 非資源トークンの型が無く、型流用と合成キーが蔓延している**：
  - `handle_on_play_place_field_tiles_on_card`（`src/card_events/counters.rs:693-715`）は畑タイルを `Good::Food` として記録し、`handle_after_worker_plow_extra_from_card`（`:718-742`）はカウンタを減らすだけで実際の農場マスへ畑を耕していない。
  - `handle_on_play_place_fences_on_card`（`:745-762`）は柵を `Good::Wood` として記録し、しかも条件が `p.fences.len() as u32 >= amount`（**既に盤面に建てた柵の本数**）になっており、手元残柵（最大15本 − 既設柵）と意味が逆転している。
  - `C148` の猪は `boar_slot_key`（`:27-29`、`"{card_id}_boar_on_card"`）＋ `Good::Clay` として資源マップに押し込まれており、`Player::animal_count` や `CardAnimalHolding`・最終得点・給餌調理と完全に断絶している。
- **F3 不可逆バンク（`source: owner`）と一般サプライ積載（`source: supply`）が区別されていない**：`handle_after_harvest_place_on_card`（`:449-466`）は `ctx.player.supply` を一切減算せず `add_card_counter` する。このため `E027`（貯金箱）と `E110`（歯医者）で、所有者が食料・木材を1つも持っていなくてもカード上に積まれてしまう。
- **F4 閾値フラッシュが2回目以降発火しない**：`handle_card_threshold_trigger`（`:263-347`）は、`MoveAllCardCounterToSupply` 等でカウンタを `0` に掃き出した直後に `set_card_counter(..., &fired_key, *good, current / threshold)` を実行する（`:338-344`）。`D158`（閾値3）で最初に3へ達したとき `fired_key = 1` が記録され、カウンタが0→3へ再到達したときは `current / threshold = 1` に対し `1 - 1 = 0` となるため、**2回目以降のフラッシュが二度と発火しない**。
- **F5 トリガー位相の近似によるルール乖離**：`E027`（本来 `after_work_phase`）と `E110`（本来 `harvest_start`）がどちらも `AfterHarvestPlaceOnCard` に割り当てられている（`src/cards/counter_cards.rs:377,502`）。これにより `E027` は非収穫ラウンドで積めず、`E110` は収穫1で積んだ木材が収穫1の給餌フェイズに間に合わない。同様に `C075`（本来 `returning_home_phase`）が `StartRoundGainFromCard` で代用されている（`:170`）。
- **F6 任意選択・支払い選択の自動決着**：`E027` の任意配置・無料大進歩選択（最安自動取得、`:560-569`）、`E110` の任意木材配置（`let _ = optional;`、`:457`）、`E162` の移動/破棄/スキップと獲得資材選択（先頭未所持を自動選択、`:798-837`）がいずれもプレイヤー決定を経由せず固定ポリシーで自動解決している。
- **F7 異種集合・ペア保管の器が無い**：`D124`（各種1回限り配置）、`E134`（作物＋新生家畜の異種集合）、`C146`（異種建築資材のペア単位保管）を格納する構造体が無い。
- **F8 発火済みフラグが資源マップに混載されている**：`handle_card_empty_trigger`（`:224`）の `"{card_id}_empty_fired"` と `handle_card_threshold_trigger`（`:277`）の `"{card_id}_threshold_{threshold}_fired"` が、資源残高と同じ `card_accumulations` に格納されている。将来「カード上資源の総数」や UI 表示を汎用走査すると、合成キーが資源として誤計上されるリスクがある。
- **F9 人数依存判定のハードコード**：`handle_start_round_gain_from_card`（`:400-402`）の `RoundStartCardCondition::LastInTurnOrder` が `ctx.card_owner == (ctx.actor + 1) % 2` と2人戦固定になっており、3〜4人戦で `E056`（ローマ土器）が誤動作する。

## 4. 設計案（提案）

### 4.1 仕様 JSON の正規語彙（V07 統一データ契約）

現在仕様 JSON に散在する複数の暫定 `kind`（`stack_goods_on_card`, `place_food_on_card`, `place_up_to_two_wood_on_card`, `discard_food_from_card`, `use_resource_from_card`, `place_harvested_on_card`, `move_all_goods_on_card_to_supply`, `restock_food_on_card`, `place_wood_on_card`）を、`docs/bga-card-effect-vocabulary.md` V07 案に沿って以下の正規操作へ整理・統一することを提案する。

```text
# 1. カード上への積載・補充・不可逆供託
operation: other
params.kind: add_to_card_storage
params.storage_mode: "bag" | "lifo_stack" | "unique_set" | "pair_set" | "token"
params.item_kind: "good" | "animal" | "field_tile" | "fence" | "stone_room" | "person"
params.items:                                       # lifo_stack は底→頂上の順（bottom_to_top）
  [{"good": "wood", "amount": 1}]
  | {"bottom_to_top": ["stone", "clay", "stone", "reed", "wood", "clay"]}
params.source: "supply" | "owner"                   # 既定 "supply"。E027/E110/E162/D124/E074 は "owner"
params.irretrievable: true | false                  # 既定 false。true なら個人ストックへの通常回収を禁止
params.restock_to: <u32>                            # 省略可。B055 のように現在残高が上限未満の分だけ補充
params.max_total: <u32 | expr>                      # 省略可。E031 の部屋数上限など

# 2. カード上からの取り出し・破棄・支払い充当
operation: other
params.kind: take_from_card_storage
params.storage_mode: "bag" | "lifo_top" | "pair_set" | "token"
params.item_kind: "good" | "field_tile" | "fence" | "stone_room"
params.good: <Good>                                 # bag / token 時の対象（lifo_top では省略可）
params.amount: <u32> | {"up_to": <u32>} | "all"     # C075 は {"up_to": 4}、A081/E051 は "all"
params.destination: "owner" | "supply" | "payment"  # E027/E162 の破棄は "supply"、E123 は "payment"
params.allow_multiple: true | false                 # lifo_top で1イベントに連続ポップ可か（E123: U1）

# 3. 閾値フラッシュ・空化トリガー（カード保管専用イベント）
trigger: card_storage_threshold_reached
conditions: [{"predicate": "card_storage_at_least", "params": {"good": "food", "n": 3}}]
steps: [{"operation": "other", "params": {"kind": "take_from_card_storage", "amount": "all", "destination": "owner"}}]
frequency: "every_use"                              # 反復可能（D158）

trigger: card_storage_emptied
conditions: [{"predicate": "card_storage_empty", "params": {"good": "food"}}]
frequency: "once_per_game"                          # 1回限り（B021）
```

追加する述語・カウント源（仕様 JSON 側）：

| 語彙（種別） | 引数 | 意味 | 代表カード |
|---|---|---|---|
| `card_storage_count`（カウント源） | `good`（または `item_kind`）, `card: "this_card"` | カード上の指定品目・トークンの現在数 | `E038`, `E052`, `E110` |
| `card_storage_at_least`（predicate） | `good`, `n` | カード上の指定品目が `n` 以上 | `E027`, `C148`, `D158` |
| `card_storage_empty`（predicate） | `good`（省略時は全品目） | カード上の残高が0 | `B021` |
| `card_storage_top_matches_gained`（predicate） | — | 直前に獲得した品目が LIFO スタック最上段と一致 | `E103` |
| `card_storage_distinct_types`（カウント源） | `card: "this_card"` | カード上に保管されている異なる品目・家畜種別数 | `E134`, `D124` |
| `card_storage_not_contains`（predicate） | `item` | 対象品目がまだカード上の一意集合に置かれていない | `D124` |

### 4.2 Rust 共通基盤モデル（`CardStorageState` 提案）

現行の `PublicState::card_accumulations` との後方互換（既存セーブ・テストの保護）を考慮し、2案を比較する。

| 案 | 内容 | 長所 | 短所 |
|---|---|---|---|
| 案A 既存フィールド置換 | `card_accumulations` の型を直接 `CardStorageState` へ置換 | フィールドが1つで済む | 既存セーブ JSON および `counter_card_tests.rs` 全件の一括破壊・移行が必要 |
| **案B 新フィールド追加＋段階移行（推奨）** | `card_accumulations` は旧カウンタ用に据え置き、`PublicState` に `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub card_storage: BTreeMap<usize, BTreeMap<String, CardStorageState>>` を追加。新基盤から順に移行し、完了後に `card_accumulations` を廃止 | 既存セーブと v5 ハッシュ（`PublicStateHashMaterialV5`）を一切壊さない。PR を小さく分割できる | 移行完了まで参照関数が2系統を橋渡しする必要がある |

提案する `CardStorageState` の型構造（案B）：

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardStorageItem {
    Good(Good),
    Animal(Animal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTokenKind {
    FieldTile,   // B019, C019, D020
    Fence,       // E074
    StoneRoom,   // C087
    Person,      // D103 (U8 確定後)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardStorageState {
    /// 非順序の回収可能品物（B048, B055, C075, C081, C115, C120, D114, D118, D156, E051, E056 等）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bag: BTreeMap<Good, u32>,
    /// 不可逆バンク（通常回収を型レベルで禁止。E027, E031, E038, E052, E110, E162 等）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub irretrievable_bank: BTreeMap<Good, u32>,
    /// 順序付き LIFO スタック（index 0 = 最下段、末尾 = 最上段 top。A102, D126, E040, E103, E123）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<CardStorageItem>,
    /// 異種コレクション・一意集合（D124, E134）
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unique_types: BTreeSet<CardStorageItem>,
    /// 異種建築資材ペア保管（C146）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<(Good, Good)>,
    /// 非資源トークン保管（畑タイル・柵・石部屋・人物）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tokens: BTreeMap<CardTokenKind, u32>,
    /// 1回限りの空化トリガー発火済みフラグ（B021 等。資源マップから完全分離）
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_trigger_fired: bool,
}
```

- `CardStorageState::is_empty()` が `true` になったエントリは（`empty_trigger_fired == false` のときに限り）マップから削除し、JSON 表現を最小化する。
- `C148`（泥だらけの入居者）の猪は `CardStorageState` ではなく既存の **`CardAnimalHolding`**（`SlotKind::Specific(Animal::Boar)`, `SlotCapacity::Fixed(1)`）へ接続する（§4.5）。

### 4.3 順序付き LIFO スタックの実行契約

1. **表現規約**：`stack: Vec<CardStorageItem>` は **先頭（index 0）を最下段、末尾（`stack.last()`）を最上段（top）** とする。仕様 JSON の `bottom_to_top` 配列をそのまま `Vec` へ変換できるため、反転ミスを構造的に防げる。
2. **基本操作（純粋・原子的）**：
   - `peek_top(&self) -> Option<CardStorageItem>`：`stack.last().copied()`。`E103`（狼）の「獲得した品目が最上段と一致するか」の判定に使う。
   - `pop_top(&mut self) -> Option<CardStorageItem>`：`stack.pop()`。`A102`, `D126`, `E040`, `E103` の回収に使う。空なら no-op。
   - `pop_top_for_payment(&mut self, required: &mut BTreeMap<Good, u32>, max_pops: usize) -> Vec<Good>`：`E123`（資材ためこみ屋）のように、部屋建設・進歩・改築の支払い計算時に、スタック最上段の資源が未払いコストに含まれていれば充当してポップする。
3. **支払い統合時のロールバック不変条件**：`E123` 等の支払い充当は、最終的な残コスト（通常割引適用後）を `player.supply` が満たせることを検証した後にのみ `stack` をコミットする。支払い不足でアクションが拒否された場合、`stack` は一切変化しない。

### 4.4 不可逆バンクと閾値フラッシュの不変条件

#### 不可逆バンク（Irretrievable Bank）
1. **供給源の厳密検証**：`source == Owner` の積載（`E027`, `E110`, `E162`, `D124`）は、実行前に `player.supply.get(good) >= amount` を必須条件とする。不足時は（任意効果なら選択肢を非合法化、強制効果ならエラー）とし、無から生成してはならない（F3 の解消）。
2. **取り出し禁止の型強制**：`irretrievable_bank` に対して許可される操作は以下の3種のみとし、`destination: Owner`（個人ストックへの移動）は API レベルで拒否する。
   - **読み取り参照**：`count_bank(good)`（`E110` 給餌時の木1につき食料1、`E052` 給餌時の同数食料獲得、`E031`/`E038` 最終得点計算）。
   - **破棄消費（`destination: Supply`）**：`discard_from_bank(good, amount)`（`E027` の6食料破棄→無料大進歩、`E162` の1食料破棄→未所持資材1）。
   - **不可逆追加**：`deposit_to_bank(good, amount)`。
3. **非資源トークン（`E074` 柵）の供給源**：`E074` は「手元の未建設柵（`15 - built_fences - fences_on_cards`）」から最大5本を `tokens[Fence]` へ移す。盤面上の既設柵数（`p.fences.len()`）を減らしたり条件にしてはならない（F2, U10）。

#### 閾値フラッシュ・空化トリガー（Threshold Flush & Empty Trigger）
1. **反復フラッシュの正しい状態遷移（F4 の解消）**：カウンタへの加算直後に次のループで判定する。
   ```rust
   while state.bag_count(good) >= threshold {
       match flush_mode {
           FlushMode::ExactThreshold => state.remove_bag(good, threshold),
           FlushMode::All => state.remove_bag(good, u32::MAX),
       };
       execute_threshold_action(...)?;
   }
   ```
   残高そのものを原子的に減算するため、旧来の `fired_key`（`current / threshold` の比較）は不要になり、`D158` の 3→0→3→0 という複数回フラッシュが自然に何度でも発火する。
2. **空化トリガーの1回保証**：`B021`（干し草小屋）のような「残高が0になったとき1回だけ発火」は、`before > 0 && after == 0 && !state.empty_trigger_fired` を条件とし、発火と同時に `state.empty_trigger_fired = true` を設定する。資源マップに合成キーを混ぜない（F8 の解消）。
3. **発火タイミングの統一**：閾値・空化チェックは `WorkerPlaced` に限定せず、`add_to_card_storage` / `take_from_card_storage` の共通ミューテータの出口でフックする。これにより、`on_play`・`after_worker_space`・`round_start`・`harvest`・`anytime` のどの経路から残高が変化しても取りこぼさない。

### 4.5 得点・サプライ除外規則（Scoring & Supply Exclusion）

カードローカル保管物がゲームの他システムへ誤って漏洩・二重計上されないよう、以下の4原則をエンジンの不変条件とする。

| 領域 | 原則 | 対象カード例 | 例外・接続先 |
|---|---|---|---|
| **1. 個人サプライ（`Player::supply`）** | カード上（`bag` / `stack` / `irretrievable_bank` / `unique_types` / `pairs`）にある品物は `Player::supply` に**含めない** | `D156`, `D114`, `E027`, `E110`, `E123`, `E162`, `A102`, `D126`, `E040`, `E103` | `E162` の「所持していない建築資材」判定は `Player::supply` のみを見る（カード上資材は未所持扱いに影響しない）。`D107` のみ要確認（U6） |
| **2. 通常得点計算（小麦・野菜・農場）** | カード上の小麦・野菜は最終得点計算の小麦・野菜カテゴリに**含めない**。カード上の未配置畑タイル・柵も農場得点に**含めない** | `D156`（小麦3）, `D114`（小麦2/野菜2）, `A102`, `E040`, `E103`, `B019`, `C019`, `D020`, `E074` | 個人ストックへ回収済み、または農場へ耕作・建設済みのものだけが通常得点へ算入される |
| **3. 家畜収容との分離** | 牧場代替のカード上家畜収容は **`CardAnimalHolding`** で管理し、`Player::animal_count`（通常家畜得点・給餌調理・前提条件）に**含める**。一方、資源コレクション保管（`CardStorageState`）の家畜は分離する | 算入：`B011`, `B012`, `D086`, `E086`, `C148`（交換後の猪）<br>分離候補：`E134`（総合農家） | `C148` の猪は `boar_slot_key` を廃止して `CardAnimalHolding` へ統合する（U7）。`E134` に置いた新生家畜の通常得点除外は U2 で確定 |
| **4. カード固有の参照・得点** | カード固有のボーナス点計算・継続収入は、当該カードの `CardStorageState` を**明示的に指定して**読み取る | `E031`（葦数）, `E038`（木数・1/4/7/10除外）, `E052`（食料数）, `E110`（木数）, `E134`（異種数2/3/4/5→3/5/7/9点） | 他カードの汎用述語（`resource_at_least` 等）から暗黙に読まれない |

### 4.6 保存・再演・ハッシュ・観測・UI/API

- **保存互換とハッシュ**：`PublicState::card_storage` は `card_accumulations`（`src/model.rs:1358-1359`）と同じく `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]` を付与し、`PublicStateHashMaterialV5`（`src/model.rs:1413`）には追加せず `integrity_hash` で改ざん検証する。これにより旧 v5 セーブ・フィクスチャのハッシュ互換を100%保つ。
- **公開情報と観測**：場に出たカード上の保管物（スタックの順序・残高・不可逆バンク・一意集合）はすべて公開情報であり、`PublicState` に置くことで `Observation` への非公開情報漏洩を防げる。
- **プレイヤー決定の接続**：任意積載（`E027`, `E110`）・移動/破棄選択（`E162`）・未所持資材選択（`E162`）・無料大進歩選択（`E027`）・収穫物配置選択（`E134`）は自動決着（F6）を廃止し、既存の `PendingDecision`（または詳細型 `Detail`）へ接続する。`anytime` 起動のもの（`E027` 後半、`C115`, `D114`, `D124`）は V10 の `FreeAction` 受付窓と合流させる。

## 5. 未確定事項（人間判断・一次確認が必要）

以下は本書で確定せず、人間判断または一次資料（Lookout 公式・Compendium v4.1・BGA 実挙動）の確認に付す。

| ID | 論点 | 選択肢 | 根拠の強さ | 影響 |
|---|---|---|---|---|
| U1 | `E123`（資材ためこみ屋）の1イベント消費個数 | (a) 1回の建設/進歩/改築で最上段から複数個を連続使用可（`effects[0].params.multiple_allowed: true`） (b) 1イベントにつき最上位1個のみ（`review.notes` / `unresolved_fields`） | 仕様 JSON 内部で (a) と (b) が直接矛盾。一次確認が必要 | `pop_top_for_payment` の上限（`1` vs `usize::MAX`）とコスト支払い計画 UI |
| U2 | `E134`（総合農家）上に置いた作物・新生家畜の通常得点・繁殖・調理への扱い | (a) サプライ・農場から除外（通常得点・繁殖・調理に含めない） (b) 通常得点に含める | (a) が §4.5 の原則と整合するが公式確認未了 | `E134` の保管先（`CardStorageState` 単独 vs `CardAnimalHolding` 連動） |
| U3 | `E134` のボーナス点変換タイミング | (a) 最終得点計算時（`end_scoring`、`effects[1].trigger`） (b) ゲーム中いつでも1回限り（`anytime`、`notes`・V10計上） | 仕様内で `end_scoring` と「ゲーム中1回限り」が併存 | V10（`anytime` 窓）への依存有無と、変換後にカード上保管物が残るか消えるか |
| U4 | `D158`（マメな会計士）のトリガー対象スペース | (a) ラウンド1〜8の**ラウンドアクションスペースカード**使用時のみ（仕様 `notes` 通り） (b) ラウンド1〜8期間中の**全スペース**使用時（現行 `counter_cards.rs:343`） | 仕様 `notes` は (a) を明記。現行コードが (b) で乖離 | `D158` の発火頻度（1ラウンドあたりの食料蓄積速度が大きく変わる） |
| U5 | `D156`（小売業者）の回収が強制か任意か・片側枯渇時の挙動 | (a) 強制回収・片側のみ残存時は残る側だけ回収 (b) 任意回収 | 仕様 `notes` は「取る」のみで任意性未明記 | `PendingDecision` 要否とテスト契約 |
| U6 | `D107`（釣鐘鋳造師）の「すべてのレンガ」にカード上保管レンガを含むか | (a) 個人サプライのみ（§4.5 原則） (b) カード上保管レンガも含む | 仕様 `unresolved_fields` で未解決と明記 | §4.5 サプライ除外原則の例外有無 |
| U7 | `C148`（泥だらけの入居者）の猪獲得後の再利用・上限 | (a) 猪1頭がカード上にいる間も、移動すれば再びレンガ4→猪1が反復可能 (b) ゲーム中1頭限り／カード上猪の収容枠は恒久 | 仕様 `notes` に2回目以降の明記なし | `CardAnimalHolding` 統合時の容量・反復条件 |
| U8 | `D103`（運河の船頭）のカード上人物の供給源・上限・持続性 | (a) 手元の未配置人物／配置済み人物／一般サプライのどれか (b) ラウンド終了時に帰宅するか永続か | 仕様 `unresolved_fields` で文献未確定と明記 | `CardTokenKind::Person` の実装仕様 |
| U9 | V10（`anytime`）併用カードの接続境界（`E027`, `C115`, `D114`, `D124`, `A102`） | V10 の `FreeAction` 受付窓完成まで `needs_resolution` 維持とするか、非 `anytime` 部分のみ先行実装するか | 現行 `C115`/`E027` は部分実装だが、規約上は `needs_resolution` 維持 | 実装 PR の分割順序と `CardPool` 解放条件 |
| U10 | `E074`（トネリコの木）の柵5本移動時の手元残柵不足の扱い | (a) 手元残柵（`15 - built`）から上限5本まで移す（`up to 5`） (b) 5本未満ならプレイ不可 | 仕様 `notes` に `(up to) 5 fences from your supply` とあり (a) が有力 | `tokens[Fence]` の初期化と手元柵上限チェック |

## 6. 優先度別次アクション（後続 PR の提案）

### P0 — 人間判断・一次確認と既存バグ修正の切り出し

1. **U1（`E123` 複数使用可否）・U2/U3（`E134` 得点除外と発動窓）・U4（`D158` 対象スペース）** を Compendium v4.1 / BGA 実挙動で確定し、`docs/rule-decisions.md` および各仕様 JSON へ反映する。
2. 現行 `src/card_events/counters.rs` の明確な欠陥を修正する先行バグ修正 PR（または §4.2 基盤 PR に統合）：
   - F4：`handle_card_threshold_trigger` の反復フラッシュ修正（`D158` が2回目以降も発火する回帰テスト追加）。
   - F3：`E027`・`E110` のサプライ控除漏れ修正（および F5 の `after_work_phase` / `harvest_start` 位相整合）。
   - F9：`E056` の `LastInTurnOrder` を人数汎用判定（`ctx.player_count` 基準）へ修正。

### P1 — Rust 共通基盤 PR（`CardStorageState` 導入）

3. `src/model.rs` に `CardStorageState`（§4.2 案B）を追加し、`PublicStateHashMaterialV5` 不変・`integrity_hash` 保護・旧セーブ互換テストを整備する。
4. **LIFO スタック基盤**（`peek_top` / `pop_top` / `pop_top_for_payment`）を実装し、単独検証しやすい `E040`（蜂の彫像）・`D126`（畑の耕作者）・`E123`（U1確定後）・`E103`（V01汎用獲得トリガーと連携）へ接続する。
5. **不可逆バンクと非資源トークン**を型分離し、`C148` の猪を `boar_slot_key` から `CardAnimalHolding` へ移行、`D020`/`B019`/`C019` の畑タイルと `E074` の柵を `CardTokenKind` へ移行して実耕作・実残柵減算へ接続する。
6. **得点・サプライ除外の回帰テスト群**を追加する（`D156`/`D114` のカード上小麦が通常得点・種まきに含まれないこと、`E162` のカード上食料が個人ストックへ戻せないこと、`E134` の異種数得点表）。

### P1 — 語彙正本と仕様 JSON の正規化（別 PR）

7. `docs/bga-card-effect-vocabulary.md` の V07 節に §4.1 の正規パラメータ（`storage_mode`, `source`, `irretrievable`, `bottom_to_top`, `destination: "payment"`, `card_storage_threshold_reached`, `card_storage_emptied`）と既存別名の廃止方針を追記する。
8. 代表6件（`D156`, `D158`, `E027`, `E123`, `E134`, `E162`）をはじめとする V07 仕様 JSON を正規語彙へ統一する。

### P2 — V10 接続・UI/観測対応

9. V10（`anytime` フリーアクション受付窓）の基盤完成に合わせ、`E027`（6食料破棄→無料大進歩）・`C115`（葦回収/種まき交換）・`D114`（食料購入）・`D124`（一意品物配置→石1）・`A102`（食料1購入）をプレイヤー選択付きで接続する。
10. `Observation` / ブラウザ UI へ `card_storage` の表示（スタック順、不可逆バンクの鍵アイコン、トークン残数）を追加する。

## 7. 本書 PR の検証

- 変更ファイルは `docs/vocab-design/card-storage-and-stacks.md` のみ（Rust コード・`data/`・`docs/design.md`・`PROGRESS.md`・`docs/card-catalog-ae-audit.csv` は無変更）。
- 軽量 Python 検証ゲート3本をローカル実行し、フル CI / Rust テストは GitHub Actions へ委譲する：

| ゲート | 結果 |
|---|---|
| `python3 scripts/validate_bga_card_specs.py` | 実行確認済み（エラー0件） |
| `python3 scripts/card_verification_blockers.py` | 実行確認済み（問題0件） |
| `python3 scripts/validate_card_catalog.py --report /tmp/catalog-report.json` | 実行確認済み（エラー0件） |

## 8. 参照（リポジトリ内）

- 語彙正本・ギャップ集計：`docs/bga-card-effect-vocabulary.md`（V07 節、および `stack_goods_on_card` / `take_top_good_from_card` / `place_food_on_card` 定義）、`docs/needs-resolution-vocabulary-gap-summary.md`（`V07_CARD_STORAGE` 34件一覧）
- 先行語彙設計書：`docs/vocab-design/improvement-action-remapping.md`、`docs/vocab-design/virtual-action-spaces.md`
- 代表仕様 JSON：`data/bga-card-specs/{D156,D158,E027,E123,E134,E162}.json`、および V07 ギャップ34件・隣接20件の各仕様 JSON
- 本番実装（実測）：
  - `src/model.rs`（`card_uses`:1346、`card_uses_game`:1351、`card_accumulations`:1358-1359、`PublicStateHashMaterialV5`:1413-1427）
  - `src/cards/counter_cards.rs`（B帯:5-132、C帯:135-285、D帯:288-356、E帯:359-529）
  - `src/card_events/counters.rs`（`boar_slot_key`:27-29、カウンタ操作:32-108、`handle_card_empty_trigger`:209-259、`handle_card_threshold_trigger`:263-347、`handle_start_round_gain_from_card`:390-424、`handle_after_harvest_place_on_card`:449-466、`handle_major_improvement_free_from_card`:546-579、畑・柵ハンドラ:693-787、`handle_start_round_card_choice`:791-840）
  - `src/card_animal_hold.rs`（`SlotKind`:32-39、`SlotCapacity`:44-72、`CardAnimalHolding`:76-92、`stored_wood`:87）
