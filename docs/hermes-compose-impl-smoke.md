# Hermes Compose Implementation Smoke

これは Hermes 束ね方式（Compose・PR #670 推奨案D）の実稼働検証用 doc-only 実装ファイルである。
Phase 3（実装）で新規作成し、契約ファイル `docs/hermes-compose-contract-smoke.md` には一切触れない。

- 対象カードID: t_92cabb38
- 対象ブランチ: agricola/t_92cabb38-smoke-compose-doc-only
- 契約ファイル: docs/hermes-compose-contract-smoke.md（Phase 2 で確定・以降ロック）

## 契約チェックリスト 3 項目の充足確認

### ① 見出し `# Hermes Compose Implementation Smoke` の存在確認
本ファイルの冒頭に `grep -Fx` 完全一致で確認可能な見出し `# Hermes Compose Implementation Smoke` が存在する。

### ② 対象カードIDとブランチ名の明記確認
本ファイル内に以下の通り明記されている：
- 対象カードID: `t_92cabb38`
- 対象ブランチ: `agricola/t_92cabb38-smoke-compose-doc-only`

### ③ チェックリスト 3 項目すべてを満たすことの確認記述
本節（③）において、上記 ①・②・③ の各項目へ言及し、すべてを満たすことを確認記述として記載している。
これにより、契約ファイル `docs/hermes-compose-contract-smoke.md` に定められた 3 項目のチェックリストをすべて充足する。

## 不変条件の遵守

- doc-only 検証のため Rust コード・仕様JSON・既存テストには一切触れていない。
- PR 差分に含めるのは `docs/hermes-compose-contract-smoke.md` と本ファイル `docs/hermes-compose-impl-smoke.md` の 2 ファイルのみ。
- 見出しの大文字・語順の揺れ（例: Implementation Hermes... / Smoke Test 付き）はなく、契約ファイルで要求される正確な語句を使用している。
- PR は 1 本のみ、対象ブランチは `agricola/t_92cabb38-smoke-compose-doc-only`、Phase 6 まで絶対にマージしない。