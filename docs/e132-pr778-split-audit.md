# E132 野菜愛好家 — PR #778 切り分け監査

## 結果

PR #778 の変更一覧と対象差分を確認しました。PR #778 は E132 を対象11枚に含めておらず、E132 固有の登録・効果解決実装を移植できる差分はありません。現行 `main` にも `CardDefinition` は登録されていません。本PRは空の実装PRにせず、監査結果を記録します。

## 印刷本文・現行定義の照合

正本である `data/bga-card-specs/E132.json` と台帳のカード本文に記載された効果は、次のとおりです。

- 収穫時、任意に小麦1と野菜1を食料6に交換（収穫ごとに1回）。
- 得点計算時、任意に小麦+野菜のペアを最大3組消費し、1/2/3組で非累積2/4/6ボーナス点。
- 職業、コストなし、印刷点0、プレイ後は場に残る。

仕様JSONの効果内容はこの本文と整合しています。ただし JSON の `unresolved_fields` は基盤不足を記録し、`needs_resolution` / `not_started` です。本文と矛盾する実装済み定義は見つからず、ステータスを完了扱いにはしません。

## 現行 main の実装状況・不足

`src/scoring_and_pair_ops.rs` に E132 の収穫交換・得点交換ヘルパーは存在し、入力資源の支払い、食料6の付与、得点最大3組の制限を処理します。`src/hard_cluster_6_ops.rs` はこれらを「verified helper logic」と明記し、カードを登録しない方針です。`src/cards/band_e.rs` に E132 はなく、通常の収穫イベントと得点計算からこのヘルパーを呼ぶ統合、プレイヤーの任意選択を受け取る計画／意思決定経路もありません。よってヘルパーだけではカード効果は発動せず、完全な移植とはみなしません。

一体化した実装には、既存の harvest choice 経路と得点時の資源消費選択を接続し、他の得点効果との資源二重使用を防ぐ共通計画・解決基盤が必要です。カード単体の定義差分に限定できないため、今回無理に実装せず、必要基盤を E132 を明記した [Issue #2404](https://github.com/cueikusuta/agricola-re-ai/issues/2404) に分離しました。

## 出典・曖昧さ

- 正本: `data/bga-card-specs/E132.json` および `data/bga-card-base-ledger.csv` の E132 行（台帳に記録された印刷本文要約）。
- 補助資料: BGA bug #98497、および仕様JSONが参照する Agricola Revised Edition Unofficial Compendium v4.1。これらは公式一次出典とは扱いません。
- 公式印刷カード原本をこの監査で直接閲覧できていないため、印刷本文と設定の照合はリポジトリ内の印刷本文フィールドに基づきます。数値・対象資源について矛盾は見当たりません。

## 重複・実行状況の確認

- 開いているPR本文に `Part of #778` と E132 の両方を含むカード切り分けPRは見つかりませんでした（検索語 `E132` のオープンPR一覧および `Part of #778` の候補を確認）。
- GitHub Actionsの実行中一覧に E132/Hermes と識別できる実行はありませんでした。非公開Hermes実行盤は参照できず、`gh gist list` は `Resource not accessible by integration` で失敗したため、Hermesの非公開状態を直接検証できたとは主張しません。確認可能な状態に限り、停止理由となる running 実行は発見していません。
- 着手ラベル `atelier:external` は PR #778 に REST API で付与済み。解除していません。

## 変更・検証

- 変更: この監査記録のみ。`.github/workflows/`、`Cargo.toml`、`tests/` は変更せず、新しい artifact も追加していません。
- `git diff --check`: PASS。
- Rust は指示どおりローカルで導入・実行しません。Rust CI / `CI required` は作成するPRのGitHub Actionsで確認します。
