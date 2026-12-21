# B097 学者 — PR #919 切り分け監査（main の定義は本文どおり、発火は dormant）

監査日: 2026-12-21 (UTC)

対象: PR #919（`arena/723d02ca-agricola-re-ai`、HEAD `5c75a5ec`）からのカード **B097 学者 (Scholar)** の切り分け。
本 PR は PR #2684（`arena/059f5491-agricola-re-ai`、docs-only の切り分け監査）を置換するもので、
監査対象 `main` を `4571cf55c6b7c09de4f1d609b39bd39accb4e1d5` に更新して再検証した結果を記録する。

## 結論

- 現在の `main`（`4571cf55`）にある B097 のカード定義は印刷本文どおりであり、
  **発動条件・対象範囲・コストの食い違いは 0 件**。修正差分は不要です。
- ただし B097 の効果ハンドラは **dormant（定義はあるが発火しない）** です。`effect_condition_holds` が
  `StartRoundPlayCardIfStoneHouse` に無条件で `false` を返し、handler も解決済み no-op のため、
  石の家に住んでいてもラウンド開始時に発火しません。これは定義の誤りではなく、ラウンド開始時の
  「手札カード選択チャネル」がエンジンに無いという既知の制限です（後述「残っている既知の制限」）。
- PR #919 の B097 関連差分は台帳 `implementation_status` の `in_progress` 化のみで、移植すべき実装差分は **0 件**です。
- 本 PR はコード・データ・仕様 JSON・テストを変更せず、この監査記録のみを追加します。

## 印刷本文との照合

典拠は `data/bga-card-specs/B097.json`（構造化仕様。`review.status: "bga_checked"`・
`unresolved_fields: []`・`implementation_status: "in_progress"`）、
`data/bga-card-base-ledger.csv` の B097 行（266行目。`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外）、
`data/bga-card-tests/B097.json`（契約ケース2件）。
カード原文の全文は本書に転記せず、要点の要約のみ記します。

印刷本文の要点: 「石の家に住み次第、毎ラウンドのはじめに、食料1で職業カード1枚を出すか、
コストを払って小さい進歩カード1枚を出せる。」（任意・各ラウンド）

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `src/cards/presets.rs:3239-3252` の `verified_round_start_cards()` 内 B097 定義（`kind: occupation`・`points: 0`） | 一致 |
| プレイコスト・前提 | なし | `cost: vec![]`・前提なし（仕様 `play.cost: []`・`prerequisites: []` と一致） | 一致 |
| 発動条件 | 石の家に住み次第、毎ラウンドのはじめ | `CardEffect::StartRoundPlayCardIfStoneHouse`（`src/cards/mod.rs:609-615`）。型名どおりラウンド開始＋石の家を表すが、条件評価は後述のとおり dormant で `false` | 一致（定義） |
| 対象範囲 | 手札の職業カード1枚、または手札の小さい進歩カード1枚 | 同 variant の doc コメント「pay 1 food to play an occupation from hand, or pay the normal cost to play a minor improvement from hand」。仕様 `grant_action`（`play_occupation_or_minor_improvement`）と一致 | 一致（定義） |
| コスト | 職業は食料1、小進歩は通常コスト | `occupation_food_cost: 1`。小進歩側は「通常コスト」（variant に固定費を持たない）で仕様 `notes` と一致 | 一致（定義） |
| 任意性 | 「出せる」（任意） | 仕様 `optional: true`。handler は辞退可能な no-op として設計（未発火） | 一致（定義） |
| 頻度・持続 | 毎ラウンド・石の家に住む間 | `use_limit: None`。仕様 `frequency: "per_round"`・`duration: "while_in_stone_house"` | 一致（定義） |
| 収録状況 | 2〜4人・BGA 実装あり | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`、台帳 `eligible_2/3/4 = yes`。`verified_round_start_cards` プール経由で既定レジストリに接続（`src/registry.rs:620-621`） | 一致 |

## `main` の B097 実装照合（ファイル単位）

`origin/main`（`4571cf55`）で次を確認しました。

- `src/cards/presets.rs:3184` `verified_round_start_cards()` — B097 定義本体（`:3239-3252`、種別・コスト・効果1件）。
  Chapter 1 ラウンド開始カード7枚（A090/A151/A152/B097/B106/B135/C064）のプールに含まれる。
- `src/cards/mod.rs:613` — `CardEffect::StartRoundPlayCardIfStoneHouse { occupation_food_cost: u32 }`
  （`:609-615` の doc コメント付き。serde 名は variant 名のまま）。
- `src/card_events/conditions.rs:496` / `:1149` — `effect_condition_holds`（`:227`）から
  `round_phase_condition_holds`（`:1109`）へ委譲。`:1149` で `StartRoundPlayCardIfStoneHouse { .. } => false`
  （dormant の条件側）。
- `src/card_events/round.rs:617-633` — `handle_start_round_play_card_if_stone_house`（関数宣言は `:621`）。
  「手札カード選択チャネルが無いため dormant」と明記した解決済み no-op（`Ok(EffectResult::Resolved)`）。
