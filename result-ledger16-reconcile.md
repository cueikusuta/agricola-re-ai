# 台帳16枚の実装状況照合（ID記載 → 状態）

- 基点: `origin/main` = `6650320`（Merge PR #598）
- ブランチ: `research/deepai-ledger16-reconcile`
- 作業日: 2026-12-03
- 対象: A008 / A062 / A066 / A068 / A104 / A109 / A112 / A134 / A140 / A153 / A052 / A065 / A099 / A101 / A106 / A117
- 方針: **コードは変更しない**。IDの登場箇所を定義・効果実装・テスト・コメント・プリセットに分類し、`data/bga-card-base-ledger.csv` と各仕様JSONの状態だけを実態に合わせる。

## 1. 判定基準

仕様JSONの `review.implementation_status` は `docs/bga-card-specification.md:33` の語彙に従う。

| 状態 | 本照合での意味 |
|---|---|
| `tested` | `CardDefinition` があり、効果がディスパッチャ／得点計算に接続され、カード固有テストが正常・境界・非発動を確認している |
| `implemented` | `CardDefinition` があり効果は接続済み。カード固有テストが無い、または定義・効果の一部だけを確認している |
| `in_progress` | `CardDefinition` はあるが、仕様に対する前提・対象範囲・発動時点のいずれかが未実装で、カードとして未完成 |
| `not_started` | 定義が無い、またはIDがテスト・コメント・プリセットにしか現れない |

台帳の `implementation_status` も同じ語彙を使う（従来は `not_started` / `implemented` の2値だけだったが、`in_progress` は仕様側で既に使われている語彙であり、台帳だけ2値に固定する理由がない）。

確認手順:

1. `src/` 全体で `"<ID>"` を検索し、ファイル別の出現箇所を列挙する。
2. `cards/band_a.rs` の `CardDefinition`（`id:` 行）を定義の根拠とする。
3. `card_events.rs` / `harvest.rs` / `cards/mod.rs` / `score` 側の該当 `CardEffect` 分岐を接続の根拠とする。
4. `tests/` と `src/**/mod tests` のカード固有テストを `tested` の根拠とする。
5. 定義が無く、テスト・コメント・プリセットだけのIDは `not_started` のままにする（今回は該当なし）。

## 2. 16枚の分類と判定

