Agent: <actor> | model: <model>

## 対象カード・関連 Issue
Card: <対象カードID（例: E126。バッチは複数IDを列挙）>
Closes #<Issue番号>
Supersedes #<旧PR番号（置換する場合のみ。該当なしは行ごと削除）>
<!-- 置換時は理由を次行に記載し、元PRに atelier:superseded ラベルを付ける。 -->
- [ ] 同一 Issue・同一カードID の open PR を確認した（重複があれば新規起票せず既存 PR へ追記、置換なら Supersedes を記載）

## 実装内容
- 

## push 前に確認したこと
- 実行したローカル検査と結果:
- 未実行の場合の理由（例: AGENTS.md §18 によりローカル Cargo 禁止）:

## 検証・GitHub Actions ゲート（AGENTS.md §18）
- [ ] 最新 HEAD の CI required と適用対象の検査が成功（ローカル実行による代替不可）
- GitHub Actions 対象HEAD・チェック名・結論・run URL:
  - （PR 作成後に CI 結果を追記）

## 曖昧なルール・公式典拠（AGENTS.md §2）
- 2016年改訂版 Lookout 公式ルール / `docs/design.md` との相違: なし（該当する場合はページ・選択肢・影響を記載）

## レビュー・引き継ぎ（独立レビュー、または適格な文書限定・Persistent 専用例外）
- 対象HEAD、担当、判定、指摘への対応（免除時は理由）を記録する。
- GitHub の PR レビュー（review object、作れない場合は PR コメント）には `docs/agents/reviewer.md` の定型で判定・対象HEAD・根拠・証拠・残余リスクを記録する。文書限定の省略または Persistent 専用の自己レビューは、それぞれ専用見出しを使用し、独立レビューと表示しない。
- 競合解消時はベースSHA、双方から残した変更、再検証結果を記録する。
