# RESULT: C125 夜間労働者（Nightworker）実装

- ブランチ: `arena/4d63ae51-agricola-re-ai`
- ベースコミット: `68a8864a6fcccb0626c4910aa0daf6be666869f6`（main）
- 日付: 2026-12-09
- 依頼: /tmp/arena-coding-uploads/arena-31-C125実装.md（1リクエスト = 1 PR、マージは行わない）

## 1. 目的と用語

C125 夜間労働者（Nightworker）は職業カード（occupation。プレイすると自分の場に残り、
以後のゲームに継続して効果を及ぼすカード）である。印刷効果は「各作業フェイズ（work
phase。1ラウンドの労働者配置の区間）の開始時に、自分の在庫（パーソナルサプライ）に
建築資材がない場合、その資材の累積スペース（action space。毎ラウンド利用者が少ない
ほど品物が積み上がるスペース）に人物1人を追加配置できる（任意）。その後ゲームは開始
プレイヤーから通常どおり続行される」というもので、効果の実装のみを本 PR で行う。

仕様 JSON（`data/bga-card-specs/C125.json`）の未解決項目4件は、BGA wiki のカード頁
（agricola.cloudfree.jp/?p=2964）の照合と依頼者の決定により次のとおり解決した。

| 未解決項目 | 解決内容 |
|---|---|
| 建築資材の範囲 | 木材 (wood)・粘土 (clay)・葦 (reed)・石材 (stone) の4種（食料は含まない） |
| 「在庫にない」の意味 | 所有者のパーソナルサプライ内の当該資材の個数が 0 であること |
| 通常配置との順序 | 作業フェイズ開始時に発動し、通常配置より前に行う。その後は開始プレイヤーから続行 |
| 労働者数への計上 | 追加配置した人物は通常の労働者数（work quota）を消費する |

## 2. 実装内容

用語: 保留決定（pending decision）はプレイヤーの選択待ちの一時停止状態。解決
（resolution）で選択が適用され、`Continuation` が作業アクションの残りを再開する。

| ファイル | 内容 |
|---|---|
| `src/cards/mod.rs:2046` | `PassiveRule::BeforeWorkPhaseWorkerPlacement` 追加（既存2箇所の網羅 match にも追加: `src/cards/mod.rs:3687` ほか） |
| `src/cards/band_c.rs:802` | `verified_band_c_placement_cards()` 追加（C125 の `CardDefinition`。コスト0・0点・上記パッシブ1つ） |
| `src/registry.rs:1323` | デフォルトレジストリの独立カード一覧に上記章ビルダーを登録（実装済みカードとして実験プールに入る） |
| `src/pending.rs:354` | `PendingKind::BeforeWorkPhaseWorkerPlacement { source_card, options }` 追加 |
| `src/pending.rs:520` | `PendingResolution::BeforeWorkPhaseWorkerPlacement { space: Option<Space> }` 追加（`None` が辞退） |
| `src/pending.rs:624` | `default_resolution` は辞退を返す（B016 の任意効果と同じ規約。ワンショット実行経路が自動辞退する） |
| `src/pending.rs:975` | `validate_resolution` で選択スペースが提示済み選択肢に含まれることを検証 |
| `src/engine.rs:1074` | `before_work_phase_worker_options` 提示対象の算出（建築資材・在庫0・空き・公開済み・追加スペース相互排除・D050 対外援助の使用禁止を考慮） |
| `src/engine.rs:1102` | `offer_before_work_phase_placement` 各作業フェイズ開始時の提供作成（席順で最初の該当所有者1人へ1回） |
| `src/engine.rs:1141` | `apply_before_work_phase_worker_placement` 累積の全量を所有者の在庫へ移し、人物1人を通常の労働者数に計上して配置 |
| `src/engine.rs:1627` | ワンショット `apply` 経路の末尾で自動辞退、一時停止許容経路（`apply_with_plans`）では `Transition::Paused` として提供を提示 |
| `src/model.rs:1799` | `Game::start_round` の末尾で提供を作成（ラウンド開始ディスパッチより後・最初の決定） |
| `src/model.rs:2811` | `resume_post_work` の末尾で再開中に開いた提供を `Transition::Paused` として伝播 |
| `src/model.rs:3689` | `apply_pending_resolution` で解決（辞退は無変化・受入は累積移動と配置） |
| `src/policy.rs:1553` | AI 用の `auto_pending_resolution` は辞退を返す（再開ループ内で停滞しないため） |
| `docs/bga-card-effect-vocabulary.md` | 語彙 `place_worker_on_accumulation_space` と Rust 実装への写像を追補 |

