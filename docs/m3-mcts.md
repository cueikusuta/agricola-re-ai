# M3: 観測からのMCTS（実験版）

- 実行: `cargo run --release --locked -- --mcts --seed 42`
- 探索回数: `--mcts-simulations 48`（探索1手あたり48プレイアウト）。既存`--eval`と排他。
- 木探索はUCT。各手番の探索者はその手番プレイヤー自身の首位獲得確率を最大化する。手の最終選択は勝率を優先し、標本勝率が2.5ポイント以内なら平均得点差で選ぶ。
- 公開済みラウンドカードから各ステージの未公開カードを求め、プレイアウトごとにシャッフルする。ゲームの内部山札・隠しRNGはAIへ渡さない。
- シミュレーション中の合法性は実際のGameエンジンで検証。細部決定はSimpleDetails、プレイアウトは主にM2 EvaluationPolicyを利用。
- 注意（履歴と現状）：M3実装時点では公開 `Observation` に過去の井戸建設ラウンドがなく、将来配給の既存予約を厳密復元できなかった（探索内は近似）。現在は公開状態 `PublicState::well_food_schedule`（`obs.public.well_food_schedule`、PR #267 で導入・`88b5594` で `PublicState` に集約）が未消費の予約ラウンドと受取人を保持し、`mcts::sample_game` が `well_food_schedule` と `delayed_well` の双方を厳密に復元する（`c3b1019`）。
- 本機能の追加は強さの証明ではない。異なる固定シード・先後を交換したベンチマークでM2との差を測定すること。
