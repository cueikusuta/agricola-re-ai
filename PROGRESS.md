# PROGRESS — 台帳16枚の実装状況照合

- ブランチ: `research/deepai-ledger16-reconcile`
- 基点: `origin/main` = `6650320`
- 対象: A008 / A062 / A066 / A068 / A104 / A109 / A112 / A134 / A140 / A153 / A052 / A065 / A099 / A101 / A106 / A117
- 目的: コード内にIDがあるのに台帳が `not_started` のカードを、定義・効果接続・テストの実態に合わせて記録する。

## 完了

- [x] 16枚の `src/` 出現箇所をファイル別に列挙（定義・効果実装・テスト・コメント・プリセット）。
- [x] `CardDefinition` の有無、ディスパッチ接続、カード固有テストを確認。
- [x] 台帳15行の状態を更新（A109はPR #564のため保留）。
- [x] 仕様JSON 11ファイルの `review.implementation_status` を更新。
- [x] `scripts/build_bga_card_specs.py` の対応エントリを更新。
- [x] 根拠を `result-ledger16-reconcile.md` に記録。

## 判定

- `tested`（9）: A066 / A068 / A104 / A112 / A134 / A140 / A099 / A106 / A117
- `in_progress`（6）: A008 / A062 / A153 / A052 / A065 / A101
- 保留（1）: A109（オープンPR #564と競合）

## 次

- [x] ローカル対象テストとPythonゲートを実行（95 + 15 + 13 + 4 テスト pass）
- [x] コミット・push
- [x] PR作成（本文に1枚ずつの根拠、`in_progress` の理由、A109保留を記載）
- [x] Actionsの結果を確認（Rust CI / Pipeline Gates / BGA Spec Contract / Script suites すべて pass）

## 注意

- このブランチではRustコードを変更しない。
- A109の台帳・仕様はPR #564の決着まで触らない。
- `in_progress` の6枚は、前提・対象範囲・発動時点の追加を別タスクに分離し、本ブランチでは推測実装しない。
# PROGRESS

作業現在地の記録。各タスクの進捗・コミット・次の作業を残す。

## atelier/rebuild-pr-1390 — 実装済み10枚のRustシナリオテスト追加（2026-12-17）

- **目的**: 実装済み（`data/bga-card-specs/` の `review.implementation_status` が `implemented`）かつ `tests/` 配下にRustのシナリオテストが1件も無いカードのうち10枚へ、実エンジン経由のシナリオテストを追加する。カード実装そのものは変更しない。
- **対象10枚**: A032 かいば桶／A067 穀物スコップ／A080 石ばさみ／A088 森の開拓者／A098 厩建築士／A116 木こり／A119 薪集め／B077 粘土層の窪地／B098 有機農業者／B099 家庭教師。
- **選定の除外**: 開いているPR・Issueの見出しにカードIDが出るものは、実装・仕様修正の進行中とみなして除外した。仕様修正・監査・台帳同期の本文でのみ言及されるものは、シナリオテスト追加とは作業が重ならないため対象に残した（B098／B099 は仕様JSONの語彙統一、A088 は監査記録のみ）。
- **追加ファイル**: `tests/card_scenarios/preset_gain_and_scoring_cards.rs`（`tests/card_scenarios.rs` へモジュール登録）。使用時獲得6枚は `card_events::dispatch_after_worker` と `Game::apply`（カード無しの対照ゲームとの差分）で、終了時得点4枚は `score_with_cards` の `card_bonus` で検証する。
- **境界条件**: 対象外スペース・他プレイヤーの使用・前提（B077は職業3枚）・牧場面積のしきい値（5/6/7/8/9/10）・柵の無料区間3本の上限・牧場余剰容量3の境界（3は加点、2以下は不加点）・B099のプレイ順序。
- **現在地**: テスト追加とローカルで実行可能なPythonゲートまで完了。Rustのコンパイル・テストはGitHub Actions（`ci.yml`）で確認する。

## arena/b8f51706-agricola-re-ai — PR #913 置換: A帯カード仕様確定（A055）（2026-12-15）

