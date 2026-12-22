# 語彙設計：いつでも発動できるフリーアクション基盤（V10: `anytime`）

カード効果の「いつでも（at any time）」「各ラウンドいつでも1回」といった、人物配置を伴わずに任意の合法タイミングで発動できるフリーアクション（語彙分類 **V10**）について、カード仕様 JSON（`data/bga-card-specs/<ID>.json`）、効果語彙（`docs/bga-card-effect-vocabulary.md`）、Rust エンジン（`src/engine.rs` / `src/model.rs` / `src/validation.rs` / `src/cards/`）、および MCTS / AI 探索（`src/mcts.rs` / `src/mcts_puct.rs` / `src/policy.rs`）を一貫して設計するための基盤設計書。

本書は調査と設計のみで、ソースコード・`data/`・語彙正本・台帳の変更は含まない（語彙正本への反映および Rust 実装は後続 PR で行う）。

---

## 1. 対象範囲・基準コミット・実測方法

- **基準コミット**: `main` = `ceb1b80d2af28378ed3bdaa254c5d4071a36b315`（2026-12-14、`feat(cards): implement operation: renovate foundation and A013 Renovation Company (#1162)`）。本書の件数・行番号・型構成はすべてこのコミットで実測した。
- **対象テーマ（V10）**:
  1. `trigger: "anytime"` および `round_purchase_window`（各ラウンドいつでも1回の購入・交換窓）の語彙契約
  2. 合法タイミング境界（Legal Timing Boundaries / `ActionWindow`）と手番所有者・フェイズ制約
  3. 取消／確定境界（Undo / Commit Boundaries）と不可逆バリアの定義
  4. 決定論的再演ハッシュ（`state_hash` v5 互換維持・`integrity_hash` 連携・連続実行ループ抑止）
  5. MCTS / PUCT / ポリシー探索における分岐係数爆発の抑制戦略
- **変更範囲（本書 PR）**: `docs/vocab-design/anytime-free-actions.md` の新規追加のみ。`docs/design.md`・`PROGRESS.md`・`docs/card-catalog-ae-audit.csv`・`src/**/*.rs`・`data/` は一切変更しない。
- **実測方法（再現手順は付録 A）**:
  1. 全 840 件の `data/bga-card-specs/*.json` を走査し、`effects[].trigger == "anytime"`、または `review.unresolved_fields` に `anytime` / `いつでも` を含む仕様を全件抽出した（計 32 件）。
  2. 2026-12-04 集計の [`docs/needs-resolution-vocabulary-gap-summary.md`](../needs-resolution-vocabulary-gap-summary.md)（V10 該当 22 件）と照合し、その後の仕様更新で追加・整理されたカード（`B069`・`D046`・`D159`・`E027` および `bga_checked` 済みの `B080`・`B104`・`B157`・`C050`・`E014`・`E086`）を含めて棚卸しした。
  3. 現行エンジンの `FreeAction`・`RecordedAction::Free`・`apply_free`・`execute_free`・`PublicStateHashMaterialV5`・`state_hash`・`integrity_hash`・`MctsPolicy` を本番 Rust コードで直接確認した。
  4. 一次資料はリポジトリ内の仕様 JSON・語彙正本・ギャップ集計までとし、Lookout 公式原文やカード画像は転載しない。公式確認が未了の論点は §9 に未確定事項（U1〜U10）として明記する。

---

## 2. 全体サマリーと分類

### 2.1 対象母数の全体像

| 区分 | 件数 | 内訳・備考 |
|---|---:|---|
| 2026-12-04 集計 V10 該当カード | 22 | `needs-resolution-vocabulary-gap-summary.md` 記載（単独ブロッカー 1 件: `A071`） |
| 現行 `main` 走査で追加検出された `needs_resolution` 該当カード | 4 | `B069` 陶工市 / `D046` ペレット圧縮機 / `D159` 葦売り / `E027` 貯金箱 |
| 現行 `main` 走査で検出された `bga_checked` かつ `trigger: "anytime"` カード | 6 | `B080` 硬磁器 / `B104` 夢羊病者 / `B157` 塩作り / `C050` 厩の庭 / `E014` 伐採のこぎり / `E086` 檻作り（うち `E086` のみ `FreeAction::PlaceWoodOnCard` として本番実装済み） |
| **総棚卸し対象** | **32** | 本番 `FreeAction` 配線済みは **1 件（`E086`）** のみ |

### 2.2 V10 効果の 6 分類（機能・リスク別）

「いつでも」と記述される効果は、状態変更の性質・不可逆性・探索空間への影響によって以下の 6 クラスに大別できる。

| クラス | 性質 | 代表カード | 状態変更・依存基盤 | 探索への影響 |
|---|---|---|---|---|
| **A1. 単一レート食料変換** | 資源→食料の単純変換（無制限） | `C139` 籠造りの妻、`B080` 硬磁器、`B157` 塩作り | 個人ストックのみ（B2） | 給餌・購入時の JIT 畳み込みで実質分岐 0 化可 |
| **A2. 多段・非食料資源変換** | 建築資材間の変換・段階レート交換 | `D162` レンガ焼き、`B032` 煮沸釜、`D114` 種商人 | 個人ストック＋多段レート（B2） | 任意時点での組合せが膨張。JIT 畳み込み＋優越枝刈りが必須 |
| **A3. 頻度制限付き購入・予約** | `once_per_round` / `unlimited` で資源購入や未来ラウンド予約 | `B069` 陶工市、`D122` 粘土運搬人、`C143` 石買い付け人、`D046` ペレット圧縮機、`D106` ウイスキー蒸留者、`E022` ゲストルーム、`C009` 自動水受け皿、`C101` 屋台の所有者 | `card_uses` 台帳＋`round_space_deliveries`（B4） | ラウンド境界や予約枠が絡むため、チェックポイント限定のマクロ行動化が有効 |
| **A4. カード上保管・消費** | カード上への資源蓄積（不可逆含む）と条件付き消費 | `E027` 貯金箱、`D124` 密使、`E086` 檻作り、`E134` 総合農家 | `card_accumulations` / カード保管（B3） | 不可逆預入や閾値発動はチェックポイント評価が必要 |
| **A5. 盤面・農場構造変更** | 畑の作物移動・破棄、改築、柵・厩・部屋の構造変更 | `D013` こて、`A071` 掘り返しシャベル、`C018` 回転鋤、`C057` 生野菜、`C069` 区画整理、`C087` 左官屋、`C094` 厩掃除人、`C050` 厩の庭、`E014` 伐採のこぎり、`B104` 夢羊病者 | 農場盤面・改築・下流イベント発火（B1/B5） | 合法手の詳細パラメータが大きく、下流トリガー連鎖・`PendingDecision` が絡む |
| **A6. 公開市場・他者介入伴う発動** | 無料大進歩獲得、他プレイヤーによる妨害・支払い交渉 | `E027` 貯金箱（大進歩獲得部）、`D159` 葦売り（他者 2 食料で阻止） | 公開市場在庫・他者決定（B6 / V12） | **ハード確定境界**。`D159` は割り込みプロトコル（V12）として別分離が必須 |

### 2.3 結論要旨

