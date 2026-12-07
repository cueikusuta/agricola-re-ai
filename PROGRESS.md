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

## audit/impl-fidelity-remaining-4 — 残り4枚の実装忠実度監査（A109・A157・C006・C007）

- **目的**: 依頼の22枚（本文27枚表記との差は依頼内不整合、後述）から既知の監査済み集合を除き、未監査の A109 小商人・A157 ボヘミアン・C006 石取り作業・C007 刈り鋏について、印刷カード本文と実コード（`src/cards/` の CardDefinition と `src/card_events.rs` / `src/engine.rs` / `src/model.rs` のハンドラ）を突き合わせ、確定できる誤りだけを直す。台帳 `implementation_status` は使わない（2026-12-07 の PR #548 で陳腐化の警告あり）。
- **除外した18枚**（監査済みのため再監査しない）: A012・A050・A063・A067・A075・A078・A080・A116・A119・A125（#411 A帯・#774）、A018・A024・A052（#738 の11枚チェック表）、A085（#774）、B057・B077・B118（#412 B帯・#774）、B122（#412 B帯）。
- **依頼本文の差**: 「監査の種になるカード23枚」とあるが列挙は22枚。未列挙の1枚は特定できないため、列挙22枚で作業し、PR本文に不整合を記録する。
- **実装確認（実コード）**: A109（`band_a.rs` 定義＋`card_events.rs` Phase 4b `AfterImprovementPlayedGain`）、A157（`presets.rs` 定義＋`StartRoundGainIfLessonsOccupants` ハンドラ）、C006・C007（`band_c.rs` 定義＋各ハンドラ）はいずれも現在の main で実装済み。C006/C007 にはオープンPRなし。PR #817（65枚）・#756（58枚）にも未収載。
- **発見した確定誤り2件**:
  1. A157: `Game::start_round` が `public.used` を消してからラウンド先頭ディスパッチを呼ぶため、本番経路では開始時条件を満たしても食料1が付かない（コード内コメントに needs_resolution として記録済み）。
  2. A109: `PlayMinorChoice` 経路（集会所・大進歩スペースで選択肢付き小進歩を出す操作）で `is_improvement_action=false` が渡され、A109 の発火スキャンが走らない。同じスペースの素の `PlayMinor` 経路は `true`。
- **C006・C007**: 仕様・実装とも印刷どおり（コスト・前提・量・pass-left・収穫・選択肢）。C007 の選択はエンジンが `PlayMinorChoice` で強制し、自動解決しない。一致として記録。
- **現在地**: 修正着手前。次の一歩は model.rs/engine.rs の2修正と回帰テスト追加、その後 fmt/clippy/targeted test、push と PR 作成（マージ禁止）。
- **結果**: A109 で確定誤り1件（`PlayMinorChoice` 経路で `is_improvement_action=false` → 改修済み、回帰テスト2件追加）、A157 で確定誤り1件（`start_round` の `used` クリア順序で本番経路不発 → スナップショット渡しで修正、回帰テスト2件追加）、C006・C007 は一致。ローカル検証: `cargo fmt --check` 成功、`cargo clippy --all-targets --all-features --locked -- -D warnings` 成功、`cargo test --test a157_bohemian` 2 passed、`cargo test --test ch04_after_improvement_played` 12 passed、`cargo test --test b049_scales` 12 passed、`cargo test --lib a157` 1 passed、`cargo test --lib start_round` 23 passed、`cargo test --test ch06_round_start_gains` 14 passed。全件は Actions に委ねる。