- **目的**: PR #913 の仕様変更を最新 `origin/main`（`1157fe8`）上へクリーンに移植する。A005 はすでに main で `bga_checked` 化済みのため変更せず、未反映だった A055 の仕様確定のみを差分として再構築する。実装（Rustコード）は行わない。
- **対象と外した理由**: この置換PRの差分対象は A055 だけ。PR #913 の元調査では、A004/A009/A060/A064（PR #662・#710・Hermes記録）、A071（PR #681）、A089/A092/A094/A097/A103（PR #812・#809）は重複するため対象外としていた。
- **A005 粘土積み場**: 費用 食料1、前提なし、印刷勝利点0、効果は「手元のレンガ2につきレンガ1を獲得」、プレイ後は左隣の手札へ。BGA Wiki・AgricolaDB（公式日本語カード本文の転記）・Compendium v4.1（Cost 1F）の3系統が一致。台帳行も `food:1` / 0点。
- **A055 物置**: 費用 木材1かつ粘土1（選択ではなく両方）、前提なし、印刷勝利点0、効果は「自分の大進歩・小進歩の建設後（このカード自身を含む）に食料1」。Issue #91 が保留していた支払い資源を、AgricolaDB掲載の公式日本語カード本文の転記・BGA Wiki・Compendium v4.1（Cost 1W 1C）で確定。印刷カード原本は直接確認しておらず、公式照合（`verified`）は別軸のため未実施。
- **この置換PRの変更**: `scripts/build_bga_card_specs.py` の A055 エントリ（source of truth）と `data/bga-card-specs/A055.json`（`--force` 再生成）。A005 の仕様JSON・テスト契約は最新 main の既存内容を維持し、このPRでは変更しない。
- **触っていない範囲**: Rustコード、`data/bga-card-base-ledger.csv`、`docs/card-catalog-ae-audit.csv`、`docs/card-verification-blockers.json`（公式照合軸の台帳で、A005 は引き続き未確認）。
- **申し送り**: `src/cards/presets.rs` の A005 定義は費用・得点・効果が仕様と一致するが `post_play` が `PlayedArea` で、確定した「左隣の手札へ」と食い違う。実装側の修正は本依頼の範囲外。
- **main からの再構築**: A005 は Lane-C Batch C0（2026-12-14）で `bga_checked` 化済みで、公式Appendix参照とテストケース3件を含む main 版を維持（旧PR内容への巻き戻しなし）。A055 は main 上で未確定だったため、ビルダー変更と再生成JSONだけを移植した。保護パス（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更しない。

## DeepAI — 台帳×コード実装状態の同期（ブランチ `research/deepai-ledger-code-sync`）

- 基点: `origin/main` = `6650320`。成果物: `result-deepai-ledger-code-sync.md`、台帳13行、仕様13ファイル、`scripts/build_bga_card_specs.py`。
- 対象: コードにIDがあるが台帳 `implementation_status=not_started` の19枚。
- 現在地: 19枚を全件調査し、**13枚を更新**（implemented 10 / in_progress 3）。**6枚はオープンPRが同一カードを編集中のため保留**（D004 #395/#560、D005 #414/#560、D062 #502、D100 #414、D105 #414、D109 #428）。
- implemented: D030, D032, D034, D035, D054, D061, D063, D065, D081, D084。
- in_progress: D009（定義はあるが `build_default_registry()` 未接続）、D012（家畜の家収容禁止が未実装）、D026（「両方を大進歩1回で」が未実装）。
- 検証: `python scripts/validate_bga_card_specs.py` = errors 0、`python -m unittest tests.test_bga_card_specs_builder` = 3 tests OK、`cargo fmt --check` = OK。Rustコードは無変更。Actions（HEAD `2d3db7b`）: Rust CI / Pipeline Gates / Script test suites すべて success（run URLは結果ファイル参照）。
- 次: **PR #616 を作成済み（マージしない）**。保留6枚は各PR着地後に同じ同期を1回かける。詳細と根拠は結果ファイル参照。

## research/qwen-ai-eval-design — 対戦AI評価基盤 設計書（2026-11-20 開始）

- 目的: `docs/ai-evaluation-design.md` を新規作成（成果物は本文書1つ）。既存コード・データは変更しない。
- 前提: 物差しは辞書式「首位率→期待順位」／探索・学習報酬は得点差／自損妨害なし／最終形は4人戦・10-7ドラフト／PUCT prior_temperature=6 標準。
- ブランチ: `research/qwen-ai-eval-design`（base: `origin/main` 9bbce14）。章ごとに commit + push。PRは作成まで（マージ禁止）。
- 正本参照: `AGENTS.md` / `docs/design.md` / `docs/roadmap-m7-onward.md`。

| 章 | 内容 | 状態 | commit |
|---|---|---|---|
| 1 | 目的・範囲・前提 | 完了 | b6f021d |
| 2 | 自己対戦の回し方 | 完了 | ad188f7 |
| 3 | 評価指標の定義と集計・優劣判定 | 完了 | f63ceee |
| 4 | 10-7ドラフトの評価 | 完了 | 0a7062c |
| 5 | 計測の記録形式 | 完了 | 9e68a6a |
| 6 | 未決定の一覧 | 完了 | （このコミット） |

