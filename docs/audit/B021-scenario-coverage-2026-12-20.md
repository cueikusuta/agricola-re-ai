# B021 干し草小屋 (Hayloft Barn) シナリオカバレッジ監査と食い違い修正

日付: 2026-12-20 / 対象ブランチ: `arena/ca856af6-agricola-re-ai`（`main` = `398bff0` ベース）

## 1. 対象と重複確認

- 対象カード: **B021 干し草小屋 (Hayloft Barn)**（小進歩、印刷0点、2/3/4人適格、場に残る）。
- タイトルに B021 と「シナリオ」/「テスト追加」を含む開いている PR は 0 件（2026-12-20 時点、`gh pr list --state open` で確認）。
- カード台帳（`data/bga-card-base-ledger.csv`）の B021 行は本変更前 `implementation_status: in_progress`（`review_status: inventory_only`）で「テスト済み」記録は無かった。仕様 JSON（`data/bga-card-specs/B021.json`）も `implementation_status: in_progress`。

## 2. 印刷本文と定義の照合（食い違いの特定）

- 印刷本文（`data/bga-card-base-ledger.csv` B021 行 `card_text`、典拠 URL は台帳の `source_url`）:
  > このカード上に食料4を置く。小麦1以上を入庫する(ストックに入れる)たびに、追加でカード状の食料1を得る。食料がなくなり次第、「家族を増やす。住む場所がなくてもよい」アクションを得る。
- 構造化定義 `data/bga-card-specs/B021.json`: `play.cost: wood 3`、`on_play` で食料4をカード上に配置、効果2・3のトリガーは `after_wood_gain`（条件 `resource_at_least wood 1` / `card_food_empty`）、`frequency: every_use` / `once_per_game`。
- **食い違い1（本 PR で修正）— コスト**: Rust 定義 `src/cards/counter_cards.rs` の B021 は `cost: [(Reed, 1), (Wood, 2)]` で、仕様 JSON の `play.cost`（wood 3）および台帳 `cost` 列（`wood:3`）と不一致だった。`docs/card-implementation-diff` でも hard finding `cost-differs-from-spec` として記録されていた。
  - **本 PR の扱い**: タスク規約に従い、単なるテスト追加ではなく**食い違いの修正**として `cost: vec![(Good::Wood, 3)]` に変更した。葦（reed）は支払いに現れない。`docs/card-implementation-diff.json` / `.md` は `scripts/card_impl_diff.py` で再生成し、B021 の hard finding 消滅（hard 13→12、`cost-differs-from-spec` 9→8）を反映した。
- **食い違い2（本 PR では修正せず Issue に分離）— トリガー**: 印刷本文は「小麦1以上を入庫するたびに」（個人ストックへの小麦獲得 = Compendium の "Obtain" 定義、C120 農作業従事者の監査で確定した解釈）だが、仕様 JSON のトリガーは `after_wood_gain`（木の獲得）で、印刷本文と食い違う。Rust 定義は `AfterWorkerGainFromCard { space: GrainUtilization }`（穀物活用スペース使用 = 小麦入庫のエンジン側スタンドイン、C120 と同じ対応付け）で実装されている。仕様の `after_wood_gain` は `docs/open-pr-triage-2026-12-04.md` の保留修正「トリガー対象が木（正：小麦の入庫時）」（PR #395 由来、Phase 1a）として既に記録済み。
  - 真の「小麦を入庫するたびに」（入手経路を問わない個人ストックへの小麦獲得イベント）には `PhaseEvent::AfterGoodGain` の発火基盤が必要だが、エンジンに発火箇所が存在せず（`src/trigger_phase.rs` の定義のみ）、C120 の仕様 JSON も同じ基盤不足で `needs_resolution` のまま効果を削除している。新規基盤は 1 PR に収まらないため、B021 を含む Issue に記録する。
- **食い違い3（本 PR では修正せず Issue に分離）— 前提**: 台帳 `prerequisite` 列は `職業1`、棚卸し（`docs/open-pr-triage-2026-12-04.md`）も「前提『職業1以上』欠落」と記録するが、仕様 JSON の `play.prerequisites` は `[]`（本タスクの正本）。カード本文転記には前提の記載がなく、正本同士が対立するため定義は変更していない。一次資料の再確認後に `CardRequirement::MinimumOccupations(1)`（機構は実在）で追加可否を判断する。
- それ以外（効果の対象・数量・頻度・ラッチ、`post_play: played_area`、0点）は印刷本文・仕様 JSON・定義で一致。`docs/card-implementation-diff` の `effect-hook-differs-from-spec` は情報提供区分（仕様側トリガー語彙とコード側効果語彙の粒度差）であり、hard finding ではない。

## 3. カテゴリ別カバレッジ（既存 + 本 PR 追加）

