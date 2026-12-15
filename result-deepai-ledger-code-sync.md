# DeepAI 第7章 — 台帳×コード実装状態の同期（19枚）

- ブランチ: `research/deepai-ledger-code-sync`
- PR: #616（マージしない）
- 基点: `origin/main` = `6650320`（Merge PR #598）
- 対象: コードにIDがあるが台帳 `implementation_status=not_started` の19枚（D004/D005/D009/D012/D026/D030/D032/D034/D035/D054/D061/D062/D063/D065/D081/D084/D100/D105/D109）
- 方針: コード上の各ID言及を「定義（`CardDefinition` / 効果ハンドラ）」と「テスト・コメント・プリセット言及」に分類し、台帳 `data/bga-card-base-ledger.csv` と仕様 `data/bga-card-specs/<ID>.json` の `review.implementation_status` を実態に合わせた。**Rustコードは変更していない。**
- 効果の解釈が未確定なカードは新たに決めず、既存の未実装範囲を仕様メモに明記した。

## 結果サマリ

| 区分 | 枚数 | カード |
| --- | ---: | --- |
| `implemented` に更新 | 10 | D030, D032, D034, D035, D054, D061, D063, D065, D081, D084 |
| `in_progress` に更新 | 3 | D009, D012, D026 |
| 保留（オープンPRが同一カードを編集中） | 6 | D004, D005, D062, D100, D105, D109 |

## 更新した13枚（根拠）

| ID | 更新後 | 定義・実装の根拠 | テスト根拠 |
| --- | --- | --- | --- |
| D030 | implemented | `src/cards/band_d.rs:134-153`（石1・職業3前提・印刷1点・`MajorImprovementsBottomRowThresholds`）。採点は `src/cards/mod.rs:3021`。 | `src/cards/band_d.rs:766-906`（3/4/5+→2/5/8、前提、印刷点の分離） |
| D032 | implemented | `src/cards/band_d.rs:87-96`（`FieldsGoodsBeforeFinalHarvest(7)`）。最終収穫前スナップショットは `src/harvest.rs:177` / `194`、採点は `src/cards/mod.rs:2987`。 | `src/cards/band_d.rs:631-725`（6/7/8境界、収穫前捕捉） |
| D034 | implemented | `src/cards/band_d.rs:97-105`（`StoneRoomsExceedPeople`・4点）。採点は `src/cards/mod.rs:2996`。 | `src/cards/band_d.rs:729-760`（石の部屋数と人数の境界） |
| D035 | implemented | `src/cards/band_d.rs:159-188`（2p/3p/4pの`LivestockThresholds`）。ゲーム入口のプレイヤー数投影は `src/registry.rs:1324-1335`、採点は `src/cards/mod.rs:3031`。 | `tests/d035_fodder_chamber.rs`（2p=7, 3p=5, 4p=4） |
| D054 | implemented | `src/cards/presets.rs:1404-1421`（`StartRoundGainIfAccumulationAtLeast` Fishing 3→food1）。ハンドラは `src/card_events.rs:1159-1168`。 | `tests/d054_trout_pond.rs` |
| D061 | implemented | `src/cards/presets.rs:1320-1331`（`HarvestStartGainIfFields` grain 3→food2）。ハンドラは `src/card_events.rs:1262-1271` / `5089`。 | `src/cards/presets.rs:1772-1880`（野菜畑を数えない境界を含む） |
| D063 | implemented | `src/cards/band_d.rs:121-132`（`HarvestFieldGain` + `FieldsAdjacentToHouse`）。ハンドラは `src/card_events.rs:5893`。 | `tests/d063_lynchet.rs` |
| D065 | implemented | `src/cards/band_d.rs:108-119`（`HarvestFieldGainIfGrainHarvestedAtLeast{2}`）。ハンドラは `src/card_events.rs:1181-1187` / `5135`。 | `tests/harvest_feeding.rs:293-308` |
| D081 | implemented | `src/cards/presets.rs:1422-1443`（`RenovationReedDiscount(1)` + `AfterRenovationGain` stone1）。葦1の改築費は `src/engine.rs:296-305`、石獲得は `src/card_events.rs:1191-1195`。 | `src/renovation_followup_tests.rs:435-485` |
| D084 | implemented | `src/cards/band_d.rs:246-269`（羊1 + 野菜1→所有済み動物1の任意交換）。交換実行は `src/harvest.rs:720-731`。 | `src/harvest.rs:1350-1395`（所有動物のみ・牧場容量）、`1398-1420`（容量不足） |
| D009 | in_progress | 定義は `src/cards/presets.rs:3046-3076`（`verified_exchange_cards()`、羊2→猪1+牛1、左隣へ）。しかし `src/registry.rs:1125-1205` の `build_default_registry()` に `verified_exchange_cards()` が含まれず、`src/cards/mod.rs` のプリセットにも入らないため、出荷カードセットでは到達不能。`src/cards/presets.rs:3165-3168` が2人プリセットに無いことを明示的に検査している。 | `tests/ch06_onplay_exchange.rs`（プール単体） |
| D012 | in_progress | 食料1の効果は `src/cards/band_d.rs:195-206` と `src/harvest.rs:567-610` で実装済み。印刷された「家に家畜を収容できなくなる」パッシブは未実装で、エンジンに家畜の家収容状態が無い（`src/cards/band_d.rs:191-194` のコメント）。 | `src/harvest.rs:1309-1317` |
| D026 | in_progress | 「家具製作所か井戸を小さい進歩で建設」は `src/cards/presets.rs:2789-2803` の `PassiveRule::AllowMajorViaMinor` で実装済み（`src/engine.rs:3234-3260`）。「その両方を大きい進歩1回で建設」は未実装。 | `tests/d026_e024_major_via_minor.rs` |

