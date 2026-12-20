# A152（夜学生 / Night-School Student）シナリオテスト監査

監査対象: 現在の `main`（基点 `a8ed56a36d2af711071427d8013d37ce64184b73`）のカード定義・仕様JSON・契約テスト・既存テスト・エンジン経路。印刷本文は `data/bga-card-base-ledger.csv` の A152 行の転記（「各帰宅フェイズにアクションスペース「授業」から人物を戻したプレイヤーが1人もいなければ、職業コストとして食料1を払って職業を1枚出せる。」）を正とし、`data/bga-card-specs/A152.json` および `docs/rule-decisions.md` の A152 節（2026-12-04 記録）と照合した。仕様 `bga.references` の BGA カードページ（agricola.cloudfree.jp ?p=3273）と英語一覧は第三者資料であり、一次典拠とは主張しない。

## 結論

- **カード定義（`src/cards/presets.rs` の `verified_round_start_cards()` 内 A152）**: 職業・コストなし・前提なし・0点・`use_limit: None`・`PostPlayDestination::PlayedArea`、効果は `Prerequisite { MinimumPlayers(4) }` + `StartRoundPlayOccupationIfLessonsUnderused { food_cost: 1 }` の2件。定義は変更していない。
- **エンジン上は意図的に休眠**: `src/card_events/conditions.rs` の `effect_condition_holds` が `StartRoundPlayOccupationIfLessonsUnderused` に `false` を返し、`src/card_events/round.rs` の `handle_start_round_play_occupation_if_lessons_underused` は `EffectResult::Resolved` の no-op。`src/registry.rs` の `has_unwired_gameplay_effect()` が本効果を未接続扱いにするため、`CardPool::new` は 2〜4 人すべてで A152 を配布プールから除外する（既定レジストリには残る）。`docs/bga-card-round-start-inventory.md` と `docs/bga-card-effect-vocabulary.md`（2026-11-22 追補）も同じ6枚の dormant カードとして記録している。
- **発動タイミング・条件の記録食い違い（本 PR では未修正、監査記録のみ）**: `docs/rule-decisions.md` の A152 節は「各帰宅フェイズ」「授業から人物を戻したプレイヤーが0人」と解釈するが、`data/bga-card-specs/A152.json`（および生成元 `scripts/build_bga_card_specs.py`）は `trigger: "round_start"`・条件 `lessons_used_by_fewer_players(n: 1)` のままで、両者はいずれも `implementation_status: not_started` で一致している。契約テスト `data/bga-card-tests/A152.json` の2ケース（`A152-normal` / `A152-not-triggered`）も `players: 3` 前提で、4人限定カードの適格と整合しない。既存の帰宅フェイズ語彙には「授業から戻った人数が0人」を表す述語が無く（`returning_home_phase` の既存実装は A141 の `space_occupied` など）、PR #618 は既にクローズ済みだが、仕様の書き換えはライブ機構の実装とセットで行うべきなので、本 PR では台帳・仕様JSON・契約JSONを変更せず、[Issue #2615](https://github.com/cueikusuta/agricola-re-ai/issues/2615) に記録した。
- **既存テスト**: `tests/ch06_round_start_gains.rs` は定義の形状（4人前提 + 効果1件）と、既定レジストリ収録・配布プール除外を確認するのみで、A152 自身の休眠を直接固定していない（`optional_round_start_effects_stay_dormant_no_pending_brick` は A090/B097/C064 のみを対象とする）。`tests/` は保護対象のため、実行テストは `src/card_events/a152_night_school_student_scenario_tests.rs` に追加した。

## 印刷本文・決定との経路照合

