# A095（釣り師 / Angler）シナリオテスト監査

監査対象: 現在の `main`（基点 `ed1a447`）のカード定義・仕様JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A095 行の転記（「食料2以下しかない累積スペース『漁』を使うたびに、その後で『大きいまたは小さい進歩』アクションを得る。」）を正とし、`data/bga-card-specs/A095.json` と照合した。仕様 `bga.references` の BGA カードページ（agricola.cloudfree.jp ?p=3330）と英語一覧は第三者資料であり、一次典拠とは主張しない。

## 結論

- 印刷本文と仕様・実装定義の食い違いは **0 件**。定義の修正は行っていない。
- 既存の専用テスト `tests/a095_angler.rs` が発動条件・非発動条件・対象範囲の境界・タイミングの前後を既に広く固定している。本 PR では、その中で唯一エンドツーエンドで未検証だった「コスト付き手札小進歩を付与アクションでプレイして支払う」経路と、「決定停止時点で漁の食料が回収済みで、支払いは解決時にのみ生じる」タイミングを、実動テストとして追加した（`tests/` は保護対象のため `src/card_events/a095_angler_scenario_tests.rs` に配置。先例: A067 の `src/card_events/a067_corn_scoop_tests.rs`）。
- 契約JSONに既存実動テストと対応する5件（0食料・1食料・所有者限定・候補なし・コスト付き小進歩の支払い）を追加し、仕様の `test_case_ids` と同期した。A095 は `scripts/build_bga_card_specs.py` の `CARDS` 表に含まれないカードのため、ビルダー再生成の対象外であり、直接編集で検証スクリプトと整合させる。

## 印刷本文との照合

| 項目 | 印刷本文・仕様 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/band_a.rs` の A095 定義） | 一致 |
| プレイコスト・前提 | なし・なし | `cost: []`・前提効果なし（仕様 `play.cost` / `play.prerequisites` も空、台帳 `cost=none`） | 一致 |
| 発動条件 | 累積スペース「漁」を、食料2以下の状態で使うたび。所有者本人の使用時のみ、プレイ後のみ | `CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space: Space::Fishing, max_food: 2 }`。ハンドラ（`src/card_events/worker.rs`）は `WorkerPlaced` かつ対象スペース一致でのみ発動し、after-worker 走査は行為者本人のプレイ済みカードだけを対象とする | 一致 |
| 判定時点 | 使用前の山札（スペースの食料を取り去る前の数量） | 仕様 `snapshot: before_event` どおり `DispatchContext::previous_accumulations`（使用前のスナップショット）で判定。スナップショット欠落時は fail-closed で発動しない | 一致 |
| 付与内容 | その後で「大きいまたは小さい進歩」アクションを得る（任意ではない） | `PendingKind::MajorOrMinorImprovementAction { declinable: false }`。候補は市場大進歩（支払い可能分）と手札小進歩（コスト・前提を満たす分）の両方。合法候補が1つも無い場合は決定を上げず解決する | 一致 |
| 頻度 | 使うたび | `use_limit: None`・仕様 `frequency: every_use` のとおり回数制限なし | 一致 |
| 収録状況 | 2〜4人・BGA 実装あり | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。未検証カードとして実験プール経由で到達可能（既存テストで固定） | 一致 |

## 既存テストの根拠（`tests/a095_angler.rs`、変更していない）

### 定義・コスト・前提

- `a095_definition_matches_the_spec` — 職業・コストなし・前提なし・0点・効果は漁／最大2の1件のみ。2/3/4人への投影でも効果が保たれること。
- `a095_is_reachable_through_the_default_registry` — 実験プールで到達可能、公式プールには入らないこと（未検証カードの既定の扱い）。
- `a095_playing_the_card_itself_grants_nothing` — プレイ直後は付与アクションも決定も生じず、印刷点0のままであること。

### 発動条件を満たす場合／満たさない場合・対象範囲の境界

- `a095_fires_when_fishing_held_two_food_before_the_action`（契約 `A095-normal`）— 使用前2食料で、手札小進歩と支払い可能な大進歩の両候補が提示され、提示だけでは何もプレイされないこと。
- `a095_zero_and_one_food_still_trigger` — 0・1食料でも発動する（上限条件であり等号ではない）。
- `a095_not_triggered_when_fishing_held_three_food`（契約 `A095-not-triggered`）— 3食料では何も生じない。
- `a095_other_spaces_do_not_trigger`（契約 `A095-boundary` を含む）— 漁以外のスペース（森・集会所・巡回芸人・日雇い労働者・葦の穂）では発動しない。
- `a095_is_owner_only` — 他プレイヤーが A095 を持つ状態で行為者が漁を使っても発動しない。
- `a095_missing_snapshot_fails_closed` — 使用前スナップショットの無いディスパッチ経路では推測せず発動しない。
- `a095_without_any_legal_candidate_does_not_pause` — 資源が無く支払い可能な候補が無い場合は、満たせない決定を強制せず解決する。

### タイミングの前後

- `a095_uses_the_pre_placement_pile_not_the_emptied_space`（契約 `A095-before-after-snapshot`）— 使用前4食料（通常アクションで空になる）では発動せず、使用前2食料では発動する。空になった後の山を0食料として再判定しないことを固定する。
- `tests/test_bga_card_batch2_timing.py::test_angler_before_collection` — 仕様の `snapshot: before_event` と、3食料では不発の契約ケースを固定する。
- `a095_granted_action_plays_a_hand_minor` — 決定解決後に選んだ小進歩が場に出て、水面下の配置（漁の使用）も完了していること。
- `a095_headless_apply_takes_the_first_candidate_and_records_it` / `a095_paused_decision_survives_save_load_and_resolves_once` — ヘッドレス経路の決定論的解決の記録と、停止中決定の保存・復元・二重解決不可。

### コストの支払い（付与アクション側）

- `a095_granted_action_buys_a_market_major` — 提示された（割引込みの）表示コストどおり粘土が引かれ、選んだ大進歩だけが市場を離れること。
- `a095_mandatory_action_cannot_be_declined` / `a095_out_of_range_candidate_is_refused` — 辞退は拒否され（任意ではない）、範囲外候補も拒否され、決定は解決可能なまま残ること。

なお `src/space_subaction_triggers.rs::a095_a115_a149_b015_e130_and_last_worker_predicates` は汎用述語ヘルパ単体のテストであり、カード定義を経由しない。本カードの実経路は上記 `tests/a095_angler.rs` と `src/card_events/worker.rs` のハンドラで固定されている。

## 不足していた範囲と追加したテスト

既存専用テストの付与小進歩は「無料の小進歩」であり、付与アクション経由でコスト付き小進歩をプレイして実際に支払う経路と、決定停止時点のタイミング（漁の食料は回収済み、支払いは未発生）は明示的に検証されていなかった。次の2件を `src/card_events/a095_angler_scenario_tests.rs` に追加した（`src/card_events.rs` に `#[cfg(test)] mod` 登録のみで接続）。

