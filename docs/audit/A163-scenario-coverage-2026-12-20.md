# A163（熟練建築家 / Building Expert）シナリオテスト監査

監査対象は現在の `main`（基点 `a8ed56a`）にある A163 定義・発火経路・既存テスト・仕様JSON。重複確認時点で、タイトルに A163 と「シナリオ」または「テスト追加」を含む open PR はなく、カード台帳の A163 `review_status` も `tested` ではなく `inventory_only` だったため作業を続行した。

## 結論と印刷本文照合

印刷本文は `data/bga-card-base-ledger.csv` の A163 `card_text` 転記を基準とし、仕様 `data/bga-card-specs/A163.json`、テスト契約、実装 `src/cards/band_a.rs` の定義を照合した。本文は「資材市場を使うたび、その使用が自分の1〜5番目の人物なら、順に木材・レンガ・葦・石材・石材を1つ得る」という内容である。実装は `Space::ResourceMarket` に限った `AfterWorkerOrdinalAccumulationGain`、同じ5段階の1資源獲得、`every_use` と一致する。A163 はコストなし・印刷点0・プレイ後は自分の場であり、実装定義とも一致した。効果本文と定義の食い違いは見つからず、カード定義は変更していない。

出典の区別: 印刷本文は台帳の転記、BGAカードページ `https://agricola.cloudfree.jp/?p=3262` と Unofficial Compendium v4.1 の A163 項目は照合用の第三者資料であり、公式一次出典とは扱わない。既存の仕様 `references` に両資料が記録されている。公式ルールはワーカー配置後のイベント順序を確認する一般ルールとして参照し、カード固有の語句を補う根拠にはしていない。

## 追加した実動シナリオ

テストは既存の `dispatch_after_worker_with_previous` 本番ディスパッチ経路を使う。保護対象の `.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。

| 条件 | 実動テスト | 確認内容 |
| --- | --- | --- |
| 発動・段階境界 | `a163_resource_market_ordinal_tiers_and_every_use` | 人物1〜5で木材／粘土／葦／石材／石材を各1つ得る。人物1で2回使うと木材が累積2となり、使用のたびに発動。 |
| 非発動・範囲外 | `a163_wrong_space_missing_card_and_out_of_range_ordinal_do_not_trigger` | 森林使用、人物6、人物番号0、未プレイのA163では4種のボーナス資源を得ない。 |
| 所有者境界・プレイ前後 | `a163_triggers_only_for_its_owner_and_only_after_it_is_played` | A163を持たないプレイヤーの使用では持ち主も報酬を得ない。持ち主の人物2の使用は粘土1。プレイ前の使用は遡及せず、プレイ後の使用だけ発動。 |
| コストと定義 | `a163_definition_matches_free_printed_effect`、`a163_bonus_does_not_pay_a_cost_or_consume_other_goods` | 職業のプレイコストなし・0点・場に残ること、印刷された5段階のみの効果であること、木材以外の手持ち資源を消費しないこと。A163に印刷された支払いコストはないため、費用支払いシナリオは「支払いなし」の境界を確認。 |
| 発火タイミング | 上記ディスパッチテスト | ワーカー配置後の発火を本番の after-worker dispatch から確認し、毎回の使用、所有者のカードが有効になった後だけの適用を確認。 |

## 契約JSONと仕様参照

`data/bga-card-tests/A163.json` に人物2・3・4の各報酬、資材市場以外の不発、人物6の範囲外、プレイ前の不発を加えた。既存の人物1・5ケースと合わせて全8ケース。`scripts/build_bga_card_specs.py` の A163 登録を更新し、生成した `data/bga-card-specs/A163.json` の `review.test_case_ids` と契約IDを同期した。ビルダーが正本のため、JSON手編集での不一致は作っていない。

## 検証と状態

- `python scripts/build_bga_card_specs.py --cards A163 --force` — 成功（A163の仕様・契約を再生成）。
- `python scripts/validate_bga_card_specs.py` — 成功、`errors: []`。
- Rust検証は指定どおりローカルでは実行しない。GitHub Actions の `Rust CI` / `CI required` をPRの最新HEADで確認する。
- 台帳の実装状態は元から `inventory_only` / `not_started`、仕様の `implementation_status` も `not_started`。このシナリオテストPRでは台帳・実装状態を独自判断で昇格させない。
