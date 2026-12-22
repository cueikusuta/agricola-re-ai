# A154（主計官 / Paymaster）シナリオテスト監査

監査対象: 現在の `main`（基点 `a8ed56a`）のカード定義・仕様JSON・契約JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A154 行の転記（「ほかのプレイヤーが食料の累積スペースを使うたびに、そのプレイヤーにあなたのストックから小麦1を渡せばボーナス1点を得る。」）を正とし、`data/bga-card-specs/A154.json` と照合した。仕様 `bga.references` の BGA カードページ（agricola.cloudfree.jp ?p=3271、英語一覧、カード画像）は第三者資料であり、一次典拠とは主張しない。

## 結論

- **印刷本文と定義の食い違いは 0 件**。定義の修正は行っていない。軽微な整合として、`src/other_player_interrupt_t3_ops.rs` のコメント2箇所の英名表記のみ `Quartermaster` → `Paymaster`（印刷本文の name_en）に直した。enum バリアント名 `A154Quartermaster` は保存・シリアライズ互換のため変更していない。
- A154 は **helper-only 定義**（live dispatch 未配線）という既存の意図的な状態を維持した。`registry::RegisteredCard::has_unwired_gameplay_effect` が `OtherPlayerInterruptCard` を「live event dispatch から呼ばれない」と明記し、配布プールから除外、`tests/unified_deal_pool.rs` が 2〜4 人での不配布を固定している。契約 JSON の全ケースが `scope: effect_only` であるのと整合する。live 配線（任意の他プレイヤー中断決定チャネル）は T3 interrupt 10枚共通の既存の未着手仕組みであり、本 PR の契約範囲外として新規実装していない。
- シナリオテスト 15 件を `src/card_events/a154_paymaster_scenario_tests.rs` に追加し（`tests/` は保護対象のため src 配置。先例: A095 / A109）、契約 JSON にタイミング 2 ケースを追加した。

## 印刷本文との照合

