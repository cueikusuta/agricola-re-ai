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

## docs/replenishment-plan-1207 — 未着手カードの補充原案（2026-12-07 開始）

- 目的: 台帳の未着手カード・Hermes キュー・オープンPRを突き合わせ、2026-12-06 版の補充原案を更新する。**カード実装・台帳・仕様JSONは変更しない。** PR は作成まで、マージ禁止。
- 基点: `origin/main` = `40513fc3`。ブランチ `docs/replenishment-plan-1207`。章ごとに commit + push。
- 成果物: `docs/replenishment-plan.md`、結果ログ `result-replenishment-plan.md`。
- 実装判定: `3142d04` の `scripts/sync_card_implementation_status.py` を `--check` で使用（main と `3142d04` の和集合206枚）。台帳の `implementation_status` は PR #548 マージで退行しているため使わない。
- 触らない範囲: Hermes キュー、開いている PR、DeepAI・Arena・Neon の各セット、台帳同期。
- 結果: 補充原案は2束・5枚（A055/B075/E122、C161/E076）。PR #843 を作成（マージしない）。
- 検証: Pythonゲート3本は終了コード0。GitHub Actions はリポジトリ全体で `startup_failure` のため未起動（check-runs 0件）。

| 章 | 内容 | 状態 |
|---|---|---|
| 1 | 目的・方法・出発点の3点突き合わせ | 完了 |
| 2 | 機械判定と突き合わせ結果（退行の記録を含む） | 完了 |
| 3 | 2026-12-06 原案の復元と処分 | 完了 |
| 4 | 補充原案の束（仕組み・カード・難易度） | 完了 |
| 5 | 除外したカードと理由（重なり疑いを含む） | 完了 |
| 6 | 送付前の確認事項・限界 | 完了 |
| 7 | 検証（Pythonゲート）とPR | 完了 |
