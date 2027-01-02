# AI実験・大量試合運用規約

共通原則はルート直下の [`AGENTS.md`](../../AGENTS.md) を参照する。本書は旧 `AGENTS.md` 第10〜13項（M7以降の工程・AI評価・自己レビュー・GitHub Actions大量試合運用）を切り出した正本である。

10. **M7以降の開発**：M8のルール正確性・詳細合法行動API・評価基盤を先行し、M9日本語UI、M10 4人カード、M11ドラフト、M12〜M15 AI実験を段階的に進める。マイルストーン番号とIssue対応はロードマップ（`docs/roadmap-m7-onward.md`）を読む。
11. **AIの評価**：首位率+5パーセントポイントを暫定目標、1手思考上限10秒、初期1,000試合（95%区間・必要数の再計算）。最終優先順位は首位率→期待順位→得点差→計算コスト。得点差を学習報酬として使う場合も首位率で最終検証する。未公開手札、未来カード、内部seedをAIへ渡さない。
12. **自己レビュー**：処理のまとまり、関数、コミットの各単位で自己レビューして問題を修正する。公式ルール疑義は Issue または仕様JSONの `review.unresolved_fields` に分離し、一次出典で確定できる範囲だけ実装して未確定部分は保留する。1 Issue=1目的=1ブランチ=1PR。**M14のG0〜G3ゲート未達なら大規模学習に進まない**。
13. **GitHub Actions大量試合運用**：通常PRの必須CIは`ci.yml`の軽量な`CI required`集約（lint/test/benchmark）だけを実行し60秒以内を目標に維持する。重いジョブはPRの既定経路から外して階層化する（[CIの実行条件](../ci-performance.md)）。
    - `Mode-wide Simulator Verification`（2/3/4人×追加タイルOFF/ON×各1,000試合）と`G0 gate`（証拠・1,000エピソード・各arm 1,000試合）は**mainのnightly schedule（毎日 03:00/03:30 JST）と`workflow_dispatch`**で別ワークフロー実行し、同一実行SHA・Artifact・fail-closedのpass/hold/failを記録する。
    - `Browser UI E2E + Full Game`は nightly・`workflow_dispatch`・Web 関連パスを変更した ready PR で実行する（main への merge push では実行しない）。E2E スモークと14ラウンド Full Game は同じビルド済みサーバー・ブラウザセットアップを共有する。PRで先に重いUI検証を行いたい場合だけラベル`ci:heavy`を付け、変更パスに関係なく両方をオプトイン実行する。単なるdocs/UI変更や既定PRで大量ジョブを走らせない。
    - **AI直接対戦・大量学習などの計算量が変化する実験は自動起動せず**、ゲート・試合数・seed・時間/CPU予算を確認し、必要なActions実行権限を持つAIエージェントまたは管理者が`gh workflow run`等で明示起動する。標準GitHub-hosted CPUを使用し、有料GPU/大型ランナーは明示判断なしに使わない。ArtifactとRun URLを後で検証し、CIの緑色だけで実験の強さ/公式照合を認定しない。
