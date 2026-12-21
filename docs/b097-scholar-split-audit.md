# B097 学者 — PR #919 切り分け監査（main の定義は本文どおり、発火は dormant）

日付: 2026-12-21
対象: PR #919（`arena/723d02ca-agricola-re-ai`）からのカード **B097 学者 (Scholar)** の切り分け。

## 結論

- 現在の `main`（`39a5e5c3626390e8bd5171c10d8fee545446f02e`）にある B097 のカード定義は印刷本文どおりであり、
  **発動条件・対象範囲・コストの食い違いは 0 件**。修正差分は不要です。
- ただし B097 の効果ハンドラは **dormant（定義はあるが発火しない）** です。`effect_condition_holds` が
  `StartRoundPlayCardIfStoneHouse` に無条件で `false` を返し、handler も解決済み no-op のため、
  石の家に住んでいてもラウンド開始時に発火しません。これは定義の誤りではなく、ラウンド開始時の
  「手札カード選択チャネル」がエンジンに無いという既知の制限です（後述「残っている既知の制限」）。
- PR #919 の B097 関連差分は台帳 `implementation_status` の `in_progress` 化のみで、移植すべき実装差分は **0 件**です。
- 本 PR はコード・データを変更せず、この監査記録のみを追加します。

## 印刷本文との照合

典拠は `data/bga-card-specs/B097.json`（構造化仕様。`review.status: "bga_checked"`・
`unresolved_fields: []`）、`data/bga-card-base-ledger.csv` の B097 行（`card_text` = 印刷本文の転記、
AGENTS §6 の台帳例外）、`data/bga-card-tests/B097.json`（契約ケース2件）。
カード原文の全文は本書に転記せず、要点の要約のみ記す。

印刷本文の要点: 「石の家に住み次第、毎ラウンドのはじめに、食料1で職業カード1枚を出すか、
コストを払って小さい進歩カード1枚を出せる。」（任意・各ラウンド）

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `src/cards/presets.rs` の `verified_round_start_cards()` 内 B097 定義（`CardKind::Occupation`・`points: 0`） | 一致 |
| プレイコスト・前提 | なし | `cost: vec![]`・前提なし（仕様 `play.cost: []` と一致） | 一致 |
| 発動条件 | 石の家に住み次第、毎ラウンドのはじめ | `CardEffect::StartRoundPlayCardIfStoneHouse`（`src/cards/mod.rs`）。型名どおりラウンド開始＋石の家を表す。ただし条件評価は後述のとおり dormant で `false` | 一致（定義） |
| 対象範囲 | 手札の職業カード1枚、または手札の小さい進歩カード1枚 | 同 variant の doc コメント「pay 1 food to play an occupation from hand, or pay the normal cost to play a minor improvement from hand」。仕様 `grant_action`（`play_occupation_or_minor_improvement`）と一致 | 一致（定義） |
| コスト | 職業は食料1、小進歩は通常コスト | `occupation_food_cost: 1`。小進歩側は「通常コスト」（variant に固定費を持たない）で仕様 `notes` と一致 | 一致（定義） |
| 任意性 | 「出せる」（任意） | 仕様 `optional: true`。handler は辞退可能な no-op として設計（未発火） | 一致（定義） |
| 頻度・持続 | 毎ラウンド・石の家に住む間 | `use_limit: None`。仕様 `frequency: "per_round"`・`duration: "while_in_stone_house"` | 一致（定義） |
| 収録状況 | 2〜4人・BGA 実装あり | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。`verified_round_start_cards` プール経由で既定レジストリに接続（`src/registry.rs`） | 一致 |

## `main` の B097 実装照合（ファイル単位）

- `src/cards/presets.rs` — B097 定義本体（種別・コスト・効果1件）。Chapter 1 ラウンド開始カード7枚
  （A090/A151/A152/B097/B106/B135/C064）の `verified_round_start_cards()` プールに含まれる。
- `src/cards/mod.rs` — `CardEffect::StartRoundPlayCardIfStoneHouse { occupation_food_cost: u32 }`
  （serde 名は variant 名のまま。保存形式・`CardSet::content_hash` への影響なし）。
- `src/card_events/conditions.rs` — `effect_condition_holds` で `StartRoundPlayCardIfStoneHouse { .. } => false`
  （dormant の条件側）。同ファイルの別 match（`:496`）にもアームあり。
- `src/card_events/round.rs` — `handle_start_round_play_card_if_stone_house`（解決済み no-op。
  「手札カード選択チャネルが無いため dormant」と明記）。
- `src/card_events/resolve.rs` — ラウンド開始 dispatch（`:1592`）と条件走査側のアーム（`:239`）。
- `src/registry.rs` / `src/registry/builder.rs` — プール接続と `EventKind::RoundStart` 索引・上限検証のアーム。
- `src/policy/card_choice.rs` / `src/cards/card_set.rs` / `src/card_effect_meta.rs` — 各 match アームに登録済み
  （未処理アームなし。meta は `TriggerPhase::After` / `"start_round_play_card_if_stone_house"`）。

## 既存テスト（`tests/` は保護対象のため変更しない）

B097 を名指しする Rust テストは main には **ありません**。`src/cards/tests.rs:699` と `src/registry.rs:620` の
コメント（Chapter 1 ラウンド開始カード7枚の列挙）に B097 の ID が現れるのみです。

