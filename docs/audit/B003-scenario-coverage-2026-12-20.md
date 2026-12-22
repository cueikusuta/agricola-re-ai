# B003 密造酒 (Moonshine) シナリオカバレッジ監査

日付: 2026-12-20 / 対象ブランチ: `arena/4aea0f91-agricola-re-ai`（`main` = `e5dff7e` ベース）

## 1. 対象と重複確認

- 対象カード: **B003 密造酒 (Moonshine)**（小改善、コストなし、前提なし、印刷0点、2/3/4人用）。
- タイトルに B003 と「シナリオ」または「テスト追加」を含む開いている PR は 0 件（オープン PR 83 件を 2026-12-20 に確認）。B003 を含む開いている Issue も 0 件。
- カード台帳（`data/bga-card-base-ledger.csv` の B003 行）は本変更前 `implementation_status: implemented`（`review_status: inventory_only`）で、「テスト済み」の記録は無かった。
- 定義は現在の `main` に存在する（`src/cards/band_b.rs::verified_b_onplay_simple_cards` の B003、`src/card_events/on_play.rs::handle_moonshine`）。したがって「定義が無い」場合の Issue 起票ではなく、テスト追加の対象とした。

## 2. 印刷本文と定義の照合（食い違いの有無）

- 印刷本文（台帳 B003 行 `card_text`、典拠は同カードの `source_url` = https://agricola.cloudfree.jp/?p=3254）:
  > 手札の職業カードから1枚を無作為に選ぶ。職業コストとして食料2を払ってそれを出すか、左隣のプレイヤーに渡す。このカードを出したあと、あなたの前に置かず左隣のプレイヤーの手札に入れる。
- 構造化定義 `data/bga-card-specs/B003.json`: `on_play` / `pick_random_from_hand {pool: occupation, sample_size: 1, then: play_for_2_food_or_pass_left}` / `decision_owner: random`、`post_play: left_neighbor_hand`、`cost: []`、`prerequisites: []`、`printed_points: 0`。
- Rust 定義 `src/cards/band_b.rs` B003: `cost: []`、`points: 0`、`effects: [OnPlayDrawPlayOrPassOccupation { food_cost: 2 }]`、`post_play: LeftNeighborHand`。ハンドラは `src/card_events/on_play.rs::handle_moonshine`。
- 判定: **印刷本文・仕様 JSON・Rust 定義の間に食い違いは無い**。よって本 PR は「食い違いの修正」ではなくテスト追加のみで構成する。既知の実装上の読み替えは次の 2 点で、いずれも実装側のコメントに明記済みであり、本 PR で挙動を変えていない（シナリオで固定する対象として扱う）:
  1. 「無作為に選ぶ」を決定論的再現のため **手札の職業を ID 昇順に並べた先頭**で代替する（A003 と同じ方針）。
  2. 食料2は「職業コストとして」払うため、**選ばれた職業自身の印刷コストを置き換える**（加算しない）。
- 台帳の `review_status: inventory_only` と仕様の `status: bga_checked` の差はレビュー軸の差であり、カード内容の食い違いではない（`scripts/card_spec_diff.py B003` の `DIFF(1)` はこの 1 件のみ）。本 PR のスコープ外として変更しない。

## 3. 既存テストと本 PR の追加分（重複の切り分け）

既存（維持、`tests/` は保護対象のため変更しない）:

- `tests/ch02_b_onplay_simple.rs::b003_normal_pay_2_food_play_occupation` / `b003_pass_when_no_food` / `b003_no_occupation_in_hand_does_nothing`: **合成** `CardDefinition` を `dispatch_play` に直接渡すディスパッチャレベル。実定義（`verified_b_onplay_simple_cards`）も実 `Game` も通らない。
- `tests/ch02_b_onplay_simple.rs::b003_cost_zero_pinned` / `spec_cost_parity_with_verified_cards`: コスト 0 のピン留め。
- `tests/ch02_b_onplay_simple.rs::pass_left_via_engine_play_minor_path`: エンジン経路だが B003 は合成定義（`build_pass_left_game` が効果を手で組み立てる）。
- `src/post_play_destination.rs` の語彙テスト、`tests/e101_blighter.rs` の E101 連携（`handle_moonshine` を E101 の文脈で呼ぶ）。

本 PR 追加（`src/card_events/b003_moonshine_scenario_tests.rs`、実定義 + 実 `Game`）:

