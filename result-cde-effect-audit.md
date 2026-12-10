# C帯・D帯・E帯 実装効果 監査 結果ログ

担当: Freebuff。ブランチ `audit/cde-card-effect-audit`（基点 `origin/main` = `66182194`、PR #704 マージ後）。
成果物: 本ファイルと PR 本文の監査一覧。**PR は作成まで、マージしない。**

## 0. 目的・対象・方法

- 目的: `src/registry.rs` と `src/cards/` に定義と効果処理がある C/D/E 帯カードについて、実装・仕様JSON（`data/bga-card-specs/`）・印刷カード本文を1枚ずつ突き合わせる。
- 対象の特定はコードの実態から行った（台帳の `implementation_status` は使っていない）。`src/cards/band_c.rs` / `band_d.rs` / `band_e.rs` / `presets.rs` / `play_constraint.rs` の非テスト部分が持つ C/D/E のカード定義 **58枚**。
- 印刷カード本文の正: 台帳 `card_text`（BGA wiki 由来、`source_url` 付き）と各仕様JSONの `bga.references`。疑義が出た D035 / C005 は BGA 英語一覧（<https://agricola.cloudfree.jp/cardlist_en>）と Unofficial Compendium で再確認した。
- 不一致の分類: (1) 実装が印刷カードと違う / (2) 仕様JSONが印刷カードと違う（実装は合っている）/ (3) 印刷カードだけでは発火条件・数える範囲が決まらない。
- 修正は、どちらが誤りか出典で確定できる (1)(2) のみ。確定できないもの・(3) は直さず一覧に残した。

## 1. 触らない範囲（対象から除外したカード）

- オープンPRが対象にしているカード（`docs/pr-overlap-map.md` 第2章の対象カード列 + PR題名、2026-12-06時点）:
  - C006, C007（#406）、C059（#546）、C083（#394）、C116（#624/#340）、C147（#391/#394）
  - D004（#414）、D034（#491/#755）、D100（#414）、D105（#414）、D109（#428/#637）
- A帯・B帯は別担当のため対象外。
- Hermes ボードで進行中の束はリポジトリから特定できない（`docs/pr-overlap-map.md` 第8章と同じ制約）。特定できた範囲外の衝突リスクは残る。

## 2. 章別の結果（57枚 + D035 = 58枚）

判定: 一致 **(35)** / (1) **13枚**（C005 は2件、D035 は (1)+(2)）/ (2) **5枚** / (3) **6枚**。
修正したカード: **C002, C004, C005, D005, D035, E001, E007, E008**（実装）と **C005, C058, D035, D050, D143**（仕様JSON）。

### C帯（18枚）

