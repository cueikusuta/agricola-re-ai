# クレート分割による CI ビルド短縮の試算（2026-12-28）

## 前提

- 計測（[ci-performance.md](ci-performance.md)「統合 shard のビルド内訳」）: 統合 shard の wall 137.9 秒のうち **lib 単体のコンパイルが 105.1 秒（76%）**。テスト範囲・profile では削れないことが実測済み（#4190, #4191, #4193）。
- CI の Rust ジョブは毎回コールドビルドで、`Swatinem/rust-cache` の `cache-workspace-crates` は `false`（245MB/PR を避けるため）。ビルド成果物の再利用は依存クレートだけ。
- ソース規模: `src/**/*.rs` 420,562 行。`src/cards/**` 162,849 行（38.7%、うち `per_card` 100,626 行）。残りの engine/model/card_events/web などが 257,713 行（61.3%）。
- 直近 24 時間の main コミット: `src/` を触る 624 件のうち、`src/cards/**` のみを触るもの 106 件（17.0%）、`src/cards/**` を触るもの 165 件（26.4%）。

## 境界候補

| 候補 | 分割案 | 向き | 問題 |
| --- | --- | --- | --- |
| A | `agricola-core`（engine/model/card_events/web など 258k 行） + `agricola-cards`（`src/cards/**` 163k 行） | cards → core の一方向を理想とする | core 側が cards を参照する箇所（registry の default registry 構築、policy、カード定義の型）が多く、そのままでは循環。trait 注入か登録境界の導入が必要 |
| B | `agricola-engine` + `agricola-web`（`src/web.rs` と `src/web/` は 24 時間で 87 タッチ） | web → engine の一方向で切りやすい | コード規模が小さく、ビルド削減は小さい。変更頻度も低い |
| C | `per_card` だけ別クレート（100k 行） | 同上 | cards の型・registry との結合が強く、A と同じ循環問題 |

## 見積り

コンパイル時間が行数にほぼ比例すると仮定した場合（実際は型・ジェネリクス・コード生成に依存するため概算）:

| シナリオ | コールドビルド合計 | CI への効果 |
| --- | ---: | --- |
| 現状（1 クレート） | 105 秒 | 基準 |
| A で分割（core 64 秒 + cards 41 秒 + 境界オーバーヘッド） | 105 秒 + 数秒 | **コールドビルドではほぼ減らない**（むしろ増える可能性） |
| A + core の成果物をキャッシュ（`cache-workspace-crates` 有効化） | cards-only 変更: core の 64 秒を再ビルドせず cards 41 秒 + テスト target 分 | 1 ジョブあたり ~60 秒削減の見込み。24h の cards-only コミット 106 件 × 3 ジョブ（unit + integration 2 shard）で **最大 ~19,000 job 秒/日** だが、キャッシュヒット率と 245MB/PR の転送コスト次第 |

## 変更コスト・リスク

- 163k 行の移動と `crate::` パスの大量修正、公開 API の再設計。
- core → cards の参照を切るための登録境界の導入（registry / policy / カード型）が本丸で、カード実装が並行して進む現状ではマージ競合と回帰リスクが大きい。
- `tests/` 27 ターゲットは lib の公開 API に依存しており、分割で多数の import 修正が発生。
- 効果はキャッシュ有効化に依存し、`cache-workspace-crates` は 245MB/PR を保存するため、削減時間と転送コストの比較が別途必要。

## 判定

**やる価値は低い（現時点では実施を推奨しない）。** コールドビルドが基本の CI では分割そのものの効果がほぼなく、効果を得るには高コストの全 crate キャッシュ有効化と 245MB/PR の転送が必要になる。変更コスト・リスク（並行カード実装との競合、循環依存の解消）に対して見返りが小さい。

代替として低リスクな順に: (1) `cache-workspace-crates` を限定的に試す（既存構成のまま、1 日で計測可能）、(2) 変更頻度の高いカード実装のテストを bundle に寄せるなど、すでに実施済みの target 圧縮の延長、(3) それでも足りない場合のみ A の境界設計を別 Issue で検討。
