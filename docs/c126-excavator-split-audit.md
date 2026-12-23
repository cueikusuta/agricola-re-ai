# C126 発掘者 — PR #908 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #908 `feat(cards): implement C109, C124, C126, C127, C137, C153 with review fixes and boundary tests`（head ブランチ `feat/exp-translate-c109-c124-c126-c127-c153`）からの
カード **C126 発掘者 (Excavator)** の切り分け。

## 結論

- 現在の `main`（`35246789de9c9a4b56a3f26ff62de91b542b7443`）は C126 を印刷本文どおりに実装済みであり、
  **発動条件・対象範囲・コストの食い違いは 0 件**。修正差分は不要。
- PR #908 の差分（`gh api repos/cueikusuta/agricola-re-ai/pulls/908/files` を `per_page=100` でページング、全 174 ファイル）に
  C126 固有のもの: `data/bga-card-specs/C126.json`、`src/cards/band_c.rs`、`src/cards/mod.rs`、`src/model.rs`
  （`AfterWorkerOptionalExchange` / `after_worker_optional_exchange` / `DayLaborer` を含む差分を全ファイル走査）。
  いずれも移植不要（理由は「PR #908 差分の確認」節）。
- 本 PR は監査記録 `docs/c126-excavator-split-audit.md` と、対象条件を確かめる単体テスト 2 件
  （`src/cards/band_c.rs` の `verified_band_c_tests`、`tests/` は保護対象のため変更せず）を追加する。
  （前例: C045 #2290 / A088 #2271 / A016 #2261 / C088 #2434 の監査PR）

## 印刷本文との照合

