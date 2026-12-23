# B003 密造酒 (Moonshine) — PR #730 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-20
対象: PR #730「impl(t_92f9a414): プレイ時にアクションを得る（8枚）A013/A027/B001/B088/C016/C095/E094/E097」
（`agricola/t_92f9a414-8`、HEAD `ef175fcf9465e82ba87e4e36c8f5af077569f273`）からの
カード **B003 密造酒 (Moonshine)** の切り分け（1カード = 1PR）。

## 結論

- 着手時点の current main（`2db0f92a16c55ba3c942dc386cbe6e20b79116ca`）は B003 を印刷本文どおりに実装済みであり、
  **発動条件・対象範囲・コストの食い違いは 0 件**。修正差分なし。
- PR #730 の B003 関連差分は B003 の定義・発動条件・対象範囲・コストを変えない（コメント言及のみ）。
  移植すべき実装差分は **0 件**。
- PR #730 本文は E097 の追加プレイの典拠として「B003 密造酒の `handle_moonshine` 方式（ID順先頭・投影経路）の
  確立済み先例」を挙げる。その先例である main 側の B003 自体を本監査で照合し、先例としての整合を確認した。
- 本 PR はコード・データを変更せず、この監査記録のみを追加する。
- 先行記録: `docs/b003-moonshine-split-audit.md`（PR #908 切り分け監査、2026-12-19）。本書は
  current main での再照合と、PR #730 切り分け固有の観点（E097 の先例依存・#730 差分の扱い）を記録する。

## 照合の典拠

- 印刷本文: `data/bga-card-base-ledger.csv` B003 行 `card_text`（AGENTS §6 の台帳例外。
  出典 <https://agricola.cloudfree.jp/?p=3254>、`checked_on: 2026-11-09`）。全文は本書に転記せず、要点の要約のみ記す。
- 構造化仕様: `data/bga-card-specs/B003.json`（`review.status: bga_checked`・`unresolved_fields: []`・
  `implementation_status: implemented`）— 小進歩、`play.cost: []`、前提なし、0点、
  効果 `trigger: on_play` / `pick_random_from_hand`（`pool: occupation`・`sample_size: 1`・
  `then: play_for_2_food_or_pass_left`・`decision_owner: random`・`frequency: once_per_play`・
  `duration: instant`・`conditions: []`）、`post_play.destination: left_neighbor_hand`、2/3/4人可。
- テスト契約: `data/bga-card-tests/B003.json`（`B003-normal` / `B003-pass`）。
- 一般ルール: 2016年改訂版 Lookout 公式ルール（小進歩のプレイ、職業のプレイコストと前提）。一次資料は複製しない（AGENTS §6）。

## 印刷本文との照合（発動条件・対象範囲・コスト）

