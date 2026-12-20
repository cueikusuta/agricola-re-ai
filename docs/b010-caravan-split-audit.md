# B010 移動住宅 — PR #954 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #954 `arena/db50286f-agricola-re-ai`（HEAD `cb34a1034e5ba96c8724db10629ef049e46a3879`、タイトル「E146 転売人 (Reseller) を実装:進歩直後の印刷コスト獲得オファー」）からのカード **B010 移動住宅 (Caravan)** の切り分け。

## 結論

- 現在の `main`（`35246789de9c9a4b56a3f26ff62de91b542b7443`）は B010 を印刷本文および `data/bga-card-specs/B010.json` どおりに実装済みであり、発動条件・対象範囲・コストの食い違いは **0 件**。
- PR #954 の B010 関連差分のうち移植すべき実装差分は **0 件**。PR #954 本体は E146 転売人の実装 PR であり、B010 は主に E146 の食料コスト返還テストのフィクスチャとして参照されているのみ。
- 本 PR はコード・データ・保護対象（`.github/workflows/`・`Cargo.toml`・`tests/`）を変更せず、この監査記録のみを追加する。

## 着手前確認（重複・状態）

- PR #954 へのラベル付与: `gh api -X POST repos/cueikusuta/agricola-re-ai/issues/954/labels -f "labels[]=atelier:external"` を実行済み（既存ラベル `atelier:external` / `atelier:failed` / `atelier:rebuild` を維持。解除はしない）。
- 重複 PR の確認: 開いている PR の本文に `Part of #954`（または `#954`）と `B010` を同時に含む PR は **0 件**。
- Hermes 実行状態: PR #954 の最新メタデータコメント（`run_id`: `run_agricola-re-ai_pr954_20261216_143235_a7a1`）は `outcome: work_failed`（`run_timeout`）で終了済みであり、進行中（`running`）ではない。
- PR #954 と `main` の関係（compare API `main...arena/db50286f-agricola-re-ai`）: `status: diverged`、`ahead_by: 367`、`behind_by: 837`、`merge_base_commit: cc0220f944d2aa5a9c1e6a1f075a2234f1bba77b`。

## 印刷本文との照合

典拠は `data/bga-card-specs/B010.json`（構造化仕様。`review.status: "bga_checked"`・`unresolved_fields: []`・`implementation_status: "implemented"`）、`data/bga-card-base-ledger.csv` の B010 行（179行目、`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外）、および `docs/card-implementation-diff.{json,md}`。カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `src/cards/presets.rs:2986` の `CardDefinition`（`CardKind::MinorImprovement`・`points: 0`） | 一致 |
| プレイコスト・前提 | 木材3・食料3・前提なし | `cost: vec![(Good::Wood, 3), (Good::Food, 3)]`・前提なし（仕様 `play.cost` / `prerequisites: []` と一致） | 一致 |
| 効果・対象範囲 | 所有者の住居定員を1人分増やす（常時・任意選択なし・恒久） | `CardEffect::Passive { rule: PassiveRule::HousingSpace(1) }`（`use_limit: None`）。適用3経路（`src/cards/mod.rs:7203`・`src/card_events.rs:1337`・`src/card_events/legacy.rs:168`）がいずれも所有者の `player.extra_housing += n` のみを更新 | 一致 |
| プレイ後の配置 | 自分のプレイ済み領域 | `post_play: PostPlayDestination::PlayedArea`（仕様 `post_play.destination: "played_area"` と一致） | 一致 |
| 定員判定への反映 | 部屋数と合算して増員可否を判定 | `Player::housing_capacity()`（`src/model.rs:1729`）と `effective_housing_capacity()`（`src/persistent_effects.rs:318`）がいずれも `player.extra_housing` を加算。`Game::effective_housing_capacity()`（`src/engine.rs:1209`）、`Space::FamilyGrowthWithRoom`（`src/engine.rs:2304`）、`Space::ModestFamilyGrowth`（`src/engine.rs:2314`）、`grow()`（`src/engine.rs:7786`）が同定義を経由 | 一致 |
| 同一アクション増員時の順序 | 増員してから小進歩をプレイ（2016年公式ルール） | `src/engine.rs:6373`〜`6385` が小進歩の支払い・適用より先に `grow()` を実行するため、同一 `GrowWithMinor` でプレイする B010 自身の住居枠は使えない | 一致 |
| 部屋数・得点との分離 | カードは住居定員であり部屋タイルではない | `src/score.rs:89` の部屋得点は `p.rooms()` のみを参照し、`extra_housing` を加算しない。`Player::rooms()` も不変 | 一致 |
| 状態ハッシュ収録 | 恒常状態の再現性 | `PlayerHashMaterialV5`（`src/model.rs:2174`・`2194`）が `extra_housing` を収録。`#[serde(default)]` 付き（`src/model.rs:373`〜`374`） | 一致 |
| 収録状況・人数適格 | 2〜4人・BGA 実装あり | 仕様 `eligibility` 2/3/4 すべて `yes`・`bga.playable: yes`。`verified_extra_simple_cards()`（`src/cards/presets.rs:2982`）経由で `verified_basic_card_set`（`src/cards/mod.rs:9244`）および `src/registry.rs:2087` の双方に接続 | 一致 |

`docs/card-implementation-diff.json`（B010 エントリ）でも `findings: []`（`hard` / `informational` / `parser_gap` すべて空）であり、同 `.md`（640・648行目）の層化サンプルでも `clean`（差分なし）と分類されている。

## PR #954 の B010 関連差分を持ち込まない理由

`repos/cueikusuta/agricola-re-ai/pulls/954/files`（ページング取得）で `B010` に言及するファイルを確認した結果は次の4件のみであり、いずれも B010 定義自体の修正ではない。

