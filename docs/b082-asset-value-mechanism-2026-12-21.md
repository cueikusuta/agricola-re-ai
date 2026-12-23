# B082 資産価値 (Asset Value) 実装メモ — 外部資料確認と採否

2026-12-21、カード定義登録（tier-2、Issue #2595）時点の記録。前提語彙（収穫後任意購入トリガー `after_harvest_optional_purchase`）は main 統合済み（PR #2296、commit `8ac329a05`、語彙記録は `docs/bga-card-effect-vocabulary.md`）。

## 対象（印刷本文の要約、BGA 台帳 `card_text` および spec JSON `review.notes` と一致）

各収穫の後に、建設資材をちょうど1つ購入できる。印刷表は4択: 食料1→木材1、食料1→レンガ1、食料2→葦1、食料2→石材1。1収穫につき最大1回（`max_total: 1`）。小進歩、コストなし、点数なし。

## 実装の構成

- 定義: `src/cards/band_b.rs` に `CardDefinition { id: "B082", kind: MinorImprovement, cost: [], points: 0, effects: [AfterHarvestOptionalPurchase], post_play: PlayedArea }`。
- 効果: 新規 `CardEffect::AfterHarvestOptionalPurchase`（enum 末尾追記、既存バリアントの serde 表現は不変）。印刷の4択表は語彙側の `crate::harvest_and_trigger_ops::AssetValuePurchase` が単一の正とし、定義は unit バリアントで参照する（表の二重管理を避ける）。
- エンジン配線: 収穫テール dispatch（`EventKind::AfterHarvestComplete`、C113 冬場の管理人と同一サイト）で解決。ハンドラ `card_events/harvest.rs::handle_after_harvest_optional_purchase` は語彙の `apply_asset_value_purchase` を経由し、支払いと獲得を原子に行う。
- 統合テスト: `src/card_events/b082_asset_value_scenario_tests.rs`（`tests/` は本変更の保護パスのため、A156 と同様に scenario スイートとして配置）。

## 著名OSS/公式資料で確認した点と採否

| 項目 | 出典 | 採用 | 理由 |
|---|---|---|---|
| 収穫の3相（畑/食料/出産）の解決後に収穫固有の任意選択を提示する構造 | Lehi-Innovation boardgame-rules の Agricola ページ（`https://lehi-innovation.github.io/boardgame-rules/rules/agricola/`） | 採用 | 任意購入は各相の評価とは独立に、収穫の終わり（`AfterHarvestComplete`）で1回だけ提示する。C113 と同じサイトを使う |
| 購入しない選択は異常終了させない（decline は正常完了） | open-agricola（Apache-2.0、`https://github.com/titanxxh/open-agricola`）のカード契約と収穫の任意選択の分離 | 採用 | 語彙 `PostHarvestPurchaseChoice::Decline` が `Ok(None)` で正常完了。エンジン側は「買える選択肢がない」（食料0）が decline に相当し、dispatch は失敗しない |
| 「各収穫の後に…購入できる」の may＝任意 | 2016年改訂版 Lookout 公式ルールの収穫の章（収穫フェイズの解決手順） | 採用 | 任意のため、支払えない場合は部分支払いをせず何も起きない（原子性）。語彙契約 `data/bga-card-tests/B082.json` と一致 |
| 収穫テールでプレイヤー決定チャネルを持てない制約下での既定動作 | 本リポジトリの既存決定: 収穫テールは `pause_permitted: false`（PR #385 review finding (c)）。C113 冬場の管理人が同一サイトで固定エンジンポリシーを採用済み、複数択の先頭採用は C103 青果商 / E102 獲得者（B009 むち系）の「印刷順に最初に払える選択肢」 | 採用 | エンジンは印刷順（木→レンガ→葦→石）で最初に払える1択を買い、食料0で辞退とする。対話的な所有者決定は語彙 `PostHarvestPurchaseTrigger` に残す |
| 収穫テールでの対話的プロンプト（購入の可否を選ばせる） | open-agricola は対話的に選択を提示 | 採用しない（エンジン経路では） | 収穫テール dispatch は決定を運べず、保留 created there には解決窗口がない。対話ウィンドウは語彙 API（ドライバが一時停止できる経路）として提供済み |

## 採用しない点（理由付き）

- `AfterHarvestOptionalExchange`（C113）の流用: 単一の固定交換組しか持てず4択を表現できない（`docs/ae-lane-b-card-implementation-survey-2026-12-08.md` §3.3 の記録どおり）。unit バリアントの新設で語彙を参照する形にした。
- 定義側への4択表の複製（`offers` フィールド持たせ）: `AssetValuePurchase` が既に印刷表の唯一の符号化であり、契約テスト（`harvest_and_trigger_ops.rs` の contract 統合テスト）が検証済み。二重管理は避けた。
- B065/B079/B111 など同ファイルの他カード定義・語彙モジュール自体の改変: 触る範囲外（Issue #2595 の禁止範囲）。

## 検証

- `python scripts/validate_bga_card_specs.py` → errors: []（実行記録は PR 本文に記載）
- `python scripts/validate_card_catalog.py` → errors: []
- `python scripts/check_bga_card_status_consistency.py` → 台帳・spec・Rust 実装の整合（B082 は `tested` で一致）
- `cargo fmt --all -- --check`（ローカル実行可の書式検査のみ）
- `cargo nextest run`（追加統合テスト含む）は push 後の GitHub Actions に委ねる（ローカル Rust 実行は禁止）。