| ID | 定義 | 効果の接続 | カード固有テスト | 判定 | 主な根拠・備考 |
|---|---|---|---|---|---|
| A008 | `src/cards/band_a.rs:191-214` | `OnPlayGain` は `src/card_events.rs:713`。前提は `src/cards/mod.rs:2378,2397` | `src/cards/band_a.rs:827-937`（前提4ケース＋固定入手） | `in_progress` | 仕様の `post_play=left_neighbor_hand` に対し定義は `PlayedArea`（`band_a.rs:213`）。効果本体は実装済みだが「左隣の手札へ渡す」が未接続 |
| A062 | `src/cards/band_a.rs:395-427` | `src/harvest.rs:613-626`（食料供給フェイズの任意交換） | `src/harvest.rs:1088-1145`（正常・0・不足・未所有） | `in_progress` | 台帳の前提は「ストックに小麦2」だが、定義に `Prerequisite` が無く、合法手検査でも小麦2を要求しない。効果本体は実装済み |
| A066 | `src/cards/band_a.rs:301-328` | `src/card_events.rs:973-1000`、`1939-1944` | `tests/a066_feeding_dish.rs`（8テスト） | `tested` | 羊・猪・牛市場、既保有、非発動、保存・再開・再生を確認 |
| A068 | `src/cards/band_a.rs:374-391` | `src/card_events.rs:1084-1092`、`1946-1951` | `tests/a068_asparagus_gift.rs`（12テスト） | `tested` | 柵建設アクションの建てた本数とラウンドの比較、Fencing と FarmRedevelopment の両経路、境界を確認 |
| A104 | `src/cards/band_a.rs:53-72` | `HarvestFieldGain` は `src/card_events.rs:1205` | `tests/a104_wood_harvester.rs`（10テスト） | `tested` | 木材2ちょうど／3以上／0・1、非木材スペース、非消費、保存・再生を確認 |
| A109 | `src/cards/band_a.rs:154-165` | `src/card_events.rs:1745`、`6695` | `tests/ch04_after_improvement_played.rs` | 保留 | 仕様とテストを変更するPR #564がオープン中のため、台帳・仕様とも触らない（競合回避） |
| A112 | `src/cards/band_a.rs:102-120` | `src/card_events.rs:1205`（収穫の畑フェイズ） | `tests/a112_scythe_worker.rs`（6テスト） | `tested` | 仕様側は既に `tested`。出した時の小麦1と畑1枚ごとの追加小麦を確認 |
| A134 | `src/cards/band_a.rs:435-458` | `ScoreBonusRule::FullPastures` は `src/cards/mod.rs:3091` | `tests/a134_full_pastures.rs`（6テスト） | `tested` | 仕様側は既に `tested`。出した時の木1・粘土1と満杯牧場1つにつき1点を確認 |
| A140 | `src/cards/band_a.rs:221-241` | `src/card_events.rs:862-875`、`1685` | `tests/a140_shovel_bearer.rs`（9テスト） | `tested` | 粘土坑→窪地、窪地→粘土坑の両方向、0、使用側の残りを読まないこと、3人以上を確認 |
| A153 | `src/cards/band_a.rs:170-188` | `src/card_events.rs:2405`、`4941` | `tests/a153_b154_animal_count_bonus.rs`（14テスト） | `in_progress` | 仕様・テスト契約の `A153-boundary` は「5頭で出した直後、追加入手0でも3点」を期待するが、実装は入手イベント後のスキャンだけで、出した時点の所持数を判定しない。テスト `no_spurious_fire_on_non_acquisition_action` が非発動を固定している |
| A052 | `src/cards/band_a.rs:335-365` | `src/card_events.rs:1094-1109` | `src/card_events.rs:14194-14356`（定義一致＋7ケース） | `in_progress` | 文献（PR #409）は「ラウンド7以降」を前提とするが、定義に `Prerequisite` が無い。効果本体（森林/小森/林＋猪市場1頭以上→飯2）は実装済み |
| A065 | `src/cards/band_a.rs:244-255` | `src/card_events.rs:1075`（`AfterSowGain`） | `src/cards/band_a.rs:999-1100`（3テスト） | `in_progress` | 文献（PR #409）は「畑3枚以上」を前提とするが、定義に `Prerequisite` が無い。無条件の種まき後の小麦1は実装済み |
| A099 | `src/cards/band_a.rs:23-31` | `ScoreBonusRule::LargePastures` は `src/cards/mod.rs:2976` | `src/cards/band_a.rs:634-659` | `tested` | 2マス牧場は0点、3マス以上1つにつき2点、複数牧場を確認 |
| A101 | `src/cards/band_a.rs:36-44` | `ScoreBonusRule::CookingImprovements` は `src/cards/mod.rs:2982`。判定は `src/model.rs:629-633` | `src/cards/band_a.rs:662-675` | `in_progress` | `Improvement::is_cooking` が暖炉2種・調理場2種だけを数え、文献が対象とする掘り土窯・東洋かまどを含まない。テストも `ClayOven` を対象外として固定している |
| A106 | `src/cards/band_a.rs:76-95` | `HarvestFieldGain` は `src/card_events.rs:1205` | `src/cards/band_a.rs:678-719` | `tested` | 最後の小麦→飯2、最後の野菜→飯1、非発動を確認 |
| A117 | `src/cards/band_a.rs:123-134` | `src/card_events.rs:759`、`2173` | `src/cards/band_a.rs:720-750`、`tests/ch03_onplay_per_count.rs` | `tested` | 前に出した進歩1つにつき木1、0枚、大・小進歩の数え方を確認 |

`src/cards/band_a.rs` 以外に定義は無い。`src/cards/presets.rs` に16枚のIDは出現せず、プリセット由来の誤認は無い。`src/card_events.rs` のID文字列は定義一致テストとディスパッチテスト、`src/harvest.rs` はA062の交換テスト、`src/engine.rs` はA117の効果テストである。

## 3. `in_progress` の内訳（6枚）

