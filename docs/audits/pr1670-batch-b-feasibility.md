# PR1670 Batch B 実現可能性監査（tier-3 / 他プレイヤー割り込み・取引10枚）

## 結論

現行 HEAD（`origin/main` = `3b184d606f50a36f743b0af541f15b4460159a69`）では、PR1670 Batch B の10枚は「helper-only」定義のままであり、ゲーム実行時に発火する経路はありません。PR1670（head `ebdc003ed0a819a94bccdd57bb6607a79790f23a`）自体は2026-12-15に作成され、その時点でCI（CI required / cargo test / clippy / rustfmt / M1-M2-M7 / spec-catalog gates）は PASS していましたが、本監査時点では base `main` に対して mergeStateStatus = DIRTY / mergeable = CONFLICTING と本線との競合が解消されておらず、また批評的に言えば Batch A（PR #1668、`t_bcf3ae94` バッチA）と平行する語彙を追加する設計であるため、**そのままではマージ・配布対象への追加はできません**。監査範囲の結論は以下の通りです。

- **helper-only の段階では採用**（設計判断）: `other_player_interrupt_t3_b_ops.rs` の関数群は spec と整合し、10件のユニットテストは helper 単体としては成立します。
- **ゲーム実行結線は未採用**: 実装は dispatch に接続されず、`conditions.rs` は `CardEffect::OtherPlayerInterruptBatchBCard { .. } => false`、`resolve.rs` は `EffectResult::Resolved`（Batch A と同じ no-op パターン）です。`registry.rs` の `EventKind::WorkerPlaced` 登録や `policy.rs` / `mod.rs` のカウントは定義レベルの整合のみで、実行時の効果は一切発火しません。
- **エンジン拡張は別 Issue に分離**: 以下の5枚は語彙・基盤不足で仕様 JSON も `needs_resolution` のため、実装は語彙の実装 Issue に分離します（下記「エンジン拡張の分離」）。

## PR1670 の現状と競合

- head: `ebdc003e`（2026-12-15 作成 / 2026-12-20 更新） / base: `main` / merge-base: `1157fe8265572b32d36c7f7ebf64c5105a71ad0f`
- mergeStateStatus: DIRTY / mergeable: CONFLICTING。`docs/card-implementation-diff.json` / `.md` は旧ベースの再生成分で約37,000行の差分を含み、main 側の変更と競合しやすい。
- CI（GitHub Actions, run 49636914214）は旧 head `ebdc003e` で全7ジョブ PASS。main への rebase 後に再実行が必要。

## 仕様と定義の照合（10枚）

| カード | 仕様 JSON の review status | 実装 | ギャップ |
|---|---|---|---|
| C152 人形使い | `bga_checked` / impl not_started | ops helper 実装 | 他プレイヤー優先の free-occupation 発火経路が実行時に無い |
| C153 原型製作者 | `bga_checked` / impl not_started | ops helper 実装 | 改築後の交換発火経路が無い |
| C167 家畜買い取り人 | `needs_resolution`（Fencing 3択購入の語彙不足） | ops helper 実装 | 不足: buy_animal-on-other-player-space の結合語彙 |
| D128 建設の獅子 | `needs_resolution`（opponent-build 反応・特定相手への支払い・exactly-1-room 制約） | ops helper 実装 | 不足: 他人の建築反応・支払い対象の特定・1枚上限語彙 |
| D149 臨時労働者 | `needs_resolution`（quarry 反応＋排他選択） | ops helper 実装 | 不足: クエリ市場の排他選択（食料1 OR 無料厩） |
| D161 キャベツ買い | `needs_resolution`（改築＋進歩種別の野菜価格変動） | ops helper 実装 | 不足: 進歩種別（なし/小/大）を検知するトリガー語彙 |
| E095 製粉業者 | `bga_checked` / impl not_started | ops helper 実装 | 実行時の grain-seeds 反応経路が無い |
| E148 怠け者 | `bga_checked` / impl not_started | ops helper 実装 | stable 配置・スペース使用反応の実行時経路が無い |
| E149 真夜中の柵作り | `bga_checked` / impl not_started | ops helper 実装 | Round 14 収穫開始時の反応経路が無い |
| E167 酪農家 | `needs_resolution`（各プレイヤー独立選択の解決順・decision_owner） | ops helper 実装 | 不足: 影響プレイヤー自身が選ぶ決定チャネル |

## エンジン拡張の分離（語彙の実装 Issue）

以下は Batch B の定義自体は書けても、現行エンジンでは発火しないため語彙・基盤の実装Issueへ分離します。本監査はカード実装本体に触れず、分離の記録のみ行います。

1. C167 家畜買い取り人: 他プレイヤーの Fencing 使用時に所有者が 3択（1/2/2食料 → 羊/野生ほたる鹿/牛）を購入する結合語彙。
2. D128 建設の獅子: 他プレイヤーの1+部屋建設時、所有者がその相手に食料1を払い、自分が通常コストで部屋1を即時建設する反応語彙。
3. D149 臨時労働者: 他プレイヤーの石切り場（Western/Eastern Quarry）使用時の排他選択（食料1 OR 無料厩）語彙。
4. D161 キャベツ買い: いずれかのプレイヤーの改築時、同時進歩種別（なし/小/大）に応じた野菜購入価格変動（3/2/1食料）トリガー語彙。
5. E167 酪農家: プレイ時に各プレイヤーが独立に 2羊/2食料を選ぶ決定チャネル（decision_owner = 影響プレイヤー）と解決順の定義。

追跡 Issue: [#2623](https://github.com/cueikusuta/agricola-re-ai/issues/2623)（「PR1670 Batch B エンジン拡張語彙分離（C167/D128/D149/D161/E167）」）。

## 採否と出典

- helper-only 設計自体は Batch A（#1668）と同じ「定義＋ops helper テスト」段階として一貫しており、この段階での採用は妥当。
- ただし両バッチが独立モジュール `other_player_interrupt_t3_b_ops.rs` と独立バリアント `OtherPlayerInterruptBatchBCard` を増やすのは Batch A の `other_player_interrupt_t3_ops.rs` / `OtherPlayerInterruptCard` との重複であり、Phase 1（Batch A）が helper-only である現状では新規語彙追加は増分に留めるのが妥当。
- 「著名OSS公式資料で同種の仕組みを確認」: boardgame.io（https://boardgame.io/documentation/phases.html, /events.html）は phases/hooks/events でターン外の相手の行動に対してイベントを発火させる仕組みを公式に提供しており、同種の「反応・割り込み」設計として参照可能。ただし本実装はそれを直接取り込まず、現行 `card_events` の after-phase パターンを踏襲する判断。
- 採否: helper-only の定義ステータスは維持し、配布対象・実行時発火は語彙実装 Issue まで保留。

## 重複確認・検証

- 着手時、本監査対象となる他の割り込みバッチPRは B（#1670）と A（#1668）のみ。本監査はカード実装本体を変更せず、監査記録のみです。
- ローカル検証は `python scripts/validate_card_catalog.py`（errors=[]）と `python scripts/validate_bga_card_specs.py`（errors=[]）を実行し、`cargo fmt --all -- --check` はローカルCargo無効のため no-op（ハンドラが `Local Cargo disabled` を返した）。Rust はローカルで実行せず、CI は supervior 側で push 後に確認する。
- PR1670 の head（ebdc003e）で CI は既に PASS 済みだが、main への rebase 変更が入った場合は再実行が不要ではない。マージは main へのマージを前提とせず、本監査では行いません。
