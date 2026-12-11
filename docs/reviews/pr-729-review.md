# PR #729 レビュー記録（Issue #1054 / tier-2）

- レビュー日: 2026-12-11
- 対象PR: [#729 Implement special field cards (B072, B113, B141, D025, D075, E068-E080)](https://github.com/cueikusuta/agricola-re-ai/pull/729)
- レビュー対象HEAD: `da8b7e452e8cb86f95b1141c07943c514c62fd45`（ブランチ `agricola/t_5e62b404-10`）
- 基準: `AGENTS.md`（特に第2項 1 Issue = 1 ブランチ = 1 PR、第6項、第7項、第18項）、`docs/agents/reviewer.md`
- 判定: **マージ不可（Changes requested）**

## 1. CI・マージ可否

| 項目 | 結果 |
| --- | --- |
| 対象HEADの check-runs（9件） | すべて success（`CI required` / `cargo test` / `clippy` / `rustfmt` / `Pipeline gates` / `Python unittest discovery` / `bga-spec-contract` / `M1/M2/M7 seeded performance` / `Detect changed files`。run 47611133086 ほか） |
| GitHub 上の mergeable | **CONFLICTING**（`main` と衝突） |
| `main` との乖離 | merge-base `cc0220f` に対し、`main` は 68 コミット先行 |

CI は緑だが、`main` と衝突しているためそのままではマージできない。

## 2. 指摘（重大度順）

### P1-1 マージコンフリクト

`mergeable = CONFLICTING`。`main` 側の 68 コミットとの衝突を解消しない限りマージできない。

### P1-2 スコープ外の変更を大量に含む（1 Issue = 1 PR 違反）

PR の差分（`cc0220f..da8b7e45`）は **538 ファイル / 147 コミット**。うち `src/` 22 ファイル、`tests/` 45 ファイル、`data/` 434 ファイル。

ブランチのログには他作業のマージコミットが含まれる（例: `a7f0c7bb Merge pull request #326`、`e514f870 Merge pull request #735`（draft 10-7）、`39af6190 Merge pull request #731`、`8a767250 Merge pull request #310`）。その結果、特殊畑カードと無関係な次の変更が同一PRに入っている。

- `src/breeding.rs`、`src/draft.rs`、`src/draft_game.rs`、`src/mcts.rs`、`src/evaluation.rs`、`src/policy.rs`、`src/registry.rs`
- `tests/card_scenarios/*`（band_a〜d、harness）、`tests/m11_draft_observation.rs`、`tests/ch11_unused_space_cards.rs` ほか
- A/B/C/D 各デッキの仕様JSON・台帳の一括更新（`bga_checked` 化など）

カード実装の本体（`src/cards/`、`src/model.rs` の `CardField`、`src/engine.rs` の `sow`、収穫）は妥当な範囲だが、レビュー対象を10枚のカードに限定できない。

### P1-3 作業用の一時文書がリポジトリ直下に追加されている

- `FREEBBUFF_RESEARCH.md`（+1006行）、`FREEBBUFF_REVIEW.md`（+188行）、`result-freebuff.md`、`result-pr-overlap-map.md`

引継ぎメモであり、リポジトリの文書ではない。削除が必要。

### P1-4 保護パスの変更

- `.github/workflows/pipeline-gates.yml`（コメントのみ、挙動変更なし。ただし保護パス）
- `AGENTS.md`（1行）

挙動変更はないが、カード実装PRに含めるべきではない。

### P2-1 D025 の「職業1」を `PastureCapacity(0)` で表現している

`src/cards/band_d.rs` の D025 は `CardEffect::Passive { rule: PassiveRule::PastureCapacity(0) }` を「Mark as an occupation for occupation count」のコメント付きで持つ。実際の職業カウントは `CardKind::MultiType`（`src/cards/mod.rs` の `occupation_count`）で決まるため、この効果は死んだ効果であり、読み手に誤った意味を与える。削除するか、専用の語彙を用意すべき。

### P2-2 D025 の「大きい進歩のかまど」が大進歩側の状態に現れない

カード本文は「効果を持たない大きい進歩の『かまど』」だが、実装は `CardKind::MultiType` として小進歩扱いの前線カウント（`improvement_count_in_front`）に入るだけである。大進歩・かまどを要求する他カードの前提からは参照できない。`docs/design.md`/語彙側で扱いを決める必要がある（未実装なら Issue に残す）。

### P2-3 E069 / E070 / E072 の任意能力が自動・無言で処理される

- E069「畑1を耕す**ことができる**」: 耕せるなら無条件に耕す（`harvest_card_fields`）。
- E070「すぐにそれぞれ野菜か小麦を**まくことができる**」: 種がある場合に無条件で自動播種し、種がない場合は何も通知しない。また発火条件は「このカードから最後の作物を取り除いたとき」に限定されており、収穫以外の除去経路は対象外。
- E072 は条件成立時に自動で食料1を獲得（本文は強制効果なので妥当）。

任意（`できる`）効果を自動化するかはプレイヤー選択の意味論に関わるため、方針を決めて仕様JSONの `optional` と実装を一致させるべき。

### P2-4 E080 の石材を `Crop::Vegetable` で表現している

`allowed_crops = [Vegetable]`、`sown_like = Vegetable`、`sow_good`/`harvest_good = Stone`。支払い・収穫は石材で正しいが、播種の選択肢・AI観測には「野菜」として現れる。語彙として許容するか、`Crop` の扱いを設計に残すべき（同様に D075/E068 は木材を `Crop::Grain` で表現）。

## 3. 実装内容の確認結果（問題なしとした点）

- B072: 1〜2マスの牧場に播種でき、牧場は畑としてカウントされ、播種した作物は `harvest_card_fields` で収穫される。`pasture_sow_allowed` はフラグのみで牧場数の上限なし（本文どおり）。
- B113: 食料1→小麦1 / 食料3→野菜1 の選択と、畑1（小麦・野菜を播種可能）。
- B141: レンガ0/1/3→小麦1/2/3 の選択と、畑1。
- D075: コスト食料1・前提職業1・1点（台帳 `food:1`、`職業1`、点数1と一致）。木材を小麦のように播種・収穫し、畑2相当（`planting_multiplier = 2`）で植える。
- E068: 木材を小麦のように播種・収穫し、最後の木材の収穫で野菜1。
- E080: 石材のみを播種でき、畑3相当（`planting_multiplier = 3`）で植え、野菜のように収穫。
- コスト・点数・前提は台帳の `cost`/`precondition`/`points` 列と一致（台帳・仕様ゲートも success）。
- カードID・効果文言の公式原文は入れていない（第6項）。

## 4. 結論とお願い

コードの中身（10枚の効果）はおおむね本文に沿っており、CI も緑である。しかし **P1-1〜P1-4 のためマージできない**。次のどちらかを選ぶ必要がある。

1. `main` 最新に載せ替えた小さなブランチを作り直す。含めるのは `src/cards/{band_b,band_d,band_e}.rs`、`src/cards/mod.rs`（`CardField` と `harvest_card_fields`）、`src/model.rs`、`src/engine.rs`（`sow`）、`src/harvest.rs`、10枚分のテスト、該当する仕様JSON・台帳行のみ。`FREEBBUFF_*`・`result-*.md`・`.github/workflows/`・`AGENTS.md` の変更は含めない。
2. 本PRから当該コミットだけを `git cherry-pick` して新しいブランチを作る（マージコミットを持ち込まない）。

どちらの場合も、`main` 最新への rebase 後に Actions を再実行し、P2 の扱い（任意効果・語彙）をIssueまたは本PRに記録すること。
