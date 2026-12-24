# C059 シュナップス蒸留所 — PR #954 切り分け監査

日付: 2026-12-19  
対象: **C059 シュナップス蒸留所 (Schnapps Distillery)**。監査対象ベースはこの日の `origin/main` / `35246789de9c9a4b56a3f26ff62de91b542b7443`。

> **追補（2026-12-23、PR #919 の切り分け）**: 本書の「終了時得点」の判定（一致）は取り消す。当時の実装は供給の野菜だけを数え、畑・カード畑に残る野菜を含めていなかった。公式の採点規定に合わせて修正した。根拠は [`docs/rule-decisions.md` の「C059 の5つ目・6つ目の野菜」](rule-decisions.md#2026-12-23-c059-シュナップス蒸留所5つ目6つ目の野菜の数え方pr-919-切り分け) を参照。種別・コスト・印刷点・給餌フェイズの交換についての判定は変わらない。以下は 2026-12-19 時点の記録である。

## 結論

- 現在の `main` に C059 の仕様・カード定義・発動処理・終了時得点処理が存在する。印刷本文の記録、`data/bga-card-specs/C059.json`、実装の間で、発動条件・対象範囲・プレイコストの食い違いは見つからなかった。
- C059 の実装差分は **0 件**。この PR は監査結果の記録だけを追加する。
- `data/bga-card-specs/C059.json` は `review.status: "bga_checked"`、`unresolved_fields: []`。本監査では仕様・台帳の状態を変更しない。

## 印刷本文との照合

カード本文の原文は再掲せず、`data/bga-card-base-ledger.csv` の C059 行にある許可済み本文転記を要約して照合した。同行は、給餌フェイズに野菜ちょうど1を食料5へ交換できることと、得点計算時に5つ目・6つ目の野菜それぞれに1点を得ることを記録している。構造化仕様は `data/bga-card-specs/C059.json`、契約上の期待値は `data/bga-card-tests/C059.json` で確認した。

| 項目 | 本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・プレイコスト・印刷点 | 小進歩。石2＋野菜1。印刷点2 | `src/cards/band_c.rs` の C059 定義は `kind: minor`、`cost: [(Stone, 2), (Vegetable, 1)]`、`points: 2` | 一致 |
| 発動時点・頻度 | 各収穫の給餌フェイズ（仕様 `harvest_feeding` / `every_harvest`） | `CardEffect::HarvestFeedingOptionalExchange` を `src/harvest.rs` の給餌交換処理が実行 | 一致 |
| 発動条件・任意性 | C059 の所有者が任意に選ぶ。野菜を1個ちょうど支払う | `FeedingPlan.c059_cook` が選択を表し、処理は C059 を所有し、選択済みで、野菜が1個以上ある場合のみ野菜1を減らして食料5を加える | 一致 |
| 対象 | カード所有者自身の野菜・食料 | 各プレイヤーの `FeedingPlan` と `Player` に対する処理。カード非所有者の状態を対象にする経路なし | 一致 |
| 効果のコスト | 使用1回につき野菜1。カードを出すコストとは別 | `give: Vegetable × 1`、`receive_food: 5`。野菜がない場合は交換を適用しない | 一致 |
| 終了時得点 | 野菜の5つ目と6つ目が各1点（合計は5個で1点、6個以上で2点） | `ScoreBonusRule::VegetablesFifthSixth` は供給野菜数から4を引き、上限2点。カードを所有している場合に終了時得点へ加算 | 一致 |

### 実装・テストの根拠

- `src/cards/band_c.rs` — C059 の種別、コスト、印刷点、給餌交換、終了時ボーナス定義。
- `src/harvest.rs` — `execute_harvest_feeding_exchanges` 内の C059 所有・選択・野菜残数確認と交換。既存ユニットテスト `c059_cooks_vegetable_to_food` は野菜1→食料5、`c059_fails_when_no_vegetable` は野菜0時に変化なしを確認。
- `src/cards/mod.rs` — `ScoreBonusRule::VegetablesFifthSixth` の採点。既存テスト `c059_end_game_scores_fifth_and_sixth_vegetable` は0・4・5・6・9個を確認し、5個で1点、6個以上で2点に上限となることを固定。`c059_end_game_requires_owned_card` は未所有時に得点しないことを確認。
- `data/bga-card-tests/C059.json` — 調理の受諾・辞退と、野菜4・5・6個の得点契約ケース。
- 保護対象の `tests/` は変更しない。既存の C059 名指しユニットテストが今回照合した条件を確認している。

## PR #954 と切り分け範囲

GitHub API の PR #954 現況は、タイトルが「E146 転売人 (Reseller) を実装:進歩直後の印刷コスト獲得オファー」であり、依頼文の C059 と一致していなかった。PR のファイル一覧は指定どおりファイル単位でページング取得し、C059 の切り分けPR（本文に `Part of #954` と `C059` を含む open PR）がないこと、および C059 を対象にした running の Hermes 実行がないことを確認した。PR #954 の変更をこの C059 監査へ取り込まず、現在の `main` のみを対象にした。

## 典拠と限界

- `data/bga-card-base-ledger.csv` の C059 `card_text` 転記（カード本文。原文を本書へ複製しない）。
- `data/bga-card-specs/C059.json`（構造化仕様と参照先。参照先には BGA Wiki のカードページと英語カード一覧が含まれる。いずれも二次資料）。
- `data/bga-card-tests/C059.json`（実装契約ケース）。
- `data/bga-card-base-ledger.csv` に記録された `consul_dirigens_rule` の Lookout 公式ルールPDF参照はルール資料の参照先として記載されているが、この監査ではカード本文の根拠として扱っていない。カード原文の独立した一次資料画像を新たに取得・同梱していない。

既存の `docs/audit/deepai-test-audit-deck-c.md` および `docs/audit/freebuff-impl-source-check-part2.md` には、C059 の終了時ボーナスが未実装とする過去の記録が残っている。これらの記述は現行実装と一致しないため、現在の判定には使わず、過去時点の監査記録として扱う。
