# B003 密造酒 (Moonshine) — PR #908 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #908 `feat(cards): implement C109, C124, C126, C127, C137, C153 with review fixes and boundary tests`
（head `feat/exp-translate-c109-c124-c126-c127-c153`、マージベース `cc0220f944d2aa5a9c1e6a1f075a2234f1bba77b`）からの
カード **B003 密造酒 (Moonshine)** の切り分け（1カード = 1PR）。

## 結論

- 着手時点の current main（`35246789de9c9a4b56a3f26ff62de91b542b7443`）は B003 を印刷本文どおりに実装済みであり、
  **発動条件・対象範囲・コストの食い違いは 0 件**。
- PR #908 の B003 定義は main と同一で、移植すべき実装差分は **0 件**。
- 本 PR はコード・データを変更せず、この監査記録のみを追加する。

## 照合の典拠

- 印刷本文: `data/bga-card-base-ledger.csv` B003 行 `card_text`（AGENTS §6 の台帳例外。
  出典 <https://agricola.cloudfree.jp/?p=3254>、`checked_on: 2026-11-09`）。全文は本書に転記せず、要点の要約のみ記す。
- 構造化仕様: `data/bga-card-specs/B003.json`（`review.status: bga_checked`・`unresolved_fields: []`・
  `implementation_status: implemented`）— 小進歩、`play.cost: []`、前提なし、0点、
  効果 `trigger: on_play` / `pick_random_from_hand`（`pool: occupation`・`sample_size: 1`・
  `then: play_for_2_food_or_pass_left`・`decision_owner: random`・`frequency: once_per_play`・
  `duration: instant`）、`post_play.destination: left_neighbor_hand`、2/3/4人可。
- テスト契約: `data/bga-card-tests/B003.json`（`B003-normal` / `B003-pass`）。
- 一般ルール: 2016年改訂版 Lookout 公式ルール。一次資料は本 PR に複製しない（AGENTS §6）。

## 印刷本文との照合

本文の要点（要約）: 手札の職業カードから1枚を無作為に選ぶ。職業コストとして食料2を払ってそれを出すか、
左隣のプレイヤーに渡す。このカード自体は前に置かず左隣のプレイヤーの手札に入れる。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `src/cards/band_b.rs` `verified_b_onplay_simple_cards()` の B003（`CardKind::MinorImprovement`・`points: 0`） | 一致 |
| プレイコスト・前提 | なし（仕様 `play.cost: []`・`prerequisites: []`、台帳 `cost: none`・`prerequisite: none`） | `cost: vec![]`・前提なし | 一致 |
| 対象人数 | 2/3/4人可（仕様 `bga.eligibility`、台帳 `eligible_2/3/4: yes`） | `build_default_registry` の `count_independent` 群（`src/cards/mod.rs`）で2/3/4人へ登録。2人用 verified プリセットには入れない（手札依存効果を手なし投影が扱えないための既存方針、プール digest・記録リプレイハッシュ不変） | 一致 |
| 発動条件 | このカードを出したとき（on_play）、1回のみ | `CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 2 }`。`src/card_events/resolve.rs` の on_play ディスパッチ → `handle_on_play_draw_play_or_pass_occupation`、`src/card_events/conditions.rs` は常時 true（ハンドラ内で解決）、`src/registry.rs` に `EventKind::CardPlayed` 索引と amount 判定（`food_cost`）、`src/card_effect_meta.rs` に `TriggerPhase::Before` / `on_play_draw_play_or_pass_occupation`、`src/policy.rs` に優先度ヒューリスティック | 一致 |
| 対象範囲 | 手札の職業カードから1枚 | `handle_moonshine`（`src/card_events/on_play.rs`）が**自分の**手札を `CardKind::Occupation` でフィルタし、ID ソート先頭1枚を選択。職業0枚なら効果だけ no-op（カード自体は左隣へ渡る） | 一致 |
| 支払い（コスト） | 職業コストとして食料2を払って出す | `MoonshineDecision::Auto` で `payer_before_card_cost`（職業の前提・継続制限を確認、`OccupationForbidden` なら pass）を通った後 `supply.pay(Good::Food, 2)` のみ。選ばれた職業の個別 `play.cost` は**2食料に置換**されず加算されない。選ばれた職業自身の on-play 効果・人数依存ゲイン・得点は通常プレイ同様に適用（`apply_on_play_effects_at_round` / `apply_player_count_play_gains` / `update_card_points_on_play`） | 一致（曖昧点は下記） |
| パス分岐 | 食料2を払わない／払えない場合、左隣へ渡す | `Auto` で食料不足または前提未達なら pass。`card_zones::hand_to_hand` で `(actor + 1) % num_players` の手札へ（2人以上。1人ゲームでは左隣がいないため手札に残る） | 一致 |
| カード自身の移動 | 前に置かず左隣の手札へ | `post_play: PostPlayDestination::LeftNeighborHand`（dispatch の post-play 正規経路） | 一致 |
| 頻度・持続 | 出したとき1回（仕様 `frequency: once_per_play`・`duration: instant`） | 効果はプレイごとに1回だけ解決。`use_limit: None`（小進歩は通常どおり） | 一致 |
| 選択方法 | 「無作為に選ぶ」（仕様 `decision_owner: random`） | 決定論ポリシー（ID ソート先頭1枚）。発動条件・対象範囲・コストには影響せず、再現性のための既存方針（下記「曖昧さとその取り扱い」） | 一致（選択のみ決定論化） |

