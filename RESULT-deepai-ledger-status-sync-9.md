# 台帳・仕様JSONの実装状況 9枚突合（結果）

- ブランチ: `data/deepai-ledger-status-sync-9`（PR #612）
- 基準: `origin/main` = `6650320`（Merge PR #598）
- 作業日: 2026-12-03
- 対象: A015 / A018 / A023 / A024 / A025 / A026 / A085 / A087 / A118
- 目的: `data/bga-card-base-ledger.csv` が `not_started` のままの9枚について、コード内のID記載を「定義」「配線」「言及」に分類し、台帳と `data/bga-card-specs/<ID>.json` の `review.implementation_status` を実態に合わせる。

## 第1章 判定（コード内ID記載の全数確認）

分類基準:

- **定義**: `CardDefinition`（ID文字列つき）または `PassiveRule` の実体があり、カード集合に登録されている。
- **配線**: `CardEffect` の dispatch arm・発動条件・本番ハンドラ、または engine / harvest の実処理に到達する。
- **言及**: テスト名・コメント・policy の分岐・台帳/仕様JSONなど、実装本体でない箇所。

全数確認の結果、9枚すべてに「定義」と「配線」があり、専用テストも存在した。9枚とも `not_started` は実態と不一致。

| ID | 定義 | 効果接続 | 専用テスト | 判定 | 台帳 | 仕様JSON |
| --- | --- | --- | --- | --- | --- | --- |
| A015 | あり | dispatch→Pending→engine 解決 | 統合8本＋契約2 | 実装済み | implemented | not_started→implemented |
| A018 | あり | dispatch→Pending→engine 解決 | 統合9本＋契約2 | 実装済み | implemented | not_started→implemented |
| A023 | あり | dispatch→Pending→engine 解決 | 統合6本＋契約2 | 実装済み | implemented | not_started→implemented |
| A024 | あり | dispatch→Pending→engine 解決 | 統合7本＋契約2 | 実装済み | implemented | not_started→implemented |
| A025 | あり | engine 合法手＋消費 | engine 6本＋契約2 | 実装済み | implemented | implemented（不変） |
| A026 | あり | engine 合法手 | engine 3本＋契約2 | 実装済み | implemented | implemented（不変） |
| A085 | あり | model 収容人数＋engine | engine 1本＋契約3 | 実装済み | implemented | implemented（不変） |
| A087 | あり | engine 改築先＋費用 | engine 3本＋契約3 | 実装済み | implemented | implemented（不変） |
| A118 | あり | harvest 計画実行＋dispatch(休眠) | 統合11本＋契約2 | 実装済み | implemented | tested（不変） |

### A015 大工の手斧

- 定義: `src/cards/after_worker_space.rs:30-41`（`CardDefinition` id `A015`、`AfterWorkerSpaceBuildStable`）
- 効果型: `src/cards/mod.rs:384-391`、集合登録: `src/cards/mod.rs:4234` / `src/registry.rs:1199`
- 配線: `src/card_events.rs:938-949`（dispatch arm）、`1908-1915`（発動条件: 7木以上）、`2350-2361`（イベント条件表）、`4636-4686`（本番ハンドラ）
- Pending: `src/pending.rs:179-186`、`343`（既定解決）、`444`（辞退の意味）
- テスト: `tests/ch03_afterworker_space_cards.rs:333,350,386,417,430,1007,1181,1345`、契約 `data/bga-card-tests/A015.json`（A015-normal / A015-not-triggered）

### A018 車輪鋤

- 定義: `src/cards/after_worker_space.rs:42-52`（id `A018`、`AfterWorkerSpacePlowFields`）
- 効果型: `src/cards/mod.rs:392-397`
- 配線: `src/card_events.rs:950-953`、`1916-1921`、`2362-2365`、`4688-4760`（1ゲーム1回の使用回数を `card_uses_game` に記録: 4712 / 4745）
- 状態: `src/model.rs:885`（`card_uses_game` はラウンドで消えない）、`src/pending.rs:190-196,305-306,347,460`
- テスト: `tests/ch03_afterworker_space_cards.rs:453,470,523,554,575,606,620,1218,1381`、契約 A018-normal / A018-once

### A023 採石事業所

