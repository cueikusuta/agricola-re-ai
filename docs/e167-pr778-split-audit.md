# E167 酪農家 — PR #778 切り分け監査

日付: 2026-12-23
対象: PR #778（`E167 切り分け実装（PR #778）`、head `feat/endgame-scoring-cards-11`）からカード **E167 酪農家 (Dairy Crier)** だけを切り分ける依頼。
確認対象 main: `dca131afbdd1a1205d5c8381a7356df19fd2ec57`

## 結論

- PR #778 の差分（ファイル単位で取得した164ファイル）には E167 の仕様・定義・テスト変更が **0 件**。PR本文も対象11枚（`A136`/`B039`/`B133`/`C133`/`C135`/`D029`/`D033`/`D154`/`D157`/`E154`/`E159`）のみを挙げ、E167 には触れていない。よって移植元となる E167 実装差分は存在しない。
- 現行 `main` には E167 が印刷本文どおり実装済み（PR #2987 `feat(cards): implement E167 Dairy Crier via affected-player choice queue (#2321)` および PR #3007 `PR1670 Batch B ...` がマージ済み）。発動条件・対象範囲・コスト・報酬の食い違いは **0 件** であり、定義の修正は不要。
- 本 PR は実装コード・仕様・台帳を変更せず、本監査記録のみを追加する（前例: `docs/e160-pr778-split-audit.md`、`docs/c045-stew-split-audit.md`）。

## 着手時チェック

- 着手ラベル `atelier:external` を指定の REST API（`POST repos/cueikusuta/agricola-re-ai/issues/778/labels`）で PR #778 に付与済み。完了時も解除しない（同じ親PRの他カード切り分けが残るため）。
- 重複着手: オープンPR一覧を取得し、本文に `Part of #778` と `E167` をともに含むPRがないことを確認した。E167 に言及するオープンPRは親PR #778 と PR #1670（バッチBの説明文に E167 の履歴言及があるが、本文で「このバッチは E167 を運ばない」と明記し `src/card_events.rs:1354` も同様）のみで、切り分けPRは存在しない。
- Hermes 実行状態: Hermes コネクタはこの環境で `unsupported`、GitHub Actions の `in_progress` 一覧にも E167 / PR #778 切り分けと識別できる実行はない。非公開の実行盤は照会できないためその点は断定しないが、確認可能な範囲で進行中の重複実行は検出していない。

## PR #778 の差分範囲の確認方法

- `gh api repos/cueikusuta/agricola-re-ai/pulls/778/files?per_page=100` をページングして164ファイルを取得（`gh pr diff` のような全体diff取得は使用していない）。各ファイルの patch に `E167` / `e167` が含まれるかを検査したが、該当は0件。
- compare API `repos/cueikusuta/agricola-re-ai/compare/main...feat/endgame-scoring-cards-11`: `status: diverged`、`merge_base: 56466430c4d72d42b5621ae0826009b87d1c2af7`、186 commits ahead / 1305 commits behind。親ブランチは現在の main から大きく遅れており、E167 の実装は main 側に先に統合済みである。

## 印刷本文・仕様と現行定義の照合

典拠は `data/bga-card-base-ledger.csv` の E167 行（`card_text` = 印刷本文の転記。AGENTS §6 の台帳例外）、`data/bga-card-specs/E167.json`（構造化仕様、`review.status: bga_checked`、`unresolved_fields: []`）、`data/bga-card-tests/E167.json`（`E167-play` / `E167-other-sheep` / `E167-other-food`）。台帳本文の要点は「このカードを出したとき、自分を含む各プレイヤーが羊2または食料2を選んで得る。自分はさらに牛1を得る。」。全文はここに転記しない。

