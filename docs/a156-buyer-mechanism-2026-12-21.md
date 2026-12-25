# A156 買い付け人 (Buyer) 実装メモ — 外部資料確認と採否

2026-12-21、J-2603 仕様修正（tier-3）時点の記録。

## 対象（印刷本文＝正、BGA 台帳 `card_text` と BGA ページ一致）
ほかのプレイヤーが、葦、石材、羊、猪の累積スペースを使うたびに、そのプレイヤーにあなたの食料1を渡せば同じ品物1つを共通のストックから得る。

- スペース: reed_bank（葦）、western_quarry / eastern_quarry（石材）、sheep_market（羊）、pig_market（猪）
- 食料1は owner の supply から acting プレイヤーへ渡される
- 同じ品物1は **共通のストック** から owner が得る（acting プレイヤーの supply から奪うのではない）

## 著名OSS/公式資料で確認した点と採否

| 項目 | 出典 | 採用 | 理由 |
|---|---|---|---|
| 動物は supply には入らない（pastures/stables/pet に収容、 overflow は捨てる） | 公式 Agricola (Revised Edition) ルール（boardgameblob.com/en/game/agricola-revised-edition, theboardgamedb.com rules 参照）| 採用 | 動物の gain は `auto_animal_plan` + `place_animals` で標準配置パスに流す。擬似的に supply に動物を入れる近似は採用しない |
| 食料は supply の品物として受け渡す | BGA カード本文（agricola.cloudfree.jp/?p=3269） | 採用 | owner→acting への 1 食料の移動を既存 `Supply::pay` / `Supply::gain` で実装 |
| 同種の「他者への資源授受」仕組み | florian-rabe/Agricola ソロチェッカー（BSD-3, GitHub）はソロチェッカーで他者交渉機構を持たない（solo checker）| 採用しない（仕組み丸ごと） | 本カードはマルチプレイの他者授受。OSS の単独チェッカーの動作モデルを取り入れる意味が無い。採る点は「品物（good）と動物（animal）の分離」のみ |
| 共通ストックからの取得 | BGA カード本文（above） | 採用 | 初版 `a156_buy_building_resource_from_actor` が acting プレイヤーの supply から奪っていた実装を撤回し、共通ストックから gain する形に修正 |
| スペース別品物マッピング | BGA カード本文 | 採用 | reed→Reed、石材→Stone（両石切場）、sheep→Sheep、boar→Boar。spec JSON の旧 `forest/clay_pit/reed_bank/quarry` は印刷本文と食い違っていたので修正 |

## 採用しない点（理由付き）

-  live dispatch への配線（OtherPlayerInterruptCard を実行時 dispatch から呼ぶ）は本カードの範囲外。A154 と同様に helper のまま登録・不生成（`tests/unified_deal_pool.rs` で固定）。運用は他 tier-3 カードと統一した別タスクに委ねる。
-  animal の pet 配置を超える追加アニメーション/演出は行わない（既存 `place_animals` の standard 動作のみ）。

## 検証
- python scripts/validate_bga_card_specs.py → errors: []
- python scripts/validate_card_catalog.py → errors: []
- rustfmt --check（Cargo fmt はローカル無効のため rustfmt 直接で同等確認）
- cargo nextest run は push 後の GitHub Actions に委ねる（ローカル Rust 実行は禁止）。
