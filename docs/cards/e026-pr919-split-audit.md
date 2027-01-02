# E026 日時計 — PR #919 切り分け実装（移植＋監査記録）

日付: 2026-12-21
対象: PR #919 `arena/723d02ca-agricola-re-ai`（HEAD `5c75a5ecd95da0bd047c2efdb924e2a89c0daab6`、
merge-base `cc0220f944d2aa5a9c1e6a1f075a2234f1bba77b` — compare API で確認）からの
カード **E026 日時計 (Sundial)** の切り分け実装。1カード=1PR。

## 判定（着手時）

- 本文に `Part of #919` と E026 を含むオープンの切り分けPR: **0件**（`gh pr list` 全件走査で確認）。
- **Hermes の実行は running ではない**: PR #919 の atelier:meta は最終実行
  `run_agricola-re-ai_pr919_20261220_154622_81b6` が `outcome: work_failed`（`run_timeout`、終了）で
  保持され、ラベルに `atelier:in-progress` なし（`atelier:external` / `atelier:failed` / `atelier:rebuild` のみ）。
  終了した実行は停止理由にならない。
- 着手時に PR #919 へ REST API（`gh api -X POST .../issues/919/labels -f "labels[]=atelier:external"`）で
  `atelier:external` を付与（`gh pr edit` は不使用）。**解除しない**（同じ PR の他の切り分けが残るため）。
- PR #919 の差分に E026 の実装は **あり**（E087/PR #811 切り分け（0件）とは状況が異なる）:
  `src/cards/band_e.rs` の `CardDefinition`、`src/cards/mod.rs` の `CardEffect::WorkPhaseEndOfferSow`、
  `src/card_events.rs` の発動条件ゲート（`EventKind::WorkPhaseEnd` × ラウンド7/9のみ）とラウンドゲート
  テスト（`e026_e087_round_gate_tests`、Issue #761）、`src/registry.rs` / `src/policy.rs` の索引・重み、
  および実行アームの **TODO スタブ**（`TODO: Implement handle_end_of_work_phase_grant_sow`）。
  このうち E026 に属する部分だけを現行 `main` へ移植した。

## 印刷本文との照合

