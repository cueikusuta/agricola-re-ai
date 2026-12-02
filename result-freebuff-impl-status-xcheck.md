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
- 1件ごとのファイル名・行番号は `docs/impl-status-crosscheck.md` 第4章に記録する（次章）。