本文の要点（要約）: 自分の手札の職業カードから1枚を無作為に選び、職業コストとして食料2を払って出すか、
左隣のプレイヤーに渡す。このカード自体は出したあと、前に置かず左隣のプレイヤーの手札に入れる。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `src/cards/band_b.rs` `verified_b_onplay_simple_cards()` の B003（`CardKind::MinorImprovement`・`points: 0`） | 一致 |
| **コスト（プレイ）** | プレイコストなし・前提なし（仕様 `play.cost: []`・`prerequisites: []`、台帳 `cost: none`・`prerequisite: none`） | `cost: vec![]`・前提なし。`b003_cost_zero_pinned`（`tests/ch02_b_onplay_simple.rs`、既定レジストリ経由）が固定 | 一致 |
| **発動条件** | このカードを出したとき（on_play）・条件なし・1回 | `CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 2 }`。`src/card_events/resolve.rs` の on_play ディスパッチ → `handle_on_play_draw_play_or_pass_occupation`。`src/card_events/conditions.rs` は常時 true（成立条件はハンドラ内で解決）。`src/registry.rs` に `EventKind::CardPlayed` 索引と amount 判定（`food_cost`）。`src/card_effect_meta.rs` に `TriggerPhase::Before` / `on_play_draw_play_or_pass_occupation`。`use_limit: None`（プレイごとに1回解決、仕様 `frequency: once_per_play`・`duration: instant`） | 一致 |
| **対象範囲** | 自分の手札の職業カードから1枚 | `handle_moonshine`（`src/card_events/on_play.rs`）が**自分の**手札を `CardKind::Occupation` でフィルタし1枚を選択。職業0枚なら効果だけ no-op（カード自体は左隣へ渡る、`b003_no_occupation_in_hand_does_nothing` で固定） | 一致 |
| **コスト（追加プレイ）** | 職業コストとして食料2を払って出す | `MoonshineDecision::Auto` で `payer_before_card_cost`（職業のプレイ禁止・継続的割引を通常プレイと同じ手順で確認、`OccupationForbidden` なら pass）を通った後 `supply.pay(Good::Food, 2)` のみ。選ばれた職業の個別 `play.cost` は2食料に**置換**され加算されない。`b003_normal_pay_2_food_play_occupation`（2→0）・`e101_blocks_moonshine_occupation_even_with_food_available`（5→3、`tests/card_scenarios/band_e.rs`）が固定。選ばれた職業自身の on-play 効果・人数依存ゲイン・得点は通常プレイ同様に適用 | 一致（曖昧点は下記） |
| パス分岐 | 食料2を払わない／払えない場合、左隣へ渡す | `Auto` で食料不足・前提未達なら pass。`card_zones::hand_to_hand` で `(actor + 1) % num_players` の手札へ（2人以上。1人ゲームでは左隣がいないため手札に残る）。`b003_pass_when_no_food`・E101 ケースで到達性まで固定 | 一致 |
| カード自身の移動 | 前に置かず左隣の手札へ | `post_play: PostPlayDestination::LeftNeighborHand`（post-play 正規経路）。E101 ケースが B003 自体の到達を固定 | 一致 |
| 対象人数 | 2/3/4人可（仕様 `bga.eligibility`、台帳 `eligible_2/3/4: yes`） | `build_default_registry` の `count_independent` 群（`src/cards/mod.rs`）で `verified_b_onplay_simple_cards()` を2/3/4人へ登録。2人用 verified プリセットには入れない（手札依存効果を手なし投影が扱えないための既存方針、プール digest・記録リプレイハッシュ不変） | 一致 |
| 選択方法 | 「無作為に選ぶ」（仕様 `decision_owner: random`） | 決定論ポリシー（ID ソート先頭1枚）。発動条件・対象範囲・コストには影響しない選択方法の engine 方針（下記「曖昧さとその取り扱い」） | 一致（選択のみ決定論化） |

## `main` の B003 実装照合（ファイル単位）

- `src/cards/band_b.rs` — `verified_b_onplay_simple_cards()` に B003 定義（コメントに wiki 典拠 p=3254 付き）。
  バンド章共通の「手なし投影（`cards::play`）では発火しない」注記付き。
- `src/cards/mod.rs` — `CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost }`（enum 定義・ドキュメント）、
  `payer_before_card_cost`（「Moonshine (B003) はこの手順を共有しつつ独自の置換料金を保つ」の注記）、
  定義検証ループ・`count_independent` 登録（2/3/4人）。
- `src/card_events/on_play.rs` — `handle_on_play_draw_play_or_pass_occupation`（dispatcher 経路の Auto）と
  `handle_moonshine`（`MoonshineDecision::{Auto, Pay, Pass}` 共用。`src/card_events.rs` から再エクスポート）。
  決定論抽選・2食料置換支払い・パス移動・境界（職業0枚・1人ゲーム）をすべてここに実装。
- `src/card_events/resolve.rs` — on_play ディスパッチアーム（`player_count` をハンドラへ渡す）。
- `src/card_events/conditions.rs` — 常時 true（効果の成立条件はハンドラ内で解決）。
- `src/registry.rs` — `EventKind::CardPlayed` 索引のグループ登録と amount 判定（`food_cost`）。
- `src/card_effect_meta.rs` — `TriggerPhase::Before` / `on_play_draw_play_or_pass_occupation`。
- `src/policy.rs` — カード優先度ヒューリスティック。
- `src/post_play_destination.rs` — Issue #365 typed 語彙
  `PassCardVocabularySpec::PickRandomOccupationPlayOrPass { food_cost: 2 }`（B003 用）。
- `src/card_zones.rs` — `hand_to_hand`（パス分岐の正規 zone 移動、消滅は fail-closed でエラー）。

