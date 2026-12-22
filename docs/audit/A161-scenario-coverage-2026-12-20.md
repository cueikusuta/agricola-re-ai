# A161 菜園の世話人 (Patch Caretaker) シナリオカバレッジ監査と食い違い修正

日付: 2026-12-20 / 対象ブランチ: `arena/e658ca30-agricola-re-ai`（`main` = `0b36228` ベース）

## 1. 対象と重複確認

- 対象カード: **A161 菜園の世話人 (Patch Caretaker)**（職業、コストなし、前提 プレイヤー4人、印刷0点、効果: 累積スペース使用時に同じ種類の品物をその労働フェイズでもう一度取りに行くと野菜1追加）。
- タイトルに A161 と「シナリオ」/「テスト追加」を含む開いている PR は 0 件、A161 を含む開いている Issue も 0 件（2026-12-20 時点）。
- カード台帳（`data/bga-card-base-ledger.csv`）の A161 行は本変更前 `implementation_status: implemented`（`review_status: inventory_only`）で「テスト済み」記録は無かった。

## 2. 印刷本文と定義の照合（食い違いの特定）

- 印刷本文（`data/bga-card-base-ledger.csv` A161 行 `card_text`、典拠 URL は台帳の `source_url`）:
  > 累積スペースを使うたびに、その労働フェイズに同じ種類の品物の累積スペースをあなたがすでに使っていれば、追加で野菜1を得る。
- 構造化定義 `data/bga-card-specs/A161.json`: `worker_space_used {space: "any_accumulation"}` + `same_good_already_taken_this_work_phase`、`after_worker_space` / `every_use`。
- Rust 定義 `src/cards/band_a.rs` A161: `Prerequisite { MinimumPlayers(4) }` + `AfterWorkerGainIfSameGoodAccumulationUsed { good: Vegetable, amount: 1 }`。仕様 JSON と定義・印刷本文は互いに一致している。
- **食い違い（本 PR で修正）**: 印刷本文の「累積スペース」はカードゲームにおける累積スペース全般を指すが、修正前の発動判定（`src/card_events/conditions.rs` の `worker_condition_holds`、および評価経路 `src/cards/mod.rs::after_worker_if_used`）は `Space::accumulation()` で分類しており、**会議所 MeetingPlace（`Space::accumulation()` = 食料）が累積スペースとして数えられていた**。一方 `Space::is_accumulation_space`（`src/model.rs`）は会議所を明示的に累積スペースから除外しており、カードゲームで会議所が食料を累積するのはカードなしレイアウトのみ（`start_round` がカード有効時に会議所の累積を投入しない）である。結果として「会議所使用 + 同種の前回使用」で野菜1が発動してしまう境界が存在した。
  - 根拠1: `Space::is_accumulation_space` が会議所を除外している（カードゲームの正式な累積スペース集合）。
  - 根拠2: 詞彙関数 `accumulation_good_kind`（`src/vocab_ext_ops.rs`、同一条件述語 `same_good_already_taken_before` のみが利用）は会議所を除外していない不整合があり、述語と発動判定の分類が食い違う。
  - 根拠3: 発動判定に `prev != current_space`（述語側は既に `prev != current_space` を要求）の「別の累積スペース」要件が欠けていた（Compendium v4.1 A161 の "another accumulation space"）。
- **本 PR の扱い**: タスク規約に従い、単なるテスト追加ではなく**食い違いの修正**として3箇所（`src/card_events/conditions.rs`、`src/cards/mod.rs`、`src/vocab_ext_ops.rs`）を正規の分類 `space_accum_kind`（`src/space_accum.rs`、会議所→None、市場→動物）に統一し、発動判定に「別のスペース」要件を追加した。カード定義・印刷本文・仕様 JSON の効果表現は変更していない。

## 3. カテゴリ別カバレッジ（既存 + 本 PR 追加）

