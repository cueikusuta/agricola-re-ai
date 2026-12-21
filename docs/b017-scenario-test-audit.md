# B017 森林鋤 シナリオテスト網羅性監査

対象: `B017` 森林鋤 (Forest Plow)。2026-12-20 時点の `main` (`398bff0`) のカード仕様・実装・既存テストを照合した。結論として、発動条件、非発動条件、全対象スペース、支払い、前後タイミングがすでにコードテストで検証されているため、テストコードの重複追加は行わない。

## 根拠

- 印刷本文の転記 (`docs/card-catalog-ae-preliminary.csv`) は「木材の累積スペースを使うたびに、木材2を払えば畑1を耕せる。払った木材はその累積スペースに置く。（次に使ったプレイヤーが得る）」。
- `data/bga-card-specs/B017.json` は `after_worker_space`、対象を `forest` / `copse` / `grove` に限定し、任意で木2を払い1畑を耕し、支払った木を累積スペースへ戻す定義。印刷本文と一致する。プレイコストは木1。
- `data/bga-card-tests/B017.json` の `B017-normal` は発動・支払い・畑+1・累積スペース木+2、`B017-declined` は選択辞退時の未支払いを契約化している。

| シナリオ要件 | 既存テストと確認事項 |
|---|---|
| 発動する | `src/cards/band_b_tests.rs::b017_plows_field_on_forest_when_paying_wood` と `b017_paying_wood_returns_it_to_the_accumulation_space`。森で任意効果を選ぶと木2を支払い、畑1を耕し、木2が森の累積スペースに戻る。 |
| 発動しない条件 | `b017_not_triggered_by_other_spaces` は粘土採掘場・漁場・日雇い労働者で不発、`b017_declined_when_insufficient_wood` は木1で支払い不能、`b017_declined_when_paying_is_possible` は支払い可能でも辞退するケースを確認。 |
| 対象範囲の境界 | `b017_plows_field_on_forest_when_paying_wood`、`b017_plows_field_on_copse_when_paying_wood`、`b017_plows_field_on_grove_when_paying_wood` が仕様に列挙された3スペースすべてを確認し、対象外テストがそれ以外を確認。 |
| コスト支払い | `b017_cost_and_points` はカードを出すコスト木1・印刷点0を確認。`b017_paying_wood_returns_it_to_the_accumulation_space` と契約ケース `B017-normal` は効果の木2の支払い、畑、返却を確認。 |
| タイミングの前後 | `src/card_events/tests.rs::b017_optional_decision_e2e_engine_path_pause_resume` で実エンジン上、先に森の通常アクションが処理され、カードが出ている次ラウンドの森使用後に任意判断で一時停止すること、決定後に支払い・耕作・累積スペース返却が適用されることを確認。辞退時は変化なし。ログ再生の状態ハッシュも一致する。 |

このため、既存テストは依頼された各シナリオをすでに網羅している。今回の変更は監査記録のみで、カード定義・実装・テスト・印刷本文に変更はない。公式ルール上の追加の曖昧点は今回の監査では確認していない。

## 検証

Rust のローカル実行は行わない。今回の変更は Markdown の監査記録のみ。GitHub Actions の PR チェック結果は PR Checks を参照。
