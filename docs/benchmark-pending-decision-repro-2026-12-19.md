# カード有効ベンチマークのpending decision再現（案件 #2303 / 旧Issue #2124 分割1/2）

## 現象

`cargo run --release --locked -- --benchmark-cards 10 --seed 901`（および
`--additional-action-space`）が Fencing のアクションで pending decision に停止し、
`apply cannot represent an interrupt` で終了する。

- 証拠: GitHub Actions run 50266816628（Rust CI / M1-M2-M7 seeded performance）、
  対象 HEAD `a494ae173104beb6d173519939eab45737fa3911`
- CI ログ: `Benchmark failed: policy action Fencing failed: action paused on a pending decision; apply cannot represent an interrupt — use apply_with_plans and Game::resolve_pending_and_resume`

## 未確定の具体的 pending kind（実行側の調査記録）

ローカルで `cargo` を実行しない前提のため、CI ログ上では
`policy action Fencing failed: ...` と `Fencing` と `cannot represent an interrupt`
しか確認できず、どの card / kind が pause しているかは未確定のまま残した。
調査メモでは候補として次の組み合わせを記録する（A034 の `after_fence_build_exchange` は
`src/pending.rs` の `default_resolution` で `Custom` kind に decline default が
登録済みであるため、**当該エラーとは別の kind である可能性が高い**）:

- `PendingKind::BuildStable` で headless default が適用されないパス（`BuildStable { .. }`
  は `default_resolution` で `site_index: Some(0)` を返すが、D089 は `wood_cost: 0` のため
  `supply.wood < wood_cost` 条件で resolution を `Resolved` として返す）。
  ただし headless default はあるが、`src/benchmark.rs` の `play_to_end` はどちらかというと
  strict `apply` 経路（`apply_with_harvest_policy`）を通り、`default_resolution` の fallback
  が遅延する経路で停止する。
- `PendingKind::ChooseTriggerOrder`（複数 card の trigger が同時発火した場合）:
  これは headless default を持たない（`_ => None`）ため、one-shot 経路では
  "cannot represent an interrupt" エラーになる。
- `Custom` kind で `headless_default_resolution` が `None` の shape（例:
  `after_fence_build_stable` / `after_fence_place_sheep_on_large_pasture` /
  `after_fence_new_pasture_gain` 等の Fencing 系 Custom handler）。
- `PendingKind::ChooseAnimalPlacement` / `ChoosePayment` など、実際に人間の選択を必要
  とする kind（fence 建設は animal placement を要求しうるハンドラを含みうる）。

厳密な kind は分割2/2（旧Issue #2124）で `apply_with_plans` で実際に pause する位置を
追跡して確定すること（本案件では誤記しない）。再開処理の修正は別カードに委ねる。
（2026-12-23 追記: main では当該現象が再現しないため、固定seedテストが green で
守る内容は「ベンチマークが pending decision で中断せず完了する」ことに変更した。
後述の「2026-12-23 検証結果」を参照。）

## 調査結論（再開の形と無限再開を防ぐ条件）

1. **正しい選択の形**: pause されたアクションの再開には `Game::apply_with_plans` で
   pending decision を通常のトランザクションの外で受け取り、
   `Game::resolve_pending_and_resume(PendingResolution::...)` で `PendingResolution` を
   指定して継続を実行する。`PendingResolution` は paused kind ごとに legal な形
   （BuildStable → `site_index`、ChooseGain → `chosen`、ChoosePayment → `chosen`、
   ChooseTriggerOrder → `chosen_order`、Custom → `payload` など）でなければならず、
   `validate_resolution` で検証される。
   - 例（`src/policy.rs` の E122 専用経路）: `apply_with_plans` で `Transition::Paused` を得てから
     `PendingResolution::ChooseGain { chosen }` をレスポンスとして
     `resolve_pending_and_resume` する。通常経路も同じ形（`headless_default_resolution()`
     がある kind は一括 resolve、ない kind は Err で停止）。
2. **無限再開を防ぐ条件**: `DEFAULT_EVENT_BUDGET`（64）ループで収束判定する。
   ループ内で `Transition::Paused` が続くだけで `headless_default_resolution()` が
   `None` のままなら `Err("policy action did not converge")`（E122 経路）か
   `Err("apply cannot represent an interrupt …")`（one-shot 経路）で終了する。
   収束した（`Transition::Completed`）か、`Err` で打ち切る。`headless_default_resolution()`
   が返す default は legal な受け取り形でなければならず、default でない kind は
   one-shot パスでは headless では answer しない（"needs a player decision"）。
3. pending decision の再開処理そのものの修正は分割2/2（旧Issue #2124）の担当とする。
   本案件では再現テストと調査記録のみを追加し、カード効果・仕様・ベンチマーク判定基準は変更しない。

## 再現テスト

`src/benchmark.rs` の `benchmark_cards_seed_901_completes_without_pending_decision_abort`:
`card_set_for_game(2, true)` で `ci.yml` の m7 波と同一構成（`eval` 左席 =
`DetailAwareEvaluationPolicy` + `CardChoiceDetails`、右席 = `GreedyPolicy`、
追加アクションスペース OFF）の
`compare_policies_with_cards(&evaluation, &GreedyPolicy, 10, 901, false, &set)`
を実行し、ベンチマークが 20 試合完了すること（pending decision による中断なし）を
assert する。スコアは構造的不変条件のみを検査する（実装済みカードの全プールは
カード追加のたびに変わり、正確な経路は main 間で安定しないため）。
この構成で将来アクションが pending decision で停止する変更が入ればテストは `Err` を
受けて失敗し、interrupt 契約の逸脱を CI で検出する。

