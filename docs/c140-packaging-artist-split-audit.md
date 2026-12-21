# C140 包装の達人 — PR #2153 切り分け監査

監査日: 2026-12-21 (UTC)
対象: PR #2153（`arena/1ed976ca-agricola-re-ai`、HEAD `d9b71fba74d981689c7f4b2b81f259b6f7672832`）からのカード **C140 包装の達人 (Packaging Artist)** のみ。
関連: Part of #2153、Issue #2708。

## 結論

- 照合した現在の `main` は `90e75db918475fce1eeb2964cb200dd379d03a5e`。`data/bga-card-specs/C140.json` と `data/bga-card-tests/C140.json` はあるが、`src/cards/` に C140 の `CardDefinition` はなく、`default_registry()` への登録もない。したがって、着手時に「既に定義がある main の定義だけを照合して修正する」対象ではなかった。
- PR #2153 の C140 定義には、3人以上・職業・カード固有コストなし・0点・出時小麦1・`PlayedArea` という基本の対応関係がある。しかし、置換効果に必要な `CardEffect::ReplaceAction`、`Detail::SubstituteBakeBread`、`src/turn_flow.rs`、およびエンジン・pending・registry への配線は、PR #2153 の他の対象カードとも共有する V05/V10 基盤である。現在の `main` にはこれらの本番経路がない。
- 現行 `main` の `src/alt_action_access.rs` に `AlternativeActionRule::c140_packaging_artist()` と補助関数・単体テストはあるが、カードプレイからルールを登録し、通常の `Game::apply` の合法手・実行経路へ置換を選択・辞退・実行する仕組みは接続されていない。`src/turn_flow_ops.rs` の汎用置換ルールも同様に、ゲーム状態やディスパッチへ未接続である。
- そのため、C140 だけの `CardDefinition` をコピーしてもコンパイル・実行できない。また、PR #2153 の共通基盤を丸ごと持ち込むか、C140 だけの特別扱いで近似実装すると、1カードPRの範囲や印刷本文の正確性を守れない。**本 PR では実装・仕様・台帳・保護対象のテストを変更せず、この監査結果を記録する。** 必要な仕組みは Issue [#2708](https://github.com/cueikusuta/agricola-re-ai/issues/2708) に分離した（関連: #584, #714, #758、既存の open PR #1618）。

## 着手前の重複・実行確認

- PR #2153 への着手ラベル付与は、指定どおり `gh api -X POST repos/cueikusuta/agricola-re-ai/issues/2153/labels -f "labels[]=atelier:external"` で実行した。完了時も解除していない。
- open PR を REST API で全ページ取得し（88件）、本文に `Part of #2153` と C140 の両方を含む既存の切り分けPRは **0件** であった。PR #2153 自身や他のカードの切り分けを C140 の重複とみなしていない。
- GitHub Actions の `in_progress` 一覧に、Hermes または C140 / PR #2153 を識別できる実行はなかった。PR #2153 の最新取得可能な Atelier メタデータは `outcome: work_failed` で、`running` ではない。終了した実行を停止理由にはしていない。
- Hermes コネクタは `unsupported`、`gh gist list` は `Resource not accessible by integration` であったため、非公開の Hermes 実行盤を直接確認したとは主張しない。確認可能な情報に限れば、停止条件となる running 実行は見つからなかった。

## 差分の取得方法と compare

- `gh api repos/cueikusuta/agricola-re-ai/pulls/2153/files` を `per_page=100` でページングし、35ファイルの一覧と各ファイルの patch を取得した。全体 diff（`gh pr diff` 等）は使っていない。
- compare API `repos/cueikusuta/agricola-re-ai/compare/main...arena/1ed976ca-agricola-re-ai` は `status: diverged`、`ahead_by: 37`、`behind_by: 174`、merge base `51a08d541cc194b7f3478a525e84d53a740a7932`。古いブランチの状態を current main にそのまま当てず、current main の実コードを基準に照合した。

## 印刷本文との照合（要約）

典拠は `data/bga-card-specs/C140.json`、`data/bga-card-base-ledger.csv` の C140 行にある許可済みの `card_text` 転記、および `data/bga-card-tests/C140.json` の契約ケース。カード原文の全文やカード画像は本書に複製しない。外部の一次資料をこの環境から直接再取得したとは主張せず、リポジトリに記録された印刷本文転記と構造化仕様を正として用いた。BGA wiki / AgricolaDB の参照は二次資料であり、公式ルールの一次出典とは区別する。

| 項目 | 印刷本文・仕様の要点 | current main | PR #2153 の C140 関連差分 | 判定 |
| --- | --- | --- | --- | --- |
| 種別・コスト・点数・人数 | 職業。カード固有コストなし、0点。2人では使用不可、3・4人で使用可 | C140 の `CardDefinition` と登録なし。仕様は `play.cost: []`、`printed_points: 0`、`eligibility` 2=`no` / 3・4=`yes` | `CardKind::Occupation`、`cost: vec![]`、`points: 0`、`MinimumPlayers(3)` | 基本の定義内容は対応するが、main には実装がない |
| プレイ後 | 所有者の場に残る | 定義なし | `PostPlayDestination::PlayedArea` | 一致するが、実装としては未移植 |
| 出時効果 | 所有者が小麦1を直ちに得る | 本番の出時効果なし。仕様・契約 JSON のみ | `CardEffect::OnPlayGain { good: Good::Grain, amount: 1 }` | 内容は一致するが、current main の実行経路ではない |
| 置換の発動条件・対象 | 所有者が小さい進歩アクションを得るたび、任意でパンを焼くアクションに置き換えられる。カード効果で付与された小さい進歩アクションにも適用 | `AlternativeActionRule::c140_packaging_artist()` は存在するが、カード登録・通常の合法手/実行経路への接続なし。`Detail` に `SubstituteBakeBread` もない | 新しい `CardEffect::ReplaceAction` と `Detail::SubstituteBakeBread`、`player_can_replace_action`、エンジンの複数分岐を追加 | 高水準の from/to は対応するが、current main で本文どおりの全取得源・任意選択を実装するには共有基盤が必要 |
| 頻度・持続 | 毎回・任意・永続 | 補助ルールの `optional: true` はあるが、本番状態への登録がない | `ReplaceAction` はプレイ済みカード定義から参照する設計 | 未解決のエンジン論点を解消しないまま `tested` / `implemented` にしない |
| 改築・提示タイミング | 仕様の `unresolved_fields` に、改築を小さい進歩アクションとみなす場合の提示順序が残る | 未実装・未確定のまま | PR #2153 の差分だけでは current main の全経路を確定できない | 推測実装せず、Issue #2708 へ分離 |