| カード | 名前 | 判定 | 内容 | 根拠 | 修正 |
|---|---|---|---|---|---|
| C002 | 厩 | (1) | 印刷は「左隣の手札へ」。実装は played_area のまま | https://agricola.cloudfree.jp/?p=3087 | 済（post_play=left_neighbor_hand） |
| C004 | 筆記板 | (1) | 同上（PostPlayPassLeft なし） | https://agricola.cloudfree.jp/?p=3085 | 済（PostPlayPassLeft 追加） |
| C005 | 改修 | (1)+(2) | 実装: 左隣へ渡さない／「レンガの部屋」に石の部屋も数え、「大きい進歩」の代わりに小進歩も数える。仕様: `count[improvement]` | https://agricola.cloudfree.jp/?p=3084 | 済（PassLeft、clay_room を粘土の家のみに、CountKind::MajorImprovements 追加、仕様を major_improvement に） |
| C008 | 植物性肥料 | 一致 | 効果・pass-left とも一致 | https://agricola.cloudfree.jp/?p=3081 | — |
| C017 | 新しい畑 | 一致 | ちょうど3畑・隣接不要の1耕作 | https://agricola.cloudfree.jp/?p=3072 | — |
| C032 | 張出便所 | 一致 | 誰かの場に5枚以上で出せない（engine gate ≥5） | https://agricola.cloudfree.jp/?p=3057 | — |
| C048 | 農園 | 一致 | 未使用農場スペースを使った手番後に食料1 | https://agricola.cloudfree.jp/?p=3041 | — |
| C055 | アトリエ | 一致 | 食料供給で木/レンガ→2食料、石→3食料を1回 | https://agricola.cloudfree.jp/?p=3034 | — |
| C058 | 木彫 | (2) | 仕様のトリガが「森林」のみ。印刷は「木材の累積スペース」（森林/小森/林）。実装は Wood マッチャで正しい | https://agricola.cloudfree.jp/?p=3031 | 済（仕様を forest/copse/grove に） |
| C063 | クラフトビール醸造所 | 一致 | ストック小麦1＋畑小麦1→食料4＋2点 | https://agricola.cloudfree.jp/?p=3026 | — |
| C066 | 永遠のライ麦畑 | (1) | 印刷は小麦3以上なら「代わりに」小麦1（必須）。実装は既定で小麦1だが、`FeedingPlan` の `c066_take_food_instead` で非印刷の食料選択が可能 | https://agricola.cloudfree.jp/?p=3023 | 未修正（ポリシー変更を伴うため一覧に残す） |
| C067 | ミネラルフィーダー | 一致 | 収穫なしラウンド開始・牧場に羊1頭以上→小麦1 | https://agricola.cloudfree.jp/?p=3022 | — |
| C068 | 書棚 | 一致 | 以後の職業プレイ後に野菜1 | https://agricola.cloudfree.jp/?p=3021 | — |
| C076 | 木材荷車 | 一致 | 木材累積3スペースで木2 | https://agricola.cloudfree.jp/?p=3013 | — |
| C084 | ライ麦飼料 | (3) | 任意効果（払えば繁殖できる）をエンジンが貪欲に自動実行する。任意性の扱いは印刷カードだけでは決まらない | https://agricola.cloudfree.jp/?p=3005 | 未修正 |
| C106 | じゃがいも収穫者 | 一致 | 出した時食料3、畑フェイズで畑から採った野菜数ぶん食料1 | https://agricola.cloudfree.jp/?p=2983 | — |
| C111 | 小動物飼育員 | 一致 | ラウンド開始時、食料≥ラウンド番号なら食料1（井戸の配布前判定） | https://agricola.cloudfree.jp/?p=2978 | — |
| C142 | てき屋 | 一致 | 小麦の種の後に小麦1＋野菜1、取れば他全員小麦1 | https://agricola.cloudfree.jp/?p=2947 | — |

### D帯（21枚）

