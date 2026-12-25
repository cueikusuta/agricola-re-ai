# カード実装と台帳の差分レポート

正本は GitHub Actions の [Card implementation report](https://github.com/cueikusuta/agricola-re-ai/actions/workflows/card-implementation-report.yml) が保存する Artifact `card-implementation-diff-<SHA>` です。対象コミットの実行画面から JSON と Markdown をまとめて取得できます。カード実装 PR に生成物をコミットする必要はありません。

対象の SHA をチェックアウトし、リポジトリ直下で次のコマンドを実行すると、`target/card-audit/` に両ファイルを再生成できます。

```sh
python3 scripts/card_impl_diff.py
python3 scripts/card_impl_diff.py --check-reports --check
```

`--check-reports` はファイルを書き換えずに再生成結果と照合します。台帳とコードの整合性だけを調べる場合は `python3 scripts/card_impl_diff.py --check` を実行します。この場合も両ファイルが出力されます。

移行前の生成レポートは Git 履歴に残っています。
