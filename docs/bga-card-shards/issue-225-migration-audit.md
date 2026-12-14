# A/C/D/E 001〜069：既存成果の保全と Rust 移行時の確認事項（#225）

**全276枚の調査記録を確認した。261枚にはテスト契約JSONがあり、残り15枚の契約はRustシナリオへ移行している。** 調査段階の保留は84枚。残る192枚にも期待値の再確認が必要なものがあり、今回、正式配布可と判定したカードはない。

- 基準：2026-12-11 UTC、main [#599 統合時 `035da71`](https://github.com/cueikusuta/agricola-re-ai/commit/035da714678311705156dd60cb40cd0eb45c8f6e)。[#225](https://github.com/cueikusuta/agricola-re-ai/issues/225) 冒頭と [#236 v2](https://github.com/cueikusuta/agricola-re-ai/issues/236) を優先。B（#235）と070以降は対象外。
- [保留84枚の引き継ぎ表](issue-225-holds.csv)：1枚1行。`topic` は主な仕組み、`case_id` は個票が参照する代表例（C005は旧契約のID）、`open_question` は未決点、`next_check` は検査案。確定仕様・合格判定ではない。
- 出典と保留理由は [調査記録](../../data/bga-card-specs) の `<ID>.json`（`bga.references`、`review.unresolved_fields`）、期待値は [契約](../../data/bga-card-tests) の `<ID>.json` または [シナリオ](../../tests/card_scenarios) を参照。旧効果JSONは比較用に残す。効果の実行はRustに一本化し、期待値は実装から生成しない。

## 保全の確認

| 比較点 | この帯での調査記録・契約の組数 | 判断 |
|---|---:|---|
| `card-specs/batch-1-a001-a020` [旧先端](https://github.com/cueikusuta/agricola-re-ai/tree/42b9c96a04ae20d349fa3d761f452809ee445bbc/data) | 20 | A001〜020 |
| `card-specs/batch-2-a021-a040` [旧先端](https://github.com/cueikusuta/agricola-re-ai/tree/250f7c42b7a2682c6c634416cc4195539ef1eb6a/data) | 21 | A021〜040のほかに1本目と共通のA005。重複を除き40枚 |
| [#229](https://github.com/cueikusuta/agricola-re-ai/pull/229) base `b3429bf` → head `147e1b1` | 99 → 139 | 旧2ブランチの40枚はすべてheadに存在。#229は#215の作業ブランチへ統合、#234の抽出版は未統合 |
| [#215](https://github.com/cueikusuta/agricola-re-ai/pull/215) head `a687724` → main統合 `a157ab9` | 139 → 139 | A 68枚（A060以外）・C 10枚・D 28枚・E 33枚。全IDが残る |
| 追加後、[#599](https://github.com/cueikusuta/agricola-re-ai/pull/599) 直前 `dfa59e7` | +137 → 276 | #281・#283・#284でC 59枚、#293・#296でD 41枚とA060、#294・#297でE 36枚。C031〜050も欠落ではない |
| #599統合後 `035da71` | 261組＋シナリオ15枚 | 仕様の削除なし。移行した契約は[直前のツリー](https://github.com/cueikusuta/agricola-re-ai/tree/dfa59e7b85209114db9a726a26f6e0cfb18de614/data/bga-card-tests)で参照できる |

PRタイトルの枚数ではなく、各リビジョンのGit treeで対象2ディレクトリの同一IDを突合し、追加分は各PRの `files` の `added` と照合した。**同じIDでも同じ内容とは限らない。** 基準mainと内容が完全一致するファイル（同一blob）は旧2ブランチで各々仕様0・契約1（A005）、#215統合時からは仕様102・契約119。旧ブランチを上書き・再提出せず、異なる案は履歴で比較する。

## 資料と配布条件を分ける

| 帯 | 個票 | `bga_checked` | `needs_resolution` | `partial` | 契約JSON | シナリオへ移行 | JSONケース数（効果のみ / 合法手 / 統合） |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 69 | 62 | 5 | 2 | 60 | 9 | 142（138 / 3 / 1） |
| C | 69 | 51 | 17 | 1 | 65 | 4 | 215（181 / 34 / 0） |
| D | 69 | 34 | 35 | 0 | 67 | 2 | 123（78 / 45 / 0） |
| E | 69 | 45 | 24 | 0 | 69 | 0 | 155（152 / 3 / 0） |
| 計 | 276 | 192 | 81 | 3 | 261 | 15 | 635（549 / 85 / 1） |

- 調査状態は個票の `review.status`。`partial` はA005・A055・C005。[基本台帳](../../data/bga-card-base-ledger.csv) の `review_status` は全件 `inventory_only` で、個票の有無や公式判定の代用にはならない。
- #599でC009・D064・E037・E061が `bga_checked` に、C025・C039・C046が `needs_resolution` に変わった。Dの保留35枚のうち25枚とE027の計26枚は、個票の注記では第三者資料で解釈が定まったものの、必要な処理や条件の表現が未解決。解釈未定と実装手段の未整備は分ける。
- 記録済みの参照（確認日2026-11-09〜12-04）は[日本語Wiki](https://agricola.cloudfree.jp/cardlist/)と[英語一覧](https://agricola.cloudfree.jp/cardlist_en/)が中心。48枚に非公式Compendium v4.1の参照もある。D025は[未実装一覧](https://agricola.cloudfree.jp/unimplemented/)のみ、台帳の個別URLが個票の参照にないのは[A005](https://agricola.cloudfree.jp/?p=3420)（一覧参照）。今回は記録同士の突合で、リンク先や印刷カードを新たに照合していない。
- 2/3/4人とも台帳と個票は一致。A/C/Dの207枚は[番号規則](../bga-card-eligibility.md)（台帳の根拠：Consul Dirigens Rules p.4）で `yes`、Eの69枚は別根拠待ちの `unknown`。[公式照合台帳](../card-catalog-ae-audit.csv) は276枚とも `review_status`・`eligible_at_2/3/4` が `unverified`。Eの未知を可とせず、全帯で公式配布は保留する。
- 小進歩272枚、複合4枚（A060・D025・D059・D060、#319）。D025だけが `listed=no`・`playable=no` で、番号上の適格や `D025-multi-role` の `play_allowed: true` から存在・プレイ可否を確定できない。BAN（強14・弱3・なし259）は参考情報で集計から除外しない。

## テスト資料の移行と期待値の差

### #599でJSONから移った15枚

| [Rustシナリオ](../../tests/card_scenarios.rs) | 対象ID | 旧ケースID数 → テスト関数数 |
|---|---|---:|
| [A](../../tests/card_scenarios/band_a.rs) | A008 A012 A025 A026 A032 A036 A038 A063 A067 | 18 → 9 |
| [C](../../tests/card_scenarios/band_c.rs) | C004 C005 C013 C066 | 11 → 9 |
| [D](../../tests/card_scenarios/band_d.rs) | D005 D009 | 4 → 4 |

個票の `review.test_case_ids` 全668件のうち、移行15枚の33件は旧IDのままで直前のJSONと一致する（例：`git show dfa59e7:data/bga-card-tests/C005.json`）。[検証器](../../scripts/validate_bga_card_specs.py) はJSONがない場合、シナリオ関数名のID接頭辞を調べるだけで、各期待値との対応や実行結果を検証しない。1関数が複数局面を含むため33件と22関数を一対一に数えない。[シナリオ補助コード](../../tests/card_scenarios/harness.rs) は実験プールを使い、A036・D009では定義も追加する。公式配布の証拠ではない。

- **C005**：旧 `normal` はレンガの部屋2・大進歩1でレンガ+3、旧 `zero` は+0。現シナリオは自身も数えて+4/+1。大進歩限定か、既存の小進歩や自身も含むかで結果が変わる（#349）。`c005_normal_and_pass_left` も移動先を検査していない。
- **A012**：4区画・厩なしの収容数は旧契約でカードなし4/あり8、現シナリオで8/10。厩が1軒ある場合は18を期待する。[旧監査](../implemented-card-test-coverage-audit.md) の修正記録と合わせ、移行前の数値をそのまま復元しない。
- **C004・D005**：関数名に `pass_left` とあるが、実際には自分の場に残ることを検査している。D009の手札移動は2人の例のみ。後述の左右の違いは検出できない。

### 残るJSON契約261枚

ケースIDは#599直前の654件から、移行33件と `E004-declined`・`E037-source-conflict` が外れ、16件が加わって635件。個票の参照と双方向一致し重複なし。**実動作合格数ではない。** `effect_only` だけが200枚、`legal_play` だけが32枚、両方が29枚。唯一の `integration` は `A069-player-counts` の人数確認。`privacy`・`saved_replay` は各0件。以下は判定が変わる具体例であり、公式の裁定ではない。

#### 旧ブランチと現行記録で異なる2枚

- **A003**（[台帳の参照先](https://agricola.cloudfree.jp/?p=3422)・[現行個票](../../data/bga-card-specs/A003.json)・[契約](../../data/bga-card-tests/A003.json)）：#225と台帳では本体に木1、所有者が職業3枚を選び、その中から無作為に1枚を無料で出す処理と本体の左移動が別に必要。旧契約には所有者の選択があるが、旧仕様は本体無料。期待手札からは選ばれなかった候補2枚も消え、抽選結果はseedの指定なしに固定されている。現行は木1に直っているが、手札からの抽出と `decision_owner: random` だけでは所有者の選択を表せない。手札5枚から指定した3枚の外が出ないこと、カードの所在、職業費用と本体費用、左移動を固定seed再演と別席の観測で検査する。手札2枚の例では旧契約は不発、現行は2枚抽出までしか示さず、3枚未満での合法性・その後の処理は要確認。
- **A021**（[台帳の参照先](https://agricola.cloudfree.jp/?p=3404)・[現行個票](../../data/bga-card-specs/A021.json)・[契約](../../data/bga-card-tests/A021.json)）：旧仕様の前提は空で、旧契約の期待値は農場のみ。現行個票と [Rust定義](../../src/cards/after_worker_space.rs) には職業1枚の前提があるが、契約はプレイ時の職業0/1枚を検査しない。`A021-not-triggered` は2室・2人で1室建てる入力に対し、家族の増加なし・食料+0を期待する。建設**前**なら同数、建設**後**なら3室で条件が変わる。個票は `after_event`、[条件判定](../../src/card_events/conditions.rs) はその時点の部屋数と家族数を比較。[既存テスト](../../tests/ch03_afterworker_space_cards.rs) の直接dispatchとは別に、実際の増築、厩だけの利用、家族上限で家族・新生児・食料の差分を確認する。

#### ケース名・メタデータだけで判定しない

| 観察 | 次の確認 |
|---|---|
| 19枚で同一 `scope/setup/action` が複数回現れる。例：[E024](../../data/bga-card-tests/E024.json) は同じ入力で `can_build_any_major` が真と偽 | E024が場にあるかどうかを初期状態で区別する。同一入力の別観点の検査まで自動的に誤りとしない |
| C031〜050の69件はすべて `effect_applies` を含み、うち49件はこれと注記のみ。[C032](../../data/bga-card-tests/C032.json) の合法・違法は同じ入力で両方真 | C032は本人・他人それぞれ場の枚数4/5で拒否と状態不変を比較。C035は手札枚数による得点差と破棄禁止を別に検査 |
| #293のD帯21枚のうちD064を除く20枚は各1件、`setup: {}` で期待は `can_play: true` のみ | 例：[D040](../../data/bga-card-tests/D040.json) は畑・職業の充足/不足、予約先・順序・回収量を別に検査。支払い可能と効果解決を分ける |
| `expected.review_status` が9件。[C062-timing-pending](../../data/bga-card-tests/C062.json) は `needs_resolution` だが個票は `bga_checked` | 調査ラベルではなく同一調理進歩の再使用と別の進歩を区別し、消費・食料・回数を検査 |
| [E065-round-4](../../data/bga-card-tests/E065.json) は小麦+2。一方、完了済みラウンドを2で割って切り捨てるならR4中は3回完了で+1 | R7では両解釈とも+3。偶数ラウンドで差を確認し、典拠で決めるまで保留 |
| 台帳の前提が `none/unknown` 以外で `play.prerequisites: []` が40枚（うち `bga_checked` 36枚） | 例：D007のR4で食料+0という効果検査は、そもそもプレイを拒否するかを検査しない。前提と発火条件を切り分ける |

`play.cost: null` 16枚のうち13枚には `cost_expr` がある。残るA005・A060・D025の費用と前提は `null`、うちA005・D025は印刷点も `null`。無料・前提なし・0点と読まない。`effects: null` は34枚、空配列はC032・E029。これらも無効果の証明にはならない。

## Rust側の引き継ぎ（ソースの静的確認のみ）

[既存の抽出器](../../scripts/analyze_card_unlocks.py) で `src/cards/` のコメント・テストを除いたID文字列は対象内92枚。参照位置を [既定Registryの収集関数](../../src/registry.rs) と突合した。台帳と個票の `implementation_status` は31枚で食い違うので、どちらの列も実装数には使わない。

| 分類 | 枚数 | 根拠・注意点 |
|---|---:|---|
| 既定Registryが直接呼ぶ関数内の定義候補 | 81 | A 34枚・C 17枚・D 16枚・E 14枚。うち保留はA005・C005・C058・E055・E059・E067。両方の実装欄が `not_started` のものも38枚 |
| 別の定義関数 | 9 | `new_mechanism_card_definitions` のA040・C016・C035・D036・E016・E033・E036と `verified_exchange_cards` のA036・D009。前者をA/Bに絞る2人用 `verified_basic_card_set` は既定Registryとは別 |
| 定義ではなくタグ | 2 | C051・E066は [CUMULATIVE_SPACE_CARDS](../../src/cards/mod.rs) の参照のみ |
| 文字列なし | 184 | うち108枚は `bga_checked`。未統合の作業や別経路まで不存在とは判定しない |

- 定義候補でも[A037](../../src/cards/presets.rs) は効果が空（[現状を固定するテスト](../../src/renovation_followup_tests.rs)）、C064は条件が偽で[処理も状態を変えない](../../src/card_events/round.rs)。逆に保留中の[C058](../../src/cards/band_c.rs) には在庫上限の判定がある。登録・実動作・資料確認は別々に再検査する。
- A003を含む [#873](https://github.com/cueikusuta/agricola-re-ai/pull/873) はGitHub上で統合済みだが、[統合コミットと基準mainの履歴は分岐](https://github.com/cueikusuta/agricola-re-ai/compare/17769e1d41c610331c451e67e6937e64dc6468d6...035da714678311705156dd60cb40cd0eb45c8f6e)。基準の `src/cards/` にA003の定義は見つからない。旧PRのID順選択を所有者選択と抽選の代用にしない。

### 左隣への移動は先に共通担当と照合

個票では場に残るもの219枚・左隣へ移すもの56枚・不明1枚（D025）。左移動のうち36枚は各デッキ001〜009、残り20枚はD022と#293の21枚からD059・D060を除いた19枚。[#715](https://github.com/cueikusuta/agricola-re-ai/issues/715) の再照合対象で、例えばD064は継続する任意効果と左移動が併記される。番号だけで移動を決めない。

- 左移動56枚中、定義候補は18枚。席番号を `p`、人数を `n` とすると、A006・D009の `LeftNeighborHand` は [dispatch](../../src/card_events/dispatch.rs) で `(p+1)%n`、C006・C007・D007・E006の `PostPlayPassLeft` は [zones](../../src/card_zones.rs) で `(p+n-1)%n`。2人では一致するが4人の席0なら席1と席3に分かれる。後者は[ドラフト](../../src/draft.rs)の左と同じ。#556・PR #560と調整する。
- 残るA001・A002・A005・A008・C002・C004・C005・D004・D005・E001・E007・E008の定義にはどちらの指定も見当たらない。[A005の契約](../../data/bga-card-tests/A005.json) はレンガ6→9、4人で席0→1だが費用は `skip_not_yet_checked`。一方、Rustの定義では食料1を払い場に残る。費用、移動の方向、移動後の所在の一意性、再プレイと手札秘匿を3/4人でも検査する。

## 後続の実装単位

1. 公式カードの該当箇所は未取得。A055（#91）、複合種別（#319）、C005（#349）などは人の判断と典拠を待つ。第三者の一致だけで公式照合を更新しない。実装前に対象IDと最新の作業を再突合する（例：#1062の特殊畑、#1067の随時処理、#1068の予約、#1069の費用）。
2. #236 Step 0〜4を共通担当と確認。#257・#265・#267の統合から合法詳細決定・実エンジン契約ランナーまで完成とはみなさない。共有ファイルを並行変更せず、[生成表](../../scripts/build_bga_card_specs.py) 管理の144枚は個票だけを直すと再生成と食い違う。うち移行済み7枚は生成器が契約JSONの出力を抑止する。
3. Step 5は[仕組み単位](../agents/operations-policy.md)の別Issue/PR。Rust効果と独立した期待差分・典拠を対にし、正規のRegistry・Pool・合法手・選択再開から正常/不発/拒否/境界、保存再演・秘匿を試す。実装・実動作合格・公式照合・人数適格が揃うまで正式配布しない。

## 再集計（リポジトリ直下、非Rust・読み取りのみ）

Python 3.10以上で、本PRのファイルと基準時の個票・台帳・ソースを突合する。後続の変更で差が出たら個票を本表に戻すのではなく差分を再監査する。

```sh
PYTHONPATH=scripts python3 - <<'PY'
import csv, json
from collections import Counter
from pathlib import Path
from analyze_card_unlocks import DEFAULT_CARDS_RS, extract_implemented_card_ids
from build_bga_card_specs import CARDS, rust_scenario_migrated_cards
from validate_bga_card_specs import load_rust_scenario_cards

ids = {f'{d}{n:03}' for d in 'ACDE' for n in range(1, 70)}

def rows(path):
    with open(path, encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f))

def ledger(path):
    selected = [r for r in rows(path) if r['card_id'] in ids]
    assert Counter(r['card_id'] for r in selected) == Counter(ids), path
    return {r['card_id']: r for r in selected}

base = ledger('data/bga-card-base-ledger.csv')
audit = ledger('docs/card-catalog-ae-audit.csv')
holds = rows('docs/bga-card-shards/issue-225-holds.csv')
migrated = ids & load_rust_scenario_cards()
assert migrated == (ids & rust_scenario_migrated_cards()) and len(migrated) == 15
status, scopes, seen, held = Counter(), Counter(), set(), {}
prereq, repeated, drift = [], [], []
for i in sorted(ids):
    s = json.loads(Path(f'data/bga-card-specs/{i}.json').read_text(encoding='utf-8'))
    assert s['card_id'] == i
    r = s['review']
    refs = r['test_case_ids']
    assert refs and len(refs) == len(set(refs)) and seen.isdisjoint(refs), i
    seen.update(refs)
    status[r['status']] += 1
    assert bool(r['unresolved_fields']) == (r['status'] != 'bga_checked'), i
    if r['unresolved_fields']:
        held[i] = (r['status'], refs)
    if base[i]['prerequisite'] not in ('none', 'unknown') and s['play']['prerequisites'] == []:
        prereq.append(i)
    if base[i]['implementation_status'] != r['implementation_status']:
        drift.append(i)
    assert audit[i]['review_status'] == 'unverified', i
    for n in '234':
        assert audit[i]['eligible_at_' + n] == 'unverified', i
        assert base[i]['eligible_' + n] == s['bga']['eligibility'][n] == ('unknown' if i[0] == 'E' else 'yes'), i

    path = Path(f'data/bga-card-tests/{i}.json')
    assert path.is_file() == (i not in migrated), i
    if i in migrated:
        continue
    t = json.loads(path.read_text(encoding='utf-8'))
    cases = t['cases']
    assert t['card_id'] == i and Counter(c['id'] for c in cases) == Counter(refs), i
    assert all(c['expected'] for c in cases), i
    scopes.update(c['scope'] for c in cases)
    inputs = {json.dumps([c['scope'], c['setup'], c['action']], sort_keys=True) for c in cases}
    if len(inputs) < len(cases):
        repeated.append(i)

assert Counter(row['card_id'] for row in holds) == Counter(held.keys())
for row in holds:
    label, refs = held[row['card_id']]
    assert None not in row and all(row.values()), row
    assert row['review_status'] == label and row['case_id'] in refs, row
assert status == {'bga_checked': 192, 'needs_resolution': 81, 'partial': 3}
assert scopes == {'effect_only': 549, 'legal_play': 85, 'integration': 1}
assert (len(seen), len(repeated), len(prereq), len(drift)) == (668, 19, 40, 31)
print(len(ids), 'cards;', scopes.total(), 'JSON cases;', len(holds), 'holds;', len(ids.intersection(CARDS)), 'builder')
print('scenario IDs:', *sorted(migrated))
print('ID literals:', len(ids.intersection(extract_implemented_card_ids(DEFAULT_CARDS_RS))))
print('same inputs:', *repeated)
print('prerequisites:', *prereq)
print('implementation_status:', *drift)
PY
```
