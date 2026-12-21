# A125（聖職者 / Priest）シナリオテスト監査

監査対象: 現在の `main`（基点 `134baef`）のカード定義・仕様JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A125 行の転記（「このカードを出したときにちょうど2部屋のレンガの家に住んでいれば、すぐにレンガ3、葦2、石材2を得る。」）を正とし、`data/bga-card-specs/A125.json` と照合した。仕様 `bga.references` の BGA カードページ（agricola.cloudfree.jp ?p=3300）は第三者資料であり、一次典拠とは主張しない。

## 結論

- 印刷本文と仕様・実装定義の食い違いは **0 件**。定義の修正は行っていない。
- 既存テストが広く固定している一方、「石の家」「部屋1」の境界、所有者限定のスコープ、「コストなし＝何も支払わない」の契約、プレイ時点のみの判定（遡及・再評価なし）が未検証だった。本 PR ではこれらを実動シナリオとして `src/card_events/a125_priest_scenario_tests.rs` に追加した（`tests/` は保護対象のため `src/` 配置。先例: A067 の `src/card_events/a067_corn_scoop_tests.rs`、A095 の `src/card_events/a095_angler_scenario_tests.rs`）。
- 契約JSON（`data/bga-card-tests/A125.json`）は作成しない。A125 は `scripts/validate_bga_card_specs.py` / `scripts/build_bga_card_specs.py` の `rust_scenario_migrated_cards()` が `tests/card_scenarios/band_*.rs` の `fn a125_` で認定する「Rustシナリオ移行済み」カードであり、仕様の `test_case_ids`（`A125-normal` / `A125-not-triggered`）は移行後の実動テストで担保される（`validate_bga_card_specs.py` の `load_rust_scenario_cards()` 経由で `errors: []`）。また A125 はビルダー `CARDS` 表に含まれないため再生成対象外。

## 印刷本文との照合

| 項目 | 印刷本文・仕様 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/presets.rs` の `verified_immediate_resource_cards` 内 A125 定義） | 一致 |
| プレイコスト・前提 | なし・なし | `cost: []`・前提効果なし（仕様 `play.cost` / `play.prerequisites` も空、台帳 `cost=none` / `prerequisite=none`） | 一致 |
| 発動条件 | 「ちょうど2部屋のレンガの家」に住んでいること（部屋数ちょうど2・家材レンガの conjunction） | `CardEffect::OnPlayGainIfHouse { house: House::Clay, rooms: 2, ... }` ×3。ハンドラは `player.house == Clay && player.rooms() == 2` を同時判定（`src/card_events/on_play.rs`、旧経路 `src/cards/mod.rs` / `src/card_events/legacy.rs` も同じ条件） | 一致 |
| 付与内容 | レンガ3・葦2・石材2 を即時に獲得 | 同効果の3ステップ（clay 3 / reed 2 / stone 2、`target: owner`） | 一致 |
| タイミング・頻度 | 「出したときに」「すぐに」＝プレイ時の1回のみ | 仕様 `trigger: on_play` / `frequency: once_per_play` / `duration: instant` / `snapshot: after_event` / `decision_owner: none`。カードは手札→場へ移動し、以後再評価されない | 一致 |
| 対象 | カードを出した本人の家 | ハンドラはプレイしたプレイヤー（`ctx.player`）の家だけを参照 | 一致 |
| 収録状況 | 2〜4人・BGA 実装あり | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。台帳 `implementation_status: implemented` | 一致 |

`python3 scripts/card_spec_diff.py A125` の差分は `review_status`（台帳 `inventory_only` / 仕様 `bga_checked`）の1件のみで、効果・コスト・前提・本文の差分はない。

## 既存テストの根拠（変更していない）

### 発動条件を満たす場合／満たさない場合・対象範囲の境界

- `tests/card_scenarios/band_a.rs::a125_clay_two_rooms_vs_three_rooms_and_wood_house`（保護対象）— 実エンジン経由で、レンガ家・2部屋なら +3/+2/+2、レンガ家・3部屋なら0、木の家・2部屋なら0。
- `src/cards/presets.rs::a125_three_goods_only_in_two_room_clay_home` — 旧 `play` 経路で、レンガ家なら (3,2,2)、木の家なら (0,0,0)。
- `src/engine/audit_p2_1_exhaustive_tests.rs` の A125 ケース — 定義レベルでレンガ家ならレンガ獲得を固定。

### コスト・プレイ経路

- 上記いずれのテストも A125 を「コストなし・前提なしの職業」として Lessons からプレイできることを暗黙に通している（台帳 `cost=none`、仕様 `play.cost: []`）。

## 不足していた範囲と追加したテスト

`src/card_events/a125_priest_scenario_tests.rs`（新規。`src/card_events.rs` に `#[cfg(test)] mod` 登録のみで接続）に次の6件を追加した。すべて実ゲーム（`Game::with_cards_and_hands_with_start_player` + `Game::apply`）を駆動する。

