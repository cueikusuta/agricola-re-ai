# A087 修理屋 — シナリオテスト監査

## 対象と本文照合

対象カードは A087 修理屋 (Conservator)。`data/bga-card-base-ledger.csv` の A087 行に転記されたカード本文は「木の家をレンガの家にせず、直接石の家に改築できる。」である。`data/bga-card-specs/A087.json` は職業・プレイコストなし・印刷点0点とし、木の家から石の家への直接改築を常時の任意効果として記録している。実装 `src/cards/presets.rs` の A087 定義と一致し、本文・仕様・実装に修正すべき不一致は見つからなかった。

本文は必要資材数や他の通常改築先の選択を変更するとは書いていない。通常の改築費用は2016年改訂 Lookout 公式ルールに従い、各部屋分の対象素材と葦を支払う。台帳が記録する公式ルール参照は <https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf>。カード本文の転記と BGA カード記録の参照先は `data/bga-card-base-ledger.csv` の同じ行および `data/bga-card-specs/A087.json` の `bga.references` にある。補助資料を印刷本文そのものとは扱っていない。

## 追加したシナリオ

- `A087-standard-route-after-play` を `src/engine/grow_with_minor_regression_tests.rs` に追加。A087を実際にプレイした後、3部屋の木の家から通常のレンガの家を選び、次の別の改築スペースでレンガから石へ改築する。各3部屋分のレンガ/石と各改築時の葦1を支払い、最終状態と資材残高を確認する。三つの行動を同一ラウンドで行うため、セットアップも家族3人・部屋3つにしている。
- 同じケースを `data/bga-card-tests/A087.json` に登録し、仕様 `review.test_case_ids` と同期した。

この追加で、本文が許す「木→石の直接改築」が従来の木→レンガ→石ルートを置き換えないこと、A087プレイ後の各タイミングと通常コストが連続することを明示した。

## 既存シナリオによる必須条件の網羅

- 発動条件を満たす: `a087_conservator_engine_wood_to_stone_renovation` は Lessons でカードをプレイし、受動効果の登録後に木→石を実行する。
- 発動条件を満たさない: `a087_conservator_engine_without_card_stone_move_stays_illegal` は未所持・粘土不足の状態で木→石を拒否し、家と資材を不変に保つ。
- 境界・コスト: `a087_conservator_engine_three_room_stone_cost_boundary` は3部屋に2石では支払えず、3石なら成功することと、石・葦の支払いを検証する。`tests/card_scenarios/band_a.rs` にも2石不足と通常3石のケースがある（保護対象のため今回変更なし）。
- 対象範囲: 新ケースで木→レンガの通常ルートを確認する。既存の `tests/renovation_destination_choice.rs::a087_can_spend_either_material_on_either_standard_space` は両方の改築スペースで木→レンガと木→石の行先を確認し、`a087_clay_only_ordinary_work_is_legal_for_human_cpu_and_replay` は石資材がない時にA087が木→石を強制しないことを確認する（保護対象のため今回変更なし）。
- タイミング: 実エンジンでA087をプレイした後に効果が使えることを上記正常系が確認する。新ケースはその後の通常改築段階への遷移を続けて検証する。

`tests/`、`.github/workflows/`、`Cargo.toml` は変更していない。印刷本文と仕様の齟齬を理由とする定義修正は不要。
