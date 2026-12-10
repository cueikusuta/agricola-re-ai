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

## t3/implement-requested-changes-3 — deepai-3: カード48枚のRustシナリオテスト追加（2026-12-08）

- **目的**: deepai-3 依頼の48枚カードのうち、main に Rust シナリオテストが無いものへ `tests/card_scenarios/` のシナリオテストを追加する PR を作る（PR作成のみ、マージ禁止）。
- **調査結果**: 2026-12-07 の PR #548 マージ（a218bcf5）が `tests/card_scenarios/` 一式（PR #665 で移行済みの59枚分 + 追加分）を削除しており、48枚の多くは「実装済み・テストは過去に存在したが main から消失」状態。同一マージで A033/A134/B092/C021/D038/E077 の実装、`remaining_rounds` 系ヘルパ、`Game::apply_with_decisions`、`Player::empty_rooms`、`Detail::Fence` の clay_segments、`scripts/sync_card_implementation_status.py` 等も消失している（スクリプト復旧は Hermes 担当のため触らない）。
- **現在地**: 完了。f9cbb0e1 時点の card_scenarios 一式を復元し、現行 main の API に適応。48枚すべてをカバー（復元34枚: A012/A025/A026/A032/A038/A063/A067/A075/A078/A080/A085/A087/A088/A098/A110/A116/A119/A125/A133/A143、B013/B050/B057/B061/B077/B095/B098/B099/B107/B118/B121/B126、C076、D109 ＋ 新規14枚: A049/A050/A157、B016/B114、C006/C067/C083/C106/C111/C141/C147、D061/D081）。テスト 81 本が green、fmt/clippy 合格。push 済み、PR 作成済み。
- **再開方法**: PR のレビュー・修正対応。`}cargo test --test card_scenarios` を green に保つ。
