# D122 粘土運搬人 (Clay Carrier) — PR #3141 切り分け監査

- **対象カード**: D122 粘土運搬人 (Clay Carrier) のみ。
- **元 PR**: [#3141](https://github.com/cueikusuta/agricola-re-ai/pull/3141)（AnytimeExchange 20枚の移植、HEAD `codex/631-animal-validation`）からの切り分け。
- **着手時点の main**: `70904b3209918957bdd50adcef08a801b98e50be`（compare API: merge base `ecd4b2020855a95159be9c7c001e9dbfb085db6e`、diverged ahead 9 / behind 54）。
- **前回の実装**: D122 は既に main に実装済み。PR #3275「feat(cards): D122 粘土運搬人を1枚1ファイルで実装 (Issue #3260)」（merge commit `52f20d08a52771c70b8462f7925626029a2c9566`、2026-12-24 マージ）が `src/cards/per_card/d122.rs` を追加。本監査はその状態を印刷本文と照合する。
- **結論**: 着手時点の main は D122 を印刷本文どおりに実装済みで、**発動条件・対象範囲・コストの食い違いは 0 件**。修正差分はなし。本ドキュメントはその照合結果の記録である。

## 印刷本文との照合

典拠: `data/bga-card-base-ledger.csv` の D122 行 `card_text`（AGENTS §6 の台帳原文転記フィールド例外）と `data/bga-card-specs/D122.json`。カード原文の全文は本書に転記せず、要約で照合する。本文要約: 「このカードを出したとき、すぐにレンガ2を得る。毎ラウンドに1回、いつでも食料2を支払ってレンガ2を購入できる。」物理カードと公式ルール原本は本環境で直接確認していない（仕様 JSON の参照先は BGA Wiki の第三者資料）。

| 項目 | 印刷本文・仕様 JSON | main の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation` / `points: 0`（`src/cards/per_card/d122.rs`） | 一致 |
| 配布コスト・前提 | なし | `cost: vec![]` / 前提なし | 一致 |
| 発動条件（出したとき） | すぐにレンガ2を得る | `CardEffect::OnPlayGain { good: Good::Clay, amount: 2 }` | 一致 |
| 発動条件（時期） | 「いつでも」／「毎ラウンドに1回」 | `AnytimeWindowKind::OwnTurnBeforeWork` + `OwnTurnAfterWork`、`AnytimeFrequency::OncePerRound`（オーナーの手番・作業前/後）。他者手番・収穫・保留中の割り込み可否は仕様 `unresolved_fields` の未確定論点として記録済み（下記） | 本文の最低限（毎ラウンド1回・いつでも＝自手番2窓）を満たす。上限側は unresolved 記録（食い違いではない） |
| 対象範囲 | 食料2を支払ってレンガ2を購入 | `AnytimeActionKind::Exchange { rates: [food 2 -> clay 2], allow_batch_quantity: false }`（オーナー自身の資源を原子限度支払・取得、`card_uses` で回数管理） | 一致 |
| コスト | 食料2 → レンガ2 | `AnytimeExchangeRate { cost: [(Food, 2)], gain: [(Clay, 2)] }` | 一致 |
| 頻度・持続 | 毎ラウンドに1回 | `AnytimeFrequency::OncePerRound`、`use_limit: None`、次ラウンド開始時に `card_uses` がクリアされる | 一致 |
| 収録状況 | 2〜4人・基本収録 | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`、既定レジストリに `verified_band_a_cards` 経由で接続 | 一致 |

## main での実装状況

- `src/cards/per_card/d122.rs` の D122 定義: 職業・配布コストなし・0点。`CardEffect::OnPlayGain { Clay, 2 }` と `CardEffect::Anytime(AnytimeSpec { allowed_windows: [OwnTurnBeforeWork, OwnTurnAfterWork], frequency: OncePerRound, commit_boundary: ReversibleUntilBarrier, triggers_downstream: false, action: Exchange { rates: [food 2 -> clay 2], allow_batch_quantity: false } })`。登場時獲得はラウンドの購入回数に含まれない（別 `effect_index`）。既存語彙のみ使用し、エンジン機構・新語彙は追加していない（`src/engine/anytime.rs` の共有 V10 交換経路に乗る）。
- 登録: `build.rs` が `src/cards/per_card/d122.rs` を自動収集し `all_per_card_definitions()` → `verified_band_a_cards()` → `build_default_registry()` へ1回だけ連結（他に D122 定義サイトなし）。
- テスト（`src/cards/per_card/d122.rs` の `mod tests`、8件）:
  - `d122_definition_matches_ledger_spec_and_contract`: 定義＝印刷仕様・spec JSON・契約（`data/bga-card-tests/D122.json` の `D122-on-play-gain-clay` / `D122-exchange-food-for-clay` / `D122-exchange-once-per-round`）。
  - `d122_is_auto_registered_in_default_registry_and_deal_pools`: 既定レジストリと 2/3/4 人プールへの接続を固定。
  - `d122_grants_two_clay_on_play`: プレイ直後にレンガ+2、無料・前提なしでプレイ可。
  - `d122_exchange_pays_two_food_for_two_clay`: 自手番で食料2を払いレンガ2を得る（`legal_anytime_actions` に含まれ、`card_uses` が 1 に増える）。
  - `d122_exchange_is_once_per_round_and_resets_next_round`: 同一ラウンドの2回目は不可、次ラウンド開始で再有効。
  - `d122_rejects_insufficient_food_batching_and_non_owner`: 食料不足・バッチング・非オーナーのいずれも失敗時に状態を巻き戻し（部分支払い・`card_uses` 増分なし）。
  仕様 JSON の `test_case_ids` 3件はこの範囲で充足。

## 着手前確認

PR #3141 に REST API で `atelier:external` を付与した（`gh api -X POST repos/cueikusuta/agricola-re-ai/issues/3141/labels -f "labels[]=atelier:external"`）。開いている PR の本文に `Part of #3141` と D122 の両方を含む切り分け PR はない（`gh pr list --search "\"Part of #3141\" D122"` は #3141 と D106 #3296 のみ、D122 の切り分け PR なし）。PR #3141 は `atelier:external` のほか `atelier:failed` も付与されているが、後者は Atelier の隔離ラベルであり、本タスクの着手（カードごとの並行切り分け）を止める理由にはならない。GitHub Actions に Hermes という名前のワークフロー・実行はなく、取得可能な範囲で停止理由となる running 実行は検出していない。終了した実行と `atelier:external` は停止理由にしない。ラベルは解除しない。

補記: 開いている D122 関連 PR に #3294・#3317（いずれも「D122 粘土運搬人の台帳・仕様JSONステータス同期（PR #3286 の残差移植）」）があるが、これらは #3141 ではなく #3286 を参照する状態同期 PR であり、本文に `Part of #3141` を含まないため、本タスクの重複着手（「`Part of #3141` と D122 を含む開いている切り分け PR」）には当たらない。本監査 PR は実装の照合記録のみで、それらの状態同期と競合しない（`tests/` 等の保護対象も変更しない）。

PR #3141 の差分は `gh api repos/cueikusuta/agricola-re-ai/pulls/3141/files` をページングしてファイル単位で取得した（全46件）。全体 diff（`gh pr diff` 等）は使っていない。

## PR #3141 の D122 関連差分を持ち込まない理由

PR #3141 の D122 関連差分（ファイル単位）は次の1件のみ:

1. `src/cards/per_card/d122.rs`（新規）: `card_definition()` の本体（`OnPlayGain { Clay, 2 }` + `Anytime` 交換 `food 2 -> clay 2`、`OncePerRound`）が main の `src/cards/per_card/d122.rs` と**逐語的に同一の挙動**。`gen repo` の PR #3141 版は1ファイルの関数定義のみ（テスト・詳細コメントなし）だが、main 版（PR #3275）は同じ `CardDefinition` に加え 8 件の回帰テストと出典コメントを同梱している。PR #3141 版を取り込むと main のテスト資産を削る退行になるため、移植しない。

`main` の D122 実体変更を伴わない移動・再生成物（`docs/card-implementation-diff.{json,md}` 等）も、本切り分けはファイル移動を行わないため再生成しない。

`data/bga-card-specs/D122.json` の `review.status: needs_resolution` / `implementation_status: not_started` は PR #3141 の差分に含まれない（D122 行自体が PR #3141 の diff に出ていない）。保護対象 `tests/` への D122 変更も PR #3141 の差分に含まれない。

## 曖昧なルールと解釈（記録）

- **「いつでも」のウィンドウ境界**: 他プレイヤーの手番・収穫・保留中の決定へ割り込めるかは仕様 JSON `review.unresolved_fields`（購入窓共通案と D122 個別例で給餌時の受付が一致しない）に論点・出典（`docs/vocab-design/anytime-free-actions.md`）・影響が記録済みで、`status: needs_resolution`。main 実装はオーナーの手番内（作業前・作業後）のみ開放し、`d122_exchange_pays_two_food_for_two_clay` / `d122_exchange_is_once_per_round_and_resets_next_round` で固定。これは印刷本文との食い違いではなく、AGENTS §3 の未確定論点の記録手順に従った暫定範囲である。公式一次資料による境界の解決は未了（追跡は既存の購入窓論点の範囲）。
- **登場時獲得と購入の独立性**: 印刷「出したときレンガ2」は `OnPlayGain`（別 `effect_index`）であり、ラウンド1回の購入回数（`card_uses`）には計上されない。仕様 `notes`（「購入は任意。登場時の獲得は購入回数に含めない。」）と整合。
- **バッチング不可**: 印刷は「食料2でレンガ2」の定額交換であり、`allow_batch_quantity: false`（単発1回）。`d122_rejects_insufficient_food_batching_and_non_owner` で `Quantity(2)` のバッチングを回数制限の迂回として拒否することを固定。

## 記録状態について（本文矛盾ではない）

台帳と仕様 JSON の D122 は着手時点で `implementation_status: not_started`（仕様 `review.status: needs_resolution`）のまま。実コードには production 定義と回帰テストがあるが、この昇格は `unresolved_fields` 解消を伴う仕様更新の領域で、本切り分け（照合・監査）では `review.unresolved_fields` / `bga_checked` を書き換えない（AGENTS §3）。`docs/card-implementation-diff.*` の D122 は `preliminary-says-unimplemented` / `effect-hook-differs-from-spec` の既存情報提供指摘として現状どおり。なお、#3294・#3317 がこの状態同期を別 PR で扱っているため、本監査 PR はそれに触れない。

## 検証と追跡

- `python3 scripts/card_spec_diff.py D122` — 台帳と仕様の表示差はレビュー状態（`inventory_only` vs `needs_resolution`）のみで、本文上の費用・条件の相違は 0 件（card_text と spec effects は実装どおり）。
- `python3 scripts/validate_bga_card_specs.py` → `errors: []`。
- `python3 scripts/check_bga_card_status_consistency.py` → `disagreements: 0`, `errors: []`。
- Rust の検証は GitHub Actions の `Rust CI` に委ねる（ローカル rustup/cargo 導入・実行は禁止）。本 PR は `docs/**` のみのため rustfmt / clippy / nextest 系は変更パス判定でスキップされ、`CI required` が成功する構成で走る。既存の `src/cards/per_card/d122.rs` のテストは main で既に success である。

## スコープ制約

- `.github/workflows/`・`Cargo.toml`・`tests/` は変更しない。
- 新しい artifact は追加しない。PR #3141 のマージ・クローズは行わない。`atelier:external` は解除しない（同 PR の他の切り分けが残るため）。