| カード | 名前 | 判定 | 内容 | 根拠 | 修正 |
|---|---|---|---|---|---|
| D005 | 畑の粘土 | (1) | 印刷は「左隣の手札へ」。実装は played_area のまま | https://agricola.cloudfree.jp/?p=2916 | 済（post_play=left_neighbor_hand） |
| D007 | 三つ又の矛 | 一致 | R3/6/9/12 の食料3/4/5/6 と pass-left | https://agricola.cloudfree.jp/?p=2914 | — |
| D012 | 搾乳所 | (1) | 印刷の「家に家畜を収容できなくなる（他カードの効果でも）」が未実装（エンジンに家畜収容状態がない） | https://agricola.cloudfree.jp/?p=2909 | 未修正（基盤不足） |
| D026 | 大工の敷地 | (1) | 「小さい進歩で家具製作所か井戸」は実装。「大きい進歩1回で両方」が未実装 | https://agricola.cloudfree.jp/?p=2895 | 未修正 |
| D030 | 職人地区 | 一致 | 下段大進歩3/4/5以上→2/5/8点 | https://agricola.cloudfree.jp/?p=2891 | — |
| D032 | 木のくまで | 一致 | 最終収穫前に畑上7品目以上→2点 | https://agricola.cloudfree.jp/?p=2889 | — |
| D035 | 飼料部屋 | (1)+(2) | 印刷は1/2/3/4+人が7/5/4/3頭ごと。実装・仕様・テスト契約が2/3/4人に7/5/4を割り当て、1人分ずれていた | https://agricola.cloudfree.jp/?p=2886・https://agricola.cloudfree.jp/cardlist_en | 済（実装・仕様・テスト契約を5/4/3に） |
| D037 | 彫像 | 一致 | 未プレイラウンド>未使用農場スペースで合法（engine の未使用判定と一致） | https://agricola.cloudfree.jp/?p=2884 | — |
| D043 | ウサギ小屋 | 一致 | 次の4ラウンドに食料0/1/2/3 | https://agricola.cloudfree.jp/?p=2878 | — |
| D050 | 対外援助 | (2) | 仕様の post_play が left_neighbor_hand（印刷に受け渡しはない）。また仕様の effects は null のまま（印刷は食料6＋R12–14スペース禁止） | https://agricola.cloudfree.jp/?p=2871 | 一部修正（post_play を played_area に）。effects の語彙化は残件 |
| D054 | マスの池 | 一致 | 労働フェイズ開始時に漁に食料3以上→食料1 | https://agricola.cloudfree.jp/?p=2867 | — |
| D061 | わらのたわら | (3) | 「小麦が植えられた畑カードも含む」が実装できない（カード畑の基盤なし）。仕様にも注記なし | https://agricola.cloudfree.jp/?p=2860 | 未修正 |
| D062 | ビールタップ | 一致 | 出した時食料2、食料供給で小麦2/3/4→3/6/9 | https://agricola.cloudfree.jp/?p=2859 | — |
| D063 | 段地 | 一致 | 家と縦横隣接の収穫済み畑タイルごとに食料1 | https://agricola.cloudfree.jp/?p=2858 | — |
| D065 | 麦ふるい | 一致 | 畑フェイズの小麦収穫2以上→小麦1 | https://agricola.cloudfree.jp/?p=2856 | — |
| D081 | 屋根梯子 | 一致 | 改築の葦1軽減＋改築後に石1 | https://agricola.cloudfree.jp/?p=2840 | — |
| D084 | 飼料ペレット | 一致 | 出した時羊1、食料供給で野菜1→既に飼う種類の家畜1 | https://agricola.cloudfree.jp/?p=2837 | — |
| D140 | 大口たたき | 一致 | 累積から建設資材4以上/家畜4頭以上→食料1 | https://agricola.cloudfree.jp/?p=2781 | — |
| D143 | 木材裁断師 | (2) | 仕様が「非木材資源」に羊・猪・牛・魚・小劇場を含めていた。印刷は「品物（食料を含む）」で家畜は品物ではない。実装は NonWoodGoods で正しい | https://agricola.cloudfree.jp/?p=2778 | 済（仕様を clay/reed/stone/food に） |
| D146 | 荷物運搬人 | 一致 | 同種の建設資材4以上を取る→同じ資材1＋食料1 | https://agricola.cloudfree.jp/?p=2775 | — |
| D164 | ペット育成人 | (2) | 仕様の effects が null。印刷の「家畜累積スペース使用後、家に家畜がいなければ羊1」は実装済み | https://agricola.cloudfree.jp/?p=2757 | 未修正（仕様の効果記述が残件） |

### E帯（19枚）

