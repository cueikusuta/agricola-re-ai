# A168 動物訓練士 (Animal Teacher) シナリオカバレッジ監査と食い違い修正

日付: 2026-12-20 / 対象ブランチ: `arena/6c9fb102-agricola-re-ai`（`main` = `e5dff7e` ベース）

## 1. 対象と重複確認

- 対象カード: **A168 動物訓練士 (Animal Teacher)**（職業、コストなし、前提 プレイヤー4人、印刷0点）。
- タイトルに A168 と「シナリオ」または「テスト追加」を含む開いている PR は 0 件、A168 を含む開いている Issue も 0 件（2026-12-20 時点）。
- カード台帳（`data/bga-card-base-ledger.csv`）の A168 行は本変更前 `review_status: inventory_only` / `implementation_status: not_started` で「テスト済み」記録は無かった。

## 2. 印刷本文と定義の照合（食い違いの特定と修正）

- 印刷本文（`data/bga-card-base-ledger.csv` A168 行 `card_text`）:
  > アクションスペース「授業」を使うたびに、その直後に追加で食料0/1/2を払って羊/猪/牛を1購入できる。
- 構造化仕様 `data/bga-card-specs/A168.json`: 職業・コスト `[]`・前提 `[]`・印刷0点・`eligibility: {2:no, 3:no, 4:yes}`・`after_worker_space` / `worker_space_used {space: "lessons"}`・`spend_resource(food, table{sheep:0, boar:1, cattle:2})` + `gain_resource(animal, 1)`・`optional: true`・`frequency: every_use`・`duration: permanent`・`snapshot: after_event`・`decision_owner: owner`・`post_play: played_area`。
- 参照資料の区別: `bga.references` に記録された BGA wiki（`https://agricola.cloudfree.jp/?p=3257`）、英語一覧、Unofficial Compendium v4.1 は照合用の第三者資料であり、公式一次出典とは扱わない。一般ルール（アクションスペースの名称・効果の発動タイミング・カードプレイ自身による自己発火なし）は 2016年改訂版 Lookout 公式ルールおよび既存の調査記録 `docs/ae-lane-b-card-implementation-survey-2026-12-08.md` と照合した。
- **特定した3件の食い違い（本 PR で修正）**:
  1. **4人用適格性（`MinimumPlayers(4)`）の欠落**（`src/cards/band_a.rs`）: 台帳・仕様 JSON とも `eligibility: {2:no, 3:no, 4:yes}` であり、同じ A 帯の 4人用職業（`A149`/`A161`/`A165`/`A166`/`A167`）はいずれも `CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) }` を持つ。修正前の A168 定義にはこれが無く、2人戦・3人戦の配布プール（`card_set_for_game(2|3, true)`）に混入していた。
  2. **4人用追加「授業」（`Space::ExtraLessons`）の不発**（`src/card_events/worker.rs`・`src/card_events/conditions.rs`）: A168 は 4人用専用であり、4人用ボードには基本の `Space::Lessons` と追加の `Space::ExtraLessons` の2つの「授業」スペースが存在する（既存規約 `src/space_use_extra_action_ops.rs::is_lessons_space`、`A121` の `src/cards/presets.rs`、`docs/rule-decisions.md` の授業スペース定義）。修正前は `trigger.space == Some(Space::Lessons)` の完全一致のみで `Space::ExtraLessons` が発火しなかった。
  3. **A168 自身のプレイ時の自己発火**（`src/card_events/worker.rs`・`src/card_events/conditions.rs`、既存テスト `src/cards/band_a.rs`）: `docs/ae-lane-b-card-implementation-survey-2026-12-08.md` §4 でも指摘されていたとおり、`PlayOccupation` が `play_from_hand_in_round` で `played_cards` へ追加した直後に `post_work` の `dispatch_after_worker_with_board_context_and_accumulations` が走るため、A168 自身を出した `Lessons` / `ExtraLessons` 行動でも購入オファーが誤って発生していた。`trigger.previous_player`（`card_hooks.rs` が行動前のスナップショットとして渡している）が存在する場合に `prev.played_cards` に既に `card_id` が含まれることを条件に加えた（`conditions.rs` と `worker.rs` で共通ヘルパー `after_worker_optional_buy_table_ready` を使用）。既存テスト `a168_animal_trainer_offers_optional_animal_buy_after_lessons` も 2人戦＋自己発火前提から 4人戦＋2回目以降の `Lessons` 発動へ修正した。
