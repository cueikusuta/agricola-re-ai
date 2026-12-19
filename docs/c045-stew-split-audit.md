# C045 シチュー — PR #708 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #708 `agricola/t_c25d2ed5-12`（HEAD `25987856429e1aa1af69f270f38e4cdcf68d7d5e`）からの
カード **C045 シチュー (Stew)** の切り分け。

## 結論

- 現在の `main`（`45c862c418e90dc6a353b489cd7376c3cbd1ae0c`）は C045 を印刷本文どおりに実装済みであり、
  発動条件・対象範囲・コストの食い違いは **0 件**。
- PR #708 の C045 関連差分のうち移植すべき実装差分は **0 件**。C045 は PR #1694
  （`feat(cards): implement reactive round-space placement cluster (A111, C043, C045)`、2026-12-16 マージ）で
  実装され、PR #2188（2026-12-19 マージ）が共通語彙 `AfterWorkerSpacePlaceOnRoundSpaces` に
  「C045（シチュー）および A046（蹄ナイフ）を統合」している。
- 本 PR はコード・データを変更せず、この監査記録のみを追加する。
  （実装コード・仕様 JSON・台帳の修正は不要でした。）

## 印刷本文との照合

典拠は `data/bga-card-specs/C045.json`（構造化仕様。`review.status: "bga_checked"`・
`unresolved_fields: []`）、`data/bga-card-base-ledger.csv` の C045 行（`card_text` = 印刷本文の転記、
AGENTS §6 の台帳例外）、`data/bga-card-tests/C045.json`（契約ケース2件）。
カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `src/cards/band_c.rs` の `card("C045", minor, …)`（`CardKind::MinorImprovement`・`points: 0`） | 一致 |
| プレイコスト・前提 | 粘土1・前提なし | `cost: vec![(Good::Clay, 1)]`・`prerequisites: []`（仕様 `play.cost` と一致） | 一致 |
| 発動条件 | 「日雇い労働者」のアクションスペースを使うたび。所有者のみ・プレイ後のみ | `CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { spaces: vec![Space::DayLaborer], … }`。`src/card_events/conditions.rs` の条件（`trigger.event_kind == WorkerPlaced` かつ使用スペースが `spaces` に一致）で判定し、`src/registry.rs` が `EventKind::WorkerPlaced` 索引に載せる。After 走査は行為者の `players[player]` のみ（`dispatch.rs`）なので他席の使用では発動しない | 一致 |
| 対象範囲 | それ以降（現在ラウンドの次）の4ラウンドのスペース | `RoundSpaceTargets::Offsets(vec![1, 2, 3, 4])`。`resolve()` は `current + offset` を `current < r <= 14` で解決 | 一致 |
| 配置内容 | 各スペースに食料1 | `RoundSpacePayload::Good { good: Food, amount: 1 }`（payload 1件なので全対象ラウンドで同内容） | 一致 |
| 回収 | それらのラウンドの開始時にその食料を得る | `CardEffect::StartRoundCollectOwnRoundSpace`（`resolve.rs` のラウンド開始回収。条件は `EventKind::RoundStart` のみ）。`Player::round_space_deliveries` は公開状態に載る | 一致 |
| 頻度・重複 | 使用のたび（仕様 `frequency: "per_use"`）・積み上げ | `use_limit: None`。1使用につき対象ラウンドへ1件ずつ `schedule_round_space_delivery` で追記するため、同じ未来ラウンドに複数使用分が積み上がる | 一致 |
| 持続 | プレイ後は常時（`duration: "permanent"`） | 発動に期限・回数上限なし（`use_limit: None`、ラウンド条件なし） | 一致 |
| ラウンド上限 | ゲームは全14ラウンド | `Player::schedule_round_space_delivery`（`src/model.rs`）が `round == 0 \|\| round > 14` を破棄。13ラウンド目以降の使用は残る未来ラウンド分だけが残る | 一致 |
| 収録状況 | 2〜4人・BGA 実装あり | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。`verified_band_c_cards` プール経由で既定レジストリに接続（`docs/card-implementation-diff.json` の `registered_pools`、`not-in-default-registry` 指摘なし） | 一致 |

## `main` の C045 実装照合（ファイル単位）