| テスト | 確認内容 |
| --- | --- |
| `a095_granted_action_pays_the_hand_minors_cost_after_collecting_fishing_food` | 木材5で停止中の決定時点では漁の食料1が既に回収済みで木材は減っていないこと。木材2の手札小進歩を解決すると木材3になり、カードは手札を離れて場に出て、漁の使用も完了していること（契約 `A095-cost-minor-payment` に対応） |
| `a095_granted_action_skips_an_unaffordable_hand_minor_but_offers_majors` | 粘土10・木材0では支払い可能な大進歩は提示されるが、木材2のシナリオ小進歩も木材1の充填小進歩も提示されず、提示自体で支払いが生じないこと（契約 `A095-no-legal-candidate` の候補絞り込み側と対応） |

あわせて契約JSONへ次の5件を追加した（いずれも上記の既存実動テストまたは追加実動テストに対応する）。

- `A095-zero-food` / `A095-one-food` — 0・1食料でも付与される（`a095_zero_and_one_food_still_trigger`）。
- `A095-owner-only` — 他プレイヤー所有では付与されない（`a095_is_owner_only`）。
- `A095-no-legal-candidate` — 条件を満たしても支払い可能な候補が無ければ決定が上がらない（`a095_without_any_legal_candidate_does_not_pause`）。
- `A095-cost-minor-payment` — コスト付き小進歩の支払い（追加実動テスト）。

## 記録状態の補足（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の A095 行と仕様JSONの `implementation_status` はともに `not_started`。一方、実コード上の定義と `a095_*` の owning テストが存在するため、ステータス整合スクリプトの認定は `tested` であり、`not_started` は許容範囲としてゲートは 0 件エラー（`disagreements: 0`）である。`scripts/card_spec_diff.py A095` の差分は `review_status`（台帳 `inventory_only` / 仕様 `bga_checked`）の1件のみで、効果・コスト・前提・本文の差分はない。
- この記録の昇格は一括同期の領域であり、A034／A067 の監査PRと同じ扱いとして、本 PR では台帳・仕様のステータスは変更しない（仕様JSONで変更したのは `test_case_ids` の同期のみ）。

## 実施した変更

- `src/card_events/a095_angler_scenario_tests.rs`（新規）— 上記実動シナリオ2件。
- `src/card_events.rs` — テストモジュールの登録（3行とコメントのみ）。
- `data/bga-card-tests/A095.json` — 契約ケース5件の追加。
- `data/bga-card-specs/A095.json` — `review.test_case_ids` への5件の追加（同期のみ。効果定義は変更なし）。
- `docs/audit/A095-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。ローカルでは Rust / cargo を実行していない（GitHub Actions の `Rust CI` で検証する）。非 Rust 検証として `python3 scripts/validate_bga_card_specs.py`（`errors: []`）、`python3 scripts/check_bga_card_status_consistency.py`（`disagreements: 0`、`errors: []`）、`python3 -m unittest tests.test_bga_card_specs_builder tests.test_bga_card_batch2_timing`（8 tests OK）、両JSONの `python3 -m json.tool`、`git diff --check` を実施した。

## 典拠

- `data/bga-card-base-ledger.csv` A095 行（印刷本文の転記。AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `data/bga-card-specs/A095.json`（構造化仕様。参照URL付き）と `data/bga-card-tests/A095.json`（契約ケース）。
- `src/cards/band_a.rs` の A095 定義、`src/card_events/worker.rs` の発動ハンドラ、`src/model/pending_resume.rs` の付与アクション解決（大進歩は通常購入経路、小進歩は `play_validate_pay` の共通支払い経路）。
- 参考（一次典拠ではない）: 仕様JSON `bga.references` が記録する BGA カードページ ?p=3330 と英語一覧ページ（2026-11-09 照合）。
- 曖昧なルール判断は無し（本文・仕様・実装は上表のとおり一致し、未解決フィールドも無い）。
