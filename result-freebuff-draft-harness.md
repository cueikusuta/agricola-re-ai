# 10-7ドラフト：計測ハーネス接続と時間切れの仮置き

ブランチ `feat/freebuff-draft-harness`。基点 `origin/main` = `c019be0`。マージ禁止。

## 1. 着手前に確認した現状（origin/main）

- 10-7同時ドラフトの**手順は実装済み**（`src/draft.rs`：10+10配布、7巡、同時コミット後の一括移送、右回り、最終7+7、残り3枚ずつ非公開破棄）。
- **計測ハーネスからの実行も実装済み**：`src/eval_harness.rs` の `fixture_draft_setup` / `play_draft` を `src/bin/eval_harness.rs --draft-mode draft_10_7_simultaneous --cards fixture_4p` が使う。カードは合成40+40（`FIX-*`）で、機能検証専用。
- 欠けていたのは**制限時間を超えた場合の扱い**だけ。行は `draft_pick_budget_enforced=false`、`pick_timeout_count=0` 固定で、期限は観測のみだった（設計§3.5が「強制機構が実装されるまで10秒遵守は主張しない」と明記）。

## 2. 実装した範囲

### 2.1 エンジン（`src/draft.rs`）

- `DraftRuleset.decision_time_limit_ms: Option<u64>`（既定`None`、保存・復元対象）。
- `DraftTimeout{seat, round, occupation, minor}`（公開記録）と `DraftAction::TimeoutPick`（再演ログ）。
- `DraftState::commit_timeout_pick(seat, token)`：その席の観測だけから `cpu_pick` の決定的合法手を選び、確定。壁時計は保存せず、再演は時計非依存で同一ハッシュ。
- `DraftObservation.timeouts` で全席に公開。`state_hash` と不変条件に含めた。

### 2.2 ハーネス（`src/eval_harness.rs` / `src/bin/eval_harness.rs`）

- `play_draft(setup, seat_ais, pick_budget)`。期限超過時は遅れた意思決定を破棄し、合法手で続行、`timeouts_by_seat` に記録。
- `--draft-pick-budget-ms N`（既定 `0`＝観測のみ、`1..=60000` で強制）。ドラフトなしでの指定は拒否。
- 行：`pick_timeout_count`（焦点席の期限フォールバック回数）、`draft_pick_budget_enforced`、`focus_observed_all_picks_within_budget`。
- manifest `compute_budget`：`draft_pick_budget_ms` / `draft_pick_budget_enforced` と説明文字列 `draft_pick=...`。
- `scripts/eval_report.py`：強制・非強制それぞれの型と合否欄を検証。

## 3. テスト

- `tests/m11_draft.rs`：配布重複なし・7巡で7+7・残り非公開（2/3/4人）、開始前の他人の束の非公開、時間切れの公開記録と再演、`decision_time_limit_ms` の保存復元。
- `src/eval_harness.rs`：予算0で全28ピックが期限切れ→合法手で完走、`timeouts_by_seat=7`ずつ、再演ハッシュ一致、非強制時は記録なし。
- `tests/eval_harness_smoke.rs`：`--draft-pick-budget-ms 1` で行とmanifestが強制を報告。

## 4. 残した範囲と理由

- **正式な時間切れ規定**は未決定のまま（失格・強制パス・持ち越し等）。指定どおり「合法手で続行し、記録する」を仮置きとして実装。
- **4人10-7の公式カード**は G1 40+40 未達のため、従来どおり `fixture_4p` の機能検証のみ。合成カードを公式プールとして扱わない。
- **10-7非ドラフト（一括選択）の時間切れ**は対象外（今回の依頼はパス式10-7）。
- Actions は PR #678 で全チェック pass（rustfmt / clippy / cargo test / M1・M2・M7 seeded performance / Pipeline gates / Python unittest discovery）。
