# E087 改築名人 — PR #811 切り分け監査

日付: 2026-12-19
対象: PR #811 `arena/13b29d6d-agricola-re-ai`（HEAD `2877000a876b1e411d4006ba282cc7b34660437b`）からの
カード **E087 改築名人 (Master Renovator)** の切り分け。

## 判定

- PR #811 の差分に E087 の**実装は0件**。#811 本文が E087 を除外と明記しており（Hermes タスク
  `t_7b45f356` / OPEN PR #679 が E087 の仕様・契約テストを直接扱うため）、移植すべき実装差分はない。
  差分中の E087 記載は `data/bga-card-base-ledger.csv` の未変更コンテキスト行と、
  `docs/all-cards-classification-final.md` / `docs/outband-classification.md` の多カード分類テーブル行のみ。
- 現行 `main`（監査時 HEAD `f97252a0896702a065f628ba922d68853c0fd527`）の E087 定義
  （仕様JSON・台帳本文・契約テスト・共有基盤）は印刷本文と照合し、**発動条件・対象範囲・コストの食い違いは 0 件**。
- 一方で main には E087 の本番 `CardDefinition` が無く、労働フェイズ終了時の**任意**オファー
  （保留決定）の仕組みも無い。機構は Issue #2168 / #2171 が先行追跡中であり、基盤を含む配線は
  本1カードPRの安全な範囲を越えるため機能実装を行わず、必要な作業を
  [Issue #2420](https://github.com/cueikusuta/agricola-re-ai/issues/2420) に分離した。

この監査記録は、要求された「修正差分なしで終了しない」場合の記録PR用である。
ゲームロジック、仕様JSON、テスト契約、保護対象（`.github/workflows/` / `Cargo.toml` / `tests/`）は変更しない。

## 印刷本文との照合

典拠は `data/bga-card-specs/E087.json`（構造化仕様。`review.status: "bga_checked"`・
`unresolved_fields: []`・参照 p=2666 を2026-11-20 照合）、`data/bga-card-base-ledger.csv` の E087 行
（`card_text` = 印刷本文の転記、AGENTS §6 の台帳例外、`checked_on: 2026-11-09`）、
`data/bga-card-tests/E087.json`（契約ケース3件）。カード原文の全文は本書に転記せず、要点の要約のみ記す。

| 項目 | 印刷本文・仕様の要点 | `main` の状態 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 職業・0点 | 仕様 `play.action: occupation` / `printed_points: 0`、台帳 `kind=occupation` / `printed_points=0` | 一致 |
| プレイコスト・前提 | コストなし・前提なし | 仕様 `play.cost: []` / `prerequisites: []`、台帳 `cost=none` / `prerequisite=none` | 一致 |
| 発動タイミング | ラウンド7とラウンド9の労働フェイズの終わり | 仕様は `trigger: after_work_phase` + `round_is: 7`（order 0）と `round_is: 9`（order 1）の2エフェクト。共有基盤の `RoundWindow::new([7, 9])` と unit test `e026_e087_round_window_and_renovation_discount`（R7/R9 で発火、R6/R8/R10 で非発火）が固定 | 一致 |
| 対象範囲 | 所有者のみ（自分の改築） | 仕様 `decision_owner: owner`。基盤は所有者ごとのスナップショットで評価する設計 | 一致 |
| 人物 | 人物を置かずに改築 | 仕様の `free_person: true`。基盤 `FreeWorkPhaseEndAction::Renovate`（労働フェイズ終了時の人物なしオファー） | 一致 |
| 効果コスト | 好きな資材1つ分だけ安くなる | 仕様 `discount_one_building_resource: true`。`RenovateCost::DiscountOneBuildingResource`（`src/engine/construction.rs`）は通常支払い−1（建築資材から1引き、建築資材が0なら葦から1引き、両0なら据え置き）で合計1資材分安。解釈は後述 | 一致 |
| 任意性 | 「行うことができる」（任意） | 仕様 `optional: true` / `decision_owner: owner`。基盤 `WorkPhaseEndEffect::FreeAction { optional: true }` | 一致 |
| 頻度 | 各対象ラウンドで1回 | 仕様 `frequency: once_per_event`（R7・R9 に各1件） | 一致 |
| 持続・帰着 | 即時・プレイ後はプレイ済み領域 | 仕様 `duration: instant` / `snapshot: after_event` / `post_play.destination: played_area` | 一致 |
| 収録状況 | BGA listed・playable | 仕様 `bga.listed: yes` / `playable: yes`、台帳のBGA列と一致 | 一致 |

## `main` の E087 関連（ファイル単位）

- `data/bga-card-specs/E087.json` — 構造化仕様（`bga_checked`・`implementation_status: not_started`）。
- `data/bga-card-base-ledger.csv` — E087 行の `card_text`（`implementation_status: not_started`）。
- `data/bga-card-tests/E087.json` — 契約3件（`E087-round7` / `E087-round9` / `E087-both`。人物なし改築・
  1資材割引・両ラウンド利用を期待）。`bga-card-contract.yml` が `data/bga-card-tests/**` の変更で起動する。
- `src/work_phase_end_triggers.rs` — 労働フェイズ終了トリガー共有基盤（`RoundWindow` /
  `RenovationCostDiscount` / `FreeWorkPhaseEndAction::Renovate` / `WorkPhaseEndPredicate::Always` /
  `evaluate_player_rules`）と unit test `e026_e087_round_window_and_renovation_discount`。
  **このモジュールの `evaluate_player_rules` は本番経路から呼ばれていない**（自前のテストのみ）。
- `src/cards/mod.rs` — `RenovateCost::DiscountOneBuildingResource`（doc が E087 を例示）。
- `src/engine/construction.rs` — 割引支払いの実装（`material.checked_sub(1)`、`material == 0` なら `reed` −1）。
- `src/policy.rs` — `OnPlayRenovate` の価値重み（`DiscountOneBuildingResource => 8`）。
- `src/card_events/dispatch.rs` / `src/engine.rs` — `EventKind::WorkPhaseEnd` の発火
  （全員のクォータ充填直後・収穫開始前）。現行の dispatcher が処理する効果は B117/B160 系の**無条件獲得のみ**で、
  保留決定（オファー）は作れない（dispatcher コメントの「cannot represent a pause」どおり）。
- `docs/card-implementation-diff.json` — E087 の行なし（未実装カードは行が出ない）。

## PR #811 の E087 関連差分を持ち込まない理由

1. **実装差分が0件** — #811 の diff 内の E087 記載は上記のとおり台帳の未変更コンテキスト行と
   多カード分類テーブル（`docs/all-cards-classification-final.md` / `docs/outband-classification.md`）のみ。
   Rust・仕様JSON・契約テストの変更は1件もない。
2. **#811 本文が E087 を除外と明記** — 「Hermes の労働フェイズ終了時トリガー（10枚）タスク
   `t_7b45f356` / OPEN PR #679 が E087 の仕様・契約テストを直接扱うため除外」。
3. **別系統のオープン PR に E087 実装が既にある** — PR #679（`agricola/t_7b45f356-10`、
   `atelier:hold` + `atelier:rebuild`）と PR #1616（Issue #586 の10枚束、`atelier:hold`）は
   E087 を含む実装を保持するが、いずれも本文に `Part of #811` を持たない別系統の PR である。
   これらと独立に実装を持ち込むと定義・語彙・テストが二重化し競合するため取り込まない。
4. **範囲外の差分** — 分類テーブルの行は他カードを含む一括文書更新の一部であり、1カード切り分けの範囲外。

## 履歴上の注記（現 main の履歴に E087 の本番定義は存在しない）

- 2026-12-09 時点の別系統の履歴（`8f8ca71` = PR #868 のマージコミット）には
  `CardEffect::WorkPhaseEndOfferRenovate`（`src/cards/mod.rs`）と E087 の `CardDefinition`
  （`src/cards/band_e.rs` 525行目付近、`allowed_rounds: Some(vec![7, 9])`）が存在した。
  GitHub compare API で `8f8ca71` と現行 `main` HEAD は **diverged**（当該系統に現 main 非包含の319コミット）であり、
  その実装は現行 `main` の履歴に到達しない。
- 現行 `main` 到達可能な主要時点を確認した範囲では、E087 の `CardDefinition` は一度も存在しない
  （`src/cards.rs` 分割前 `b8f5e487`、`band_e.rs` の `f93d8b70` / `fbfea4b2` / `4045c268` /
  `035da714` / `7e346280` / `9e5d810c` / `dea8b8d2`、`mod.rs` の `4045c268` / `cea16136` /
  `107669bb` / `035da714` / `fcd1a5e7` でいずれも不在）。
- この経緯により `docs/unimplemented-vocabulary-inventory-2026-12-09.md` の
  「E023・E026（band_e.rs 500行目）・E087（525行目）が定義済み」は当該系統の記録であり、
  現行 `main` には適用されない（当該文書の基点 `8f8ca71` も現 main の祖先ではない）。
- 現行 `main` は Issue #586 系の共有基盤（PR #1411 `work_phase_end_triggers.rs`、
  PR #1528 の E143/E158 評価関数）のみを取り込み、E087 の配線は取り込んでいない。

## 既存テスト（`tests/` は保護対象のため変更しない）

- `src/work_phase_end_triggers.rs::tests::e026_e087_round_window_and_renovation_discount` —
  ラウンド窓（7/9 発火・8 非発火）と割引1・任意フラグを固定。
- `data/bga-card-tests/E087.json` の契約3件（`bga-card-contract.yml` が拾う）。
- E087 を名指しする本番経路のテストは main に無い（本番定義が無いため。Issue #2420 の完了条件）。

## 曖昧さとその取り扱い（典拠）

- **「好きな資材1つ分だけ安くなる」**: 台帳 `card_text` の表現。仕様 JSON は
  `discount_one_building_resource`（構造化）で、支払い実装は建築資材（レンガ/石）から1引き、
  建築資材が0の場合に葦から1引く。改築の通常費用は「部屋あたり建築資材1＋葦1（合計）」なので、
  どちらの経路でも支払い合計が1資材分減り、本文と矛盾しない。
  BGA wiki（p=2666、2026-11-20 照合）の英文の逐語再取得は本環境の通信制約により行っていないが、
  仕様 JSON の `references[].note` に照合記録が保持されている。
- **「労働フェイズの終わり」**: 収穫開始前・帰宅（人物の回収）前。現行 `main` の
  `EventKind::WorkPhaseEnd` 発火位置（`src/engine.rs` の `next_worker_or_round` 経路）と一致する。
  「人物を置かずに」は人物を1人も追加配置しないオファーであることを意味する。
- **ラウンド7と9の両方**: 契約 `E087-both` のとおり両方利用可能。ラウンド8では発火しない
  （unit test で固定）。仕様の2エフェクト（order 0 / 1）と整合。
- **一次資料の複製**: 本監査は公式PDF・カード画像・カード原文データをリポジトリに追加しない（AGENTS §6）。
  典拠は仕様 JSON の参照URL・注記、台帳の `card_text` 転記（同§6の例外）、契約テスト、
  2016年改訂版ルール（改築の費用、労働フェイズ終了のタイミング）に限る。

## 重複・実行状態の確認（着手時）

- 着手時に PR #811 へ REST API（`gh api`）で `atelier:external` を付与（`gh pr edit` は不使用）。
- 本文に `Part of #811` と E087 を含むオープンの切り分けPR: **0件**（`gh pr list` / `gh search prs` で確認）。
- E087 を名指しする関連オープン PR（#679 / #1616 / #919）のラベルは `atelier:hold` / `atelier:rebuild` で、
  `atelier:in-progress` なし。PR #679 の `atelier:in-progress` は 2026-12-18T23:24Z に解除され
  直後に `atelier:hold` が付与されている。**Hermes の実行は running ではない**（2026-12-19 確認）。
- `atelier:external` は PR #811 に付けたまま維持する（解除しない）。

## 追跡

労働フェイズ終了時の保留決定機構（#2168 / #2171）への E087 配線と、本番 `CardDefinition` 登録の
最小実装・完了条件を [Issue #2420](https://github.com/cueikusuta/agricola-re-ai/issues/2420) に記録した。
追加 artifact はない。