- PR: 未作成。
- 次の作業: 第4章（10-7ドラフトの評価）を書く。
- 自己レビュー時の修正予定: 第1章「ルール engines」→「ルールエンジン」、第2章「学習Data」→「学習データ」、第3章§3.1表の「§3.6 の10秒観測」→「§3.5」（表記ゆれ・相互参照）。

## docs/deepai-test-audit-deck-b — B帯54枚のテスト網羅性監査（文書のみ）

- **目的**: 現在の main で Rust 実装済みの B帯54枚について、カード定義（`src/cards/*.rs`）・イベント配線（`src/card_events.rs` / `src/engine.rs`）・`src/cards/` 単体テスト・`tests/` 統合テスト・`data/bga-card-tests/` テスト契約の5点を突き合わせ、発動・非発動・コスト・前提条件・人数制限・境界条件のテスト抜け漏れを監査し、`docs/audit/deepai-test-audit-deck-b.md` にまとめる。ソースと `data/` は変更しない。1タスク＝1PR、マージしない。
- **現在地**: 対象54枚の実測（`extract_implemented_card_ids` ＋収穫3枚、台帳の `implementation_status` は不使用）を確定し、5点突合の抽出スクリプトを書いている。基準コミットは main `2cd95f77`。
- **次の一歩**: 抽出結果（定義・契約ケース・Rustテスト関数名）からカードごとの判定表を作り、不足の種類（シナリオなし／境界なし／前提条件なし等）と優先度を付けて文書化する。Pythonゲート3本を確認して push/PR。

### 結果（2026-11-21 完了）