| 必要シナリオ | 担当テスト |
|---|---|
| 発動条件を満たす場合 | `b003_pay_decision_plays_the_drawn_occupation_for_exactly_two_food`（Pay 分岐、契約 `B003-normal`）、`b003_drawn_occupation_applies_its_own_gain_and_points_immediately` |
| 発動条件を満たさない場合 | `b003_pass_decision_keeps_the_food_and_sends_the_drawn_occupation_left`（契約 `B003-pass`）、`b003_voluntary_pass_is_taken_even_when_the_fee_is_affordable`（契約 `B003-voluntary-pass`）、`b003_no_occupation_in_hand_resolves_without_drawing_or_paying`（契約 `B003-no-occupation`）、`b003_forbidden_occupation_play_passes_instead_of_paying`（契約 `B003-forbidden`） |
| 対象範囲の境界 | `b003_auto_pays_from_two_food_and_passes_below_it`（食料 0/1/2/3 の境界、契約 `B003-fee-boundary`）、`b003_draw_takes_the_id_sorted_first_occupation`（契約 `B003-draw-order`）、`b003_draw_never_takes_a_minor_improvement_from_the_hand`、`b003_passed_draw_goes_to_the_left_neighbour_on_every_seat`（2/3/4人 × 全席、最終席→席0 のラップ） |
| コストの支払い | `b003_pay_decision_plays_the_drawn_occupation_for_exactly_two_food`（食料5→3で、選ばれた職業の印刷コストは加算されない）、`b003_is_free_and_passes_itself_left_through_the_engine`（B003 自身は食料0でも合法）、`b003_forbidden_occupation_play_passes_instead_of_paying`（ブロック時は支払いなし／明示 Pay は状態不変で拒否） |
| タイミングの前後 | `b003_nothing_moves_before_the_card_is_played`（プレイ前は手札・食料・プレイ済み領域が不変）、`b003_drawn_occupation_applies_its_own_gain_and_points_immediately`（支払い直後に選ばれた職業の効果と得点が反映）、`b003_is_free_and_passes_itself_left_through_the_engine`（出した後は自分の前でなく左隣の手札）、`b003_passes_left_from_the_last_seat_wrapping_to_seat_zero`（4人・席3→席0 のラップを実 `Game` で） |
| 定義・仕様・契約の同期 | `b003_definition_and_spec_match_the_printed_text`（実プール 2/3/4人での定義値、仕様 JSON、契約ケース ID と `review.test_case_ids` の完全一致） |

補足: ディスパッチャ経路の Auto 分岐は既存 `tests/ch02_b_onplay_simple.rs` が持つため、本 PR は **Pay/Pass の明示決定**、**実定義**、**実 `Game` 経路**（`Space::MeetingPlace` → `Detail::PlayMinor`）、**席ラップ**、**ForbidOccupationPlay** に焦点を当て、既存と重複しない範囲を追加した。

## 4. データ契約と生成元

- `scripts/build_bga_card_specs.py` の B003 エントリに 5 ケース追加（計 7 ケース）し、`implementation_status` を `tested` に更新。
- `data/bga-card-specs/B003.json`（`review.test_case_ids` 7 件・`implementation_status: tested`）と `data/bga-card-tests/B003.json` を `--cards B003 --force` で生成元から再生成。
- `data/bga-card-base-ledger.csv` の B003 行 `implementation_status` を `implemented` から `tested` に更新（台帳と仕様は同値）。
- ローカル検証（Python のみ、cargo/rustup は未使用）:
  - `python3 scripts/build_bga_card_specs.py --cards B003 --force` → `{"written": 1, "skipped": []}`
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `disagreements: 0`
  - `python3 -m unittest tests.test_bga_card_specs_builder` → `Ran 3 tests ... OK`
- Rust 検証は GitHub Actions `Rust CI`（ubuntu-24.04、rustfmt・clippy・cargo nextest・性能確認・`CI required`）で行う。

## 5. 参照した実装経路

- 効果定義: `src/cards/band_b.rs::verified_b_onplay_simple_cards` の B003（`OnPlayDrawPlayOrPassOccupation { food_cost: 2 }`、`post_play: LeftNeighborHand`）。
- ハンドラ: `src/card_events/on_play.rs::handle_moonshine`（ID 昇順先頭の決定論的抽選、`MoonshineDecision::{Auto, Pay, Pass}`、`payer_before_card_cost` 経由の食料2支払い、`card_zones::hand_to_played` / `hand_to_hand`、`apply_on_play_effects_at_round`、`update_card_points_on_play`）。
- コスト境界: `src/cards/play_cost.rs::payer_before_card_cost`（`ForbidOccupationPlay` → `BeforeCardCostError::OccupationForbidden`、Auto はパスへフォールバック、Pay はエラー）。
- ポストプレイ移動: `src/card_events/dispatch.rs::dispatch_play` のポストプレイ処理（`PostPlayDestination::LeftNeighborHand` → 左隣の手札）。
- 実ゲーム経路: `Space::MeetingPlace` + `Detail::PlayMinor` → `Game::apply` → `dispatch_play` → `handle_moonshine`。

## 6. 触れていない保護対象

`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい Actions artifact も追加していない。ローカル cargo/rustup は実行していない（Rust 検証は GitHub Actions `Rust CI` / `CI required`）。