典拠は `data/bga-card-specs/C126.json`（構造化仕様、`review.status: bga_checked`・`unresolved_fields: []`）、
`data/bga-card-base-ledger.csv` の C126 行（`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外を利用する）。
カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・コスト・点数 | 職業・コストなし・0点（台帳 `cost: none` / `prerequisite: none` / `printed_points: 0`、仕様 `play.cost: []`） | `card("C126", occupation, vec![], ...)` → `CardKind::Occupation`・`cost: []`・`points: 0`・`use_limit: None`・`post_play: PlayedArea`（`src/cards/band_c.rs:1331`、`card()` ヘルパーは `use_limit: None` / `points: 0`） | 一致 |
| 発動条件 | 「アクションスペース『日雇い労働者』を使用するたび、その後に」— 所有者が日雇い労働者を使い終えた後、毎回 | `AfterWorkerGain { space: DayLaborer }` ×2 の条件は `trigger.site == WorkerPlaced && trigger.space == Some(DayLaborer)`（`src/card_events/conditions.rs:252`）。発火はコアアクション解決後の After フェーズ（`src/engine.rs:1898` の dispatch、コア収得は `src/engine.rs:6276`）、`use_limit: None` で毎回発火。仕様の `trigger: after_worker_space` / `frequency: every_use` / `snapshot: after_event` と整合 | 一致 |
| 対象範囲（誰の使用で・誰が得るか） | 所有者本人が日雇い労働者を使い、「追加で」所有者が木材1とレンガ1を得る（他プレイヤーの使用ではない旨は「誰かが」と明記する他カード（例: C164）との対比と、得る主語が所有者である読解による） | After フェーズの走査は `ctx.player.played_cards`＝**行動プレイヤー自身のプレイ済み札**のみ（`src/card_events.rs:396` `resolve_phase`）。他プレイヤー走査 `dispatch_after_worker_any_player`（`src/card_events/dispatch.rs:1197`）は `AfterAnyWorker*` / `AfterOtherPlayerWorkerGain` 等の専用バリアントのみ対象で、`AfterWorkerGain` / `AfterWorkerOptionalExchange` は含まない。収得先は `ctx.player` ＝行動者＝所有者（`src/card_events/worker.rs:3`）。空間スコープは `DayLaborer` のみ | 一致 |
| 任意交換（石購入） | 「さらに食料1を支払って石材1を購入しても良い」— 任意・毎回 | `AfterWorkerOptionalExchange { space: DayLaborer, give: Food×1, receive: Stone×1 }`（`src/cards/band_c.rs:1349`）。支払い可能な場合のみ所有者（`ctx.card_owner`）へ `PendingKind::Custom` を提示（`src/card_events/worker.rs:1318`、支払不能＝提示なし）。承認時は食料1を払い石材1を入手、辞退で何も起きない（`src/card_events/worker.rs:1537` `("B063" \| "C126", "optional_exchange")`、`src/model.rs:6011` の `after_worker_optional` 解決）。仕様の `optional: true` / `decision_owner: owner` と整合 | 一致 |
| 頻度・持続 | 使用のたび（制限なし）、常時 | `use_limit: None`、`duration: permanent` 相当（プレイ済み札として毎回照合）。仕様 `frequency: every_use` と整合 | 一致 |
| 対象人数 | 2/3/4人（仕様 `bga.eligibility` すべて `yes`、台帳 `eligible_2/3/4 = yes`） | `verified_band_c_cards()` 経由で `src/registry.rs:2093` にプール登録（`docs/card-implementation-diff.md` C126 行: `pool=verified_band_c_cards`） | 一致 |

### 対象範囲の境界（食い違いではないことの確認）

- **所有者以外の使用**: 上記のとおり発火しない。負例テスト
  `c126_does_not_trigger_when_another_player_uses_day_laborer`（`src/cards/band_c.rs`、本PR追加）で固定。
- **コア収得との合成**: 日雇い労働者のコア収得（`src/engine.rs:6276`、`Detail::None` で食料+2）は空間側の効果であり、
  C126 はその後に「追加で」木材1・レンガ1を上乗せする。C126 の印刷本文はコア収得額を規定しないため、
  コア収得額の正否は本監査の対象外（空間側の既存仕様の問題なら別件）。
- **任意交換の提示タイミング**: 支払い可否の判定は After フェーズ時点の所持で行われる
  （コア収得後の食料を含む）。同一次の使用につき提示される pending は1件のみで、辞退後の再提示はない。
  印刷本文に回数制限の記載はなく「しても良い」の任意交換として整合。

## PR #908 差分の確認（ファイル単位）

- `gh api repos/cueikusuta/agricola-re-ai/pulls/908/files?per_page=100` をページングし全 174 ファイルを確認。
  C126 固有の差分は以下（`C126` 文字列と `AfterWorkerOptionalExchange` / `after_worker_optional_exchange` /
  `DayLaborer` / `発掘` / `Excavator` / `mandatory_goods` で全パッチ走査）:
  - `data/bga-card-specs/C126.json` — `trigger: passive → after_worker`、`frequency: always → every_use`、
    `snapshot: live_state → after_event`、交換ステップを `other/pay_for_resource → exchange` に、
    `review: needs_resolution → bga_checked` への更新。**移植不要**: 現行 main の C126.json は
    既に同じ意味の修正後状態（`after_worker_space` / `worker_space_used` / `every_use` / `after_event` /
    `exchange` / `bga_checked`・`unresolved_fields: []`）になっている。main の語彙が正準で、
    #908 側の語彙（`after_worker` / `action_space_used`）は main のどの仕様でも使われない。
    メタデータ差（`checked_by` / `checked_on` / `implementation_status` / `notes`）は発動条件・対象範囲・
    コストに該当せず、かつ下記の観測事項のとおり main 側の状態同期は Atelier の処理領域。
    （main の仕様 JSON で `after_worker_space` を使うのは168ファイル、`after_worker` は0ファイル。
    `worker_space_used` は159ファイル、`action_space_used` は0ファイル。）
  - `src/cards/band_c.rs` — #908 側は独自フィールド構成の
    `AfterWorkerOptionalExchange { space, mandatory_goods, cost_good, cost_amount, gain_good, gain_amount }`
    で C126 を定義。**移植不要**: 現行 main は PR #1698（merge `28702737`）で
    `AfterWorkerGain`×2 ＋ main 構成の `AfterWorkerOptionalExchange { give, give_amount, receive, receive_amount }`
    （`src/cards/band_c.rs:1331`）として実装済みで、#908 とは独立に成立しており、意味も本文どおり。
  - `src/cards/mod.rs` / `src/model.rs` — 上記 variant と `after_worker_optional_exchange` 解決ハンドラの追加。
    **移植不要**: main は既に `AfterWorkerOptionalExchange`（main 構成）と
    `after_worker_optional` 解決（`src/model.rs:6011` → `src/card_events/worker.rs:1450`）を保有。
    #908 の variant は同じ名前でフィールド構成が異なるため、#908 のそのままのマージは main と
    コードレベルで衝突する（#908 側の問題であり、本切り分けの移植対象ではない）。
- マージベースの有無は compare API で確認: `main...feat/exp-translate-c109-c124-c126-c127-c153` は
  `status: diverged`、ahead 289 / behind 837、マージベース `cc0220f944d2aa5a9c1e6a1f075a2234f1bba77b`
  （PR #632 マージ時点の古い main）。C126 実装の PR #1698 はマージベース以前ではなく main 側で後日マージされており、
  #908 のブランチには含まれない。本切り分けは現行 `main` をベースとする。

## `main` の C126 実装照合（ファイル単位）

- `src/cards/band_c.rs:1331` — `CardDefinition`（`AfterWorkerGain` Wood/Clay ＋ `AfterWorkerOptionalExchange`、
  `verified_band_c_cards` プール、`src/registry.rs:2093` で登録）。
- `src/card_events/conditions.rs:252` / `src/card_events/resolve.rs:351` / `src/card_events/worker.rs:3` —
  発動条件と収得（先は `ctx.player` ＝行動者＝所有者）。
- `src/card_events/worker.rs:1318` — 任意交換の提示（支払可のみ・決定者は `ctx.card_owner`）。
- `src/card_events/worker.rs:1537` — C126 の確定解決（食料1払い石材1入手）。
- `src/card_events.rs:396` / `src/card_events/dispatch.rs:1197` — 所有者のみの走査と他プレイヤー走査の範囲。
- `src/engine.rs:6253`（コア）/ `src/engine.rs:1898`（After フェーズ dispatch）— 「その後に」の順序。
- `src/card_effect_meta.rs:435` / `src/registry.rs:679` / `src/policy.rs:1443` — メタ・登録・方針値の配線。
- テスト（`tests/` は保護対象のため変更しない）:
  - 既存 `c126_excavator_grants_wood_clay_and_optional_stone_after_day_laborer`
    （`src/cards/band_c.rs:4336`）— 契約 C126-day-laborer / C126-day-laborer-with-stone に対応:
    所有者の使用で木材+1・レンガ+1、任意交換の承認で食料-1・石+1、辞退で不変、save/load ハッシュ一致。
  - 本PR追加 `c126_printed_definition_matches_card_text` — 種別・コスト・点数・使用回数無制限・
    効果3件（Wood1/Clay1/任意交換 Food1→Stone1）・`post_play` の印刷本文契約。
  - 本PR追加 `c126_does_not_trigger_when_another_player_uses_day_laborer` — 他人の使用で発動しない
    （対象範囲の負例）。
- `data/bga-card-specs/C126.json` — `review.status: bga_checked`・`unresolved_fields: []`。
- `data/bga-card-tests/C126.json` — C126-normal / C126-day-laborer / C126-day-laborer-with-stone の3契約。
- `docs/card-implementation-diff.md` — C126 行 `effects_state: resolved`、
  情報提供指摘 `preliminary-says-unimplemented` のみ（ハード指摘なし）。
- `docs/rule-decisions.md:474` — 「C126 発掘者（Excavator）：日雇い労働者使用ごとに木1+レンガ1、
  任意で食料1→石1購入。」（本監査の結論と一致）。

### 観測事項（修正対象外）

- 仕様 JSON・台帳の `implementation_status` は `not_started` のままであるが、実装コードは
  PR #1698（2026-12-16 マージ）から存在する。これは発動条件・対象範囲・コストの食い違いではなく、
  本切り分けの修正対象としない（C088 監査 PR #2434 と同扱い）。状態同期は Atelier 側の処理に残す。
  Python ゲート（`check_bga_card_status_consistency.py` 等）はこの状態をエラーとしない。
- 実装コメントの典拠 URL（`src/cards/band_c.rs:1333` の `?p=2967`）が台帳・仕様の
  `?p=2963` と食い違う。カード本文・発動条件・対象範囲・コストには影響しないため修正対象外とし、
  ここで観測として記録する（URL の正否は当該サイトへの到達できない本環境では確定できない）。

## 重複・実行状況の確認

- 開いている PR 本文に `Part of #908` と C126 の両方を含むカード C126 の切り分けPRは **0 件**
  （`gh pr list --state open` 全 76 件の本文走査で確認。ヒットした #2403 は A003 の切り出しPRで、
  本文中の C126 は「触っていないカード」の列挙。#823 は D126 で別カード。#908 自身を除く）。