| カード | 名前 | 判定 | 内容 | 根拠 | 修正 |
|---|---|---|---|---|---|
| E001 | 簡易納屋 | (1) | 印刷は「左隣の手札へ」。実装は played_area のまま | https://agricola.cloudfree.jp/?p=2752 | 済（post_play=left_neighbor_hand） |
| E006 | 再集計 | 一致 | 4以上ある建設資材を1つずつ、pass-left | https://agricola.cloudfree.jp/?p=2747 | — |
| E007 | ライ麦パン | (1) | 同上（pass-left なし） | https://agricola.cloudfree.jp/?p=2746 | 済（post_play=left_neighbor_hand） |
| E008 | 農産物直売所 | (1) | 同上（pass-left なし） | https://agricola.cloudfree.jp/?p=2745 | 済（post_play=left_neighbor_hand） |
| E024 | 野心 | 一致 | 小進歩アクションで大進歩を建てられる | https://agricola.cloudfree.jp/?p=2729 | — |
| E032 | 身廊 | 一致 | 5列のうち家を含む列1つにつき1点 | https://agricola.cloudfree.jp/?p=2721 | — |
| E034 | 登記簿 | (3) | 「農場スペースが全て使用済み」の定義（厩だけのマスを含むか）が印刷カードにない。実装はタイルまたは厩で使用済み | https://agricola.cloudfree.jp/?p=2719 | 未修正 |
| E035 | 人間不信 | 一致 | 家族ちょうど4/3/2人→2/3/5点 | https://agricola.cloudfree.jp/?p=2718 | — |
| E050 | 野草 | 一致 | 種まきの品物種類数ぶん食料1 | https://agricola.cloudfree.jp/?p=2703 | — |
| E055 | 石の堰 | (3) | 漁の食料が0/1/2/3のとき4/3/2/1。4以上のときの扱いが印刷になく、実装は0 | https://agricola.cloudfree.jp/?p=2698 | 未修正 |
| E059 | 刃付き櫛 | 一致 | 日雇い使用時、羊市場の羊数ぶん食料（最大4） | https://agricola.cloudfree.jp/?p=2694 | — |
| E067 | 穀物袋 | 一致 | 小麦の種使用時、パン焼き進歩数ぶん小麦 | https://agricola.cloudfree.jp/?p=2686 | — |
| E107 | 土地調査士 | 一致 | 畑2/4/6/7以上→食料1/2/3/4 | https://agricola.cloudfree.jp/?p=2646 | — |
| E111 | 世捨て人 | (3) | 木1の獲得上限が「収穫のはじめ」で、実装は畑フェイズ。印刷カードだけでは同義か決まらない | https://agricola.cloudfree.jp/?p=2642 | 未修正 |
| E113 | 教母 | (1) | 「家族を増やす」アクション全般が対象。実装は増員3スペースのみで、カード由来の家族増加を落とす | https://agricola.cloudfree.jp/?p=2640 | 未修正（汎用フックなし） |
| E116 | もみの木切り | 一致 | 出した時食料1、1/2/3/4/5番目のワーカーで家畜累積を使うと木1/1/2/2/3 | https://agricola.cloudfree.jp/?p=2637 | — |
| E117 | パイプ喫煙家 | (3) | 収穫のはじめ／畑フェイズの別。実装は畑フェイズで木2 | https://agricola.cloudfree.jp/?p=2636 | 未修正 |
| E118 | 薪切り | (1) | 「アクションスペースから食料を得るたび」全般。実装は日雇い/漁/旅芸人/資材市場の4スペースのみ | https://agricola.cloudfree.jp/?p=2635 | 未修正 |
| E155 | 空想家 | 一致 | R4以前に石1・野菜1・猪2、R11までの家族増加制限と解除条件 | https://agricola.cloudfree.jp/?p=2598 | — |

## 3. 修正内容

- 実装
  - `C002` / `D005` / `E001` / `E007` / `E008`: `post_play` を `LeftNeighborHand` に（印刷本文と仕様JSONの `post_play.destination` に一致）。
  - `C004` / `C005`: `CardEffect::PostPlayPassLeft` を追加（C006/C007 と同じ符号化。`card_zones::card_passes_left` が両符号化を扱う）。
  - `C005`: 「粘土の部屋」を粘土の家のみに限定（`clay_room_count`）、「大きい進歩」を数える `CountKind::MajorImprovements` を追加（`model::Player::improvements` の長さ）。`CountKind` の全 match（`cards::mod`、`card_events`、`policy` の見積り）を更新。語彙表のカウント源に `major_improvement` を追記。
  - `D035`: 2/3/4人を 5/4/3頭ごとに修正（`band_d.rs` と、registry の突合テストが参照する互換テーブル `cards::mod`）。
- 仕様生成スクリプト
  - `scripts/build_bga_card_specs.py`: C005 の `count[major_improvement]`・`bga_checked`・notes を生成側にも反映（`CI` の `bga-spec-contract` が builder 出力とコミット済みJSONの一致を検査するため）。
- 仕様JSON
  - `C005`: `count[improvement]` → `count[major_improvement]`、未解決メモ（Issue #349 由来）を解消し監査メモに置換。
  - `D035`: `player_count_table` を 5/4/3 に、notes を更新。
  - `C058`: トリガを `spaces: [forest, copse, grove]` に。
  - `D143`: `resources` から家畜・魚・小劇場を外し `[clay, reed, stone, food]` に。
  - `D050`: `post_play` を `played_area` に。