| 項目 | 印刷本文・決定 | 実装・記録 | 判定 |
| --- | --- | --- | --- |
| 種別・コスト・前提・印刷点 | 職業・コストなし・前提なし・0点 | `CardKind::Occupation`・`cost: []`・`points: 0`（`src/cards/presets.rs`） | 一致 |
| 発動タイミング（決定） | 各帰宅フェイズ | 仕様JSONは `trigger: "round_start"`、実装は `TriggerPhase::After`（`src/card_effect_meta.rs`）でラウンド開始ディスパッチに載るが休眠 | 記録食い違い（Issue #2615） |
| 条件（決定） | 授業から人物を戻したプレイヤーが1人もいない | 仕様JSONは `lessons_used_by_fewer_players(n: 1)`。`effect_condition_holds` は常に `false` | 記録食い違い（別 Issue）・休眠 |
| 効果（決定） | 任意で職業コストとして食料1を払い職業を1枚出す | 仕様JSONは `optional: true`・`spend_resource food 1` → `grant_action play_occupation`。ハンドラは no-op で手札選択チャネルが無い | 休眠（前提不足） |
| 頻度 | 各帰宅フェイズ（毎ラウンド） | 仕様JSON `frequency: every_round`、`duration: permanent`、`use_limit: None` | 一致（休眠のため未発火） |
| 人数適格 | 4人限定（台帳 `eligible_2/3=no`, `eligible_4=yes`、`data/bga-card-specs/A152.json` の eligibility） | `MinimumPlayers(4)`。`CardSet::projected_for_players(2/3)` は `A152 has no active effects at N players` で拒否、`validate(2/3)` は未投影セットを拒否、4人では両効果を保持 | 一致（テストで固定） |
| レジストリ・プール | 台帳 `not_started` / 登録は、配布は休眠解除後 | `build_default_registry()` に A152 あり。`CardPool::new` は 2〜4 人すべてで除外、`card_set_from_game` / `card_set_from_pool` に含まれない | 一致（テストで固定） |
| ラウンド開始ディスパッチ | 休眠中は決定・状態変化なし | `dispatch_start_round` は `Transition::Completed`、pending なし、食料・効果・カード・イベント予算いずれも不変 | 一致（テストで固定） |
| `Game::start_round` 実経路 | 4人ゲームで各ラウンド開始時に不発 | `public.used` をクリア後にディスパッチされ、A152 は dormant no-op。pending なし、食料・場札不変、`Game::validate()` 維持 | 一致（テストで固定） |

## 既存テストの根拠（`tests/ch06_round_start_gains.rs`、保護対象のため変更なし）

- `round_start_cards_construct_and_are_eligible` — 7枚の構成と人数別適格（A151/A152 は4人限定、3人では B135 も適格）を確認。
- `round_start_cards_in_default_registry` — 既定レジストリに A152 が存在。
- `round_start_cards_use_start_round_gain_vocabulary` — 効果が `StartRound*` 系または `Prerequisite` であること。
- `a152_night_school_student_handler_integration` — A152 の効果が `MinimumPlayers(4)` + `StartRoundPlayOccupationIfLessonsUnderused { food_cost: 1 }` の2件であること（形状のみ）。
- `round_start_live_pool_keeps_b106_and_excludes_dormant_cards` — 2〜4人でレジストリに存在し、配布プールには入らないこと（A090/A151/A152/B097/B135/C064 をまとめて）。
- `optional_round_start_effects_stay_dormant_no_pending_brick` — 任意ラウンド開始効果の不発を固定するが、対象は A090/B097/C064 のみで A152 を含まない。

## 不足範囲と追加したテスト

エンジン上の休眠そのもの（A152 自身のディスパッチ挙動）、4人ガードの投影・検証エラー、レジストリ収録と配布プール除外、`Game::start_round` 実経路での不発は、既存テストのいずれにも直接固定されていなかった。次の5件を `src/card_events/a152_night_school_student_scenario_tests.rs` に追加した（`src/card_events.rs` に `#[cfg(test)] mod` 登録のみで接続）。

| テスト | 確認内容 |
| --- | --- |
| `a152_definition_and_spec_match_the_returning_home_rule` | 定義（職業・無コスト・0点・`use_limit: None`・`PlayedArea`・2効果）と効果メタ位相（前提は Replace、効果は After）、仕様JSONの identity/eligibility/play/post_play/trigger/条件/手順/任意・頻度・期間・review を照合 |
| `a152_player_count_guard_rejects_two_and_three_players` | `projected_for_players(2|3)` が `no active effects at` で拒否、`validate(2|3)` が未投影セットを拒否、4人投影は両効果を保持、レジストリの人数別適格が no/no/yes |
| `a152_dispatch_start_round_stays_dormant_for_every_condition_split` | `dispatch_start_round` を8通り（4人で授業使用済み・Forest のみ・未使用スペースなし・非所有者2が所有・0食料・他スペース混在・3人・2人）で実行し、いずれも `Transition::Completed`・pending なし・全プレイヤー状態不変・食料未払い・場札不変・イベント予算100のまま・カード移動なしを確認 |
| `a152_game_start_round_stays_dormant_in_four_player_game` | 4人手札ゲームで A152 を最初の職業（Lessons 無料）としてプレイし、ラウンド2〜4の `Game::start_round` で pending なし・全員の食料不変・場札枚数不変・`Game::validate()` 維持を確認 |
| `a152_is_registered_but_excluded_from_every_deal_pool` | 既定レジストリに A152（職業・無コスト・0点・効果一致・`ReviewStatus::Unverified`）があり、2〜4人すべてで `CardPool::new` が `CardId` を含めず、`card_set_from_pool`・`card_set_for_game` が A152 を含まないことを確認 |

