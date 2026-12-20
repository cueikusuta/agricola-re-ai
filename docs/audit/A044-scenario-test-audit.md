# A044 池の小屋シナリオテスト監査

監査対象: A044「池の小屋 / Pond Hut」のテスト契約（旧 PR #2515 の移植分、および本 PR での修正）。印刷本文は `data/bga-card-base-ledger.csv` の A044 行の転記（条件「ちょうど職業2」、コスト木1、印刷1点、「これ以降の3ラウンドのスペースに食料を1つずつ置く。これらのラウンドのはじめにその食料を得る。」）を基準に照合した。仕様JSONの `bga.references` が記録する BGA カードページ（agricola.cloudfree.jp ?p=3381）は第三者Wikiであり一次典拠ではない。曖昧なルール判断はなし。

## 追加シナリオ（`data/bga-card-tests/A044.json`）

プレイ可否の境界4件を追加した（`scripts/build_bga_card_specs.py` の表に同じ4件を登録し、`--cards A044 --force` で再生成）。

- `A044-exactly-two`（legal_play）: 職業ちょうど2・木1でプレイ可能。
- `A044-too-few`（legal_play）: 職業1では下限未達で前提条件不成立（`prerequisite_not_met`）。
- `A044-too-many`（legal_play）: 職業3では上限超過で前提条件不成立（`prerequisite_not_met`）。
- `A044-cost`（legal_play）: 職業2でも木0ならコスト支払い不能（`insufficient_goods`）。

既存2件は効果・時間境界の契約として維持する。

- `A044-normal`: ラウンド4に出すと対象は3ラウンド（`rounds_with_food: 3`）。
- `A044-late`: ラウンド13に出すとゲーム内に残る対象は2ラウンド（`rounds_with_food: 2`）。

エンジン側の対応は `tests/ch04_place_on_round_spaces.rs`（`a044_places_food_on_the_next_three_rounds` / `a044_collects_one_food_per_scheduled_round_start` / `a044_does_not_collect_before_its_scheduled_round` など）が既に確認している。職業数の境界は同じ「ちょうど職業2」を持つ E046 の `src/cards/place_on_round_spaces_tests.rs::e046_waterlily_pond_requires_exact_2_occupations_and_places_2_rounds` が1枚・3枚の不成立と2枚の成立をエンジンで固定しており、A044 の上記4契約も同じ意味論に一致する。Rust シナリオの追加は非 Rust 変更に限定した本 PR の範囲外とし、契約JSONとして先に固定する。

## 前提条件の照合と旧 PR #2515 の修正点

`src/cards/band_a.rs` の A044 定義は `MinimumOccupations(2)` と `MaximumOccupations(2)` の2前提で「ちょうど2」を実装している。仕様JSON側の対応は語彙表（`docs/bga-card-effect-vocabulary.md` の `occupation_count`、登録パラメータは `n` / `max`）で `{"n": 2, "max": 2}` の1件であり、`n: 2` が下限（A008・C034 の「職業2」→ `occupation_count n=2` → `MinimumOccupations(2)`）、`max: 2` が上限（A054 の `occupation_count max=3` → `MaximumOccupations(3)`）に対応する。同じ「ちょうど職業2」の E046 も同じ `{n: 2, max: 2}` 形であり、main のビルダー表（`PREREQ["A044"]`、PR #409 が旧スタックで運んだのと同じ修正としてコメントで明記済み）とコミット済みスナップショットは既に一致していた。

旧 PR #2515 はこの前提が「空だった」として `{"predicate": "occupation_count", "params": {"n": 2, "min": 2}}` をスナップショットJSONへ直接追加していたが、(1) 旧PRの基点（cdbdea98）で前提は空ではなく `{n: 2, max: 2}` が入っていた（前提の欠落は過去に解消済み）、(2) `min` は `occupation_count` の登録パラメータ外で `n: 2` と二重になる、(3) JSONの直接編集が `scripts/build_bga_card_specs.py` の表と食い違い、`bga-spec-contract`（builder reproducibility）と Python unittest discovery の両ジョブが失敗していた。本 PR ではこの `min` 条件を取り下げ、前提は `{n: 2, max: 2}` のまま（= 「ちょうど職業2」の下限・上限を表す確定済み表現）、`test_case_ids` は追加4件分を含めてビルダー再生成の出力に一致させた。手順は PR #409 が記録した「JSONを直接編集せずビルダーの表を直して再生成」に従う。

## 実施した変更

- `data/bga-card-tests/A044.json`: 契約4件を追加。
- `data/bga-card-specs/A044.json`: `review.test_case_ids` に4件を追加（ビルダー再生成）。`play.prerequisites` は main と同じ `{n: 2, max: 2}` を維持。
- `scripts/build_bga_card_specs.py`: 追加4件の `case(...)` 登録のみ。前提表・語彙は変更なし。
- `docs/audit/A044-scenario-test-audit.md`: 本監査記録。

保護対象（`.github/workflows/`, `Cargo.toml`, `tests/`）は変更していない。ローカルでは非 Rust 検証（`python3 scripts/validate_bga_card_specs.py`、`python3 -m unittest discover -s tests -p "test_bga_card_specs_builder.py" -v`、`python3 scripts/run_script_tests.py -v`、`git diff --check`）のみを実施し、Rust の最終検証は本 PR 上の GitHub Actions で確認する。

## 出典

- `data/bga-card-base-ledger.csv` A044行（印刷本文の転記。条件「ちょうど職業2」、コスト、印刷点、効果本文）。
- `src/cards/band_a.rs` A044定義（`MinimumOccupations(2)` + `MaximumOccupations(2)`、木1・1点・次3ラウンドへの食料1配置）。
- `docs/bga-card-effect-vocabulary.md`（`occupation_count` の `n` / `max`）。
- 表現対応の先例: A008・C034（`occupation_count n=2` ↔ `MinimumOccupations(2)`）、A054（`occupation_count max=3` ↔ `MaximumOccupations(3)`）、E046（同じ「ちょうど職業2」の `{n: 2, max: 2}` とエンジン境界テスト）。
- 参考（一次典拠ではない）: BGAカードWiki 個別ページ ?p=3381 と英語一覧ページ（仕様JSONの `bga.references` が記録、2026-11-09 照合）。
