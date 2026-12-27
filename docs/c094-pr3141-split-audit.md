# C094 厩掃除人 (Stable Cleaner) — PR #3141 切り分け監査

- **対象カード**: C094 厩掃除人 (Stable Cleaner) のみ。
- **元 PR**: [#3141](https://github.com/cueikusuta/agricola-re-ai/pull/3141)（AnytimeExchange 20枚の移植、HEAD `codex/631-animal-validation`）からの切り分け。
- **着手時点の main**: `91c51ea37b153d6b7485148357dd77d96794425d`（compare API: merge base `c3b288872b453769e7529c633a23aa9f4013099d`、diverged ahead 6 / behind 2）。
- **前回の監査**: [docs/c094-stable-cleaner-split-audit.md](c094-stable-cleaner-split-audit.md)（PR #2153 切り分け、2026-12-21）。当時は main に C094 の Rust 定義がなく、必要な基盤は Issue #2706 に追跡した。**その後 main に C094 の実装が入り、本監査はその状態を確認する。** 前回の記録は本ファイルで置き換えない。
- **結論**: 着手時点の main は C094 を印刷本文どおりに実装済みで、**発動条件・対象範囲・コストの食い違いは 0 件**。修正差分はなし。本ドキュメントはその照合結果の記録である。

## 印刷本文との照合

典拠: `data/bga-card-base-ledger.csv` の C094 行 `card_text`（AGENTS §6 の台帳原文転記フィールド例外）と `data/bga-card-specs/C094.json`。カード原文の全文は本書に転記せず、要約で照合する。本文要約: 「いつでも」、人物を置かずに厩の建設アクションを行い、その場合の各厩の建設コストは木材1と食料1。物理カードと公式ルール原本は本環境で直接確認していない（仕様 JSON の参照先は BGA Wiki の第三者資料）。

| 項目 | 印刷本文・仕様 JSON | main の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation` / `points: 0`（`src/cards/band_c.rs`） | 一致 |
| 配布コスト・前提 | なし | `cost: vec![]` / 前提なし | 一致 |
| 発動条件（人物） | 人物を置かずに | `AnytimeActionKind::BuildStablesWithoutPerson`（置人なし） | 一致 |
| 発動条件（時期） | 「いつでも」 | `AnytimeWindowKind::OwnTurnBeforeWork` + `OwnTurnAfterWork`（オーナーの手番・作業前/後、判定保留中は閉じる）。他者手番・収穫の割り込み可否は仕様 `unresolved_fields` の未確定論点として記録済み（下記） | 本文の最低限を満たす。上限側は unresolved 記録（食い違いではない） |
| 対象範囲 | 「厩の建設」アクションと同じ | `stable_site_available`（`src/engine/construction.rs`）= 農場内・空きマスまたは牧草地・既存厩なし・農場厩上限4・`future_site_locked` なし = 仕様 `placement_scope: "empty_or_pasture_cell"` | 一致 |
| コスト | 各厩の建設コストは木材1と食料1 | `cost_per_stable: vec![(Good::Wood, 1), (Good::Food, 1)]`（`src/cards/band_c.rs`）。`src/engine/anytime.rs` の `BuildStablesWithoutPerson` アームは count 倍算後に不足検証してから一括支払 | 一致 |
| 上限 | 本文に上限記載なし（仕様: 1回あたり最大4厩、農場4厩） | `max_stables_per_use: 4`、`count` は 1..=4、農場厩予算は `stables_budget_used() + count <= 4` で検証 | 本文に矛盾なし |
| 頻度・持続 | 本文に回数制限の記載なし | `AnytimeFrequency::Unlimited`、`use_limit: None`、常時有効 | 本文に矛盾なし |

## main での実装状況

- `src/cards/band_c.rs` の C094 定義: 職業・配布コストなし・0点。`CardEffect::Anytime(AnytimeSpec { allowed_windows: [OwnTurnBeforeWork, OwnTurnAfterWork], frequency: Unlimited, commit_boundary: HardCommitImmediate, triggers_downstream: true, action: BuildStablesWithoutPerson { cost_per_stable: [(Wood,1),(Food,1)], max_stables_per_use: 4 } })`。コメントに Issue #2677（印刷「いつでも」のウィンドウ境界が未確定）と spec JSON 参照を明記。
- `src/engine/anytime.rs` の `BuildStablesWithoutPerson` アーム（約 1539–1585 行）: payload が `BuildStables { count, cells }` であること、`1 <= count <= max_stables_per_use`、セル数一致・重複なし・各サイト `stable_site_available`、農場厩上限4を**変更前に全件検証**（不成立なら一括拒否・アトミック）。コストは count 倍算して不足検証後に支払い、各サイトを `build_stable_with_wood(p, cell, 0)`（サイト通常ルール、木材支払いはカード側で済み。A040 の粘土交換はサイトルール側）で建設し、`free_action_stables_this_turn` に加算。
- `src/engine/construction.rs` の `stable_site_available` / `build_free_stable`: 通常の「厩の建設」アクションと同一の合法性判定（空きマスまたは牧草地、既存厩なし、農場4厩上限、将来サイトロックなし）。
- 登録・連携: `src/cards/types.rs`（`AnytimeSpec` の C094 備考）、`src/engine/types.rs`（payload 型）、`src/engine/card_hooks.rs`（置人なし厩建設フック）、`src/card_special_ops.rs`（同一ターン厩の積算）、`src/card_events/conditions.rs` / `dispatch.rs`（C094 厩が後続オファーの閾値に算入）、`src/turn_flow_ops.rs`（grant_action 拡張）。いずれも PR #3141 の差分と重複しない共有機構。
- テスト: `src/cards/band_c_tests.rs` の `c094_*` 16件 — `c094_definition_matches_printed_spec`（定義＝印刷仕様）、`c094_build_one_stable_pays_wood_and_food_no_person`、`c094_build_two_stables_cost_per_stable`、`c094_insufficient_resources_rejected_atomically`、`c094_illegal_location_rejected_atomically`、`c094_count_beyond_max_rejected`、`c094_exceeds_farm_stable_limit_rejected`、`c094_closed_on_other_player_turn`、`c094_mixed_or_duplicate_sites_reject_the_whole_batch`、`c094_is_open_after_work_but_not_during_a_pending_decision`、`c094_collects_a040_clay_from_the_stable_site`、`c094_settles_stable_build_effects_once_per_build`、`c094_d166_counts_the_whole_turn_and_pays_once` / `c094_d166_does_not_combine_two_turns`、`c094_stable_counts_for_a167_and_b027_in_the_same_turn`、`c094_build_survives_save_load_and_replay`。仕様 JSON の `test_case_ids`（`C094-anytime-build-one-stable` / `C094-two-stables-cost` / `C094-no-person-placed` / `C094-insufficient-resources`）もこの範囲で充足。

## 着手前確認

PR #3141 に REST API で `atelier:external` を付与した（`gh api -X POST repos/cueikusuta/agricola-re-ai/issues/3141/labels -f "labels[]=atelier:external"`）。開いている PR の本文に `Part of #3141` と C094 の両方を含む切り分け PR はなく、PR #3141 のラベルは `atelier:external` のみで `atelier:in-progress` はない。GitHub Actions の実行中・待機中のランはなく、Hermes コネクタはこの環境で `unsupported`（`list_connector_tools` の結果）で非公開実行盤は照会できない。取得可能な範囲で停止理由となる running 実行は検出していない。終了した実行と `atelier:external` は停止理由にしない。ラベルは解除しない。

PR #3141 の差分は `gh api repos/cueikusuta/agricola-re-ai/pulls/3141/files` をページングしてファイル単位で取得した（全46件）。全体 diff（`gh pr diff` 等）は使っていない。

## PR #3141 の C094 関連差分を持ち込まない理由

PR #3141 の C094 関連差分は次の3件のみ:

1. `src/cards/per_card/c094.rs`（新規）: `AnytimeSpec` の windows / frequency / commit_boundary / `BuildStablesWithoutPerson` の cost・max が main の `src/cards/band_c.rs` 定義と**逐語的に同一**。バンドファイルから 1枚1ファイルへの移動のみで、発動条件・対象範囲・コストに意味差がないため、移動を伴う差分は持ち込まない。
2. `src/cards/band_c.rs`（削除側）: 上記への移動。C094 の実体変更を伴わない。
3. `docs/card-implementation-diff.{json,md}`: 実装ファイル参照が `band_c.rs` → `c094.rs` に変わるだけの再生成物。本切り分けはファイル移動を行わないため再生成しない。

`data/bga-card-specs/C094.json` は PR #3141 の差分に含まれない。保護対象 `tests/` への C094 変更も差分に含まれない（同 PR の `tests/a071_same_seat_turn_regression.rs` は A071 のもので C094 範囲外）。

## 曖昧なルールと解釈（記録）

- **「いつでも」のウィンドウ境界**: 他プレイヤーの手番・収穫・保留中の決定へ割り込めるかは仕様 JSON `review.unresolved_fields`（timing）に論点・出典（PR #681 review P1-3、Issue #714）・影響が記録済みで、`status: needs_resolution`。main 実装はオーナーの手番内（作業前・作業後）のみ開放し、`c094_closed_on_other_player_turn` / `c094_is_open_after_work_but_not_during_a_pending_decision` で固定。これは印刷本文との食い違いではなく、AGENTS §3 の未確定論点の記録手順に従った暫定範囲である。公式一次資料による境界の解決は前回監査から引き続き未了（Issue #2706 / #2631 系の追跡範囲）。
- **サイト支払いの分離**: 印刷本文の「木材1と食料1」はカード効果の支払い。サイトルールの木材支払いは0で通過し、A040 の粘土→食料交換はサイトルール側で実行される（`c094_collects_a040_clay_from_the_stable_site`）。通常アクションの重複支払いはしない。
- **同一ターンの積算**: C094 の置人なし厩は同一ターンの通常建設・D166/A167/B027 の閾値に算入されるが、閾値支払いは1ターン1回（`free_action_stables_this_turn`）。通常「厩の建設」アクションの本文と矛盾しない。

## 記録状態について（本文矛盾ではない）

台帳と仕様 JSON の C094 は着手時点で `implementation_status: not_started`（仕様 `review.status: needs_resolution`）のまま。実コードには production 定義と回帰テストがあるが、この昇格は `unresolved_fields` 解消を伴う仕様更新の領域で、本切り分け（照合・監査）では `review.unresolved_fields` / `bga_checked` を書き換えない（AGENTS §3）。`docs/card-implementation-diff.*` の C094 は `preliminary-says-unimplemented` / `effect-hook-differs-from-spec` の既存情報提供指摘として現状どおり。

## 検証と追跡

- `python3 scripts/card_spec_diff.py C094` — 台帳と仕様の表示差はレビュー状態（`inventory_only` vs `needs_resolution`）のみで、本文上の費用・条件の相違は 0 件。
- Rust の検証は GitHub Actions の `Rust CI` に委ねる（ローカル rustup/cargo 導入・実行は禁止）。本 PR は `docs/**` のみのため rustfmt / clippy / nextest 系は変更パス判定でスキップされ、`CI required` が成功する構成で走る。
- Python ゲートは変更なしのまますべて success（結果は PR 本文に記録）。

## スコープ制約

- `.github/workflows/`・`Cargo.toml`・`tests/` は変更しない。
- 新しい artifact は追加しない。PR #3141 のマージ・クローズは行わない。`atelier:external` は解除しない（同 PR の他の切り分けが残るため）。