| 必要シナリオ | 状態 | 担当テスト（すべて `src/card_events/counter_card_tests.rs`、保護対象 `tests/` は不変） |
|---|---|---|
| 発動条件を満たす場合 | 既存 + 追加 | 既存: `b021_empty_food_trigger_*` 系（4回使用で枯渇→増員）。追加: `b021_grain_utilization_use_takes_one_card_food_to_the_owner`（穀物活用使用でカード上食料4→3、所有者に食料+1、増員はまだ不発） |
| 発動条件を満たさない場合 | **追加** | `b021_non_trigger_space_leaves_card_and_owner_supply_untouched`（木累積スペース Forest の使用ではカード・所有者食料・家族数のいずれも不変＝仕様 `after_wood_gain` 読みで発火してしまうべき経路が不発であること） |
| 対象範囲の境界 | 既存 + 追加 | 既存: ファミリー上限5での不発、枯渇ラッチの置き場所。追加: `b021_last_food_take_empties_the_card_then_grants_family_growth`（残1食の境界で支払いは止まり増員は不発、1→0 の取りで支払い後に増員、以降はラッチで不支払い・増員1回限り）、`b021_other_players_grain_utilization_use_does_not_touch_the_card`（他プレイヤーの同スペース使用では所有者のカードが消費されない＝所有者限定） |
| コストの支払い | **追加** | `b021_printed_cost_is_exactly_three_wood`（定義コストが木3のみ、葦9+木2では不可、木3で可、支払いマップに葦が現れない）、`b021_real_game_play_pays_exactly_three_wood`（実 `Game` の集会所小進歩プレイ: 木2+葦7で拒否・状態不変、木3で成功し木3→0・葦不変・場に出る・カード上に食料4） |
| タイミングの前後 | 既存 + 追加 | 既存: 枯渇と増員が同一アクション内（4回目）。追加: `b021_grain_utilization_use_before_play_does_not_retroactively_trigger`（プレイ前の穀物活用使用は遡及せず、プレイ時に配置4、プレイ後の使用のみ支払い）、`b021_last_food_take_...`（増員は最後の食料を取り払った後） |

補足: 既存の `b021_empty_food_trigger_grows_family_once_without_a_room` / `..._at_family_cap_is_a_no_op` / `..._latch_lives_outside_the_resource_map`（`src/card_events/counter_card_tests.rs`）と `b021_consumption_triggers_family_growth_on_zero`（`src/card_counter_ops.rs`）は変更していない。`worker_action` は `worker_action_as(c, actor, ...)` に委譲する形にリファクタした（挙動不変、`actor` 指定で所有者限定境界を検証できるようにするため）。

## 4. データ契約・台帳・生成元

- `data/bga-card-specs/B021.json`・`data/bga-card-tests/B021.json`・`scripts/build_bga_card_specs.py`・`data/bga-card-base-ledger.csv` は**変更していない**（印刷本文＝正本として保持）。`implementation_status: in_progress` も維持する — 印刷トリガー（小麦の入庫）がエンジン基盤不足のスタンドインのままであり、`docs/rust-effect-migration.md` の規則「印刷効果の一部が未接続なら in_progress」に該当するため。
- `docs/card-implementation-diff.json` / `.md` のみ `python3 scripts/card_impl_diff.py` で再生成（B021 のコスト修正を反映、他のカードへの影響なし）。
- ローカル検証（Python のみ、cargo/rustup は未実行）:
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `errors: []`
  - `python3 scripts/card_verification_blockers.py` → `problems: []`、`register_holds: true`
  - `python3 scripts/validate_card_catalog.py` → `errors: []`
  - `python3 scripts/audit_card_reachability.py --check` → exit 0
  - `python3 scripts/check_player_model_growth.py --strict` → allowlist 一致
  - `python3 -m unittest tests.test_bga_card_specs_builder` → OK
  - `python3 -m unittest tests.test_card_impl_diff` → 46件中45件成功。**既知の1件失敗**: `test_the_hard_findings_are_the_reviewed_ones` が B021 を hard finding（`cost-differs-from-spec`）としてピン留めしており、本 PR のコスト修正で陳腐化する。`tests/` は本タスクの保護対象のため更新できず、ピン留め解除（リストから `B021` を削除し `assertNotIn("B021", hard)` へ）を B021 を含む Issue に記録した。この Python テストは `script-tests.yml` の paths filter（`scripts/**` `tests/**` `.github/workflows/**`）により本 PR（`src/**` `docs/**`）では実行されない。
  - `git diff --check` → OK
- Rust 検証は GitHub Actions `Rust CI` / `CI required` で実施（結果と run URL は PR 本文に追記）。

## 5. 参照した実装経路

- カード定義: `src/cards/counter_cards.rs`（`verified_band_b_counter_cards`、コスト修正）。
- 発火判定: `src/card_events/conditions.rs::worker_condition_holds` の `AfterWorkerGainFromCard`（`WorkerPlaced` + 空間一致のみ、行為者チェックなし＝ディスパッチが行為者のカードのみ走査するため結果的に所有者限定）および `CardEmptyTrigger`（`site == WorkerPlaced` で任意スペース、カウンタ0でハンドラがワンショットラッチ `B021:empty_trigger:{good}:{owner}` を確認）。
- 解決: `src/card_events/counters.rs::handle_after_worker_gain_from_card`（カード上から取り、所有者へ支払い、残0なら removed=0 で不支払い）、`handle_card_empty_trigger`（`GrowFamilyNoRoom` は家族5上限で no-op、増員時は `newborns += 1`）。
- 実プレイ支払い: `src/cards/play_cost.rs`（`card_costs` / `affordable`）と集会所 `Detail::PlayMinor` 経路（B062/A109 の実ゲームテストと同一）。

## 6. 触れていない保護対象

`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい Actions artifact も追加していない。ローカル cargo/rustup は実行していない（Rust 検証は GitHub Actions `Rust CI` / `CI required`）。