## 2026-12-23 検証結果（mainでは現象は再現しない）

初版テストを固定した PR #2908 の CI（run 51214046910）で `expect_err` が失敗し、
ベンチマークが最後まで完了することが判明した（初版が実際に実行した素の
`EvaluationPolicy` 構成での `MatchSummary { seeds: 10, games: 20,
additional_action_space_enabled: false, left_wins: 20, right_wins: 0, ties: 0,
left_mean_score: 21.4, right_mean_score: 0.8, left_mean_margin: 20.6, left_win_rate: 1.0 }`）。
出典を再調査した結果、次のことが確定した。

- 停止の証拠 run 50266816628（2026-12-18, workflow_dispatch）は arena ブランチ
  `arena/40e4084e-agricola-re-ai` の HEAD `a494ae173104beb6d173519939eab45737fa3911`
  での実行であり、同ブランチ固有のコミット（`d463495f8` refactor(cards): unify B
  chapter definitions、`26c4877a9` refactor card boundary dispatch and improvement
  rules、スタイル修正2件）は main に未マージである（main との merge-base は
  `7ca59c247`）。
- main では同コマンド（m7-off `--benchmark-cards 10 --seed 901`、および
  `--additional-action-space` 付きの m7-on）が完了する。PR ベース（`c3859e721`）
  以降の main 実行 run 50544712273（HEAD `732161934`）と 2026-12-23 の
  run 51217403700（HEAD `ae14d1bbe`）で M1/M2/M7 seeded performance は成功している。
- 初版テストは CLI の `eval` 左席（`DetailAwareEvaluationPolicy` +
  `CardChoiceDetails`）ではなく素の `EvaluationPolicy` を使っており、実行経路自体が
  `ci.yml` の m7 波と異なっていた。

したがって「Fencing pending decision で停止する」現象は main には存在せず、停止を
期待するテストを main で green にすることはできない。テストは m7 波と同一構成での
完了を固定する形に変更した（前節）。one-shot `apply` が pause を表現できず
`apply cannot represent an interrupt` で拒否する契約そのものは engine に現存し
（`src/engine.rs` の apply 経路、`src/policy.rs` の `apply_policy_action`）、
再開処理そのものの担当は分割2/2（旧Issue #2124）のままである。

## 著名な OSS で同種の仕組みを確認

- Godot Engine（公式ドキュメント）: 明示的な pause 状態と自動/手動レジューム
  https://docs.godotengine.org/en/latest/tutorials/scripting/pausing_games.html
  （`SceneTree.paused` で pause し、`_process` 等を停止、resume で再開。シグナルは pause 中も発火）
- bluesky（NSLS-II / Next Generation Synchrotron Light Source Services の OSS シミュレーションフレームワーク）
  https://blueskyproject.io/bluesky/v1.13.0a4/state-machine.html
  （RunEngine は checkpoint まで停止・再開でき、`RE.resume()` / `RE.abort()` で explicit に再開/中断）

### 取り入れる点
- **明示的な pause/resume 境界**: one-shot の適用（`apply`）は pause を表せないため違法系として
  即座に Err を返し、`apply_with_plans` のような pause を表す境界を別経路として明示する。
  これは Godot の SceneTree.paused による明示的停止と同じ構成。
- **checkpoint / bounded resume**: resume は checkpoint（ここでは event budget 64）まで
  有限回しか追跡しない。bluesky の "rewind to the most recent checkpoint" 相当の設計
  （ここでは `DEFAULT_EVENT_BUDGET` ループと収束判定）として採用する。

### 取り入れない点（理由付き）
- **black-box な再現・checkpoint リプレイでの暗黙再開**: 現在の pending decision は
  `PendingDecision` と `Continuation` として明示的に記録され、`resolve_pending_and_resume`
  経由でのみ再開する。リプレイ可能な履歴と state hash 整合性を保つ既存の
  `pending_resolution` イベント方式と干渉しないよう、暗黙の接続は行わない。
- **失敗した action の自動補償・報酬付け替え**: このベンチマークでは Fencing が pending
  で停止する現象を固定seedで再現することだけを目的とし、効果適用や再開処理の修正はしない。
  それらは分割2/2で別カードが担当する。
- **外部ステップへの同期（例: frame 単位の timed interruption）**: Mesa の timed action
  のようにタイムアウト型の中断は使わない。本エンジンの pending decision は
  決定不能/人間の選択を必要とする契機で停止し、時間や clock には依存しない。

## 関連参照

- `src/pending.rs`: `PendingKind::default_resolution`（one-shot headless で auto-answer 可能な kind）
- `src/engine.rs`: `apply_with_plans`（allow_pause=true 時に pause を commit、false 時は Err）
- `src/policy.rs`: `apply_policy_action`（E122 専用経路・DEFAULT_EVENT_BUDGET ループ収束判定）
- `src/model.rs`: `DEFAULT_EVENT_BUDGET = 64`、`resolve_pending_and_resume`
- `src/benchmark.rs`: 固定seedテスト
  `benchmark_cards_seed_901_completes_without_pending_decision_abort`（m7 波同一構成での
  完了を固定。初版の停止再現テストは「2026-12-23 検証結果」のとおり完了固定に変更）
