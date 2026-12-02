# 台帳 × 仕様JSON の implementation_status 突き合わせ 結果ログ

担当: Freebuff。ブランチ `research/freebuff-impl-status-xcheck`（基点 `origin/main` = `6650320`）。
成果物: `docs/impl-status-crosscheck.md`、`scripts/audit_impl_status_crosscheck.py`。
**PR は作成まで。マージしない。データ（台帳・仕様JSON）は変更しない。**

## 第1章 方法と道具（完了）

- 台帳 `data/bga-card-base-ledger.csv` 840行と `data/bga-card-specs/*.json` 840件を
  `card_id` で1対1対応させた。欠落0・余剰0。
- 食い違いは `implementation_status` の完全一致で抽出（48件）。
- コード実態は `src/cards/*.rs` の `pub fn verified_*` 本番プールのみを走査。
  定義の検出形式は `id: "A033"` / `card("B121", …)` / 複数行の `card(` + `"D100",`。
  テストモジュール・コメントは対象外。
- 再現: `python scripts/audit_impl_status_crosscheck.py [--markdown]`。

## 第2章 突き合わせ結果（完了）

- 台帳 implemented 35 / not_started 805。
- 仕様JSON implemented 45 / tested 16 / in_progress 20 / not_started 759。
- 食い違い 48件: 台帳のみ implemented 1（A005）、仕様JSONのみ implemented 11
  （A025 A026 A036 A085 A087 C013 C076 D009 D100 D105 D109）、
  その他 36（tested 16 + in_progress 20）。
- 48件すべてにコード定義あり（定義なし0件）。効果は空でない（variant まで確認）。
- 誤っている側: 47件が台帳、1件（A005）が仕様JSON。
- 1件ごとのファイル名・行番号は `docs/impl-status-crosscheck.md` 第4章。

## 第3章 除外判定・変更0件の判断（完了）

- 48件すべてが依頼文の除外範囲に該当した。
  - コードにID記載があり台帳 not_started: 47件
  - 名指し6枚: 1件（A005）
  - 仕様JSONの `review.status = in_progress`: 0件（基準時点で存在しない）
- よってデータ変更0件。判断理由と推奨アクションを `docs/impl-status-crosscheck.md` 第6〜7章に記録。
- 依頼文の「122枚」に対し、基準 main の条件一致は151枚。枚数ではなく条件で除外を適用（保守側）。
- 台帳の `implementation_status` は `scripts/collect_bga_card_data.py` が src から再生成するため、
  台帳側の修正は収集再実行または同等更新が必要（ネットワーク必須）。

## 第4章 検証と公開（完了）

- ローカル: `python scripts/validate_bga_card_specs.py` → `errors: []`。
  `python -m unittest discover -s tests -p "test_bga_card_specs_builder.py"` → 3 tests OK
  （`--force` 再生成と committed 仕様JSONが一致することの確認を含む）。
  `python -m py_compile scripts/audit_impl_status_crosscheck.py` → OK。
- Rust は無変更のため `cargo fmt` / `clippy` / `test` はローカル実行しない（AGENTS.md §18）。
- `tests/test_audit_impl_status_crosscheck.py` を追加（台帳と仕様JSONのID集合一致、
  台帳 `implemented` の全件にコード定義があること、分類・除外規則の4点）。
  `python -m unittest discover -s tests -p "test_*.py"` → 292 tests OK。
- 定義検出の修正: `let mut card = scoring(` の形を取りこぼしていたため、
  コード定義のあるカード数が185→186に変わった（食い違い48件・条件一致151枚は不変）。
- コミットと push、PR 作成（#611、base `main`、head `research/freebuff-impl-status-xcheck`）。マージしない。
- PR 作成後、PR イベントのワークフローが head `bfb063d` で起動しなかった（`actions/runs?head_sha` が 0 件）。
  同じ SHA のブランチに対して `workflow_dispatch` で実行し、次の結果を得た。
  - Pipeline Gates: success — https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942469907
  - Rust CI（`Detect changed files` / `cargo test` / `clippy` / `rustfmt` / `M1・M2・M7 seeded performance` / `CI required` すべて success）— https://github.com/cueikusuta/agricola-re-ai/actions/runs/46942558240
- ローカルの3ゲートも緑: `validate_bga_card_specs.py`（errors []）、`card_verification_blockers.py`
  （problems []）、`validate_card_catalog.py`（errors []）。