- 成果物: `docs/audit/deepai-test-audit-deck-b.md`（新規、文書のみ。ソースと `data/` は変更なし）。
- 分類内訳（54枚）: 十分22／部分的6／単体のみ15／単体（発動経路）6／単体のみ（薄い）4／Rustテストなし1（B162）。
- 主な指摘: (1) B162 は契約3ケースのみで Rust テスト皆無。(2) ラウンド開始発動の B057・B118・B107・B114 と収穫発動の B050・B061 は本番経路（`Game::start_round` / 実際の収穫）を通す統合テストがなく、配線確認の水準まで（A157型の不発リスク）。(3) B077 は単体1件のみで前提未満・代価不足の独立ケースなし。(4) 契約ケース1件のみのカード7枚（B010・B013・B068・B095・B098・B099・B126）。
- 未確定事項として5件を文書化（B106 の数え方 #817、B107 の配置方式 #785、B114 の野菜選択 #619、B007・B037 の partial 仕様）。断定せず選択肢と影響を記載。
- Python ゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py --report /tmp/catalog-report.json`）はいずれも errors 0 を確認。
- 次の作業: 本章のコミットを push し、PR を作成する（マージしない）。


# 作業の現在地 — Freebuff on_play 獲得カード実装

## 依頼と範囲

- リポジトリ: `cueikusuta/agricola-re-ai`。ブランチ `feat/freebuff-onplay-gain-impl`、
  基点は `origin/main` = `7b68eb7`（2026-11-25 取得）。
- 対象: `data/bga-card-specs/` の `effects` が `on_play` の獲得ステップ中心のカード。
  効果のパラメータ（good / amount / cost / printed_points / prerequisites）は仕様JSONを正とする。
- 着手前に `git log origin/main` と open PR 全件（`gh pr list --state open`）を確認し、
  main に実装済みのカードと、他担当が open PR で追加済みのカードは対象から外した。
- 終了時得点（`end_scoring` / `end_game_scoring` / `EndGameBonus`）系は他担当の範囲なので触らない。
- `on_play` 自体に獲得以外の操作（アクション付与、無料改築、大進歩建設、先のラウンドスペースへの配置、
  動的な品物選択）を含むカードは対象外とし、下の一覧に残す。
- 獲得以降の別トリガー（harvest / round_end / after_worker_space など）は各トリガーの章の follow-up とし、
  今回は `on_play` の獲得部分だけを実装する（PR #454 と同じ既存慣例）。
  そのため対象カードの仕様 `implementation_status` は `in_progress` とする。
- 動物（sheep / wild_boar / cattle）だけを獲得するカードは「資材や食料」ではないため対象外。
- `review.status = needs_resolution` は `docs/bga-card-effect-vocabulary.md` の実装停止ゲートなので、
  推測実装せず、末尾の「人間への質問チェックリスト」に残す。

## 章割りと現在地

| 章 | 帯 | 対象 | 状態 |
|---|---|---|---|
| 第1章 | A | A054, A165 | 完了・commit/push 済み |
| 第2章 | B | B025, B103, B116, B155 | 完了・commit/push 済み |
| 第3章 | C | C026, C086 | 完了・commit/push 済み |
| 第4章 | D | D062, D117 | 完了・commit/push 済み |
| 第5章 | E | E082 | 完了・commit/push 済み |
| PR | — | 本文に実装一覧・除外理由・検証結果 | 作成済み（マージしない） |

各章で `cargo fmt` → 対象テスト → commit → push を行う。マージはしない。

### 章ごとの検証

| 章 | ローカル検証 | 結果 |
|---|---|---|
| 第1章 A | `cargo test --test onplay_gain_ch01_a` | 2 passed |
| 第2章 B | `cargo test --test onplay_gain_ch02_b` | 4 passed |
| 第3章 C | `cargo test --test onplay_gain_ch03_c` | 2 passed |
| 第4章 D | `cargo test --test onplay_gain_ch04_d` | 2 passed |
| 第5章 E | `cargo test --test onplay_gain_ch05_e` | 1 passed |
| PR 前 | `cargo fmt --check` / `cargo clippy --all-targets --all-features --locked -- -D warnings` / 新規テスト5本 / `validate_bga_card_specs.py` | すべて exit 0（fmt/clippy 成功、11 tests passed、validator errors 空） |

## 実装カード（on_play の獲得部分）

| ID | カード名 | 種別 | コスト | 印刷点 | on_play の獲得 | 今回実装しない残り |
|---|---|---|---|---|---|---|
| A054 | 信用貸し | 小進歩 | なし（職業3以下） | 0 | food 5 | 収穫のないラウンド終了時に food 1 支払い or 乞食札 |
| A165 | 猪飼い | 職業 | なし（4人戦のみ） | 0 | food 1 | ラウンド12終了時の無料繁殖 |
| B025 | パン焼き棒 | 小進歩 | wood 1 | 0 | food 1 | 職業を出した後の追加パン焼きアクション |
| B103 | 畑の取引人 | 職業 | なし | 0 | wood 1 + reed 1 | 進歩アクションを辞退したときの food/vegetable |
| B116 | 岸辺の林業者 | 職業 | なし | 0 | wood 1 | 空の葦の集積スペースに葦が置かれたとき wood 1 |
| B155 | 美術教師 | 職業 | なし（4人戦のみ） | 0 | wood 1 + reed 1 | 職業コストを小劇場の food で支払う権利 |
| C026 | 脱穀棒 | 小進歩 | wood 1 | 0 | food 2 | Farmland / Cultivation 後の追加パン焼きアクション |
| C086 | 家畜の餌係 | 職業 | なし | 0 | grain 1 | ストックの grain 1につき家畜1頭を収容できるパッシブ |
| D062 | ビールタップ | 小進歩 | wood 1 | 0 | food 2 | 各食料フェイズの grain 2/3/4 → food 3/6/9 交換 |
| D117 | 木の専門家 | 職業 | なし | 0 | wood 2 | 購入時の木材割引（when_buying） |
| E082 | 不当利得 | 小進歩 | なし | 0 | food 1 | 日雇い使用後の建築資材1つの交換 |

## 対象から外したカード（2026-11-25 時点）

### すでに main に実装済み、または open PR が追加済み（35枚）

A005 A007 A008 A016 A057 A077 A112 A117 A121 A125 A134 A135
B001 B005 B006 B007 B016 B037 B054 B058 B059 B073 B102 B117 B151 B160
C004 C005 C083
D004 D005 D007 D109
E007 E008

（open PR の追加分は `gh pr list --state open` の head ブランチと
`git diff origin/main...origin/<branch> -- src/cards.rs` で確認した。）

### `on_play` に獲得以外のステップがある（4枚）

- A013 改築事業所: clay 3 の後に無料改築（`renovate`）。
- A027 窯置き場: wood 2 の後に大進歩（粘土窯/石窯）の建設。
- A096 受注生産職人: wood 1 と同時に小進歩アクションの付与（`grant_action`）。
- B119 杣人: wood 1 と同時に将来のラウンドスペースへ wood を置く。

### 動的な品物・式・先のラウンドスペースが要る（6枚）

- A033 新しい土地: 残りラウンド数に比例する food と得点。
- B074 深い森 / B078 葦の群生帯 / B084 どんぐりいっぱいのカゴ: ラウンドスペースへの予約配置（`schedule`）。
- C050 厩の庭: 未開始ラウンド数に比例する獲得。
- C144 葦屋根の改装業者: 人数表による reed 獲得（2/4人=0、3人=1）。

### 条件付きだが既存の条件機構で表せない（2枚）

- B071 収穫小屋: 「完了した収穫数 = 出した職業数」の判定機構がない。
- B163 牧師: 「2部屋の家を持つ唯一のプレイヤー」という全員比較の条件機構がない。

### 動物のみを獲得する（3枚）

A011 ぬかるんだ畑（wild_boar）、B148 ペット仲買人（sheep）、D084 飼料ペレット（sheep）。

### 終了時得点と不可分（1枚）

A136 監督官: `on_play` の wood 獲得に `end_scoring` が付く EndGameBonus 系のため、他担当に委ねる。

### `needs_resolution`（実装停止ゲート、27枚）

A004 B022 B052 B136 B138 C040 C060 C121 C135 C136 C139 C140
D008 D088 D096 D097 D141 D145
E056 E060 E065 E124 E125 E155 E157 E165 E167

これらは仕様JSONの `unresolved_fields` が残っているため実装しない。文献要約と質問は次節。

## 人間への質問チェックリスト

各カードの仕様JSONにある `unresolved_fields` と、仕様が参照した第三者の文献URLをそのまま示す。
文献で確定できれば実装可能なので、判断をお願いしたい。

| ID | カード名 | 未決点（仕様JSONの unresolved_fields） | 文献 |
|---|---|---|---|
| A004 | 幅木 | play.cost: the wiki shows only alternative costs (2 food / 1 grain); the base resource cost is not stated | https://agricola.cloudfree.jp/?p=3421<br>https://agricola.cloudfree.jp/cardlist_en/ |
| B022 | 旅行靴 | prerequisites[0]: family_size_lte predicate needs implementation<br>effects[0].steps[1].operation: family_growth resource type needs definition | https://agricola.cloudfree.jp/?p=3235<br>https://agricola.cloudfree.jp/cardlist_en/ |
| B052 | 成育農場 | play.prerequisites: the wiki says 'pasture spaces >= completed rounds'; modeled as custom predicate 'pasture_spaces_at_least_completed_rounds' with no established encoding<br>effects.0.amount: 'current_round' count source has no established encoding; modeled as custom count | https://agricola.cloudfree.jp/?p=3205<br>https://agricola.cloudfree.jp/cardlist_en/ |
| B136 | 執事 | effects.1.award: the rule 'each player with the most rooms gets 3 bonus points' is a global scoring bonus to all tied players; no established gain_points target or predicate expresses 'all players tied for most rooms' (target enum only owner/left/right/all_other/selected/card/board/other) | https://agricola.cloudfree.jp/?p=3121<br>https://agricola.cloudfree.jp/cardlist_en/ |
| B138 | 森の守護者 | effects.1.tax: the mandatory pre-use payment by another player (food 1 before taking ≥5 wood) has no established step vocabulary — same gap as C051 (tax_space_use); modeled with spend_resource source other_player → owner, flagged<br>effects.1.threshold: 'takes at least 5 wood' is modeled as pile ≥5 via accumulation_at_least (assuming take-all); exact take amount not established | https://agricola.cloudfree.jp/?p=3119<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C040 | ズタ袋 | play.cost | https://agricola.cloudfree.jp/?p=3049<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C060 | 陶工の小窯 | play.prerequisites: the wiki requires returning the Clay Oven or Stone Oven major improvement; 'return an owned major improvement' has no established prerequisite predicate — encoded as has_improvement and flagged<br>effects.1.timing: the wiki allows building Clay Oven or Stone Oven before each Bake Bread action; a pre-action build window has no established trigger — modeled with after_worker_space on the bake_bread space and flagged | https://agricola.cloudfree.jp/?p=3029<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C121 | 陶土こね | effects: exact trigger condition for grain/vegetable seeds spaces (name matching)<br>effects: whether wood gain stacks when both spaces used in same round | https://agricola.cloudfree.jp/?p=2968<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C135 | 村長 | effects: exact calculation of 'rounds remaining' at time of play<br>effects: whether wood gains are cumulative (1/2/3/4) or separate thresholds<br>effects: whether 'no negative points' includes begging cards or just category negatives | https://agricola.cloudfree.jp/?p=2954<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C136 | 牧場長 | effects: exact calculation of 'rounds remaining' at time of play<br>effects: whether wood gains are 2/3/4 for 3+/6+/9+ rounds remaining<br>effects: exact definition of 'animal capacity' (pastures + stables + other?)<br>effects: tie-breaking for highest capacity | https://agricola.cloudfree.jp/?p=2953<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C139 | 籠造りの妻 | effects.1.timing: the at-any-time reed-to-food conversion exceeds the established trigger vocabulary; execution windows and replay ordering are not specified (same class as C018/C057/A071/E022) | https://agricola.cloudfree.jp/?p=2950<br>https://agricola.cloudfree.jp/cardlist_en/ |
| C140 | 包装の達人 | effects.1.substitution: taking Bake Bread instead of the Minor Improvement action is an action-substitution mechanic with no established formalization (same class as B026 Agrarian Fences) | https://agricola.cloudfree.jp/?p=2949<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D008 | シダの胞子 | effects: "この小麦はすぐにまかなければならない" - the immediate-sow obligation on the gained grain is a follow-up action that needs formalization<br>play.prerequisites: 空の畑1と栽培中の畑2 - field-state prerequisite needs formalization | https://agricola.cloudfree.jp/?p=2913<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D088 | 石臼職人 | effects[1].steps[0].params.scope: 'fence_stable_room_renovation' not in vocabulary - needs formal definition<br>effects[1].steps[0].params.max_substitutions: '2つまで' (up to 2 materials) per build action needs vocabulary<br>effects[1].steps[0].params.material_to: 'grain' as substitute for building resources needs confirmation<br>effects: two separate effects (on_play gain grain + passive substitute) - order field used | https://agricola.cloudfree.jp/?p=2833<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D096 | 家具調達人 | effects[1].steps[0].params: discount_cost で『進歩1つを木材1安く出せる』が小進歩のみか大進歩も含むか（日語: 進歩=大小進歩両方の可能性、英語版確認要）<br>effects[1].steps[0].params.segment_cap: 『1つ』が部屋建設1回につき1回のみか、累積上限があるか<br>classification: 段階3（部屋・建設イベント）だが、割引対象が小進歩のみか大進歩も含むかが文献で要確認 | https://agricola.cloudfree.jp/?p=2825<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D097 | 無心する学生 | effects[1].steps[0].params.kind=other: play_occupation_without_cost の詳細仕様（手札からのみか市場からも可か、コスト『なし』の正確な意味（食料・資源両方免除か）、同一収穫で複数回不可の制御）<br>effects[1].trigger: harvest_start で『各収穫の開始時』のタイミングと、収穫のないラウンドでの扱い<br>classification: 段階4（P1 出したとき＋収穫の開始）だが、職業コスト免除の範囲と手札/市場の区別が文献で確定できない | https://agricola.cloudfree.jp/?p=2824<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D141 | 種屋 | effects[1].conditions: action_space_name predicate needs to be in vocabulary (Sow action space name)<br>effects[1].trigger: whether this is the 'Sow' or 'Sow and/or Bake Bread' action space | https://agricola.cloudfree.jp/?p=2780<br>https://agricola.cloudfree.jp/cardlist_en/ |
| D145 | 屋根点検者 | effects[0].steps: conditional gain based on major improvement count needs formal parameterization - single step with conditional amount or multiple mutually exclusive steps<br>effects[0].steps: whether major improvements counting includes those just played this action | https://agricola.cloudfree.jp/?p=2776<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E056 | ローマ土器 | trigger 'round_start' with condition 'own_placement_index_this_round' - needs formal definition of turn order check<br>resource 'food' on card itself needs engine support for card-local storage<br>cost shows '1 レンガ' in wiki but ledger says clay:1 - using clay:1 from ledger; alternative_cost_notes captures '1 brick' | https://agricola.cloudfree.jp/?p=2697<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E060 | 軍手 | trigger 'pay_occupation_cost' needs formal definition with access to payment context<br>operation 'discount_cost' with substitution logic needs engine support - '食料2までを建築資材1つで代用' means 2 food = 1 building material<br>which building materials are eligible needs clarification (wood, clay, stone, reed?) | https://agricola.cloudfree.jp/?p=2693<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E065 | お布施袋 | operation uses 'round_number' expression - needs engine support for current round query<br>prerequisite '職業なし' = 0 occupations - using occupation_count with n=0<br>effect: '完了したラウンド2つごとに小麦1' - per 2 completed rounds, gain 1 grain | https://agricola.cloudfree.jp/?p=2688<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E124 | 市長候補者 | effects: cannot discard wood/stone until game end - mechanism for this restriction unclear<br>effects: exact scoring penalty calculation timing | https://agricola.cloudfree.jp/?p=2629<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E125 | 遅れてきた旅人 | effects: which building resource can be chosen (wood/brick/reed/stone)<br>effects: exact timing of extra person placement - 'after all persons placed this round' | https://agricola.cloudfree.jp/?p=2628<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E155 | 空想家 | effects.1 kind 'forbid_family_growth': no established encoding prohibits the owner's family growth (nearest: forbid_renovation / forbid_house_animals)<br>effects.1 escape condition: '他のプレイヤー全員が家族を増やさない限り' (unless every other player has already grown their family) needs a formal predicate (nearest: all_other_players_more_family, E014; not identical)<br>effects.1 boundary: 'ラウンド11まで' (until round 11) - whether round 11 itself is included is not stated | https://agricola.cloudfree.jp/?p=2598<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E157 | 使用権利人 | effects.0.amount: the count source for 'all occupations in play by any player, excluding this card' is not established (nearest: own-only 'occupation' count; B099 uses 'own_occupations_after_this_card')<br>effects.0.conditions: 'first occupation' expressed as occupation_count n=0 evaluated before this card enters play; the predicate has precedent in prerequisites but its use as an effect condition with timing 'before this card' is not established | https://agricola.cloudfree.jp/?p=2596<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E165 | 熟練猟師 | effects.1.conditions: using improvement_played_from_hand with kind=major follows E018's pattern (kind=minor) and B103's precedent for 'kind: major' in declined_improvement; however 'builds a major improvement' via the Major Improvement action may not fully map to 'played from hand', so the condition may need a dedicated predicate 'improvement_is_major' | https://agricola.cloudfree.jp/?p=2588<br>https://agricola.cloudfree.jp/cardlist_en/ |
| E167 | 酪農家 | effects.0.steps[0]: 'each player chooses' — the decision belongs to each affected player (decision_owner affected_player has no usage precedent; E009-style choices are made by the owner)<br>effects.0: the resolution order of the players' independent choices and whether they are simultaneous or sequential needs definition | https://agricola.cloudfree.jp/?p=2586<br>https://agricola.cloudfree.jp/cardlist_en/ |


## DeepAI — 実装×仕様JSON 突合監査（ブランチ `research/deepai-impl-spec-audit`）

対象 `origin/main` = `89c38ab`。main にマージ済みの実装カード **77枚**（A29/B21/C10/D8/E9）を
`registry::build_default_registry()` から同定し、仕様JSON・実装・テスト契約を突き合わせる。

- 監査方針・対象同定手順・判定基準・全77枚のサマリ・横断所見・人間チェックリスト:
  `docs/impl-spec-audit.md`
- 章ごとの結果: `result-deepai-impl-spec-audit.md`（区切りごとに追記）
- 章ブランチ（すべて基底 `research/deepai-impl-spec-audit` から分岐）:
  - 第1章 A帯: `research/deepai-impl-spec-audit-A`
  - 第2章 B帯: `research/deepai-impl-spec-audit-B`
  - 第3章 C帯: `research/deepai-impl-spec-audit-C`
  - 第4章 D帯: `research/deepai-impl-spec-audit-D`
  - 第5章 E帯: `research/deepai-impl-spec-audit-E`

### 現在地

- [x] 基底: 監査方針・対象同定（77枚）・全体サマリ・横断所見・質問チェックリスト
- [ ] 第1章 A帯（29枚）
- [x] 第2章 B帯（21枚）: B050（印刷点1）・B061（前提 職業3）を修正（PR作成）
- [ ] 第3章 C帯（10枚）
- [ ] 第4章 D帯（8枚）
- [ ] 第5章 E帯（9枚）

再開するときは、この「現在地」と `result-deepai-impl-spec-audit.md` の末尾の章から続ける。


## arena/99a73ccf — Issue #390: A109 小商人 の決定記録（非Rust）

- **目的**: Issue #390 の未確定2点（改築併用・大進歩購入）と、同 Issue 内で割れていた集会所経路を人間の決定として記録し、仕様JSON・テスト契約・語彙表・決定記録を同じ判断に揃える。`src/` は変更しない。
- **決定（2026-12-12・ユーザー確認済み）**: 改築併用=発火 / 集会所=不発 / 大進歩購入=不発 / `implementation_status` は implemented へ更新。
  - 根拠: 2016年改訂版 Lookout 付録第6節のアクション名（Major Improvement マス = "Major or Minor Improvement"、House Redevelopment = "1 Renovation and afterward Major or Minor Improvement"、Meeting Place = "...Minor Improvement"）。
- **変更**: `data/bga-card-specs/A109.json`（notes・参照追加・test_case_ids・implementation_status）、`data/bga-card-tests/A109.json`（集会所の不発ケース追加、改築併用の注記更新）、`docs/rule-decisions.md`（Issue #390 節）、`docs/bga-card-effect-vocabulary.md`（述語の限定）、`docs/vocab-design/improvement-action-remapping.md`（U6 の部分確定）、`docs/audit/deepai-test-audit-deck-a.md`、`docs/outband-unimplemented-records.md`。
- **未追随（本PRの範囲外）**: `src/engine.rs` の `is_improvement_action`（集会所 + `PlayMinor` が true、`MajorImprovement` + `PlayMinorChoice` が false）、カード付与アクションのフラグ、改築併用の手札小進歩経路、B049 天秤のゲート分離。詳細は `docs/rule-decisions.md` の「未反映の実装差分」。
- **検証**: Rust 変更なし。ローカルは Python ゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py`）と `run_script_tests.py`。Rust CI は Actions で確認する。
- **追記**: `main` の #1122（`check_bga_card_status_consistency.py`）で台帳と仕様JSONの status 一致がゲート化されたため、`data/bga-card-base-ledger.csv` の A109 行も `not_started` → `implemented` に揃えた（変更は当該セルのみ）。

