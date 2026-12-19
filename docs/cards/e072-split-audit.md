# E072 アーティチョーク畑 — PR #729 切り分け監査

## 判定

現行 `main`（監査時 HEAD `dea8b8d27a9bf82b154ac1fe3d9881bed32c6d82`）には、E072 の本番カード定義がない。したがってカード定義だけを移植しても、プレイから畑の登録・播種・収穫まで到達できず、機能実装としては不完全になる。基盤を含む変更は本1カードPRの安全な範囲を越えるため、機能実装を行わず必要な作業を [Issue #2383](https://github.com/cueikusuta/agricola-re-ai/issues/2383) に分離した。

この監査記録は、要求された「差分なしで終了しない」場合の記録PR用である。ゲームロジック、仕様JSON、テスト契約、保護対象は変更しない。

## 印刷本文との照合

`data/bga-card-specs/E072.json` および `data/bga-card-base-ledger.csv` のカード本文を基準とした。記録された条件・コストは木材1、職業2以上、印刷点1。効果は「このカードは畑である。各収穫の畑フェイズで、このカードから品物1以上を収穫したならば、食料1を得る。」であり、強制効果・収穫ごとに最大食料1である。

仕様JSONの出典注記は、BGA wiki の日本語カードページ（第三者資料）および英語一覧（効果文照合）を示している。これは公式Lookout一次資料とは扱わない。JSON自体も `bga_checked` の意味を「第三者BGA wikiとの比較」と明記している。今回この監査のために新たな公式出典確認やゲームルール変更判断はしていない。

仕様に含まれる `card_as_field` と `harvested_this_card_at_least` は意図を表現するが、それだけでは main の本番経路で当該カードの通常播種・収穫・条件付き効果を実行できない。既存 `src/card_field.rs` は共通仮想畑型を定義し、E072のコメントもあるが、`src/cards/` にE072の本番 `CardDefinition` はない。

## 重複・実行状態の確認

- open PR を `E072` で検索し、本文に `Part of #729` と E072 を含む切り分けPRが存在しないことを確認。
- PR #729 の最新に見えるAtelier実行記録は `work_failed` / `run_timeout`（終了）であり、runningではない。
- GitHub Actions の in-progress workflow run は0件。
- `atelier:external` はPR #729に維持する（解除しない）。

## 追跡

カード畑登録・通常播種・E072固有の収穫条件を含む最小実装とRustシナリオの完了条件を Issue #2383 に記録した。追加artifactはない。
