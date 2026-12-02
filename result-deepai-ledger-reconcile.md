# 台帳・仕様 実装状態照合 結果ログ（deepai-4）

担当: DeepAI。ブランチ `research/deepai-notstarted-ledger-reconcile`、基点 `origin/main` = `6650320`。**マージしない。**

## 第0章 方法と対象（完了）

- 対象19枚: B005, B006, B007, B009, B037, B047, B051, B054, B071, B073, B105, B117, B122, B132, B143, B151, B153, B154, B160。
- 判定は次の4点をファイル:行で確認した: (1) `src/cards/band_b.rs` の `CardDefinition`、(2) `src/registry.rs` の pool 登録、(3) `src/card_events.rs` / `src/engine.rs` の効果 dispatch、(4) `tests/` または `src/cards/band_b.rs` の回帰テスト。
- 台帳 `implementation_status`: `not_started` → `implemented`。仕様 `review.implementation_status`: `not_started`/`in_progress` → `tested`。
- 仕様JSONの更新: `scripts/build_bga_card_specs.py` の `CARDS` に収録済みのカードは表を直して `--force` で再生成。未収録の手書きスナップショット（B047/B051/B122/B132/B143/B153/B160）は、既存の B160 と同じく JSON を直接更新した（生成器の対象外なので再生成で消えない）。
- ローカル測定: 対象カードの integration test 12ターゲット 174件 + `cargo test --lib band_b` 53件が通過。CI のチェック名・結論・run URL は PR 本文に記録する。
- 既知の限界: B007 は下段大進歩の構成が未確定（Issue #348）、B037 は play 前提条件が未施行。どちらも `review.unresolved_fields` に残し、仕様の `status` は `partial` のまま維持した。

## 第1章 仕様が既に `tested` の7枚 — 台帳のみ更新（完了）

- 対象: B006, B007, B037, B054, B117, B151, B160。
- 仕様: 変更なし（既定で `review.implementation_status` は `tested`）。B007/B037 の `status: partial` と `unresolved_fields` も維持。
- 台帳: 7行の `implementation_status` を `not_started` → `implemented`。CSV の他列は無変更（行ごとのフィールド比較で確認）。
- 根拠:
  - B006: `src/cards/band_b.rs:110`、`src/registry.rs:1186`、`src/card_events.rs:762`（OnPlayGainPerCount resolve）/`:1844`（condition）/`:2176`（execute）、`tests/ch03_onplay_per_count.rs`。
  - B007: `src/cards/band_b.rs:130`、`src/registry.rs:1186`、`src/card_events.rs:762`/`:1844`/`:2176`、`tests/ch03_onplay_per_count.rs`。
  - B037: `src/cards/band_b.rs:166`、`src/registry.rs:1186`、`src/card_events.rs:713`/`:1841`/`:2131`（OnPlayGain）、`tests/ch03_onplay_per_count.rs`。
  - B054: `src/cards/band_b.rs:350`、`src/registry.rs:1186`、`src/card_events.rs:1395`（AfterSowGainPerStable）、`tests/b_ch01_remaining_effects.rs` / `tests/ch02_b_onplay_gain.rs`。
  - B117: `src/cards/band_b.rs:406`、`src/registry.rs:1186`、`src/card_events.rs:1398`（AfterWorkPhaseGainIfResourceGreaterThan）、`tests/b_ch01_remaining_effects.rs` / `tests/ch02_b_onplay_gain.rs`。
  - B151: `src/cards/band_b.rs:435`、`src/registry.rs:1186`、`src/card_events.rs:3354`（IgnoreOccupationExceptMeetingPlace）+ `src/engine.rs:974`、`tests/b_ch01_remaining_effects.rs` / `tests/ch02_b_onplay_gain.rs`。
  - B160: `src/cards/band_b.rs:462`、`src/registry.rs:1186`、`src/card_events.rs:1406`（EndOfWorkPhaseGainIfSpacesOccupied）、`tests/b_ch01_remaining_effects.rs` / `tests/ch02_b_onplay_gain.rs`。
## 第2章 仕様 `not_started` の10枚 — 台帳と仕様を更新（完了）

- 対象: B005, B009, B047, B051, B071, B073, B105, B122, B143, B153。
- 仕様: `review.implementation_status` を `tested` へ。`scripts/build_bga_card_specs.py` の `CARDS` 収録カード（B005/B009/B071/B073/B105）は表に `implementation_status` を追加して `--force` で再生成し、未収録の手書きスナップショット（B047/B051/B122/B143/B153）は JSON を直接更新した。
- 台帳: 10行の `implementation_status` を `not_started` → `implemented`。他列は無変更。
- 差分: 仕様JSONは各1行（`implementation_status`）のみ。再生成の出力は `{"written": 6}`（B154 を含む。B154 は第3章で確定）。
- 根拠:
  - B005: `src/cards/band_b.rs:639`、`src/registry.rs:1197`、`src/card_events.rs:804`/`:1887`/`:2218`（OnPlayGainByHandOccupationCount）、`tests/ch02_b_onplay_simple.rs`。
  - B009: `src/cards/band_b.rs:674`、`src/registry.rs:1197`、`src/card_events.rs:820`/`:1889`/`:2234`（OnPlayGainOrExchangeAnimal）、`tests/ch02_b_onplay_simple.rs`。
  - B047: `src/cards/band_b.rs:829`、`src/registry.rs:1191`、`src/card_events.rs:904`/`:1896`/`:2316`（AfterWorkerScheduleFood）、`src/cards/band_b.rs:1646` 以降の `b047_*` 単体テスト。
  - B051: `src/cards/band_b.rs:843`、`src/registry.rs:1191`、`src/card_events.rs:907`/`:1899`/`:2319`（AfterWorkerGainPerAnimal）、`src/cards/band_b.rs:1888` 以降の `b051_*` 単体テスト。
  - B071: `src/cards/band_b.rs:378`、`src/registry.rs:1186`、`src/card_events.rs:767`/`:1755`/`:2181`（OnPlayGainIfHarvestsEqualOccupations）、`tests/b071_harvest_house.rs`。
  - B073: `src/cards/band_b.rs:210`、`src/registry.rs:1186`、`src/card_events.rs:728`/`:1859`/`:2148`（OnPlayGainIfRoomCount）、`tests/b073_room_gift.rs`。
  - B105: `src/cards/band_b.rs:248`、`src/registry.rs:1186`、`src/card_events.rs:836`/`:1967`/`:2250`（OnPlayGainEachWithAtLeast）、`tests/b105_e006_gain_each.rs`。
  - B122: `src/cards/band_b.rs:34`、`src/registry.rs:1186`、`src/card_events.rs:843`/`:1670`/`:2255`（AfterWorkerGain）、`tests/ch01_band_cards.rs`。
  - B143: `src/cards/band_b.rs:86`、`src/registry.rs:1186`、`src/card_events.rs:1265`/`:1696`/`:2671`（AfterAnyWorkerGainByCountIfNotActor）、`tests/b143_clay_warden.rs`。
  - B153: `src/cards/band_b.rs:277`、`src/registry.rs:1186`、`src/cards/mod.rs:3040`（MajorImprovementsLowestDoubledThresholds の終了時計算）、`tests/b153_dormitory_manager.rs`。
