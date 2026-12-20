# A150（舞台の裏方 / Stagehand）シナリオテストと食い違い修正の監査

監査対象: 現在の `main`（基点 `a8ed56a`、A109 シナリオテスト追加の直後）の A150 カード定義・仕様JSON・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の A150 行 `card_text`（AGENTS §6 の台帳例外による収録）を正として `data/bga-card-specs/A150.json` と照合した（本書へカード原文の全文は転記しない）。仕様 `bga.references` の BGA カードページは第三者資料であり、一次典拠とは主張しない。印刷本文＝`card_text` 側が正しいことは `docs/a-band-a085-a168-selection-2026-12-08.md` §6.1 が BGA カードページを再取得して確認済みで、本監査はその記録に依拠する（本 PR は wiki を再取得していない）。

重複着手の確認: タイトルに A150 と「シナリオ」／「テスト追加」を含む開いている PR は無く、カード台帳でも A150 はテスト済みになっていない（一次分類台帳 `docs/card-catalog-ae-preliminary.csv` は「未実装または未照合」、基盤台帳 `data/bga-card-base-ledger.csv` は `implementation_status: not_started`、仕様 `review.implementation_status: not_started`）。したがって本 PR を新規に作成した。

## 結論

- 印刷本文と仕様・実装定義の食い違いは **1 件（発動スペースと選択肢のセット全体）**。本 PR はテスト追加ではなく**食い違いの修正**として扱い、仕様JSON・契約JSON・実装ハンドラ・ビルダーを印刷本文に揃えた（詳細は次節）。
- 修正後の定義に対して、不足していたシナリオ9件を `src/other_player_interrupt_a150_scenario_tests.rs`（新規）に追加した（`tests/` は保護対象のため変更していない。配置の先例は A109 の `src/card_events/a109_small_trader_scenario_tests.rs` と A095 の `src/card_events/a095_angler_scenario_tests.rs`）。対象は発動条件を満たす場合・満たさない場合・対象範囲の境界・コストの支払い・タイミングの前後（各使用時点の評価と再発）。
- 契約JSONは既存2件のトリガーを修正のうえ6件追加（計8件）し、仕様 `review.test_case_ids` と `scripts/build_bga_card_specs.py` の A150 エントリを同期した（ビルダー再生成と committed スナップショットが一致することを unittest で確認）。
- 台帳・仕様の記録ステータスは変更していない（昇格は一括同期の領域。A034／A067／A095／A128 の監査PRと同じ扱い）。

## 食い違いの内容と修正（本 PR の中心）

印刷本文（台帳 `card_text`）は、他のプレイヤーが累積スペース「小劇場」を使うたびに、所有者が「柵の建設」「厩の建設」「部屋の建設」から1つを選べる、という効果である（要約は自分の言葉による）。`main` の定義はこれと次のように食い違っていた。この食い違いは `docs/a-band-a085-a168-selection-2026-12-08.md` §2・§6.1 と `docs/open-pr-triage-2026-12-04.md` の A150 行（「対象 farmland → traveling_players、選択肢から cultivation を除く」）に既に記録されていた。

| 項目 | 印刷本文（正） | 修正前の `main` | 修正 |
| --- | --- | --- | --- |
| 発動スペース | 累積スペース「小劇場」= `traveling_players` | 仕様 `worker_space_used: farmland`、ハンドラ `space != Space::Farmland` で拒否 | 仕様の条件を `traveling_players` に、ハンドラを `a150_on_other_traveling_players` に改め `Space::TravelingPlayers` のみ受理 |
| 選択肢 | 柵の建設・厩の建設・部屋の建設 | 仕様・ハンドラとも `cultivation`（播種/耕作）を含み、`build_rooms`（部屋の建設）が欠落 | `A150ActionChoice` を `BuildFences` / `BuildStable(cell)` / `BuildRoom` に、仕様の `options` を `fencing` / `build_stables` / `build_rooms` に修正 |

補強の根拠: 小劇場（`TravelingPlayers`）は4人盤面にのみ存在し（`src/rule_invariants.rs` の `available.contains(&Space::TravelingPlayers) == (players == 4)`）、仕様・台帳の `eligible_4=yes / 3=no / 2=no` と整合する。農地トリガーのままではこの4人限定条件と整合しない。同型の誤転記（農地/耕作効果）は隣接カード A149 で既に小劇場/部屋建設へ修正されており（`docs/rule-decisions.md` 2026-12-04 A帯節）、その先例に従った。

修正の範囲:

- `src/other_player_interrupt_t3_ops.rs` — `A150ActionChoice::Sow` を `BuildRoom` に置換、ハンドラを `a150_on_other_traveling_players` に改名のうえトリガーを `Space::TravelingPlayers` に修正、エラーメッセージとドキュメントを更新、隣接の単体テストを修正後の挙動に更新。
- `src/other_player_interrupt_ops.rs` — コードは変更せず、ドキュメントコメントのみ更新（下記の保護テストピン留めのため）。
- `data/bga-card-specs/A150.json` / `data/bga-card-tests/A150.json` / `scripts/build_bga_card_specs.py` — 印刷本文どおりの効果・選択肢・契約ケースに同期（ビルダー再生成）。
- 既存の2つの契約ケース（`A150-normal` / `A150-not-triggered`）もトリガーを `traveling_players` に修正した（農地のままのケースは印刷本文と矛盾するため）。

保護対象の制約で触らなかった点: `tests/other_player_interrupt_ops.rs` が `evaluate_stagehand_interrupt` と `StagehandAction::Cultivation`（およびテスト名の farmland 表記）をピン留めしているため、共有プリミティブの列挙名は変更できない。当該プリミティブはスペース引数を持たず、スペース門は修正済みの t3 ハンドラ側にある。この経緯は `src/other_player_interrupt_ops.rs` のコメントに記録した。列挙名の整理が必要な場合は保護テストの更新を伴うため本 PR の範囲外とする。

## 印刷本文との照合（修正後の定義）

| 項目 | 印刷本文・仕様（修正後） | `main` の実装（修正後） | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/band_a.rs` の A150 定義） | 一致 |
| プレイコスト・前提 | なし・なし | `cost: []`・前提効果なし（仕様 `play.cost` / `play.prerequisites` も空、台帳 `cost=none` / `prerequisite=none`） | 一致 |
| 発動条件 | 他のプレイヤーが累積スペース「小劇場」を使うたびに | ハンドラ `a150_on_other_traveling_players` は `acting_player != owner_seat && space == Space::TravelingPlayers` のみ受理。仕様の `after_worker_space` + `worker_space_used(traveling_players)` + `other_player_only` と対応 | 一致（本 PR で修正） |
| 選択肢 | 柵の建設・厩の建設・部屋の建設から1つ（任意） | `A150ActionChoice::{BuildFences, BuildStable(cell), BuildRoom}`。仕様 `options` は `fencing` / `build_stables` / `build_rooms`、`optional: true` / `decision_owner: owner` どおり拒否時は状態不変 | 一致（本 PR で修正） |
| 厩の支払い | 通常の厩価格（木材2） | `BuildStable` は空きマスを検証のうえ木材2を支払って配置。不足時は配置前に拒否し1木材も消費しない | 一致（シナリオで固定） |
| 頻度 | 使うたび | `use_limit: None`・仕様 `frequency: every_use`。回数上限なし（シナリオ `a150_fires_on_each_later_use_paying_at_that_moment` で固定） | 一致 |
| 収録状況 | 4人戦のみ（台帳 `eligible_4=yes`、2/3人 `no`） | 仕様 `bga.eligibility` と一致。小劇場が4人盤面のみであることと整合。プレイ前提は空で、プール判定は `CardPool::new` の `eligibility_at(players)` | 一致 |

## 既存テストの根拠（変更していない）

- `tests/other_player_interrupt_ops.rs::a150_stagehand_grants_sub_action_only_when_other_player_uses_farmland`（保護対象のため変更なし）
  - 所有者本人の使用（`actor_seat == owner_seat`）は `SelfActionNotAllowed` で拒否。
  - 他プレイヤー使用時は選択肢が受理される（`Cultivation` / `BuildStables` を確認。列挙名は上記のピン留めのため据え置き）。
  - この関数はスペース引数を持たないため、スペース門は t3 ハンドラのシナリオが固定する。
- `src/other_player_interrupt_t3_ops.rs::a150_stagehand_builds_stable_on_other_traveling_players` — 修正後のトリガー（小劇場）で厩1基が木材2に引き換わる基本形（本 PR で農地版から更新）。
- `tests/unified_deal_pool.rs::unwired_tier_three_cards_remain_in_the_registry_without_being_dealt` — A150 がレジストリに存続し4人でのみ資格が `Yes` であること（本 PR はこれを変更しない）。
- `scripts/card_spec_diff.py A150` — 効果・コスト・前提・本文の構造差分は `review_status`（台帳 `inventory_only` vs 仕様 `bga_checked`）の既存1件のみ。

## 不足していた範囲と追加したシナリオ

`src/other_player_interrupt_a150_scenario_tests.rs`（新規。`src/lib.rs` に `#[cfg(test)] mod` 登録のみで接続）:

| テスト | 確認内容（対応する契約ケース） |
| --- | --- |
| `a150_definition_matches_the_structured_spec` | 定義と仕様JSONの突合: 職業・コストなし・0点・単一の `OtherPlayerInterruptCard(A150Stagehand)` 効果・`played_area`。仕様側の `traveling_players` / `other_player_only` / 選択肢3種 / `optional` / `every_use` / `decision_owner` / eligibility 4=yes・3=no・2=no を固定 |
| `a150_fires_when_another_player_uses_traveling_players` | 発動条件を満たす場合（`A150-normal`）: 他プレイヤーの小劇場使用で厩を1基、木材2の支払いとともに配置 |
| `a150_does_not_fire_when_the_owner_uses_traveling_players_itself` | 発動条件を満たさない場合（`A150-not-triggered`）: 所有者本人の使用は拒否、資源・農場とも不変 |
| `a150_does_not_fire_for_farmland_or_any_other_space` | 対象範囲の境界（`A150-farmland-no-longer-triggers`）: 農地（修正前の誤トリガー）・耕作・森・漁・日雇い労働者では不発、資源不変 |
| `a150_grants_the_fencing_and_room_options_without_a_state_change` | 選択肢の範囲（`A150-printed-options-grant`）: 柵の建設・部屋の建設は「付与されたアクション選択肢」として受理され、支払いも配置も起きない（厩のみが即時解決される設計を固定） |
| `a150_rejects_invalid_stable_targets_without_payment` | 対象範囲の境界: 農場外のマス（`FARM_CELLS`）、部屋マス、既に厩があるマスはいずれも拒否され、拒否は支払いより前で資源不変 |
| `a150_pays_exactly_two_wood_and_refuses_a_short_payment` | コストの支払い（`A150-insufficient-wood`）: 木材2で成功・木材1と0では全体拒否で1木材も消費しない（原子性） |
| `a150_fires_on_each_later_use_paying_at_that_moment` | タイミングの前後（`A150-every-use-repeat`）: 使うたびに再発し、各使用時点で木材2ずつ支払う（1回限りでない） |
| `a150_evaluates_the_target_against_the_state_at_each_trigger` | タイミングの前後（`A150-state-at-each-use`）: `snapshot: after_event` どおり各使用時点の農場状態で対象を評価し、初回に厩を入れたマスは2回目に拒否されて支払いも起きず、空きマスなら2回目も成功 |

契約JSON（`data/bga-card-tests/A150.json`）は上記に対応する8件（既存2件のトリガー修正 + 新規6件）で、仕様 `review.test_case_ids` とビルダーの A150 エントリと完全一致する。

「タイミングの前後」の限界: カードプレイの前後（プレイ前は発火しない・プレイ直後は発火しない）は、このハンドラがカードのプレイ状態を受け取らない未配線ヘルパであるため対局レベルでは表現できない。代わりに、定義がプレイ時に即時ステップを持たないことを1枚目で固定し、残りを「各使用時点」のタイミング（再発・時点評価）で固定している。対局全体での前後関係は配線（下節）のIssueで扱う。

## 実装の接続状態（本文矛盾ではない）

`src/registry.rs` の `has_unwired_gameplay_effect` は `OtherPlayerInterruptCard` を「live event dispatch から呼ばれないヘルパ」として分類しており、A150 は現状 `CardPool` に入らない（既知の追跡状態であり、本 PR はこれを変更しない）。`dispatch.rs` で即時に配線されているのは同じ効果クラスの A142 のみで、A150 の「任意の決定 + サブアクション解決（柵・部屋）」を伴う実動配線は決定キュー等の新機構を要するため、本 PR の範囲外とした。したがって本 PR のシナリオは**実装済み定義（`CardDefinition` とそれが指すハンドラ）**に対して付けており、対局中のエンジン全体シナリオを主張しない。配線が必要になった場合は新規Issueとして切り出す（本 PR の作業自体は新機構を要さず1PRに収まる）。

柵・部屋の選択肢が即時解決されない点も同じ配線課題に属する（厩のみが通常価格2木材で即時解決される）。付与された「部屋の建設」アクションの建設枚数などはカード固有の記載が無く通常アクションのルールに従うものであり、仕様フィールドの未解決（`review.unresolved_fields`）とはしていない。トリガー・選択肢・任意性・頻度・4人限定は印刷本文で確定済みで、`unresolved_fields` は空のまま `bga_checked` を維持する。

## 記録状態の補足（本文矛盾ではない）

