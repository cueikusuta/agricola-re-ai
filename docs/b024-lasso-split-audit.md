# B024 投げ縄 — PR #2153 切り分け監査

日付: 2026-12-20
対象: PR #2153 `arena/1ed976ca-agricola-re-ai`（HEAD `d9b71fba74d981689c7f4b2b81f259b6f7672832`）からのカード **B024 投げ縄 (Lasso)** のみ。

compare API `main...arena/1ed976ca-agricola-re-ai`: `status: diverged`、`ahead_by: 37`、`behind_by: 121`、`merge_base_commit: 51a08d541cc194b7f3478a525e84d53a740a7932`。ファイル一覧は `pulls/2153/files` をページング取得（35件）。全体 diff（`gh pr diff`）は使っていない。

## 結論

- 着手時点の current `main`（`e7dc002beb1bdad25eee64d4190c3218caecf4dc`）に B024 の **仕様 JSON と契約テスト JSON はある**が、`CardDefinition` はなく、`default_registry()` / `verified_band_b_cards()` にも載っていない。`implementation_status` は `not_started`。
- 仕様 JSON の発動条件・対象範囲・コスト・`post_play` は印刷本文（台帳 `card_text` の要約）と一致しており、**定義の食い違い修正は 0 件**。
- PR #2153 の B024 Rust 実装は印刷本文と食い違う（プレイ時強制の連続配置、左隣へ渡す、残家族不足でプレイ自体を拒否）。既存 `CardEffect` だけでは本文どおりの任意能力を表現できず、V05 連続配置のエンジン接続は 1カードPR に収まらない。
- 本 PR はコード・データ・保護対象（`.github/workflows/`・`Cargo.toml`・`tests/`）を変更せず、監査記録のみを追加する。必要な仕組みは Issue [#2628](https://github.com/cueikusuta/agricola-re-ai/issues/2628) に分離した（関連 #714）。

## 着手前確認（重複・状態）

- PR #2153 へのラベル付与: `gh api -X POST repos/cueikusuta/agricola-re-ai/issues/2153/labels -f "labels[]=atelier:external"` を実行済み。完了時も解除しない。
- 重複 PR: 本文に `Part of #2153` と B024 を含む開いている PR は #2153 本体以外に **0 件**。
- Hermes: GitHub Actions に Hermes と判別できる実行中（`running`）ワークフローは無い。終了済み実行は停止理由にしない。

## 印刷本文との照合

典拠は `data/bga-card-specs/B024.json`（構造化仕様。`review.status: "needs_resolution"`、`implementation_status: "not_started"`）、`data/bga-card-base-ledger.csv` の B024 行（`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外）、`data/bga-card-tests/B024.json`（契約3件）。カード原文の全文は本書に転記せず、要点の要約のみ記す。物理カード現物と公式 Appendix PDF 本体は、この環境の通信制限のため直接未確認（仕様 JSON が参照 URL と確認日を記録）。

| 項目 | 印刷本文・仕様の要点 | `main` | PR #2153 の Rust 定義 | 判定 |
| --- | --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | 仕様 `MinorImprovement` / `printed_points: 0`。Rust 定義なし | `CardKind::MinorImprovement` / `points: 0` | 仕様は一致。実装なし |
| コスト・前提 | 葦1・前提なし | 仕様 `reed: 1` / `prerequisites: []`。Rust 定義なし | `cost: vec![(Good::Reed, 1)]` | 仕様は一致。実装なし |
| 発動条件 | 所有者自身の労働フェイズ手番。常時・任意。プレイした手番では起動しない | 仕様 `trigger: your_turn_in_work_phase`、`optional: true`、`frequency: every_turn` | `CardEffect::ConsecutivePlacement` をプレイ直後に強制起動。残家族が `count` 未満ならプレイ拒否 | **#2153 は本文不一致** |
| 対象・制約 | 続けて2人。少なくとも1人は羊・猪・牛市場。次手番スキップなし | 仕様 `count: 2`、`timing: two_person_turns_in_a_row`、`constraint: at_least_one_livestock_market`、`next_turn_skipped: false` | 連続2配置と家畜市場制約はあるが、プレイ手番を含めて実質3連続になる経路・テストがある | **#2153 は本文不一致** |
| 能力の前提 | 未配置家族2人以上、かつ家畜市場が利用可能。満たさなければ能力を選ばない（プレイは可） | 仕様 `requires_remaining_workers: 2`、`requires_livestock_market_available: true` | プレイ後に残る家族が2人未満ならカードプレイ自体を拒否（テストも 2 人家族のプレイを失敗と期待） | **#2153 は本文不一致** |
| プレイ後 | 場に残る。移動カード（001–009）ではない | 仕様 `post_play.destination: played_area` | `PostPlayDestination::LeftNeighborHand`。テストは左隣の手札へ移動することを固定 | **#2153 は本文不一致** |

仕様 JSON の `unresolved_fields`（連続配置がエンジン未実装、家畜市場制約が共有配置パッシブでバイパスされうる）は維持する。未解決のまま `bga_checked` にしない。

## `main` の現状（ファイル単位）

- `data/bga-card-specs/B024.json` / `data/bga-card-tests/B024.json` — 契約のみ。Rust 実行正本ではない。
- `src/cards/band_b.rs` — B024 の `CardDefinition` なし。
- `src/v05_v10_turn_flow_guard.rs` — 連続配置窓のユニットテストが「プレイは窓を開かない / 能力は2配置まで / 3件目は拒否」を固定。`Game::apply` 未接続。
- `src/turn_flow_windows.rs` — `LassoOpportunity` は任意・辞退可とするが、残ワーカー1人・占有バイパス禁止・ラウンド1回に簡略化しており、本文の「2人連続・うち1人は家畜市場・労働フェイズ手番」を満たさない。未接続。
- `src/turn_flow_ops.rs` — `MultiPlacementMode::Consecutive`。`required_space_filter` は全対象のホワイトリストであり、「少なくとも1つが市場」ではない。未接続。
- `src/worker_placement_ops.rs` — `TurnOrderException::ConsecutiveInTurn` のスケジューラ例示に B024 とある。未接続。
- `docs/card-implementation-diff.json` — B024 エントリなし（未登録）。

## PR #2153 の B024 関連差分を持ち込まない理由

ファイル単位（`pulls/2153/files`）で B024 に触れる差分:

1. `src/cards/v05_v10_turn_flow.rs`（追加）— B024 を `ConsecutivePlacement` + `LeftNeighborHand` で定義。本文と不一致。
2. `data/bga-card-specs/B024.json` — `implementation_status` を `not_started` → `tested` に変更するのみ。本文の未解決記録はそのまま。未配線のまま `tested` にしない。
3. `tests/v05_v10_turn_flow_foundation.rs` — プレイ後に左隣へ渡り、MeetingPlace → Forest → SheepMarket の連続配置、2人家族のプレイ拒否を固定。保護対象 `tests/` であり、本文とも不一致。
4. `src/turn_flow.rs` 新設、`src/cards/mod.rs` への `CardEffect::ConsecutivePlacement` 追加、`src/engine.rs` の `apply_on_play_turn_flow_effects` など — V05/V10 共通基盤で A071 / C018 / C057 / C069 / C094 / C108 / C140 / E115 と共有。B024 1枚の切り分けに収められない。新しい `CardEffect` バリアントはレーンB範囲外。
5. その他（ledger 8行、A071 仕様、巨大な `docs/card-implementation-diff.*`、`scripts/build_bga_card_specs.py` 等）は他カード・台帳全体の同期であり対象外。

近似実装（空効果、無条件化、プレイ時強制を常時任意の代用にする）はしない。

## 既存テスト（`tests/` は保護対象のため変更しない）

- `src/v05_v10_turn_flow_guard.rs` の `b024_card_play_starts_no_window_ability_grants_two_consecutive_not_three` — 補助モジュール上で「プレイは能力を開始しない / 2人まで」を固定。エンジン経路ではない。
- `data/bga-card-tests/B024.json` — `B024-valid-placement` / `B024-invalid-placement` / `B024-play-does-not-start-ability`。契約ケースであり実行結果ではない。

## 必要な仕組み

Issue [#2628](https://github.com/cueikusuta/agricola-re-ai/issues/2628) に分離した。要約:

1. 所有者の労働フェイズ手番で宣言する任意の連続2配置（プレイ時強制ではない）。
2. それを `Game::apply` に接続する（既存補助モジュールの配線、または同等の手番フロー）。
3. 家畜市場制約を共有配置パッシブより優先して強制する。
4. `post_play` は `played_area` のまま。

横断基盤は B024 以外のカードにも影響するため、本切り分けでは実装しない。

## 典拠（一次資料をリポジトリへ複製しない）

- `data/bga-card-specs/B024.json`（参照: BGA wiki `?p=3233`、AgricolaDB、Lookout 15周年 Appendix）
- `data/bga-card-base-ledger.csv` の B024 行（`card_text`）
- Issue #714（PR #681 レビュー由来の B024 P0）
- PR #1118（`post_play` / 常時効果の仕様修正。マージ済み）

## 検証

ローカルでの `rustup` / `cargo` 導入・実行は禁止。Rust 系ゲートは GitHub Actions に委ねる。本 PR は docs のみ。
