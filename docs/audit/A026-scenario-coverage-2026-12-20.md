# A026 寝室 (Sleeping Corner) シナリオカバレッジ監査と食い違い修正

日付: 2026-12-20 / 対象ブランチ: `arena/dfad14e8-agricola-re-ai`（`main` = `0eebf7de` ベース）

## 1. 対象と重複確認

- 対象カード: **A026 寝室 (Sleeping Corner)**（小進歩、コスト 木1、前提 小麦畑2、印刷1点）。
- タイトルに A026 と「シナリオ」/「テスト追加」を含む開いている PR は 0 件（2026-12-20 時点）。
- カード台帳（`docs/card-catalog-ae-preliminary.csv` = `review_status: 自動一次分類・効果原文は未収録`、`docs/card-catalog-ae-audit.csv` = `unverified`、`data/bga-card-base-ledger.csv` = `review_status: inventory_only`）に A026 の「テスト済み」記録は無い。

## 2. 印刷本文と定義の照合（食い違いの特定）

- 印刷本文（`data/bga-card-base-ledger.csv` A026 行 `card_text`、AGENTS.md §6 の台帳転記例外）:
  > 「子供がほしい」のアクションスペースは**すべて**、ほかのプレイヤー1人の家族コマが置いてあっても使うことができる。
- 構造化定義 `data/bga-card-specs/A026.json`: `ignore_occupation {space: "wish_for_children", occupied_by_others: true}`。
- **食い違い**: 修正前の `main` 実装は「子供がほしい」系のうち `FamilyGrowthWithRoom`（基本の子供がほしい）のみを対象とし、`FamilyGrowthNoRoom`（**急ぎの子供がほしい / Urgent Wish for Children**、ラウンド12–13のラウンドカード）を対象外としていた。本文の「すべて」は2つの子供がほしい・スペースをすべて指す。
  - 根拠1: 台帳 card_text の「すべて」。
  - 根拠2: 統合済み監査 PR #774（2026-12-06 マージ）が同じ結論を BGA Bug #69857 を典拠に記録し、`FamilyGrowthNoRoom` 追加・仕様備考更新・テスト `a026_sleeping_corner_covers_family_growth_no_room` 追加まで実施していた（現在の main の履歴系統にこの変更が残っていないことを確認）。
  - 根拠3: 同一の本文語句「子供がほしい」を持つ E130 やり手は、正規スペース ID を `["basic_wish_for_children", "urgent_wish_for_children"]`（基本＋急ぎ）に確定済み（`docs/rule-decisions.md` E130 節）。
  - 根拠4: C129 二人目の配偶者の仕様が Urgent Wish for Children = ラウンド12–13 = `Space::FamilyGrowthNoRoom` と同定している（`data/bga-card-specs/C129.json`）。
- **対象外として維持**: `ModestFamilyGrowth`（追加アクションスペース、初期OFF）は「wish_for_children」語彙に名を含まないエンジン拡張スペースであり、仕様備考どおり除外を維持（既存テスト `a026_sleeping_corner_engine_wish_for_children_only` で担保）。
- **本PRの扱い**: タスク規約に従い、テスト追加ではなく**食い違いの修正**として実装（`src/engine.rs` の `legal_spaces` / `passive_shared_space_allowed` の2ゲートを2スペース対スペース対応に拡張）し、仕様 JSON とビルダーの `review.notes` を同じ内容に更新した。

## 3. カテゴリ別カバレッジ（既存 + 本PR追加）

| 必要シナリオ | 状態 | 担当テスト |
|---|---|---|
| 発動条件を満たす場合 | 既存 + 追加 | 既存: `tests/card_scenarios/band_a.rs::a026_prereq_and_occupied_wish_for_children`（基本の子供がほしい・他者占有でも使用可）、`src/engine/grow_with_minor_regression_tests.rs::a026_sleeping_corner_engine_wish_for_children_only`（エンジン経路）。追加: `a026_scenario_opens_after_play_for_earlier_occupation`（基本）、`a026_scenario_urgent_wish_covered_and_scope_boundaries`（**急ぎ = FamilyGrowthNoRoom**、部屋なし増員込み） |
| 発動条件を満たさない場合 | 既存 + 追加 | 既存: 前提違反（小麦畑1枚）`band_a` / `src/cards/presets.rs::a026_sleeping_corner_requires_two_grain_fields`、自己占有の拒否 `a026_sleeping_corner_self_share_rejected`。追加: 前提違反（小麦畑1枚・木はある）とコスト0でプレイ失敗 `a026_scenario_cost_payment_and_prerequisite_gate`、急ぎスペースでの自己占有拒否 `a026_scenario_urgent_wish_covered_and_scope_boundaries` |
| 対象範囲の境界 | 既存 + 追加 | 既存: Farmland 占有でも使用不可 `a026_sleeping_corner_engine_occupied_farmland_stays_closed`、DayLaborer 不可・ModestFamilyGrowth 除外（`band_a` / `a026_sleeping_corner_engine_wish_for_children_only`）。追加: 急ぎスペースの2人占有で再クローズ（境界）、占有済み Farmland がカード保持者でも閉じたまま（`a026_scenario_urgent_wish_covered_and_scope_boundaries`） |
| コストの支払い | **追加** | `a026_scenario_cost_payment_and_prerequisite_gate`: 木0でプレイ失敗（手札・盤面不変）、木1で成功し木が1→0、カードが手札→プレイ済み領域へ |
| タイミングの前後 | **追加** | `a026_scenario_opens_after_play_for_earlier_occupation`: カードプレイ前に相手が占有 → 入場拒否、同一ゲーム内でプレイ後は同じ占有に入場可（効果が live state を読むため占有がプレイ前でも発動） |

補足: `data/bga-card-tests/A026.json` は Rust シナリオ移行（`rust_scenario_migrated_cards()` が `tests/card_scenarios/band_*.rs` の `fn a026_` を検出）により廃止済みで、仕様 JSON の `review.test_case_ids`（`A026-normal` / `A026-not-triggered`）は上表の Rust テストで実体化されている。本変更は `tests/` を含めない。

## 4. 触れていない保護対象

`.github/workflows/`、`Cargo.toml/`、`tests/` は変更していない。新しい Actions artifact も追加していない。ローカル cargo/rustup は実行していない（Rust 検証は GitHub Actions `Rust CI` / `CI required`）。