| 必要シナリオ | 状態 | 担当テスト |
|---|---|---|
| 発動条件を満たす場合 | 既存 + 追加 | 既存: 契約 `A161-normal`。追加: `a161_triggers_on_the_second_same_good_accumulation_use_of_the_work_phase`（同種ペア成立で野菜1、盤面の資源も通常どおり、ラウンドをまたいで繰り返しごとに野菜が+1）、契約 `A161-second-pair-grants` |
| 発動条件を満たさない場合 | 既存 + 追加 | 既存: 契約 `A161-not-triggered`。追加: `a161_does_not_trigger_for_a_different_good_or_a_non_accumulation_space`（異種-good、非累積スペース）、`a161_triggers_...`（最初の使用は発動しない）、契約 `A161-different-good` / `A161-non-accumulation-space` / `A161-first-use-no-trigger` / `A161-work-phase-reset` |
| 対象範囲の境界 | 既存 + 追加 | 追加: `a161_counts_only_owner_history_and_grants_only_to_the_owner`（他人の同種使用は所有者の履歴に含まれない・報酬は所有者のみ）、`a161_meeting_place_is_not_an_accumulation_space`（会議所が現在スペース／前回使用のいずれにもならない）、`a161_evaluation_path_uses_the_same_accumulation_classification`（評価経路でも同一分類）、契約 `A161-owner-only` / `A161-meeting-place-not-accumulation` |
| コストの支払い | **追加** | `a161_costs_nothing_but_the_lessons_occupation_fee_still_gates_play`: 印刷コストなしで最初の職業プレイは食料0のまま成功、2回目の職業は標準レッスン手数料（食料1）が未払いなら拒否（手札・プレイ済み領域・資源が不変）、食料1で成功し食料が1→0、契約 `A161-play-free-first-occupation` / `A161-lesson-fee-unpaid-rejected` |
| カードプレイの前後（タイミング） | **追加** | `a161_triggers_...`（プレイ前の取得は発動せず履歴にのみ反映＝プレイ配置時に遡及シード、プレイ後は即時発動、ラウンド境界で履歴リセット）、契約 `A161-before-play-no-grant` |
| 定義・仕様・契約の同期 | **追加** | `a161_definition_and_spec_match_the_printed_text`（定義・仕様 JSON・テスト契約のケースID完全一致、4人用限定の境界含む） |

補足: `tests/a161_patch_caretaker.rs`（ディスパッチャレベル）と `src/vocab_ext_ops.rs` の述語単体テストは既存として維持。本 PR のシナリオは実 `Game` アクションを通した実動カバレッジで、既存と重複しない。

## 4. データ契約と生成元

- `scripts/build_bga_card_specs.py` の A161 エントリに10ケース追加（計12ケース）し、`implementation_status` を `tested` に更新。
- `data/bga-card-specs/A161.json`（`review.test_case_ids` 12件・`implementation_status: tested`）と `data/bga-card-tests/A161.json` は `--cards A161 --force` で生成元に合わせて更新。
- `data/bga-card-base-ledger.csv` A161 行の `implementation_status` を `implemented` から `tested` に更新（台帳と仕様は同値、`scripts/check_bga_card_status_consistency.py` は不一致0件）。
- ローカル検証: `python3 scripts/validate_bga_card_specs.py`（errors 0）、`python3 -m unittest tests.test_bga_card_specs_builder`（OK）、`python3 scripts/check_bga_card_status_consistency.py`（不一致0件）。Rust 検証は GitHub Actions `Rust CI` / `CI required` で行う（ローカル cargo/rustup は未使用）。

## 5. 参照した実装経路

- 発動判定（ディスパッチャ経路）: `src/card_events/conditions.rs::worker_condition_holds` の `AfterWorkerGainIfSameGoodAccumulationUsed`。`WorkerPlaced` トリガ、所有者 = 行為者、`work_phase_used_spaces` は `commit_worker_placement` が配置確定後に遡及シードし `start_round` で消去。
- 評価経路: `src/cards/mod.rs::after_worker_if_used`（`evaluation.rs` からの呼び出し）。
- 条件述語: `src/vocab_ext_ops.rs::same_good_already_taken_before` / `accumulation_good_kind`（本修正で会議所を None に統一）。
- 正規の累積分類: `src/space_accum.rs::space_accum_kind`（会議所→None、市場→動物、その他→`accumulation_for`）。

## 6. 触れていない保護対象

`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい Actions artifact も追加していない。ローカル cargo/rustup は実行していない（Rust 検証は GitHub Actions `Rust CI` / `CI required`）。