| 観点 | 印刷本文・仕様 | 現行 `main` の定義・処理 | 判定 |
| --- | --- | --- | --- |
| 種別・カード固有コスト・前提・印刷点 | 職業、コストなし、前提なし、0点（`play.cost: []`、`play.prerequisites: []`、`play.printed_points: 0`） | `src/cards/per_card/e167.rs::card_definition`: `CardKind::Occupation`、`cost: vec![]`、`points: 0`、`use_limit: None` | 一致 |
| プレイ後 | 場に残る（`post_play.destination: played_area`） | `PostPlayDestination::PlayedArea` | 一致 |
| 発動条件 | このカードを出したとき、1回のみ（`trigger: on_play`、`frequency: once_per_play`） | `CardEffect::OnPlayEachPlayerChooseGain` を単一効果として保持。`src/card_events/dispatch.rs:1030` の専用走査がプレイ時にキューを生成し、`src/card_events/resolve.rs:1074` の Before 汎用走査は二重発動しない | 一致 |
| 対象範囲 | 自分を含む全プレイヤーが各自で選択（`target: all_other_players` + `target: owner`、`decision_owner: affected_player`） | `player_targeting::turn_order_from(players.len(), player)` で行為者（所有者）から順に全席を列入れ、`PendingDecision` の `player` を各対象席へ割り当て。`src/pending.rs:1026` の `is_e167_dairy_offer` が所有者代理ではなく対象者自身の決定と識別 | 一致 |
| 選択肢・数量 | 各プレイヤーが羊2 **または** 食料2（必須、`optional: false`） | `good_options: vec![(Good::Food, 2)]`、`animal_option: Some((Animal::Sheep, 2))`。`src/model/pending_resume.rs:1999` の `apply_e167_dairy_choice` が提示済みオファーと照合してから付与し、提示外の選択はエラー（状態不変） | 一致 |
| 所有者への追加報酬 | 上記に加えて牛1 | キューが空になった時点で `owner_extra_animal: Animal::Cattle`、`owner_extra_amount: 1` を所有者へ配置（他席の決定が揃う前に牛は入らない） | 一致 |
| 解決順 | `resolution_order: turn_order_from_active`（B6 V12 規則、`docs/bga-card-effect-vocabulary.md:665`） | 全席の決定が順次キューされ、各決定の `continuation` を引き継いで `Transition::Paused` → 最後の決定で `Transition::Completed`。`src/model/pending_resume.rs` が子決定へ `remaining_players` を渡す | 一致 |
| 収録 | 2〜4人向けレジストリに収録（`bga.playable: yes`、台帳 eligibility は `unknown`） | `src/registry.rs:667` 経由で `verified_band_a_cards` → `all_per_card_definitions()` が 2..=4 人レジストリへ登録。`src/cards/per_card/e167.rs:135` のテストが `card_set_for_game(3, true)` での存在を固定 | 一致 |

実経路の回帰テスト `src/card_events/e167_dairy_crier_scenario_tests.rs`（3人ゲームの順番・独立選択・所有者の牛1・提示外選択の拒否・headless既定、2人ゲーム）と `src/cards/per_card/e167.rs` の仕様/契約一致テストが main に存在する。`tests/` は保護対象のため変更していない。

## 記録メタデータの残存差（本文上の矛盾ではない）

`python3 scripts/card_spec_diff.py E167` は体裁・効果本文の差がないことを示し、差分は `review_status` のみ（`ledger=inventory_only` vs `spec=bga_checked`）と報告する。また両者の `implementation_status` は `not_started` のままだが、生成レポート `docs/card-implementation-diff.json` では `implemented: true` となっている。

これは実装の昇格・仕様ステータス同期のバッチ（`scripts/sync_card_implementation_status.py` 系）が担当するカタログ記録の未同期であり、発動条件・対象範囲・コストの食い違いではない。`python3 scripts/validate_bga_card_specs.py`、`python3 scripts/check_bga_card_status_consistency.py`、`python3 scripts/card_verification_blockers.py` はいずれも `errors/disagreements/problems: []` で PASS しており、前例（C045・E160 監査PR）に従い本切り分けではステータスを書き換えない。

## 曖昧さと典拠に関する注記

- 選択順は印刷本文に明記がないため、仕様 `review.notes` が記録する B6 V12 規則（行為者から時計回りに各affected playerが独立決定）を採用している。これは確定済み語彙であり未解決項目ではない（`unresolved_fields: []`）。
- 羊2の収容先が厩・ペット枠を超える場合の超過分破棄は、他カードの動物獲得と同じ共通配置計画（`auto_animal_plan` / `place_animals`）に従う。印刷本文は家畜収容上限の特別扱いを定めていない。
- `data/bga-card-specs/E167.json` の参照元は第三者 BGA カードWiki（<https://agricola.cloudfree.jp/?p=2586> 等）であり、一次資料として扱わない。本環境では2016年改訂版 Lookout 公式ルール原本・公式カード画像を直接閲覧していないため、台帳転記が公式印刷物と一致することを独立に認証するものではない。

## 検証

- ローカルでの rustup/cargo 導入・実行は禁止のため行わず、Rust 検証は GitHub Actions の `Rust CI` / `CI required` に委ねる。
- Python ゲート（変更なし）: `validate_bga_card_specs.py`、`check_bga_card_status_consistency.py`、`card_verification_blockers.py` すべて PASS。
- 本 PR は `docs/**` のみの変更であり、新しい artifact は追加していない。保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。