## `main` の B003 実装照合（ファイル単位）

- `src/cards/band_b.rs` — `verified_b_onplay_simple_cards()` に B003 定義（コメントに wiki 典拠 p=3254 付き）。
  バンド章共通の「手なし投影（`cards::play`）では発火しない」注記付き。
- `src/cards/mod.rs` — `CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost }`（enum 定義・ドキュメント）、
  `payer_before_card_cost`（「Moonshine はこの手順を共有しつつ独自の置換料金を保つ」の注記）、
  定義検証ループへの登録。
- `src/card_events/on_play.rs` — `handle_on_play_draw_play_or_pass_occupation`（dispatcher 経路の Auto）と
  `handle_moonshine`（`MoonshineDecision::{Auto, Pay, Pass}` 共用。`src/card_events.rs` から再エクスポート）。
  決定論抽選・2食料支払い・パス移動・境界（職業0枚・1人ゲーム）をすべてここに実装。
- `src/card_events/resolve.rs` — on_play ディスパッチアーム（`player_count` をハンドラへ渡す）。
- `src/card_events/conditions.rs` — 常時 true（効果の成立条件はハンドラ内で解決）。
- `src/registry.rs` — `EventKind::CardPlayed` 索引のグループ登録と amount 判定（`food_cost`）。
- `src/card_effect_meta.rs` — `TriggerPhase::Before` / `on_play_draw_play_or_pass_occupation`。
- `src/policy.rs` — カード優先度ヒューリスティック（職業価値 − `food_cost`）。
- `src/post_play_destination.rs` — Issue #365 typed 語彙
  `PassCardVocabularySpec::PickRandomOccupationPlayOrPass { food_cost: 2 }`（B003 用）。
- `src/card_zones.rs` — `hand_to_hand`（パス分岐の正規 zone 移動、消滅は fail-closed でエラー）。

## 既存テスト（`tests/` は保護対象のため本 PRでは変更しない）

- `tests/ch02_b_onplay_simple.rs`
  - `ch02_cards_reachable_via_default_registry` — B003 が既定レジストリに MinorImprovement・
    `LeftNeighborHand` として到達可能。
  - `b003_normal_pay_2_food_play_occupation`（契約 `B003-normal`）— 食料2の支払いと選ばれた職業のプレイ。
  - `b003_pass_when_no_food`（契約 `B003-pass`）— パス分岐で選ばれた職業が左隣の手札に到達する。
  - `b003_no_occupation_in_hand_does_nothing` — 職業0枚の境界（食料を消費しない）。