| テスト | カテゴリ | 確認内容 |
| --- | --- | --- |
| `a125_definition_matches_the_printed_card_and_spec` | 定義・仕様のピン留め | 職業・コストなし・0点・場行き、効果は `OnPlayGainIfHouse`（レンガ家×2部屋→clay3/reed2/stone2）の3件のみ。仕様JSON側でも `on_play` / `house_is: clay` / `room_count: 2` / `once_per_play` / `after_event` / `decision_owner: none` を固定 |
| `a125_grants_the_three_goods_immediately_in_a_two_room_clay_house` | 発動条件を満たす場合＋タイミング | レンガ家・2部屋でプレイすると、プレイアクションの解決中に (3,2,2) が入る（決定なし・カードは場へ）。以後の相手アクションでも二重・遅延の付与がない |
| `a125_trigger_boundaries_are_clay_house_with_exactly_two_rooms` | 発動条件を満たさない場合＋対象範囲の境界 | 表形式で (レンガ,1部屋)=不発（下側境界、合成状態）、(レンガ,2部屋)=発動、(レンガ,3部屋)=不発（合法な上側境界）、(木,2部屋)=不発、(石,2部屋)=不発（既存 coverage に無かった石の家と部屋1） |
| `a125_only_the_player_who_plays_the_card_gains` | 対象範囲 | 両者が条件を満たすレンガ家・2部屋に居ても、カードを出した本人だけが獲得し、隣接プレイヤーの資材は完全に不変 |
| `a125_play_pays_no_cost_and_needs_no_purse` | コストの支払い | 有り金（木材1・レンガ5・葦1・食料2・小麦1・野菜1）でプレイしても支払いは0、増分は正確に +3レンガ/+2葦/+2石材のみ。資材ゼロの手札でもプレイできること（コスト・前提なし） |
| `a125_condition_is_evaluated_at_play_time_and_never_revisited` | タイミングの前後 | 木の家でプレイ→後からレンガへ改築しても付与されない（遡及なし）。逆に付与済みの (3,2,2) は、後から部屋を3つ目に増やしても取り消されない（即時・一回限り） |

## 記録状態の補足（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の A125 行の `implementation_status` は `implemented`（`tested` ではないため、重複着手判定の「テスト済み」には当たらない）。この昇格は一括同期の領域であり、A034／A067／A095 の監査PRと同じ扱いとして本 PRでは台帳・仕様のステータスを変更しない。
- 仕様の `test_case_ids`（`A125-normal` / `A125-not-triggered`）に対応する契約JSONは存在しないが、これは Rustシナリオ移行（上記）に伴う廃止方針どおりで、`validate_bga_card_specs.py` は移行認定により参照を満たす（`errors: []`）。
- `docs/card-implementation-diff.json` の A125 エントリ（`implemented: true`、`files: ["src/cards/presets.rs"]`、`review_status: unverified`、`findings: []`）と本監査の結論は矛盾しない。

## 実施した変更

- `src/card_events/a125_priest_scenario_tests.rs`（新規）— 上記実動シナリオ6件。
- `src/card_events.rs` — テストモジュールの登録（コメント付き）。
- `docs/audit/A125-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。新しい artifact は追加していない。ローカルでは Rust / cargo / rustup を実行していない（GitHub Actions の `Rust CI` で検証する）。非 Rust 検証として `python3 scripts/validate_bga_card_specs.py`、`python3 scripts/check_bga_card_status_consistency.py`、`git diff --check` を実施した。

## 典拠

- `data/bga-card-base-ledger.csv` A125 行（印刷本文の転記。AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `data/bga-card-specs/A125.json`（構造化仕様。参照URL付き）。
- `src/cards/presets.rs` の A125 定義、`src/card_events/on_play.rs` の `handle_on_play_gain_if_house`、`src/card_events/resolve.rs` / `src/card_events/legacy.rs` / `src/cards/mod.rs` の同一条件ディスパッチ。
- 参考（一次典拠ではない）: 仕様JSON `bga.references` が記録する BGA カードページ ?p=3300 と英語一覧ページ（2026-11-09 照合）。
- 曖昧なルール判断は無し（本文・仕様・実装は上表のとおり一致し、未解決フィールドも無い）。