- 契約ケースは `data/bga-card-tests/B097.json` に2件あります
  （`B097-stone-house-round-start-play-card` / `B097-stone-house-round-start-minor-improvement`）。
  いずれも `scope: "effect_only"` で、石の家＋ラウンド開始を前提に「食料1で職業を出す」「通常コストで
  小進歩を出す」を期待します。効果が dormant のため、これらの契約を満たす Rust シナリオテストは
  現時点で書けません（書けば失敗します）。活性化と同時にテストを追加するのが正しい順序です。
- 同プールの発火するカード（B106 等）の周辺テストは既存のラウンド開始系テストが固定していますが、
  B097 の dormant 挙動自体を固定するテストもありません。dormant は `docs/bga-card-round-start-inventory.md`
  §3 と `docs/bga-card-effect-vocabulary.md`（2026-11-22 追補）で記録済みです。

## PR #919 の B097 関連差分を持ち込まない理由

1. **B097 固有のファイル差分が無い** — PR #919 の変更ファイル（ページング取得で全253件を確認）に
   `data/bga-card-specs/B097.json`・`data/bga-card-tests/B097.json` は含まれません。B097 に関する変更は
   台帳 `data/bga-card-base-ledger.csv` の B097 行 `implementation_status` を `in_progress` にする1行のみです。
2. **台帳行は main と一致** — main の B097 行は既に `implementation_status: in_progress` で、PR #919 の
   変更内容と同一です。移植しても差分は生じません。
3. **PR #919 は台帳のみの PR** — 本文のとおり「コード・仕様JSON・テストは変更しません」。B097 の定義・
   ハンドラに関する差分は持ち込めません（持ち込むものがありません）。

## 記録状態について（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の B097 行は `implementation_status: in_progress`・
  `review_status: inventory_only`、仕様 `data/bga-card-specs/B097.json` は `review.status: "bga_checked"`・
  `implementation_status: "in_progress"`。`scripts/card_spec_diff.py B097` の唯一の差分は
  `review_status`（ledger `inventory_only` vs spec `bga_checked`）で、発動条件・対象範囲・コストとは無関係です。
- この状態昇格は #704 / PR #1227 系の一括同期の領域であり、PR #919 自身も仕様 JSON を変更していません
  （`implementation_status` は自動同期スクリプトの担当）。本切り分けでは記録の書き換えを行いません。
  C045 切り分け（PR #2290）と同じ判断です。

## 残っている既知の制限（本文矛盾ではない）

- **B097 の効果は dormant で発火しません。** `effect_condition_holds`（`src/card_events/conditions.rs:1149`）が
  `StartRoundPlayCardIfStoneHouse` に無条件で `false` を返し、handler
  （`src/card_events/round.rs:617` の `handle_start_round_play_card_if_stone_house`）も解決済み no-op です。
  理由は「ラウンド開始時に手札からカードを1枚選んでプレイする」という選択を表現するチャネルが
  エンジンに無いことです。B097 は `docs/bga-card-round-start-inventory.md` §3 の dormant 6枚
  （A090 / A151 / A152 / B097 / B135 / C064）の1枚で、「main 実装済み」として数えてはならないと明記されています。
- **基盤の追跡**: 手札カード選択・入れ子プレイの共通基盤は Issue #2331
  （「カード使用直後の手札カード選択・入れ子プレイ基盤：独立した任意の2ステップとその中断再開（E097 / PR #730）」）
  が追跡しています。同 Issue は B097 の dormant ハンドラに言及していますが、「B097 / A152 等の休眠ハンドラや
  他カードを一括実装する趣旨ではない」と明記しており、B097 の活性化自体は対象外です。
  そのため B097 の活性化（ラウンド開始時の手札カード選択チャネルで `StartRoundPlayCardIfStoneHouse` を
  発火させる作業）は Issue #2683（「B097 学者: ラウンド開始時の手札カード選択プレイ基盤（休眠ハンドラの活性化）」）
  で追跡します。1 PR に収まらない新しい仕組みのため、本切り分けでは実装しません。
- dormant であることは印刷本文との矛盾ではありません。定義（型・パラメータ・コスト）は本文どおりであり、
  不足しているのは実行基盤の語彙だけです。仕様 JSON の `implementation_status: "in_progress"` は
  この状態と整合します（`implemented` / `tested` には昇格しません）。

## 曖昧さとその取り扱い（典拠）

- **「石の家に住み次第」**: 所有者が石の家に住んでいる間、毎ラウンド開始時に発火します。
  仕様 `duration: "while_in_stone_house"`・`snapshot: "before_event"` と一致。石の家でない間は発火しません。
- **「食料1で職業カード1枚」**: 職業の通常プレイ費用とは別に食料1を払う解釈です。仕様 `notes` と
  契約ケース（`pay_food: 1`）がこの解釈で一致しています。E097（Issue #2331）にも同種の論点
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
  - 2016年改訂版公式ルール（職業・小進歩のプレイ、石の家）。

## 検証結果まとめ

ローカルでの rustup/cargo 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねる。
Python ゲートは変更なしのまますべて success:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`、`disagreements: 0`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `python3 scripts/card_spec_diff.py B097` — 差分は `review_status` のみ（本文矛盾ではない）

本 PR は `docs/**` のみのため `Rust CI` の rustfmt / clippy / nextest 系ジョブは変更パス判定でスキップされ、
`CI required` が成功する構成で走る。実測のチェック名・結論・run URL は PR 本文に記録する。
