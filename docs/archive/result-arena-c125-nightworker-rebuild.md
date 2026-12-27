# RESULT: C125 夜間労働者（Nightworker）— PR #951 ユニーク意図の再構築

- ブランチ: `atelier/rebuild-pr-951`（`origin/main` = `5ed4077d9` 直上）
- 再構築元: PR #951（`arena/4d63ae51-agricola-re-ai`、HEAD `5639df777`、OPEN・未マージ）
- 日付: 2026-12-23
- 方針: 「Rebuild ONLY the unique intent of PR #951 on current main」。旧ツリーのマージはしない。既に main に統合済みの内容は再実装しない。

## 1. main 側の既存統合との差分確認（再実装を避けた部分）

PR #951 の差分を `git diff 5639df777^2 5639df777`（最後の main マージの main 側親との差分）で切り出し、現行 main と照合した。次の内容は **main に既に存在するため再実装しなかった**。

| 項目 | main 側の現状 |
|---|---|
| 仕様確定（未解決項目4件の解決・出典追補） | `data/bga-card-specs/C125.json` に `review.status: bga_checked` と Official Lookout Appendix（2026-12-08 checked）等の出典・`notes` が統合済み。本 PR は `implementation_status` の更新（not_started → implemented）と `checked_on`/`notes` の追記のみ |
| テスト契約 | `data/bga-card-tests/C125.json`（3ケース）は main に存在 |
| 語彙 `place_worker_on_accumulation_space` | `docs/bga-card-effect-vocabulary.md` の 2026-12-08 追補で語彙自体は確定済み。本 PR 独自の残りは「Rust 実装への写像」追補 |
| T3 労働者配置基盤 | `src/worker_placement_ops.rs` / `src/worker_placement_t3_ops.rs` に `C125Nightworker` 列挙・`c125_can_preempt_space`・`PreemptiveFirst` 等のルールヘルパが Issue #592 系で統合済み。ただしエンジン本体（作業フェイズの開始経路）には未接続で、C125 の `CardDefinition` も未登録、テストも無し |

また、PR #951 固有コミットのうち `e982652da`（A058 の on-play 投影での明示 no-op アーム2行）は C125 と無関係で、main の `apply_on_play_effects_at_round` は `_ => {}` の catch-all で同一挙動のため**取り込まなかった**（dropped-as-out-of-scope）。

## 2. 採用した実装形態（現行 main の作法への適合）

旧 PR は `src/cards/band_c.rs` に章ビルダー `verified_band_c_placement_cards()` を追加し、`src/registry.rs` と `src/cards/tests.rs`（章配列 21→22）、`tests/card_scenarios/c125_nightworker.rs`（ハーネス `Scenario`）を触る形だった。現行 main では新規カードの作法が **1枚1ファイル（`src/cards/per_card/<id>.rs`、build.rs が収集して `all_per_card_definitions()` 経由でバンドに連結）** に移っている（B029/B035/B081 と同じ形）。

そのため本再構築では:

- 定義は `src/cards/per_card/c125.rs` に置き、`registry.rs`・`cards/tests.rs` の変更は不要（build.rs の自動収集で `verified_band_c_cards()` に連結され、デフォルトレジストリにも登録される）。
- テストは `tests/`（保護パス）を触らず、同じファイルの `#[cfg(test)] mod tests` に B081 と同じ `Game::with_cards` + `verified_basic_card_set(2)` ハーネスで移植した（15件すべて移植・旧PRの `Scenario` 固有のヘルパ呼び出しを直接呼び出しに置換）。
- 提示の作成位置は、旧PR最終版と同じく `Game::finish_round_opening`（`Game::start_round` の末尾、main に抽出済みの作業フェイズ開始経路）の末尾。`queue_due_round_space()` の一時停止は握りつぶさず返す（旧PRの 668e14e4e の修正を踏襲）。
- `src/policy.rs` への変更は行わない。旧PR当時の `auto_pending_resolution` は現行 main に存在せず、ワンショット既定は `PendingKind::default_resolution`（pending.rs）で担保される（B016 規約の辞退）。

## 3. 実装内容（ファイル・行は再構築後のもの）