- `src/card_events/resolve.rs:239` / `:1592` — `resolve_effect` のラウンド開始走査アーム（`:239`）と、
  `resolve_start_round`（`:1492`）の dispatch アーム（`:1592`）。
- `src/registry.rs:125-155` / `:620-621` — 既定レジストリのプール接続。`:150` の
  `has_unwired_gameplay_effect` が同 variant を真とし、`:451` の `CardPool::new` が除外するため
  `card_set_for_game` の配布プールには入らない（レジストリには残る）。
- `src/registry/builder.rs:464` / `:1155` — `EventKind::RoundStart` 索引と amount 上限検証（1）のアーム。
- `src/cards/card_set.rs:471` — `CardSet::validate` の amount 上限（1）のアーム。
- `src/card_effect_meta.rs:1020` — `TriggerPhase::After` / `"start_round_play_card_if_stone_house"`。
- `src/policy/card_choice.rs:850` — ヒューリスティック値 0。
- 観測: `docs/card-implementation-diff.md:312` の B097 行は `effects_state: resolved`・
  `pool=verified_round_start_cards`・情報提供指摘 `preliminary-says-unimplemented` のみ（ハード指摘なし）。
  実装の登録状態を記録した生成物であり、fix 対象ではない。

## 既存テスト（`tests/` は保護対象のため変更しない）

PR #2684 の初版は「B097 を名指しする Rust テストは main に無い」と記述していたが、これは誤りでした。
現在の `main` には B097 の定義形状・登録・休眠挙動を固定する Rust テストが既に存在しますため、
その記述を撤回して実状に合わせます。

- `tests/ch06_round_start_gains.rs:196` `b097_scholar_handler_integration` — B097 の効果が
  `StartRoundPlayCardIfStoneHouse { occupation_food_cost: 1 }` であることを固定。
- `tests/ch06_round_start_gains.rs:40` ほか — ch06 7枚の構築・人数別 eligible・既定レジストリ収録を固定。
- `tests/ch06_round_start_gains.rs:273` `round_start_live_pool_keeps_b106_and_excludes_dormant_cards` —
  2〜4人で B097 がレジストリに存在し、配布プールからは除外されることを固定。
- `tests/ch06_round_start_gains.rs:376` `optional_round_start_effects_stay_dormant_no_pending_brick` —
  石の家・手札なしの状態で `start_round` が pending を作らず資源も増減しない（休眠）ことを固定。
- `tests/unified_deal_pool.rs:62` `unwired_legacy_experimental_cards_remain_in_registry_only` —
  B097 がレジストリのみに残り配布されないことを固定。
- コメント上の言及: `src/cards/tests.rs:699`、`src/registry.rs:620`、`src/card_events/action_handlers.rs:726`、
  `src/card_events/resolve.rs:1570`、`src/cards/presets.rs:3181`。
- 契約ケースは `data/bga-card-tests/B097.json` に2件
  （`B097-stone-house-round-start-play-card` / `B097-stone-house-round-start-minor-improvement`）。
  いずれも `scope: "effect_only"` で、石の家＋ラウンド開始を前提に「食料1で職業を出す」
  「通常コストで小進歩を出す」を期待します。効果が dormant のため、契約ケースを再生する
  シナリオテストは活性化と同時に追加するのが正しい順序です（現時点で書けば失敗します）。

## PR #919 の B097 関連差分を持ち込まない理由

1. **B097 固有のファイル差分が無い** — PR #919 の変更ファイル全253件（REST API をページング取得）に
   `data/bga-card-specs/B097.json`・`data/bga-card-tests/B097.json` は含まれません。全パッチを
   `B097` / `StartRoundPlayCardIfStoneHouse` / `start_round_play_card_if_stone_house` で走査しても、
   B097 への言及は `docs/bga-card-effect-vocabulary.md`（文言の追加のみ）と
   `result-ledger-code-crosscheck.md`（台帳監査レポート）に限られます。
2. **台帳行の差分は main に既にある** — B097 行（`data/bga-card-base-ledger.csv` 266行目）に対する
   #919 の変更は、#919 のマージベース `cc0220f9`（古い main）からの `implementation_status` を
   `not_started` → `in_progress` にする1点です（#919 側の台帳は `card_text` 列追加前の32列で、
   main は33列）。現在の `main` の B097 行は既に
   `implementation_status: in_progress`・`review_status: inventory_only` で #919 の変更後と同一であり、
   移植しても差分は生じません。
3. **#919 は古い分岐** — compare API で `main...arena/723d02ca-agricola-re-ai` は `status: diverged`・
   ahead 320 / behind 1000・merge base `cc0220f9`。台帳の他列やカード定義にも main と多数の差があり、
   B097 の切り分けでは取り込みません。
4. **#919 は台帳のみの PR** — 本文のとおりコード・仕様 JSON・テストは変更しません。B097 の定義・
   ハンドラに関する差分は持ち込むものがありません。

## 記録状態について（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の B097 行は `implementation_status: in_progress`・
  `review_status: inventory_only`、仕様 `data/bga-card-specs/B097.json` は `review.status: "bga_checked"`・
  `implementation_status: "in_progress"`。`scripts/card_spec_diff.py B097` の唯一の差分は
  `review_status`（ledger `inventory_only` vs spec `bga_checked`）で、発動条件・対象範囲・コストとは無関係です。
