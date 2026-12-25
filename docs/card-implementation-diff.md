# カード実装と台帳の差分レポート

正本は GitHub Actions の [Card implementation report](https://github.com/cueikusuta/agricola-re-ai/actions/workflows/card-implementation-report.yml) が保存する Artifact `card-implementation-diff-<SHA>` です。対象コミットの実行画面から JSON と Markdown をまとめて取得できます。カード実装 PR に生成物をコミットする必要はありません。

対象の SHA をチェックアウトし、リポジトリ直下で次のコマンドを実行すると、`target/card-audit/` に両ファイルを再生成できます。

```sh
python3 scripts/card_impl_diff.py
python3 scripts/card_impl_diff.py --check-reports --check
```

`--check-reports` はファイルを書き換えずに再生成結果と照合します。台帳とコードの整合性だけを調べる場合は `python3 scripts/card_impl_diff.py --check` を実行します。この場合も両ファイルが出力されます。

公式原文・カード画像・カード全文は収録しない。台帳の `preliminary`（自動一次分類）と`unverified`（公式照合未了）は本レポートでは変更しない。差分は監査の入力であり、コードと台帳のどちらかを正しいと確定するものではない。

## 1. 数え方（構造検証と照合は別）

| 項目 | 値 |
|---|---:|
| 台帳の行数 | 840 |
| 一次台帳の行数 | 840 |
| `src/cards/*.rs` が定義するカードID | 697 |
| 同・定義の総数（人数別バリアントを含む） | 699 |
| 既定レジストリに登録されたID | 682 |
| 一次台帳が「実装済み」と主張するID | 52 |
| 差分が1件以上あるカード | 666 |
| うち**重い差分**（下記3節） | 12 |
| 情報提供の差分だけのカード | 653 |
| パーサ限界だけのカード（効果を判定していない） | 1 |
移行前の生成レポートは Git 履歴に残っています。