- 定義: `src/cards/after_worker_space.rs:70-80`（id `A023`、`AfterWorkerSpaceImprovementAction` must_spend_stone=true）
- 効果型: `src/cards/mod.rs:404-409`
- 配線: `src/card_events.rs:958-967`、`1928-1932`、`2370-2379`、`4796-4859`（石を払える改善だけを提示）
- Pending: `src/pending.rs:203-205,249,310,354`
- テスト: `tests/ch03_afterworker_space_cards.rs:743,765,830,847,862,1242`、契約 A023-normal / A023-not-triggered

### A024 脱穀板

- 定義: `src/cards/after_worker_space.rs:81-95`（id `A024`、`AfterWorkerSpaceBakeBread`。前提2職業も同一定義内）
- 効果型: `src/cards/mod.rs:410-413`
- 配線: `src/card_events.rs:968-971`、`1933-1937`、`2380-2383`、`4862-4919`、`src/engine.rs:3182`（BakeBread の解決経路）
- Pending: `src/pending.rs:214-216,314,359`
- テスト: `tests/ch03_afterworker_space_cards.rs:887,900,930,957,970,981,1286`、契約 A024-normal / A024-not-triggered

### A025 乳母車

- 定義: `src/cards/presets.rs:2289-2294`、`PassiveRule::BassinetFirstOccupied` は `src/cards/mod.rs:1356-1359`、対応付け `src/cards/mod.rs:2773-2775`
- 配線: `src/engine.rs:677-689`（ラウンド内1回）、`803-855`（対象空間の決定）、`871-897`（使用の消費）、`922-963`（合法手の例外）
- 状態: `src/model.rs:283`（フラグ）、`395`（既定）、`1692`（ラウンド開始リセット）
- テスト: `src/engine.rs:4963,5056,5193,5264,5643,5831`（5831 は保存・復元を含む）、契約 A025-normal / A025-crowded

### A026 寝室

- 定義: `src/cards/presets.rs:2296-2311`、`PassiveRule::SleepingCornerWishForChildren` は `src/cards/mod.rs:1360-1363`、対応付け `2776-2778`
- 配線: `src/engine.rs:690-710`（対象と他者占有の判定）、`956-963`（合法手の例外）
- 状態: `src/model.rs:285,396`
- テスト: `src/engine.rs:5118,5331,5601`、契約 A026-normal / A026-not-triggered
- 注: 「急ぎの子供がほしい」（ModestFamilyGrowth）は基本の「子供がほしい」と別スペースのため意図的に対象外（仕様JSONの notes に明記）。

### A085 家政婦

- 定義: `src/cards/presets.rs:2316-2321`、`PassiveRule::HomekeeperRoomCapacity` は `src/cards/mod.rs:1364-1366`、対応付け `2779-2781`
- 配線: `src/model.rs:538-560`（`homekeeper_extra_capacity`: 畑と牧場に隣接する粘土/石の部屋1つまで）、`src/engine.rs:783,792,3049`（住居容量）
- テスト: `src/engine.rs:5442`、契約 A085-normal / A085-not-triggered / A085-boundary

### A087 修理屋

- 定義: `src/cards/presets.rs:2323-2328`、`PassiveRule::ConservatorWoodToStone` は `src/cards/mod.rs:1367-1370`、対応付け `2782-2784`
- 配線: `src/engine.rs:253-265`（改築先の決定）、`273-285`（`renovation_target`）、`286-299`（費用判定）
- 状態: `src/model.rs:289`
- テスト: `src/engine.rs:5530,5715,5784`、契約 A087-normal / A087-not-triggered / A087-boundary

### A118 樹木庭師

- 定義: `src/cards/presets.rs:1215-1232`、効果型 `src/cards/mod.rs:235-241`
- 配線: `src/card_events.rs:6079-6115`（交換ハンドラ）、`1247-1252` / `2653-2658`（dispatch arm）、`1835-1840`（収穫中は Pending を作らない設計のため dispatch 条件は false）
- 実行: `src/harvest.rs:60`（`a118_wood_buys`）、`129-130`（上限2）、`330-337`（1飯→1木、カード所持と食料を再検査）
- テスト: `tests/harvest_feeding.rs:146-276`（収穫ごと上限2・取り残し Pending なし）、`src/card_events.rs:13803,13841`、契約 A118-normal / A118-boundary
- 仕様JSONは既に `tested`（PR #385）。実行経路が Pending ではなく計画駆動である点も spec notes に記録済み。

