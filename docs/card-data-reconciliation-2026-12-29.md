# カードデータ棚卸し（2026-12-29）

対象: `data/bga-card-base-ledger.csv`、`data/bga-card-specs/<ID>.json`、
`data/bga-card-tests/<ID>.json`。実装（Rust）の挙動は変更していない。

検証レポート（AGRI-43〜50）が挙げたデータ側の不整合を、次の方針で機械的に
整理した。証拠は台帳 `card_text`、仕様 JSON、`src/` のカード定義・テスト。

## 1. `review_status` と仕様 `review.status` の関係

調査では台帳 `review_status` が大部分 `inventory_only` のまま、仕様
`review.status` が `bga_checked` 等に更新されている差分を確認した。しかし
`tests/test_card_zone_vocabulary_contract.py` は台帳の新語彙カードについて
`review_status == "inventory_only"` を契約として検査しており、仕様の進捗状態を
台帳へ一括で写す方針とは両立しない。さらに `Ledger pre-merge gate` は台帳変更
ID と変更ファイルのカード ID を照合するため、全カード一括同期は通常 PR では
通らない。

したがって本改定では台帳 `review_status` を変更せず、2 つのフィールドの意味を
分離して扱う。仕様 `review.status` は BGA 照合の進捗、台帳 `review_status` は
旧来の棚卸し区分であり、一致を機械的に要求しない。将来同期するかは別途 T3
集約の方針として判断する。

## 2. `data/bga-card-tests/<ID>.json` の補完（59 枚）

Rust シナリオテストへ移行したカードは契約 JSON を退役させる旧規則
（`build_bga_card_specs.py::rust_scenario_migrated_cards()`）があったため、
59 枚で JSON が欠落していた。2026-12-29 以降は**契約 JSON を退役させず、
`review.test_case_ids` の記録先として常に保持する**方針に変更した。

- `scripts/build_bga_card_specs.py` の `rust_scenario_migrated_cards()` は空集合を
  返すよう変更（名前は既存テストが参照するため維持）。ビルダー管理の 22 枚は
  既存の自動生成スクリプトで `build_tests()` から再生成。
- 残り 37 枚は git 履歴で最後に存在した契約 JSON を取得し、現在の仕様の
  `review.test_case_ids` に一致するケースだけを残して復元（テストケース ID は
  すべて仕様と一致）。
- 結果として 840 枚すべてに `data/bga-card-tests/<ID>.json` が存在し、
  仕様参照と双方向で一致する。Rust シナリオテストはそのまま併存する。

## 3. `prerequisite` の台帳 vs 仕様の裁定

判定基準: ①実装（`CardEffect::Prerequisite` / ディスパッチャのゲート）と
台帳 `card_text` が一致する場合は、その条件を正として台帳・仕様を揃える。
②台帳の prerequisite だけが本文・仕様・実装のいずれにも無い場合は台帳側の
記録誤りとして `none` にする。

| ID | 台帳 before | 仕様 before | 裁定後 | 根拠 |
|---|---|---|---|---|
| A009 | none | `animal_count_at_least(sheep,1)` | 台帳を「羊1」に | `MinimumAnimals(Sheep,1)` + 本文「羊1を牛1に替える」 |
| A010 | まだ木の家 | [] | 仕様に `house_is(wood)` | `CardRequirement::HouseIs(Wood)` |
| A022 | ストックに柵1以上 | [] | 台帳を `none` | 本文・実装に前提なし（ストック柵数は効果） |
| A035 | 職業2 | [] | 台帳を `none` | 本文・実装なし（`band_a.rs` の注記どおり旧台帳が誤り） |
| A036 | 木材≧ラウンド数 | [] | 台帳を `none` | 本文・実装なし |
| A039 | 職業2 | [] | 台帳を `none` | 本文・実装なし |
| A040 | 未使用農場7以下 | [] | 台帳を `none` | 本文・実装なし |
| A043 | 家畜1 | [] | 台帳を `none` | 本文・実装なし |
| A049 | 職業1 | [] | 台帳を `none` | 本文・実装なし |
| A061 | :パン:進歩 | [] | 仕様に `has_improvement(baking_improvement)` | 本文「パンマーク進歩」+ `engine::can_bake_registered` |
| A062 | ストックに小麦2 | [] | 台帳を `none` | 本文・実装なし |
| B154 | none | `animal_count_less(sheep,7)` | 台帳を「羊7頭未満」に | 本文・`AnimalCountLess(Sheep,7)` |
| C011 | 職業2 | [] | 仕様に `occupation_count(2)` | wiki/台帳条件。実装は未ゲートの既知 fail（実装側で別途対応） |
| D006 | 職業2 | [] | 仕様に `occupation_count(2)` | `MinimumOccupations(2)` |
| D007 | ラウンド3/6/9/12に出す | [] | 台帳を `none` | ラウンド条件は効果側（`OnPlayGainIfRound`） |
| D010 | 職業5 | [] | 仕様に `occupation_count(5)` | `MinimumOccupations(5)` |
| D019 | 職業1 | [] | 仕様に `occupation_count(1)` | `MinimumOccupations(1)` |
| D021 | 家に人物がいない | [] | 仕様に `has_empty_room` | `CardRequirement::HasEmptyRoom` |
| D028 | 職業2 | [] | 仕様に `occupation_count(2)` | `MinimumOccupations(2)` |
| D059 | かまどを返す | [] | 仕様に `has_improvement(fireplace)` | `HasImprovementAnyOf(Fireplace2/3)` |
| D060 | 製陶所を返す | [] | 仕様に `has_improvement(pottery)` | `HasImprovement(Pottery)` |
| D159 | unknown | [] | 台帳を `none` | 本文に前提なし（V12 等の既存 unresolved は維持） |
| E038 | 職業3 | [] | 台帳を `none` | 本文・実装なし（印刷点の実装差は別件） |
| E129 | none | `has_person_on_action_space` | 台帳を「日雇い労働者に自分の人物」、仕様を `worker_on_space(day_laborer)` に正規化 | `CardRequirement::WorkerOnSpace(Space::DayLaborer)` |

