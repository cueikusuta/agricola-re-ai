# E144 切り分け監査（PR #954）

## 結論

PR #954 の切り分け対象 E144（セールスマン）について、`main` のカード定義・効果処理を
印刷本文（`data/bga-card-base-ledger.csv` の E144 行の転記）と照合した。発動条件
（建設側の発火）と対象範囲（変換効果の認識）に食い違いが計2件見つかったため、
本PRで修正し、回帰テストを追加する。コストに食い違いはない。複数資源種の選択付与に
関する仕様との差はルール解釈の確定が必要なため Issue に記録した（下記「未解決」）。

## 印刷本文との照合

台帳転記の効果要件は「いずれかのプレイヤーが建築資材を食料に変換する効果を持つカードを
プレイするか建設するたび、その建築資材ちょうど1つと葦1を得る」と要約できる。原文の
長文引用・カード画像はこの記録に含めない。要点は (1) 起点が「プレイまたは建設」であること、
(2) 対象が「建築資材→食料の変換効果を持つカード」であること、(3) 付与が「変換対象の
建築資材1＋葦1」であること、の3点。

- `data/bga-card-specs/E144.json`: 効果は `trigger_batch_source` で、変換資源ごとに
  `BuildingResourcesConverted` 由来で建築資材1と葦1を付与する設計。`cost` は空で、
  プレイコストなし（効果のみ）という印刷本文と整合する。
- `src/cards/band_e.rs`: E144 の定義（Prerequisite 4人以上＋上記トリガ）。既存テスト2件は
  大進歩 `Detail::Buy` 経由の建設発火と、変換カード（合成カード）プレイ発火を確認する。

## 食い違い (A) 発動条件 — 建設側の発火漏れ（修正済み）

`main` で「major improvement の建設」に E144 が発火していたのは大進歩スペースの
`Detail::Buy` と `buy_major_for_on_play`（A139/D002/D003 の on_play 付与）の2経路のみで、
以下の建設経路が漏れていた。漏れはすべて `trigger_wares_salesman_for_building_resources`
の追加で修正した。

- 会議所（MeetingPlace）の `Detail::Buy` / `Detail::BuyDetailed` / `Detail::BuyWithMode` の3経路
  （`web/index.html` は大進歩購入に `BuyWithMode` を送るため、UI経路そのものが漏れていた）
- 大進歩スペースの `Detail::BuyDetailed` / `Detail::BuyWithMode`
- 大改造（HouseRedevelopment）のボーナス改良建設 `Detail::Renovate` / `Detail::RenovateDetailed`
- `buy_offered_major_improvement`（Hollow Warden らの提示購入、`PendingKind::ImprovementAction`）
- `SpendCardCounterForMajorImprovement`（E027 貯金箱のカードカウンター払い建設）
- `model.rs` の `MajorOrMinorOption::Major` 解決（A095 由来の付与アクション）
- `site_manager.rs` の `resolve_site_manager_purchase`（D095 割引購入）

E027 のハンドラ内フリービルド（`card_events/counters.rs`）はハンドラの借用構造で発火呼出しが
できないため、`dispatch_after_clay_construction_with_accumulations` が走査前の改良数を
スナップショットし、走査中に増えた改良を1件ずつ `trigger_wares_salesman_for_new_improvements`
で報告する（冪等・1件1回）。カウンター支払い建設（上記 `SpendCardCounterForMajorImprovement`）
は保留経由で増えないため、発火点を直接追加してカバーする。

## 食い違い (B) 対象範囲 — 変換効果の認識漏れ（修正済み）

PR #954 の走査（`building_resources_converted_to_food_by_card`）が認識していた効果形は
`OnPlayExchange`（receive=Food）・`AfterWorkerOptionalExchange`（receive=Food）・
`HarvestFeedingOptionalExchange`＋E054ハードコードで、BGA Wiki の誘発対象リスト（PR #953 の
`docs/e144-candidate-audit.md`、二次資料）のうち既に `main` に定義済みの10枚のうち5枚
（A108 建築資材置き場・C055 救貧院・C139 葦採取・D108 石切所・E153 石工）しか
カバーしていなかった。残る5枚は以下の効果形を持ち、5型の追加で認識するようにした。

| カード | 効果形（追加したマッチ） | 付与資源 |
| --- | --- | --- |
| A034 剪定ばさみ | `AfterFenceBuildExchange`（木材→食料の交換） | 木材 |
| A138 建築用品店 | `AfterWorkerOptionalPayForFoodPerPersonAndGood` | 木材 |
| B053 彫刻学科 | `NonHarvestRoundEndChooseExchange`（木材→食料・石材→食料） | 木材・石材 |
| B109 屋根ふき職人 | `AfterOccupationPlayOptionalPayForFoodPerOccupation` | 木材 |
| D046 葦細工師 | `Anytime(PlaceOnFutureRoundSpaces)`（葦→将来ラウンド食料） | 葦 |

