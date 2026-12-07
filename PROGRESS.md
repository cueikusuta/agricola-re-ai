# 進捗

複数タスクが同じブランチを共有しないよう、節ごとにブランチ名で区切る。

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

## spec/de-unresolved-20 — D/E帯 needs_resolution 20枚のBGA照合（2026-12-08）

- **目的**: D039/D058/D059/D060/D067/D069/D083/D110/D113/D115 と E021/E027/E047/E048/E052/E053/E057/E121/E122/E127 の `needs_resolution` を、BGAカードページと英語一覧で確定し、仕様JSON・テスト契約・解釈記録へ反映する。実装はしない。
- **現在地**: D帯10枚は commit `c9114954` で push 済み。E帯10枚・テスト契約・`docs/rule-decisions.md`・`docs/bga-card-effect-vocabulary.md`・`result-de-unresolved-specs.md` を更新済み。`validate_bga_card_specs.py` は `errors: []`。E帯の commit/push と PR 作成（#844）まで完了。
- **判定**: 19枚を `bga_checked`、E052のみ `partial`。E052の効果は2トリガーに分解して確定したが、コスト「葦1 + 木1または粘土1」の排他的ORを `play.cost` で表現できないため `cost: null` と理由を残した。
- **変更範囲**: 対象20枚の仕様JSON、D113/D115/E052/E121/E122のテスト契約、解釈記録、語彙追補、結果ファイル、本節のみ。Rustコード・ゲーム挙動・実装状態は変更していない。
- **触っていない範囲**: 対象20枚以外のカード、他担当のオープンPR、`main`。マージは行わない。
- **残作業（基盤）**: `any_time` のフリーアクション窓、`harvest_feeding_phase_start` / `harvest_breeding_phase`、`newborn_animals_gained`、`score_categories_at_max`、`space_kind`、`vegetable_sown_this_action`、`gained_good_from_action_space`、`optional_repeatable_purchase`、E052のコストOR。実装は次工程。
- **Actions**: PRの `pull_request` イベントではチェック未登録。Actions実行HEAD `40a55427` で `workflow_dispatch` を実行し（以降はdocsのみ）、Pipeline Gates success（run 47902082814）、Rust CI success（run 47902320563）、Script test suites failure（run 47902327943）。failureはC071欠落とA134不一致で、`origin/main` `40513fc3` でも再現する既存不具合。
- **次の一歩**: PR #844 のレビュー指摘に対応する場合は同じブランチへ追加コミット（mainへはpushしない）。Actionsの必須チェックは未登録のためマージしない。
