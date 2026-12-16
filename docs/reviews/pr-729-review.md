# PR #729 レビュー記録（Issue #1054 / tier-2）

- レビュー日: 2026-12-11（再検証: 2026-12-11 / `main` 更新後: 2026-12-11）
- 対象PR: [#729 Implement special field cards (B072, B113, B141, D025, D075, E068-E080)](https://github.com/cueikusuta/agricola-re-ai/pull/729)
- レビュー対象HEAD: `da8b7e452e8cb86f95b1141c07943c514c62fd45`（ブランチ `agricola/t_5e62b404-10`）
- 基準HEAD: `main` = `fd33f06`（2026-12-12 09:00 頃 +09:00 時点。本記録の初版は `main` = `e278d00`、その後 `06286e9` 時点で再検証）
- 基準: `AGENTS.md`（特に第2項 1 Issue = 1 ブランチ = 1 PR、第3項、第6項、第7項、第18項）、`docs/agents/reviewer.md`
- 判定: **マージ不可（Changes requested）**
- 記録の出所: 初版は PR #1070（ブランチ `review/issue-1054-pr-729`）。PR #1070 は作業ブランチが古い `main` から派生していたため、最新 `main` の小さなブランチへ内容を移植して置換した（`Supersedes #1070`）。

## 1. 差分の規模と範囲（`main` = `fd33f06` との比較）

| 項目 | 結果 |
| --- | --- |
| PR ページ表示 | 538 ファイル / 147 コミット / +25,539 −5,913（PR の base は `2cd95f77`） |
| 3点差分（`main...HEAD`） | **538 ファイル**（うち 678 ファイルが `main` と内容一致せず。`main` 側の削除・統合ファイルを含む） |
| `main` との乖離 | merge-base `cc0220f` に対し、`main` は **81 コミット**先行。`mergeable_state = dirty`（コンフリクト） |
| ディレクトリ内訳（3点差分） | `data/` 434、`tests/` 45、`docs/` 24、`src/` 22、リポジトリ直下 7、`scripts/` 4、`schemas/` 1、`.github/` 1 |

ブランチは `main` が持つ 81 コミット（例: `29e7f2f` #1056、`2d7112c` #412、`fcd1a5e` = #1101 のエンジン責務分割）を取り込んでおらず、逆にブランチ側には `main` 未取り込みのマージコミット（`a7f0c7bb` = #326、`e514f870` = #735、`39af6190` = #731、`8a767250` = #310）が混在している。そのため差分は「10枚のカード実装」に絞れない。

`main` との衝突はドライランで **30 パス**（`data/` 19、`src/` 7、`PROGRESS.md`、`docs/bga-card-effect-vocabulary.md`、`schemas/bga-card-spec.schema.json`、`scripts/build_bga_card_specs.py`）。衝突した `src/` は `card_events.rs`、`cards/band_a.rs`、`cards/band_b.rs`、`cards/mod.rs`、`engine.rs`、`policy.rs`、`registry.rs`。うち `src/engine.rs` は `main` で `src/engine/` 配下へ責務分割されたため、同じ解消を再現できない。

## 2. CI・マージ可否（対象HEAD `da8b7e45`）

| 項目 | 結果 |
| --- | --- |
| check-runs（9件） | すべて success（`CI required` / `cargo test` / `clippy` / `rustfmt` / `Pipeline gates (spec/catalog/blockers)` / `Python unittest discovery` / `bga-spec-contract` / `M1/M2/M7 seeded performance` / `Detect changed files`） |
| GitHub Actions の run | Rust CI [47611133086](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47611133086)、Pipeline Gates [47611133080](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47611133080)、Script test suites [47611133047](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47611133047)、BGA Card Spec Contract [47611133093](https://github.com/cueikusuta/agricola-re-ai/actions/runs/47611133093) |
| 補足 | 同じ SHA に Kiro Agent の check suite が `queued` のまま残っている（未完了） |
| GitHub 上の mergeable | **CONFLICTING**（`main` と衝突） |

対象HEADの CI は緑である。ただし `main` との衝突、および後述の P1 のため、このままではマージできない。

## 3. 指摘（重大度順）

### P1-1 マージコンフリクト

`mergeable_state = dirty`。merge-base `cc0220f` に対し `main` が 81 コミット先行している。`main` では `src/engine.rs` が `src/engine/` へ分割され、`band_a.rs`・`registry.rs`・`policy.rs` も変わっており、PR が触るファイルと 30 パスで衝突する。衝突を解消しない限りマージできない。

### P1-2 スコープ外の変更を大量に含む（第2項「1 Issue = 1 ブランチ = 1 PR」違反）

レビュー対象は10枚の特殊畑カードだが、差分は 538 ファイル・147 コミットに達する。特殊畑カードと関係しない次の変更が同一 PR に入っている。

- `src/breeding.rs`、`src/draft.rs`、`src/draft_game.rs`、`src/mcts.rs`、`src/evaluation.rs`、`src/policy.rs`、`src/registry.rs`、`src/card_events.rs`（大部分）
- `tests/card_scenarios/*`（band_a〜d、harness）、`tests/m11_draft_observation.rs`、`tests/ch11_unused_space_cards.rs` ほか
- A/B/C/D 各デッキの仕様JSON・台帳の一括更新
- `schemas/bga-card-spec.schema.json`（+296行）

ブランチの履歴には他作業のマージコミットが混在する（例: `a7f0c7bb` = #326、`e514f870` = #735、`39af6190` = #731、`8a767250` = #310。いずれも `main` 未取り込み）。その結果、レビュー対象を10枚に限定できない。

10枚そのものの変更は次の範囲に収まる。

- `src/`（実装本体）: `CardField` モデル（`src/model.rs`）、カード畑の播種（`src/engine.rs`）、`harvest_card_fields` とカード定義（`src/cards/mod.rs`・`band_b.rs`・`band_d.rs`・`band_e.rs`）、収穫フック（`src/harvest.rs`）、`OnPlayAllowSowOnPastures`（`src/card_events.rs`）
- `data/`: 対象10枚の `data/bga-card-specs/*.json` と、台帳 `implementation_status` の10行更新
- テスト: 上記 Rust ファイル内の `#[cfg(test)]` モジュール

### P1-3 作業用の一時文書がリポジトリ直下に追加されている

- `FREEBBUFF_RESEARCH.md`（+1,006行）
- `FREEBBUFF_REVIEW.md`（+188行）
- `result-freebuff.md`（+70行）
- `result-pr-overlap-map.md`（+73行）

いずれも引継ぎメモであり、リポジトリの文書ではない。削除が必要。なおリポジトリ直下には既存の `result-deepai-*.md` / `result-freebuff-impl-source-check.md` があるため、「直下に result があること」自体ではなく、PR が無関係な引継ぎメモを追加している点を問題とする。

### P1-4 保護パスの変更（第17項で許可されていない）

- `.github/workflows/pipeline-gates.yml`: コメント文言の変更に加え、**`merge_group:` トリガーを削除している**（`main` 側は #1056 で追加済み）。挙動が変わる変更であり、カード実装 PR に含めるべきではない。
- `AGENTS.md` 第6項: `card_text` 転記例外の追記（`main` の現行文と一致しない旧案）。リポジトリ全体の規約文書であり、カード実装 PR のスコープ外。

### P2-1 D025 の「職業1」を `PastureCapacity(0)` で表現している

`src/cards/band_d.rs` の D025 は `CardEffect::Passive { rule: PassiveRule::PastureCapacity(0) }` を「Mark as an occupation for occupation count」のコメント付きで持つ。実際の職業カウントは `CardKind::MultiType`（`src/cards/mod.rs` の `occupation_count`）で決まるため、この効果は死んだ効果であり、読み手に誤った意味を与える。削除するか、専用の語彙を用意すべき。

### P2-2 D025 の「大きい進歩のかまど」が大進歩側の状態に現れない

カード本文は「効果を持たない大きい進歩の『かまど』」だが、実装は `CardKind::MultiType` として小進歩扱いの前線カウント（`improvement_count_in_front`）に入るだけである。大進歩・かまどを要求する他カードの前提からは参照できない。

- `CardRequirement::CookingImprovements` は `player.improvements` の `Improvement::is_cooking()` だけを見るため、D025 はかまどとして数えられない。
- `Improvement` enum は固定の大進歩だけなので、D025 を「かまど」として大進歩側の状態に載せる語彙が現状存在しない。

仕様JSON（D025）も `count_as_major_improvement` / `improvement_type: oven` を宣言しており、実装と一致していない。`docs/design.md`・語彙側で扱いを決めたうえで、実装（または仕様）を合わせ、判断待ちとして Issue に残すこと。

### P2-3 E069 / E070 の任意効果が自動・無言で処理される（第3項にも抵触）

- **E069**「畑1を耕す**ことができる**」: 収穫時に耕せるなら無条件に耕す（`harvest_card_fields`）。可能なときに必ず実行されるため、プレイヤーの選択が消えている。選択肢として残すか自動化するかの決定が必要。
- **E070**「すぐにそれぞれ野菜か小麦を**まくことができる**」: 種がある場合に無条件で自動播種し、種がない場合は何も通知しない。発火条件も「このカードから最後の作物を取り除いたとき」であり、収穫以外の除去経路（例: 回転鋤での引き抜き）を対象にしていない。
- 両カードの HEAD 側仕様JSONは `optional: false` / `decision_owner: none` に書き換えられている（merge-base では E070 が `optional: true` / `decision_owner: owner`）。本文は任意効果であり、仕様JSONが実装に合わせて任意性を落としている点を問題とする。
- E072 は条件成立時に自動で食料1を獲得する（本文は強制効果なので妥当）。

任意（`できる`）効果を自動化するかはプレイヤー選択の意味論に関わる。方針を決め、仕様JSONの `optional` と実装を一致させるべき（第3項に従い推測で確定しない）。

### P2-4 E080 の石材を `Crop::Vegetable` で表現している

`allowed_crops = [Vegetable]`、`sown_like = Vegetable`、`sow_good` / `harvest_good = Stone`。支払い・収穫は石材で正しいが、播種の選択肢・AI観測には「野菜」として現れる。語彙として許容するか、`Crop` の扱いを設計に残すべき（同様に D075 / E068 は木材を `Crop::Grain` で表現している）。

### P2-5 カード畑・牧場への播種が対話経路から到達できない

`Plant { card_field_id, pasture_id }` は `engine::sow` が処理するが（`src/engine.rs`）、エンジン外からその ID を供給する経路がない。

- `DetailHints` は `plow_cells` / `room_cells` / `stable_cells` / `sow_fields` のみで、カード畑・牧場の候補を返さない。
- `web/index.html` の `parsePlant()` は `{cell, crop}` だけを作り、`card_field_id` / `pasture_id` を送らない（カード畑用の入力欄もない）。
- `src/policy.rs` の `SimpleDetails` は常に `card_field_id: None` / `pasture_id: None` を設定する。
- `engine::can_sow` は農場グリッドの空畑だけを見るため、カード畑・牧場だけを持つ場合に種まきアクション自体が合法判定に現れない。

結果として D075 / E068 / E069 / E070 / E072 / E080 / B072 の効果は、テスト（例: `src/cards/band_d.rs` の `engine::sow` 直呼び）以外では到達できない。設計判断（自動発動か選択か）を決めたうえで対話経路を接続するか、「未接続である」ことを PR・Issue に明記する必要がある。

### P2-6 複合カードの「種別」と台帳の状態が食い違う

- 台帳 `data/bga-card-base-ledger.csv` の D025 は `kind = multi_type` / `cost = unknown` / `printed_points = unknown` のまま、PR は `implementation_status = implemented` に更新している（`points` だけ 0 に確定）。一方、仕様JSONの `play.action` は `special` から `minor_improvement` へ、`cost` は `[]` へ変更されている。台帳の `kind` / `cost` を確定させないまま `implemented` とするのは状態の意味を曖昧にする。
- 10枚すべてで `implementation_status` は `implemented` に更新されているが、P2-5 のとおり対話経路が未接続であり、実施済み範囲を PR 本文・Issue で限定して記録する必要がある。

### P3-1 `card_fields` の状態整合と整合性ハッシュ

- `PlayerHashMaterialV5` と `validate_player_state` は `card_fields` を検査しないため、`card_fields` を改竄しても `state_hash` / `integrity_hash` で検出されない。
- B072 の牧場播種は容量を播種時に検査しない。また `pasture_id` は柵の再構築で振り直される可能性があり、ID の安定性の検討課題が残る（いずれも Issue #728 の残債であり、本レビューでは追加指摘として記録する）。

## 4. 実装内容の確認結果（本文との整合を確認した点）

- B072: 1〜2マスの牧場に播種でき、牧場は畑としてカウントされ、播種した作物は `harvest_card_fields` で収穫される。牧場数の上限はない（本文どおり）。
- B113: 食料1→小麦1 / 食料3→野菜1 の選択と、畑1（小麦・野菜を播種可能）。
- B141: レンガ0/1/3→小麦1/2/3 の選択と、畑1。
- D075: コスト食料1・前提職業1・1点（台帳一致）、木材を小麦のように播種・収穫し、畑2相当（`planting_multiplier = 2`）で植える。
- E068: 木材を小麦のように播種・収穫し、最後の木材の収穫で野菜1。
- E072: 畑1・コスト木材1・前提職業2・1点、収穫時に品物1以上で食料1。
- E080: 石材のみを播種でき、畑3相当（`planting_multiplier = 3`）で植え、野菜のように収穫する。
- コスト・点数・前提は台帳の `cost` / `prerequisite` / `printed_points` 列と一致（台帳・仕様ゲートも success）。
- カードID・効果文言の公式原文は入れていない（第6項）。`src/` 内に日本語のカード本文引用はない。台帳 `card_text` は第6項の例外（`source_url` 付き転記）の範囲内。

## 5. 結論とお願い

10枚の効果の向き（コード側の骨格）はおおむね本文に沿っており、CI も緑である。しかし **P1-1〜P1-4 のためマージできない**。解消には次のどちらかを選ぶ必要がある。

1. `main` 最新に載せ替えた小さなブランチを作り直す。含めるのは次の範囲に限定する。
   - `src/model.rs`（`CardField` と `pasture_capacity`）、`src/engine.rs`（カード畑・牧場への播種）、`src/cards/mod.rs`（`harvest_card_fields`）、`src/cards/{band_b,band_d,band_e}.rs`、`src/harvest.rs`、`src/card_events.rs`（`OnPlayAllowSowOnPastures`）
   - 対象10枚の `data/bga-card-specs/*.json` と台帳10行
   - 上記 Rust ファイル内のテスト
   - `FREEBBUFF_*`・`result-*.md`・`.github/workflows/`・`AGENTS.md`・`schemas/` の変更は含めない。
2. 本PRから当該コミットだけを `git cherry-pick` して、マージコミットを持たない新しいブランチを作る。

どちらの場合も、`main` 最新への rebase 後に Actions を再実行し、P2（任意効果・語彙・到達経路・台帳状態）の扱いを Issue または PR に記録すること。P2-3 / P2-4 / P2-5 / P2-6 は「実装と本文・台帳・経路の一致」に関わるため、PR 本文の「曖昧なルール」欄で扱いを明示する。