- テスト契約
  - `data/bga-card-tests/D035.json`: 2人10頭→2点、4人9頭→3点に更新。
- 統合シナリオテスト（CI の nextest で旧前提が判明したため更新）
  - `tests/card_scenarios/band_c.rs` / `band_d.rs`: C004/C005/D005 の期待を「プレイエリアに残る」から「左隣（2人なら相手）の手札に移る」に修正。C005 は粘土の部屋2＋大進歩1＝3粘土、粘土の部屋なし・大進歩なし＝0に修正。
  - `tests/ch03_onplay_per_count.rs`: C005 のカウントを `MajorImprovements` に変更し、旧 P2-8 の「小進歩も数える」解釈を監査結果（印刷は大進歩のみ）で置換。
  - `tests/ch05_build_stable.rs`: `cards::play` を直接呼ぶヘルパは pass-left を適用しない旨のコメントに更新。
  - `tests/d035_fodder_chamber.rs`: しきい値を 2/3/4人＝5/4/3頭ごとに更新（旧 7/5/4）。
- 追加テスト
  - `band_c`: `c004_and_c005_pass_left_after_play`、`c005_counts_clay_rooms_and_major_improvements_only`。
  - `band_d`: `d005_passes_left_after_play`、`d035_livestock_threshold_follows_the_printed_player_count_table`。
  - `presets`: `pass_left_regression_tests::printed_pass_left_cards_are_marked`（C002/E001/E007/E008）。

## 4. 検証（ローカル）

- `cargo fmt`
- `cargo clippy --all-targets --all-features --locked -- -D warnings` → 成功
- `cargo test --lib --locked` → 709 passed / 0 failed（変更したテストをすべて含む）
- `cargo test --locked --test card_scenarios --test ch03_onplay_per_count --test ch05_build_stable` → 82 / 30 / 10 passed
- `python -m unittest discover -s tests -p "test_bga_card_specs_builder.py"` → 3 tests OK（builder 出力とコミット済み仕様の一致を含む）
- `python scripts/validate_bga_card_specs.py` → errors 0
- `python scripts/card_verification_blockers.py` → problems 0
- `python scripts/validate_card_catalog.py` → errors 0
- 全件の `cargo test --locked` / nextest、PR の Actions 結果は PR 側で確認する（ローカル必須手順ではない、AGENTS.md 第18項）。

## 5. 残件・人間への確認事項

1. **D012**: 「家に家畜を収容できなくなる（他カードの効果があっても）」を実装するには、家畜の収容先（家）を状態として持つ基盤が要る。仕様は passive を持つがエンジンに状態がない。実装方針の決定待ち。
2. **E113 / E118**: 「家族を増やすアクション全般」「アクションスペースから食料を得るたび全般」を拾う汎用フックが現行の効果語彙にない。カード由来のアクションを含めるか、印刷どおり全般に広げるかの設計判断待ち。
3. **D026**: 「家具製作所と井戸を大きい進歩アクション1回で両方建てる」の実装手段（複数建設の語彙）が未整備。
4. **C066**: 小麦3以上で「食料を選べる」非印刷の逃げ道（`c066_take_food_instead`）を残すか、印刷どおり必須にするか。
5. **D061**: カード畑（小麦が植えられた畑カード）の基盤がなく、印刷の注記を満たせない。
6. **D164 / D050**: 仕様JSONの effects が null のまま（実装は存在）。語彙化して仕様を埋めるか、仕様側の表現を確定するか。
7. **E034 / E055 / E111 / E117 / C084**: 印刷カードだけでは決まらない境界（厩だけのマスの扱い、漁4以上のときの追加食料、収穫開始と畑フェイズの別、任意効果の自動実行）。現行実装の解釈を一覧に記録した。
8. カード固有の公式FAQ（Lookout Appendix）は今回未確認。BGA wiki と英語一覧、Unofficial Compendium（D035/C005 のみ）に依存している。
