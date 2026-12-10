# #552 基本ルールの検証メモ

対象は `main` の `02012aeaf8490b2e5a3fb638f7208c0806ae5d58`。[#552](https://github.com/cueikusuta/agricola-re-ai/issues/552) が参照した [#399 のドラフト](https://github.com/cueikusuta/agricola-re-ai/blob/390be6fac03e9f104740fa7a776a1c3466d87a37/docs/base-rules-spec.md) は、公開ブランチ先端も `390be6f` のまま。期待値は Lookout 2016年改訂版と、このリポジトリの `docs/design.md`「ルールテストの方針」から取った。

## 集会所

席0が第1ラウンドを開始し、2番手の席1が集会所を取る。次の手番は第1ラウンドの席2。全員の配置後、第2ラウンドの初手は席1。ルールブック p.6・12 と付録 p.6、および設計書の次ラウンドへの反映に基づく。ドラフト §3.2.2 の即時の手番順切り替えは現行挙動と一致しない。[ルールブック p.6](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=6) · [付録 p.6](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=6)

マーカー取得は既存の `mandatory_meeting_place_food_and_start_player` と `beginner_meeting_place_gains_accumulated_food_and_claims_start_player` で確認した。付録ではマーカー取得が小改善より先。現行 `execute_work` の集会所分岐では小改善処理に続いて `start_player` を代入する。新規2件の対象はラウンド内外の手番で、小改善中のマーカー参照時点は別の論点として残る。

## 授業

4人戦で席0が第1ラウンド中に基本・追加の各授業で職業を1枚ずつ出し、第2ラウンドで既出2枚の席0と0枚の席1を比較した。追加の授業で出した1枚も本人の履歴に入る。支払いは以下のとおりで、指定額より食料が1少ない有料手は拒否された。ドラフト §3.2.5 の全員共通カウントにはならない。[ルールブック p.11](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=11) · [付録 pp.6・8](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=8)

| 行動者の既出職業 | 基本の授業 | 4人戦の追加の授業 |
| --- | ---: | ---: |
| 席0・2枚 | 食料1 | 食料2 |
| 席1・0枚 | 食料0 | 食料1 |

基本の授業で最初の職業が無料になる点は既存の `occupation_and_minor_replay_rollback_and_scoring`、3人戦の追加の授業の固定料金2は `a121_extra_lessons_fires_through_a_full_engine_action` でも確認した。進行中の [#565](https://github.com/cueikusuta/agricola-re-ai/pull/565) は B063 の支払い前交換と3人戦を扱う。

## 穀物利用

公式では種まきとパン焼きは任意順。どちらも手元の穀物を使う。空き畑1枚・暖炉1つ・手元の穀物1つでは、先に選ぶ方で次に残る選択肢が決まり、どちらの順でも両方を行うには足りない。テストでは単独の両枝、複合手の原子的な拒否、穀物2つでの併用を確認する。既存の `sow_rejects_missing_seed_and_duplicate_targets_atomically` と `clay_oven_bakes_one_grain_per_action` は各単独操作の境界を確認している。[ルールブック p.6](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=6) · [付録 p.7](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=7)

**順序によって併用の合法性が変わる観測用盤面。** `grain_utilization_game()` に、畑14とは別に厩を13に1つ置く。席0のテスト小改善 `minor_0_0` に `AfterSowGainPerStable { good: Good::Grain, amount: 1 }` を設定し、手札から公開済みへ移す。同一盤面を3つ複製して `SowDetailed` で畑14への播種のみ、暖炉で1つ焼くのみ、両方を `Game::apply` に渡す。

| 選択 | 現行の結果 |
| --- | --- |
| 種まきのみ | 成功。畑に穀物3、手元に補充分1 |
| パン焼きのみ | 成功。畑は空、手元の穀物0、食料+2 |
| 両方 | `insufficient Grain`。状態ハッシュは同じ |

播種直後に補充するという仮の条件なら、播種→補充→パン焼きは可能で、パン焼き→播種は種が足りない。現行の `Sow`・`SowDetailed` は播種→パン焼き→播種後ディスパッチの順で、逆順を指定する欄もない。仮の効果は観測用。実カードの発火条件と複合アクション内での解決時点は、採用するカードごとに確認が要る。[#467](https://github.com/cueikusuta/agricola-re-ai/pull/467) と [#538](https://github.com/cueikusuta/agricola-re-ai/pull/538) のカードテスト、進行中の [#428](https://github.com/cueikusuta/agricola-re-ai/pull/428)・[#497](https://github.com/cueikusuta/agricola-re-ai/pull/497)・[#559](https://github.com/cueikusuta/agricola-re-ai/pull/559) の差分も確認した。

## #552 の残りの指摘

- 非隣接の複数牧場は現行 `build_pastures` で拒否され、`docs/rule-decisions.md` には未判断として残る。既存の `fencing_accepts_two_separate_new_pastures_in_one_action` の2区画は辺を共有する。
- 準備時の予定品物→補充はルールブック p.6。現行 `start_round` は補充→開始時効果→井戸の配布で、井戸は所有者別の予約で管理する。既存の `the_well_distribution_lands_for_a_player_without_c111` は配布を、[#549](https://github.com/cueikusuta/agricola-re-ai/pull/549) の `c111_judges_the_food_before_the_well_distribution` は配布前のカード判定を確認する。
- 品物タイルの2/3/4/5は代用できる数量。家族増員は現行 `grow` が部屋数と総家族数を比較し、付録の増員も配置済みの人物を含める。[ルールブック p.12](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=12) · [付録 p.7](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=7)

## ローカル再実行

新規5件と既存57件が成功した。順序の観測用盤面も一時テストで実行し、上表の結果を確認した。

```powershell
cargo test --locked --test i552_base_rules
cargo test --locked --test m1 mandatory_meeting_place_food_and_start_player
cargo test --locked --test variant_action_matrix --test m5_card_actions --test a121_extralessons --test rule_regressions --test m8_detail_api_audit --test b_ch01_remaining_effects --test c111_well_food_timing --test round_additional
```
