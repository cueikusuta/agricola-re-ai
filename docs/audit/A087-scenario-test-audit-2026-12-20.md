# A087 修理屋 — シナリオカバレッジ監査

## 本文・定義の照合

対象カードは A087 修理屋 (Conservator)。`data/bga-card-base-ledger.csv` の A087 行に転記された本文は「木の家をレンガの家にせず、直接石の家に改築できる。」である。`data/bga-card-specs/A087.json` は職業・プレイコストなし・印刷点0点とし、木の家から石の家への直接改築を常時の任意効果として記録している。`src/cards/presets.rs` の A087 定義と `src/engine/construction.rs` の改築行先処理に食い違いはなく、本文との不一致修正は不要。

本文が変更するのは木の家から石の家を直接選べる点であり、改築費用の変更や通常の木→レンガ経路の禁止は書かれていない。通常の改築では対象素材を部屋数分と葦1を支払う。公式ルール参照は `data/bga-card-base-ledger.csv` の A087 行に記録された2016年改訂 Lookout ルールブック <https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf>。印刷本文の転記は台帳に限って参照し、BGA補助資料を印刷本文とは扱っていない。

## 既存シナリオでの網羅根拠

A087について今回追加可能な振る舞いシナリオはなく、必須条件はmainの既存テストで網羅済みである。対応する3契約ケースを `data/bga-card-tests/A087.json` に記録し、仕様の `review.test_case_ids` と同期した。

- **発動条件を満たす・タイミング**: `src/engine/grow_with_minor_regression_tests.rs::a087_conservator_engine_wood_to_stone_renovation` は Lessons でA087を実際にプレイし、受動効果が登録された後に木→石を行う。2部屋分の石と葦を支払い、家と資材残高も検証する。
- **発動条件を満たさない**: `a087_conservator_engine_without_card_stone_move_stays_illegal` は未所持で石と葦があっても、粘土のない木の家から石への行先が不成立であること、および資材・家が不変であることを確認する。
- **範囲境界・コスト境界**: `a087_conservator_engine_three_room_stone_cost_boundary` は3部屋時に石2では不成立で資材を消費せず、石3なら直接改築できること、石3と葦1の通常コストを確認する。
- **行先の範囲と通常経路**: `tests/renovation_destination_choice.rs::a087_can_spend_either_material_on_either_standard_space` は2種類の改築スペースで、A087所持時にも木→レンガと木→石の両方を選べることを確認する。`a087_clay_only_ordinary_work_is_legal_for_human_cpu_and_replay` は石を持たない場合、A087が直接石行きを強制せず木→レンガだけが候補になることを確認する。
- **支払い前後**: 上記のエンジン実行シナリオはカードプレイが先、改築が後であり、改築成立後の資材差分を検査する。通常ルートの連続改築と各費用は `a087_can_spend_either_material_on_either_standard_space` および同ファイルの C013 改築行先テストの共通エンジン契約でも裏付けられている。

保護対象 `tests/`、`.github/workflows/`、`Cargo.toml` は変更していない。既存テストが必要なシナリオ条件をすでに検証しているため、重複する実動テストは追加せず、この監査記録を残す。
