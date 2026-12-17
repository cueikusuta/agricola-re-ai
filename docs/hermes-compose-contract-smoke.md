# Hermes Compose Contract Smoke

これは Hermes 束ね方式（Compose・PR #670 推奨案D）の実稼働検証用 doc-only 契約チェックリストである。
Phase 2（契約テスト先行）のみが本ファイルを作成・コミットし、以降の全フェーズ（Phase 3/4/5/6）では
絶対に編集・削除しない（機械保護対象・ロック後の不変）。

- 対象カードID: t_92cabb38
- 対象ブランチ: agricola/t_92cabb38-smoke-compose-doc-only
- 実装ファイル: docs/hermes-compose-impl-smoke.md（Phase 3 で新規作成する。本契約ファイルは触らない）

## 実装ファイル docs/hermes-compose-impl-smoke.md が満たすべきチェックリスト 3 項目

- ① 見出し `# Hermes Compose Implementation Smoke` が実装ファイル内に存在すること（grep -Fx 完全一致で確認）
- ② 対象カードID `t_92cabb38` とブランチ名 `agricola/t_92cabb38-smoke-compose-doc-only` が実装ファイル内に明記されていること
- ③ 上記チェックリスト 3 項目（①見出し・②カードIDとブランチ名の明記・③3項目すべてを満たす確認記述）すべてを満たすことを、
  各項目へ言及した確認記述として実装ファイル内に記載すること

## 不変条件

- doc-only 検証のため Rust コード・仕様JSON・既存テストには一切触れない（ローカル cargo fmt/clippy/test 不要）。
- PR 差分に含めてよいのは docs/hermes-compose-contract-smoke.md と docs/hermes-compose-impl-smoke.md の 2 ファイルのみ。
- 見出しの大文字・語順の揺れ（例: Implementation Hermes... / Smoke Test 付き）は不合格とする。
- PR は 1 本のみ、対象ブランチは agricola/t_92cabb38-smoke-compose-doc-only、Phase 6 まで絶対にマージしない。