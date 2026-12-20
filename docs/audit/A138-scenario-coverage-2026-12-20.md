# A138 もり打ち：シナリオテスト追加

## 着手時の確認

- ベース：最新 `origin/main` = `a8ed56a36d2af711071427d8013d37ce64184b73`（2026-12-20取得）。セッション専用ブランチで作業。
- open PR 全87件を GitHub API のページネーションで取得し、タイトルに A138 と「シナリオ」または「テスト追加」を含むものが無いことを確認した。
- `data/bga-card-base-ledger.csv` と `data/bga-card-specs/A138.json` はいずれも `implementation_status: not_started`。`docs/card-catalog-ae-audit.csv` は `unverified`、予備台帳も未実装または未照合であり、テスト済みの記録は無かった。
- main の `src/cards/band_a.rs` / `verified_band_a_cards()` に定義が存在するため、前提不足Issueではなく本PRでシナリオを追加する。
- `ai_tasks.py queue --summary` は sandbox の gh が `--slurp` 非対応のため直接取得に失敗。`gh api --paginate` で取得した全件を `queue --summary --input` に渡して確認した（87件）。

## 仕様・典拠と既存テスト

- 正とした資料：`data/bga-card-specs/A138.json`、および `scripts/card_spec_diff.py A138` で個別確認したベース台帳のカード本文転記。
- 本文の要約：所有者が漁を使うたび、任意で木材1を追加支払いし、家族人数に等しい食料と葦1を得る。漁の通常収入とは別の効果であり、他人の漁や単なる食料獲得は対象ではない。
- JSON の `after_worker_space` / `after_event` / `every_use` / `owner` / `optional` と、定義の `AfterWorkerOptionalPayForFoodPerPersonAndGood` は一致。3・4人用であることも既存の人数適格性テストで確認されている。定義と本文の食い違い修正は無い。
- 外部の印刷画像・公式PDFは今回直接取得していない。JSONの調査元 `https://agricola.cloudfree.jp/?p=3287` と英語一覧は二次資料であり、今回の一次資料の直接閲覧と同一視しない。本文・画像の新規転載は行わない。
- `docs/rule-decisions.md` に A138 固有の例外判断は見つからなかった。今回の対象内で未解決のルール解釈は無い。
- 既存の `a138_harpooner_is_available_only_for_three_or_four_players` は2人不適格と3・4人適格を検証する。
- 既存の `a138_harpooner_offers_optional_wood_for_food_per_person_and_reed` は、人数条件を取り除いた2人用定義で正例を検証し、承認を低水準の効果関数に直接渡している。辞退・不成立・実際の決定解決と再開は不足していた。
- `src/cards/spend_resource_tests.rs` のA138関連検査は登録存在確認であり、合成カードによる汎用消費テストをA138自身のシナリオとしては扱わない。

## 追加シナリオ

配置先：`src/cards/band_a.rs` の `a138_scenario_tests`。A138は `verified_band_a_cards()` から定義を変更せず取得し、他のカードは効果を持たない手札補充用定義とする。固定seedは `0xA138`。主な経路は `Game::apply_with_decisions` → `resolve_pending_and_resume`。

1. **承認・コスト・家族人数の境界**：3・4人戦 × 家族2・3・5人 × 木材1・3の12通り。漁の食料3を先に受け取り、停止中は木材・葦が不変。承認で木材をちょうど1払い、食料はプレイヤー数でも残り配置人数でもなく所有者の全家族人数分、葦は人数によらず1。他プレイヤーの資源は不変、再開後も配置は1人分だけ。家族人数は増員後を模した効果用状態であり、家族増員アクション自体のテストではない。
2. **辞退**：木材・食料ボーナス・葦は増減せず、漁の通常食料だけ保持。手番再開・pending消去を確認し、二重解決で追加収入が発生しないことも検証。
3. **木材不足**：木材0では選択を提示しない。食料・葦・レンガ・石材を持っていても木材の代用にならず、通常の漁収入だけを得る。
4. **対象スペースの境界**：木材を得る森、食料を得る日雇い労働者、葦を得る葦原では発動せず、それぞれの通常収入だけを得る。
5. **所有者の境界**：他プレイヤーが支払える木材を持って漁を使ってもA138を提示しない。所有者は支払わず受益せず、使用者には通常収入だけ。
6. **プレイ前後のタイミング**：A138が手札にあるだけでは漁で発動しない。職業アクションで実際に出しても即時収入・木材支払いは無く、その後の所有者の漁で初めて提示・支払い・獲得が起きる。
7. **毎回の使用・ラウンド境界**：初回の承認と辞退の両方について、通常の6人分の配置を通じて次ラウンドまで進め、再び漁を使うと選択・支払い・獲得が起きることを検証。一度きりの効果ではなく、辞退による恒久失効も無い。

## 変更範囲と検証

- A138以外の定義・エンジン挙動は変更しない。
- A138の台帳・仕様の実装状態を同時に `tested` へ更新。既存builderのA138エントリにも同じ状態を記録して再生成を一致させる。公式照合状態や適格性の根拠は昇格させない。
- 保護対象 `.github/workflows/`、`Cargo.toml`、`tests/` は変更しない。新しいartifactや検証基盤は追加しない。
- ローカルでは `git diff --check`、`python scripts/check_bga_card_status_consistency.py`、`python scripts/validate_bga_card_specs.py`、builderのPython unittest（3件）を実行。Rustツールチェーンの導入、cargo/rustcの実行は行わない。
- Actionsの生ログ配信先へ接続できないため、A138の7シナリオに限ってpanicメッセージをChecksのannotationにも出力する小さな診断ヘルパーを付けた。プロセス全体のpanic hookは変更せず、元のpanicを再送出してテスト失敗を保持し、artifactも作らない。
- 初回CIのrustfmt差分、builder再生成の `A138: committed spec differs from the builder output` を修正。停止中の配置カウンタはエンジンの完了経路を確認して0・再開後1へ修正した。その後の `cargo test` のannotation `no entry found for key` に基づき、空の漁累積がマップから削除されることを考慮して、キー欠落を0として検証するよう修正した（効果のない正常動作をテスト失敗にしない）。
- Rust検証はPR作成後のGitHub Actions `Rust CI` で実施し、対象HEAD・実ジョブの結論・run URLをPR本文に追記する。既存の変更パス判定でbandファイルのみのRust変更は性能ジョブが省略されるため、性能確認は既存workflowの手動実行で補完する。
- 本変更はテストと検証台帳の更新のみ。独立レビューは未実施であり、CI/自己レビューで代替したとは扱わない。PRはマージせず提出する。
