# A146 倉庫管理係 — シナリオテスト追加・仕様範囲修正

## 本文・定義の照合

対象は A146 倉庫管理係 (Storehouse Steward)。`data/bga-card-base-ledger.csv` の A146 行に転記された本文は、「食料の累積スペースから食料2/3/4/5ちょうどを取るたびに、石材/葦/レンガ/木材を1つ追加で得る。（6以上では得られない）」である。ここで「食料の累積スペース」は漁スペースだけに限定されていない。

Rust の A146 定義（`src/cards/band_a.rs`）は `AccumulationMatcher::Food` と正確な 2/3/4/5 の各報酬表を使い、すでに食料累積スペース全般を対象としていた。一方、仕様JSONとその生成元 `scripts/build_bga_card_specs.py` は `worker_space_used: fishing` に狭めており、台帳本文と実装の双方に反していた。この食い違いを修正し、仕様側を `any_food_accumulation` に変更した。Rust のカード定義・イベント処理は本文に一致していたため変更していない。

台帳の本文はカード原文の転記であり、A146 個票の `https://agricola.cloudfree.jp/?p=3279` は第三者のBGAカード資料であって一次典拠とは扱わない。仕様JSONの掲載する2016年改訂Lookout公式ルールPDFは一般ルールの参照であり、カード文面の典拠としては主張しない。

## 追加した実動シナリオ

`src/card_events/a146_storehouse_steward_tests.rs` は `Game` の実アクションを通す。テスト契約 `data/bga-card-tests/A146.json` と `data/bga-card-specs/A146.json` のケースIDも同期した。

- `a146_definition_and_spec_match_the_printed_effect_and_general_food_scope`: 職業・費用なし・0点・場に残ること、4段階報酬、および仕様の対象が食料累積スペース一般であることを照合。
- `a146_pays_no_play_cost_and_exactly_maps_food_amounts_to_the_four_rewards`: プレイ時の資源残高が変わらないことを検証し、食料2→石材、3→葦、4→レンガ、5→木材を確認。1および6では追加資材がない境界も確認。
- `a146_triggers_on_other_food_accumulations_but_not_non_food_or_fixed_food_spaces`: 漁以外の食料累積スペース（4人用「小劇場 / Traveling Players」）で発動し、木材累積スペースと固定食料の「日雇い労働者」では発動しないことを確認。
- `a146_does_not_trigger_for_another_players_use_or_retroactively_on_play`: 他プレイヤーの対象アクションでは所有者にも行為者にも報酬が出ないこと、A146を出す前の取得には遡及せずカードプレイ後に追加報酬を支払わないことを確認。

データ契約は上記に対応する11ケース（`A146-one`、`A146-two`、`A146-three`、`A146-four`、`A146-five`、`A146-six`、`A146-traveling-players-three`、`A146-non-food-accumulation`、`A146-fixed-food-action`、`A146-before-play-not-retroactive`、`A146-costless-play`）を記録する。

## 台帳・生成元

- `scripts/build_bga_card_specs.py` を更新し、A146 の条件を `any_food_accumulation` に変更。契約11ケースと `implementation_status: tested` を反映。
- `data/bga-card-specs/A146.json` と `data/bga-card-tests/A146.json` は生成元に合わせて更新。
- `data/bga-card-base-ledger.csv` の A146 実装状態を `not_started` から `tested` に更新。
- `.github/workflows/`、`Cargo.toml`、保護対象の `tests/` は変更していない。

## 参照した実装経路

- 定義: `src/cards/band_a.rs` の A146 `AfterWorkerAccumulationCountGain`。
- スペース範囲・取得数: `src/card_events/worker.rs` の `accumulation_count_gains` と `handle_after_worker_accumulation_count_gain`。事前累積数を参照し、食料累積スペースの値と完全一致した段階だけを選ぶ。
- エンジンのタイミング: `src/engine/card_hooks.rs` の after-worker dispatch。消費前スナップショットで取得量を判定し、通常の取得後に効果を解決する。
