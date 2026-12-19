# A088 生け垣管理人 — PR #730 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #730 `agricola/t_92f9a414-8`（HEAD `ef175fcf9465e82ba87e4e36c8f5af077569f273`）からの
カード **A088 生け垣管理人 (Hedge Keeper)** の切り分け。

## 結論

- 現在の `main`（`f86ceeae11d457d606e7d9edbd1770a632b17454`）は A088 を印刷本文どおりに実装済みであり、
  発動条件・対象範囲・コストの食い違いは **0 件**。
- PR #730 の A088 関連差分のうち移植すべき実装差分は **0 件**。残る差分は (a) A016/C016/B088/E094 と
  共有される柵支払い機構の刷新（PR #2261 で不採用と判断された並行実装と同種）、(b) main 側で既に完了している
  テスト JSON 削除・Rust シナリオ追加・実装状態同期の、いずれかである（詳細は後述）。
- 本 PRはコード・データを変更せず、この監査記録のみを追加する。
  （実装コード・仕様 JSON・台帳の修正は不要でした。）

## 印刷本文との照合

典拠は `data/bga-card-specs/A088.json`（構造化仕様）、`data/bga-card-base-ledger.csv` の A088 行
（`card_text` = 印刷本文の転記、`implementation_status`）、および後述の典拠一覧。
カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | `CardKind::Occupation`・`points: 0`（`src/cards/presets.rs` の `card("A088", …)`） | 一致 |
| プレイコスト・前提 | なし | `cost: []`・`prerequisites: []`（仕様 `play` と台帳 `cost=none` と一致） | 一致 |
| 発動条件 | 「柵の建設」のアクション（その柵建設）を行うたび。所有者のみ。未プレイ時は発動しない | プレイ時に `PassiveRule::FenceWoodDiscount(3)` が `Player::free_fence_wood = 3` を登録し（`src/cards/mod.rs` / `src/card_events.rs`）、柵の支払い経路がこれを減額。支払いは所有者本人の `Player` に対してだけ効く。未プレイ時は 0（`a088_fence_wood_discount_and_unplayed` の without-card 分岐で固定） | 一致 |
| 対象範囲 | その1アクションで建てる新規柵区画の木材支払い。既存柵は再課金されない | `build_pastures_with_plan_on_space`（`src/engine/fencing.rs`）は新規エッジ `new_edges` のみを数え、`effective_wood = scoped_wood.saturating_sub(p.free_fence_wood)` を1回の支払いに適用。B149 の定額木材支払い（`build_specified_pasture`）や B002 の無料建設は対象外（後述） | 一致 |
| コスト上限 | 柵3本分（1アクションあたり最大3本、下限0） | `free_fence_wood = 3` を1支払いにつき `saturating_sub` 1回だけ減算するため上限は3本・下限0。`a088_fence_wood_discount_and_unplayed`（3本→木0、4本→木1）、`a088_three_of_six_fence_segments_are_free`（6本→木3）、`a088_free_segments_do_not_pay_for_more_than_three`（8本は木4で不可＝5本相当が必要）で固定 | 一致 |
| 持続 | プレイ後は常時（`duration: permanent` / `frequency: every_use`） | `free_fence_wood` はプレイ時に加算され、撤回されない。以降のすべての柵建設アクションに毎回効く | 一致 |
| 収録状況 | 2〜4人・基本収録 | 仕様 `eligibility` すべて `yes`・`bga.playable: yes`。`verified_passive_cards` プール経由で既定レジストリに接続（`docs/card-implementation-diff.json` の `registered_pools`、`not-in-default-registry` 指摘なし） | 一致 |

## `main` の A088 実装照合（ファイル単位）

- `src/cards/presets.rs` — A088 定義本体（`card("A088", CardKind::Occupation, vec![], PassiveRule::FenceWoodDiscount(3))`、
  `verified_passive_cards`）。単体テスト `a088_fence_discount_three` がプレイ時登録の `free_fence_wood == 3` を固定。