## arena/66541a89-agricola-re-ai — Issue #399 base rules specification

- Scope: create `docs/base-rules-spec.md`; no code, test, or protected-path changes.
- Current location: full first-draft specification written. It distinguishes confirmed rules from items requiring direct official-source verification; unresolved details are explicitly listed rather than inferred.
- Local checks: Markdown structure/links and changed-file scope checked before PR; no Rust/Cargo checks run (documentation-only task).
- Final verification: GitHub Actions checks on the PR HEAD are authoritative and must be checked after PR creation. Record check names, conclusions, and run URLs in the PR description.

## arena/4462fe69-agricola-re-ai — Issue #552 基本ルール仕様書の静的レビュー指摘対応（文書のみ）

- **目的**: Issue #552 の指摘（集会所の手番順、and/or の実行順、非隣接牧場、職業コスト、準備フェイズ順序、井戸の予定品物、品物タイル数、家族増員の人数）を `docs/base-rules-spec.md` に反映し、公式確認が済んでいない論点は §15 の未確定表へ分離する。`src/`・`tests/`・`data/` は変更しない。
- **成果物**: `docs/base-rules-spec.md`（§2 用語、§3.3、§4/§4.1–4.3、§5.1、§6、§8、§11、§12.1、§14、§15、§16）、`docs/reviews/issue-552-base-rules-spec.md`（指摘ごとの対応表と実装差分の切り分け）。
- **判断**: 公式原本を独立確認できない論点は断定しない（AGENTS.md 第3項）。コード側の変更が必要な3点（準備フェイズ順序・種まきとパン焼きの逆順・非隣接牧場）は本PRの範囲外として記録した。
- **検証**: Rust 変更なし。ローカルは `git diff --check`、Markdown リンク・表の検査、Python ゲート3本。最終検証は PR の GitHub Actions 全緑。

