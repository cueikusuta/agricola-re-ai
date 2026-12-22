# C088 見習い大工 — PR #811 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #811 `feat(cards): 改築コスト・トリガー4枚を実装`（head ブランチ `arena/13b29d6d-agricola-re-ai`）からの
カード **C088 見習い大工 (Carpenter's Apprentice)** の切り分け。

## 結論

- 現在の `main`（`eaacb0ee53c491ffec44b9a46923e8e07d804d59`）は C088 を印刷本文どおりに実装済みであり、
  発動条件・対象範囲・コストの食い違いは **0 件**。
- PR #811 の差分（ファイル単位 API 取得・全 229 ファイル）に C088 の実装差分は **0 件**。
  PR #811 本文も C088 を「OPEN PR #599 が各仕様JSONを変更中」として対象から明記しており、
  移植すべき C088 固有の差分は存在しない。
- 本 PR はコード・データを変更せず、この監査記録のみを追加する。
  （実装コード・仕様 JSON・台帳の修正は不要でした。）

## 印刷本文との照合

典拠は `data/bga-card-specs/C088.json`（構造化仕様、`review.status: bga_checked`・`unresolved_fields: []`）、
`data/bga-card-base-ledger.csv` の C088 行（`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外を利用する）。
カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・コストなし・0点 | `CardKind::Occupation`・`cost: []`・`points: 0`（`src/cards/band_c.rs:1382`、`verified_band_c_cards` プール経由で既定レジストリ登録） | 一致 |
| 効果① 木の部屋 | 木の部屋のコストが木材2安くなる（常時・所有者の部屋建設） | `room_build_cost_for_round` の `House::Wood` 分岐で C088 プレイ時 `saturating_sub(2)`（`src/engine/construction.rs:351`）。建方請求経路 `room_charge_for_round_preference` は同一関数を使用 | 一致 |
| 効果② 厩 | 3つ目と4つ目の厩のコストが木材1安くなる（既存厩2件以上が前提） | `build_stable` は C088 プレイ時かつ `occupied_stables() >= 2` で木材1（`src/engine/construction.rs:898`）。`stable_site_available` が厩総数を4件まで（`stables_budget_used() < 4`）に制限するため、5つ目以降は存在せず、本割引が適用されるのは3つ目・4つ目の2件に限定され、仕様の `segment_cap: 2` と整合 | 一致 |
| 効果③ 柵 | あなたの13番目から15番目までの柵のコストは無料（柵12本以上が前提） | `c088_free = (既存柵 + 新規エッジ) - max(12, 既存柵)`（`src/engine/fencing.rs:368`）。柵総数は `fence_layout_fits` で15本まで（`fence limit 15`）に制限されており、この式は「13〜15番目の柵のみ無料」と等価。仕様の `segment_cap: 3` と整合 | 一致 |
| 持続 | プレイ後は常時（`duration: permanent` / `frequency: always`） | `played_cards` に C088 があるかどうかを各建設経路で毎回判定し、撤回されない。未プレイ時は割引0 | 一致 |
| 収録状況 | 2〜4人・基本収録 | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。台帳 `eligible_2/3/4 = yes` | 一致 |

### 対象範囲の境界（食い違いではないことの確認）

- **改築（renovation）経路には適用しない**: 部屋の改築支払い `renovation_payment`（`src/engine/construction.rs:203`）は
  C088 の割引を参照していない。印刷本文の「木の部屋のコスト」は木の部屋の**建設**コストの読解であり、
  仕様 JSON の `scope: wood_room_construction` と整合するため、本文矛盾とはしない。
- **厩・柵の明示コスト経路**: `build_stable_with_wood` / `build_stable_with_clay` 等の明示コスト呼び出し
  （例: B016 解体ハンマーの0木材経路）はカード固有のコスト指定であり、C088 の対象外。これは本文の
  「3つ目と4つ目の厩」が通常の厩建設コストへの割引であるのと整合する。
- **柵の免費経路との合成**: C016（場隣接無料）・E016（外枠無料）等で先に無料となるエッジも `new_edges` に含まれるが、
  C088 の無料分は木材支払いの総額から `saturating_sub` されるため、合算後の支払木材が0未満になることはない。
  請求順序（場隣接無料 → C088 → 空間スコープ割引 → `free_fence_wood` → 置換支払い）は `docs/a088-hedge-keeper-split-audit.md`
  が固定した順序と同一。

## PR #811 差分の確認（ファイル単位）

- `gh api repos/cueikusuta/agricola-re-ai/pulls/811/files` を `per_page=100` でページングし全 229 ファイルを確認。
  C088 の実装を含む差分は 0 件（C088 は #811 の対象外として本文に明記）。
- マージベースの有無は compare API で確認: `main...arena/13b29d6d-agricola-re-ai` は `status: diverged`、
  ahead 217 / behind 656、マージベース `641711463bc924b8189759715b5350635a2cdfdc` が存在する。
  本切り分けは現行 `main` をベースとするため、#811 側の古い差分との競合は発生しない。

## `main` の C088 実装照合（ファイル単位）

- `src/cards/band_c.rs:1382` — `CardDefinition`（`PassiveRule::CarpentersApprentice`、`verified_band_c_cards` プール）。
- `src/engine/construction.rs:351` — 木の部屋 -2 木材（`room_build_cost_for_round`）。
- `src/engine/construction.rs:898` — 厩 木材1（`build_stable`、`occupied_stables() >= 2` 条件）。
- `src/engine/fencing.rs:368` — 13〜15番目の柵無料（`c088_free` 計算）。
- テスト（`tests/` は保護対象のため変更しない）:
  - `tests/t_d9a0173b_cost_discounts.rs:102` — `c088_carpenters_apprentice_discounts_rooms_stables_and_late_fences`。
    木の部屋 5-2=3 木材、既存2厩の後に3・4つ目厩を木材1ずつ、11本柵では割引なし→13本目から無料の境界を固定。
    仕様 JSON の `test_case_ids`（C088-wood-room-discount / stable-discount / fence-discount / combined-discounts）に対応する
    Rust シナリオが既に存在する。
- `data/bga-card-specs/C088.json` — `review.status: bga_checked`・`unresolved_fields: []`・`implementation_status: not_started`。
- `data/bga-card-base-ledger.csv` — C088 行。`bga_implemented_at` に「2026/01 実装」の記録がある。
- `docs/card-implementation-diff.json` / `.md` — C088 は `implemented: true`。情報提供指摘
  `preliminary-says-unimplemented` のみ（ハード指摘なし、`effects_state: resolved`）。

### 観測事項（修正対象外）

仕様 JSON・台帳の `implementation_status` は `not_started` のままである（実装コードは 2026/01 から存在）。
これは発動条件・対象範囲・コストの食い違いではなく、本切り分けの修正対象としない。状態同期・ラベル管理は
Atelier 側の処理に残す。Python ゲート（`check_bga_card_status_consistency.py` 等）はこの状態をエラーとしない。

## 重複・実行状況の確認

- 開いている PR 本文に `Part of #811` と C088 の両方を含むカード C088 の切り分けPRは **0 件**
  （`gh pr list` の `Part of #811` / `C088` 検索で確認。#811 自身を除く）。
- GitHub Actions の実行中一覧（`actions/runs?status=in_progress`、9件）に Hermes と識別できる実行は **0 件**。
  非公開の Hermes 実行盤はこのセッションから参照できず、`gh gist list` は `Resource not accessible by integration`
  で失敗したため、Hermes 側の非公開状態を直接検証できたとは主張しない。確認可能な範囲に限り、停止理由となる
  running 実行は発見していない。
- 着手ラベル `atelier:external` は PR #811 に REST API で付与済み。解除していない（同じPRの他の切り分けが残るため）。

## 変更・検証

- 変更: この監査記録のみ。`.github/workflows/`、`Cargo.toml`、`tests/` は変更せず、新しい artifact も追加していない。
- Python ゲート（ローカル）:
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `disagreements: 0`, `errors: []`
  - `python3 scripts/card_verification_blockers.py` → `problems: []`, `register_holds: true`
  - `python3 scripts/validate_card_catalog.py` → `errors: []`
  - `git diff --check` → PASS
- Rust は指示どおりローカルで導入・実行しない。本 PR は docs のみの変更のため、`.github/workflows/ci.yml` の
  dorny/paths-filter により rust 対象ジョブ（rustfmt / clippy / テスト系）はスキップされ、
  `Rust CI` / `CI required` の結論は作成する PR の GitHub Actions で確認し、PR 本文に記録する。