| 項目 | 印刷本文・仕様 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/band_a.rs` の A154 定義） | 一致 |
| プレイコスト・前提 | なし・なし | `cost: []`・前提効果なし（仕様 `play.cost` / `play.prerequisites` も空、台帳 `cost=none`） | 一致 |
| 発動条件 | ほかのプレイヤーが食料の累積スペースを使うたび | `a154_on_other_food_accumulation` のガード: `acting_player != owner_seat` かつ `space ∈ {Fishing, TravelingPlayers}`。仕様の `conditions.other_player_uses.spaces = [fishing, traveling_players]` と、盤面の食料累積スペース定義（`src/space_accum.rs` の `space_accum_kind`:食料は漁と小劇場のみ）と一致 | 一致 |
| 任意性 | 「渡せば」= 任意、決定はオーナー | 仕様 `optional: true` / `decision_owner: owner`。helper の呼び出しが受諾に相当し、辞退時は呼び出されない（契約 `A154-declined`） | 一致 |
| 支払い | あなたのストックから小麦1 | `owner.supply.pay(Good::Grain, 1)`（不足時は Err で状態不変）→ 相手へ grain 1 | 一致 |
| 報酬 | ボーナス1点 | `owner.bonus_points += 1` | 一致 |
| 頻度 | 〜するたび | `use_limit: None`・仕様 `frequency: every_use` | 一致 |
| 判定時点 | （スペース使用後） | 仕様 `trigger: after_worker_space` / `snapshot: after_event`。タイミングは契約 `A154-after-event-ordering` で固定 | 一致 |
| 英名 | Paymaster | コメント2箇所を修正（上記） | 整合済み |

`python3 scripts/card_spec_diff.py A154` の差分は `review_status`（台帳 `inventory_only` / 仕様 `bga_checked`）の1件のみで、効果・コスト・前提・本文の差分はない（A095 監査と同じ許容範囲）。

## 記録状態の補足（本文矛盾ではない）

- 台帳 `implementation_status: not_started` / 仕様 `review.implementation_status: not_started`、仕様 `review.status: bga_checked`。実コードには定義・helper・owning テストが存在するため、`scripts/check_bga_card_status_consistency.py` の認定は `tested` 系で、台帳と仕様の相互不一致は `disagreements: 0` / `errors: []`（ゲート 0 件エラー）。ステータス昇格の一括同期は別領域のため本 PR では変更しない（A034 / A067 / A095 監査PRと同じ扱い）。
- helper-only 状態の詳細: `src/registry.rs` の `has_unwired_gameplay_effect`（`OtherPlayerInterruptCard` は live dispatch から呼ばれない）、`tests/unified_deal_pool.rs::unwired_tier_three_cards_remain_in_the_registry_without_being_dealt`（登録維持・不配布・4人適格）、`docs/card-implementation-diff.json` の A154（`implemented: true`、`effect-hook-differs-from-spec` は informational）。これらは既存の記録であり、本 PR で新たな Issue を作る対象ではない（契約が `effect_only` を要求しており、新規仕組みを要しない）。

## 既存テストの根拠（変更していない）

- `src/other_player_interrupt_t3_ops.rs::a154_quartermaster_trades_grain_for_vp_on_other_fishing` — 契約 `A154-normal` の単体版（漁で小麦1を渡し1点）。本 PR の `a154_fishing_use_transfers_grain_for_bonus_point` と同一経路を契約IDで明示するため重複収録。
- `tests/unified_deal_pool.rs` — 登録維持・2〜4人で不配布・4人適格。
- `tests/other_player_interrupt_ops.rs` — A128 / A142 / A150 / C149 / C152 のみを収録し、A154 は未収録（本 PR の不足分）。
- `data/bga-card-tests/A154.json` — 本 PR 前から 9 ケースの契約（`A154-normal` 以外の8ケースは Rust 側で未検証だった）。
- `python3 scripts/validate_bga_card_specs.py`（`errors: []`）、`python3 scripts/check_bga_card_status_consistency.py`（`disagreements: 0`）。

## 追加した実動テスト（`src/card_events/a154_paymaster_scenario_tests.rs`、15件）

| テスト | 確認内容 | 契約 |
| --- | --- | --- |
| `a154_definition_matches_printed_text_and_spec` | 登録定義（職業・無料・0点・単一効果・PlayedArea）と仕様JSON（trigger / 条件スペース / 支払い / 報酬 / optional / every_use / after_event / test_case_ids 11件）が印刷本文と一致 | 定義照合 |
| `a154_fishing_use_transfers_grain_for_bonus_point` | 漁での発火、小麦1の支払いと受領、ボーナス1点 | `A154-normal` |
| `a154_traveling_players_use_transfers_grain_for_bonus_point` | 小劇場での発火（2枚目の食料累積スペース） | `A154-traveling-players` |
| `a154_declined_offer_leaves_state_unchanged` | 支払える状態での辞退は選択であり、全delta 0 | `A154-declined` |
| `a154_unpayable_grain_refuses_atomically` | 小麦0では拒否（エラーに「Grain」）、全状態不変 = コスト検査が先行 | `A154-no-grain` |
| `a154_owner_using_a_food_space_does_not_trigger` | 所有者の本人使用は不発（ほかのプレイヤー条件） | `A154-self` |
| `a154_non_food_accumulation_space_does_not_trigger` | 森・葦の穂（食料でない累積スペース）は不発 | `A154-other-accumulation` |
| `a154_day_laborer_food_without_accumulation_does_not_trigger` | 日雇い労働者（食料を出すが累積スペースでない）は不発 | `A154-food-without-accumulation` |
| `a154_meeting_place_does_not_trigger` | 集会所は不発 | `A154-meeting-place` |
| `a154_sow_trigger_belongs_to_a132` | 種まきスペース使用は A154 不発・状態不変、同じ種まきのタイミングは A132（before_sow）が発火 = タイミングの分離 | `A154-not-sow` |
| `a154_accepts_exactly_the_two_food_accumulation_spaces` | `ALL_SPACES` の全スペースを網羅し、受理は漁と小劇場のみ、それ以外は不発かつ状態不変 | 対象範囲の境界（全数） |
| `a154_transfer_applies_after_the_space_reward_is_collected` | `after_event` の順序: 漁の食料報酬が先に回収済みで、贈与は上乗せのみ（報酬の付与も取り消しもしない） | `A154-after-event-ordering`（新規） |
| `a154_repeats_once_per_use` | `every_use`: 連続2使用で2回転送・2点、各回小麦1を支払い | `A154-every-use`（新規） |
| `a154_grant_offer_pays_one_grain_or_refuses_atomically` | helper コメントが明記する共有オファー経路（`CrossPlayerResourceGrantOffer`, source_card=A154）で、ちょうど小麦1を支払い、不足時は不変で拒否、自己宛は拒否 | コストの支払い（オファー経路） |
| `a154_definition_stays_out_of_dealt_pools` | 定義は登録されたまま 2〜4 人いずれでも配布されない（`effect_only` スコープの根拠） | 記録 |

要件との対応: 発動条件を満たす場合（漁・小劇場）/ 満たさない場合（本人使用・種まき）、対象範囲の境界（非食料累積・食料非累積・集会所・全スペース網羅）、コストの支払い（支払い成功・不足拒否・辞退・オファー経路）、タイミングの前後（after_event の順序・every_use の連続・before_sow は A132）をすべて含む。

## 契約JSON（`data/bga-card-tests/A154.json` / `data/bga-card-specs/A154.json`）

- A154 は `scripts/build_bga_card_specs.py` の `CARDS` 表内。直接編集ではなく builder の `CARDS["A154"]["tests"]` に2ケースを追加し、`python3 scripts/build_bga_card_specs.py --cards A154 --force` で再生成した（仕様 `review.test_case_ids` は builder が自動同期、9件 → 11件）。
- 追加ケース: `A154-after-event-ordering`（報酬先行の順序）、`A154-every-use`（連続使用）。
- `python3 -m unittest tests.test_bga_card_specs_builder`（再生成一致）、`tests.test_bga_card_vocabulary`、`tests.test_bga_card_review_semantics`、`tests.test_bga_card_spec_bidirectional_tests`、`tests.test_bga_card_spec_cost_gate`、`tests.test_card_zone_vocabulary_contract`、`tests.test_bga_card_batch2_timing` すべて OK。

## 実施した変更

- `src/card_events/a154_paymaster_scenario_tests.rs`（新規）— 上記15件。
- `src/card_events.rs` — テストモジュールの登録（コメント＋`#[cfg(test)] mod` のみ）。
- `src/other_player_interrupt_t3_ops.rs` — コメントの英名表記2箇所のみ（`Quartermaster` → `Paymaster`。enum バリアントは不変）。
- `scripts/build_bga_card_specs.py` / `data/bga-card-specs/A154.json` / `data/bga-card-tests/A154.json` — タイミング2ケースの追加と再生成。
- `docs/audit/A154-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。ローカルでは Rust / cargo / rustfmt を実行していない（GitHub Actions の `Rust CI` で検証する）。非 Rust 検証として `python3 scripts/validate_bga_card_specs.py`（`errors: []`）、`python3 scripts/check_bga_card_status_consistency.py`（`disagreements: 0`、`errors: []`）、上記 unittest 17+27 件 OK、両 JSON の `python3 -m json.tool`、`git diff --check` を実施した。

## 典拠

- `data/bga-card-base-ledger.csv` A154 行（印刷本文の転記。AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `data/bga-card-specs/A154.json`（構造化仕様。参照URL付き）と `data/bga-card-tests/A154.json`（契約ケース）。
- `src/cards/band_a.rs` の A154 定義、`src/other_player_interrupt_t3_ops.rs` の helper、`src/space_accum.rs` の食料累積スペース定義、`src/registry.rs` の helper-only 判定、`src/field_sow_occ_ops.rs` の共有オファー経路。
- 参考（一次典拠ではない）: 仕様 `bga.references` が記録する BGA カードページ ?p=3271、英語一覧、カード画像（2026-12-15 照合）。
- 曖昧なルール判断は無し（本文・仕様・実装は上表のとおり一致し、`review.unresolved_fields` も空）。