- `src/cards/mod.rs` / `src/card_events.rs` / `src/card_events/legacy.rs` —
  `PassiveRule::FenceWoodDiscount(n)` → `player.free_fence_wood += n` の適用経路（プレイ時・常時）。
- `src/engine/fencing.rs`（`build_pastures_with_plan_on_space`）— 支払い本体。新しい柵エッジの木材を数え、
  場隣接無料（C016）→ C088 → 空間スコープ割引 → **`free_fence_wood`（A088）** → 置換支払い（A016 系）の順で
  先に無料分を反映してから支払う。この請求順序は PR #730 本文の「C016隣接免除→A088 free_fence_wood→A016粘土代替」と
  同値。`single_cell_pasture` / `split_candidate` 等の適法性判定は `fence_material_budget()`（`src/model.rs`：
  `wood + free_fence_wood` + 置換分）を予算として使うため、無料分があって初めて成立する牧場も候補に上がる。
- `src/engine.rs`（`fence_hints_for`）— `FenceHints.free_fence_wood` として無料分を明示し、提案予算にも含める。
- `src/evaluation.rs` — AI 射影も同じ減額を適用（`fencing_projection_applies_free_wood_per_action` で
  木5・無料3 → 実支払い1を固定）。`src/hints.rs` の `FenceHints.free_fence_wood` は同じ値を公開するフィールド。
- テスト（`tests/` は保護対象のため変更しない）:
  - `tests/card_scenarios/band_a.rs` — `a088_fence_wood_discount_and_unplayed`（3分岐）。
  - `tests/card_scenarios/preset_gain_and_scoring_cards.rs` — 6本→木3 / 8本は木4で不可 / 未プレイでは同条件で支払い不足、の3件。
  - `src/engine/m6_passive_engine_tests.rs` — `a088_fence_discount_per_action`（木1で1マス牧場が成立）。
  - `src/engine/audit_p2_1_exhaustive_tests.rs` — プレイ経由で `free_fence_wood` が立ち上がる生産パス検証に A088 を登録。
  - `tests/fixtures/v5/cards_2p_seed7_r3.json` — 2人戦プリセットの再演フィクスチャに A088 収録。
- `data/bga-card-specs/A088.json` — `review.status: "bga_checked"`・`implementation_status: "implemented"`・
  `test_case_ids: ["A088-normal", "A088-boundary"]`。`scripts/validate_bga_card_specs.py` は
  `data/bga-card-tests/A088.json` が存在しない場合でも `tests/card_scenarios` に Rust シナリオがあれば
  `test_case_ids` を許可する経路（`has_rust_scenarios`）で A088 を検証し、エラーなし。
- `data/bga-card-base-ledger.csv` — A088 行の `implementation_status` は `implemented`。`card_text`（印刷本文の転記）は
  上表の要点と一致し、`goods`（柵）・`role`（柵）・`printed_points`（0）も一致。
- `docs/card-implementation-diff.json` / `.md` — A088 は `implemented: true`、指摘は
  `effect-hook-differs-from-spec`（情報提供・`effects_state: "resolved"`）のみ。
  `python3 scripts/card_impl_diff.py` を一時ファイルへ再生成し、コミット済みレポートと内容一致を確認（行末差を除く）。
- 検証コマンド（ローカル。cargo は実行禁止のため Rust 系は CI に委ねる）:
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `errors: []`
  - `python3 scripts/card_verification_blockers.py` → `problems: []`、`register_holds: true`
  - `python3 scripts/validate_card_catalog.py` → `errors: []`
  - `python3 tests/test_bga_card_review_semantics.py` → 5 tests OK
  - `python3 tests/test_bga_card_spec_cost_gate.py` → 7 tests OK

## PR #730 の A088 関連差分を持ち込まない理由