1. **A008**: 効果と前提は仕様どおり。仕様の `post_play.destination=left_neighbor_hand` に対し、定義は `PostPlayDestination::PlayedArea`。エンジンには左隣へ渡す経路（`src/card_zones.rs:412`、`src/card_events.rs:6747`）があるが、A008はその経路を使っていない。
2. **A062**: 交換効果は実装済み。仕様の `play.prerequisites` は空、台帳の前提欄は「ストックに小麦2」。文献側の前提をコードが検査していない。
3. **A153**: 入手後のスキャンは実装済み。仕様の `A153-boundary`（5頭所持で出した直後、追加入手0）を満たさず、テストがむしろ非発動を固定している。
4. **A052**: 効果は実装済み。文献の「ラウンド7以降」が定義・合法手検査に無い。
5. **A065**: 効果は実装済み。文献の「畑3枚以上」が定義・合法手検査に無い。
6. **A101**: 得点計算は接続済み。対象の「調理系進歩」が暖炉・調理場4種に限定され、文献の掘り土窯・東洋かまどを含まない。

いずれも**効果の推測実装は行っていない**。前提・対象範囲・発動時点の追加は別タスク（仕様修正またはエンジン語彙拡張）に分離する。

## 4. 保留（1枚）

- **A109**: `data/bga-card-specs/A109.json` と `data/bga-card-tests/A109.json` を変更するPR #564がオープン中。本PRでは台帳・仕様とも変更せず、PR #564の決着後に同じ判定を適用する。コード側は `src/cards/band_a.rs:154-165` に定義があり、`tests/ch04_after_improvement_played.rs` もある。

## 5. 変更した状態

### 台帳 `data/bga-card-base-ledger.csv`（15行）

- `implemented`（9）: A066 / A068 / A104 / A112 / A134 / A140 / A099 / A106 / A117
- `in_progress`（6）: A008 / A062 / A153 / A052 / A065 / A101
- A109は変更しない。
- 台帳全体: `implemented` 35→44、`in_progress` 0→6、`not_started` 805→790（合計840）。

### 仕様JSON `review.implementation_status`（11ファイル）

- `not_started` → `tested`（7）: A066 / A068 / A104 / A140 / A099 / A106 / A117
- `not_started` → `in_progress`（3）: A052 / A065 / A101
- `tested` → `in_progress`（1）: A008
- 既に `tested`（2）: A112 / A134。既に `in_progress`（2）: A062 / A153。
- 仕様全体: `not_started` 759→749、`in_progress` 20→24、`implemented` 45、`tested` 16→22（合計840）。

`scripts/build_bga_card_specs.py` の該当エントリにも同じ状態を反映した（A104 / A099 / A101 / A106 はビルダーに対応エントリが無いためJSONのみ）。

## 6. ゲート（ローカル）

| ゲート | 結果 |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --locked --all-targets --all-features -- -D warnings` | pass |
| `python scripts/validate_bga_card_specs.py` | pass（`errors: []`、840件） |
| `python scripts/card_verification_blockers.py` | pass（`problems: []`） |
| `python scripts/validate_card_catalog.py` | pass（`structure_validation.ok=true`、840行） |
| 統合テスト `a066/a068/a104/a112/a134/a140/a153/ch03` | 8ファイル・95テスト pass |
| `cargo test --lib band_a` | 15 pass |
| `cargo test --lib a052_throwing_axe` | 13 pass |
| `cargo test --lib a062_` | 4 pass |

`cargo test --locked` の全件実行は行わず、PRのActions（`cargo test`）に委ねる。仕様・台帳のカウントは `not_started 749 / in_progress 24 / implemented 45 / tested 22`、台帳は `not_started 790 / in_progress 6 / implemented 44` で一致した。

### Actions（PR #615、HEAD `fa3b525`）

| チェック | 結果 | run |
|---|---|---|
| Rust CI（`CI required` / cargo test / clippy / rustfmt / seeded performance） | pass | [46942980295](https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942980295) |
| Pipeline Gates（spec/catalog/blockers） | pass | [46942980365](https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942980365) |
| BGA Card Spec Contract（`bga-spec-contract`） | pass | [46942980934](https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942980934) |
| Script test suites / Python unittest discovery | pass | [46942980272](https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942980272) |