| ファイル | 内容 |
|---|---|
| `src/cards/per_card/c125.rs` | C125 の `CardDefinition`（職業・コスト0・0点・`Passive`1つ）+ シナリオテスト15件 |
| `src/cards/types.rs` | `PassiveRule::BeforeWorkPhaseWorkerPlacement` 追加（列挙末尾ではなく D154 の直後。serde は名前タグ付けで保存互換に影響しない） |
| `src/cards/mod.rs` / `src/card_events/legacy.rs` / `src/card_events/passive_handlers.rs` | 新 variant の網羅 match への no-op アーム（提示はエンジンのラウンド開始経路が作成し、プレイ時は何も格納しない） |
| `src/pending.rs` | `PendingKind::BeforeWorkPhaseWorkerPlacement { source_card, options }`（列挙末尾に追記し、C125 以前のセーブを読めるまま保つ）、`PendingResolution::BeforeWorkPhaseWorkerPlacement { space: Option<Space> }`（`None` が辞退）、`default_resolution` の辞退アーム、`validate_resolution` の提示外スペース拒否アーム |
| `src/engine.rs` | `before_work_phase_worker_options`（建築資材4種 × 所有者の在庫0 × 空き・公開済み・追加スペース相互排除のフィルタ。労働者数の残りが無ければ空）、`offer_before_work_phase_placement`（席順で最初の該当所有者へ1回作成）、`apply_before_work_phase_worker_placement`（累積の全量を在庫へ移し、人物1人を通常の労働者数に計上して配置。`active_player` は開始プレイヤーのまま） |
| `src/model.rs` | `finish_round_opening` の末尾で `queue_due_round_space()` の一時停止を保持しつつ提供を作成し、保存済み決定を `Transition::Paused` として返す（アクション末尾の両経路から一時停止として提示される） |
| `src/model/pending_resume.rs` | 決定の再開経路に C125 アーム（辞退は無変化、受諾は提示済み選択肢の再確認のうえ適用） |
| `data/bga-card-base-ledger.csv` | C125 行の `implementation_status` を `implemented` へ（台帳≠スペック整合ゲートのため lockstep） |
| `data/bga-card-specs/C125.json` | `implementation_status: implemented`、`checked_on: 2026-12-09`、`notes` に BGA wiki 再確認の記録を追記 |
| `docs/bga-card-effect-vocabulary.md` | 「2026-12-09追補：C125 夜間労働者の Rust 実装への写像」を追加（語彙→`PassiveRule`/`PendingKind`/`PendingResolution`/エンジンの対応。提示位置は現行の抽出後構造に合わせた表記） |
| `docs/card-implementation-diff.json` / `.md` | `scripts/card_impl_diff.py` で現行ツリーから再生成 |

## 4. テスト（`src/cards/per_card/c125.rs` 内・15件）

契約3ケース（C125-normal / C125-wood-accumulation / C125-clay-accumulation）に加え、旧PRの境界テストをすべて移植:

- 保有資材の累積スペースは選択肢から除かれる／4資材すべて保有なら提供なし
- 食料の累積スペース（漁）は在庫0でも提示されず、明示選択も拒否される
- 未公開の採石場（Western/EasternQuarry）は選択肢に含まれない
- 辞退は合法で状態無変化、以後も毎ラウンド再提示される
- 追加配置は通常の労働者数を消費する（配置後の日雇いで quota に達する）
- カード未プレイなら提供なし／提示外スペースへの解決は拒否され提供は残る
- 累積0の防御経路（品物を得ないが人物は配置される）／定義と登録の固定テスト

## 5. 実行した検証（ローカル許可範囲）

- `python scripts/validate_card_catalog.py`: 合格（errors: []）
- `python scripts/validate_bga_card_specs.py`: 合格（errors: []）
- `rustfmt --edition 2021 --check`（変更Rustファイル9本）: 合格（`cargo fmt --all` は本ホストでは os error 206 で死ぬため、SKILL 既定の rustfmt 直接呼び出しで代替）
- `cargo check`（実体 `~/.cargo/bin/cargo.exe` + `RUSTC=rustc`。PATH の cargo_ci_shim は WindowsApps python への権限拒否で起動不能だったため迂回）: 合格・警告0（初期1件の未使用 import は除去済み）
- `cargo test` / clippy / フルスイートはローカル実行の制限により未実施。監督プロセスが push 後の GitHub Actions で全テストを実行する（AGENTS.md 18）。

## 6. 既知の制限（旧PRから引き継ぎ・今回スコープ外）

- 夜間配置は通常の労働アクションではなくルール上の配置として扱うため、労働者配置後のカード効果（after-worker トリガー）は発火しない。BGA の挙動に合わせる必要が生じた場合は別カードで追跡する。
- `src/worker_placement_t3_ops.rs` の `c125_can_preempt_space` / `c125_schedule_preemptive_turn`（T3 ヘルパ）は本実装と独立して存在し続ける。エンジン本体の配線は本再構築の `PendingKind` 経路で行っており、T3 スケジューラ経路への統合は別作業（Issue #592 系のカード群一括配線）で扱う。