`data/bga-card-specs/C140.json` の `review.status` は `needs_resolution`、`review.unresolved_fields` は3件、`review.implementation_status` は `not_started` のままである。PR #2153 側の spec patch はこの状態を `tested` に変えるだけなので、本 PR では移植しない。未解決のまま `bga_checked` にもしない。

## current main で確認した接続点

- `src/cards/band_c.rs`: C139 / C143 などの近隣定義はあるが、C140 の定義はない。`src/registry.rs` の `verified_band_c_cards()` 経由の登録にも C140 はない。
- `src/alt_action_access.rs`: `AlternativeActionRule::c140_packaging_artist()`（小さい進歩 → パン焼き、`optional: true`）、`register_alternative_action_rule`、`legal_alternative_actions`、`execute_alternative_action` と単体テストがある。しかし、これらは `Player::alternative_action_rules` を直接操作する補助 API であり、カード定義からの登録や通常の手番処理へは接続されていない。
- `src/model.rs`: `Player::alternative_action_rules` の保存フィールドはある。`src/engine/card_hooks.rs` の `legal_alternative_actions` / `execute_alternative_action` も Game ラッパーにとどまり、`Game::apply` のアクション置換を実現していない。
- `src/engine/types.rs`: current main の `Detail` に PR #2153 の `SubstituteBakeBread` はない。`src/engine/work.rs` の MeetingPlace 等の通常処理も、その detail を受け付ける分岐を持たない。
- `src/turn_flow_ops.rs`: `ActionReplacementRule` / `TurnReplacementLedger` の純粋な定義とテストはあるが、Game の状態・プレイ済みカードからの登録・アクションディスパッチへの参照は current main にない。`src/v05_v10_turn_flow_guard.rs` / `src/turn_flow_windows.rs` の C140 名のテストも補助モジュールの例であり、本番経路の証拠ではない。

## PR #2153 から持ち込まない理由

1. `src/cards/v05_v10_turn_flow.rs` の C140 定義だけを追加しても、参照する `crate::turn_flow::ActionKind` と新しい `CardEffect::ReplaceAction` が current main にない。
2. `src/turn_flow.rs`、`src/engine.rs`、`src/pending.rs`、`src/registry.rs`、`src/cards/mod.rs`、`src/card_effect_meta.rs` 等への変更は、A071 / B024 / C018 / C057 / C069 / C094 / C108 / E115 と共有する V05/V10 基盤であり、C140 だけの差分ではない。
3. `data/bga-card-specs/C140.json` の `implementation_status` を `tested` にするだけの patch は、本番実行経路と対応しないため採用しない。台帳・仕様・保護対象の `tests/` も変更しない。
4. 既存の代替アクション補助APIを無理にカード定義へ結び付けるだけでも、すべての小さい進歩アクションの取得源、辞退、通常のパン焼き処理、保存・ハッシュ、UI/legal-detail への接続が残る。近似や空効果で完成扱いにしない。

## 必要な仕組みと追跡

Issue [#2708](https://github.com/cueikusuta/agricola-re-ai/issues/2708)（タイトルに C140 を含む）に、以下をまとめた。

- 3人以上・コストなし・0点・`PlayedArea` の C140 定義と登録。
- 出時の小麦1獲得と、プレイ済みカードから有効な `AlternativeActionRule` への登録。
- すべての確定した小さい進歩アクション取得源に対する、任意の置換選択・辞退・通常のパン焼き実行。
- action detail / pending / legal-detail / save・ハッシュ・検証の整合と本番回帰テスト。未確定の改築・提示タイミングは推測しない。

PR #1618 にも C140 を含む既存の open な作業があるため、今後の実施時は同じ変更箇所を並行編集しない。

## 検証

- `python scripts/card_spec_diff.py C140` — 台帳/仕様の基本情報と未解決記録を確認。検出された差は `review_status` の記録状態（ledger `inventory_only` / spec `needs_resolution`）のみで、本文の発動条件・対象・コストの矛盾ではない。
- `python scripts/validate_bga_card_specs.py` — `errors: []`、`implementation_status_disagreements: 0`。
- `python scripts/check_bga_card_status_consistency.py` — `errors: []`、`disagreements: 0`。
- `python scripts/card_verification_blockers.py` — `problems: []`、`register_holds: true`。
- `python scripts/validate_card_catalog.py` — `errors: []`。
- `git diff --check` — 本 PR の差分で確認する。
- ローカルでの `rustup` / `cargo` の導入・実行は禁止のため実施していない。Rust 検証（rustfmt / clippy / cargo nextest / 性能確認 / `CI required`）は GitHub Actions の `Rust CI` で確認し、PR 本文に最新 HEAD のチェック名・結論・run URLを記録する。

本 PR は docs-only の監査記録であり、C140 の実装完了や仕様の `bga_checked` 昇格を意味しない。