前提条件エラーの経路について: `src/card_events/passive_handlers.rs` の `handle_prerequisite` は `MinimumPlayers` / `MaximumPlayers` に `true` を返し（カードセット検証側で担保する設計）、Replace 段階で「前提失敗」エラーを発生させる経路は存在しない。そのため4人未満の拒否は `CardSet::projected_for_players` と `CardSet::validate` の戻り値で固定し、`dispatch_play` 経由の前提エラーテストは作成していない（存在しない経路を期待しない）。

## 契約JSON（`data/bga-card-tests/A152.json` / `data/bga-card-specs/A152.json`）

- 本 PR では契約JSON・仕様JSON・台帳を変更していない。`data/bga-card-tests/A152.json` の既存2ケース（`A152-normal` / `A152-not-triggered`）は `players: 3` かつ効果適用後の `food_delta` / `occupation_granted` を期待する内容で、実装が休眠である現状および4人限定の人数適格と整合しないが、契約ケースIDの変更は仕様の `review.test_case_ids` と双方向整合（`scripts/validate_bga_card_specs.py`）を同時に書き換える必要があり、Issue #2615 で仕様の帰宅フェイズ化と合わせて扱う。
- 台帳 `data/bga-card-base-ledger.csv` と仕様JSONの `implementation_status` はともに `not_started`。`src/cards/presets.rs` に定義があり `tests/ch06_round_start_gains.rs::a152_night_school_student_handler_integration` が命名規則上の所有テストに当たるため、`scripts/check_bga_card_status_consistency.py` の現状の認定は `tested` だが、台帳・仕様記録は `not_started` のまま許容されゲートは 0 件エラー（`disagreements: 0`）。ステータス昇格は休眠解除後に別途行う。

## 実施した変更

- `src/card_events/a152_night_school_student_scenario_tests.rs`（新規）— 上記実動シナリオ5件。
- `src/card_events.rs` — テストモジュールの登録（6行: コメント4行 + `#[cfg(test)] mod` 2行）。
- `docs/audit/A152-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。ローカルでは Rust / cargo を実行していない（GitHub Actions の `Rust CI` で検証する）。非 Rust 検証として `python3 scripts/audit_card_reachability.py --check`（exit 0）、`python3 scripts/card_impl_diff.py --check`（exit 0）、`python3 scripts/check_bga_card_status_consistency.py --json`（`errors: []`・`disagreements: 0`）、`python3 scripts/validate_bga_card_specs.py`（`errors: []`）、`python3 scripts/card_verification_blockers.py`（`register_holds: true`）、`python3 -m unittest tests.test_card_impl_diff tests.test_bga_card_specs_builder tests.test_bga_card_vocabulary tests.test_card_zone_vocabulary_contract tests.test_bga_card_spec_bidirectional_tests`（73 tests OK）、`git diff --check` を実施した。Rust 整形はリポジトリと同じ edition 2021 / デフォルト設定の `rustfmt` で変更ファイル2件の一致を確認した。

## 典拠

- `data/bga-card-base-ledger.csv` A152 行（印刷本文の転記。AGENTS.md §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `data/bga-card-specs/A152.json`（構造化仕様。参照URL付き）と `data/bga-card-tests/A152.json`（契約ケース）。
- `src/cards/presets.rs` の A152 定義、`src/card_events/conditions.rs` の `effect_condition_holds`、`src/card_events/round.rs` の休眠ハンドラ、`src/registry.rs` の `has_unwired_gameplay_effect`、`src/card_effect_meta.rs` の効果位相。
- `docs/rule-decisions.md` の A151・A152・A157 節（2026-12-04 記録）。ソースとして Unofficial Agricola (Revised Edition) Compendium v4.1 の該当文と BGA アグリコラカード情報 wiki（`https://agricola.cloudfree.jp/?p=3273`、第三者資料で一次典拠とは主張しない）を挙げる。
- `docs/bga-card-round-start-inventory.md`（dormant 6枚の棚卸し）と `docs/bga-card-effect-vocabulary.md`（2026-11-22 追補）。
