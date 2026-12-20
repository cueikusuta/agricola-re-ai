# B010 移動住宅 (Caravan) シナリオカバレッジ監査

日付: 2026-12-20 / 対象ブランチ: `arena/c1a4bb87-agricola-re-ai`（`main` = `e5dff7e` ベース）

## 1. 対象と重複確認

- 対象カード: **B010 移動住宅 (Caravan)**（小進歩、コスト 木材3・食料3、印刷0点、効果: このカードが家族1人分の住む場所となる = 所有者の住居定員+1、常時・恒久・任意なし）。
- タイトルに B010 と「シナリオ」/「テスト追加」を含む開いている PR は 0 件、B010 を含む開いている Issue も 0 件（2026-12-20 時点。前例の切り分け監査 PR #2451 は closed/merged）。
- カード台帳（`data/bga-card-base-ledger.csv`）の B010 行は本変更前 `implementation_status: implemented`（`review_status: inventory_only`）で「テスト済み」記録はなかったため、シナリオテスト追加を継続した。

## 2. 印刷本文と定義の照合（食い違い: 0 件）

- 印刷本文（台帳 `card_text`、AGENTS §6 の台帳転記例外）:
  > このカードが家族1人分の住む場所となる。
- 構造化定義 `data/bga-card-specs/B010.json`: `play.cost` = wood 3 + food 3、`printed_points` 0、`effects[0]` = `passive` / `modify_capacity`（`housing` +1、`target: owner`、`frequency: always`、`duration: permanent`）、`post_play.destination: played_area`、前提なし、2/3/4人用すべて可。
- Rust 定義 `src/cards/presets.rs` B010: `CardKind::MinorImprovement` / `cost: [(Good::Wood, 3), (Good::Food, 3)]` / `points: 0` / `effects: [Passive { rule: PassiveRule::HousingSpace(1) }]` / `use_limit: None` / `PostPlayDestination::PlayedArea`、前提なし。定員加算は `src/cards/mod.rs::apply_passive`（`HousingSpace(n) => player.extra_housing += n`）。
- 判定: **一致**。本変更は食い違いの修正を伴わない純粋なシナリオテスト追加。前例の切り分け監査 PR #2451（`docs/b010-caravan-split-audit.md`、発動条件・対象範囲・コストの食い違い 0 件、同一アクション増員時の 2016 年順序も一致と記録）とも整合する。

## 3. カテゴリ別カバレッジ（既存 + 本変更追加）

| 必要シナリオ | 状態 | 担当テスト |
|---|---|---|
| 発動条件を満たす場合 | 既存 + 追加 | 既存: `tests/card_scenarios/band_b.rs::b010_extra_housing_vs_unplayed`（プレイ後 extra_housing=1・増員成功）、`src/cards/presets.rs::b010_adds_housing_without_extra_tile`。追加: `b010_play_pays_the_printed_cost_or_is_rejected_unchanged`（正確な支払い → 定員+1）、`b010_growth_is_rejected_before_play_and_allowed_after_in_the_same_game`（プレイ後の同一ゲーム内増員成功） |
| 発動条件を満たさない場合 | 既存 + 追加 | 既存: band_b の without-B010 分岐、`src/engine/m6_extra_passive_engine_tests.rs::b010_enables_family_growth_without_physical_room` のプレイ前拒否。追加: 同テストのプレイ前拒否（同一ゲーム）、コスト不足2ケースで `extra_housing` が 0 のまま |
| 対象範囲の境界 | 既存 + 追加 | 既存: `src/engine/grow_with_minor_regression_tests.rs::grow_with_minor_b010_order_card_played_same_action_no_room` / `..._preplayed_allows_growth`（同一アクション vs 事前プレイの境界）、presets の物理部屋不増。追加: `b010_housing_grants_the_owner_exactly_one_person_and_nobody_else`（所有者のみ・他人に及ばない／定員はちょうど1人分で2回目の増員は失敗） |
| コストの支払い | 追加 | 既存は成功パスのみ（band_b が 3木材+3食料でプレイ）。追加: 木材不足・食料不足で「支払い前に拒否・盤面不変・手札維持・定員0」、正確な 3+3 の減算と hand → played 移動 |
| タイミングの前後 | 既存 + 追加 | 既存: m6 のプレイ前/後、grow_with_minor の同一アクション順序2件。追加: `b010_growth_is_rejected_before_play_and_allowed_after_in_the_same_game`（拒否 → プレイ → 成功を1つの実ゲームで連続確認、GrowWithMinor 同一アクション順序も確認） |

## 4. 追加したシナリオ（`src/engine/b010_caravan_scenario_tests.rs`、実 2 人ゲームの実アクションで検証）

通常2人用プールから各席に職業7枚・小進歩7枚を配り、実際の対局を進めて第5〜7ラウンドに増員スペースを公開する。ラウンド・公開札・牧場は直接書き換えない。支払い境界だけは試験用に直前の木材・食料を設定する。