- `src/cards/band_c.rs` — C045 定義本体（種別・コスト・効果2件）と、エンジン実経路の回帰テスト
  `c043_farm_building_and_c045_stew_place_food_on_future_rounds`（ラウンド1で日雇い労働者を使用 →
  R2〜R5 に食料1が並び、ラウンド2開始時に +1 食料が回収されることを実 `Game::apply` で固定）。
- `src/cards/mod.rs` — `CardEffect::AfterWorkerSpacePlaceOnRoundSpaces`（PR #1694 で追加、PR #2188 で
  複数スペース・`RoundSpaceTargets`・複数 payload 対応へ汎用化）と、`RoundSpaceTargets` / `RoundSpacePayload`。
  enum 末尾追記のため既存保存形式・`CardSet::content_hash` は不変。
- `src/card_events/worker.rs` — `handle_after_worker_space_place_on_round_spaces`（`WorkerPlaced` かつ
  対象スペース一致で、解決済み各ラウンドへ payload を配置）。
- `src/card_events/conditions.rs` / `src/registry.rs` / `src/card_events/resolve.rs` / `src/policy.rs` /
  `src/card_effect_meta.rs` / `src/cards/mod.rs`（定義検証）— 各 match アームに登録済み（未処理アームなし）。
- `src/model.rs` — `schedule_round_space_delivery`（14ラウンド上限・0量 payload の破棄）と
  `round_space_deliveries`（公開状態・整合性ハッシュ対象）。

## 既存テスト（`tests/` は保護対象のため変更しない）

C045 を名指しするテストは main には上記 `band_c` の1件のみ。周辺の共通挙動は次の既存テストが固定している。

- `tests/ch04_place_on_round_spaces.rs` — 共通配置基盤の境界（遅いプレイで範囲外ラウンドを作らない、
  ラウンド開始時の回収、他席のカードは回収されない、同一ラウンドで2枚が混ざらない、公開観測への反映）。
- `tests/round_space_delivery_state.rs` — 配置予定の保存・復元と整合性ハッシュ。
- `src/cards/place_on_round_spaces_tests.rs` — `worker_after` / `collect_round` ヘルパによる
  after-worker 発動とラウンド開始回収の検証（A046・C047 ほか solo-unlock 14枚）。

## PR #708 の C045 関連差分を持ち込まない理由

1. **定義内容が同一** — #708 の C045 も「小進歩・粘土1・0点・日雇い労働者の使用ごとに次の4ラウンドへ
   食料1・ラウンド開始時に回収」で、main と意味差がない。移植しても差分は生じない。
2. **語彙が main 側で既に汎用化済み** — #708 が新設する
   `CardEffect::AfterWorkerPlaceOnRoundSpaces { space, rounds, payloads }` は単一スペース・単一対象固定の
   狭い変種である。main には PR #1694 由来の `AfterWorkerSpacePlaceOnRoundSpaces { spaces, targets, payloads }`
   があり、PR #2188 が A046 と C045 をこれに統合して `RoundSpaceTargets`（Offsets / Remaining / PerPlantedField ほか）と
   複数 payload を扱える形に拡張済み。狭い変種を追加すると類似語彙が2系統併存し、phase / condition / resolve /
   registry / policy / validate の全 match アームと保存形式の二重化を招く。PR #2261（A016 切り分け）・
   PR #2271（A088 切り分け）が共有機構の並行実装を持ち込まなかったのと同じ判断である。
3. **範囲外の差分** — #708 の他カード（A043 / A046 / A074 / C043 / D147）と、そのために追加される
   `AfterBuildPlaceOnRoundSpaces` / `BuildTriggerKind` / `RoundSpacePayload::Animal` は C045 の切り分け範囲外。
4. **テストの置き場所と前提** — #708 の `tests/t_c25d2ed5_future_round_placements.rs` は保護対象 `tests/` 配下で、
   かつ main に存在しない `AfterWorkerPlaceOnRoundSpaces` 形の assert を含む（6枚分の章立てテスト）。
   C045 の契約は上記の main 側テストで充足しており、protective な `tests/` へ同内容を持ち込む必要はない。

