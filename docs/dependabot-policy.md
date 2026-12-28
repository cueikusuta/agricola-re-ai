# Dependabot PR 運用方針

Dependabot が自動作成する依存更新 PR の扱いを定める。作業状態の正本は GitHub とし、現在の運用（Captain が最新 HEAD の CI を確認してマージする）と [AGENTS.md](../AGENTS.md)、[CI 実行条件](ci-performance.md)、[意思決定記録](decision-record.md) に従う。

## 基本原則

- Dependabot PR であっても、マージ前に **最新 HEAD の SHA と必須チェックの結果を Captain が確認**する。古い SHA の成功や、待機・キャンセル・スキップされたチェックを成功として扱わない。
- 現時点では **auto-merge を有効にしない**。patch/minor も Captain が CI 緑と差分を確認して手動マージする。
- ローカルで Cargo・rustc を実行しない（AGENTS.md §18）。検証は GitHub Actions の最新 HEAD で行う。
- Dependabot PR は bot 作成のため `Agent: <actor> | model: <model>` 行と actor ラベルを要求しない。既存の署名・レビュー記録を上書きしない。マージ時は Captain が対象 HEAD・必須チェック・マージ根拠を PR に記録する。
- `.github/workflows/**` などの CI・ワークフロー実行設定を変更する PR は承認制である。Dependabot の GitHub Actions 更新もこの対象なので、Captain の承認が取れるまでマージしない。

## patch / minor の扱い

現在は手動マージのみ。patch/minor は次の条件を満たすものを Captain が確認してマージする。

- セマンティックバージョンの patch または minor 更新のみ（major を含まない）。
- 対象が 1 ecosystem 内のグループにまとまっており、意図しないファイル変更がない。
- 最新 HEAD で `CI required` とその変更パスに適用される必須チェックがすべて success。
- コンフリクトがなく、`atelier:hold` が付いていない。
- GitHub Actions の更新を含む場合は、ワークフロー変更の承認が取れている。

将来 auto-merge を導入する場合も、上記条件をすべて満たす patch/minor グループに限定し、`CI required` と適用対象チェックの成功を必須にする。auto-merge の設定変更自体は別 PR とし、CI・ワークフロー変更と同じ承認制で扱う。

## major の扱い

- major 更新は **自動マージしない**。patch/minor と混ぜず、単独 PR で扱う。
- 互換性変更・移行作業・検証が必要な場合は、差分と影響範囲を確認し、必要なら対応する実装 Issue を別に起票する。対応が完了するまで `atelier:hold` を付ける。
- GitHub Actions の major 更新は breaking change を確認し、同じ workflow を使う全ジョブの影響を見積もってから承認を取る。
- 自動化で対応できない場合は、その理由を PR に記録して保留する。

## 必須チェック

- **すべての Dependabot PR**: `CI required`。
- **追加の適用対象**: `Pipeline gates (spec/catalog/blockers)`、`Ledger pre-merge gate`、変更パスに応じて `Script test suites`、`Card and player audits`、`BGA Card Spec Contract`、`Browser UI E2E + Full Game` など。実行されたチェックはすべて最新 HEAD で success である必要がある。
- workflow 定義の変更を含む PR は、通常の CI 判定どおり Rust 系ジョブを含む対象チェックを省略しない。
- 失敗したチェックはログを確認し、flaky と確認できる場合だけ再実行する。依存更新自体の失敗やテスト失敗は再実行で隠さず、修正または保留する。

## グループ化

- patch/minor は ecosystem ごとにグループ化する。major はグループに混ぜず個別 PR とする。
- GitHub Actions の更新と Cargo の依存更新は別グループにする。
- 1 グループに多数の更新を詰め込まない。検証や切り分けが困難になった場合は、より小さいグループに分ける。

## `atelier:hold` を付ける条件

次のいずれかに該当する場合は `atelier:hold` を付けて自動処理の対象から外す。`atelier:*` は旧運用の残存ラベル名だが、手動保留の保護ラベルとして現行運用でも維持する。

- major 更新、または移行・コード修正・段階的な検証が必要な更新。
- GitHub Actions など CI・ワークフロー実行設定の変更で、承認前のもの。
- 必須チェックが失敗し、原因調査や修正が未完了。
- 既知の破壊的変更、セキュリティ助言への対応、リリースとの調整待ち。
- コンフリクト、関連 PR の未解決、その他 Captain が手動確認を必要と判断したもの。

hold は自動クローズや自動マージの許可を意味しない。解除するときは、最新 HEAD の CI と上記の確認をやり直す。

## 週次の確認手順

週に 1 回、Captain が次の順で確認する。

1. `gh pr list --author app/dependabot --state open` で open の Dependabot PR を一覧にする。
2. `atelier:hold` 付き PR とコンフリクト PR を分け、保留理由・解除条件を確認する。
3. CI が緑で条件を満たす patch/minor PR を最新 HEAD で確認してマージする。
4. CI 失敗が flaky なら再実行し、実失敗なら原因を記録して修正または hold にする。
5. major 更新は影響確認と対応方針を記録する。必要なら実装 Issue を起票する。
6. 保留・未対応が残る場合は、次回確認までの待ち理由を PR に残す。
