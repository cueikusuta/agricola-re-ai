# Progress Index

> **運用方針（2026-12-10 整理）**: 個別カードの実装状況・未実装一覧を本ファイルに追記し続けると肥大化・陳腐化するため、最新の正本は以下を参照してください。

## 現在の正本・確認先
- **カード実装台帳（機械可読）**: `data/bga-card-base-ledger.csv` / `data/bga-card-specs/` / `data/bga-card-tests/`
- **基本設計・ルール正本**: [`docs/design.md`](docs/design.md)
- **M7-C以降の工程・AI評価・受け入れ基準**: [`docs/roadmap-m7-onward.md`](docs/roadmap-m7-onward.md)
- **進行中のPR・CI状況**: `python scripts/pr_brief.py`（または `gh pr list`）

## 履歴アーカイブ
- 2026-12-03〜12-09 時点のカード棚卸し・実装監査スナップショット（旧 `PROGRESS.md` 全文・33 KB）:
  [`docs/archive/PROGRESS-2026-12-09-snapshot.md`](docs/archive/PROGRESS-2026-12-09-snapshot.md)

## test/scenario-20-impl-cards — シナリオテストが無い実装済みカード20枚へのテスト追加

- **目的**: 実装済みカードのうち Rust のシナリオテスト（実際のゲームエンジンを通すテスト）が無いものを最大20枚選び、境界条件を含むシナリオテストを追加する。カードの実装（`src/`）は変更しない。1依頼＝1PR、マージしない。
- **重なり確認**: PR #941（オープン）が A008・A012・A038・A078・A125・B013・B061・C076・D020・E051 の10枚、PR #914（オープン）が A032・A067・A080・A088・A098・A116・A119・B077・B098・B099 の10枚を対象にしている。これら20枚は除外する。`tests/card_scenarios.rs` と `harness.rs` は #941/#914 が変更中のため触らず、新規ファイル `tests/card_scenarios_20.rs`（単独の統合テスト）として追加する。
- **現在地**: 対象20枚の選定をしている。選定基準は (1) 実装済み、(2) `tests/` 配下にカードIDが現れない、(3) #914/#941 の対象外、(4) 効果がエンジン経由で検証できる。新規ファイル `tests/card_scenarios_20.rs` を作り、ハーネスの作法は #941 の `preset_mix_scenarios.rs` を参考にする（自分のファイル内にもヘルパを置く）。
- **次の一歩**: 対象20枚と各カードの境界条件を確定し、テストを書いて `cargo test --test card_scenarios_20` を通す。全件テストは AGENTS.md §18 に従い Actions に委ねる（ローカルは fmt/clippy と対象テストのみ）。
- **結果**: `tests/card_scenarios_20.rs`（新規1ファイル、51テスト）で20枚分のシナリオテストを追加した。対象は A005・A051・A077・A099・A101・A106・A122・B050・B057・B118・C007・C017・C068・D004・D007・D030・E007・E008・E032・E035。ローカル検証: `cargo test --locked --test card_scenarios_20` 51 passed、`cargo clippy --locked --test card_scenarios_20 -- -D warnings` 成功、`cargo fmt` 適用済み。実装（`src/`）は変更していない。既知の残り: A077 の第2効果（他プレイヤーの猪市場）は main 未実装のため主張していない。A005・D004・E007・E008 の定義は main では左隣へ渡さず手前に残るため、その挙動で固定した。B050 は印刷点について主張していない（定義と仕様の差異）。

## t3/implement-requested-changes-3 — deepai-3: カード48枚のRustシナリオテスト追加（2026-12-08）

- **目的**: deepai-3 依頼の48枚カードのうち、main に Rust シナリオテストが無いものへ `tests/card_scenarios/` のシナリオテストを追加する PR を作る（PR作成のみ、マージ禁止）。
- **調査結果**: 2026-12-07 の PR #548 マージ（a218bcf5）が `tests/card_scenarios/` 一式（PR #665 で移行済みの59枚分 + 追加分）を削除しており、48枚の多くは「実装済み・テストは過去に存在したが main から消失」状態。同一マージで A033/A134/B092/C021/D038/E077 の実装、`remaining_rounds` 系ヘルパ、`Game::apply_with_decisions`、`Player::empty_rooms`、`Detail::Fence` の clay_segments、`scripts/sync_card_implementation_status.py` 等も消失している（スクリプト復旧は Hermes 担当のため触らない）。
- **現在地**: 完了。f9cbb0e1 時点の card_scenarios 一式を復元し、現行 main の API に適応。48枚すべてをカバー（復元34枚: A012/A025/A026/A032/A038/A063/A067/A075/A078/A080/A085/A087/A088/A098/A110/A116/A119/A125/A133/A143、B013/B050/B057/B061/B077/B095/B098/B099/B107/B118/B121/B126、C076、D109 ＋ 新規14枚: A049/A050/A157、B016/B114、C006/C067/C083/C106/C111/C141/C147、D061/D081）。テスト 81 本が green、fmt/clippy 合格。push 済み、PR 作成済み。
- **再開方法**: PR のレビュー・修正対応。`cargo test --test card_scenarios` を green に保つ。