## 既存テスト（`tests/` は保護対象のため変更しない）

対象条件（発動条件・対象範囲・コスト）は既存テストで固定済みで、追加のテスト観点は残っていません。

- `tests/ch02_b_onplay_simple.rs`
  - `b003_normal_pay_2_food_play_occupation`（契約 `B003-normal`）— **コスト**: 食料ちょうど2の支払いと選ばれた職業のプレイ。
  - `b003_pass_when_no_food`（契約 `B003-pass`）— **パス分岐の対象範囲**: 選ばれた職業が左隣の手札に到達する。
  - `b003_no_occupation_in_hand_does_nothing` — **対象範囲の境界**: 職業0枚なら効果だけ no-op・食料を消費しない。
  - `b003_cost_zero_pinned` — **プレイコスト**: 既定レジストリの B003 が無料であることを固定。
  - `ch02_cards_reachable_via_default_registry` — **発動条件の前提**: B003 が既定レジストリに到達可能。
- `tests/card_scenarios/band_e.rs` `e101_blocks_moonshine_occupation_even_with_food_available` —
  **発動条件（前提ゲート）とコスト**: 前提未達の職業はプレイされず左隣へ渡る。プレイ時は食料がちょうど2減り（5→3）、
  B003 自体も左隣の手札へ渡る。
- `tests/e101_blighter.rs` `moonshine_pays_for_blighter_at_the_current_round_and_passes_if_blocked` —
  契約 `MoonshineDecision::{Pay, Pass}` の明示分岐（`handle_moonshine` 直呼び出し）。
- `tests/c144_reed_roof_renovator.rs` `moonshine_plays_the_occupation_with_the_same_player_count_bonus` —
  決定論抽選と人数依存ゲインの適用（追加プレイの通常プレイ同様の扱い）。
- `tests/d095_site_manager.rs` / `tests/d152_patron.rs` / `tests/d049_bookshelf.rs` / `tests/e098_prodigy.rs` —
  追加プレイされる職業に対する継続効果・割引・得点の相互作用（`payer_before_card_cost` 経由のコスト確認を含む）。

## PR #730 の B003 関連差分を持ち込まない理由

1. **B003 の定義・発動条件・対象範囲・コストを変更する差分は 0 件** — ファイル単位の差分取得
   （`gh api repos/cueikusuta/agricola-re-ai/pulls/730/files` ページング）で B003 の定義がある
   `src/cards/band_b.rs` の変更は B134/B001/B088/B066 周りのみ（B003 行は無変更）。
2. **B003 に言及する差分はコメントのみ** —
   - `src/cards/mod.rs` の E097 `OnPlayBeneficiaryPlays` ドキュメントコメント
     （追加プレイの決定論抽選・投影適用が `handle_moonshine` と同じであることの記述）。
   - `src/card_zones.rs` の `card_passes_left` ドキュメントコメント
     （post-play で左隣へ渡るカードの例として B002/B003/B005/B008/B009 を列挙）。
   いずれも実行時挙動を変えず、B003 の本文照合に影響しない。
3. **E097 の先例依存は main 側で充足** — #730 の E097 追加プレイが「B003 の `handle_moonshine` 方式
   （ID順先頭・投影経路）」を先例として参照する場合も、参照先は main の `handle_moonshine` であり、
   本監査で印刷本文どおりと確認済み。#730 側に B003 の再実装・移植は存在しない。

## 曖昧さとその取り扱い（典拠）

- **「職業コストとして食料2」の読み方** — 2食料が選ばれた職業の個別 `play.cost` を**置換**する読み
  （「職業コストとして…払って」＝その支払いが職業コストである）を採る。main の `handle_moonshine` は
  2食料のみを払い、`src/card_events/on_play.rs` のコメントに「公式典拠の曖昧さ」として記録済み。
  置換読は PR #908 切り分け監査（`docs/b003-moonshine-split-audit.md`）と同じで、本監査でも変更しない。
- **無作為抽選の決定論化** — 印刷本文は「無作為に選ぶ」（仕様 `decision_owner: random`）だが、
  行動列からの完全再現性（固定シード再現、AGENTS §8）を規格とするため、「ID ソートして先頭から取る」
  決定論ポリシーを維持する（A003 と同じ方針）。これは選択方法の engine 方針であり、
  発動条件・対象範囲・コストは印刷本文と一致するため修正対象にしない。