典拠は `data/bga-card-specs/E026.json`（構造化仕様。`review.status: "bga_checked"`・
`unresolved_fields: []`・参照 p=2727 を 2026-11-09 照合）、`data/bga-card-base-ledger.csv` の E026 行
（`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外）、`data/bga-card-tests/E026.json`（契約ケース2件）。
カード原文の全文は本書に転記せず、要点の要約のみ記す。**発動条件・対象範囲・コストの食い違いは 0 件**。

| 項目 | 印刷本文・仕様の要点 | 移植後の `main` | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `CardKind::MinorImprovement`・`points: 0`（仕様 `play.action: minor_improvement` / `printed_points: 0`） | 一致 |
| プレイコスト・前提 | 木1・前提なし | `cost: vec![(Good::Wood, 1)]`・`prerequisites: []`（仕様 `play.cost` / 台帳 `cost=wood:1`） | 一致 |
| 発動タイミング | ラウンド7とラウンド9の労働フェイズの終わり | `CardEffect::WorkPhaseEndOfferSow` を `EventKind::WorkPhaseEnd` 索引（`src/registry/builder.rs`）に登録。発火点は `src/engine.rs` の `next_worker_or_round` 経由（帰宅・収穫前）で B117/B160 と同経路 | 一致 |
| 発動ラウンド | 7 と 9 **のみ**（閉区間 [7,9] ではない） | `allowed_rounds: Some(vec![7, 9])`。ゲート（`src/card_events/conditions.rs`）は集合判定で、`round_min`/`round_max` の範囲判定に読み替わらない。ラウンド8で偽になることをテストが固定 | 一致 |
| 対象範囲 | 所有者のみ・人物を配置せずに | 効果は所有者の `played_area` カードとして所有者にのみ走査される（`dispatch_work_phase_end` は各プレイヤーの自分のカードを走査）。人物追加なしのオファー | 一致 |
| 効果内容 | 「種をまく」アクション（通常の種まき） | フルの種まき（`max_plantings: 2`・`allow_bake: true` — 最大2植え付け＋パン焼き）。仕様 `grant_action` / `action: "sow"` と一致 | 一致 |
| 任意性 | 「行うことができる」（任意） | `optional`（仕様）。実行アームは辞退解決に留め、選択提示は Issue #2700 で追跡（後述） | 部分的（機構待ち） |
| 頻度・持続 | 各対象ラウンドで1回・常時 | ゲートは各 `WorkPhaseEnd` で1回評価。`use_limit: None`・期限なし（仕様 `frequency: every_round` / `duration: permanent`） | 一致 |
| 帰着 | プレイ後はプレイ済み領域 | `post_play: PlayedArea`（仕様 `post_play.destination: played_area`） | 一致 |
| 収録状況 | BGA listed・playable | 仕様 `bga.listed: yes` / `playable: yes`、台帳のBGA列と一致。2人用プリセットには入れない（band E 準拠・仕様 eligibility unknown） | 一致 |

## 本 PR で移植したもの（ファイル単位）

- `src/cards/mod.rs` — `CardEffect::WorkPhaseEndOfferSow`（enum 末尾追記。既存 serde 変種・
  保存バイト列・`CardSet::content_hash` 不変。PR #919 の語彙形状を維持し、`max_plantings` / `allow_bake`
  / `round_min` / `round_max` / `allowed_rounds` で印刷の種まき範囲とラウンド窓を表現）。
- `src/cards/band_e.rs` — E026 の本番 `CardDefinition`（小進歩・木1・0点・played area・
  `allowed_rounds: Some(vec![7, 9])`）。
- `src/card_events/conditions.rs` — 発動条件ゲート（`effect_condition_holds` → `farm_and_other_condition_holds`）。
  PR #919 のラウンド窓判定（`Some(allowed) => allowed.contains(&round)`、範囲フォールバック）を移植。
- `src/card_events/resolve.rs` — `resolve_effect` から `resolve_misc_effects` への配線と実行アーム。
  任意オファーの提示は保留決定機構（Issue #2168 / #2171）を要するため、PR #919 と同じ TODO スタブの
  位置づけ（印刷の「～をすることができる」が許す辞退として解決）で、追跡は Issue #2700。
- `src/card_effect_meta.rs` — メタ登録（`TriggerPhase::After`・tag `work_phase_end_offer`、PR #919 と同名）。
- `src/registry/builder.rs` — `EventKind::WorkPhaseEnd` 索引と資源量サニティのニュートラル単位（1）。
- `src/cards/card_set.rs` — 同サニティ（`CardSet::validate`）。
- `src/policy/card_choice.rs` — 静的価値投影 0（PR #919 章の慣例。オファーの実現価値は選択依存）。
- `src/card_events/tests.rs` — `e026_definition_matches_print_text` / `e026_offers_sow_on_rounds_7_and_9` /
  `e026_does_not_trigger_on_round_8`。実ゲート経路（`effect_condition_holds` × `WorkPhaseEnd` トリガ）で
  ラウンド7/9のみ発火・8（および6/10）非発火を固定。`tests/` は保護対象のため変更しない。
- `scripts/build_bga_card_specs.py` — E026 テーブルに `implementation_status: "in_progress"`
  （仕様の source of truth。`--force` 再生成で戻さないため）。
- `data/bga-card-specs/E026.json` — `review.implementation_status` を `in_progress` に更新
  （builder で再生成した1行のみ。印刷本文フィールドは不変）。
- `data/bga-card-base-ledger.csv` — E026 行の `implementation_status` のみ `not_started` → `in_progress`
  （1行1列のみ。行順・区切り・他列は不変）。

`in_progress` は「配線済みだが印刷上の一部（任意オファーの提示）を Issue #2700 で開いている」の保持記録。
`scripts/check_bga_card_status_consistency.py` の規則（台帳と仕様JSONが一致し、定義＋owning test の
証拠内で `in_progress` が許容される）に照らして `errors: []` / `disagreements: 0`。

## 本 PR に含めないもの（機構の分離）

- **労働フェイズ終了時の任意オファー（保留決定）の提示・選択・適用**: `src/card_events/dispatch.rs` の
  `dispatch_work_phase_end` は「Unconditional gains only: this dispatcher cannot represent a pause and
  never creates one.」であり、保留決定機構は Issue #2168（型と状態遷移）/ #2171（提示と適用の配線）が
  先行追跡中。1カードPRの安全な範囲を超えるため実装せず、E026 の接続と完了条件を
  [Issue #2700](https://github.com/cueikusuta/agricola-re-ai/issues/2700) に記録した。
  PR #919 の実装自身も当該アームを `TODO: Implement handle_end_of_work_phase_grant_sow` の
  スタブとしており、移植範囲は PR #919 と同一の完成度である。
- 保護対象（`.github/workflows/` / `Cargo.toml` / `tests/`）は変更しない。新しい artifact は追加しない。

## 別系統のオープン PR（重複しないための記録）

- PR #679（`agricola/t_7b45f356-10`、`atelier:hold` + `atelier:rebuild`）と PR #1616（Issue #586 の
  10枚束、`atelier:hold`）は E023/E026/E087 を含む**別系統**の実装を保持する（本文に `Part of #919` なし）。
  本 PR はあくまで PR #919 の切り分けであり、これらが hold 中の別系列であること・機構採用時の再構築
  （`atelier:rebuild`）で二重化しないことを記録する。E087 の PR #811 切り分け
  （`docs/cards/e087-split-audit.md`）で「独立に実装を持ち込むと定義・語彙・テストが二重化する」判断が
  あるが、本件は切り分け元 PR #919 に実装差分があり、本タスクの指示（PR #919 の差分からの移植）に従う。