- **その他に確認した点（食い違いなし）**:
  - 羊0 / 猪1 / 牛2 の食料テーブル、`optional` の辞退経路（`{"animal": "none"}` および `default_resolution` の `{"confirmed": false}`）、不足・不正選択時の原子的ロールバック（`resume_pending_with_room_event`）、`place_animals` による配置検証、`award_animal_acquisition_bonuses` 呼び出し、`use_limit: None`（`every_use`）は印刷本文・仕様 JSON と一致していた。
  - `src/cards/band_a.rs` のコメント表記を `Animal Trainer` から仕様・台帳どおり `Animal Teacher` に揃えた。
  - `docs/rule-decisions.md` の旧監査記録（`"pig"`→`"wild_boar"`）は履歴として維持し、現行仕様 JSON の語彙統一キー `"boar"`（検証器通過済み）は変更していない。

## 3. カテゴリ別カバレッジ（本 PR 修正 + 追加）

| 必要シナリオ | 状態 | 担当テスト（`src/card_events/a168_animal_teacher_scenario_tests.rs`） |
| --- | --- | --- |
| 発動条件を満たす場合（0/1/2食料、羊/猪/牛） | 追加 | `a168_buys_sheep_boar_or_cattle_at_printed_food_costs`、`a168_extra_lessons_triggers_and_repeats_every_use`（契約: `A168-sheep` / `A168-boar` / `A168-cattle` / `A168-extra-lessons` / `A168-every-use`） |
| 発動条件を満たさない場合（辞退・デフォルト・非授業・他プレイヤー・自己発火） | 追加 | `a168_does_not_trigger_when_playing_itself_on_lessons_or_extra_lessons`、`a168_declining_offer_and_headless_default_change_nothing`、`a168_non_lessons_spaces_and_other_players_do_not_trigger`（契約: `A168-decline` / `A168-non-lessons-space` / `A168-owner-only` / `A168-self-play-no-trigger`） |
| 対象範囲の境界（4人用限定・ExtraLessons・配置先・ペット満員） | 追加 | `a168_definition_spec_and_eligibility_match_printed_text`、`a168_placement_boundary_pasture_plan_and_occupied_pet_rollback`、`a168_non_lessons_spaces_and_other_players_do_not_trigger`（契約: `A168-4p-only` / `A168-extra-lessons` / `A168-pasture-plan` / `A168-non-lessons-space`） |
| コストの支払い（食料不足ロールバック・不正動物種・レッスン手数料先行支払い） | 追加 | `a168_unpayable_or_invalid_choices_roll_back_atomically`、`a168_lessons_fees_are_paid_before_the_buy_offer`（契約: `A168-unpayable-boar` / `A168-unpayable-cattle` / `A168-lessons-fee-before-offer`） |
| タイミングの前後（プレイ行動自身は不発・2回目以降発火・`previous_player` スナップショット・他カードとの `ChooseTriggerOrder` 非干渉・繰り返し） | 追加 | `a168_does_not_trigger_when_playing_itself_on_lessons_or_extra_lessons`、`a168_dispatcher_respects_previous_player_snapshot_and_missing_card`、`a168_extra_lessons_triggers_and_repeats_every_use` |

加えて `src/cards/band_a.rs::a168_animal_trainer_offers_optional_animal_buy_after_lessons` を 4人戦・自己発火なし・2回目 `Lessons` での猪購入へと修正済み。

## 4. データ契約と生成元

- `scripts/build_bga_card_specs.py` の `A168` エントリに 12 ケースを追加（計 14 ケース）し、`implementation_status` を `"tested"` に更新。
- `data/bga-card-specs/A168.json` および `data/bga-card-tests/A168.json` は `python3 scripts/build_bga_card_specs.py --cards A168 --force` で再生成。
- `data/bga-card-base-ledger.csv` の A168 行の `implementation_status` を `not_started` から `tested` に更新（台帳と仕様の一致を確認）。

## 5. 触れていない保護対象

`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい Actions artifact は追加していない。ローカルでの rustup/cargo 実行は行っていない（Rust 検証は GitHub Actions `Rust CI` / `CI required` のみ）。