1. **柵支払い共通機構の刷新（`fence_due` / `fence_affordable` / `pay_fence_segments` /
   `build_pastures(…, clay_segments, card_free_segments)`）** — A088 の無料減額を共通ヘルパに畳み込む一方、
   A016 の `clay_segments`・C016 の `card_free_segments` をパラメータ化する並行実装。
   これは A088 単独の差分ではなく A016/C016/B088/E094 と共有される機構刷新であり、
   PR #2261（A016 切り分け）が「main の #550/#2151 基盤を削除・退行させる並行実装」として
   採用しないと判断したのと同種の差分である。main の `src/engine/fencing.rs` は既に
   同じ請求順序（C016 → A088 → A016）で無料分を先引きした支払いを行うため、A088 に固有の移植対象はない。
2. **`data/bga-card-tests/A088.json` の削除** — main でも `035da714`（#599）で削除済み。
   Rust シナリオへの移行は main 側で `9ad939ff`（#1778、A032/A067/A080/**A088**/A098/A116/A119/B077/B098/B099）
   として完了しており、契約ケース（normal / boundary / 未プレイ不発）は上記シナリオで充足する。
3. **`tests/card_scenarios/band_a.rs` の A088 シナリオ** — main に同内容が既にある
   （差分は A016 の `clay_segments` フィールドの有無のみで、これは A016 側の機構）。
4. **`docs/implemented-card-test-coverage-audit.md` 等の監査文書** — main にも既に存在する
   （`035da714` で追加）。PR #730 固有のトリアージ文書は A088 切り分けの範囲外。
5. **実装状態の同期** — 仕様 JSON・台帳ともに着手時点で既に `implemented` であり、
   builder（`scripts/build_bga_card_specs.py`）は A088 を保持しない（再生成一致テストの対象外）。
   `docs/card-implementation-diff.*` も再生成一致を確認済みで、同期すべき差分は 0 件。

なお `tests/` 配下は保護対象のため変更しない。OnPlayBuildFences（B088/C016/E094 のプレイ時柵付与）等、
PR #730 が導入する新規機構は A088 切り分けの範囲を超えるため触らない。

## 曖昧さとその取り扱い（典拠）

- **発動範囲（`docs/impl-source-check.md` H-01 / Q-3：「アクションスペース」か「アクション」か）**:
  - 印刷本文（台帳 `card_text` と仕様の効果欄は同一文）は「『柵の建設』のアクションを行うたびに、柵3本分の木材を免除」という
    **アクション単位**の記述であり、**アクションスペースの使用に限定していない**。仕様 JSON の
    `notes`（"When the owner builds fences, up to three fence segments in that action cost no wood."）も同じ広さである。
  - 一次出典同士の照合: 同じ「『柵の建設』アクション」という句をカード本文に持つ B093 腹心の友
    （各ラウンド開始時に「種をまく」か「柵の建設」アクションを選択できる）と C015 猟師の囲い
    （猪市場使用のたびに事前に「柵の建設」アクション1つを行える。柵のコストは通常通り）は、
    **カード由来で選ばれる柵建設も「『柵の建設』アクション」と呼ぶ**。A088 の本文句と同一であることから、
    カード付与の柵建設アクションでも無料枠は有効という「アクション」読みが一次出典で支持される
    （BGA カードページの寸評もこの組み合わせを明記している＝二次資料として整合）。
  - `main` の実装（常時の `free_fence_wood` を柵支払いの共通経路で減算）はこの「アクション」読みと一致する。
    したがって `main` の挙動は修正しない。仕様 JSON の条件フィールド
    `worker_space_used(fence_building)`（スペース使用に限定した狭い構造化）は本文の文言より狭い近似であり、
    既に `docs/card-implementation-diff.json` の情報提供指摘 `effect-hook-differs-from-spec`
    （コードのフック `passive` と仕様の `after_worker_space` の差）として記録・受理済み。
    この指摘は情報提供クラスのままとし、仕様の `bga_checked` / `unresolved_fields` は変更しない。
  - **農場の再開発（`Space::FarmRedevelopment`）に付随する柵段**: `main` は無料枠を適用する。
    カードページの寸評（二次資料・低評価）が「改築の柵マスでも発動できる」と明記しており、
    main の既存存挙動・広い「アクション」読みと整合する。一方、仕様の条件フィールドを機械的に厳密適用した場合は
    異なる挙動になる。一次出典だけで完結に確定できない論点として本監査に記録するが、
    既存実装と本文のアクション読みを覆す根拠（スペース限定を支持する一次出典）は確認できないため、
    挙動は変更しない。影響を受けるのは「カードを出さずに農場再開発だけで柵を建てる」場面に限られ、
    3本上限・所有者限定・プレイ後という他の属性には影響しない。