## 記録状態について（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の C045 行と仕様 `data/bga-card-specs/C045.json` の
  `implementation_status` はともに着手時点で `not_started` のまま。`scripts/check_bga_card_status_consistency.py`
  の規則では `not_started` は常に許容され、`errors` / `disagreements` は 0 件（実コード上は production 定義と
  回帰テストがあるため certified は `implemented` 相当）。
- この昇格は #704 / PR #1227 系の一括同期の領域であり、PR #708 自身も仕様 JSON を変更していない
  （`implementation_status` は自動同期スクリプトの担当と明記）。本切り分けでは記録の書き換えを行わない。
- 仕様 JSON の構造化条件は `after_worker_space` のみで、コード側は回収用に `round_start` も持つ。
  これは `docs/card-implementation-diff.json` の既存の情報提供指摘 `effect-hook-differs-from-spec`
  として受理済み（`review.status: bga_checked`・`unresolved_fields: []` は変更しない）。

## 残っている既知の制限（本文矛盾ではない）

- C045 を名指しする積み上げ（同一未来ラウンドへの複数使用分）と13〜14ラウンド境界のテストは main に無い。
  どちらも共通基盤（`schedule_round_space_delivery` の追記・14ラウンド上限）と
  `tests/ch04_place_on_round_spaces.rs` の遅いプレイ境界、`src/cards/band_c.rs` の1使用ケースで挙動は担保される。
- 状態を `implemented`/`tested` へ昇格する場合、`scripts/check_bga_card_status_consistency.py` の certified 判定は
  テスト関数名の前方一致（`c045_*`）を owning test とみなすため、`c043_…_and_c045_…` という現行名では
  owning test と数えられない。昇格を伴う作業では専用名のテストが別途必要になる（本 PR の範囲外）。

## 曖昧さとその取り扱い（典拠）

- **「それ以降の4ラウンド」の起点**: 台帳 `card_text` と仕様 `notes` は「使用した時点より後の4ラウンドの
  スペース」と読める。main は `Offsets(1..=4)`（使用ラウンドの次〜4ラウンド後）で一致。使用ラウンド自身の
  スペースは既に使用済みで、そこへ置く解釈は本文と矛盾するため採らない。
- **14ラウンドを超える配置**: 本文はゲームの全14ラウンドを前提とするため、範囲外は置き場所がない。
  main は配置を破棄し、エラーにも遅延回収にもしない（PR #1694 本文の「ラウンド14超過分の切り捨て」と同じ）。
- **重複発動**: 仕様 `frequency: "per_use"` どおり、同じラウンドスペースに複数使用分が積み上がる。
  BGA 実装の個別挙動は未確認（二次資料でも確認していない）だが、本文の「使うたびに」と矛盾しない。
- 典拠（本 PR では一次資料をリポジトリに複製しない）:
  - `data/bga-card-specs/C045.json`（構造化仕様・参照 URL 付き。Compendium v4.1 の該当記述を
    `references[].note` に要約して保持）、`data/bga-card-base-ledger.csv` の C045 行（印刷本文の転記）、
    `data/bga-card-tests/C045.json`（`C045-day-laborer-food` / `C045-legal-play`）。
  - 2016年改訂版公式ルール（日雇い労働者のアクションスペース、食料の受け取りはラウンド開始時）。
  - BGA アグリコラカード情報 wiki の C045 ページ（<https://agricola.cloudfree.jp/?p=3044>、仕様 JSON の参照元）。

## 検証結果まとめ

ローカルでの rustup/cargo 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねる。
Python ゲートは変更なしのまますべて success:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`、`disagreements: 0`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `python3 -m unittest tests.test_bga_card_review_semantics` — 5 tests OK
- `python3 -m unittest tests.test_bga_card_spec_cost_gate` — 7 tests OK
- `python3 -m unittest tests.test_bga_card_spec_bidirectional_tests` — 3 tests OK
- `python3 scripts/card_impl_diff.py --json /tmp/… --markdown /tmp/…` → コミット済み
  `docs/card-implementation-diff.{json,md}` と一致（改行差を除き完全一致）。

本 PR は `docs/**` のみのため `Rust CI` の rustfmt / clippy / nextest 系ジョブは変更パス判定でスキップされ、
`CI required` が成功する構成で走る。実測のチェック名・結論・run URL は PR 本文に記録する。
