# E160 海藻集め — PR #778 切り分け監査

## 結論

現行 `main` の E160 定義を、リポジトリに転記されたカード本文、E160 仕様JSON、E160 の効果テスト記録と照合した。職業・カード固有コストなし・印刷点0・場に残るという定義、および発動スペース、発動対象、二つの報酬の受取人に、確認できる本文との不一致は見つからなかった。効果は `OtherPlayerReactionCard` のイベント反応として実装されており、静的な実装差分レポートの `effect-hook-differs-from-spec` はフックの抽象化名の違いであって、実際の発動条件の差ではないと確認した。このため動作定義は変更せず、この監査記録を追加する。

## 重複・実行状況

- PR #778 の全オープンPR一覧を調べ、本文に `Part of #778` と `E160` の両方を含む別の開いている切り分けPRは見つからなかった。親PR #778 自体は除外した。
- GitHub Actions の実行中・キュー中一覧に、E160 または PR #778 の切り分けと識別できる実行はなかった。確認した一覧には他カードの実行があるが、E160/Hermes の実行を示すものではない。Hermes の非公開実行状態はこの環境から直接照会できないため、非公開盤に running がないと断定はしない。確認可能な GitHub 状態では重複PR・進行中の E160 実行は発見していない。
- 着手ラベル `atelier:external` は指定された REST API で PR #778 に付与済み。解除していない。

## PR #778 の差分範囲

- `gh api repos/cueikusuta/agricola-re-ai/pulls/778/files` をページングしてファイルごとの一覧を取得した。`gh pr diff` による全体diff取得はしていない。
- compare API `main...feat/endgame-scoring-cards-11` の結果は `diverged`、merge base は `56466430c4d72d42b5621ae0826009b87d1c2af7`（186 commits ahead / 707 behind）だった。
- PR本文の対象11枚に E160 は含まれず、E160 の仕様JSON・反応実装・反応処理ファイルへの変更もなかった。差分に現れる `src/cards/band_e.rs` は E077 の定義・テスト追加であり、E160 定義を変更していない。E160 が PR #778 の実装から移植可能な差分はない。

## 印刷本文・現行定義の照合

照合対象は `data/bga-card-base-ledger.csv` の E160 行に記録されたカード本文、`data/bga-card-specs/E160.json`、`data/bga-card-tests/E160.json`、および現行 Rust 定義と反応解決コードである。台帳の本文は「他のプレイヤーが累積スペース『漁』を使用するたびに、そのプレイヤーは追加で食料1を得る。あなたは野菜1を得る。」と転記されている。

| 観点 | 本文・仕様 | 現行 `main` の定義・処理 | 判定 |
| --- | --- | --- | --- |
| 種別・コスト・印刷点 | 職業、カード固有コストなし、0点 | `src/cards/band_e.rs::verified_band_e_cards` の E160 は `Occupation`、`cost: []`、`points: 0` | 一致 |
| プレイ後 | 場に残る | `PostPlayDestination::PlayedArea` | 一致 |
| 発動条件 | 他プレイヤーが累積スペース「漁」を使うたび | `e160_kelp_gatherer_rules` は `ActorScope::OtherPlayersOnly` と `ReactionCondition::SpaceIn([Space::Fishing])` を指定。反応ディスパッチは同じアクションの反復イベントを識別して処理する | 一致 |
| 行動者への報酬 | 行動者が追加で食料1 | E160 の一方の反応は `ReactionRecipient::ActingPlayer`、`Good::Food`、量1 | 一致 |
| 所有者への報酬 | 所有者が野菜1 | もう一方の反応は `ReactionRecipient::CardOwner`、`Good::Vegetable`、量1 | 一致 |
| 所有者自身の「漁」 | 「他のプレイヤー」が条件なので発動しない | 両反応とも `OtherPlayersOnly`。既存の `e160_kelp_gatherer_grants_food_to_actor_and_vegetable_to_owner` が所有者自身の使用は無報酬であることを確認 | 一致 |

E160 の対象テストには `data/bga-card-tests/E160.json` の `E160-other`（行動者に食料1・所有者に野菜1）と `E160-owner`（所有者自身が使った場合は両報酬なし）がある。Rust の `src/other_player_reactions.rs` にも受取人の分離と、他プレイヤーのみを対象とする回帰テストがある。

## 仕様メタデータと典拠上の注意

`data/bga-card-specs/E160.json` は `review.status: needs_resolution`、`implementation_status: not_started` とし、行動者を受取人とする語彙の表現を未解決として記録している。一方、現行の `docs/bga-card-effect-vocabulary.md` は `target: acting_player` と所有者への併給を既存語彙として説明し、Rust の `OtherPlayerReactionCard` は二つの受取人を明示している。これは仕様メタデータの未同期・旧未解決記録であり、今回検査した実行時の発動条件・対象範囲・コストがカード本文と異なる根拠ではない。本監査では指定範囲外の仕様ステータス変更を行わず、`bga_checked` とも扱わない。

- 本文の照合はリポジトリ内の台帳転記に基づく。E160 仕様JSONが参照する `https://agricola.cloudfree.jp/?p=2593` は第三者のBGAカードWiki（二次資料）であり、公式一次出典として扱わない。
- この監査ではLookout公式カード画像・公式ルール原本を直接閲覧していない。したがって、台帳の転記が公式印刷物と一致することを独立に認証したとは主張しない。

## 変更・検証

- 変更は本監査記録のみ。`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい artifact も追加していない。
- ローカル Rust ツールチェーンの導入および `cargo` 実行は指示どおり行わない。
- `git diff --check` と GitHub Actions の `Rust CI` / `CI required` はPR作成後に確認し、結果をPRに記録する。