1. **現行エンジンの `apply_free` はタイミング窓・手番所有者・中断再開（`PendingDecision`）を持たない**。`src/engine.rs:2012-2046` は `finished` と `pending.is_some()` のみを検査し、非手番プレイヤーの呼び出しも拒否しない。また `FreeAction` は 6 変種の閉じた列挙型で、カード固有効果は `E086`（`PlaceWoodOnCard`）が直接バリアント追加された先例が 1 件あるのみである。
2. **語彙側は `trigger: "anytime"` に 4 つの必須契約を付与して統一する**（§5）：`allowed_windows`（受付窓）、`frequency`（頻度上限）、`commit_boundary`（取消可否）、`triggers_downstream`（下流イベント発火の有無）。`round_purchase_window` は別トリガーに分裂させず、`trigger: "anytime"` + `frequency: "once_per_round"` のプロファイルとして吸収する。
3. **エンジン側は単一汎用バリアント `FreeAction::CardAnytime` と `ActionWindow` ゲートを導入する**（§6.1〜6.2）。`apply_free` を `Transition` 対応の `apply_free_with_transition` へ拡張し、`E027`（大進歩選択）や `D013`（石改築）のようなサブ決定を既存 `PendingDecision` 機構へ合流させる。
4. **取消／確定境界は「非公開情報公開・他者介入・共有資源変更・フェイズ越境・明示不可逆」をハードバリアとする**（§6.3）。決定論的再演ハッシュは `LOG_VERSION=5` の `state_hash()`（`PublicStateHashMaterialV5`）を一切変更せず、V10 の新規状態・使用回数台帳は既存 `integrity_hash()` で保護する（§6.4）。
5. **MCTS / AI 探索は「エンジン合法性」と「探索展開」を厳格に分離し、4 層の分岐抑制（JIT 畳み込み・正規順序/優越枝刈り・マクロ行動化・ロールアウト決定論化）を採用する**（§6.5）。これにより、無制限変換カードが複数場に出ても探索木の実効分岐係数を抑えられる。

---

## 3. 現行エンジンの表現力とギャップ（実測）

### 3.1 現行の関連部品（`src/` 実測）

| 部品 | 場所 | 現状の仕様・役割 |
|---|---|---|
| `FreeAction` enum | `src/engine.rs:233-272` | 6 変種：`ConvertCrop` / `CookAnimal` / `DiscardGood` / `DiscardAnimal` / `PlaceWoodOnCard`（`E086` 専用）/ `RearrangeAnimals` |
| `RecordedAction::Free` | `src/engine.rs:283-286` | `Event { kind: "free", payload: RecordedAction::Free { player, action }, before, after }` としてイベントログへ記録 |
| `Game::validate_free` | `src/engine.rs:2007-2010` | `self.search_clone()` 上で `apply_free` を試行する読み取り専用合法性プローブ |
| `Game::apply_free` | `src/engine.rs:2012-2046` | トランザクションクローン→`event_budget` リセット→`execute_free`→`check_free_action_or_full`→ハッシュ記録→コミット |
| `Game::execute_free` | `src/engine.rs:3562-3664` | 6 変種の実行本体。末尾で `card_animal_hold::enforce_capacity` を呼ぶ。戻り値は `Result<()>` |
| `PublicStateHashMaterialV5` / `state_hash` | `src/model.rs:1413-1482`, `:1816-1842` | `LOG_VERSION=5` 固定の 7 要素 SHA-256 ハッシュ。`card_uses`・`card_uses_game`・`card_accumulations`・`round_space_deliveries`・`pending` は意図的に除外 |
| `Game::integrity_hash` | `src/model.rs:1865` 以降 | `state_hash()` に加え、`well_food_schedule`・`pending`・`event_budget`・`card_uses`・`card_uses_game`・条件付きで `card_accumulations` / `round_space_deliveries` を網羅 |
| `MctsPolicy` / `Node` | `src/mcts.rs:25-56` | `Node { children: BTreeMap<Space, usize> }`。木探索の分岐は労働配置スペース（`Space`）のみであり、`FreeAction` は木の枝に含まれない |

### 3.2 ギャップ一覧（F1〜F8）

- **F1 受付窓と手番所有者の検証が欠如**: `apply_free`（`src/engine.rs:2013-2018`）は `!finished` と `player < players.len()` と `pending.is_none()` のみを確認する。`player == self.public.active_player` の検査がなく、非手番プレイヤーが任意のタイミングで `apply_free` を呼べてしまう。収穫の給餌フェイズ内・労働フェイズ前後などの位相（`ActionWindow`）概念も存在しない。
- **F2 カード固有の `FreeAction` がスケールしない**: `E086` は `FreeAction::PlaceWoodOnCard` として列挙型に直接追加されたが、V10 対象 20〜30 枚をすべてトップレベル変種にすると、`execute_free`・`validation.rs`・API/UI のマッチ分岐が肥大化し、定義駆動の語彙設計と乖離する。
- **F3 `PendingDecision` / `Transition` を返せない**: `apply_free` は `self.pending.is_some()` を一律拒否し、`execute_free` は `Result<()>` を返す。そのため、(a) `E027` の無料大進歩建設（市場選択＋かまど交換＋即時パン焼き）や `D013` の石改築（改築後トリガー発火）のようにサブ決定を伴うフリーアクションを表現できず、(b) 給餌フェイズ中やコスト支払い中の一時停止窓から `C139` 等の食料変換を挟む経路がない。
- **F4 頻度制限台帳との未接続**: `PublicState` には `card_uses`（ラウンド単位）と `card_uses_game`（ゲーム単位）が既に存在するが、`execute_free` はこれらを参照・更新しない。`D122`・`C143`・`D046`・`E022` の `once_per_round` や `E134` の `once_per_game` を強制する共通ゲートがない。
- **F5 取消／確定境界（Undo / Commit）が未定義**: `apply_free` は呼び出しごとに即座に `log.events` に確定追記する。人間 UI や探索プレビューにおいて「どこまで巻き戻せて、どの操作を越えたら不可逆か」の規則がエンジン契約として明文化されていない。
- **F6 連続実行の順序正規化と無限ループ抑止が不足**: `apply_free` は呼び出しごとに `next.event_budget = DEFAULT_EVENT_BUDGET` をリセットする（`src/engine.rs:2027`）。単発の `apply_free` 内部ではなく「同一手番内に連続発行される複数回の `apply_free`」に対する上限や、循環変換（A→B→A）の抑止規則がない。
- **F7 合法フリーアクションの列挙・ヒント API が不在**: `legal_spaces` や `detail_hints` に相当する `legal_free_actions(player)` が存在せず、UI（`web/`）や AI ポリシーが「今どのカードの anytime 効果が発動可能か」を問い合わせる標準経路がない。
- **F8 MCTS / AI 探索への統合方針が未整備**: `MctsPolicy`（`src/mcts.rs:44`）は `Space` のみを子ノードキーとし、`FreeAction` を全く展開しない。逆に `FreeAction` を単純に子ノードへ追加すると、`C139` や `D162`・`B069` の存在だけで 1 手番あたりの分岐係数が爆発し、既定の `simulations: 48, tree_depth: 3` の探索品質が崩壊する。

---

## 4. 代表カード 6 枚および V10 対象カード群の分析

### 4.1 代表カード 6 枚の個別分析

本設計の要件を網羅する代表 6 枚（`data/bga-card-specs/{B069,C139,D013,D122,D162,E027}.json`）の特性を整理する。