補足: 台帳 `prerequisite` の `unknown` と仕様の前提なしは `none` に揃えた。
`card_spec_diff.py --check` は全 840 枚で差分なし。

### 人数条件（eligibility）

E148 / E159 / E166 は実装が `CardRequirement::MinimumPlayers(4)`、注記も 4 人専用。
カード番号 148–168 の Consul Dirigens 人数規則（2/3 人不可・4 人可）と一致するため、
台帳・仕様の `eligible_2/3/4` をそれぞれ `no / no / yes` に、
`eligibility_basis=consul_dirigens_rule`（公式ルール PDF を URL に記録）へ揃えた。

### コスト・印刷点の未整理表記

- 台帳 `cost=unknown` で代替欄に実コストがある E002 / E047 / E052 / E053 / E061 / E075 は、
  仕様の構造化コストと同じ値（例: E002=`clay:3;reed:1`）を台帳 `cost` にも記録した
  （`cost_alternative` は保持）。
- 返却コスト型の A060 は仕様 `play.cost` を `null` にして台帳 `unknown` と一致させた
  （返却は `cost_expr` に保持）。D025 / D159 は実装が `cost: vec![]`、本文にコスト記載が
  ないため、台帳 `cost` を `none` に揃えた。
- `scripts/card_spec_diff.py` の台帳印刷点パーサが `unknown` を spec の `null` と
  比較できるよう正規化した（D025 / D159）。

## 4. 陳腐化した `review.unresolved_fields` / `review.notes` の更新

実装と所有テストの確認で保留理由が解消済みと確認できたカードだけを
`bga_checked` にし、`unresolved_fields` を空にして `notes` に現状を記録した。

- B004（Issue #347 の累積スペース人数は実装済み・シナリオテストあり）
- B024（`lasso_allows` / `MARKET_REQUIRED` で per-placement 制約を施行）
- B029（`src/cards/per_card/b029.rs` の定義とテストが存在）
- B031（`unresolved_fields` が空のまま `needs_resolution` だった）
- B052（`PastureSpacesAtLeastCompletedRounds` と現在ラウンド数入力を実装済み）
- B056（`AfterWorkerGainIfRevealedInRounds` で実装済み）
- C005（Issue #349 の集計語義は「大進歩のみ」で確定。仕様の count も `major_improvement` に修正）
- C108（`c108_next_harvest_skip` で実装済み）
- C145（他者反応ルールとして `other_player_reaction_ops.rs` 実装済み）
- D077（`unresolved_fields` が空のまま `needs_resolution` だった）
- E129（Behaviour 実装済み。前項の前提正規化も同時に実施）

このほか `notes` に古い保留記述が残っていた B014 などは既に `bga_checked` で
`unresolved_fields` も空のため、値は変更していない。V02/V04/V07/V10/V12 などの
語彙・受付窓ブロッカーが実際に残るカード（C056/C069/C075/C111/C115/C128/C139/
C143/C148/D001/D023/D040 など）は `needs_resolution` / `unresolved_fields` を維持した。

## 検証

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`（spec 840 / test contract 840）
- `python3 scripts/check_bga_card_status_consistency.py` — `disagreements: 0`
- `python3 scripts/card_spec_diff.py <ID> --check` — 全 840 枚で差分なし
- `python3 scripts/run_script_tests.py --profile card` — PASS
- 旧状態を固定していたテスト（`tests/test_bga_card_eligibility.py`）は、
  新方針（E148/E159/E166 の人数規則適用）に合わせて期待値を更新した。
  台帳 `review_status` は変更しないため `tests/test_card_zone_vocabulary_contract.py`
  と `src/cards/per_card/b032.rs` は既存契約のまま。