- `b010_definition_and_spec_match_the_printed_text`: Rust 定義（小進歩・木材3+食料3・0点・use_limit なし・`HousingSpace(1)`・場に残る）と仕様 JSON（cost/points/passive modify_capacity housing +1 owner/always/permanent/played_area）の一致、2/3/4人用プールに在る境界、仕様 `test_case_ids` とテスト契約のケースID完全一致。
- `b010_play_pays_the_printed_cost_or_is_rejected_unchanged`: 木材2（不足）で拒否され盤面・手札・資源が不変（`insufficient` エラー、定員0）、食料2でも同様、正確な 3木材+3食料で成功し 0/0 に減算・カードが場へ移動・定員+1・物理部屋2のまま・手番が相手へ。
- `b010_housing_grants_the_owner_exactly_one_person_and_nobody_else`: 所有者のプレイで定員+1（相手は0のまま）、増員で家族3・部屋2、続けての増員プローブは定員3=家族3で拒否（ちょうど1人分の境界）、別ゲームで**相手が** B010 をプレイしても観察側（seat0）の定員は2のまま・増員拒否（対象範囲=所有者のみ）。
- `b010_growth_is_rejected_before_play_and_allowed_after_in_the_same_game`: 同一ゲーム内で、(1) 手札に B010 と全支払い資源があっても GrowWithMinor の増員チェックが支払い・適用より先に走るため拒否（2016年順序）、(2) プレイ前の素の増員も拒否、(3) MeetingPlace でプレイ後は増員成功し家族3（タイミングの前後）。

## 5. 本変更で重複させなかった既存カバレッジ（根拠）

- 同一アクション増員時の順序（grow チェックが小進歩の支払い・適用より先）: `grow_with_minor_b010_order_card_played_same_action_no_room`、`grow_with_minor_err_no_room`（`src/engine/grow_with_minor_regression_tests.rs`）。追加テストは実ゲーム経路で同じ規則を自己完結的に確認するため一部重複するが、既存テストは変更していない。
- 事前プレイ済み B010 が増員に効くこと: `grow_with_minor_b010_order_preplayed_allows_growth`。
- プレイヤーレベルの定員+1・物理タイル不増: `src/cards/presets.rs::b010_adds_housing_without_extra_tile`。
- 統合シナリオ（2人・FamilyGrowthWithRoom・コスト支払いの成功パス）: `tests/card_scenarios/band_b.rs::b010_extra_housing_vs_unplayed`（保護対象 `tests/` のため変更不可）。
- 増員可否の基本（プレイ前失敗・プレイ後成功・家族3/部屋2）: `src/engine/m6_extra_passive_engine_tests.rs::b010_enables_family_growth_without_physical_room`。

## 6. データ契約・台帳の更新

- `data/bga-card-tests/B010.json` を新規作成（9ケース: `B010-housing` `B010-cost-paid` `B010-cost-rejected-wood` `B010-cost-rejected-food` `B010-owner-only` `B010-growth-boundary` `B010-before-play-no-growth` `B010-after-play-growth` `B010-same-action-growth-order`、うち3件 `scope: legal_play`、2件 `scope: integration`、4件 `scope: effect_only`）。
- `data/bga-card-specs/B010.json`: `review.test_case_ids` を上記9件に更新（契約と完全一致）、`review.implementation_status` を `tested` に更新。
- `data/bga-card-base-ledger.csv` B010 行: `implementation_status` を `tested` に更新（`review_status` は `inventory_only` のまま。A161 PR #2576 と同じ扱い）。
- `scripts/build_bga_card_specs.py` は B010 をエントリとして持たない（手作業で維持される仕様）ため変更しない。

## 7. CI結果

GitHub Actions `Rust CI`（run [50663915002](https://github.com/cueikusuta/agricola-re-ai/actions/runs/50663915002)、PR #2619）— 2026-12-20 に全チェック成功:

| check | 結果 |
|---|---|
| rustfmt | ✅ pass (8s) |
| clippy（`-D warnings` / all-targets） | ✅ pass (41s) |
| cargo test（nextest 全テスト） | ✅ pass (7m5s) |
| M1/M2/M7 seeded performance | ✅ pass (2m29s) |
| BGA Card Spec Contract | ✅ pass |
| Pipeline Gates（spec/catalog/blockers） | ✅ pass |
| Card and player audits / Player allowlist | ✅ pass |
| **CI required** | ✅ **pass** |

Python ゲート（ローカル）: `validate_bga_card_specs.py` → `errors: []`、`check_bga_card_status_consistency.py` → `disagreements: 0`、`tests.test_bga_card_specs_builder` → OK、`card_verification_blockers.py` / `validate_card_catalog.py` → exit 0。
