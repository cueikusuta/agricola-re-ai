# #227 A/C/D/E 121–168: 既存成果の保全と移行監査

調査対象は `2037a19e2ae19a2df4d027ff158f7e11866fe31b` のツリー。2026-12-11 に取得した main `dfa59e7b85209114db9a726a26f6e0cfb18de614` との差分に、対象の仕様・契約・公式照合台帳の変更はない。これは時点付きの棚卸しであり、将来の main や未マージPRの内容を反映しない。

## 範囲と判断

- A121–A168、C121–C168、D121–D168、E121–E168、各48枚・計192枚。Bデッキは #235 の担当であり対象外。
- [#227](https://github.com/cueikusuta/agricola-re-ai/issues/227) の上書き指示と [#236 v2](https://github.com/cueikusuta/agricola-re-ai/issues/236) に従い、旧効果JSONを**調査・履歴資料**として保全する。Rust効果の実装や効果JSONの追加量産は行わない。#236の共通API・契約ランナーと公式照合のゲートの状態は、この棚卸しだけでは完了と判定できない。
- [PR #215](https://github.com/cueikusuta/agricola-re-ai/pull/215) は2026-11-11に main 統合済み。旧本文にあるそのブランチへの依存は現在の基点ではない。
- この記録ではJSONや台帳の**記載**を集計した。Wiki、物理カード、公式FAQとの新規照合や、Rustの実装・到達性・テスト実行の個別監査は行っていない。外部資料の引用文や画像は追加しない。

## 保全されている成果

各IDについて `data/bga-card-specs/<ID>.json` と `data/bga-card-tests/<ID>.json` がいずれも存在し、仕様内 `review.test_case_ids` と対応する契約内のケースID集合は一致する。旧Issueにあった「仕様なし」の数はこの基点では **0/192**、契約ファイルなしも **0/192**。空集合の一致でないことも下の確認で検査する。

| デッキ | 仕様の `review.status` | 仕様内 `implementation_status` | 契約ケースの `scope` | 人数適格の仕様内記載 (2/3/4) |
|---|---|---|---|---|
| A | bga_checked 48 | not_started 38、in_progress 2、implemented 6、tested 2 | effect_only 105、legal_play 3、integration 5 | yes/yes/yes 6、no/yes/yes 21、no/no/yes 21 |
| C | bga_checked 8、needs_resolution 40 | not_started 44、implemented 2、tested 2 | effect_only 114 | yes/yes/yes 6、no/yes/yes 21、no/no/yes 21 |
| D | needs_resolution 48 | not_started 48 | effect_only 128 | yes/yes/yes 6、no/yes/yes 21、no/no/yes 21 |
| E | needs_resolution 48 | not_started 48 | effect_only 71、legal_play 16 | unknown/unknown/unknown 48 |

計442ケース。`scope` や `implementation_status` はそれぞれJSONの自己申告値であって、実エンジンでの合格・コードの現在状態を意味しない。特に E の `unknown` を yes に補完してはならない。A/C/Dの人数記載も、公式配布の承認とは区別する。別途 `docs/card-catalog-ae-audit.csv` の対象192行は全て `review_status=unverified`、人数別も全て `unverified` である。

`bga_checked` のCは C132/C138/C141/C142/C144/C147/C151/C152 の8枚、それ以外のC121–C168は `needs_resolution`。Aは全48枚 `bga_checked` だが未解決事項がない証明ではない。各カードの参照URL・照合日・具体的な保留理由はそれぞれの仕様JSONに残っている。

## 実装に引き継ぐべき保留

1. **空の効果とプレースホルダー**: D153–D168、E137–E152は `effects: null`。Dの契約には `action.verify_effect` または `expected.effect_verified` を使うケースが25件あり、具体的な状態差分の証拠ではない。例: D159 は効果、基本セット所属、印刷点が未確定で、`docs/card-verification-blockers.json` にも記録がある。E137–E152は移動先も `unknown`。対象カードの本文・根拠を確認してから独立した期待結果を作る。
2. **曖昧な期待値**: E121 の仕様は獲得数の選択方法を未解決としている一方、契約はスペースごとに2または3を期待する。どちらが正しいかここでは決めない。公式印刷カードまたは公式回答の該当箇所（未取得・ページ不明）を確認し、選択制かスペース別固定かを決定してから、正常・非発動・境界・選択権者を検証する。誤った選択は合法行動と獲得資源に影響する。E121は [PR #630](https://github.com/cueikusuta/agricola-re-ai/pull/630) も対象に挙げており、採否・HEADを再確認する。
3. **`bga_checked` でも要再確認**: 未マージの [PR #903](https://github.com/cueikusuta/agricola-re-ai/pull/903) は A150/A156/A158/A159 の仕様JSONと第三者資料に食い違いがあると報告している。これは独立に検証した事実ではなく調査待ちの指摘。記載済みの発動条件・選択肢・資源授受を鵜呑みにせず、公式カード等の該当箇所を確認する。場所・選択肢・資源の誤りはゲーム状態と合法手に影響する。#903の作業を上書きせず担当者と調整する。
4. **並行作業**: 未マージの [PR #946](https://github.com/cueikusuta/agricola-re-ai/pull/946) は D125/D137/D152/E165 の仕様更新を提案している。ここでは採用・照合済みと判断せず、そのままのmainを記録する。対象ごとに最新のOpen PR・Issueと担当を確認し、独立レビュー後に統合を判断する。
5. **実装・公式配布ゲート**: 引継ぎ先では出典・人数・コスト・前提・タイミング・任意選択・移動・境界を確認し、Rustの実経路と独立した期待結果を突き合わせる。部分契約・第三者Wiki照合・実エンジン合格・公式照合・人数適格を別々に記録し、未確定の場合は hold。配布ゲートを迂回しない。

典拠: ルールの正本は2016年改訂版Lookout公式ルール（`docs/design.md` と `docs/roadmap-m7-onward.md`）。カードごとの第三者出典は各 `bga.references` を参照。今回、公式資料の該当ページは未確認であり、新たなルール確定・公式照合は行っていない。上記未確定点は推測で埋めず #227 の引継ぎとする。

## 基点での機械確認

リポジトリ直下で以下を実行する。後にデータが意図的に更新された場合、固定値のassertは失敗するため、基点と変更内容を再監査すること。これは構造・集計の回帰確認であり、仕様の正しさや実動作の証拠ではない。

```python
import collections
import csv
import json
from pathlib import Path

expected = {
    'A': ({'bga_checked': 48}, {'effect_only': 105, 'legal_play': 3, 'integration': 5}, 0),
    'C': ({'bga_checked': 8, 'needs_resolution': 40}, {'effect_only': 114}, 0),
    'D': ({'needs_resolution': 48}, {'effect_only': 128}, 25),
    'E': ({'needs_resolution': 48}, {'effect_only': 71, 'legal_play': 16}, 0),
}
with open('docs/card-catalog-ae-audit.csv', encoding='utf-8', newline='') as f:
    rows = list(csv.DictReader(f))
audit = {row['card_id']: row for row in rows}
assert len(rows) == len(audit)
for deck, (statuses, scopes, placeholders) in expected.items():
    actual_status, actual_scope = collections.Counter(), collections.Counter()
    actual_placeholders = 0
    for n in range(121, 169):
        card_id = f'{deck}{n:03d}'
        spec = json.loads(Path(f'data/bga-card-specs/{card_id}.json').read_text(encoding='utf-8'))
        contract = json.loads(Path(f'data/bga-card-tests/{card_id}.json').read_text(encoding='utf-8'))
        assert spec['card_id'] == contract['card_id'] == card_id
        ids = [case['id'] for case in contract['cases']]
        assert ids and len(ids) == len(set(ids))
        assert set(ids) == set(spec['review']['test_case_ids'])
        row = audit[card_id]
        assert row['review_status'] == 'unverified'
        assert all(row[f'eligible_at_{p}'] == 'unverified' for p in (2, 3, 4))
        if deck == 'E':
            assert all(spec['bga']['eligibility'][str(p)] == 'unknown' for p in (2, 3, 4))
        actual_status[spec['review']['status']] += 1
        for case in contract['cases']:
            actual_scope[case['scope']] += 1
            actual_placeholders += ('verify_effect' in case['action'] or 'effect_verified' in case['expected'])
    assert actual_status == statuses, (deck, actual_status)
    assert actual_scope == scopes, (deck, actual_scope)
    assert actual_placeholders == placeholders, (deck, actual_placeholders)
    print(deck, dict(actual_status), dict(actual_scope), 'placeholders', actual_placeholders)
```