対象リスト残り14枚（A040/A048/A056/A159/B042/C153/D060/D107/D133/D155/E039/E054/E106/E109）は
`main` に Rust 定義がないため追加対象なし。C054 露店は PR #953 の判定どおり「プレイ時の
交換」＝建設でもプレイカードの変換でもないため対象外とし、本PRでも除外を維持する。
E054（Bug #168281 の対象）も定義なし。

## 境界（挙動を変えていないもの）

- D027 再訓練（Retraining）の改良交換（例: Joinery→Pottery）は「交換」であって「建設」では
  ないため E144 を発火させない。`anytime_free_action_ops.rs` の交換はこの解釈のまま。
- 大改造の改築（Renovate）自体は建設ではないが、改築に伴うボーナス改良の「建設」は発火対象
  （上記修正でカバー）。
- `card_events/on_play.rs` の建設系 on_play 効果（オーブン建設等）が建てる改良は
  非変換（オーブン・暖炉・井戸）なので E144 の対象外。変換対象が増えた場合は本走査が
  自動で認識する。

## 未解決 — 複数資源種の選択付与（Issue に記録）

仕様（`choice_when_multiple: true`、BGA Bug #168281）では、プレイ時に変換対象が複数資源種
（C055 救貧院=3種、B053 彫刻学科=2種）なら所有者が1種を選ぶ。現状の発火は
`goods[0]`（先頭）を自動付与し、選択 UI・保留決定キューを経由しない。選択が必要になるのは
プレイ時のみ（建設時は Joinery/Pottery/Basketry の単一型固定）。`PendingKind::ChooseGain`
（`src/pending.rs`、E122 で使用中）は既存の選択機構だが、ディスパッチチェーンの pause
伝播（E146 級の仕組み）が必要で、1PRに収まらないため Issue に切り出した。

## 追加した回帰テスト

`src/cards/band_e.rs`（テスト保護のため `tests/` は変更していない）。

- `e144_wares_salesman_triggers_on_major_build_via_buy_with_mode` — UI購入入経路（発動条件A）
- `e144_wares_salesman_triggers_on_major_build_via_buy_detailed` — 在庫購入経路（発動条件A）
- `e144_wares_salesman_ignores_non_converter_major_build` — 非変換（Well）建設では不発（発動条件A）
- `e144_qualifying_converter_card_scan_matrix` — 対象10枚の走査結果マトリクス＋非変換カードの空
  結果（対象範囲B）

`data/bga-card-tests/E144.json` に上記に対応する契約ケースを記録し、
`data/bga-card-specs/E144.json` の `review` を更新した。

## 独立レビュー指摘の対応

- `src/engine.rs` の EOL: 実装時にファイル全体が CRLF→LF に書き換わっていたため、
  `main` の各行の EOL を保持したまま実質変更（発火呼び出し追加9箇所）のみを残して
  復元した。`main` との差分は実質変更のみになっている。
- `tests/a122_pan_baker.rs` の seed 探索範囲（0..512→0..100_000）: E144 とは無関係な
  混入変更のため revert した（`tests/` は保護パス）。同変更は `main` 側でも
  #2457 で同一内容が入っており、マージ時の競合はない。

## 検証

依頼どおりローカル Rust ツールチェインの導入・`cargo` 実行はしていない。検証は
`python3 scripts/validate_bga_card_specs.py`、`python3 scripts/card_verification_blockers.py`、
`python3 scripts/validate_card_catalog.py`、`python3 -m unittest discover -s tests -p 'test_*.py' -v`
と `git diff --check`、およびこのPRのヘッドでの GitHub Actions「Rust CI」（rustfmt・clippy・
cargo test・性能確認）による。CIの結果はPR本文に追記する。

## 出典・範囲

- 一次情報: 印刷カード本文の台帳転記（`data/bga-card-base-ledger.csv` E144 行）。本記録は
  原文を再掲せず要約のみ。
- 二次資料: BGA Wiki カード項目（`https://agricola.cloudfree.jp/?p=2609`、27枚リストと
  複数資源時の1種選択）、BGA Bug #168281（E054 選択・葦1）、PR #953 の
  `docs/e144-candidate-audit.md`。一次出典としては扱わない。
- PR #954 の他カード（E146 転売人ほか）や元PRのマージ・ラベル解除はこの切り分けの対象外。
