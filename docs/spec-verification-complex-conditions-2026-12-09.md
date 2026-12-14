# 条件が複雑な未確定カード10枚の仕様確定記録（2026-12-09）

## 1. 目的と範囲

『アグリコラ リバイズド』2016年改訂版を正本とし、仕様JSON（カード1枚ごとに効果・条件・発動時点を機械可読に記録したデータ）のうち、`review.status`（照合状態を示す欄）が `bga_checked` でないカードから、条件が複雑な10枚を選んで印刷カード本文とBGA（Board Game Arena、ボードゲームをオンラインで遊べるサービス）で仕様を確定した。

- 変更するのは仕様JSON、テスト契約JSON（効果の期待値を記録したデータ）、および本文書だけである。Rust 言語で書かれた `src/` 配下のプログラム本体は変更しない（実装はしない）。
- `bga_checked` は「BGA 向け資料との照合が終わった」という状態であり、公式の印刷カードで最終確認したことを意味する `verified`（`docs/card-catalog-ae-audit.csv` の公式照合欄）とは別である。今回の10枚を4人戦の配布プールに追加してはならない。
- マージはしない。1依頼＝1PR（プルリクエスト、変更提案）とし、`target/` は成果物に含めない。旧PRの差分は適用せず、現在の `main` に合わせて新規に記録した。

### 今回確定した10枚

| カードID | カード名（日本語 / 英語） | 旧 `review.status` | 複雑な条件の要点 |
|---|---|---|---|
| B015 | 工作台 / Carpenter's Bench | `partial` | 木材の累積スペース使用直後に、そこで得た木材「だけ」で牧場をちょうど1つ建設。柵1本分が無料 |
| B026 | 耕地の垣根 / Agrarian Fences | `partial` | 「穀物活用」の2つのアクションのうち「一方」を「柵の建設」に差し替える任意選択 |
| B027 | 工具箱 / Toolbox | `needs_resolution` | 労働フェイズ中の手番で部屋・厩・柵を1つ以上建てた「その手番の後」に、指定3種の大きい進歩から1つを建設 |
| D039 | トリュフスライサー / Truffle Slicer | `needs_resolution` | ラウンド8以降に出す前提＋木材累積スペース使用＋猪を1頭以上所持＋食料1支払いでボーナス1点 |
| D049 | 本棚 / Bookshelf | `needs_resolution` | 職業3枚の前提＋職業を出す「直前」（職業コスト支払い前）に食料3を獲得 |
| D056 | 屠畜場 / Fatstock Stretcher | `needs_resolution` | 調理進歩で羊または猪を食料に換える「たび」に追加で食料1 |
| D125 | 森林交易人 / Forest Trader | `needs_resolution` | 木材またはレンガの累積スペース使用時に、品物ごとに異なる食料費用で建設資材をちょうど1つ購入 |
| D137 | 交易教師 / Trade Teacher | `needs_resolution` | 「授業」使用後に「異なる種類」の品物を2つまで、品物ごとに異なる食料費用で購入 |
| D152 | パトロン / Patron | `needs_resolution` | このカードより「後」に職業を出す「直前」（職業コスト支払い前）に食料2を獲得 |
| E165 | 熟練猟師 / Master Huntsman | `needs_resolution` | カードを出したときと「大きい進歩を建設するたび」に猪1（建設経路を問わない） |

## 2. 選定方法と重複の回避

母集団は現在の `main` にある仕様JSON 816枚のうち、`review.status` が `needs_resolution`（297枚）または `partial`（15枚）の312枚である。この中から、条件の数・発動時点の数・選択肢の数・未解決論点の数が多いカードを優先し、次の重複条件に当たるカードを除外して10枚を選んだ。

