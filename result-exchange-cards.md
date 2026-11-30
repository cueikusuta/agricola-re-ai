# 交換（Exchange）系カードの対象調査結果

- 対象ブランチ: `feat/exchange-cards`（`origin/main` 3b3149c 起点）
- 正本: 2016年改訂版 Lookout 公式ルール、`data/bga-card-specs/*.json`（実装判定は `src/cards/` の定義と `tests/` の実在で確認）
- 本ファイルは実装ではなく、対象の振り分けと未解決事項の記録。コード変更はない。

## 結論

- spec 上の交換系候補のうち、**このブランチで新規に実装したカードは 0 枚**。
- 残りは (A) main に実装済み、(B) 他の open PR が担当、(C) エンジンに停止窓口がない、(D) ルール未確定、(E) 範囲外のいずれか。
- 共通の阻害要因: 選択を挟める窓口が限られる。`src/card_events.rs` の `dispatch_play`（`pause_permitted: false`）、`dispatch_start_round`、`dispatch_harvest_field`、`dispatch_after_harvest_complete` は一時停止（プレイヤー選択）を置けない。任意の交換をここに入れるには、一時停止の仕組みを広く足す必要があり、別設計が要る。`after_worker_space` は一時停止可能。

## A. main に実装済み（spec の `implementation_status` は未更新）

A036, D009（PR #464 で merged）, B008, B009, A062, A118, B135, C055, C059, C063, D062, D084。
`src/cards/` で各 ID の定義を確認済み。spec 更新は別作業（spec JSON 作成は範囲外）。

## B. 他の open PR が担当（重複回避）

| ID | 担当 | 備考 |
| --- | --- | --- |
| B063 味見 | #477（open） | `CardEffect::AfterWorkerOptionalExchange` を新設。コスト支払前の順序は issue #525（open）で未確定 |
| A123 梁打ち | #539（open） | after_room_construction 系の一章 |

#477 は単一ペア・固定量の交換のみ。また `return_to: accumulation_space`（蓄積返却）を扱う（B017）。A056 / A108 の蓄積返却は #477 の merge 後に検討できる。

## C. エンジン窓口の不足で保留（実装できない理由）

spec の `trigger` / `frequency` を確認した結果。

| 窓口（spec の trigger） | カード | 理由 |
| --- | --- | --- |
| harvest_start | B070 | 収穫開始の窓口は一時停止不可。spec の `optional: false` は本文「may」と不一致（要修正） |
| work_phase_start | A076 | 任意の交換を一時停止せずに置けない |
| harvest_end | B082 | 収穫終了の窓口は一時停止不可 |
| after_harvest_vegetable_gain | A059 | 畑収穫の窓口は一時停止不可（3以上は任意、4以上は強制） |
| round_end | A058 | ラウンド終了の窓口がない |
| on_play（任意の選択） | D006, B123, B141, C057, C143 | オンプレイは一時停止不可。B123 は第三者 wiki のみ |
| any_time / anytime | B080, B104, C069, C139, C057, B032 | 随時の交換窓口（フリーアクション API）が未実装 |
| before_bake_bread / after_bake_bread / ベイク行動 | A030, C061, D066 | ベイクの任意交換窓口が無い。D066 は「ベイク前」の一時停止が要る |
| after_wood_gain | A048 | 木材獲得後の窓口が既存に無い（要設計） |
| after_farmyard_space_used | A040 | 窓口の要否と「レンガ」扱いが research H-43 で未確定 |
| after_renovation（他人の改築） | C153 | 他人手番の窓口が既存に無い（要確認） |
| harvest_feeding（C054 露店） | C054 | 窓口はあるが、コストが「厩1つの返却」で標準語彙外（cost=null） |
| after_worker_space（C148）| C148 | 必須の強制交換＋累積述語が未確定（research H-45） |

## D. ルール未確定（人間の決定待ち）

1. **A009 子供の動物市場**（on_play once）: 「プレイ時の費用」（`play.cost`）が未解決。交換は羊1→牛1。費用の原文を確認したい。
2. **D162 レンガ焼き**: spec の効果が空（`no effects`）。粘土2→石1 / 粘土3→石2 のレートと交換の発生タイミングが未確定。
3. **E053 ボアスピア**（after_animal_acquisition）: `animal_is` と `not_harvest_breeding` の述語が語彙にない。第三者 wiki のみ。
4. **E063 鉄窯 / E064 簡易窯**（before_bake_bread）: 「ベイク前」の定義が未確定。E063 は第三者 wiki のみ。
5. **E132 野菜愛好家**（harvest once + end_game_scoring）: 収穫時の交換（小麦1+野菜1→食料6）は1回。得点換算（小麦+野菜の組→2/4/6点）が累積か否かが未確定。
6. **E153 石の彫刻家**（harvest every_harvest）: 1収穫内で交換を何回できるか（1回か無制限か）が未確定。第三者 wiki のみ。
7. **B063 味見**: コスト支払前の順序。issue #525 で扱う（#477）。
8. **D159**: spec に効果がなく原文を取得できていない（#355 Q-9 継続）。
9. **E166 肉焼き名人**: 食料の場所間移動の語彙なし。第三者 wiki のみ。

## E. 範囲外（指示により扱わない）

- A034 剪定ばさみ: 柵の支払い部分は別エージェントの担当。
- 未来ラウンドのスペース配置系（A019, A044, A047, B020, D043, A045, A120 など）。
- D007 三つ又の矛、PR #331 / #439 / #544。
- spec JSON 作成、台帳のカード原文転記。

## F. 次の再開位置

1. #477 と #539 の merge を待つ。#477 の `AfterWorkerOptionalExchange` を基盤に、A056 / A108 の蓄積返却を検討する。
2. 収穫・ラウンド・オンプレイ・ベイク・随時の窓口は、一時停止の設計（別 issue 推奨）が決まってから着手する。
3. D 節の質問への回答が来たものから順に実装する。
