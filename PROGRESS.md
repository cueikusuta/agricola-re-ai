# PROGRESS


複数タスクが同じブランチを共有しないよう、節ごとにブランチ名で区切る。

## 台帳16枚の実装状況照合（ブランチ `research/deepai-ledger16-reconcile`）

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

## arena/43dbd7e2-agricola-re-ai — 実装済みカード10枚のRustシナリオテスト追加（2026-12-09）

- **目的**: 実装済みカードのうち Rust のシナリオテストが無いものから最大10枚を選び、実エンジン（`Game::apply` / `start_round` / 収穫 / `score_with_cards`）を通すテストを追加する。カード実装は変更しない。
- **対象10枚**: A008 食材かご / A012 水飲み場 / A038 羊の毛布 / A078 カヌー / A125 聖職者 / B013 家具職人小屋 / B061 三圃式農業 / C076 木材荷車 / D020 折り返し鋤 / E051 鯨油。エンジン経路を通すシナリオを追加する（PR #914 / #931 の対象カードとは重ならない）。
- **成果物**: `tests/card_scenarios/preset_mix_scenarios.rs`（新規、`fn <カードID>_<ケース名>()` 命名）、`tests/card_scenarios/harness.rs` にテスト専用ヘルパ4つ（`set_stable_animal` / `set_goods_on_card` / `goods_on_card` / `player_pastures_set_quantity_for_test`）、`tests/card_scenarios.rs` に mod 宣言。
- **境界条件**: 各カードについて成立ケースと同じ形の不成立ケース（ちょうど／1つ超過／1つ不足、対象外スペース、他プレイヤー、カード未プレイ）を対で置く。B061 は給餌の影響を避けるため絶対値ではなく「カードあり／なし」の食料差で検証する。
- **現在地**: テスト追加と検証が完了し、PR #941 を作成（**マージ禁止**）。Actions は rustfmt / clippy / cargo test / Pipeline gates / Python unittest / CI required すべて pass（run 48279240903 / 48279238031 / 48279238011）。
- **再開方法**: `git switch arena/43dbd7e2-agricola-re-ai` → `cargo test --test card_scenarios` → PR #941 の checks を確認。レビュー指摘は同じブランチへ追加コミット（`main` へは push しない）。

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

## data/deepai-ledger-status-sync-9 — 台帳と仕様JSONの実装状況 9枚突合（2026-12-03）

- **目的**: `data/bga-card-base-ledger.csv` が `not_started` のままの A015 / A018 / A023 / A024 / A025 / A026 / A085 / A087 / A118 について、コード内のID記載を「定義」「配線」「テスト・コメント等の言及」に分類し、台帳と `data/bga-card-specs/<ID>.json` の `review.implementation_status` を実態へ合わせる。
- **現在地**: 判定・反映・ローカルゲート完了。PR #612 作成済み（https://github.com/cueikusuta/agricola-re-ai/pull/612 、**マージ禁止**）。Actions は Rust CI / Pipeline Gates / BGA Card Spec Contract / Script test suites すべて success（run URL はPR #612 本文）。
- **判定**: 9枚すべて「`CardDefinition` / `PassiveRule` の定義あり＋効果が本番の dispatch / engine 経路に接続＋専用テストあり」。1枚ずつの根拠は `RESULT-deepai-ledger-status-sync-9.md`。
- **変更**:
  - 台帳 9行: `not_started` → `implemented`（他行はバイト単位で不変、`csv` 再出力で確認）。
  - `scripts/build_bga_card_specs.py`: A015/A018/A023/A024 に `implementation_status: implemented` を追加（`--force` 再生成で `not_started` に戻らないための source of truth）。
  - 仕様JSON: A015/A018/A023/A024 の `review.implementation_status` を `implemented` に更新。A025/A026/A085/A087 は既に `implemented`、A118 は既に `tested` のため仕様JSONは不変。
