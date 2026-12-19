# A037 大枠のこぎり — PR #811 切り分け監査

## 結論

現行 `main`（調査時 `eaacb0ee53c491ffec44b9a46923e8e07d804d59`）の A037 は費用だけが登録された未実装スタブです。印刷本文に対応する効果は未実装のため、実装済みとせず、追跡 Issue [#2429](https://github.com/cueikusuta/agricola-re-ai/issues/2429) に必要な基盤と受け入れ条件を記録しました。本変更は監査記録のみです。

## 仕様と定義の照合

- `data/bga-card-specs/A037.json` および `data/bga-card-base-ledger.csv` の本文欄では、所有者は改築のたびに、任意に追加の木材1を支払って小麦1とボーナス1点を得ます。効果対象は所有者、頻度は改築ごと、交換は任意です。
- 同仕様のプレイ費用は木材1、前提条件なし、印刷点0、小進歩、プレイ後は場に残る設定です。費用の木材1は効果利用時の追加の木材1とは別です。
- `src/cards/presets.rs` の A037 定義は小進歩・木材1・印刷点0・場に残る点では一致しますが、`effects` が空で改築後交換を実行しません。`src/renovation_followup_tests.rs::a037_remains_unimplemented_and_does_not_alter_anything` はこの状態を確認しています。`src/registry.rs::has_unwired_gameplay_effect` は空効果の A037 をゲームの配布対象から除外します。仕様 JSON の `implementation_status` は `not_started` です。

## 実装を保留した理由

改築後に資源を払って資源と点数を同時に得る任意交換の専用効果・決定経路はありません。さらに `src/renovation_followup_tests.rs::d081_and_b016_together_choose_order_then_no_second_pause` は、複数の改築後効果の順序を選んだ後に別の任意選択で再度停止できず、B016 の選択が辞退される既存の制限を明示しています。A037 だけ単純に追加すると同時発火時の選択権を保証できません。通常改築とカード由来の改築、同時効果と再開、支払・獲得の原子性を一緒に扱う必要があるため、共通 continuation の整備とカード実装を #2429 に分離しました。部分実装や配布対象への追加は行いません。

## 出典・制約

照合に用いた本文は台帳の記録と仕様 JSON です。JSON が参照する BGA wiki は二次資料であり、公式の印刷カード原本を今回直接閲覧したわけではありません。本文に記された対象・条件・数値について JSON と台帳の間に矛盾は見当たりません。

PR #811 の変更一覧をファイル単位のページング API で確認し、compare API で main とのマージベースが存在することを確認しました。PR #811 の A037 実装は現行 main のスタブと異なる古い構造に依存するため、そのまま移植しません。

## 重複確認・検証

- 着手時、A037 を対象とする #811 の切り分け open PR は見つかりませんでした。#2423 は本文中に A037 を挙げますが対象は B128 のみです。
- 実行中 GitHub Actions に Hermes と識別できる実行はありませんでした。非公開 Hermes 実行盤は参照できず、`gh gist list` は権限エラーだったため、Hermes の非公開状態を直接確認したとは主張しません。
- PR #811 に REST API で `atelier:external` を付与し、解除していません。
- 監査文書以外は変更せず、保護対象・新規 artifact に変更はありません。Rust は指示に従いローカルで導入・実行せず、PR の GitHub Actions を確認します。