- **前提未達・食料不足のときのパス** — 本文は「払って出すか、左隣へ渡す」の二分岐のみを示す。
  支払い要件（食料2・職業のプレイ禁止）を満たせない場合は唯一の代わりとして左隣へ渡す
  （E101 ケースで固定）。手札に残す・エラーにはしない。
- **職業0枚のとき** — 本文は抽選元が空の場合を定めていない。効果だけが no-op で、
  B003 自体は通常どおり左隣へ渡る（`b003_no_occupation_in_hand_does_nothing` で固定）。
- **1人ゲームのパス** — 左隣が存在しないため選ばれた職業は手札に残る（`handle_moonshine` の
  `num_players >= 2` ガード）。2/3/4人制のカードであり実戦ではほぼ発生しない境界。
- 典拠（一次資料はリポジトリに複製しない）:
  - `data/bga-card-specs/B003.json`（構造化仕様・参照 URL 付き）、
    `data/bga-card-base-ledger.csv` の B003 行（印刷本文の転記、AGENTS §6 の台帳例外）、
    `data/bga-card-tests/B003.json`（`B003-normal` / `B003-pass`）。
  - 2016年改訂版公式ルール（小進歩のプレイ、職業のプレイコストと前提）。
  - BGA アグリコラカード情報 wiki の B003 ページ（<https://agricola.cloudfree.jp/?p=3254>、仕様 JSON の参照元）。

## 記録状態について（本文矛盾ではない）

- `scripts/card_spec_diff.py B003` の差分は `review_status: ledger="inventory_only" vs spec="bga_checked"`
  の1件のみ。コスト（`none`/`[]`）・前提（`none`/`[]`）・点数（0/0）・post_play（`left_neighbor_hand`）は一致。
  これは台帳と仕様の記録状態の差であり、発動条件・対象範囲・コストの食い違いではない。
  本切り分けでは記録の書き換えを行わない（`implementation_status` の同期は自動スクリプトの担当、AGENTS §3）。
- 台帳 B003 行と仕様 `B003.json` の `implementation_status` はともに着手時点で `implemented` で一致。
  `review.status` は `bga_checked`・`unresolved_fields: []`。
- `docs/card-implementation-diff.json` の B003 行は `implemented: true`、`cost_code: [] == cost_spec: []`、
  `points 0/0`、`hooks on_play/on_play`、`registered_pools: ["verified_b_onplay_simple_cards"]`。
  指摘は `preliminary-says-unimplemented`（台帳 `review_status: inventory_only` に依存する情報提供指摘）のみで、
  `hard` 指摘は 0 件。B002/B005 等の同プールカードと同じ既存状態で、本切り分けでは触れない。

## 検証結果まとめ

ローカルでの rustup/cargo 導入・実行は禁止のため、Rust 系ゲートは GitHub Actions に委ねる。
Python ゲートは変更なしのまますべて success（2026-12-20 実行）:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/check_bga_card_status_consistency.py` — `errors: []`
- `python3 scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `python3 tests/test_bga_card_review_semantics.py` — OK
- `python3 tests/test_bga_card_spec_cost_gate.py` — OK
- `python3 -m unittest tests.test_bga_card_spec_bidirectional_tests` — 3 tests OK

本 PR は `docs/**` のみのため `Rust CI`（`ci.yml`）の rustfmt / clippy / nextest 系ジョブは変更パス判定でスキップされ、
`CI required` が成功する構成で走る。実測のチェック名・結論・run URL は PR 本文に記録する。

## スコープ制約

- `.github/workflows/`・`Cargo.toml`・`tests/` は変更しない。新しい artifact は追加しない。
- PR #730 のマージ・クローズは行わない。`atelier:external` ラベルは解除しない
  （同じ PR の他の切り分けが残るため、解除は Atelier 側で行う）。
- 停止条件の確認: カード B003 の切り分け PR（本文に `Part of #730` と B003 を含む open PR）は着手時点で存在せず、
  GitHub Actions の実行中一覧に Hermes と識別できる実行は 0 件（確認可能な範囲で停止理由なし）。