- **触っていない範囲**: A021（同じ `after_worker_space` 束だが依頼の9枚外・台帳 `not_started` のまま）、`docs/card-catalog-ae-preliminary.csv` などの別台帳、オープンPR #386 / #395 / #409 / #474 の差分。
- **再開方法**: `git switch data/deepai-ledger-status-sync-9` → `python tests/test_bga_card_specs_builder.py` → Pythonゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py`）。Rust 変更なしのため cargo は Actions に任せる。
- **次の一歩**: PR #612 の Actions 結果をPR本文へ追記。レビュー指摘は同じブランチへ追加コミット（main へは push しない）。

## audit/impl-fidelity-remaining-4 — 残り4枚の実装忠実度監査（A109・A157・C006・C007）

- **目的**: 依頼の22枚（本文27枚表記との差は依頼内不整合、後述）から既知の監査済み集合を除き、未監査の A109 小商人・A157 ボヘミアン・C006 石取り作業・C007 刈り鋏について、印刷カード本文と実コード（`src/cards/` の CardDefinition と `src/card_events.rs` / `src/engine.rs` / `src/model.rs` のハンドラ）を突き合わせ、確定できる誤りだけを直す。台帳 `implementation_status` は使わない（2026-12-07 の PR #548 で陳腐化の警告あり）。
- **除外した18枚**（監査済みのため再監査しない）: A012・A050・A063・A067・A075・A078・A080・A116・A119・A125（#411 A帯・#774）、A018・A024・A052（#738 の11枚チェック表）、A085（#774）、B057・B077・B118（#412 B帯・#774）、B122（#412 B帯）。
- **依頼本文の差**: 「監査の種になるカード23枚」とあるが列挙は22枚。未列挙の1枚は特定できないため、列挙22枚で作業し、PR本文に不整合を記録する。
- **実装確認（実コード）**: A109（`band_a.rs` 定義＋`card_events.rs` Phase 4b `AfterImprovementPlayedGain`）、A157（`presets.rs` 定義＋`StartRoundGainIfLessonsOccupants` ハンドラ）、C006・C007（`band_c.rs` 定義＋各ハンドラ）はいずれも現在の main で実装済み。C006/C007 にはオープンPRなし。PR #817（65枚）・#756（58枚）にも未収載。
- **発見した確定誤り2件**:
  1. A157: `Game::start_round` が `public.used` を消してからラウンド先頭ディスパッチを呼ぶため、本番経路では開始時条件を満たしても食料1が付かない（コード内コメントに needs_resolution として記録済み）。
  2. A109: `PlayMinorChoice` 経路（集会所・大進歩スペースで選択肢付き小進歩を出す操作）で `is_improvement_action=false` が渡され、A109 の発火スキャンが走らない。同じスペースの素の `PlayMinor` 経路は `true`。
- **C006・C007**: 仕様・実装とも印刷どおり（コスト・前提・量・pass-left・収穫・選択肢）。C007 の選択はエンジンが `PlayMinorChoice` で強制し、自動解決しない。一致として記録。
- **現在地**: 修正着手前。次の一歩は model.rs/engine.rs の2修正と回帰テスト追加、その後 fmt/clippy/targeted test、push と PR 作成（マージ禁止）。
- **結果**: A109 で確定誤り1件（`PlayMinorChoice` 経路で `is_improvement_action=false` → 改修済み、回帰テスト2件追加）、A157 で確定誤り1件（`start_round` の `used` クリア順序で本番経路不発 → スナップショット渡しで修正、回帰テスト2件追加）、C006・C007 は一致。ローカル検証: `cargo fmt --check` 成功、`cargo clippy --all-targets --all-features --locked -- -D warnings` 成功、`cargo test --test a157_bohemian` 2 passed、`cargo test --test ch04_after_improvement_played` 12 passed、`cargo test --test b049_scales` 12 passed、`cargo test --lib a157` 1 passed、`cargo test --lib start_round` 23 passed、`cargo test --test ch06_round_start_gains` 14 passed。全件は Actions に委ねる。

# アクションスペース効果の実装（区切り報告）

- ブランチ: `deepai/action-space-any-player`（起点 `origin/main` 3b3149c）
- 対象: 仕様JSON `data/bga-card-specs/` の `after_worker_space` / `on_use_*` / `on_action_space_used` / `other_player_*` を持つカードの洗い出しと、共通化できる一群の実装

## 1. 洗い出し結果

- アクションスペース関連の効果を持つカード: **171** 枚
- main で実装済み: **36** 枚
- 他セッションの未マージPRが触っている（対象外）: **10** 枚
- 本PRで実装: **4** 枚（A091 / B090 / B091 / E019）
- 残り（未着手・要判断を含む）: **121** 枚

## 2. 本PRで実装した一群（共通化）

「決まったスペースを使うたび、任意で（またはコストを払って）畑1を追加で耕す」効果を、
A018 車輪鋤の既存 `AfterWorkerSpacePlowFields` とは別の新variant
`AfterWorkerSpaceOptionalPlow { spaces, amount, cost, requires_occupied_space }` に集約した。

| ID | カード | 種類 | トリガー | コスト | 条件 |
|---|---|---|---|---|---|
| A091 | 焼畑農家 | 職業 | 森林・下草 | 食料3 | なし |
| B090 | 組合の鋤手 | 職業 | 耕作 | なし | 小麦の種がこのラウンドに使用済み |
| B091 | 鋤手助手 | 職業 | 日雇い | なし | なし |
| E019 | 牛突き棒 | 小改善（木1・1点・職業3） | 家畜市場 | 食料2 | なし |

共通化の要点:

- 畑位置の選択は既存の型付き `PendingKind::PlowFields` を再利用（A018 と同じ意思決定・同じ再開経路）。
- コストは `PlowFields` に `cost: Option<(Good, u32)>` として持たせ、**承諾したときだけ支払う**。空選択（辞退）では何も支払わない。
- A018 のハンドラから候補地列挙 `plowable_sites` と pending 生成 `queue_plow_fields_decision` を切り出し、両variantで共有。
- 何度でも発動する（A018 の「1ゲーム1回」「最初の手番」制約は付けない）。

## 3. 残りの未実装カード（要判断・別章・他セッション）

| ID | カード | 種別 | トリガー形状 | 備考 |
|---|---|---|---|---|
| A039 | 礼拝所 | minor_improvement | `after_worker_space[worker_space_used(space=this_card)&other_player_only()]->gain_resource:grain:1:owner/gain_points` |  |
| A046 | 蹄ナイフ | minor_improvement | `after_worker_space[worker_space_used(space=sheep_market)]->other:food:1` |  |
| A056 | かご | minor_improvement | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->exchange` |  |
| A072 | 石灰肥料 | minor_improvement | `after_worker_space[worker_space_used(spaces=western_quarry,eastern_quarry)]->other` |  |
| A073 | 農業用肥料 | minor_improvement | `after_worker_space[farmyard_unused_became_used()]->grant_action` |  |
| A082 | 労働証明書 | minor_improvement | `after_worker_space[accumulation_at_least(space=any_building_resource_space)]->other:1` |  |
| A095 | 釣り師 | occupation | `after_worker_space[worker_space_used(space=fishing)&accumulation_at_most()]->grant_action` |  |
| A107 | 待ち構え | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,clay_pit,reed_bank,western_quarry,eastern_quarry)&own_placement_index_this_round()&accumulati` |  |
| A108 | キノコ探し | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->exchange` |  |
| A113 | 異端教師 | occupation | `after_worker_space[worker_space_used(space=lessons)]->other:vegetable` |  |
| A114 | 季節労働者 | occupation | `after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| A115 | 森林官 | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->grant_action` |  |
| A124 | 石材研磨師 | occupation | `before_worker_space[round_space_in()]->gain_resource:stone:1` |  |
| A126 | 熟練職人 | occupation | `before_worker_space[round_in()]->gain_resource:{'op': 'table', 'args': ['round', {'1': 'wood', '2': 'clay', '3': 'reed', '4': 'stone'}]}:1` |  |
| A128 | 岸辺の建築士 | occupation | `after_worker_space[worker_space_used(space=reed_bank)&other_player_only()]->other` |  |
| A129 | 放浪者 | occupation | `after_worker_space[worker_space_used(spaces=farm_expansion,grain_seeds)]->other` |  |
| A137 | 川辺の羊飼い | occupation | `after_worker_space[worker_space_used(spaces=sheep_market,reed_bank)]->other` |  |
| A138 | もり打ち | occupation | `after_worker_space[worker_space_used(space=fishing)]->spend_resource:wood:1/gain_resource:food:expr/gain_resource:reed:1` |  |
| A142 | 紐編み | occupation | `after_worker_space[worker_space_used(space=reed_bank)&any_player()&reed_taken_at_least()]->other` |  |
| A146 | 倉庫管理係 | occupation | `after_worker_space[worker_space_used(space=fishing)&food_taken_in()]->gain_resource:{'op': 'table', 'args': ['food_taken', {'2': 'stone', '3': 'reed',` |  |
| A147 | 家畜追い | occupation | `after_worker_space[worker_space_used(spaces=sheep_market,pig_market,cattle_market)]->spend_resource:food:1/gain_resource:{'op': 'table', 'args': ['mar` |  |
| A149 | 塗装美術家 | occupation | `after_worker_space[worker_space_used(space=farmland)]->grant_action` |  |
| A150 | 舞台の裏方 | occupation | `after_worker_space[worker_space_used(space=farmland)&other_player_only()]->other` |  |
| A156 | 買い付け人 | occupation | `after_worker_space[other_player_uses(spaces=forest,clay_pit,reed_bank,western_quarry,eastern_quarry)]->spend_resource:food:1:other_player/other` |  |
| A158 | 台所の芸術家 | occupation | `after_worker_space[other_player_uses(space=forest)]->exchange` |  |
| A159 | 海の指物師 | occupation | `after_worker_space[other_player_uses(spaces=fishing,clay_pit)]->spend_resource:wood:1:owner/gain_resource:food:2:other_player` |  |
| A160 | リュート奏者 | occupation | `after_worker_space[worker_space_used(space=traveling_players)&other_player_only()]->gain_resource:food:1/gain_resource:wood:1 ;; after_worker_space[wo` |  |
| A161 | 菜園の世話人 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)&same_good_already_taken_this_work_phase()]->gain_resource:grain:1` |  |
| A162 | 森の監督者 | occupation | `passive[]->other ;; after_worker_space[worker_space_used(space=combined_reed_clay)]->gain_resource:clay:2/gain_resource:wood:3` |  |
| A163 | 熟練建築家 | occupation | `after_worker_space[worker_space_used(space=traveling_players)]->gain_resource:{'op': 'table', 'args': ['person_number', {'1': 'clay', '2': 'wood', '3'` |  |
| A168 | 動物訓練士 | occupation | `after_worker_space[worker_space_used(space=lessons)]->spend_resource:food:expr/gain_resource:{'op': 'table', 'args': ['lessons_animal', {'sheep': 'she` |  |
| B015 | 工作台 | minor_improvement | `on_play[]->discount_cost:2 ;; on_use_wood_accumulation[]->other` |  |
| B019 | 突き鋤 | minor_improvement | `on_play[]->other:2 ;; after_worker_space[worker_space_used(space=farmland)]->other` |  |
| B026 | 耕地の垣根 | minor_improvement | `on_use_grain_utilization[]->other` |  |
| B028 | 林学教育 | minor_improvement | `on_use_forest_accumulation[]->other` |  |
| B029 | 料理教室 | minor_improvement | `on_use_lesson_and_major_improvement[]->gain_resource:bonus_points:1` |  |
| B040 | 醸造所の池 | minor_improvement | `on_use_fishing_or_reed_accumulation[]->gain_resource:grain:1/gain_resource:wood:1` |  |
| B042 | 森の宿屋 | minor_improvement | `passive[space_is(space=forest_inn)]->other ;; after_worker_space[worker_space_used(space=forest_inn)]->exchange` |  |
| B043 | 料理店 | minor_improvement | `after_worker_space[worker_space_used(spaces=grain_seeds,vegetable_seeds)]->other:food:1` |  |
| B048 | 森の石 | minor_improvement | `on_play[]->other:2 ;; after_worker_space[worker_space_used(spaces=forest,copse,grove)]->gain_resource:food:1 ;; after_worker_space[worker_space_used(s` |  |
| B055 | 整備保証 | minor_improvement | `on_play[]->other:3 ;; after_worker_space[worker_space_used(spaces=forest,copse,grove)]->gain_resource:food:1 ;; after_renovation[]->other` |  |
| B056 | 小川 | minor_improvement | `after_worker_space[custom()]->gain_resource:food:1` |  |
| B087 | 日雇い農夫 | occupation | `on_use_day_laborer[]->grant_action` |  |
| B092 | 靴下編み | occupation | `on_action_space_use[is_cumulative_space()&round_at_least()]->grant_action` |  |
| B094 | 家畜警護 | occupation | `on_action_space_use[is_action_space()]->gain_resource:wood:2/grant_action` |  |
| B108 | かまど焚き | occupation | `on_action_space_use[is_cumulative_space()]->grant_action` |  |
| B112 | サイロ番 | occupation | `on_action_space_use[is_most_recently_revealed_action_space()]->gain_resource:grain:1` |  |
| B120 | 掃除屋 | occupation | `on_action_space_use[is_action_space_above_most_recent_round_space_card()]->gain_resource:clay:2` |  |
| B128 | 配管工 | occupation | `after_worker_space[worker_space_used(space=major_improvement)]->discount_cost:clay_or_stone:2/grant_action` |  |
| B130 | 汎農 | occupation | `after_worker_space[worker_space_used(spaces=grain_utilization,fencing)]->spend_resource:food:1/other` |  |
| B131 | 装備品揃え | occupation | `after_worker_space[worker_space_used(spaces=forest,copse,grove)]->grant_action` |  |
| B137 | 卸売業者 | occupation | `on_play[]->other ;; after_worker_space[round_space_in()]->gain_resource:vegetable:1 ;; after_worker_space[round_space_in()]->gain_resource:wild_boar:1` |  |
| B138 | 森の守護者 | occupation | `on_play[]->gain_resource:wood:2 ;; before_worker_space[other_player_uses(spaces=forest,copse,grove)&accumulation_at_least()]->spend_resource:food:1:ow` |  |
| B146 | イリュージョニスト | occupation | `after_worker_space[worker_space_used(space=cumulative_resources)]->other` |  |
| B147 | 緑衣の狩人 | occupation | `after_worker_space[worker_space_used(space=cumulative_wood)]->other` |  |
| B150 | 大規模農家 | occupation | `after_worker_space[worker_space_used(space=farm_expansion_or_major_improvement)]->other` |  |
| B152 | 駆け出し画家 | occupation | `after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| B156 | 倉庫番 | occupation | `after_worker_space[worker_space_used(space=material_market)]->other` |  |
| B166 | 牛飼いの女 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)]->other` |  |
| C015 | 猟師の囲い | minor_improvement | `before_worker_space[worker_space_used(space=pig_market)]->grant_action` |  |
| C019 | 耕運鋤 | minor_improvement | `on_play[]->other:4 ;; after_worker_space[worker_space_used(spaces=farmland)]->plow_field:expr` |  |
| C020 | もぐら鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=farmland,cultivation)]->plow_field:1` |  |
| C025 | 蒸気機械 | minor_improvement | `after_worker_space[worker_space_used(space=accumulation_any)]->grant_action` |  |
| C028 | 教師机 | minor_improvement | `after_worker_space[worker_space_used(spaces=major_improvement,renovation)]->spend_resource:food:1/grant_action` |  |
| C042 | 激しい空腹 | minor_improvement | `action_space_used[action_space_name(name=野菜の種)]->grant_action/gain_resource:1` |  |
| C045 | シチュー | minor_improvement | `action_space_used[action_space_name(name=日雇い労働者)]->modify_capacity:1` |  |
| C051 | 漁網 | minor_improvement | `after_worker_space[worker_space_used(space=fishing)&other_player_only()]->other` |  |
| C052 | 猟師の帽子 | minor_improvement | `after_worker_space[worker_space_used(space=pig_market)&any_player()]->gain_resource:food:expr` |  |
| C058 | 木彫 | minor_improvement | `after_worker_space[worker_space_used(space=forest)]->other:food:1` |  |
| C060 | 陶工の小窯 | minor_improvement | `on_play[]->gain_resource:food:5 ;; after_worker_space[worker_space_used(space=bake_bread)]->other` |  |
| C061 | ビールジョッキ | minor_improvement | `after_worker_space[worker_space_used(space=bake_bread)]->exchange` |  |
| C112 | 脱穀者 | occupation | `before_worker_space[worker_space_used(spaces=grain_utilization,farmland,cultivation)]->exchange` |  |
| C114 | 土壌科学者 | occupation | `after_worker_space[worker_space_used(spaces=clay_pit)]->exchange ;; after_worker_space[worker_space_used(spaces=western_quarry,eastern_quarry)]->excha` |  |
| C117 | 補助作業員 | occupation | `after_worker_space[raw_text()]->gain_resource:wood:1` |  |
| C138 | 家畜餌やり | occupation | `on_use_day_laborer[]->other` |  |
| C140 | 包装の達人 | occupation | `on_play[]->gain_resource:grain:1 ;; on_use_minor_improvement_space[]->other` |  |
| C145 | 森林評論家 | occupation | `after_worker_space[worker_space_used(spaces=grove,forest)&any_player()&other_of_pair_occupied(spaces=grove,forest)]->gain_resource:reed:1` |  |
| C148 | 泥だらけの入居者 | occupation | `after_worker_space[is_cumulative_space()]->other:clay ;; card_clay_reaches[card_clay_at_least()]->exchange` |  |
| C151 | 種まきの指導者 | occupation | `after_worker_space[worker_space_used(space=grain_utilization)&other_player_only()]->grant_action` |  |
| C152 | 人形使い | occupation | `after_worker_space[worker_space_used(space=traveling_players)&other_player_only()]->spend_resource:food:1:other_player/grant_action` |  |
| D016 | 木製ホエイ桶 | minor_improvement | `before_worker_space[worker_space_used(space=sheep_market)]->build_stable:1 ;; before_worker_space[worker_space_used(space=cattle_market)]->build_stabl` |  |
| D019 | 粉砕鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=clay_pit)]->spend_resource:clay:1/plow_field:1` |  |
| D028 | 書き机 | minor_improvement | `after_worker_space[worker_space_used(space=lessons)]->spend_resource:food:2/grant_action` |  |
| D073 | 補給ボート | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other` |  |
| D083 | 残飯 | minor_improvement | `after_worker_space[worker_space_used(space=fencing)]->gain_resource:wild_boar:1` |  |
| D090 | 鋤鍛冶 | occupation | `after_worker_space[worker_space_used(spaces=plow_land,cultivation)]->other` |  |
| D092 | 児童相談員 | occupation | `after_worker_space[round_number()&has_empty_room()]->other/gain_points` |  |
| D101 | 菓子職人 | occupation | `after_worker_space[worker_space_used(space=grain_utilization)]->other` |  |
| D103 | 運河の船頭 | occupation | `after_worker_space[worker_space_used(spaces=fishing,reed_bank)]->other` |  |
| D110 | 養魚家 | occupation | `after_worker_space[worker_space_used(spaces=reed_bank,clay_pit,forest)&accumulation_at_least(space=fishing)]->gain_resource:food:2` |  |
| D112 | 若い農夫 | occupation | `after_worker_space[worker_space_used(space=major_improvement)]->gain_resource:grain:1/grant_action` |  |
| D119 | 森の労役者 | occupation | `before_worker_space[worker_space_used(spaces=fence_build,build_room)]->other` |  |
| D137 | 交易教師 | occupation | `on_action_use[action_space_name(name=lesson)]->gain_resource:building_material_choice:2` |  |
| D138 | 動物好き | occupation | `on_action_use[action_space_name(name=animal_accumulation)&accumulation_space_has_exactly_one()]->gain_resource:same_animal_as_space:1/gain_resource:fo` |  |
| D141 | 種屋 | occupation | `on_play[]->gain_resource:grain:1 ;; on_action_use[action_space_name(name=sow_and_or_bake_bread)]->gain_resource:grain:1` |  |
| D144 | 水辺の労働者 | occupation | `on_action_use[action_space_name_in()]->gain_resource:reed:1 ;; on_action_use[round_number()]->gain_resource:reed:1` |  |
| D147 | 罠づくり | occupation | `on_action_use[action_space_name(name=day_laborer)]->other` |  |
| D150 | 信仰深い配偶者 | occupation | `on_action_use[action_type()&person_is_second_placed_this_round()]->other` |  |
| D151 | スピンドクター | occupation | `on_action_use[action_space_name(name=small_theater)]->other` |  |
| E015 | 釘入れかご | minor_improvement | `on_use_wood_accumulation[]->spend_resource:stone:1/grant_action` |  |
| E017 | 地ならし鋤 | minor_improvement | `after_worker_space[worker_space_used(spaces=farmland,cultivation)]->plow_field:2 ;; before_sow[]->other` |  |
| E033 | ビーバーの巣 | minor_improvement | `passive[]->other ;; after_worker_space[worker_space_used(spaces=reed_bank)]->gain_points` |  |
| E038 | 釣竿集め | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other ;; end_scoring[]->gain_points` |  |
| E040 | 蜂の彫像 | minor_improvement | `on_play[]->other ;; after_worker_space[worker_space_used(space=day_laborer)]->other` |  |
| E051 | 鯨油 | minor_improvement | `after_worker_space[worker_space_used(space=fishing)]->other:food ;; on_play_occupation[]->gain_resource:food:expr` |  |
| E055 | 石の堰 | minor_improvement | `on_use_fishing_or_reed_accumulation[space_is(space=fishing)]->gain_resource:food:expr` |  |
| E059 | 刃付き櫛 | minor_improvement | `on_use_day_laborer[]->gain_resource:food:expr` |  |
| E067 | 穀物袋 | minor_improvement | `on_use_grain_utilization[space_is(space=grain_seeds)]->gain_resource:grain:expr` |  |
| E075 | 石斧 | minor_improvement | `after_worker_space[worker_space_used(space=wood_accumulation)]->other` |  |
| E081 | 錬金術師の研究室 | minor_improvement | `on_use_this_card[]->other ;; on_use_this_card[user_is_not_owner()]->other:1` |  |
| E091 | 畑作り | occupation | `play_minor_improvement[improvement_is(name=joinery)]->other ;; harvest_use_joinery[]->other` |  |
| E092 | 村医者 | occupation | `use_family_growth[house_has_exactly_2_rooms()&house_surrounded_by_4_fields()]->other` |  |
| E115 | 種の下僕 | occupation | `after_worker_space[worker_space_used(space=grain_seeds)]->grant_action ;; after_worker_space[worker_space_used(space=vegetable_seeds)]->grant_action` |  |
| E116 | もみの木切り | occupation | `on_play[]->gain_resource:food:1 ;; after_worker_space[space_is_animal_accumulation()&worker_ordinal()]->gain_resource:wood:1 ;; after_worker_space[spa` |  |
| E121 | 丘の耕作者 | occupation | `on_action_space_used[action_space_name(name=小麦の種)]->gain_resource:brick:2 ;; on_action_space_used[action_space_name(name=野菜の種)]->gain_resource:brick:3` |  |
| E129 | 模倣者 | occupation | `on_action_space_used[round_in_range()&action_space_not_accumulating()]->other` |  |
| E130 | やり手 | occupation | `on_action_space_used[action_space_name(name=子供がほしい)]->other` |  |
| E131 | 市場長 | occupation | `on_action_space_used[action_space_name(name=小劇場)&last_person_of_round()]->move_card` |  |
| E160 | 海藻集め | occupation | `after_worker_space[worker_space_used(space=fishing)&other_player_only()]->gain_resource:food:1:acting_player/gain_resource:vegetable:1` |  |
| E161 | パン職人の長老 | occupation | `passive[]->other ;; after_worker_space[worker_space_used(space=elder_baker)]->gain_resource:grain:3 ;; passive[]->other` |  |
| E166 | 肉焼き名人 | occupation | `after_worker_space[worker_space_used(spaces=small_theater,fishing)]->exchange` |  |

### 他セッションの未マージPRと重なるため触っていないカード

A001(PR #358/389), A002(PR #389), A003(PR #389), A006(PR #389), A007(PR #389), A014(PR #539), A015(PR #539), A016(PR #494), A018(PR #539), A021(PR #539), A023(PR #539), A024(PR #539), A025(PR #538), A026(PR #538), A031(PR #405), A032(PR #405), A042(PR #411), A049(PR #405), A050(PR #389/405/411), A054(PR #502), A057(PR #481), A065(PR #467), A077(PR #411), A078(PR #389/405), A081(PR #505), A088(PR #494), A092(PR #386/395/404), A093(PR #539), A098(PR #405), A099(PR #406/467), A101(PR #406/467), A103(PR #386/395/404), A106(PR #406/467), A111(PR #539), A116(PR #411), A117(PR #406/467/478), A121(PR #328/477), A123(PR #539), A133(PR #405), A134(PR #448), A139(PR #497), A140(PR #467/477/505), A143(PR #327/388/389), A155(PR #406/467/478), A165(PR #502), B001(PR #328), B006(PR #414/477), B010(PR #358/478), B017(PR #477), B025(PR #502), B031(PR #506), B047(PR #477), B050(PR #412/477), B051(PR #477), B054(PR #538), B058(PR #478), B059(PR #478), B060(PR #477), B061(PR #328/412), B063(PR #477), B064(PR #389/405), B102(PR #422), B103(PR #502), B114(PR #405), B116(PR #502), B117(PR #538), B121(PR #389/405/422), B122(PR #414/478/505), B142(PR #478), B144(PR #414/478), B151(PR #538), B155(PR #502), B160(PR #538), C004(PR #406/477), C005(PR #406/477), C006(PR #406/480), C007(PR #406), C026(PR #502), C030(PR #491), C031(PR #480), C033(PR #480), C059(PR #546), C067(PR #405), C068(PR #406), C074(PR #321), C076(PR #321/389/406/422/491), C077(PR #321), C078(PR #321), C079(PR #321), C083(PR #389/391/406/491), C086(PR #502), C106(PR #321/328/389/406/422/477/491), C111(PR #321/328/389/406/422/477/491), C116(PR #321/328/332/340/344/389/406/422/477/491), C118(PR #321), C141(PR #388/389/405/411/422), C147(PR #389/391/406/422/477/491), D002(PR #497), D003(PR #497), D004(PR #414), D005(PR #406/414/477), D015(PR #539), D034(PR #491), D038(PR #486), D060(PR #506), D061(PR #389/405), D062(PR #502), D100(PR #406), D105(PR #406), D109(PR #328/406/428/477), D117(PR #502), E001(PR #538), E034(PR #467), E035(PR #467), E049(PR #539), E050(PR #467), E052(PR #539), E061(PR #548), E077(PR #482), E082(PR #502), E098(PR #327/328/332/344), E099(PR #327/328/332/344), E100(PR #327/328/332/344), E101(PR #327/328/332/344), E107(PR #406/422/467/480), E111(PR #328/406/422/467/538), E113(PR #406/422/467), E117(PR #328/331/406/422/467), E118(PR #406/422/467), E124(PR #506), ﻿C111(PR #549)

## 4. 未解決の質問チェックリスト（推測実装しない）

### 4-1. 他プレイヤーのスペース使用に反応する効果（共通機構が未整備）

main の `dispatch_after_worker_any_player` と `AfterAnyWorkerGain` は「誰でも（自分含む）使用時に自分が得る」形で、
E066 の「他人が使ったときだけ」、E160 の「使った本人が得る」、C145 の「隣接スペースが埋まっているとき」、D160 の「その人の初手のとき」を表現できない。
拡張方針（受取人・他人限定・隣接条件・初手条件）は設計判断が必要なので、今回は実装せず質問として残す。

| ID | カード | 文献で確定した内容 | 残る論点 |
|---|---|---|---|
| E066 | 穀物小屋 | 他プレイヤーが森林を使用したとき、所有者は小麦1（自分の使用では発動しない。ソロ時のみ自分の使用で発動） | ソロ補正をどう表現するか |
| C145 | 森林評論家 | 森/林が埋まっている状態で、他方のスペースを誰かが使ったら所有者は葦1 | 「隣接スペース」の対応表と、所有者自身の使用を含むか |
| E160 | 海藻集め | 他プレイヤーが漁場を使用したら、**そのプレイヤー**が食料1、所有者が野菜1 | 受取人が「行為者」になる新語彙が必要 |
| D160 | 助産師 | 他プレイヤーがそのラウンド最初の手番で家族を増やしたら所有者は小麦1 | 「初手」判定をどこで持つか |

文献: agricola.cloudfree.jp の各カードページ（E066 p=2687 / C145 p=2944 / E160 p=2593 / D160 p=2761）を日本語で要約したもの。

### 4-2. 今回の一群の周辺で残した判断

- C020 もぐら鋤: 印刷条件「ラウンド9以降にしか出せない」に対応するプレイ条件語彙が無いため未実装（仕様JSONも `needs_resolution`）。
- E017 地ならし鋤: 「畑2に置き換え（＝追加1）」に加えて「播種時に各畑へ置く数を1減らす」副作用があり、播種側の変更が必要なため未実装。
- D019 粉砕鋤: 支払った粘土を採取スペースへ戻す処理（累積への加算）が必要なため未実装。
- C019 耕運鋤: カード上に畑タイルを4枚置く機構（カード上スタック）が必要なため未実装。
- B090/B091/A091/E019 はすべて「任意」。空選択で辞退でき、辞退時はコストも発生しない（テストで担保）。

## 5. テスト

- `tests/ch03_optional_plow_cards.rs`: 9件（登録・形状、各カードの発動/不発動、コストが承諾時のみ引かれること、辞退で何も起きないこと、繰り返し発動）
- 既存の `tests/ch03_afterworker_space_cards.rs` 45件（A018 の回帰含む）と `verified_band_b_tests` 22件が緑

## 6. 現在地

- 実装・テスト・仕様JSONの `implementation_status` 更新まで完了。
- 次の候補: 4-1 の他プレイヤー反応系（受取人語彙の設計から）。


## docs/card-spec-inventory-all-840 — 全840枚の仕様棚卸し（未確定の理由と不足語彙の集計）

- **目的**: 全840枚について、仕様JSONの `review.status`、Rust 実装の有無、不足している語彙を一覧化し、カードごとに「仕様確定済みか／実装済みか／止まっている理由は何か」を記録した集計と一覧を文書として PR で出す。実装はしない（文書のみ）。
- **現在地**: 数え方を確定し、集計スクリプトを書いている途中。push/PR はまだ。
- **既存 PR との関係**: PR #922（未実装カード422枚の語彙不足の棚卸し、オープン）は未実装側の語彙不足を深掘りする文書。本作業は仕様ステータス×実装の全840枚マトリクスと、止まっている理由の6分類（仕様なし／効果未確定／効果なし／語彙不足／条件の語彙不足で止まる／準備完了）で、観点が異なる。#922 の文書名・集計対象（語彙不足項目のランキング）とは重ねていない。
- **数え方**: 宇宙は台帳840枚（A〜E 各168枚）。実装済みは `scripts/analyze_card_unlocks.py` の `extract_implemented_card_ids`（`src/cards` 本番コードのカードID文字列）259枚＋収穫処理でカードID分岐する3枚（D072・E058・E112）＝262枚。台帳・spec の `implementation_status` は使わない（実コードを正とする）。語彙不足は `find_missing_vocabulary` で測る（`play.prerequisites` の predicate、`effects[].trigger`、`conditions[].predicate`、`steps[].operation`、`params.kind`）。
- **初期集計**（main `a1859af8`）: 仕様JSON 816枚（`bga_checked` 504 / `needs_resolution` 297 / `partial` 15）、仕様なし24枚。未実装578枚のうち効果あり469枚→語彙不足409枚・315項目・のべ697件。`effects: null` 70枚、`effects: []` 20枚。
- **次の一歩**: 集計スクリプトを一時ファイルで実行し、生成した Markdown 一覧（集計表＋カード別表）を文書として置き、fmt 相当（Pythonゲート）の対象ファイルに触れていないことを確認して push/PR。
- **結果**: `docs/card-spec-inventory-all-840.md` を生成した（全840枚のカード別表＋集計）。要旨: 実装済み262枚（`src/cards` 259＋収穫処理3枚 D072・E058・E112）、未実装578枚。仕様JSON 816枚（確認済み504・未解決297・部分的15）、仕様なし24枚。未実装の内訳は語彙不足398・効果未確定69・準備完了60・仕様未作成23・効果なし16・プレイ条件の語彙不足12。不足語彙は上位検証側398枚で310項目・のべ686件。`validate_bga_card_specs.py` は errors [] で成功し、集計（816・504/297/15・仕様なし24）が文書と一致。準備完了かつ仕様確認済みの34枚は `analyze_card_unlocks.py` の Lane-B ready 一覧と完全一致。