### 言及のみ（定義ではない）箇所

- 登録・分類コメント: `src/registry.rs:405,812,1198-1199`、`src/cards/mod.rs:4336`、`src/policy.rs:896`
- プール・リセット等の注記: `src/mcts.rs:1192,1207-1208`、`src/validation.rs:209`、`tests/farm_animals.rs:106`、`tests/general_pasture_split.rs:37`、`tests/m6_verified_pool.rs:10,20`
- 回帰テスト内の言及: `src/card_events.rs:11661-11686`（passive フラグの P0-2 回帰）

## 第2章 反映内容

- `data/bga-card-base-ledger.csv`: 対象9行の `implementation_status` を `not_started` → `implemented`。他行は変更なし（`csv` 再出力が元ファイルとバイト一致することを確認した上で9行だけ差し替え）。結果: `implemented` 44 / `not_started` 796。
- `scripts/build_bga_card_specs.py`: A015 / A018 / A023 / A024 の curated エントリへ `implementation_status: implemented` を追加。
- `data/bga-card-specs/A015.json` / `A018.json` / `A023.json` / `A024.json`: `review.implementation_status` を `implemented` へ更新（LF・1行差分のみ）。
- A025 / A026 / A085 / A087 の仕様JSONは既に `implemented`、A118 は既に `tested` のため仕様JSONは不変。台帳のみ更新。
- 仕様JSONの再生成整合: `python tests/test_bga_card_specs_builder.py` が3テストとも OK（builder 出力と committed JSON が一致）。

## 第3章 検証（ローカル）

| ゲート | 結果 |
| --- | --- |
| `python tests/test_bga_card_specs_builder.py` | 3 tests OK |
| `python scripts/validate_bga_card_specs.py` | errors `[]`（exit 0） |
| `python scripts/card_verification_blockers.py` | exit 0 |
| `python scripts/validate_card_catalog.py` | errors `[]`（exit 0） |
| `python tests/test_bga_card_eligibility.py` | 5 tests OK |
| `python tests/test_bga_card_spec_cost_gate.py` | 7 tests OK |

Rust の変更はないため、`cargo fmt` / `clippy` / 全テストは PR #612 の Actions（`ci.yml` / `pipeline-gates.yml`）に委ねる。

Actions の結果（PR #612）:

| ワークフロー | 対象 | 結果 |
| --- | --- | --- |
| Rust CI（dispatch） | head `73725cd` | success（rustfmt / clippy / cargo test / seeded performance / CI required）run 46943923041 |
| Pipeline Gates（dispatch） | head `73725cd` | success run 46943928359 |
| BGA Card Spec Contract（pull_request） | data commit `17e1749` | success run 46942689051 |
| Script test suites（pull_request） | data commit `17e1749` | success run 46942689182 |
| Pipeline Gates（pull_request） | data commit `17e1749` | success run 46942689062 |
| Rust CI（pull_request） | data commit `17e1749` | success run 46942689288 |

補足: PR 作成後の push で `pull_request` イベントが発火しなかったため、最終 head に対しては `workflow_dispatch` で Rust CI と Pipeline Gates を再実行した。データ差分（台帳・仕様・builder）は `17e1749` の pull_request run が検証しており、それ以降の差分はドキュメントのみ。

## 未決・注意

- `implementation_status` の語彙（`not_started` / `in_progress` / `implemented` / `tested`）には明文の定義がない。今回は同一モジュールの既存カード（A025/A026/A085/A087 = `implemented`）と同水準（定義＋配線＋テスト）と判断して `implemented` とした。`tested` への昇格は別作業。
- A021 は同じ `after_worker_space` 束だが依頼の9枚外のため未変更（台帳 `not_started` のまま）。
- 台帳を全面的に書き換えるPR #474、A018 の仕様に触れる #409、A118 の仕様に触れる #386 がオープン。本ブランチは対象9行・4仕様のみの最小差分にしてある。
- `docs/outband-unimplemented-records.md` は A118 を「未実装」として記録した履歴文書。今回は履歴を書き換えず、台帳と仕様JSONのみ更新した。