- GitHub Actions の実行中一覧に Hermes と識別できる実行は **0 件**（実行中は他セッションの
  `arena/*` ブランチの Rust CI / Browser UI E2E / Pipeline Gates のみ）。
  非公開の Hermes 実行盤はこのセッションから参照できず、`gh gist list` は
  `Resource not accessible by integration` で失敗したため、Hermes 側の非公開状態を直接検証できたとは主張しない。
  確認可能な範囲に限り、停止理由となる running 実行は発見していない。
- 着手ラベル `atelier:external` は PR #908 に REST API（`gh api -X POST .../issues/908/labels`）で付与済み。
  解除していない（同じPRの他の切り分けが残るため）。

## 変更・検証

- 変更: この監査記録と `src/cards/band_c.rs` の単体テスト2件のみ。
  `.github/workflows/`、`Cargo.toml`、`tests/` は変更せず、新しい artifact も追加していない。
- Python ゲート（ローカル）:
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `disagreements: 0`, `errors: []`
  - `python3 scripts/card_verification_blockers.py` → `problems: []`, `register_holds: true`
  - `python3 scripts/validate_card_catalog.py` → `errors: []`
  - `git diff --check` → PASS
- Rust は指示どおりローカルで導入・実行しない。本 PR の Rust 検証（rustfmt / clippy / cargo nextest /
  性能確認 / `CI required`）は GitHub Actions の `Rust CI` で確認し、PR 本文に結論と run URL を記録する。

