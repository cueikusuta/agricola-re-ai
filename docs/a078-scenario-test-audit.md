# A078 カヌー シナリオテスト監査

対象: A078「カヌー」(Canoe)。2026-12-20 時点の `main` (`ed1a447`) を確認。

## 結論

このPRでは実行テストを追加していない。既存のカードシナリオ・本番 dispatcher・エンジン経路テストで、今回要求された条件、対象範囲、支払い、発動タイミングはすでに検証されている。テストを置く `tests/` は依頼で変更禁止であり、同じ検証を重複させないため、根拠を記録する監査PRとした。

## 印刷本文・仕様・実装

`data/bga-card-specs/A078.json` は、木2を支払う小改善、職業1枚以上が前提、1点、漁スペース使用後に食料1と葦1を得る（毎回）と定義する。カード台帳の本文も「累積スペース『漁』を使うたびに、追加で食料1と葦1を得る。」で一致する。実装 `src/cards/presets.rs` の A078 定義も木2・1点・職業1枚以上・Fishing の食料1/葦1で一致しており、印刷本文との不一致は確認されなかった。

## 既存シナリオの網羅根拠

- 発動条件の不成立: `tests/card_scenarios/band_a.rs::a078_prereq_and_fishing_bonus` は職業0枚でプレイ拒否を確認する。また漁以外の DayLaborer ではカード分の食料・葦が増えないことを検証する。
- 発動条件成立・境界: `src/cards/presets.rs::verified_minor_worker_tests::a078_fishing_provides_two_types_of_bonus` は職業0枚では `can_play` 不成立、職業1枚では成立する境界を確認し、漁で食料1・葦1を得る。シナリオテスト `a078_prereq_and_fishing_bonus` では漁の累積食料に追加分が加算される。
- 対象範囲: `src/card_events/tests.rs::a078_canoe_e2e_via_verified_registry_pool` は Forest では発火せず Fishing でのみ2効果が発火することを、本番 dispatcher で確認する。
- コスト支払い: `src/card_events/tests.rs::a078_two_fishing_effects_apply_after_engine_pause_resume` は木3からカードをプレイし、木が1になることを確認する（木2の支払い）。
- タイミング前後: 同じエンジン経路テストは A078 プレイ後の Fishing 配置で2効果が発生し、順序選択による pause/resume 後に食料・葦へ反映されることを確認する。Fishing 以外の行動では追加効果なし。

以上の既存検証が指定された各要件をカバーしているため、追加シナリオは不要と判断した。