1. `src/cards/presets.rs` — B010 定義行（`id: "B010"` / `HousingSpace(1)`）は変更されていない。`m6_extra_passive_tests` の `play(..., 1, 0)` を `play(..., 0, 0)` へ変える差分は、分岐元ベース（`cc0220f9`）側の古いテスト呼び出し差分に由来する。
2. `data/bga-card-tests/E146.json` — E146 転売人の食料コスト返還テストケースのフィクスチャとして B010（木3・食料3）を参照しているのみ。
3. `tests/card_scenarios/e146_reseller.rs` — 同上（E146 のテスト用。保護対象 `tests/` 配下であり、本切り分け範囲外）。
4. `PROGRESS.md` — 旧 PR 履歴一覧で `B010(PR #358/478)` に言及しているのみ。

## 既存テスト（`tests/` は保護対象のため変更しない）

- `src/cards/presets.rs:3450` (`b010_adds_housing_without_extra_tile`) — プレイ時に `extra_housing == 1` かつ `rooms() == 2`（追加タイルなし）。
- `src/engine/m6_extra_passive_engine_tests.rs:6` (`b010_enables_family_growth_without_physical_room`) — プレイ前は `grow` 不可、プレイ後は物理部屋2のまま家族3へ増員可能。
- `src/engine/grow_with_minor_regression_tests.rs:183` (`grow_with_minor_b010_order_card_played_same_action_no_room`) — 同一アクションで B010 をプレイしようとしても自分の枠は増員判定に使えず失敗。
- `src/engine/grow_with_minor_regression_tests.rs:206` (`grow_with_minor_b010_order_preplayed_allows_growth`) — 事前にプレイ済みの B010 は増員を許可。
- `tests/card_scenarios/band_b.rs:79` (`b010_extra_housing_vs_unplayed`) — 実 `Game::apply` で B010 有無による `FamilyGrowthWithRoom` の成否を比較。
- `tests/d026_e024_major_via_minor.rs:438` — 通常の小進歩フィクスチャとして B010 のプレイ経路を実行。
- `src/card_effect_meta.rs:1105` — `passive_phase(&PassiveRule::HousingSpace(1))` が `TriggerPhase::Before`・タグ `passive` であることを確認。

## 周辺で気づいた記録事項（B010 本文矛盾ではない・本 PR 範囲外）

1. **`src/action_timing_ops.rs:571`（`GrantedTimingAction::FamilyGrowthIfRoom`）**: `player.rooms() + usize::from(player.extra_housing)` と手計算している。B010 の `extra_housing` は含まれるため B010 自体は正しく効くが、A085 の `homekeeper_extra_capacity()` やラッチ・条件付き・一時住居ボーナスを含めるには `effective_housing_capacity` への統一余地がある（他カード・基盤側の整理課題）。
2. **他カードの `.rooms()` 直接参照**: `src/model.rs:5995`（D092 等）・`6279`、`src/card_events/worker.rs:432`・`644`、`src/card_events/conditions.rs:778`（A021）などは `effective_housing_capacity` ではなく `player.rooms()` を直接比較している。対象カード側の印刷文言（「空き部屋」か「住居定員」か）に依存する論点（`docs/vocab-design/housing-and-renovation-exceptions.md` §6.4 とも関連）のため、B010 単体の切り分けでは変更しない。
3. **仕様テスト契約ファイルと旧監査ノート**: `data/bga-card-tests/B010.json` は現 `main` に存在しない（仕様 JSON の `review.test_case_ids` は `["B010-housing"]` のまま）。また `docs/impl-source-check.md:464` に古い参照 URL（`?p=3207`）への言及が残るが、現在の `data/bga-card-specs/B010.json` の参照 URL は `?p=3247` へ修正済み。
4. **既存テスト監査での指摘**: `docs/audit/deepai-test-audit-deck-b.md:128` が「すでに部屋が足りている場合」の境界確認や契約ケース数の薄さを、`docs/vocab-design/housing-and-renovation-exceptions.md:265` が部屋得点非干渉の回帰テスト追加を提案している。いずれも挙動の食い違いではなくテスト充実度のメモであり、本 PR では保護対象 `tests/` や仕様データを変更しない。

## 典拠（一次資料をリポジトリへ複製しない）

- `data/bga-card-specs/B010.json`（`bga_checked`・`unresolved_fields: []`・参照 URL `?p=3247` / `cardlist_en/`）
- `data/bga-card-base-ledger.csv` の B010 行（179行目、`card_text`）
- BGA カードページ「移動住宅」（<https://agricola.cloudfree.jp/?p=3247>、仕様 JSON の参照元）
- 2016年改訂版 Lookout 公式ルール（増員条件と「家族増加→小進歩」の順序、および部屋得点）
- `docs/vocab-design/housing-and-renovation-exceptions.md`（§5.1 / §5.6 / §7.2）
- `docs/impl-spec-audit.md:196`、`docs/impl-source-check.md:141`、`docs/card-implementation-diff.{json,md}`

## 検証結果まとめ

ローカルでの `rustup` / `cargo` 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねる。Python 系ゲートは変更なしのまま実行し、すべて成功:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`、`implementation_status_disagreements: 0`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`、`disagreements: 0`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`、`structure_validation.ok: true`
- `python3 -m unittest tests.test_bga_card_review_semantics tests.test_bga_card_spec_cost_gate tests.test_bga_card_spec_bidirectional_tests` — `Ran 15 tests ... OK`

本 PR は `docs/**` のみのため `Rust CI` の rustfmt / clippy / nextest 系ジョブは変更パス判定でスキップされ、`CI required` が成功する構成で走る。実測のチェック名・結論・run URL は PR 本文に記録する。