- `tests/card_scenarios/band_e.rs` `e101_blocks_moonshine_occupation_even_with_food_available` —
  前提未達の職業はプレイされず左隣へ渡り、プレイ時は食料がちょうど2減り（5→3）、
  B003 自体も左隣の手札へ渡ることを固定。
- `tests/c144_reed_roof_renovator.rs` — B003 の決定論抽選で先頭に来る ID として周辺を固定。

## PR #908 の B003 関連差分を持ち込まない理由

1. **定義が同一** — #908 の `src/cards/band_b.rs` にある B003 定義（小進歩・コストなし・0点・
   `OnPlayDrawPlayOrPassOccupation { food_cost: 2 }`・`LeftNeighborHand`）は main と同一で、
   移植しても差分が生じない（ファイル単位差分の取得で B003 行の変更を確認）。
2. **B003 に言及する差分はいずれも B003 の定義・発動条件・対象範囲・コストを変えない** —
   #908 の差分で B003 に言及するのは次の2つのみ。
   - `src/cards/band_c.rs` の C127 境界テスト
     `c127_boundary_legality_hints_policy_fees_and_a003_b003_play` — C127（main 未実装）を A003/B003 で
     プレイする設定で、B003 の決定論抽選（C127 が先頭に来るよう `Z_` プレフィックスで ID を並べる）と
     支払い（B003 手数料2食料 ＋ C127 のラウンド依存個別コスト）を検証する **C127 側**のテスト。
     C127 の切り分け範囲であり、B003 の契約は上記の main 側テストで充足している。
   - `src/cards/mod.rs` のコメント1行（A003/B003 を語彙の例として挙げるのみ）。
3. **#908 の個別コスト事前判定は C127 切り分けの論点** — #908 の `handle_moonshine` は
   `on_play_individual_food_cost`（main 未存在）で「手数料＋個別コスト」を事前加算し、不足なら pass する。
   main は2食料の支払い後、選ばれた職業の on-play 効果を通常プレイ同様に適用するため、
   個別コストが on_play 効果として走るカード（C127 愛人など）では支払い順序の判定差が生じうる。
   しかし C127 は main 未実装（`implementation_status: not_started`）で、この差が動くのは C127 の
   切り分け範囲。現在の main で実装済みの職業に on_play の**強制食料**支払いは存在せず
   （`on_play` の `spend_resource` を持つ実装済み職業 B149 は木材2）、B003 の印刷本文照合には影響しない。
4. **保護対象のテストは持ち込まない** — #908 の章立てテストは保護対象 `tests/` 配下にあり、
   main に存在しない語彙（`on_play_individual_food_cost` 等）を前提にした assert を含む。
   B003 の対象条件は上記の main 側テストで既に固定されている。

## 曖昧さとその取り扱い（典拠）

- **「職業コストとして食料2」の読み方** — 2食料が選ばれた職業の個別 `play.cost` を**置換**する読み
  （「職業コストとして…払って」＝その支払いが職業コストである）を採る。main の
  `handle_moonshine` は2食料のみを払い、`on_play.rs` のコメントに「公式典拠の曖昧さ」として
  記録済み。加算読（手数料2＋個別コスト）は #908 側の C127 テストに現れる読みで、
  上記の理由から B003 の範囲では採らない。
- **無作為抽選の決定論化** — 印刷本文は「無作為に選ぶ」（仕様 `decision_owner: random`）だが、
  行動列からの完全再現性（固定シード再現、AGENTS §8）を規格とするため、B003 が既に採用している
  「ID ソートして先頭から取る」決定論ポリシーを維持する。選ばれる職業は常に ID 最小の手札内職業に
  固定される。これは選択方法の-engine 方針であり、発動条件・対象範囲・コストは印刷本文と一致する。
  PR #2403（A003 切り分け）も同じ方針を踏襲している。
- **前提未達・食料不足のときのパス** — 本文は「払って出すか、左隣へ渡す」の二分岐のみを示す。
  支払い要件（食料2・職業の前提）を満たせない場合は唯一の代わりとして左隣へ渡す
  （`tests/card_scenarios/band_e.rs` の E101 ケースで固定）。手札に残す・エラーにはしない。
