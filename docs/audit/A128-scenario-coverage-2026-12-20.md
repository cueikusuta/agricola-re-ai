# A128（岸辺の建築士 / Riparian Builder）シナリオテスト監査

監査対象: 現在の `main`（基点 `134baef`、A095 シナリオテスト追加の直後）の A128 カード定義・仕様JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A128 行転記を正として `data/bga-card-specs/A128.json` と照合した（AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。仕様 `bga.references` の BGA カードページは第三者資料であり、一次典拠とは主張しない。

重複着手の確認: タイトルに A128 と「シナリオ」／「テスト追加」を含む開いている PR は無く、カード台帳でも A128 はテスト済みになっていない（台帳 `implementation_status: not_started`、仕様 `review.implementation_status: not_started`）。したがって本 PR を新規に作成した。

## 結論

- 印刷本文と仕様・実装定義の食い違いは **0 件**。定義の修正は行っていない。
- 既存テストは「レンガ家の成功」「共有コスト表のレンガ／石材」「所有者本人使用の拒否」までしか押さえていなかった。不足していた「石材家の成功」「木材家の非割引」「他スペースでの不発」「建築サイトの境界」「支払いの原子性」「使うたびの再発とその時点の価格」を、`src/other_player_interrupt_a128_scenario_tests.rs`（新規）に11件のシナリオとして追加した（`tests/` は保護対象のため変更していない。配置の先例は A095 の `src/card_events/a095_angler_scenario_tests.rs`）。
- 契約JSONに5件のケースを追加し、仕様の `test_case_ids` と `scripts/build_bga_card_specs.py` の A128 エントリを同期した（ビルダー再生成と committed スナップショットが一致することを unittest で確認）。
- 台帳・仕様の記録ステータスは変更していない（昇格は一括同期の領域。A034／A067／A095 の監査PRと同じ扱い）。

## 印刷本文との照合

| 項目 | 印刷本文・仕様 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/band_a.rs` の A128 定義） | 一致 |
| プレイコスト・前提 | なし・なし | `cost: []`・前提効果なし（仕様 `play.cost` / `play.prerequisites` も空、台帳 `cost=none` / `prerequisite=none`） | 一致 |
| 発動条件 | 他のプレイヤーが累積スペース「葦原」を使うたびに | ハンドラ `a128_build_discounted_room` は `acting_player != owner_seat && space == Space::ReedBank` のみ受理し、それ以外は状態を変えず拒否。仕様の `after_worker_space` + `worker_space_used(reed_bank)` + `other_player_only` と対応 | 一致 |
| 対象範囲 | 1部屋建設できる（任意） | 所有者の農場から正方向に隣接する空きマスを選び `Tile::Room` を1枚だけ配置（stable・囲い込み中のマスは除外）。仕様 `optional: true` / `decision_owner: owner` どおり、不発・拒否時は何も起きない | 一致 |
| 割引 | レンガ／石の部屋ならレンガ1・石材2安くなる | 通常部屋費は素材5 + 葦2（`src/engine/construction.rs` の `room_build_cost` 既定値5、`persistent_effects` の葦既定2）。ハンドラはレンガ家4 + 葦2（−1）、石の家3 + 葦2（−2）、木の家は5 + 葦2（割引なし） | 一致 |
| 頻度 | 使うたび | `use_limit: None`・仕様 `frequency: every_use`。回数上限なし（シナリオ `a128_builds_one_room_on_each_later_use_at_the_price_of_that_moment` で固定） | 一致 |
| 収録状況 | 2人局不適用（台帳 `eligible_2=no`、基準 `consul_dirigens_rule`） | 仕様 `bga.eligibility.2 = "no"`、プレイ前提は仕様・定義ともに空。プールは `CardPool::new` が `eligibility_at(players)` で人数を判定（デッキ構築規則であってカード本文の前提ではない） | 一致 |

## 既存テストの根拠（変更していない）

- `tests/other_player_interrupt_ops.rs::a128_riparian_builder_discounts_clay_and_stone_rooms_for_other_player_only`（保護対象のため変更なし）
  - 共有コスト表: レンガ家4 + 葦2、石の家3 + 葦2。
  - 所有者本人の使用（`actor_seat == owner_seat`）は `SelfActionNotAllowed` で拒否、支払いも行われない。
  - 他プレイヤー使用時に石の家3 + 葦2 が引かれる。
- `src/other_player_interrupt_t3_ops.rs::a128_shore_architect_builds_discounted_clay_room_on_other_reed_bank`
  - レンガ家の成功:4レンガ + 2葦の支払い、農場に部屋が1枚増えたこと。
- `scripts/card_spec_diff.py A128` — 効果・コスト・前提・本文の差分は0件（`review_status` の台帳 `inventory_only` vs 仕様 `bga_checked` の1件のみで、本PR以前からの既存差）。

## 不足していた範囲と追加したシナリオ

`src/other_player_interrupt_a128_scenario_tests.rs`（新規。`src/lib.rs` に `#[cfg(test)] mod` 登録のみで接続）:

| テスト | 確認内容（対応する契約ケース） |
| --- | --- |
| `a128_definition_matches_the_structured_spec` | 定義と仕様JSONの突合: 職業・コストなし・0点・前提なし・単一の `OtherPlayerInterruptCard(A128ShoreArchitect)` 効果・`played_area`。仕様側の `after_worker_space` / `reed_bank` / `other_player_only` / `build_room_with_discount`(clay1, stone2) / `optional` / `every_use` / `decision_owner` / `eligibility.2=no` を固定 |
| `a128_fires_for_a_clay_house_when_another_player_uses_reed_bank` | 発動条件を満たす場合（`A128-normal`）: レンガ家で4レンガ + 2葦を支払い、部屋が1枚増える |
| `a128_stone_house_pays_three_stone_with_the_two_stone_discount` | 石の家の割引境界（`A128-stone-discount`）: 3石材 + 2葦（−2） |
| `a128_wood_house_pays_the_full_price_without_a_discount` | 割引の対象範囲の境界（`A128-wood-no-discount`）: 4木材では拒否、5木材 + 2葦で成功（本文の割引はレンガ／石のみ） |
| `a128_does_not_fire_when_the_owner_uses_reed_bank_itself` | 発動条件を満たさない場合（`A128-not-triggered`）: 所有者本人の葦原使用は拒否、資源・農場とも不変 |
| `a128_does_not_fire_for_any_space_other_than_reed_bank` | 対象範囲の境界: 森・畑作・日雇い労働者では不発、資源不変 |
| `a128_requires_an_orthogonally_adjacent_empty_site_and_pays_nothing_without_one` | 建築サイトの境界（`A128-boundary-no-site`）: 部屋が1つも無い農場、および隣接空きマスが全てstableで塞がった農場では失敗し、**配置前に支払いが生じない**（部屋と資源がともに不変） |
| `a128_skips_stable_and_pasture_blocked_sites_and_still_builds` | 対象範囲の境界: stable のマスと囲い込み中のマスは建築サイトから除外され、次の有効マス（cell 10）に配置される |
| `a128_payment_is_atomic_when_one_resource_is_missing` | コストの支払い（`A128-insufficient-resource`）: 葦1不足・レンガ1不足・石材1不足のいずれでも全体を拒否し、1資源も減らない（部分支払いなし） |
| `a128_builds_one_room_on_each_later_use_at_the_price_of_that_moment` | タイミングの前後と頻度（`A128-every-use-repeat`）: 他プレイヤーの1回ごとに部屋が1枚ずつ増え（`every_use`、1回限りでない）、割引は発動時点の家に評価される（レンガ家で支払った後、家を石に改築してからの次回使用では3石材） |
| `a128_shared_cost_table_keeps_wood_at_full_price_and_refuses_short_payments` | 共有コスト表（`src/other_player_interrupt_ops.rs`）の木材分支きと、束ね支払いの原子性（葦1不足でレンガも減らない）。レンガ／石材の表は保護済み `tests/other_player_interrupt_ops.rs` が既に固定 |

契約JSON（`data/bga-card-tests/A128.json`）に次の5件を追加し、仕様 `review.test_case_ids` とビルダーの A128 エントリを同じ5件に同期した:

- `A128-stone-discount` — 石の家の割引（石材3 + 葦2）
- `A128-wood-no-discount` — 木材は割引なし（5木材 + 葦2）
- `A128-boundary-no-site` — 隣接空きマス欠如で不発・非支払い
- `A128-insufficient-resource` — 資源不足で全体拒否・非支払い
- `A128-every-use-repeat` — 使用ごとに1部屋、発動時点の家による価格

## 実装の接続状態（本文矛盾ではない）

