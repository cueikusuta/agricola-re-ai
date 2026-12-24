# C094 厩掃除人 — Issue #3344 発動条件確認監査

- **対象カード**: C094 厩掃除人 (Stable Cleaner) のみ。
- **着手時点の main**: `1811a6679e822b5a19c885fedf0ef82739c6285e`。
- **背景**: C094 は main に実装済みだが台帳では未 tested のため、PR #3141（AnytimeExchange 移植）の切り分け母集団削減の verify として個別 Issue 化された。PR #3141 からの切り分け自体は `docs/c094-pr3141-split-audit.md`（PR #3164）で実施済みであり、本書は Issue #3344 に対する再照合の記録である。

## 結論

main の C094 定義は印刷本文（要約: いつでも、人物を置かずに厩建設アクションを行い、その場合の各厩のコストは木材1と食料1）と一致し、**発動条件・対象範囲・コストの食い違いは 0 件**。定義・実行経路の修正は不要だった。

本 PR で追加したのは、仕様の対象範囲のうち従来テストで固定されていなかった「牧草地マスへの建設」分岐を pin する回帰テスト 1 件（`c094_builds_on_pasture_site_without_person`）と本監査記録のみである。台帳 CSV・仕様 JSON は触らない（台帳ステータスの更新は機械同期の担当であり、Issue の指示どおり）。

## 印刷本文との照合

典拠: `data/bga-card-base-ledger.csv` の C094 行 `card_text`（AGENTS §6 の台帳原文転記フィールド例外）と `data/bga-card-specs/C094.json`。カード原文の全文は本書に転記せず要約で照合する。物理カードと 2016 年改訂版公式ルール原本は本環境では直接確認していない。副次照合として AgricolaDB の C094 頁・攻略 wiki・BoardGameGeek の該当スレッドでも同じ効果文（要約）が確認できたが、いずれも一次出典ではなく、タイミング境界の確定根拠には使わない。

| 項目 | 印刷本文・仕様 JSON | main の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation` / `points: 0`（`src/cards/band_c.rs`） | 一致 |
| 配布コスト・前提 | なし | `cost: vec![]` / 前提なし | 一致 |
| 発動条件（人物） | 人物を置かずに | `BuildStablesWithoutPerson`（置人なしの `FreeAction::CardAnytime`） | 一致 |
| 発動時期 | 「いつでも」 | `OwnTurnBeforeWork` + `OwnTurnAfterWork`（オーナーの手番内、作業前/後。保留中の決定がある間は閉じる） | 暫定範囲として一致（下記曖昧点） |
| 対象範囲 | 「厩の建設」アクションと同じ | `stable_site_available` = 空きマスまたは牧草地・既存厩なし・農場厩上限4・将来サイトロックなし。仕様 `placement_scope: "empty_or_pasture_cell"` | 一致（牧草地分岐を本 PR でテスト追加） |
| コスト | 各厩 木材1と食料1 | `cost_per_stable: [(Wood, 1), (Food, 1)]`。`src/engine/anytime.rs` が軒数倍算後に不足検証してから一括支払い | 一致 |
| 1回あたり上限 | 本文に明記なし（仕様: 最大4厩） | `max_stables_per_use: 4`、農場4厩上限もバッチ全体で検証 | 本文に矛盾なし |
| 頻度 | 本文に回数制限の明記なし | `Unlimited` / `use_limit: None`、常時有効 | 本文に矛盾なし |

実行経路（`src/engine/anytime.rs` の `BuildStablesWithoutPerson` アーム）は、ペイロード検査、全サイトの合法性・重複なし・農場上限・コスト不足を**変更前に全件検証**してから支払い・建設するため、直接呼び出しでも原子的に拒否する。建設後のサイト処理（A040 の粘土交換、同一ターン積算、D166/A167/B027 等への算入）は既存の回帰テストで固定済み。

## PR #3141 の C094 差分を持ち込まない理由

PR #3141 の C094 関連差分は `src/cards/band_c.rs` からの定義削除と `src/cards/per_card/c094.rs`（新規）への移動のみで、移行後の定義は main の `band_c.rs` 定義と逐語的に同一（windows・frequency・cost・max すべて同値）である。1枚1ファイルへの移動は本 Issue の完了条件（発動条件・対象範囲・コストの確認）ではなく、移動を伴う差分は持ち込まない。`docs/card-implementation-diff.*` もファイル移動に伴う再生成物であり生成しない。

## 曖昧なルールと解釈（記録）

- **「いつでも」の窓境界**: 他プレイヤーの手番・収穫フェイズ・保留中の決定への割り込み可否は、仕様 JSON `review.unresolved_fields`（timing）に論点・出典（PR #681 review P1-3、Issue #714）・影響が記録済みで `status: needs_resolution` のままである。AGENTS §3 に従い推測で確定せず、main の暫定範囲（オーナー手番内のみ）をそのまま固定する。これは印刷本文との食い違いではなく未確定論点の記録であり、本 PR では仕様 JSON を書き換えない。窓の拡張は共通機構の変更を伴うため本 Issue の範囲外（触ってはいけない範囲: 共通機構の大規模変更）。
- **対象範囲の牧草地分岐**: 従来の C094 テストは空きマスの建設のみを固定していた。本 PR で牧草地マスへの建設（柵・牧草地の整合を保ったまま厩を置き、コストを払い、人物を置かない）を追加し、仕様 `placement_scope` の両分岐を固定した。
- **記録状態**: 台帳・仕様 JSON の C094 は `implementation_status: not_started` のままである。実コードには production 定義と回帰テストがあるが、ステータス昇格は機械同期の担当領域であり本 PR では触らない（Issue の完了条件どおり）。

## テスト

`src/cards/band_c_tests.rs` の `c094_*` は従来16件（定義一致、1軒/2軒の費用、資源不足・違法地点・上限超過の原子拒否、他者手番・保留中決定での閉窓、作業後の開窓、A040・建設効果の単回結算、D166/A167/B027 との同一ターン連携、save/load・replay）に、本 PR の牧草地建設テスト1件を加えた17件。仕様 JSON の `test_case_ids`（`C094-anytime-build-one-stable` / `C094-two-stables-cost` / `C094-no-person-placed` / `C094-insufficient-resources`）はこの範囲で充足する。

## 検証と追跡

- `python3 scripts/card_spec_diff.py C094` — 台帳と仕様の表示差はレビュー状態（`inventory_only` vs `needs_resolution`）のみで、本文上の費用・条件の相違は 0 件。
- `python3 scripts/validate_bga_card_specs.py` — `errors: []`。
- `python3 scripts/check_bga_card_status_consistency.py` — `disagreements: 0`、`errors: []`。
- Rust の検証は GitHub Actions の `Rust CI` に委ねる（ローカル cargo 実行禁止）。最新 HEAD の Checks で rustfmt・clippy・cargo nextest・性能確認・`CI required` を確認する。
- 未確定のタイミング境界は仕様 JSON の `unresolved_fields` に存続する（追跡は既存の anytime 窓関連 Issue 群）。本 PR で新規 Issue は作らない。

## スコープ制約

- `.github/workflows/`・`Cargo.toml`・`tests/` は変更しない。新規 artifact は追加しない。
- 台帳 CSV は変更しない（機械同期の担当）。
- PR #3141 はマージ・クローズしない。
