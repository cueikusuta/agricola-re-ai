# PROGRESS — 収穫フェイズ効果カード（feat/deepai-harvest-cards）

再開点: 下記「次の作業」から続ける。結果の詳細は `result-deepai-harvest-cards.md`。

## 完了
- [x] 対象抽出: `data/bga-card-specs/` の trigger（harvest / harvest_start / harvest_end / harvest_field_phase / each_field_phase / harvest_breeding など）を走査し、main で実装済みのものを除外。
- [x] 重複確認: open PR（#321, #486, #502, #505, #538, #539, #503, #543, #545）と m10/* ブランチ。E061 は src 実装なし（`origin/m10/hermes-e-band-ch01` はスペース JSON のみ）。
- [x] E061 揚げ床: 実装（`HarvestStartGain`、Prerequisite `MinimumCropFields grain 2`、費用 粘土2・石2、1点、収穫開始に食料4）。テスト `e061_cost_points_prerequisite_and_unconditional_harvest_food`。
- [x] ゲート: `cargo fmt`、`cargo clippy --all-targets --all-features --locked -- -D warnings`、`cargo test --lib e061`、`--test m6_verified_pool`、`mcts::tests::sample_game_distribution_digest_is_stable`（プール変更のため）。

## 次の作業（未実装の候補。詳細理由は結果ファイル参照）
- B039 機織り機: 畑フェイズ食料（羊1/4/7で食料1/2/3）+ 得点（羊3頭ごと1点）。段階的閾値の新 variant が必要。
- B070 / B082 / E039 / E134 / E153 など、収穫開始・終了の交換効果: プレイヤー選択を伴う決定ポイントが必要。
- A064 大麦製粉機: 代替費用（木1+粘土4 / 石2）のモデリングが必要。
- C054 市場の屋台 / A061 唐箕 / A059 じゃがいも畝立て機 / E132 野菜愛好家: 人間の判断または engine 拡張待ち（結果ファイル「人間への確認事項」）。
- 対象外（方針どおり除外）: 将来の場所に置く効果、柵支払い（A034, C054の柵）、D007、#331/#439/#544、動物系 A148/A166/E030/E159（別担当）、D038（#486）、D133（収穫の食事フェイズ）。