## 保留した6枚（他PRが同一カードを編集中）

| ID | 現在のコード実態 | 保留理由 |
| --- | --- | --- |
| D004 | 定義は `src/cards/presets.rs:775-789`。石材数ぶんの木材獲得は実装済みだが `post_play` は `PlayedArea` で、仕様の左隣手札ではない。 | PR #395 が `data/bga-card-specs/D004.json` を、PR #560 が pass-left 接続（`src/cards/presets.rs`）を編集中。 |
| D005 | 定義は `src/cards/band_d.rs:77-86`。粘土獲得は実装済みだが `post_play` は `PlayedArea` で、仕様の左隣手札ではない。 | PR #414 が `D005.json` / テストを、PR #560 が pass-left 接続を編集中。 |
| D062 | 定義は `src/cards/band_d.rs:207-245`。食料2と2/3/4穀物→3/6/9食料の交換は実装済み（`src/harvest.rs:699-718`）。 | PR #502 が `data/bga-card-specs/D062.json` を編集中。 |
| D100 | 定義は `src/cards/band_d.rs:38-45`（`CategoriesAtMaxFour`）。 | PR #414 が `D100.json` / テストを編集中。 |
| D105 | 定義は `src/cards/band_d.rs:47-58`（粘土坑→食料1、東西採石場→穀物1）。 | PR #414 が `D105.json` / テストを編集中。 |
| D109 | 定義は `src/cards/band_d.rs:59-75`（プレイ時木材1、`GrainSeeds`/`VegetableSeeds`/`Cultivation` 使用時に食料2）。 | PR #428 が D109 の発火対象を編集中（`src/cards.rs` は旧構成で要再調整）。 |

保留6枚の台帳は `not_started` のまま、仕様側は D062 が `in_progress`、D100/D105/D109 が `implemented`、D004/D005 が `not_started` のまま。各PRの着地後に同じ同期を1回かける必要がある。

## 検証

- `python scripts/validate_bga_card_specs.py` → `errors: []`、`spec_records: 840`、`spec_by_implementation: implemented 54 / in_progress 20 / not_started 750 / tested 16`。
- `python -m unittest tests.test_bga_card_specs_builder -v` → 3 tests OK（`test_regeneration_matches_committed_files` を含む）。仕様JSONは `scripts/build_bga_card_specs.py` の再生成結果と一致。
- `cargo fmt --check` → OK。Rustコード・テストは無変更のため、clippy/全テストはActionsに委ねる。
- Actions（HEAD `2d3db7b`）: Rust CI `46943880422` success（cargo test / clippy / rustfmt / seeded perf / CI required）、Pipeline Gates `46943885137` success、Script test suites `46943890633` success。`pull_request` イベントの check-runs が作成されなかったため、同一HEADに対して `workflow_dispatch` で実行した。
- 台帳は13行のみ変更（`implementation_status` の1フィールド）。仕様は13ファイルのみ変更（`review.implementation_status` と、D012/D026/D009のメモ）。

## 残課題

- D009 のレジストリ接続（`verified_exchange_cards()` を `build_default_registry()` に含めるか、意図的に除外するかの判断）。
- D012 の家畜の家収容禁止を表すモデル状態の追加。
- D026 の「両方を大進歩1回で」の建設経路。
- 保留6枚のPR着地後の台帳・仕様再同期。

## 参照

- カード原文・コスト・前提・点数: `data/bga-card-base-ledger.csv` の `card_text` と `data/bga-card-specs/<ID>.json`（既存のBGA Wiki照合済みデータ）。
- 実装語彙: `src/cards/mod.rs` の `CardEffect` / `ScoreBonusRule` / `PassiveRule`。
