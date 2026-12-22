# 台帳とコードのメタデータ照合（Issue #935）

## 対象と判定

Issue の調査対象は main の `0592fbb6107f7fedc9492bbaf1f5d2088d6bfe21`（2026-12-09 時点）。`data/bga-card-base-ledger.csv` と `src/cards/*.rs` の非テスト `CardDefinition` を照合し、同一 ID の重複は非テスト定義を優先する。Issue の判定では**コードを正**とし、台帳は変更しない。これは公式カードとの正誤判定ではない。

## Issue 時点の一覧

Issue の調査では、コード定義を確認できた 214 件の `kind` / `printed_points` の確定した不一致は次の 1 件。B050 のコード値は上記コミットの `src/cards/presets.rs` でも確認した。

| ID | カード | 項目 | 台帳 | コード | 仕様 JSON | 判定 |
|---|---|---|---:|---:|---:|---|
| B050 | 撹乳器（Butter Churn） | 印刷点数 | 1 | 0 | 1 | Issue 時点ではコードの 0 を正とする。台帳・仕様 JSON と不一致 |

- `kind` は調査対象 214 件で不一致なし。
- 参考: `src/registry.rs` の `canonical_external_ids()` は A〜D の 001〜169 と E の 001〜168（計 844 ID）を列挙する一方、台帳は A〜E の 001〜168（計 840 行）。台帳にないのは A169、B169、C169、D169。これは ID リストの差であり、4 件のカード実装が存在するという意味ではない。コードのコメントは既知のコードを含める意図を示しているため、誤りとは断定しない。
- `implementation_status` は #919 等の既存作業と重複するため一覧に含めない。コストはヘルパー等の表現揺れにより厳密な全件照合を行っていない。公式一次出典にも再照合していない。

## 後続変更と現在の状態

この PR のベース `8968c4e94fb2a4ebfca12a8a97d94078038ef5f3` では、B050 の `src/cards/presets.rs` の `points` は **1** であり、台帳の `printed_points` および `data/bga-card-specs/B050.json` の `play.printed_points` と一致する。変更は [PR #412](https://github.com/cueikusuta/agricola-re-ai/pull/412)（マージコミット `2d7112ccb2c520491b90071527d9d310c83323db`）に含まれる。したがって Issue 時点の B050 の不一致はこのベースでは解消済みであり、台帳やコードの追加修正は行わない。

上記の 214 件という件数と不一致一覧はあくまで Issue 時点の調査結果であり、現在の全カードに対する網羅性を保証しない。現在のより広い機械抽出とその制限は `docs/card-ledger-schema-and-impl-diff.md` および `scripts/card_impl_diff.py` を参照する。同スクリプトは仕様 JSON 等も比較し、コスト・効果・パーサ限界を別途報告するため、Issue の調査結果と単純比較できない。
