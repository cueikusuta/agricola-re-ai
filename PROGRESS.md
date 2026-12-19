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
- [x] 第1章 A帯（29枚）: A042/A077 を修正、ほか記録（PR作成）
- [x] 第2章 B帯（21枚）: B050（印刷点1）・B061（前提 職業3）を修正（PR作成）
- [ ] 第3章 C帯（10枚）
- [x] 第4章 D帯（8枚）: D004/D005/D105/D100 を修正（PR作成）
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

## E017 地ならし鋤（PR #900 の移植・置換PR）

- E017 地ならし鋤（木1・職業2・小改善）: 「畑」か「耕作」のアクションスペースを使うたび畑2を耕せ、種まきのたび各畑へ置く品物を1減らす。
- 畑2は汎用語彙 `CardEffect::PlowField { trigger: AfterWorkerSpaces { spaces: [Farmland, Cultivation] }, amount: 1, optional: true }`（既定の1枚に加え追加1枚）で表現。A018 の「1ゲーム1回」「ラウンド先頭プレイヤー」制約は掛けない。
- 播種ペナルティは新 `PassiveRule::SowFieldGoodsReduction { per_field: 1 }` を3つの排他match（`cards::apply_on_play_effects_at_round`・`card_events::handle_passive`・`card_events::apply_on_play_effects_legacy`）に配線し `Player::sow_yield_delta` を減算する（穀物3→2・野菜2→1、支払いは従来通り1品物／畑）。
- PR #1740 の engine固有経路（`Detail::PlowTwo` / `Detail::CultivateTwo` と `may_plow_two` ゲート）は汎用語彙への移行に伴い停止（`may_plow_two` は常時 false、Detail 自体は保存互換のため保持）。`tests/e2e/e017-skimmer-plow.test.cjs` は旧UI経路（`#skimmerSecond`）を前提とするため後続のe2e改修が必要（本PRは web-e2e の対象パスを変更しないため Checks には現れない）。
- 旧 `PassiveRule::SkimmerPlow` は削除し、`src/engine.rs`・`src/model.rs` の参照も新語彙へ移行。台帳・仕様JSONは main の `tested` を維持（PR #900 の `implemented` への差し戻しと eligibility の `unknown` 化は不採用）。`docs/card-implementation-diff.{json,md}` は本ツリーから再生成。
- テスト: `tests/e017_skimmer_plow.rs`（11件: 登録形状、畑／耕作での追加1枚と辞退、非先頭プレイヤー発動、繰り返し発動、他スペース無反応、穀物3→2・野菜2→1、Cultivation 播種、通常播種の対照）を移植し現行API（`CardPool::new` は2引数、E017の登録先は `verified_band_e_cards`）に追従。回帰で `tests/t_62a1e802_field_crop_batch3.rs` のE017播種ペナルティを確認。プール（カードID構成）は不変のため `m6_verified_pool`・MCTSダイジェストは影響を受けない。