`src/registry.rs` の `has_unwired_gameplay_effect` は `OtherPlayerInterruptCard` を「live event dispatch から呼ばれないヘルパ」として分類しており、A128 は現状 `CardPool` に入らない（既知の追跡状態であり、本PRはこれを変更しない）。`dispatch.rs` で即時に配線されているのは同じ効果クラスの A142 のみで、A128 の「任意の決定 + 部屋建設サイト解決」を伴う実動配線は決定キュー等の新機構を要するため、本PR の範囲外とした。したがって本PR のシナリオは**実装済み定義（`CardDefinition` とそれが指すハンドラ）**に対して付けており、対局中のエンジン全体シナリオを主張しない。配線が必要になった場合は新規Issueとして切り出す（本PR の作業自体は新機構を要さず1PRに収まる）。

## 記録状態の補足（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の A128 行と仕様JSONの `implementation_status` はともに `not_started`。実コード上の定義と `a128_*` の owning テストが存在するため、ステータス整合スクリプトの判定は支持されるが、記録の昇格は一括同期の領域のため本PRでは変更しない（A034／A067／A095 と同じ扱い）。`scripts/check_bga_card_status_consistency.py` は `disagreements: 0`・`errors: []`。
- `scripts/card_spec_diff.py A128` の差分は `review_status` の1件のみ（上記のとおり既存差）。

## 実施した変更

- `src/other_player_interrupt_a128_scenario_tests.rs`（新規）— 上記の実動シナリオ11件。
- `src/lib.rs` — テストモジュールの登録（2行のみ）。
- `data/bga-card-tests/A128.json` — 契約ケース5件の追加（ビルダー再生成）。
- `data/bga-card-specs/A128.json` — `review.test_case_ids` への5件の追加（同期のみ。効果定義は変更なし、ビルダー再生成）。
- `scripts/build_bga_card_specs.py` — A128 エントリの `tests` に同じ5件（committed スナップショットとの一致を維持）。
- `docs/audit/A128-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。新しい artifact は追加していない。ローカルでは rustup / cargo / rustc を導入・実行していない（Rust 検証は GitHub Actions の `Rust CI` で行う）。非 Rust 検証として次を実施し、いずれも成功:

- `python3 -m json.tool`（両JSON）
- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/check_bga_card_status_consistency.py` — `disagreements: 0`、`errors: []`
- `python3 -m unittest tests.test_bga_card_specs_builder` — 3 tests OK（ビルダー再生成と committed の一致）
- `python3 -m unittest tests.test_bga_card_batch2_timing` — 5 tests OK
- `python3 -m unittest tests.test_player_model_growth tests.test_card_reachability` — 18 tests OK
- `python3 scripts/run_script_tests.py` — 466 tests OK（`scripts/` 変更に伴う Script test suites 相当）
- `python3 scripts/card_spec_diff.py A128`（差分は既存の `review_status` のみ）
- `python3 scripts/card_verification_blockers.py` — `problems: []`
- `python3 scripts/audit_card_reachability.py --check` — exit 0（`conflicts=1` は main と同じ既存値）
- `python3 scripts/check_player_model_growth.py --strict` — allowlist 一致
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `git diff --check` — 成功

補足: `run_script_tests.py` 実行後、CRLF 改行の `data/bga-card-specs/A001.json` / `A002.json` が LF 化されて作業ツリーが汚れることを確認したが、これは本PR以前からのテスト実行の副作用であり（構造的内容は `HEAD` と完全一致）、作業ツリーから破棄して本PR の差分に含めない。

## 典拠

- `data/bga-card-base-ledger.csv` A128 行（印刷本文の転記。AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `data/bga-card-specs/A128.json`（構造化仕様。参照URL付き）と `data/bga-card-tests/A128.json`（契約ケース）。
- `src/cards/band_a.rs` の A128 定義、`src/other_player_interrupt_t3_ops.rs::a128_build_discounted_room`（実ハンドラ）、`src/other_player_interrupt_ops.rs`（共有コスト表）、`src/engine/construction.rs` / `src/persistent_effects.rs`（通常の部屋費 素材5 + 葦2）。
- 参考（一次典拠ではない）: 仕様JSON `bga.references` が記録する BGA カードページ（2026-11-09 照合）。
- 曖昧なルール判断は無し（本文・仕様・実装は上表のとおり一致し、未解決フィールドも無い）。