- この状態昇格は #704 / PR #1227 系の一括同期の領域であり、本切り分けでは記録の書き換えを行いません。
  C045 切り分け（PR #2290）・D131 切り分け（PR #2652）と同じ判断です。

## 残っている既知の制限（本文矛盾ではない）

- **B097 の効果は dormant で発火しません。** `round_phase_condition_holds`
  （`src/card_events/conditions.rs:1149`）が `StartRoundPlayCardIfStoneHouse` に無条件で `false` を返し、
  handler（`src/card_events/round.rs:621` の `handle_start_round_play_card_if_stone_house`）も
  解決済み no-op です。理由は「ラウンド開始時に手札からカードを1枚選んでプレイする」という選択を
  表現するチャネルがエンジンに無いことです。B097 は `docs/bga-card-round-start-inventory.md` §3 の
  dormant 6枚（A090 / A151 / A152 / B097 / B135 / C064）の1枚で、「main 実装済み」として数えては
  ならないと明記されています。
- **基盤の追跡**: 手札カード選択・入れ子プレイの共通基盤を追跡していた Issue #2331 は
  2026-12-21 にクローズされ、Issue #2697（「カード使用直後の手札カード選択・入れ子プレイ基盤の語彙の実装」）
  へ出し直されました。#2331 / #2697 はいずれも「B097 / A152 等の休眠ハンドラや他カードを一括実装する
  趣旨ではない」と明記しており、B097 の活性化自体は対象外です。
- そのため B097 の活性化（ラウンド開始時の手札カード選択チャネルで `StartRoundPlayCardIfStoneHouse` を
  発火させる作業）は Issue #2683（「B097 学者: ラウンド開始時の手札カード選択プレイ基盤（休眠ハンドラの活性化）」、
  OPEN）で追跡します。1 PR に収まらない新しい仕組みのため、本切り分けでは実装しません。
- dormant であることは印刷本文との矛盾ではありません。定義（型・パラメータ・コスト）は本文どおりであり、
  不足しているのは実行基盤の語彙だけです。仕様 JSON の `implementation_status: "in_progress"` は
  この状態と整合します（`implemented` / `tested` には昇格しません）。

## 曖昧さとその取り扱い（典拠）

- **「石の家に住み次第」**: 所有者が石の家に住んでいる間、毎ラウンド開始時に発火します。
  仕様 `duration: "while_in_stone_house"`・`snapshot: "before_event"` と一致。石の家でない間は発火しません。
- **「食料1で職業カード1枚」**: 職業の通常プレイ費用とは別に食料1を払う解釈です。仕様 `notes` と
  契約ケース（`pay_food: 1`）がこの解釈で一致しています。E097（Issue #2697）にも同種の論点
  （「食料1」が追加の固定費か通常費用と別枠か）がありますが、B097 については仕様・契約が
  「食料1を払って出す」で確定しています。
- **「コストを払って小さい進歩カード1枚」**: 小進歩の通常コストを払います。固定費はありません。
  仕様 `notes`（"pay normal cost to play Minor Improvement"）と契約ケース（`pay_normal_cost: true`）が一致。
- **任意性**: 「出せる」は任意です。仕様 `optional: true`、契約ケースは「出す」場合の期待のみを定め、
  辞退した場合の期待は定めていません。活性化時の実装では辞退（何もしない）を選択肢に含めます。
- 典拠（本 PR では一次資料をリポジトリに複製しない）:
  - `data/bga-card-specs/B097.json`（構造化仕様・参照 URL 付き。BGA アグリコラカード情報 wiki の
    B097 ページ <https://agricola.cloudfree.jp/?p=3160> を `references` に保持）、
    `data/bga-card-base-ledger.csv` の B097 行（印刷本文の転記）、
    `data/bga-card-tests/B097.json`（`B097-stone-house-round-start-play-card` /
    `B097-stone-house-round-start-minor-improvement`）。
  - 2016年改訂版公式ルール（職業・小進歩のプレイ、石の家）。公式 PDF・カード画像は追加していない。
  - 第三者資料（BGA 向け Wiki 等）は一次出典ではなく、仕様 JSON が参照 URL と確認日を記録している。

## 検証結果まとめ

ローカルでの rustup/cargo 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねます。
非 Rust の検証は次のとおり（本 PR は `docs/**` の1ファイル追加のみ）:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`、`implementation_status_disagreements: 0`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`、`disagreements: 0`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `python3 scripts/card_spec_diff.py B097` — 差分は `review_status` のみ（本文矛盾ではない）
- `python3 scripts/run_script_tests.py` — 成功（既存の Python テスト群）
- `git diff --check` — 空白エラーなし

本 PR は `docs/**` のみのため `Rust CI` の rustfmt / clippy / cargo test 系ジョブは変更パス判定で
スキップされ、`CI required` と `Pipeline gates (spec/catalog/blockers)` が実行されます。
最新 HEAD のチェック名・結論・run URL は PR 本文に記録します。