- 台帳 `data/bga-card-base-ledger.csv` の A150 行と仕様JSONの `implementation_status` はともに `not_started`。実コード上の定義と `a150_*` の owning テストが存在するため、ステータス整合スクリプトの判定は支持されるが、記録の昇格は一括同期の領域のため本 PR では変更しない（A034／A067／A095／A128 と同じ扱い）。
- 仕様の `checked_on`（2026-11-09）は本 PR で再取得していないため変更せず、修正の出典（台帳 `card_text` と `docs/a-band-a085-a168-selection-2026-12-08.md` §6.1 の BGA 再取得記録、2026-12-20 の是正）は `review.notes` に記録した。
- `scripts/card_spec_diff.py A150` の差分は `review_status` の1件のみ（上記のとおり既存差）。

## 実施した変更

- `src/other_player_interrupt_a150_scenario_tests.rs`（新規）— 上記の実動シナリオ9件。
- `src/other_player_interrupt_t3_ops.rs` — 食い違いの修正（トリガー・選択肢・ハンドラ名・単体テスト更新）。
- `src/other_player_interrupt_ops.rs` — ドキュメントコメントのみ（共有プリミティブの経緯を記録）。
- `src/lib.rs` — テストモジュールの登録（2行のみ）。
- `data/bga-card-tests/A150.json` — 既存2件のトリガー修正 + 契約ケース6件の追加（ビルダー再生成）。
- `data/bga-card-specs/A150.json` — 効果のトリガー・選択肢の修正、効果 notes、`review.test_case_ids` 8件、`review.notes` の更新（ビルダー再生成）。
- `scripts/build_bga_card_specs.py` — A150 エントリの effects / notes / tests を同じ内容に同期（committed スナップショットとの一致を維持）。
- `docs/rule-decisions.md` — 本是正の決定記録を追記。
- `docs/audit/A150-scenario-coverage-2026-12-20.md`（本書）。

保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。新しい artifact は追加していない。ローカルでは rustup / cargo / rustc を導入・実行していない（Rust 検証は GitHub Actions の `Rust CI` で行う）。非 Rust 検証として次を実施する（実行結果は PR 本文に記録）。

- `python3 -m json.tool`（両JSON）
- `python3 scripts/validate_bga_card_specs.py`
- `python3 scripts/check_bga_card_status_consistency.py`
- `python3 -m unittest tests.test_bga_card_specs_builder`
- `python3 -m unittest tests.test_bga_card_spec_bidirectional_tests`
- `python3 -m unittest tests.test_bga_card_vocabulary`
- `python3 scripts/card_spec_diff.py A150`
- `python3 scripts/card_verification_blockers.py`
- `python3 scripts/audit_card_reachability.py --check`
- `python3 scripts/check_player_model_growth.py --strict`
- `python3 scripts/validate_card_catalog.py`
- `python3 scripts/run_script_tests.py`（`scripts/` 変更に伴う Script test suites 相当）
- `git diff --check`

補足: `run_script_tests.py` 実行後、CRLF 改行の `data/bga-card-specs/A001.json` / `A002.json` が LF 化されて作業ツリーが汚れることを確認した場合、これは本 PR 以前からのテスト実行の副作用であり（構造的内容は `HEAD` と完全一致）、作業ツリーから破棄して本 PR の差分に含めない。

## 典拠

- `data/bga-card-base-ledger.csv` A150 行（印刷本文の転記。AGENTS §6 の台帳例外を利用し、本書へカード原文の全文は転記しない）。
- `docs/a-band-a085-a168-selection-2026-12-08.md` §2・§6.1（BGA カードページ再取得で `card_text` 側が正しいことの確認、2026-12-08）と `docs/open-pr-triage-2026-12-04.md` の A150 行（farmland → traveling_players、選択肢から cultivation を除く、の是正記録）。
- `docs/rule-decisions.md`（A149 の同型誤転記修正の先例、2026-12-04 A帯節）と本 PR が追記する A150 節。
- `data/bga-card-specs/A150.json`（構造化仕様。参照URL付き）と `data/bga-card-tests/A150.json`（契約ケース）。
- `src/cards/band_a.rs` の A150 定義、`src/other_player_interrupt_t3_ops.rs::a150_on_other_traveling_players`（実ハンドラ）、`src/model/board_types.rs`（`Space::TravelingPlayers`）、`src/rule_invariants.rs`（小劇場の4人盤面限定）、`src/space_accum.rs`（`traveling_players` / `small_theater` の同一語彙）。
- 参考（一次典拠ではない）: 仕様JSON `bga.references` が記録する BGA カードページ（2026-11-09 照合）。
- 曖昧なルール判断: 発動・選択肢・任意性・頻度・4人限定は印刷本文で確定。柵・部屋のサブアクション解決は配線課題として上記のとおり記録（`unresolved_fields` は空を維持）。
