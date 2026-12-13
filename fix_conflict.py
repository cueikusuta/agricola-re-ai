with open('docs/rule-decisions.md', 'r', encoding='utf-8') as f:
    content = f.read()

old_text = '**残ブロッカー**：V02 述語 `improvement_matches(kind="major")` のエンジン未登録・未実装。\n\n## 2026-12-14 Lane-C Batch C2-7'

new_text = '''**残ブロッカー**：V02 述語 `improvement_matches(kind="major")` のエンジン未登録・未実装。


## 2026-12-13 Lane-C Batch C1-2: B帯 `needs_resolution` 5枚（B056 / B124 / B129 / B131 / B137）の一次出典検証・語彙ブロッカー整理

対象5枚はいずれもルール解釈自体は一次出典・BGA 開発者回答・2026-12-04 の BGA 優先方針で確定できたが、`docs/bga-card-effect-vocabulary.md` の現行確定語彙およびエンジン基盤が未整備であるため、フェイルクローズ原則に従い全5枚とも `review.status: "needs_resolution"` を維持し、確定済み仕様と残存語彙ブロッカーを分離記録した（`AGENTS.md` §6 に従いカード原文の転記は行わない）。

### B056 小川（Brook、小進歩）
- **確定した解釈**: 前提条件は「自分の人物1人が漁にいること」。標準メインボードで「漁」の上部にある4つのアクションスペース＝**ラウンド1のアクションスペースカード、森林、粘土採掘場、葦原**のいずれかを使うたび、強制で食料1を追加獲得する。BGA フォーラムでも印刷版と同じ文面が確認でき、出典間の食い違いはない。
- **残存ブロッカー（`needs_resolution` 維持）**: V03 語彙・基盤不足。ゲームごとにシャッフルされるラウンド1のアクションスペースカードを盤面位置（`round_slot_space(slot=1)`）で参照する語彙・エンジン対応が未整備。
- **出典**:
  - Lookout 公式ルールブック p.2（メインボード配置）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B056 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA フォーラム（`p=234758`）: https://hu.boardgamearena.com/forum/viewtopic.php?p=234758
  - BGA アグリコラカード情報 wiki（B056）: https://agricola.cloudfree.jp/?p=3201

### B124 整地人（Trimmer、職業）
- **確定した解釈**:
  - **発動対象**: 柵で新たな農場スペースを1マス以上囲って牧場を作った（または広げた）直後に石材2を得る。既存牧場の内部仕切り（分割）、畑の耕作、部屋や厩の建設では発動しない（BGA バグ報告 `#149263`・`#157946` で開発者確認済み）。
  - **出典間の差異と確定方針**: Unofficial Compendium v4.1（英語版）には回数上限の記載がない一方、BGA アグリコラカード情報 wiki（`?p=3133`）および台帳は**「各労働フェイズに1回まで（once per work phase）」**の上限を記載している。2026-12-04 のプロジェクト方針（出典同士が食い違う場合は BGA 優先）に基づき、**各労働フェイズ1回まで**を確定解釈とする（一次出典による確定ではなくプロジェクト方針による確定として区別して記録）。
- **残存ブロッカー（`needs_resolution` 維持）**: V01 語彙・基盤不足。`frequency: "once_per_work_phase"` は `docs/bga-card-effect-vocabulary.md` の V01 提案段階であり、現行確定語彙・エンジンで未実装。
- **出典**:
  - BGA アグリコラカード情報 wiki（B124）: https://agricola.cloudfree.jp/?p=3133
  - Agricola Revised Edition Unofficial Compendium v4.1（B124 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#149263`（開発者回答）: https://gl.boardgamearena.com/bug?id=149263
  - BGA バグ報告 `#157946`: https://en.boardgamearena.com/bug?id=157946

### B129 隣り合わせた人（Seatmate、職業）
- **確定した解釈**: ラウンドスペース13に置かれたアクションスペースカード（ステージ5の「耕作」または「急ぐ子供欲しい」のうち13番目に配られた方）について、自分の**すぐ左隣または右隣のプレイヤー**の人物（1人以上、両隣同時も可）が占有していても使用できる。4人戦で対面に座るプレイヤーの人物、および自分自身の人物による占有は免除されない。3人戦では他プレイヤー2名とも隣接プレイヤーとなる。
- **残存ブロッカー（`needs_resolution` 維持）**: V03 + V05 語彙・基盤不足。シャッフル結果に依存する `round_slot_space(slot=13)` 参照（V03）と、隣接プレイヤー限定で占有を無視する `ignore_occupation(occupied_by_scope="neighbors_only")`（V05）が現行確定語彙・エンジンで未整備。
- **出典**:
  - Lookout 公式ルールブック p.2, p.6（ステージ5・ラウンドスペース12–13）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B129 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（B129）: https://agricola.cloudfree.jp/?p=3128

### B131 装備品揃え（Equipper、職業）
- **確定した解釈**: 木材の累積スペース（森林・雑木林・林）を使うたび、その直後に任意で手札から小さい進歩を1枚プレイできる（通常の前提条件・コストは支払う）。Compendium v4.1 の裁定および BGA バグ報告 `#73640` での開発者回答がいずれも一致しており、**この効果は「小さい進歩（Minor Improvement）」アクションではない**。したがって、「小さい進歩」アクションを要求する効果（例: D131 職人技術奨励者の `allow_major_via_minor` や、進歩アクション辞退トリガー `after_improvement_declined`）とは連鎖しない（通常の小進歩配置トリガーは対象）。
- **残存ブロッカー（`needs_resolution` 維持）**: 語彙・基盤不足。現行の `docs/bga-card-effect-vocabulary.md` には `grant_action(action: "minor_improvement")` しかなく、アクション扱いを伴わない小進歩プレイ（`counts_as_minor_improvement_action: false` 相当）を区別する語彙・エンジン契約が未整備。
- **出典**:
  - Lookout 公式付録 p.4（The Card Text: 引用符付きアクション名との区別）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B131 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#73640`（開発者回答）: https://br.boardgamearena.com/bug?id=73640
  - BGA アグリコラカード情報 wiki（B131）: https://agricola.cloudfree.jp/?p=3126

### B137 卸売業者（Wholesaler、職業）
- **確定した解釈**: プレイ時にカード上へ野菜1・猪1・石材1・牛1を（積載順のない集合として）置く。ラウンドスペース8〜11に公開される4種のアクションスペースカード（野菜の種→野菜、猪市場→猪、西の石切場→石、牛市場→牛）を使うたび、公開後であればラウンド14等を含む任意のラウンドで、対応する品物をカード上から1回限り受け取る（家畜の収容・調理・返却は通常ルールに従う）。2026-12-04 記録を再確認し、後半ラウンド使用・2回目不発のテスト契約を補完した。
- **残存ブロッカー（`needs_resolution` 維持）**: V07 語彙・基盤不足。現行確定語彙の `stack_goods_on_card` / `take_top_good_from_card` は LIFO スタック前提であり、順序のないカード上保管と指定品物の個別取り出し（V07 `add_to_card_storage` / `take_from_card_storage`）が未整備。
- **出典**:
  - Agricola Revised Edition Unofficial Compendium v4.1（B137 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#72146`: https://br.boardgamearena.com/bug?id=72146
  - BGA アグリコラカード情報 wiki（B137）: https://agricola.cloudfree.jp/?p=3120

## 2026-12-14 Lane-C Batch C2-7'''

if old_text in content:
    content = content.replace(old_text, new_text)
    with open('docs/rule-decisions.md', 'w', encoding='utf-8') as f:
        f.write(content)
    print('Success!')
else:
    print('Old text not found')
    idx = content.find('## 2026-12-14 Lane-C Batch C2-7')
    before = content[:idx]
    last_blocker = before.rfind('残ブロッカー')
    print(repr(before[last_blocker:idx]))