| ID | カード名 | 種類 | クラス | 発動頻度 | 効果要約（仕様 JSON 準拠） | V10 設計で検証すべき固有要件 |
|---|---|---|---|---|---|---|
| **B069** | 陶工市 (Potters Market) | 小進歩 | A3 | `unlimited` | いつでもレンガ 3 + 食料 2 を支払い、次の 2 ラウンドスペース（最大 R14）に野菜 1 ずつを予約配置。各ラウンド開始時に回収。 | 無制限連続実行（資源が続く限り複数回可）、`round_space_deliveries`（B4）との結合、R13/R14 切り捨て規則（`B069-round-13-cap`）、`integrity_hash` への反映 |
| **C139** | 籠造りの妻 (Basketmaker's Wife) | 職業 | A1 | `unlimited` | プレイ時：葦 1 + 食料 1。いつでも：葦 1 → 食料 2 に変換。 | 給餌フェイズ内・通常手番内の両方での受付窓、任意数量の一括変換（`quantity` パラメータ化による分岐抑制）、MCTS での JIT 食料畳み込み |
| **D013** | こて (Trowel) | 小進歩 | A5 | 構造上限（石の家まで） | いつでも石の家へ改築できる（木の家・レンガの家の両方からのテスト ID `D013-wood-house` / `D013-brick-house` あり。V04 側は `cost_exchange` 解消済み）。 | 農場構造の不可逆変更、既存改築処理・`after_renovation` トリガーの発火要否（U3）、手番内での労働配置前後における前提条件変化（例：改築後に石の家前提カードを出す） |
| **D122** | 粘土運搬人 (Clay Carrier) | 職業 | A3 | `once_per_round` | プレイ時：レンガ 2。各ラウンドいつでも 1 回：食料 2 → レンガ 2 を購入。 | `card_uses` 台帳によるラウンド単位 1 回制限、ラウンド開始時の自動リセット、食料→建築資材変換の JIT 畳み込み（部屋建設・大進歩購入前の資源調達） |
| **D162** | レンガ焼き (Clay Firer) | 職業 | A2 | `unlimited` | プレイ時：レンガ 2。いつでも：レンガ 2 → 石 1、またはレンガ 3 → 石 2 に変換（Compendium v4.1 解釈確定）。 | 単一カード内の**複数レート選択**（2:1 と 3:2 の最適組合せ）、非食料の建築資材変換、数量展開時の分岐爆発抑止（例：レンガ 6 を `2+2+2` で石 3 にする劣位手を枝刈りし `3+3` の石 4 に正規化） |
| **E027** | 貯金箱 (Piggy Bank) | 小進歩 | A4 + A6 | `every_use`（6 食料毎） | 労働フェイズ終了時に個人ストックから食料 1 をカード上へ不可逆移動可。いつでもカード上の食料 6 を破棄して大進歩 1 枚を無料で建設（Compendium v4.1 / BGA #150643 解釈確定）。 | カード上保管（`card_food_bank`、V07）の不可逆預入バリア、公開市場（`improvement_market`）からの大進歩取得（ハード確定境界）、`PendingDecision` / `Detail::Buy` との接続、即時パン焼き・かまど交換の扱い（U4） |

### 4.2 全棚卸し対象 32 件の一覧（`main` `ceb1b80` 実測）

| ID | カード名 | 種類 | 仕様状態 | 現行 `trigger` / 頻度 | クラス | 備考（他基盤との複合関係） |
|---|---|---|---|---|---|---|
| `A071` | 掘り返しシャベル | 小進歩 | `needs_resolution` | `effects: null` | A5 | **V10 単独ブロッカー**。畑から空畑への作物移動 |
| `B032` | 煮沸釜 | 小進歩 | `needs_resolution` | `anytime` / `every_use` | A2 | 多段交換（小麦 1/3/5）。V04 複合 |
| `B069` | 陶工市 | 小進歩 | `needs_resolution` | `anytime` / `unlimited` | A3 | 代表 6 枚。V09 予約配置と複合 |
| `B080` | 硬磁器 | 小進歩 | `bga_checked` | `anytime` / `every_use` | A1 | 仕様確定済み・エンジン未接続 |
| `B104` | 夢羊病者 | 職業 | `bga_checked` | `anytime` / `unlimited` | A5 | 仕様確定済み・エンジン未接続 |
| `B157` | 塩作り | 職業 | `bga_checked` | `anytime` / `every_use` | A1 | 仕様確定済み・エンジン未接続 |
| `C009` | 自動水受け皿 | 小進歩 | `bga_checked` | `on_play`（購入窓未配線） | A3 | ギャップ集計 V10 対象。購入窓と収容条件 |
| `C018` | 回転鋤 | 小進歩 | `needs_resolution` | `passive`（暫定）/ `every_use` | A5 | 栽培中畑の品物破棄＋耕作 |
| `C050` | 厩の庭 | 小進歩 | `bga_checked` | `anytime` / `unlimited` | A5 | 仕様確定済み・エンジン未接続 |
| `C057` | 生野菜 | 小進歩 | `needs_resolution` | `passive`（暫定）/ `every_use` | A5 | 畑上の野菜最上段の食料変換 |
| `C069` | 区画整理 | 小進歩 | `needs_resolution` | `anytime` / `every_use` | A5 | 農場区画の組み替え |
| `C087` | 左官屋 | 職業 | `needs_resolution` | `effects: null` | A4+A5 | カード上の石部屋保管（V07）＋任意建設 |
| `C094` | 厩掃除人 | 職業 | `needs_resolution` | `anytime` / `every_use` | A5 | 人物未配置アクション付与（V05 複合） |
| `C101` | 屋台の所有者 | 職業 | `needs_resolution` | `passive`（暫定）/ `once_per_round` | A3 | ラウンド1回任意タイミング交換 |
| `C104` | コレクター | 職業 | `needs_resolution` | `passive` + `after_worker_space` | A3 | 仮想アクションスペース（V13）が主因 |
| `C115` | 種まき人 | 職業 | `needs_resolution` | `after_improvement` | A4 | カード上保管（V07）＋V01/V02 複合 |
| `C139` | 籠造りの妻 | 職業 | `needs_resolution` | `anytime` / `unlimited` | A1 | 代表 6 枚。葦 1 → 食料 2 |
| `C143` | 石買い付け人 | 職業 | `needs_resolution` | `passive`（暫定）/ `once_per_round` | A3 | 次ラウンド以降、各ラウンド1回 2 食料 → 1 石 |
| `D013` | こて | 小進歩 | `needs_resolution` | `effects: null` | A5 | 代表 6 枚。いつでも石改築（V10 残課題） |
| `D046` | ペレット圧縮機 | 小進歩 | `needs_resolution` | `effects: null` | A3 | 1R1回任意で葦 1 → 次 4R に食料 1 予約（V09 複合） |
| `D106` | ウイスキー蒸留者 | 職業 | `needs_resolution` | `on_play` のみ起票 | A3 | 任意発動＋`current+2` 予約（V09 複合） |
| `D114` | 種商人 | 職業 | `needs_resolution` | `effects: null` | A2+A4 | カード上保管（V07）＋任意交換 |
| `D122` | 粘土運搬人 | 職業 | `needs_resolution` | `passive`（暫定）/ `always` | A3 | 代表 6 枚。1R1回 2 食料 → 2 レンガ |
| `D124` | 密使 | 職業 | `needs_resolution` | `passive`（暫定）/ `always` | A4 | ユニーク種別制約付き任意配置（V07 複合） |
| `D130` | 日曜大工 | 職業 | `needs_resolution` | `passive`（暫定）/ `always` | A5 | 労働フェイズ終了時条件（V01/V05 複合） |
| `D159` | 葦売り | 職業 | `needs_resolution` | `effects: null` | A6 | いつでも葦 1 → 食料 3 に対し他者が食料 2 で阻止（V12・BGA 永久無効化） |
| `D162` | レンガ焼き | 職業 | `needs_resolution` | `effects: null` | A2 | 代表 6 枚。レンガ 2→石 1 / レンガ 3→石 2 |
| `E014` | 伐採のこぎり | 小進歩 | `bga_checked` | `anytime` / `every_use` | A5 | 仕様確定済み・エンジン未接続 |
| `E022` | ゲストルーム | 小進歩 | `needs_resolution` | `round_end`（暫定）/ `once_per_round` | A3 | 各ラウンドいつでも1回発動 |
| `E027` | 貯金箱 | 小進歩 | `needs_resolution` | `after_work_phase` + `anytime` | A4+A6 | 代表 6 枚。不可逆食料保管＋無料大進歩 |
| `E086` | 檻作り | 職業 | `bga_checked` | `anytime` / `always` | A4 | **唯一の本番実装済み**（`FreeAction::PlaceWoodOnCard`） |
| `E134` | 総合農家 | 職業 | `needs_resolution` | `harvest` + `end_scoring` | A4 | カード上保管（V07）＋ゲーム中1回発動 |

---

## 5. 語彙設計案（仕様 JSON 側のデータ契約）

`docs/bga-card-effect-vocabulary.md` への追記は後続 PR とし、本書では仕様 JSON の統一契約を定義する。

### 5.1 `trigger: "anytime"` の必須属性契約

`effects[].trigger == "anytime"` を持つ効果は、以下のメタデータを明示する（未指定で曖昧な「いつでも」を残さない）。

| フィールド | 型 / 許可値 | 意味・既定値 |
|---|---|---|
| `trigger` | `"anytime"` | 正本トリガー名（`any_time` 等の別名は禁止。Issue #423 準拠） |
| `optional` | `true`（必須） | フリーアクションは常に任意発動 |
| `decision_owner` | `"owner"`（必須） | 発動主体は所有者（他者割り込みを伴う `D159` は後続ステップ側で `affected_player` を扱う） |
| `frequency` | `"unlimited"` \| `"once_per_round"` \| `"once_per_game"` \| `"once_per_turn"` | 発動上限。`every_use` や `always` を `anytime` に流用せず、この 4 種に正規化する |
| `duration` | `"permanent"` \| `"per_round"` | 権限の持続期間（通常は `"permanent"`） |
| `snapshot` | `"live_state"`（必須） | 発動瞬間の最新状態で条件・コスト・効果を評価する |
| `window`（新規拡張オブジェクト） | `{ allowed_windows, allow_batch_quantity, commit_boundary, triggers_downstream }` | 下記 §5.2 で定義する V10 実行窓契約 |

### 5.2 `window` オブジェクトの語彙定義

```json
{
  "allowed_windows": [
    "own_turn_before_work",
    "own_turn_after_work",
    "harvest_feeding"
  ],
  "allow_batch_quantity": true,
  "commit_boundary": "reversible_until_barrier",
  "triggers_downstream": false
}
```

- **`allowed_windows`**（非空配列、閉じた列挙）:
  - `"own_turn_before_work"`: 労働フェイズの自分の手番で、人物を配置する直前（資源・前提条件の準備に使える）
  - `"own_turn_after_work"`: 労働フェイズの自分の手番で、人物配置と即時効果・保留決定が完了した後、次プレイヤーへ手番を渡す直前（手番終了確定前）
  - `"harvest_feeding"`: 収穫の給餌フェイズで、自分が食料供給計画を確定する前（資源→食料変換・食料調達に使える）
  - `"harvest_breeding_before"`: 収穫の繁殖フェイズ直前（`E086` のような家畜収容力確保・家畜配置調整に使える）
  - `"round_start_after_setup"`: ラウンド準備（累積補充・ラウンドカード公開）完了後、最初の人物配置前（`round_purchase_window` 系）
  - `"any_active_window"`: 上記のうち所有者が行動権を持つ全窓（`own_turn_before_work` + `own_turn_after_work` + `harvest_feeding` + `harvest_breeding_before`）の短縮表記
- **`allow_batch_quantity`**（bool）: `unlimited` 変換（`C139`・`D162`・`B069` 等）を単一 `FreeAction` の `quantity: u32` で一括実行できるか。`true` にすることでログ長と探索分岐を同時に削減する。
- **`commit_boundary`**:
  - `"reversible_until_barrier"`: 同一手番内の次ハードバリアまで取消対象になり得る（純資源変換・自分の農場内配置など）
  - `"hard_commit_immediate"`: 実行時点で即座にハード確定（公開市場からの大進歩取得 `E027`、他プレイヤーへの影響、`irretrievable` 保管など）
- **`triggers_downstream`**（bool）: このフリーアクションの結果として `after_renovation`・`after_improvement`・`after_good_gain` 等の下流カードトリガーを発火させるか（`D013`・`E027` のような重要論点は U3/U4 で確定後に設定）。

> **`round_purchase_window` の扱い**: `docs/bga-card-effect-vocabulary.md` V10 節に挙がる `round_purchase_window` は独立した `trigger` ではなく、`trigger: "anytime"` + `frequency: "once_per_round"` + `allowed_windows: ["own_turn_before_work", "own_turn_after_work", "harvest_feeding"]` のプロファイルとして表現を統一する（`D122`・`C143`・`C101`・`E022`・`D046` を同一機構で処理できる）。

### 5.3 代表 6 枚の正規化仕様スケッチ（参考）

- **`C139`（籠造りの妻）**: `trigger: "anytime"`, `frequency: "unlimited"`, `allowed_windows: ["any_active_window"]`, `allow_batch_quantity: true`, `commit_boundary: "reversible_until_barrier"`, `steps: [exchange(reed 1 -> food 2)]`。
- **`D122`（粘土運搬人）**: `trigger: "anytime"`, `frequency: "once_per_round"`, `allowed_windows: ["own_turn_before_work", "own_turn_after_work"]`, `allow_batch_quantity: false`, `steps: [exchange(food 2 -> clay 2)]`。
- **`D162`（レンガ焼き）**: `trigger: "anytime"`, `frequency: "unlimited"`, `allowed_windows: ["own_turn_before_work", "own_turn_after_work"]`, `allow_batch_quantity: true`, `steps: [multi_rate_exchange([{clay 2 -> stone 1}, {clay 3 -> stone 2}])]（V04 連携）`。
- **`B069`（陶工市）**: `trigger: "anytime"`, `frequency: "unlimited"`, `allowed_windows: ["own_turn_before_work", "own_turn_after_work"]`, `allow_batch_quantity: true`, `steps: [spend(clay 3), spend(food 2), place_on_round_spaces(vegetable 1, next_n=2, overflow="discard")]（V09 連携）`。
- **`D013`（こて）**: `trigger: "anytime"`, `frequency: "once_per_game"`（または条件 `house_is != stone`）, `allowed_windows: ["own_turn_before_work", "own_turn_after_work"]`, `commit_boundary: "hard_commit_immediate"`, `steps: [renovate(target="stone", cost_exchange=...)]`。
- **`E027`（貯金箱）**: 効果 0 は `trigger: "after_work_phase"`, `add_to_card_storage(food 1, source="owner", irretrievable=true)`。効果 1 は `trigger: "anytime"`, `conditions: [card_food_at_least(6)]`, `allowed_windows: ["own_turn_before_work", "own_turn_after_work"]`, `commit_boundary: "hard_commit_immediate"`, `steps: [take_from_card_storage(food 6, destination="supply"), grant_action(major_improvement, free=true)]`。

---

## 6. エンジン基盤設計案（V10 コア 5 柱）

### 6.1 合法タイミング境界（Legal Timing Boundaries / `ActionWindow`）

Agricola: Revised Edition（2016）の公式ルール上、「いつでも」のフリーアクション（作物の食料変換・家畜の調理・家畜の再配置・およびカードの `anytime` 能力）は無秩序な割り込みではなく、**自分が行動権を持つ合法窓**の中で原子操作の切れ目に実行される。

エンジン内部では現行のフェイズ状態から決定論的に導出される `ActionWindow` を定義する（`PublicState` に冗長な永続フラグを増やさず、可能な限り既存状態から導出する）。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionWindow {
    /// 労働フェイズ：active_player が人物配置を行う直前
    OwnTurnBeforeWork,
    /// 労働フェイズ：人物配置と付随 PendingDecision 完了後、手番確定前（任意の後処理窓）
    OwnTurnAfterWork,
    /// 収穫：給餌フェイズ中（食料供給計画の確定前）
    HarvestFeeding { player: usize },
    /// 収穫：繁殖フェイズ直前（収容力確保・家畜配置調整）
    HarvestBeforeBreeding { player: usize },
    /// ラウンド準備完了直後（ラウンドカード公開済み・最初の人物配置前）
    RoundStartAfterSetup,
    /// 受付不可（ゲーム終了、他アクション解決途中、非対象 PendingDecision 中）
    Closed,
}
```

#### 合法性ゲート（不変条件）

1. **手番所有者一致（Active-Player Ownership）**:
   - `OwnTurnBeforeWork` / `OwnTurnAfterWork` では `player == self.public.active_player` を必須とする（現行 F1 の解消）。
   - **重要**: 既存の `ConvertCrop` / `CookAnimal` / `DiscardGood` / `DiscardAnimal` / `RearrangeAnimals` / `PlaceWoodOnCard` については、既存テストが非手番から `apply_free` を呼んでいないか実装 PR 時に確認し、後方互換に問題がなければ同じ手番所有者ゲートへ統一する（U1）。
2. **解決中再入の禁止（No Mid-Action Re-Entrancy）**:
   - `execute_work` の途中や `self.pending.is_some()` の間は原則 `ActionWindow::Closed` とする。
   - 例外は「コスト支払い・給餌不足解消のために食料/資源変換のみを許可する専用サブ窓」を明示的に開く場合（例：`FeedingChoice` 中の A1/A2 変換）に限定し、構造変更（A5）や大進歩獲得（A6）の再入は厳禁とする。
3. **非手番プレイヤーの割り込み（Out-of-Turn Interrupt）の分離**:
   - Agricola 2016 では原則として他プレイヤーの手番中に自分の `anytime` 能力で割り込むことはできない（U2）。
   - `D159`（葦売り：他プレイヤーが 2 食料払って阻止できる）のような明示的な交渉・妨害プロトコルは V10 の `ActionWindow` に混ぜず、V12（`decision_owner: affected_player` の `PendingDecision` 応答チェーン）として別設計にする（しかも `D159` は BGA 永久無効化カード）。
4. **公開情報前提**:
   - `ActionWindow` とカードの `anytime` 発動可否は `PublicState`（プレイ済みカード・資源・盤面・`card_uses`・公開市場）のみで判定でき、非公開情報（相手の手札や未公開ラウンドカード）に一切依存しない。

### 6.2 汎用 `FreeAction::CardAnytime` と `Transition` 対応

既存の 6 変種（`ConvertCrop`, `CookAnimal`, `DiscardGood`, `DiscardAnimal`, `PlaceWoodOnCard`, `RearrangeAnimals`）は旧セーブおよび `LOG_VERSION=5` 互換のためそのまま保持し、列挙末尾に単一の汎用変種を追加する。

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnytimePayload {
    /// パラメータなし（単発実行。例：D122 1回分、A071 等で詳細別指定でない場合）
    Simple,
    /// 一括数量指定（例：C139 葦N→食料2N、B069 予約N回）
    Quantity(u32),
    /// 多段レート選択＋数量（例：D162 レート0をa回・レート1をb回）
    RateMix(Vec<(u8, u32)>),
    /// 農場座標・畑操作（例：A071 移動元/移動先、C018 対象畑）
    FarmCells(Vec<usize>),
    /// 改築・進歩購入等の既存 Detail 委譲（例：D013 石改築、E027 無料大進歩）
    ActionDetail(Box<Detail>),
}

// FreeAction 末尾へ追加（既存 6 変種の serde 表現を壊さない）
FreeAction::CardAnytime {
    card_id: String,
    #[serde(default)]
    effect_index: u8,
    #[serde(default)]
    payload: AnytimePayload,
}
```

#### 実行・検証・列挙 API の統一

- **`Game::current_action_window(&self, player: usize) -> ActionWindow`**: 現在 `player` に開いている窓を返す純関数。
- **`Game::legal_anytime_actions(&self, player: usize) -> Vec<FreeAction>`**: 所有者の `played_cards` を走査し、`trigger == Anytime` かつ `allowed_windows`・`frequency`（`card_uses` / `card_uses_game`）・`conditions`・支払い可否を満たす合法な `FreeAction::CardAnytime` 候補を列挙する（無制限数量は代表値または上限付き構造としてヒント側で表現）。
- **`Game::apply_free_with_transition(&mut self, player: usize, free: FreeAction) -> Result<Transition>`**:
  - 既存の `apply_free` は内部で `apply_free_with_transition` を呼び、`Transition::Paused` が返った場合はエラー（または非対話互換ゲート）にするラッパーとして残す。これにより既存呼び出し元を壊さず、`E027` や `D013` のような `PendingDecision` を伴うフリーアクションを安全にサポートできる。
  - `frequency == OncePerRound` は `public.card_uses` をインクリメントし、`OncePerGame` は `public.card_uses_game` をインクリメントする（既存の台帳と検証をそのまま再利用）。

### 6.3 取消／確定境界（Undo / Commit Boundaries）

「いつでも」フリーアクションは、人間プレイヤー（Web UI）の操作ミス救済および AI 探索のロールバックの両面で、**どこまで取消（Undo）可能で、どこから確定（Commit）か**の明確な契約が必要である。

#### ハード確定バリア（Hard Commit Barriers）

以下のいずれかが発生した瞬間、直前までのすべてのフリーアクションは**不可逆確定（Hard Commit）**となり、それ以前へは巻き戻せない。

| バリア種別 | 具体例 | 不可逆にする理由 |
|---|---|---|
| **B-1. 非公開情報の公開** | ラウンドカードの新規公開、`pick_random_from_hand` 等の乱数消費・無作為抽出、未公開情報の開示 | 情報漏洩後の巻き戻し（チート／再試行）を構造的に防止 |
| **B-2. 共有状態の変更・他者影響** | `E027` による公開市場からの大進歩取得、盤面累積スペースの変更、他プレイヤーへの資源移転・課税・応答要求 | 共有リソース競合や他プレイヤーの意思決定前提を壊さないため |
| **B-3. 労働配置・フェイズ越境** | 人物配置（`RecordedAction::Work`）の確定、給餌計画の確定、労働フェイズ終了・ラウンド終了 | 手番境界・収穫解決の原子性を保証 |
| **B-4. カード明示の不可逆操作** | `E027` 貯金箱のカード上への食料預入（`irretrievable: true`）、`E110` の返却不可木材配置 | ルール原文・BGA 裁定（#150643）で不可逆と明記されているため |

#### 取消（Undo）のアーキテクチャ境界

- **リプレイログ（`Game::log.events`）は追記専用・不変とする**: 確定したイベントログから事後的にイベントを削除したり、`Undo` イベントをログに混ぜたりしない。これにより、決定論的再演ログは常に「実際に確定した最小手順」のみを保持する。
- **手番内ドラフト／チェックポイント方式（UI / セッション層）**:
  - ハード確定バリアを越えるたびに、セッション層（`src/api.rs` / `src/web.rs`）は `TurnCheckpoint`（確定済み `Game` スナップショット＋イベントログ長）を更新する。
  - 同一手番内で `commit_boundary == ReversibleUntilBarrier` のフリーアクション（例：`C139` の葦→食料、`D122` の食料→レンガ、`RearrangeAnimals`）を積んでいる間は、`TurnCheckpoint` からの巻き戻し（1 手戻し／チェックポイントへ全戻し）を許可する。
  - `commit_boundary == HardCommitImmediate`（例：`E027` 大進歩獲得、`D013` 石改築＋トリガー発火）または `Work` アクションを実行した時点で `TurnCheckpoint` を前進させ、以前の取消スタックを破棄する。
- **エンジン検証の一貫性**: 取消の可否判定に使う `commit_boundary` メタデータはカード定義（`CardDefinition`）に持たせ、エンジン自身が `is_hard_commit(&free) -> bool` を返すことで UI とエンジンの判定ズレを防ぐ。

### 6.4 決定論的再演ハッシュ（Deterministic Replay Hashing）

#### 1. `LOG_VERSION=5` `state_hash()` 互換の厳守

- `src/model.rs:1413` の `PublicStateHashMaterialV5` および `state_hash()`（`:1816-1842`）の 7 要素タプルは**一切変更しない**。これにより、`tests/fixtures/v5/*` を含む既存の全リプレイフィクスチャのハッシュ一致が 100% 維持される。
- `FreeAction::CardAnytime` が変更する資源（`supply`）・農場（`farm`）・家材質（`house`）・大進歩（`improvements` / `improvement_market`）はもともと `PublicStateHashMaterialV5` に含まれているため、これらを伴うフリーアクションの前後で `state_hash()` は自動的に変化を検知する。

#### 2. `integrity_hash()` による V10 付帯状態の完全保護

- `D122`・`C143`・`D046`・`E022` の `once_per_round` 使用回数（`public.card_uses`）、`E134` の `once_per_game` 使用回数（`public.card_uses_game`）、`E027`・`D124` のカード上保管（`public.card_accumulations`）、`B069`・`D046` の未来ラウンド予約（`Player::round_space_deliveries`）、および `PendingDecision` は、**すべて既存の `Game::integrity_hash()`（`src/model.rs:1865` 以降）のハッシュ対象に既に含まれている**。
- したがって、V10 基盤のために新しい永続フィールドを `PublicState` に乱立させる必要はない。万一、カード上の非資源保管や手番内連続フリーアクションカウンタを永続化する必要が出た場合も、既存パターンどおり `#[serde(default, skip_serializing_if = "is_empty")]` で旧セーブ互換を保ち、非空時のみ `integrity_hash()` タプルへ追加する。

#### 3. イベントログと再演の決定論性

- すべての確定した `FreeAction::CardAnytime` は、`Event { player: Some(player), kind: "free", payload: RecordedAction::Free { player, action }, before, after }` として、**実行された正確な順序のまま** 1 件ずつ記録する。
- **暗黙の自動変換を禁止**: エンジンが支払い不足時に `C139` や `D162` をログに書かず裏で自動発動させることは厳禁とする（暗黙変換は再演ログの監査性・プレイヤー選択権・`D162` の 2:1 vs 3:2 選択を壊す）。AI 側で JIT 畳み込みを行う場合も（§6.5）、エンジンへ適用する際は必ず「先に明示的な `RecordedAction::Free` を 1 件（一括数量）発行 → 続けて `RecordedAction::Work` を発行」という決定論的シーケンスへ展開してログに記録する。

#### 4. 連続実行・無限ループ抑止ガード

- 現行 `apply_free` は呼び出しごとに `event_budget` をリセットする（`src/engine.rs:2027`）ため、複数回の連続 `apply_free` による DoS や探索ループを防ぐには、**手番単位のフリーアクション上限**（例：`MAX_FREE_ACTIONS_PER_TURN: u16 = 64`、手番交代・フェイズ遷移時にリセット、非永続または検証カウンタ）を設ける。
- 併せて、`AnytimePayload::Quantity(0)` の拒否、同一レート組合せの非正規入力（例：`RateMix` の重複キーや 0 回指定）の拒否を `validate_free` で強制し、無意味なゼロ変化イベント（no-op）の連打によるログ肥大化を防止する。

### 6.5 MCTS / AI 分岐係数抑制（Branching-Factor Mitigation）

#### 問題の本質（なぜ単純展開できないか）

現行の `MctsPolicy`（`src/mcts.rs:25-56`）は `simulations: 48, tree_depth: 3` を既定とし、`Node.children` は `BTreeMap<Space, usize>`（1 手番あたり概ね 10〜25 分岐）のみを展開する。もし V10 の `anytime` フリーアクションを労働配置と同じ階層の子ノードとして素朴に追加すると：

- 数量展開（例：葦 3 所持の `C139` で 0/1/2/3 個、レンガ 6 所持の `D162` で組合せ 7 通り）
- カード間の順序順列（`B069`・`C139`・`D122`・`D162` が同時に場にあると $4! = 24$ 通りの順序重複）
- 配置前／配置後の 2 窓での重複展開

が乗算され、1 手番の実効分岐係数が 10 倍〜100 倍以上に膨張し、限られたシミュレーション予算内で探索木が深さ 1 すら十分に開かなくなる。

#### 4 層の分岐抑制アーキテクチャ（エンジン合法性との厳格分離）

`docs/design.md` の原則「合法性はエンジン、詳細選択・探索戦略はポリシー分離」を守り、エンジンは全合法 `FreeAction` を受け入れつつ、AI 探索（`src/mcts.rs`・`src/mcts_puct.rs`・`src/policy.rs`）では以下の 4 層で分岐係数を制御する。

| 層 | 戦略 | 対象クラス | 仕組み・効果 |
|---|---|---|---|
| **L1. 必要時自動畳み込み（JIT Folding）** | 変換系フリーアクションを探索木の独立ノードにしない | A1（`C139` 等）、A2（`D162` 等）、A3 の資源購入（`D122`・`C143`） | `DetailPolicy` / `FeedingPolicy` が「このスペース（部屋建設・大進歩購入・改築・給餌）を実行するために不足する資源・食料」を算出し、プレイ済みの A1/A2/A3 変換カードで最小コスト補填できるかを純関数ソルバ（例：`D162` の 3:2 優先最適化）で解く。実行時のみ直前に `RecordedAction::Free` を 1 件展開して発行する。**探索木の分岐増加 = 0**。 |
| **L2. 正規順序と優越枝刈り（Canonical Ordering & Dominance Pruning）** | 複数フリーアクションの順列重複と劣位レートを排除 | A2・A3・A4 | 同一窓内で複数の独立なフリーアクションを候補化する場合、`(card_id, effect_index)` の辞書順に正規化して順列重複（$n! \to 1$）を除去する。また、`D162` における「レンガ 6 → 2:1×3（石 3）」のような厳密劣位手（3:2×2 の石 4 に支配される）は候補生成段階で枝刈りする。 |
| **L3. チェックポイント限定マクロ行動化（Macro-Action Bundling）** | 高価値・構造変更系の `anytime` のみ上限付きで木に含める | A3 予約（`B069`・`D046`）、A5 構造変更（`D013`・`A071`）、A6 市場獲得（`E027`） | 毎手番の全窓で展開せず、意味のある決定点（例：`OwnTurnBeforeWork` の先頭、または `OwnTurnAfterWork`）に限定して、上位 $K$ 個（例：$K \le 3$）のマクロ行動として候補化する。例：`E027` は `card_food >= 6` かつ市場に大進歩が残るときのみ評価、`D013` は改築コスト充足かつ未石家のときのみ 1 候補として提示。 |
| **L4. ロールアウト時の決定論的ルール化** | MCTS プレイアウト内の分岐コストを O(1) に抑える | 全クラス（A1〜A6） | MCTS の高速ロールアウト中では、`FreeAction` の探索分岐を行わず軽量な決定論的ヒューリスティックで処理する（不足時のみ A1/A2 を JIT 変換、`E027` は 6 食料到達で即時最上位大進歩を取得、`B069` は余剰レンガ・食料が閾値以上のときのみ 1 回予約など）。 |

#### 分岐係数への影響見積もり（定性モデル）

- 素朴展開：基本分岐 $b \approx 15$ に対し、V10 カード 3 枚が場にあるだけで実効分岐 $b_{\text{naive}} \gg 150$（探索不能）。
- 4 層抑制後：A1/A2 は L1 により分岐増加 $0$、A3/A5/A6 は L2+L3 により最大 $+K$（$K \le 3$）の加算に留まり、実効分岐は $b_{\text{mitigated}} \approx b + 0\text{〜}3$ に抑えられる。なお、既存 `MctsPolicy` の `Node.children` を `BTreeMap<Space, usize>` から `BTreeMap<SearchMove, usize>`（`SearchMove::Work(Space)` / `SearchMove::AnytimeMacro(MacroId)`）へ拡張するのは後続 AI 基盤 PR の責務とし、V10 エンジン導入 PR ではまず L1（JIT 畳み込み）と L4（ロールアウト対応）から段階導入するのが安全である。

---

## 7. 変更箇所チェックリスト（後続実装 PR 向け）

| 箇所 | 変更内容の概要 |
|---|---|
| `src/engine.rs` `FreeAction` / `AnytimePayload` | `FreeAction::CardAnytime { card_id, effect_index, payload }` を末尾追加（既存 6 変種不変） |
| `src/engine.rs` `current_action_window` / `legal_anytime_actions` | 位相・手番所有者・`pending`・`card_uses` に基づく単一受付窓ゲートと列挙 API |
| `src/engine.rs` `apply_free_with_transition` / `execute_free` | `Transition` 対応のフリーアクション実行経路、頻度台帳更新、手番内上限チェック |
| `src/validation.rs` `check_free_action_or_full` | `CardAnytime` の増分検証（所有者一致・窓合法性・頻度上限・数量非ゼロ・容量強制） |
| `src/model.rs` `state_hash` / `integrity_hash` | `PublicStateHashMaterialV5` は**無変更**。既存 `integrity_hash` が `card_uses` / `card_uses_game` / `card_accumulations` / `round_space_deliveries` / `pending` を保護することを確認（必要時のみ非空条件付き追加） |
| `src/cards/mod.rs` `CardEffect` / `AnytimeSpec` | `AnytimeSpec { allowed_windows, frequency, commit_boundary, triggers_downstream }` と定義駆動の登録構造 |
| `src/api.rs` / `src/web.rs` | `TurnCheckpoint` によるハード確定バリア連動 Undo、合法フリーアクション一覧の UI/API 露出 |
| `src/policy.rs` / `src/mcts.rs` | L1 JIT 資源/食料変換ソルバ（`C139`/`D122`/`D162` 相当）および L3/L4 の段階的統合 |

---

## 8. 検証計画

実装 PR および後続カードバッチ PR では、以下を受け入れゲートとする。

1. **代表 6 枚の仕様テスト契約（`test_case_ids`）**:
   - `B069`: `B069-normal` / `B069-not-activated` / `B069-round-13-cap`（R13 で R14 のみに 1 個配置・R15 非生成、連続 2 回発動で同一ラウンドに 2 個積載）
   - `C139`: `C139-on-play` / `C139-exchange` / `C139-timing-pending`（手番前後・給餌窓での一括変換、葦不足時の拒否）
   - `D013`: `D013-wood-house` / `D013-brick-house`（木→石・レンガ→石の改築可否、既石家での拒否、コスト不足時の状態不変）
   - `D122`: `D122-on-play-gain-brick` / `D122-exchange-food-for-brick`（同ラウンド 2 回目の拒否、次ラウンドでの再解放）
   - `D162`: `D162-on-play-clay` / `D162-clay-to-stone-exchange`（2:1 と 3:2 の個別・複合変換、レンガ 1 での拒否）
   - `E027`: `E027-accumulate` / `E027-build` / `E027-insufficient`（不可逆預入の維持、6 食料未満の拒否、6 食料消費での無料大進歩獲得と市場在庫減）
2. **不変条件テスト（V10 コア）**:
   - 非手番プレイヤーからの `CardAnytime` 呼び出し拒否（`ActionWindow` ゲート）
   - `PendingDecision` 解決中の不正な構造変更フリーアクション再入の拒否
   - `Quantity(0)`・重複レート・手番内連続上限超過の拒否
   - 失敗時の完全トランザクションロールバック（資源・`card_uses`・`log.events` 無変更）
3. **決定論的再演・ハッシュ互換テスト**:
   - V10 フリーアクション連続実行（`B069`・`C139`・`D122`・`D162`・`E027`）を含むゲームの保存→復元→再演で `state_hash()` と `integrity_hash()` が完全一致すること
   - 既存 `tests/fixtures/v5/*` の全フィクスチャで `state_hash()` が 1 バイトも変わらないこと
4. **情報安全性・MCTS 回帰テスト**:
   - `legal_anytime_actions` が相手の手札や未公開ラウンドカードに依存しないこと（観測独立性）
   - `C139` + `D162` + `B069` を場に出した状態で `MctsPolicy` が既定予算内に完走し、分岐爆発・タイムアウトを起こさないこと

---

## 9. 未確定事項・人間判断が必要な点（U1〜U10）

推測でルールを確定させず、公式ルール（2016 年改訂版 Lookout）または BGA 挙動の一次確認が必要な論点を列挙する。

| ID | 論点 | 選択肢 | 根拠と強さ | 決まらない場合の影響 |
|---|---|---|---|---|
| **U1** | 既存 6 種の `FreeAction`（`ConvertCrop` 等）にも `player == active_player` ゲートを一律適用するか | (a) 全 `FreeAction` に適用（既存テストが非手番呼び出しをしていれば修正） (b) `CardAnytime` のみ厳格化し既存 6 種は段階移行 | 現行 `apply_free`（`src/engine.rs:2013`）に手番チェックなし。実測済み（強） | 既存テストの互換性と受付窓契約の一貫性 |
| **U2** | 他プレイヤーの手番中に自分の `anytime` 変換（例：`C139` や `D162`）を発動できるか | (a) 不可（自分の手番・自分の給餌窓のみ） (b) 純資源変換のみ可 | BGA 実挙動・2016 ルールでは通常自分の手番内のみだが一次確認未了（中） | 複数人対局での割り込み同期・再演ログの順序複雑度 |
| **U3** | `D013`（こて）の `anytime` 石改築は `after_renovation` 等の改築後トリガーを発火させるか | (a) 通常改築と同様に全改築トリガーを発火 (b) 改築スペース使用トリガーは不発、改築イベントのみ発火 | 仕様 JSON は `effects: null` で未記載（弱） | `D013` の `triggers_downstream` と `card_events` 接続 |
| **U4** | `E027`（貯金箱）の無料大進歩獲得で、かまど→調理場交換や窯の即時パン焼き・`after_improvement` トリガーは有効か | (a) 通常の `buy_improvement` と同一（即時焼き・トリガー有効、無料のため交換不要） (b) 即時焼き不可 | 仕様備考は Compendium v4.1 / BGA #150643 で「無料建設」まで確定、即時焼き詳細は未記載（中） | `E027` の `Detail` 委譲範囲と `PendingDecision` 設計 |
| **U5** | `B069`（陶工市）で同一ラウンドに 2 回以上発動した場合、次ラウンドの予約野菜は合算取得か・R14 発動は合法か | (a) 合算取得・R14 発動は 0 個配置のため不可（または無意味） (b) R14 でも資源消費して空振り可 | テスト ID `B069-round-13-cap` あり（R13→R14 のみ）。R14 自体は未明記（中） | `B069` の境界バリデーション（R14 拒否か許可か） |
| **U6** | 労働フェイズ中の「人物配置の**後**、手番確定前（`OwnTurnAfterWork`）」を全手番で明示的な終了操作にするか、配置と同時に手番確定するか | (a) `anytime` 能力を所有するプレイヤーのみ後処理窓を開く（または AI/UI で任意） (b) 全手番で自動確定し、`anytime` は配置前または次手番前のみ | 現行エンジンは `Work` 適用直後に `active_player` を進める（強） | 手番終了操作の UI/API 負担と、配置直後の `anytime` 発動可否 |
| **U7** | `D013`（こて）の木の家→石の家直接改築時のコスト（`V04` 解決済みとされる `cost_exchange` の具体式）と、他割引カードとの重畳 | 一次資料で `D013` の正確な改築コスト式を確認 | `D013.json` は `effects: null` のまま（弱） | `D013` の支払い計算と `D013-wood-house` テスト期待値 |
| **U8** | `D159`（葦売り）のような他者妨害プロトコルを V10 に含めるか、BGA 永久無効化カードとして対象外（V12 保留）とするか | (a) V10 対象外とし V12 側で保留 (b) 割り込みプロトコルを V10 に内包 | `D159.json` に「BGA 未実装・永久無効化カード」と明記（強） | V10 実装スコープの肥大化防止（(a) を強く推奨） |
| **U9** | `B080` / `B104` / `B157` / `C050` / `E014` の `bga_checked` 済み 5 枚は、V10 基盤導入時に自動的に本番実装対象へ入れるか | (a) 基盤導入直後の第 1 バッチとして実装 (b) 代表 6 枚と併せて優先順位を再整理 | 5 枚とも `review.status == "bga_checked"` かつ `trigger == "anytime"`（強） | 最初の V10 実装バッチの選定 |
| **U10** | 手番内連続フリーアクション上限（`MAX_FREE_ACTIONS_PER_TURN`）の具体値と、MCTS における L3 マクロ行動上限 $K$ の既定値 | 上限 32 / 64、$K = 2$ / $3$ をベンチマークで調整 | 現行エンジンには未設定（実測済み） | リプレイ安全性と MCTS 探索速度のバランス |

---

## 10. 優先度別次アクション（後続 PR の提案）

### P0: 人間判断・仕様確定（実装の前提）

1. **U1 / U2 / U6**（手番所有者ゲート・非手番発動不可・`OwnTurnAfterWork` の開閉方式）を決定し、V10 受付窓の最終仕様を固定する。
2. **U3 / U4 / U5 / U7**（`D013` 改築コスト・トリガー、`E027` 即時パン焼き、`B069` R14 境界）を一次資料で確定する。
3. **U8**（`D159` を V10 スコープ外・V12 保留とする方針）を合意する。

### P1: 語彙正本・スキーマ整備（別 PR）

1. `docs/bga-card-effect-vocabulary.md` の V10 節へ、§5 の `window` オブジェクト契約（`allowed_windows`・`allow_batch_quantity`・`commit_boundary`・`triggers_downstream`）と `frequency` 正規値（4 種）を追記し、`round_purchase_window` を `anytime` + `once_per_round` へ統合する。
2. 暫定的に `passive` や `round_end` で書かれている V10 仕様 JSON（`C018`・`C057`・`C101`・`C143`・`D122`・`E022` 等）を正規 `trigger: "anytime"` 形へ寄せる。

### P2: エンジン基盤＋段階的カード実装（機構バッチ PR）

1. **Step 1（V10 コア基盤 PR）**: `ActionWindow`・`FreeAction::CardAnytime`・`AnytimePayload`・`legal_anytime_actions`・`apply_free_with_transition`・手番内上限・増分検証を実装し、`v5` ハッシュ不変テストと `integrity_hash` 再演テストを固定する。
2. **Step 2（第 1 バッチ：純変換・頻度制限 A1/A2/A3）**: `C139`・`D122`・`D162`・`B069`（および `bga_checked` 済みの `B080`・`B157`）を一括実装し、併せて `policy.rs` に L1（JIT 資源/食料畳み込み）と L4（ロールアウト対応）を導入する。
3. **Step 3（第 2 バッチ：カード保管・構造変更・市場獲得 A4/A5/A6）**: `A071`（単独ブロッカー）・`D013`・`E027` を実装し、`api.rs` / `web.rs` に `TurnCheckpoint` 連動の Undo/Commit バリアと合法フリーアクション UI を追加する。
4. **Step 4（MCTS 高度化 PR）**: 必要に応じて `MctsPolicy` / `PuctPolicy` に L2（正規順序/優越枝刈り）および L3（チェックポイント限定マクロ行動）を導入し、`paired_eval` / `mcts_profile` で探索時間と勝率を検証する。

---

## 11. 付録

### 付録 A: 再現手順（`main` `ceb1b80` での実測）

```sh
# 基準コミットの確認
git rev-parse HEAD   # ceb1b80d2af28378ed3bdaa254c5d4071a36b315

# V10 / anytime 関連仕様 JSON の全件走査
python3 - <<'PY'
import glob, json
for p in sorted(glob.glob('data/bga-card-specs/*.json')):
    d = json.load(open(p, encoding='utf-8'))
    effs = d.get('effects') or []
    rev = d.get('review') or {}
    unres = ' | '.join(rev.get('unresolved_fields') or [])
    if any(e.get('trigger') == 'anytime' for e in effs) or 'anytime' in unres.lower() or 'いつでも' in unres:
        print(d['card_id'], d['identity']['name_ja'], rev.get('status'), [e.get('trigger') for e in effs])
PY

# Rust エンジン側の FreeAction・ハッシュ・MCTS 箇所の確認
grep -rn 'pub enum FreeAction\|fn apply_free\|fn execute_free\|PublicStateHashMaterialV5\|fn state_hash\|fn integrity_hash' src/
```

### 付録 B: 参照した典拠・リポジトリ内ファイル

- 設計原則・運用方針：`AGENTS.md`、`docs/design.md`、`docs/agents/operations-policy.md`
- 語彙正本・ギャップ集計：`docs/bga-card-effect-vocabulary.md`（`:23` `anytime`、`:208` `any_time` 統一、`:280`・`:342` 保留契約、`:417` 共通基盤 B5、V10 節）、`docs/needs-resolution-vocabulary-gap-summary.md`（`V10_ANYTIME_FREE_ACTION` 22 件）
- 既存の兄弟設計書：`docs/vocab-design/virtual-action-spaces.md`、`docs/vocab-design/improvement-action-remapping.md`
- 代表 V10 仕様 JSON：`data/bga-card-specs/{B069,C139,D013,D122,D162,E027}.json`
- 本番 Rust コード：`src/engine.rs`（`:233-272` `FreeAction`、`:283-286` `RecordedAction::Free`、`:2007-2046` `validate_free` / `apply_free`、`:3562-3664` `execute_free`）、`src/model.rs`（`:1413-1482` `PublicStateHashMaterialV5`、`:1816-1842` `state_hash`、`:1865` 以降 `integrity_hash`）、`src/mcts.rs`（`:25-56` `MctsPolicy` / `Node`）