- **職業0枚のとき** — 本文は抽選元が空の場合を定めていない。効果だけが no-op で、
  B003 自体は通常どおり左隣へ渡る（`b003_no_occupation_in_hand_does_nothing` で固定）。
- **1人ゲームのパス** — 左隣が存在しないため選ばれた職業は手札に残る（`handle_moonshine` の
  `num_players >= 2` ガード）。2/3/4人制のカードであり実戦ではほぼ発生しない境界。
- 典拠（本 PR では一次資料をリポジトリに複製しない）:
  - `data/bga-card-specs/B003.json`（構造化仕様・参照 URL 付き）、
    `data/bga-card-base-ledger.csv` の B003 行（印刷本文の転記、AGENTS §6 の台帳例外）、
    `data/bga-card-tests/B003.json`（`B003-normal` / `B003-pass`）。
  - 2016年改訂版公式ルール（小進歩のプレイ、職業のプレイコストと前提）。
  - BGA アグリコラカード情報 wiki の B003 ページ（<https://agricola.cloudfree.jp/?p=3254>、仕様 JSON の参照元）。

## 記録状態について（本文矛盾ではない）

- 台帳 B003 行と仕様 `B003.json` の `implementation_status` はともに着手時点で `implemented` で一致。
  `review.status` は `bga_checked`・`unresolved_fields: []`（実コードの定義・ハンドラ・テストが存在する）。
- `docs/card-implementation-diff.{json,md}` の B003 行の指摘は `preliminary-says-unimplemented`
  （台帳の一次自動分類 `preliminary` に依存する情報提供指摘）のみで、`hard` 指摘は 0 件。
  この指摘は B002/B005 等の同プールカードと同様で、台帳 `review_status`（`inventory_only`）の
  既存状態に起因する。本切り分けでは記録の書き換えを行わない
  （`implementation_status` の同期は自動スクリプトの担当、AGENTS §3）。
- 補足: `scripts/card_impl_diff.py` の再生成はコミット済み `docs/card-implementation-diff.{json,md}` と
  改行差を除いても一致しない（`code_cards` 522→523 等、**D136** の行が追加になる差のみ）。
  D136 は main に実装済みだが生成レポートが未再生成という main 上の既存ドリフトで、B003 には無関係
  のため本 PR では再生成・コミットしない。

## 検証結果まとめ

ローカルでの rustup/cargo 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねる。
Python ゲートは変更なしのまますべて success:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `python3 -m unittest tests.test_bga_card_review_semantics tests.test_bga_card_spec_cost_gate tests.test_bga_card_spec_bidirectional_tests` — 15 tests OK
- `python3 scripts/card_impl_diff.py --json /tmp/… --markdown /tmp/…` — B003 行は
  `cost_code: []` == `cost_spec: []`・`points 0/0`・`hooks on_play/on_play`・`implemented: true`・
  hard 指摘 0 件（上記の D136 既存ドリフトを除き committed と一致）

本 PR は `docs/**` のみのため `Rust CI` の rustfmt / clippy / nextest 系ジョブは変更パス判定でスキップされ、
`CI required` が成功する構成で走る。実測のチェック名・結論・run URL は PR 本文に記録する。

## スコープ制約

- `.github/workflows/`・`Cargo.toml`・`tests/` は変更しない。新しい artifact は追加しない。
- PR #908 のマージ・クローズは行わない。`atelier:external` ラベルは解除しない
  （同じ PR の他の切り分けが残るため、解除は Atelier 側で行う）。
- 停止条件の確認: カード B003 の切り分け PR（本文に `Part of #908` と B003 を含む open PR）は
  着手時点で存在せず、GitHub Actions の実行中一覧に Hermes と識別できる実行は 0 件
  （`gh gist list` は `Resource not accessible by integration` で失敗し、非公開の Hermes 実行盤の
  running 有無はこのセッションからは直接検証できない。確認可能な範囲で停止理由なし）。
