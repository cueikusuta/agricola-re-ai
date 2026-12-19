# D154 煙突掃除人 — PR #778 切り分け監査

- 監査対象: PR #778（`feat(cards): 終了時得点カード11枚...`）からの D154 のみ
- 比較対象: 監査時点の `main` (`208ed973ab56526cd45c4aba74b0ac630d33a6d1`)
- 結論: D154 の定義は `main` に存在し、印刷本文で確認できる発動条件・対象範囲・コストとの不一致は見つからなかった。このため動作定義は変更せず、監査記録のみ追加する。

## 重複・実行状態

- 開いているPRを検索し、本文に `Part of #778` と `D154` の両方を含む D154 切り分けPRは見つからなかった（親PR #778 自身は除外）。
- GitHub Actions の実行中一覧には Rust CI 等があったが、Hermes と判別できる実行はなかった。Hermes の非公開実行盤はこの環境から直接参照できず、`gh gist list` も `Resource not accessible by integration` で取得できなかった。したがって Hermes 側の running 状態を直接確認できたとは主張しない。
- 着手ラベル `atelier:external` は指定の REST API で PR #778 に付与済み。ラベルは解除していない。

## 印刷本文・仕様との照合

照合したリポジトリ内の印刷本文転記（`data/bga-card-base-ledger.csv` の D154 行）:

> あなたは石の家への改築コストを石材2軽減する。得点計算時、石の家に住む他のプレイヤー1人につき、あなたはボーナス1点を得る。

同じ行の出典欄は第三者 BGA カードWiki (`https://agricola.cloudfree.jp/?p=2767`) を示し、公式 Consul Dirigens ルールへの参照として `https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf` を記録している。転記元を一次資料そのものと取り違えず、台帳に記録された本文と現行実装を比較した。

| 観点 | 本文・仕様 | `main` の定義と処理 | 判定 |
| --- | --- | --- | --- |
| 種別・プレイコスト | 職業、カード固有コストなし | `src/cards/band_d.rs` の D154 は `Occupation`、`cost: []` | 一致 |
| 人数条件 | `data/bga-card-specs/D154.json` の適格人数は4人のみ（2・3人は不可） | `CardRequirement::MinimumPlayers(4)` | 一致 |
| プレイ後の場所 | 仕様は `played_area` | `PostPlayDestination::PlayedArea` | 一致 |
| 改築割引の発動・対象 | 石の家への改築時に石材を2軽減 | `src/engine/construction.rs` の `renovation_payment` は、改築先の支払資源が石で D154 を所有するときだけ石の割引へ2を加算する。粘土改築や部屋建築には適用しない。`saturating_sub` で割引の下限は0 | 一致 |
| 得点条件・対象 | 得点計算時、石の家に住む「他の」プレイヤー1人につき1点 | `src/cards/mod.rs` のクロスプレイヤー終了時ボーナスは各プレイヤーの現在の家材質を参照し、D154 所有者自身を除いた石の家の人数を `score_d154_other_stone_houses` で加点 | 一致 |

既存の統合テスト `tests/t_d9a0173b_cost_discounts.rs::d154_chimney_sweep_discounts_stone_renovation_and_scores_other_stone_houses` は、石の改築が石0でも成立することと、他の石の家2軒に対する2点を確認する。ここでいう「得点計算時」は終了時ボーナスの評価として実装されている。

## 仕様記録上の注意

現行 `data/bga-card-specs/D154.json` は `effects: null`、`review.status: needs_resolution`、`implementation_status: not_started` のまま。一方、同ファイルの `review.notes` は本文の2効果を言葉で記録しており、現行 Rust にも D154 の割引・終了時得点処理が存在する。この状態追跡・機械可読効果欄は実装に追随していないが、今回確認した発動条件・対象範囲・コストについて本文と実挙動の食い違いを示すものではない。本PRはユーザー指定の監査範囲を越えて仕様ステータスや語彙を改訂しない。

## 検証・変更範囲

- 変更は本監査記録のみ。保護対象 `.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新規 artifact なし。
- Rust の導入・ローカル `cargo` 実行は行わない。既存の D154 統合テストは上記のとおり対象範囲を確認したが、この監査作業では再実行していない。
- GitHub Actions の `Rust CI` / `CI required` はPR作成後、対象HEADの結果を追記する。