- 履歴上の注記: PR #919 系の履歴（`8f8ca71` 前後）に `WorkPhaseEndOfferSow` と E026 定義が存在したが、
  それらは現行 `main` の祖先ではない（compare API で diverged）。現行 `main` に E026 の本番定義は
  不在だった（`src/work_phase_end_triggers.rs` の `RoundWindow` 共有基盤と
  `e026_e087_round_window_and_renovation_discount` ユニットテストのみ）。

## 既存テスト・検証

ローカル（Python のみ。Rust は Actions 主体のゲート運用に従い cargo を実行しない）:

- `python3 scripts/validate_bga_card_specs.py` → `errors: []`（台帳↔仕様JSON の `implementation_status` 一致含む）
- `python3 scripts/card_verification_blockers.py` → `problems: []` / `register_holds: true`
- `python3 scripts/validate_card_catalog.py` → `errors: []`
- `python3 -m unittest tests.test_bga_card_specs_builder` → 3 tests OK（E026.json の再生成一致）
- `python3 scripts/audit_card_reachability.py --check` → 新規の重複定義なし（既知の B001 のみ）
- `python3 scripts/check_player_model_growth.py --strict` → 一致（model.rs 未変更）

Rust 側は GitHub Actions の `Rust CI`（rustfmt / clippy / cargo test / 性能確認 / `CI required`）で判定し、
PR 本文にレビュー対象 HEAD のチェック名・結論・run URL を記録する。

## 曖昧さとその取り扱い（典拠）

- **ラウンド7と9のみ**: 台帳 `card_text` の「ラウンド7と9」。閉区間 [7,9] ではない（ラウンド8は対象外）。
  `data/bga-card-tests/E026.json` の `E026-round8`（`sow_granted: false`）と本 PR のユニットテストが固定。
- **「種をまく」アクション**: 2016年改訂版の通常の種まき（最大2枚の植え付け＋パン焼きの任意利用）。
  仕様の `grant_action` / `action: "sow"` はこれを指し、`max_plantings: 2` / `allow_bake: true` が表現。
- **「人物を配置せずに」**: 人物を1人も追加配置しないオファーであることを意味する（通常の労働配置の代わり）。
- **「労働フェイズの終わり」**: 帰宅前・収穫開始前（`EventKind::WorkPhaseEnd` の発火位置）。
  ラウンド7・9は収穫ラウンドであり、給餌前の解決が印刷のタイミングと一致する。
- **一次資料の複製**: 公式PDF・カード画像・カード原文データをリポジトリに追加しない（AGENTS §6）。
  典拠は仕様 JSON の参照URL・台帳の `card_text` 転記（同§6の例外）、契約テスト、公式ルールに限る。

## 重複・実行状態の確認（着手時・完了時）

- `atelier:external` を PR #919 へ REST API で付与済み（`gh pr edit` 不使用）。**付けたまま維持**。
- 本文に `Part of #919` と E026 を含むオープンの切り分けPR: 着手時 **0件**。
- Hermes の実行は running ではない（atelier:meta の outcome が終了状態、`atelier:in-progress` なし）。
- 追跡: 労働フェイズ終了時の任意オファー機構（#2168 / #2171）への E026 接続を Issue #2700 に記録。

## 2027-01-01 補訂：種まきとパン焼きは別アクション

旧記録の『最大2植え付け＋パン焼き』は印刷制限ではない。[Lookout公式の改訂版ルール・補足](https://www.lookout-spiele.de/en/news/rule-clarification-agricola-decks.html) と [公式 Anniversary Appendix](https://www.lookout-spiele.de/upload/de_15jahreagricolajubilaeumsbox.html_Argicola_Aniversery_Appendix_155_EN_WEB.pdf) の Sow action の定義、[日本語カード本文](https://agricola.cloudfree.jp/cardlist_698/) を再照合。E026は無制限の種まきのみを与え、Grain Utilization の別アクションであるパン焼きは与えない。既存のラウンド7/9・任意選択・共有継続経路・配布holdは維持する。上記移植時記録は履歴として残す。