## arena/a949ae6f-agricola-re-ai — Issue #622: 終了時採点コンテキスト設計（非Rust）

- **目的**: C035 ランタンの家へ終了時の手札枚数を渡す `ScoringInput<'a>`（A案）と、採点・AI/MCTS・保存互換・B133 境界の設計を `docs/vocab-design/end-scoring-context.md` に記録する。`src/`・`tests/`・保護パス・カード JSON は変更しない。
- **基準・成果物**: `origin/main` `f7c5676c47b6af2f8afe0c1302843c713dc638c3`。新設計書に加え、`docs/design.md` / `docs/card-engine-v2-design.md` へ導線を追加。現行 `Player.hand_size` の同期欠落と C035 の未配線・契約不足を現状監査として記録し、Rust 実装と5ケース化は後続の複数カードバッチへ分離。
- **検証**: `cargo` は未実行。Markdown リンク・コード参照、静的呼び出し棚卸し、`git diff --check`、Python の spec / catalog / blockers / status consistency ゲートはすべて合格。
- **PR・現在地**: [PR #1148](https://github.com/cueikusuta/agricola-re-ai/pull/1148) 作成済み（マージしない）。実装担当の非 Rust 検証と PR HEAD の必須 Actions 確認を行い、結果は PR 本文へ記録する。設計・秘匿・保存/AI 境界に関わるため、次は別セッションの独立レビュー待ち。
- **次の作業**: 後続実装 PR で `standings_for_game` / `ActionProjection` へ全呼び出し元を移行し、`Player.hand_size` を廃止する。C035 の Registry 配線・残りの印刷効果・5ケース契約はプール不変の移行と分けた複数カードバッチで完成させる。#699 / #726 / #778 / #1128 との統合順に注意する。