- **B149 屋外飼育人の定額木材支払いは対象外**: B149 の本文はプレイ時に牧場を建設し「柵コストとして合計で木材2」を
  支払う定額コストであり、「柵の建設」アクションの実行ではない。`main` の `build_specified_pasture` が
  `free_fence_wood` を減算しないのは本文どおりと判断する。B002 小牧場の無料建設は元から支払いがなく影響しない。
- **支払い未指定時の既定方針**: A088 の無料分は支払い計算の最初に減算される（C016 等の場固有無料の後、
  A016 置換の前）。これは PR #730 本文が記す請求順序と同じで、main の `src/engine/fencing.rs` と
  `docs/rule-decisions.md` の A016 決定（無料分を先に反映）とも整合する。
- 典拠（本 PRでは一次資料をリポジトリに複製しない）:
  - `data/bga-card-specs/A088.json`（構造化仕様・参照 URL 付き）と `data/bga-card-base-ledger.csv` の A088 行
    （印刷本文の転記。AGENTS §6 の台帳例外を利用する）。
  - BGA アグリコラカード情報 wiki「生け垣管理人」（<https://agricola.cloudfree.jp/?p=3337>、仕様 JSON の参照元。
    効果欄は台帳本文と同一、寸評は二次資料として組み合わせ照合）。
  - 2016年改訂版公式ルール（柵建設は1区画につき木材1・個人供給から支払う、の基本コスト）。
  - 関連する印刷本文（B093 / C015 / B149）は台帳 `card_text` の転記を参照。
  - BGA 実配布・実局の個別挙動は未確認。仕様としては本文が認めた「アクションごとに最大3本まで木材免除」を
    満たす実装であり、本文との矛盾はない。

## 残っている既知の制限（本文矛盾ではないもの）

- 提案（`FenceProposal.cost_wood`）は新規エッジの生の本数を示し、無料分は `FenceHints.free_fence_wood` として
  別フィールドで渡す。実支払いの計算（エンジン・AI射影・適法性判定）は無料分を正しく減額しており、
  PR #730 のヒント挙動とも同じである。表示上の合算は UI／ヒント側の課題として A088 固有の機構ではない。

## 検証結果まとめ

- Python ゲート 6 本（`validate_bga_card_specs.py` / `check_bga_card_status_consistency.py` /
  `card_verification_blockers.py` / `validate_card_catalog.py` / `test_bga_card_review_semantics.py` /
  `test_bga_card_spec_cost_gate.py`）: すべて変更なしで 0 件のエラー。
- Rust 系ゲートはローカル実行禁止のため、本 PR の GitHub Actions `Rust CI` / `CI required` の結果に依る。
  ドキュメントのみの変更のため `rustfmt`/`clippy`/`nextest` 系ジョブはパスフィルタ上スキップされ、
  `CI required` は成功する構成である（`.github/workflows/ci.yml` の変更検出で `docs/**` のみを除外扱い）。
  実測のチェック名・結論・run URL は PR 本文に記録する。