1. 開いているPRが当該カードの仕様JSONまたはテスト契約JSONを変更しているもの（変更ファイル名で判定）。
2. 開いているPRの題名に当該カードIDが含まれるもの。
3. 開いているIssue（課題）のうち、他担当へ依頼済みと判断できるもの（本文に `assignee:` がある、または `inbox:acked` ラベルがある）にカードIDが含まれるもの。
4. `docs/card-verification-blockers.json`（公式照合保留台帳）に載っている6枚。
5. [PR #843](https://github.com/cueikusuta/agricola-re-ai/pull/843) が記録する補充原案・除外一覧（Hermes のキューと重なる疑いのある D帯・E帯のカード、採用済みの束など）。
6. 開いている実装PR・調査PRが明示的に対象としているカード。具体的には、[PR #915](https://github.com/cueikusuta/agricola-re-ai/pull/915) の10枚（C146/C155/C167/D014/D024/D051/D127/D134/D149/D161）、[PR #913](https://github.com/cueikusuta/agricola-re-ai/pull/913) のA005/A055、[PR #930](https://github.com/cueikusuta/agricola-re-ai/pull/930) のC143、[PR #630](https://github.com/cueikusuta/agricola-re-ai/pull/630) のE121/D141、[PR #867](https://github.com/cueikusuta/agricola-re-ai/pull/867) のE134/E123、[PR #599](https://github.com/cueikusuta/agricola-re-ai/pull/599) のD148/E086、[PR #631](https://github.com/cueikusuta/agricola-re-ai/pull/631) のB032/C139、[PR #402](https://github.com/cueikusuta/agricola-re-ai/pull/402) が文献照合した D070〜D120 を避けた。

調査時点の開いているPR 146件・Issue 162件を `gh`（GitHub を操作するコマンドラインツール）で取得し、題名・本文・変更ファイルを照合した。[PR #928](https://github.com/cueikusuta/agricola-re-ai/pull/928) と [PR #934](https://github.com/cueikusuta/agricola-re-ai/pull/934) は同じ種類の依頼に対する調査・保留記録であるが、仕様JSONは変更しておらず、今回の10枚とも重ならない。両PRが変更する文書（`docs/audits/e-spec-selection-2026-12-09.md`、`docs/spec-review-blocker-2026-12-09.md`）も本PRでは変更しない。

**Hermes のカンバン（作業管理盤）について**：この会話で利用できる連携先がなく、カンバンを直接参照できなかった。代わりに GitHub の開いているPR・Issue、`docs/archive/HERMES_PROGRESS.md`、および PR #843 が2026-12-08時点の `status.json` から復元したキュー情報を照合した。ただし PR #843 自身が「まだPRになっていない対象は識別できない」と記録しているとおり、最新の非公開の担当一覧まで確認できたとは主張しない。今回選んだ10枚について、現時点で確認できる範囲では他担当の進行中作業との重複は見つかっていない。

## 3. 照合に使った出典と優先順位

### 印刷カード本文

2016年改訂版の印刷カード本文を転記した二次資料として、BGA向け日本語Wikiのカードページ「効果」欄（日本語本文）と、同サイトの [BGA Agricola Card List](https://agricola.cloudfree.jp/cardlist_en/) の `Text` 列（英語本文）を用い、10枚すべてについて両者を突き合わせた。さらに次を裏取りに使った。

- B015: [BoardGameGeek のカード本文転記](https://boardgamegeek.com/thread/2272359/b015-carpenters-bench)（印刷本文と同じ文言で、牧場建設の効果だけが記載されている）。
- D039: [Agricola Revised Edition Unofficial Compendium v4.1](https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1) の転記（`Truffle Slicer (cost 1 wood, play round 8 or later)`）。
- カード左上に印刷される前提条件は英語一覧の `Text` 列（効果本文のみ）には現れないため、日本語Wikiの「条件」欄、`data/bga-card-base-ledger.csv` の `prerequisite` 列、および上記 Compendium で補った。

### BGA 側の確認

同じ日本語Wikiの「基本情報」欄（条件・コスト・勝利点・禁止カード）、「寸評」欄（BGA での運用実感）、および英語一覧の「実装」列・「BGA未実装」列を確認した。今回の10枚はすべて「BGA未実装 = OFF」（BGA に実装済み）である。個別のBGA不具合報告は今回の10枚については確認できなかったため、出典として挙げていない。

### 出典が食い違う場合の扱い

依頼方針に従い、出典が食い違う場合はBGA側の読みを優先した。

- **D137**：日本語Wikiは「異なる種類の**建設資材**を2つまで」と書くが、直後に小麦・羊・猪・牛・野菜を含む6種を列挙している。BGA英語一覧は `up to 2 different goods` とする。BGA側を優先し、対象を「品物（goods）」6種と確定した。
- **D039**：英語一覧の効果本文にはラウンド条件が現れないが、日本語Wikiの「条件」欄、台帳、Compendium はいずれも「ラウンド8以降に出す」と記録する。これは効果本文ではなくカード左上の前提条件であり、印刷カード本文を最終の正とする方針から `play.prerequisites` に `round_number(min=8)` を採用した。
- **B015**：旧仕様JSONにあった「木の部屋のコストを木材2安くする」効果は、日本語・英語の印刷本文とBGGの転記のどこにも現れない（同様の文言は別カード B013 家具職人小屋のものである）。印刷本文を正として削除し、テスト契約の誤った期待値も差し替えた。Rust 側の実装修正は本PRの範囲外である。

### 限界

物理的な印刷カードそのもの、およびBGAの対局画面を直接目視したわけではない。公式PDF・カード画像・カード原文データはリポジトリに追加していない（`AGENTS.md` 第6項）。公式照合（`verified` への昇格）は別台帳の作業として残る。

## 4. カードごとの確定内容と根拠

| カード | 印刷本文から確定した内容 | BGA 側の確認点 | 解消した未確定論点 |
|---|---|---|---|
| B015 | 木材累積スペース使用の直後、そこで得た木材のみで牧場をちょうど1つ。柵1本分は無料。費用 木材1、印刷点0 | 「禁止カード＝強」、寸評に「牧場を分割するような柵は引けない」とあり、新規の囲い1つに限る読みを裏付け | 印刷本文にない木の部屋割引を削除。`effects` を1要素に統合し、`post_play` を `played_area` のまま固定 |
| B026 | 「穀物活用」を使うたび、本来の2アクションのうち一方を「柵の建設」に差し替え可能。費用なし | 寸評に「使わない方を柵にできる」「コストがない」とあり、差し替えは任意・通常費用の柵建設と確定 | `partial` を解消。差し替えを `grant_action` の `substitute_for` で表現 |
| B027 | 労働フェイズ中、部屋・厩・柵を1つ以上建てた手番の後で、「家具製作所」「製陶所」「カゴ製作所」のうち1つを建設可能。費用 木材1 | 英語一覧も `In the work phase, after each turn ...` で時点が一致 | 発動トリガーと「手番終了後の建設」を `after_own_turn` と `build_major_improvement(options)` で確定 |
| D039 | ラウンド8以降に出す。木材累積スペース使用時に猪が1頭以上あれば、食料1でボーナス1点を購入可能。費用 木材1 | 日本語Wikiの「条件」欄にラウンド8以降、寸評に「1猪を家に飼って木材累積に通う」とある | `effects: null` を解消。前提条件を構造化し、`post_play` を `played_area` に修正 |
| D049 | 職業3枚が前提。職業を出すたび、その直前（職業コスト支払い前）に食料3。費用 木材1、印刷点1 | 寸評の「MAX12飯」は14ラウンド戦の例示であり、印刷本文に回数上限はない | `effects: null` を解消。回数上限なし・このカード自身（小進歩）は対象外と確定。`post_play` を `played_area` に修正 |
| D056 | 調理進歩で羊または猪を食料に換えるたび、追加で食料1。費用 木材1 | 寸評「かまどで羊が3飯」「調理場で猪が4飯」は通常変換より+1で、BGA の挙動と整合 | `effects: null` を解消。対象は「調理進歩による変換」で、単なる廃棄や他家畜の変換は対象外と確定。`post_play` を `played_area` に修正 |
| D125 | 木材またはレンガの累積スペース使用時に建設資材をちょうど1つ購入。木材・レンガ・葦は食料1、石材は食料2 | 寸評「レンガスペースでも発動」「もらった石を即木3に」がBGA実装と整合 | 購入を1回の任意選択として構造化。`decision_owner` を `owner` に確定。日本語の「レンガ」は仕様JSONの品物名 `clay` に対応 |
| D137 | 「授業」使用後に異なる品物を2つまで購入。小麦・石材・羊・猪は食料1、牛・野菜は食料2 | 日本語Wikiの「強化＝授業」、英語一覧の `goods`、禁止カード「強」 | 6種の品物・食料費用表・「2つは異なる種類」・1回の原子的な任意購入であることを確定 |
| D152 | このカードより後に職業を出すたび、その直前（職業コスト支払い前）に食料2 | 英語一覧も `Immediately before each time you play an occupation after this one` で一致。寸評の「MAX12飯」は例示 | 発動トリガー・`snapshot=before_event`・対象範囲（後から出す職業すべて、小進歩は対象外）を確定 |
| E165 | カードを出したときと、大きい進歩を建設するたびに猪1 | 寸評「かまど建設→調理場変換で3猪」は、かまど→調理場の交換も大きい進歩の建設として扱うBGAの挙動を示す | 条件を「手札から出した進歩」ではなく「建設された進歩の種別が大きい進歩」と確定し、`improvement_is_major` を採用 |

### `post_play` の修正について

D039・D049・D056 の旧仕様JSONは `post_play.destination` を `left_neighbor_hand`（左隣の手札へ渡す）としていたが、3枚とも印刷本文に左隣へ渡す文言がない。[Issue #715](https://github.com/cueikusuta/agricola-re-ai/issues/715) が公式付録と Compendium v4.1 に基づいて記録しているとおり、左隣へ渡す「移動カード」は各デッキの番号 `001`〜`009` の小進歩だけであり、それ以外は所有者の前に残る。今回は選定した3枚についてのみ `played_area` に確定した。Issue #715 が一覧化する残りのカードは本PRの対象外である。

## 5. 実装に必要な語彙

仕様JSONで使う語彙（`trigger`＝発動時点、`predicate`＝条件、`operation` と `kind`＝処理の種類、などを表す識別子）のうち、今回の確定に必要なものを下表にまとめる。`既存` は `docs/bga-card-effect-vocabulary.md` または他の仕様JSONで既に使われている語、`新規提案` は今回の10枚を表現するために提案する語である。**いずれも Rust 側に実装されたことを意味しない**。

| 種類 | 語彙 | 意味 | 対象カード | 状態 |
|---|---|---|---|---|
| trigger | `after_worker_space` | アクションスペース使用後の発動 | B015 / B026 / D039 / D125 / D137 | 既存 |
| trigger | `after_own_turn` | 自分の手番終了後（労働フェイズ中） | B027 | 新規提案 |
| trigger | `before_play_occupation` | 職業を出す直前。職業コスト支払いより前 | D049 / D152 | 新規提案 |
| trigger | `after_cooking_conversion` | 調理進歩で家畜・作物を食料に換えた後 | D056 | 既存（語彙表には未記載） |
| trigger | `after_improvement` | 進歩を建設した後 | E165 | 既存 |
| predicate | `worker_space_used(space / spaces)` | 指定スペースを使った | B015 / B026 / D039 / D125 / D137 | 既存 |
| predicate | `round_number(min)` | 現在ラウンドが下限以上（プレイ前提条件） | D039 | 既存 |
| predicate | `occupation_count(n)` | 前に出している職業数（プレイ前提条件） | D049 | 既存 |
| predicate | `animal_count_at_least(animal, n)` | 指定家畜を n 頭以上所持 | D039 | 既存 |
| predicate | `phase_is(phase)` | 現在のフェイズ | B027 | 新規提案 |
| predicate | `built_this_turn(kinds, minimum)` | その手番に指定種別を minimum 以上建設した | B027 | 新規提案 |
| predicate | `converted_animal_in(animals)` | その変換イベントで指定家畜が食料になった | D056 | 新規提案 |
| predicate | `occupation_played_after_this` | このカードより後に職業を出した | D152 | 新規提案（旧仕様JSONで使用中） |
| predicate | `improvement_is_major(built_by_owner)` | 建設された進歩が大きい進歩である | E165 | 新規提案 |
| operation / kind | `other` / `build_pasture_from_gained_wood` | 取得した木材だけを財源に牧場1つ、柵1本分無料 | B015 | 新規提案 |
| operation / kind | `grant_action(action, substitute_for, must_pay_cost)` | 既存アクションの一方を差し替えて別アクションを付与 | B026 | `grant_action` は既存、`substitute_for` は新規提案 |
| operation / kind | `other` / `build_major_improvement(options, amount, pay_normal_cost)` | 指定された大きい進歩を1つ通常費用で建設 | B027 | 新規提案 |
| operation / kind | `other` / `buy_good_choice(goods, food_cost, max_distinct_goods, source)` | 品物ごとの食料費用表に従い、異なる品物を上限数まで購入 | D125 / D137 | 新規提案 |
| operation | `spend_resource` + `gain_points` | 食料1を支払ってボーナス1点 | D039 | 既存 |
| operation | `gain_resource` | 食料・猪などの獲得 | D049 / D056 / D152 / E165 | 既存 |
| 共通 | `snapshot=before_event` | 効果適用前（＝職業コスト支払い前）の状態を参照 | D049 / D152 | 既存 |
| 共通 | `decision_owner=owner` / `optional=true` | 所有者が任意に選ぶ | B015 / B026 / B027 / D039 / D125 / D137 | 既存 |

`docs/bga-card-effect-vocabulary.md` は開いている [PR #915](https://github.com/cueikusuta/agricola-re-ai/pull/915)、[PR #859](https://github.com/cueikusuta/agricola-re-ai/pull/859)、[PR #851](https://github.com/cueikusuta/agricola-re-ai/pull/851) が同じファイルを変更しているため、本PRでは語彙表へ追記せず、別文書である本書に記録した。語彙表への統合はそれらのPRの着地後に行う後続作業とする。

## 6. 変更ファイル

- `data/bga-card-specs/{B015,B026,B027,D039,D049,D056,D125,D137,D152,E165}.json`：`review.status` を `bga_checked` に更新、`unresolved_fields` を空にし、根拠URL・確定内容・必要語彙を `review.notes` と `bga.references` に記録。`effects` と `play.prerequisites` を印刷本文に合わせて構造化。
- `data/bga-card-tests/{B015,D039,D049,D056}.json`：確定した仕様と食い違うテスト契約の期待値を差し替え。
- `docs/spec-verification-complex-conditions-2026-12-09.md`：本書。

`src/`、台帳（`data/bga-card-base-ledger.csv`）、`docs/card-catalog-ae-audit.csv`、`scripts/build_bga_card_specs.py` は変更していない。後者は多数の開いているPRが変更中のファイルであり、今回の10枚はビルダー管理対象（249枚）に含まれないため更新の必要がない。`target/` は含めていない。

## 7. 検証

| コマンド | 結果 |
|---|---|
| `python3 scripts/validate_bga_card_specs.py` | 終了コード0、`errors: []`。`spec_by_review` は `bga_checked` 514枚（+10）、`needs_resolution` 289枚、`partial` 13枚 |
| `python3 scripts/card_verification_blockers.py` | 終了コード0、`problems: []`、`register_holds: true` |
| `python3 scripts/validate_card_catalog.py --report <一時ファイル>` | 終了コード0、`structure_validation.ok: true`、`error_count: 0` |
| `python3 -m unittest discover -s tests -p "test_*.py"` | 290件すべて成功（仕様ビルダー再生成一致・テスト契約・台帳ゲートを含む） |
| `git diff --check` | 終了コード0 |

Rust のプログラム本体は変更していないため、`cargo fmt` / `cargo clippy` / `cargo test` はローカルでは実行せず、GitHub Actions（自動検証）の結果を正とする（`AGENTS.md` 第18項）。