## 訂正記録（2026-12-20）

- 独立レビューの指摘（P2）に対応。中間 attempt（`5c83e2ef9`）で
  `tests/a122_pan_baker.rs` の seed 探索範囲を `0..512` → `0..100_000` に広げ
  cargo test を green にしたが、本 PR は `tests/` を保護対象として変更しない方針に
  反するため、この hunk を revert した。`tests/a122_pan_baker.rs` は
  マージベース（`8a848c00`）と同一の状態に戻っており、本 PR の差分に `tests/` は含まれない。
- `tests/a122_pan_baker.rs` の seed 探索失敗（「a normal deal for seat 0 with an
  early major-improvement market」で panic）は main 由来の既存不具合であり、
  本 PR の差分（監査記録と `src/cards/band_c.rs` のテスト2件）とは無関係。
  修正は PR #2462（A122 を配札乱数から分離、2026-12-20 時点で OPEN）に委ねる。
  したがって本 PR の `cargo test` が同一箇所で失敗する場合は main 起因であり、
  本 PR の merge-ref でも同一条件で失敗する。

## 追記（2026-12-20: main 取り込みによる CI 失敗の解消）

- 上記の main 起因失敗は、main 側に `tests/a122_pan_baker.rs` の seed 探索範囲
  `0..100_000` の修正が取り込まれたことで解消された。本 PR ブランチに
  `origin/main`（`f3da88e6`、PR #2458 マージ後）を merge し、CI の merge-ref にも
  修正済みのテストが乗るようにした。競合は発生していない。
  本 PR 自身の差分に `tests/` は含まれていない（保護対象は変更していない）。