## 3. データ更新（依頼どおり台帳と仕様 JSON を整合）

| ファイル | 内容 |
|---|---|
| `data/bga-card-base-ledger.csv:462` | C125 行の implementation_status を `not_started` → `implemented` |
| `data/bga-card-specs/C125.json` | `review.status` を `needs_resolution` → `bga_checked`、`unresolved_fields` を空に、`implementation_status` を `implemented`、checked_on を 2026-12-09 に更新。解決内容を `effects[].steps[].params` に記録し、印刷の "may" に合わせ `optional` を `true` に |

`docs/card-catalog-ae-audit.csv`（公式照合の監査台帳）は公式照合未実施のため変更していない。

## 4. テスト

Rust シナリオテスト `tests/card_scenarios/c125_nightworker.rs` に15件（`fn c125_<case>` 形式）。
契約 JSON（`data/bga-card-tests/C125.json`）の3ケースに加え境界条件を含む。駆動は
`Game::start_round()`（提供の作成地点）と `Game::resolve_pending`（継続なしの決定は
直接解決できる）による。テスト契約 JSON は既存3ケースのまま（B060 と同様、Rust 側が
契約を包含する形）。

| テスト | 確認内容 |
|---|---|
| `c125_normal_play_has_no_immediate_effect` | 契約 C125-normal: プレイ直後の効果なし |
| `c125_normal_work_phase_start_offers_placement` | 提示の選択肢が木材・粘土・葦の累積スペース（2人盤）となる |
| `c125_wood_accumulation_places_person_and_takes_accumulation` | 契約 C125-wood-accumulation: 木材0なら木材累積を選べる。累積の全量を取得・人物配置・開始プレイヤー続行 |
| `c125_clay_accumulation_places_person_and_takes_accumulation` | 契約 C125-clay-accumulation: 粘土0なら粘土累積を選べる |
| `c125_no_offer_when_every_material_is_in_supply` | 4資材すべて保有なら提供なし |
| `c125_supply_filter_excludes_held_materials` | 保有資材の累積スペースは選択肢から除かれる |
| `c125_food_accumulation_spaces_are_never_offered` | 食料累積（漁）は0食料でも提示されず、明示選択も拒否される |
| `c125_unrevealed_round_spaces_are_not_offered` | 未公開の石切場（採石場）は選択肢に含まれない |
| `c125_decline_changes_nothing` | 辞退は合法で状態無変化 |
| `c125_placement_counts_against_the_worker_quota` | 追加配置は通常の労働者数を消費し、通常配置はその後も続く |
| `c125_offer_repeats_at_every_work_phase_start` | 辞退後も毎ラウンドの作業フェイズ開始時に再提示される |
| `c125_no_offer_without_the_card` | カード未プレイなら提供なし |
| `c125_resolution_must_reference_an_offered_space` | 提示外のスペースへの解決は拒否され、決定は保持される |
| `c125_zero_accumulation_grants_no_goods_but_places_the_person` | 累積0（防御経路）では品物を得ないが人物は配置される |
| `c125_card_definition_is_the_expected_passive` | 登録定義（職業・コスト0・0点・対象パッシブ）の固定 |

## 5. ゲート実行結果（ローカル）

- `cargo fmt --all -- --check`: 合格
- `cargo clippy --locked --all-targets --all-features -- -D warnings`: 変更行に起因する指摘ゼロ。ただしローカルの clippy（Rust 1.88 系ツールチェーン）は既存コードに対して `uninlined_format_args` 48件・`nonminimal_bool` 6件・`ptr_arg` 1件・`manual_range_contains` 2件を警告（変更差分の外側のみ。全指摘の行番号と差分 hunk の照合済み）。これらの既存 lint カテゴリを許可した `-D warnings` 実行では 0 件で合格。CI の Actions チェック（`ci.yml` の clippy ジョブ）が正本
- `cargo test --locked` 全件: 合格（120テストバイナリすべて ok、失敗0）
- `scripts/pre_pr_gate.sh card_scenarios`: 上記3項＋Python ゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py`）すべて合格
- Python 単体テスト（`tests/test_*.py` 290件）: 合格

補足: 作業中に main が PR #945（複数プレイヤー間効果とタイミング効果のカード群）で更新されたため、本実装コミットを最新の main（320dfbe）にリベース（rebase。土台を最新に付け替えて差分を作り直す操作）して再統合した。衝突3ファイル（`src/pending.rs` / `src/model.rs` / `src/policy.rs`）は #945 側の新規決定種別（A128/C152/C112/A132）と本実装の決定種別を両立する形で解決し、リベース後に全ゲート（fmt / clippy / 全テスト 121バイナリ）を再実行して合格している。

## 7. Actions チェック（リポジトリ規定の記録先）

リポジトリ規定により、ゲートの実行結果は PR 本文の「Actions チェック」節に**チェック名と Run URL** で記録する（ローカル実行値ではない）。PR: https://github.com/cueikusuta/agricola-re-ai/pull/951

## 6. 既知の制限（Level-1 スコープ）

- 夜間配置は通常の労働アクションではなくルール上の配置として扱うため、労働者配置後のカード効果（after-worker トリガー。A015/A023/A024 等）は発火しない。BGA の挙動に合わせる必要が生じた場合は対応を拡張する。
- 複数所有者（森林保護者・内地管理者・郊外指導者との併用）が同時期に該当する場合は、席順で最初の該当所有者にのみ1回提供する。これらのカード自体は本 PR の対象外。
- ヘッドレス（ワンショット）実行経路と AI の自動解決は印刷の任意性に従い辞退する。配置を取る場合は `Game::resolve_pending` / `Game::resolve_pending_and_resume` で明示的に解決する。

## 8. コンフリクト解消マージ（origin/main 取り込み、fd249a2d 時点）

`origin/main` を `git merge` で取り込み（force-push なし）、C125 の論理変更14ファイル以外はすべて現行 main の内容で解決した（旧土台由来の非 C125 ファイルは main 側へ統一し、マージ後の main との差分は C125 関連ファイルのみ）。現行 main の API に合わせた適応は次のとおり:

- `src/policy.rs` の旧来の自動解決ハンクは移植していない。現行 main には `auto_pending_resolution` はなく、ワンショット経路は両アクション末尾で `PendingKind::default_resolution`（本カードは辞退）を通して解決を続行するため、同等の挙動が既に main 側の汎用経路で得られる（`all_registry_cards_driven_through_production_paths` 等で確認）。
- 旧 `src/engine.rs` ハンク2（アクション末尾で保留を明示的に一時停止へ変換）と旧 `src/model.rs` ハンク2（再開完了時の二次保留の表面化）も移植していない。現行 main の両末尾は元々 `next.pending` を `Transition::Paused` へ変換し、ワンショット時はデフォルト解決ループを行うため不要だった。
- 選択肢算出の建築資材判定は現行 main の `crate::card_effect_special_ops::is_building_material` を使用し、旧土台にあった `round_space_banned_for` フィルタは現行 main に同名関数がないため除いた（公開済み・未使用・相互排除のフィルタは `available_spaces_for_resume` が適用する）。
- `PassiveRule` の旧レガシー複製箇所は現行 main では `src/card_events/legacy.rs` に分離されているため、そちらにも無操作アームを追加した。
- 仕様 JSON と語彙文書は現行 main の 2026-12-08 版（公式付録・Compendium 照合済み、`resource_types` 等の現行パラメータ）土台の上に、`implementation_status` を `implemented` に更新し、労働者数消費などの確定解釈を追記する形で統合した。台帳 CSV も現行 main の行（注記列あり）で `implementation_status` のみ更新した。

ローカル事前検査（マージ後ツリー）: `cargo fmt --all -- --check` 合格、`cargo clippy --locked --all-targets --all-features -- -D warnings` 合格、`cargo test --locked --test card_scenarios`（85件、C125 15件を含む）合格、`cargo test --locked --test m6_verified_pool` 合格、`cargo test --locked --lib mcts::tests::sample_game_distribution_digest_is_stable` 合格、`repro_all_cards_per_player_count_parity` / pending 関連34件 / registry 関連27件 / `random_legal_invariants` 4件も合格。コミット済み突合レポート（`docs/card-implementation-diff.json` / `.md`）も `scripts/card_impl_diff.py` で再生成し、C125 の定義追加（code_cards 274→275）と台帳実装状態を反映した（`test_card_impl_diff` 39件合格）。Actions チェック名と Run URL は PR 本文の「Actions チェック」節に記録する。
