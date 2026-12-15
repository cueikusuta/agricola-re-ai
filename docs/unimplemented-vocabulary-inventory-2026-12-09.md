# 未実装カードの語彙不足の棚卸し（2026-12-09）

- 対象リポジトリ: `cueikusuta/agricola-re-ai`（公開、Rust）。ルールの正本は『アグリコラ リバイズド』2016年改訂版。
- 目的: **未実装カードが、既存のエンジンの仕組み（以下「語彙」）では実装できない理由を、不足している語彙ごとにまとめ、語彙ごとに止まっているカード枚数を数えて多い順に並べる。**
- 本PRの範囲: **本ファイルの追加のみ。カードの実装、`src/` の変更、仕様JSON（`data/bga-card-specs/`）の変更は行わない。** 台帳（`data/bga-card-base-ledger.csv`）と既存文書も変更しない。
- 数値の基準時点: ブランチ `arena/4b5e2a42-agricola-re-ai`、基点コミット `8f8ca71`（`main`）。

## 1. 用語（初出のものに意味を添える）

| 用語 | 意味 |
|---|---|
| 語彙（ごい） | エンジンが解釈できる効果・条件・操作の型の総体。カードはこの型の組み合わせで記述する。 |
| `trigger`（発動条件） | 「いつ効果が起きるか」。例: `on_play`（出したとき）、`round_start`（ラウンド開始時）、`after_worker_space`（アクションスペース使用後）。 |
| `predicate`（条件判定） | 「条件が成り立つか」。例: `room_count`（部屋数）、`occupation_count`（職業の数）。 |
| `operation`（原子操作） | 「何をするか」。例: `gain_resource`（資源を得る）、`exchange`（交換する）。`other` という総称の操作も使い、その中身を `other.kind` で指定する。 |
| `other.kind`（その他の操作の種類） | `operation: other` の具体的な中身。例: `choice`（選択）、`place_on_round_spaces`（ラウンドスペースへの配置）。 |
| 仕様JSON | `data/bga-card-specs/<カードID>.json`。カード1枚の効果を上記の語彙で記述したデータ。実行時には読み込まれない（設計資料）。 |
| `review.status` | 仕様JSONの確認状態。`bga_checked`（BGA由来の情報で確認済み）、`needs_resolution`（未解決点あり）、`partial`（一部のみ）などの値をとる。 |
| 単独阻害（たんどくそがい） | その語彙**1つだけ**が不足していて実装できないカード。語彙を1つ足せばそのカードは動かせる。 |
| 実装済み（カード） | `src/cards/**/*.rs` の本番コード（`#[cfg(test)]` とコメントを除く）にカードIDの文字列が現れるカード。`scripts/analyze_card_unlocks.py` の `extract_implemented_card_ids` と同じ判定。加えて、収穫処理 `src/harvest.rs` がカードIDで分岐して実装している3枚（D072・E058・E112）を実装済みに数える。 |
| エンジン側の語彙（コード側） | `CardEffect`（124種）・`PassiveRule`（23種）・`CardRequirement`（17種）・`CountKind`（8種）・`HarvestFieldRule`（13種）・`ScoreBonusRule`（23種）・`DynamicCost`（2種）・`PendingKind`（17種）・`EventKind`（9種）・`CardCounterWhen`（15種）・`Space`（32種）。 |
| 仕様側の語彙（データ側） | 仕様JSONの `effects[]` に出てくる語。`scripts/analyze_card_unlocks.py` の `SUPPORTED_TRIGGERS`（15）・`SUPPORTED_OPERATIONS`（7）・`SUPPORTED_PREDICATES`（40）・`SUPPORTED_OTHER_KINDS`（5）が「既存語彙」。 |

### 1.1 エンジン側の語彙の所在（コミット `8f8ca71` 時点）

| 型 | 種数 | 定義位置 | 意味 |
|---|---:|---|---|
| `CardEffect` | 124 | `src/cards/mod.rs` 44行目 | カード1枚の `effects` に並べる効果の型 |
| `PassiveRule` | 23 | `src/cards/mod.rs` 1736行目 | 常時有効な権限・補正 |
| `CardRequirement` | 17 | `src/cards/mod.rs` 1916行目 | カードを出せるときの前提条件 |
| `CountKind` | 8 | `src/cards/mod.rs` 1704行目 | 枚数・個数の数え方 |
| `HarvestFieldRule` | 13 | `src/cards/mod.rs` 1838行目 | 収穫の畑フェイズの規則 |
| `ScoreBonusRule` | 23 | `src/cards/mod.rs` 1986行目 | 最終得点への加算規則 |
| `DynamicCost` | 2 | `src/cards/mod.rs` 1285行目 | 固定表でないプレイ費用 |
| `PendingKind` | 17 | `src/pending.rs` 124行目 | 選択を求めて中断する処理の種類 |
| `EventKind` | 9 | `src/registry.rs` 174行目 | カードを走査するイベントの区分 |
| `CardCounterWhen` | 15 | `src/cards/mod.rs` 1305行目 | カード上への品物の積み降ろしの契機 |
| `Space` | 32 | `src/model.rs` 700行目 | アクションスペース |

## 2. 方法（数え方の再現手順）

1. **母集団を固定する。** カード全体は A〜E 各168枚の840枚（`{A..E}{001..168}`）。このうち実装済み256枚（`src/cards` 由来253枚＋`src/harvest.rs` 由来3枚）を除いた**未実装584枚**が対象。
2. 未実装584枚を、仕様JSONの有無で分ける。**仕様JSONが無い23枚**（C088・C089・C093・C094・C096〜C104・E099〜E106・E108・E109）は語彙以前の問題なので、本棚卸しの対象外とする（第8節に記録）。残り**561枚**が仕様JSONを持つ。
3. 561枚を `effects` の中身で3分割する。**`effects` が `null` の69枚**（効果文の確定前）、**`effects` が空配列の17枚**（C153〜C168とE029）、**`effects` に効果を持つ475枚**。
4. 効果を持つ475枚について、`scripts/analyze_card_unlocks.py` の `find_missing_vocabulary(spec)` を各カードに適用する。この関数は、仕様JSONの `play.prerequisites[].predicate`・`effects[].trigger`・`effects[].conditions[].predicate`・`effects[].steps[].operation`・`steps[].params.kind`（`operation: other` のとき）を、上記 `SUPPORTED_*` の集合と突き合わせ、**足りない語彙の `(種別, 語彙名)` の集合**を返す。集合が空なら「既存語彙だけで書けている」。
5. 結果: 475枚のうち**421枚が1つ以上の不足語彙を持つ**。残り**54枚は不足語彙ゼロ**（うち `needs_resolution` が24枚・`partial` が1枚含まれるため、「語彙が揃っている」と「実装してよい」は同義ではない）。
6. `effects` が空の17枚のうち、**E029はプレイ前提条件 `worker_on_space` が未対応**なので「止まっているカード」に加える（不足は `predicate|worker_on_space` の1項目だけ）。C153〜C168の16枚は効果文そのものが語彙に落ちていないため、語彙の判定対象外として別枠（第6.4節）で扱う。以上から、**止まっているカード = 421＋1 = 422枚**、「語彙が揃っているカード」= 54＋16 = 70枚（うち16枚は空スタブ）となる。
7. `find_missing_vocabulary` が返した `(種別, 語彙名)` の組を**語彙項目**と呼ぶ。全カードで合計**316項目**、のべ**738件**の「カード×不足語彙」がある。各項目について、その項目を持つカードの枚数を数え、多い順に並べたのが第3節。
8. 検算: 「止まっているカード」422枚のうち、不足語彙が**1つだけ**のカードは208枚、**2つ以上**は214枚（3つ以上77枚、最大5つ）。316項目のうち235項目は1枚のカードにしか現れない（第3.6節、付録B）。
9. 比較用に、実装済み256枚の仕様JSONにも同じ関数を適用し、各語彙項目が**実装済みカードで既に使われているか**（「実装済みカードでの使用」列）を数えた。43項目が実装済みカードで使われている（例: `grant_action` は24枚の実装済みカードに現れる）。「語彙として未登録だが部品は既にある」ものの手掛かりになる。

再現コマンド（読み取りのみ。ファイルは書き換えない）:

```bash
python3 - <<'EOF'
import json, glob, sys
from pathlib import Path
sys.path.insert(0, "scripts")
import analyze_card_unlocks as A

ALL = [f"{b}{i:03d}" for b in "ABCDE" for i in range(1, 169)]
specs = {}
for p in glob.glob("data/bga-card-specs/*.json"):
    d = json.load(open(p, encoding="utf-8"))
    specs[d["card_id"]] = d
impl = set(A.extract_implemented_card_ids(Path("src/cards"))) | {"D072", "E058", "E112"}
unimpl = [c for c in ALL if c not in impl]
eff = [c for c in unimpl if c in specs and specs[c]["effects"]]
miss = {c: A.find_missing_vocabulary(specs[c]) for c in eff}
blocked = [c for c in eff if miss[c]]
print(len(unimpl), len(eff), len(blocked), sum(len(miss[c]) for c in blocked))
EOF
```

実行結果: `584 475 421 737`（ここに E029 を加えて 422枚・738件）。

## 3. 総合ランキング（止まっている枚数の多い順）

- 「止まっている枚数」= その語彙項目を持つ未実装カードの枚数。
- 「この語彙だけで止まる枚数」= その語彙項目**1つだけ**が不足しているカードの枚数（単独阻害）。
- 「仕様の状態」= その項目を持つカードの `review.status` の内訳（`bga_checked` / それ以外＝`needs_resolution`・`partial`）。
- 「実装済みカードでの使用」= 同じ語彙項目が実装済みカードの仕様JSONに現れる枚数。0でない項目は、語彙表への登録や名前の寄せで解消する可能性がある（第6節で個別に検討）。
- 「進行中PRの対象外」= その項目を持つカードのうち、**現在オープンなPRのいずれにも現れない**カードの枚数。第7節の方法でカードIDの和集合（621枚）を作った際の差分。この列が0の項目は、現時点で他PRと作業が重なるため、本棚卸しの結果から直ちに手を付けない。

### 3.1 上位20項目

| 順位 | 種別 | 語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | 仕様の状態（確認済み/要解決） | 実装済みカードでの使用 | 進行中PRの対象外 | 代表カード |
|---:|---|---|---:|---:|---|---:|---:|---|
| 1 | その他の操作の種類 | `<unspecified>`（`kind` 未指定） | 55 | 29 | 23 / 32 | 8 枚 | 20 枚 | B011 畝、B012 家畜収容所 |
| 2 | その他の操作の種類 | `place_on_round_spaces` | 41 | 22 | 31 / 10 | 2 枚 | 7 枚 | A019 手押し鋤、A043 堆肥 |
| 3 | 原子操作 | `grant_action` | 36 | 7 | 29 / 7 | 24 枚 | 18 枚 | A073 農業用肥料、A093 ベッド造り |
| 4 | 原子操作 | `spend_resource` | 36 | 9 | 29 / 7 | 12 枚 | 13 枚 | A029 ビールベンチ、A030 パン焼き天板 |
| 5 | その他の操作の種類 | `choice` | 32 | 20 | 16 / 16 | 7 枚 | 4 枚 | A086 調教師、A114 季節労働者 |
| 6 | 発動条件 | `round_end` | 19 | 2 | 14 / 5 | 1 枚 | 8 枚 | A029 ビールベンチ、A035 水泳教室 |
| 7 | 条件判定 | `other_player_only` | 13 | 3 | 8 / 5 | 1 枚 | 6 枚 | A039 礼拝所、A128 岸辺の建築士 |
| 8 | 条件判定 | `round_in` | 13 | 1 | 11 / 2 | 4 枚 | 3 枚 | A058 アスパラガスナイフ、A081 一時保管庫 |
| 9 | 原子操作 | `plow_field` | 12 | 0 | 9 / 3 | 13 枚 | 5 枚 | A017 開墾鋤、B017 森林鋤 |
| 10 | 条件判定 | `round_space_has_placed_good` | 11 | 0 | 7 / 4 | 0 枚 | 1 枚 | A074 厩の木、A111 壁装飾人 |
| 11 | 条件判定 | `action_space_name` | 10 | 3 | 2 / 8 | 2 枚 | 3 枚 | C042 激しい空腹、C045 シチュー |
| 12 | 発動条件 | `after_renovation` | 9 | 3 | 4 / 5 | 5 枚 | 1 枚 | A045 防火用貯水池、A120 レンガ大工 |
| 13 | 発動条件 | `after_room_construction` | 8 | 3 | 6 / 2 | 1 枚 | 1 枚 | A014 大工の金槌、A093 ベッド造り |
| 14 | 条件判定 | `round_space_has_marker` | 7 | 0 | 5 / 2 | 0 枚 | 1 枚 | A019 手押し鋤、A022 電報 |
| 15 | 条件判定 | `sow_unconditional` | 7 | 0 | 6 / 1 | 1 枚 | 4 枚 | A065 ペレット種子、A079 園芸用くわ |
| 16 | 発動条件 | `any_time` | 7 | 2 | 4 / 3 | 1 枚 | 1 枚 | B032 煮沸釜、B080 硬磁器 |
| 17 | その他の操作の種類 | `substitute_cost` | 6 | 4 | 3 / 3 | 0 枚 | 3 枚 | A016 踏み粘土、A028 森の学校 |
| 18 | 条件判定 | `worker_on_space` | 6 | 1 | 4 / 2 | 0 枚 | 0 枚 | B056 小川、D094 恐妻家 |
| 19 | 発動条件 | `after_work_phase` | 6 | 1 | 3 / 3 | 3 枚 | 0 枚 | B140 農場労働者、D093 羊調査員 |
| 20 | その他の操作の種類 | `stack_goods_on_card` | 5 | 0 | 3 / 2 | 8 枚 | 0 枚 | A081 一時保管庫、A102 小売人 |

上位20項目で、のべ738件のうち**339件（約46%）**を占める。1位の `<unspecified>` は語彙ではなく「仕様JSONに `params.kind` が書かれていない」状態（第6.4節）。1位と5位（`choice`）は語彙の問題ではなく仕様記述の問題が半分を占めるため、実質的な語彙不足の上位は `place_on_round_spaces`（41枚）、`grant_action`・`spend_resource`（各36枚）となる。

### 3.2 5枚の帯（21〜26位）

| 順位 | 種別 | 語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | 仕様の状態（確認済み/要解決） | 実装済みカードでの使用 | 進行中PRの対象外 | 代表カード |
|---:|---|---|---:|---:|---|---:|---:|---|
| 21 | 条件判定 | `has_improvement` | 5 | 1 | 3 / 2 | 0 枚 | 0 枚 | A027 窯置き場、A131 工芸指南 |
| 22 | 条件判定 | `occupations_played_count` | 5 | 1 | 4 / 1 | 0 枚 | 0 枚 | C035 ランタンの家、C036 粘土地帯 |
| 23 | 発動条件 | `after_sow` | 5 | 1 | 5 / 0 | 1 枚 | 3 枚 | A079 園芸用くわ、C073 海藻肥料 |
| 24 | 発動条件 | `before_bake_bread` | 5 | 2 | 2 / 3 | 0 枚 | 1 枚 | A097 新入生、B067 手押し台車 |
| 25 | 発動条件 | `before_sow` | 5 | 0 | 5 / 0 | 0 枚 | 3 枚 | A065 ペレット種子、A132 居酒屋の店主 |
| 26 | 発動条件 | `before_worker_space` | 5 | 1 | 3 / 2 | 2 枚 | 2 枚 | A124 石材研磨師、A126 熟練職人 |

### 3.3 4枚の帯（27〜32位）

| 順位 | 種別 | 語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | 仕様の状態（確認済み/要解決） | 実装済みカードでの使用 | 進行中PRの対象外 | 代表カード |
|---:|---|---|---:|---:|---|---:|---:|---|
| 27 | 原子操作 | `renovate` | 4 | 2 | 3 / 1 | 1 枚 | 0 枚 | A013 改築事業所、B088 成功者 |
| 28 | その他の操作の種類 | `build_improvement` | 4 | 1 | 2 / 2 | 0 枚 | 1 枚 | A027 窯置き場、C060 陶工の小窯 |
| 29 | 条件判定 | `raw_text` | 4 | 2 | 0 / 4 | 2 枚 | 1 枚 | C117 補助作業員、D001 ジグザグ鍬 |
| 30 | 条件判定 | `round_number` | 4 | 0 | 2 / 2 | 0 枚 | 2 枚 | C037 人工丘の集落、C073 海藻肥料 |
| 31 | 発動条件 | `after_field_gained` | 4 | 4 | 2 / 2 | 0 枚 | 3 枚 | A105 猫車押し、C080 岩石地帯 |
| 32 | 発動条件 | `harvest` | 4 | 2 | 1 / 3 | 0 枚 | 1 枚 | B101 建具大工、E132 野菜愛好家 |

### 3.4 3枚の帯（33〜44位）

| 順位 | 種別 | 語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | 仕様の状態（確認済み/要解決） | 実装済みカードでの使用 | 進行中PRの対象外 | 代表カード |
|---:|---|---|---:|---:|---|---:|---:|---|
| 33 | その他の操作の種類 | `ignore_occupation` | 3 | 2 | 1 / 2 | 2 枚 | 1 枚 | A028 森の学校、B129 隣り合わせた人 |
| 34 | その他の操作の種類 | `move_all_goods_on_card_to_supply` | 3 | 0 | 1 / 2 | 0 枚 | 0 枚 | A081 一時保管庫、D091 鋤手 |
| 35 | その他の操作の種類 | `place_unplaced_person` | 3 | 1 | 0 / 3 | 0 枚 | 0 枚 | A094 怠惰な種まき、C003 馬車旅行 |
| 36 | 条件判定 | `action_space_used` | 3 | 2 | 0 / 3 | 1 枚 | 0 枚 | C121 陶土こね、C126 発掘者 |
| 37 | 条件判定 | `custom` | 3 | 1 | 0 / 3 | 0 枚 | 0 枚 | B052 成育農場、B056 小川 |
| 38 | 条件判定 | `has_empty_room` | 3 | 0 | 2 / 1 | 1 枚 | 2 枚 | C021 石の心臓、D021 男児希望 |
| 39 | 条件判定 | `round_lte` | 3 | 1 | 0 / 3 | 0 枚 | 1 枚 | B014 鷹の塔、B023 最終章 |
| 40 | 条件判定 | `space_is` | 3 | 0 | 0 / 3 | 0 枚 | 2 枚 | B042 森の宿屋、E055 石の堰 |
| 41 | 発動条件 | `after_stable_construction` | 3 | 0 | 2 / 1 | 0 枚 | 0 枚 | A043 堆肥、A167 種畜買い付け人 |
| 42 | 発動条件 | `on_take_from_accumulation` | 3 | 0 | 0 / 3 | 0 枚 | 0 枚 | D140 大口たたき、D143 木材裁断師 |
| 43 | 発動条件 | `stone_accumulation_space_revealed` | 3 | 0 | 2 / 1 | 0 枚 | 0 枚 | A096 受注生産職人、C021 石の心臓 |
| 44 | 発動条件 | `your_turn_in_work_phase` | 3 | 0 | 1 / 2 | 0 枚 | 0 枚 | B161 軟弱者、C150 オウムブリーダー |

### 3.5 2枚の帯（45〜81位）

| 順位 | 種別 | 語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | 仕様の状態（確認済み/要解決） | 実装済みカードでの使用 | 進行中PRの対象外 | 代表カード |
|---:|---|---|---:|---:|---|---:|---:|---|
| 45 | その他の操作の種類 | `build_room_with_discount` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | A128 岸辺の建築士、C149 資材再生業者 |
| 46 | その他の操作の種類 | `count_as_field` | 2 | 1 | 1 / 1 | 0 枚 | 0 枚 | B141 畑の世話人、D075 樹木畑 |
| 47 | その他の操作の種類 | `family_growth_without_room` | 2 | 1 | 0 / 2 | 0 枚 | 0 枚 | C127 愛人、C129 二人目の配偶者 |
| 48 | その他の操作の種類 | `pay_for_resource` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | C124 石材輸入業者、C126 発掘者 |
| 49 | その他の操作の種類 | `run_field_phase` | 2 | 1 | 2 / 0 | 0 枚 | 0 枚 | C072 収穫祭計画、E025 豊作 |
| 50 | その他の操作の種類 | `take_from_accumulations` | 2 | 1 | 1 / 1 | 0 枚 | 0 枚 | D098 交渉使節、E005 夜の戦利品 |
| 51 | その他の操作の種類 | `take_top_good_from_card` | 2 | 0 | 2 / 0 | 1 枚 | 0 枚 | A102 小売人、E040 蜂の彫像 |
| 52 | その他の操作の種類 | `use_other_space_with_same_person` | 2 | 1 | 2 / 0 | 0 枚 | 0 枚 | A129 放浪者、B130 汎農 |
| 53 | 条件判定 | `accumulation_resource_count_at_least` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | D140 大口たたき、D146 荷物運搬人 |
| 54 | 条件判定 | `animal_is` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | E053 ボアスピア、E085 皮なめし職人 |
| 55 | 条件判定 | `declined_improvement` | 2 | 0 | 2 / 0 | 0 枚 | 0 枚 | B103 畑の取引人、D021 男児希望 |
| 56 | 条件判定 | `field_is` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | E068 サクランボ果樹園、E069 スイカ畑 |
| 57 | 条件判定 | `is_cumulative_space` | 2 | 0 | 1 / 1 | 2 枚 | 0 枚 | B092 靴下編み、E066 穀物小屋 |
| 58 | 条件判定 | `new_pasture_created` | 2 | 1 | 1 / 1 | 0 枚 | 1 枚 | A083 羊飼いの杖、B124 整地人 |
| 59 | 条件判定 | `occupation_count_gte` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | B039 機織り機、B040 醸造所の池 |
| 60 | 条件判定 | `occupation_count_is` | 2 | 0 | 2 / 0 | 0 枚 | 0 枚 | E089 厩大工、E097 受益者 |
| 61 | 条件判定 | `pre_rounds_at_least` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | E135 ピクルス作り、E136 畜産労働者 |
| 62 | 条件判定 | `resource_count` | 2 | 1 | 1 / 1 | 0 枚 | 0 枚 | C029 ビアテーブル、D076 生活保護 |
| 63 | 条件判定 | `room_type_is` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | B111 純朴な人、C149 資材再生業者 |
| 64 | 条件判定 | `rooms_exceed_people` | 2 | 1 | 1 / 1 | 1 枚 | 0 枚 | A004 幅木、D010 コウノトリの巣 |
| 65 | 条件判定 | `round_is` | 2 | 0 | 1 / 1 | 1 枚 | 0 枚 | B110 路面舗装工、E119 土地相続人 |
| 66 | 条件判定 | `round_space_in` | 2 | 0 | 1 / 1 | 1 枚 | 0 枚 | A124 石材研磨師、B137 卸売業者 |
| 67 | 条件判定 | `rounds_remaining` | 2 | 2 | 0 / 2 | 0 枚 | 0 枚 | C135 村長、C136 牧場長 |
| 68 | 条件判定 | `wood_on_this_round_space` | 2 | 0 | 2 / 0 | 0 枚 | 0 枚 | B096 養樹園の指物師、B119 杣人 |
| 69 | 発動条件 | `action_space_used` | 2 | 0 | 2 / 0 | 0 枚 | 0 枚 | C042 激しい空腹、C045 シチュー |
| 70 | 発動条件 | `after_improvement_declined` | 2 | 0 | 2 / 0 | 0 枚 | 0 枚 | B103 畑の取引人、D021 男児希望 |
| 71 | 発動条件 | `after_wood_gain` | 2 | 1 | 1 / 1 | 0 枚 | 0 枚 | A048 削り馬、E047 樹液採取器 |
| 72 | 発動条件 | `anytime` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | B157 塩作り、C069 区画整理 |
| 73 | 発動条件 | `end_of_work_phase` | 2 | 0 | 1 / 1 | 2 枚 | 0 枚 | B158 森林地区管理、D142 じゃがいも植え |
| 74 | 発動条件 | `game_start` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | E135 ピクルス作り、E136 畜産労働者 |
| 75 | 発動条件 | `harvest_breeding` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | E084 ドリーの母、E133 チャンピオンブリーダー |
| 76 | 発動条件 | `harvest_end` | 2 | 1 | 2 / 0 | 0 枚 | 0 枚 | A166 草干し、B082 資産価値 |
| 77 | 発動条件 | `on_other_player_action` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | D139 議長、D149 臨時労働者 |
| 78 | 発動条件 | `on_play_occupation` | 2 | 0 | 1 / 1 | 1 枚 | 0 枚 | B109 紙すき、D152 パトロン |
| 79 | 発動条件 | `on_use_fishing_or_reed_accumulation` | 2 | 0 | 0 / 2 | 0 枚 | 0 枚 | B040 醸造所の池、E055 石の堰 |
| 80 | 発動条件 | `other_player_action` | 2 | 0 | 1 / 1 | 0 枚 | 0 枚 | B159 農家の大将、E066 穀物小屋 |
| 81 | 発動条件 | `work_phase_start` | 2 | 2 | 2 / 0 | 1 枚 | 0 枚 | A076 わら粘土、B081 手引き車 |

### 3.6 1枚の帯（82〜316位）

235項目が該当し、のべ235件。1項目につきカードは1枚だけである。全一覧は付録B（語彙名とカードIDの対応）に置く。この235項目のうち60項目は、その1枚が単独阻害カードでもある（付録Aの「この語彙だけで止まる枚数」列が1）。

## 4. 語彙の偏向（どこに枚数が集まっているか）

### 4.1 種別ごとの偏り

| 種別 | 項目数 | のべ件数 | 単独阻害の件数 |
|---|---:|---:|---:|
| その他の操作の種類（`other.kind`） | 94 | 245 | 114 |
| 条件判定（`predicate`） | 134 | 234 | 40 |
| 発動条件（`trigger`） | 83 | 170 | 36 |
| 原子操作（`operation`） | 5 | 89 | 18 |

- **`operation` は語彙自体が5種類しかない。** 既存の原子操作は `gain_resource`・`gain_points`・`discount_cost`・`modify_capacity`・`build_stable`・`exchange`・`other` の7種（`scripts/analyze_card_unlocks.py` 73〜83行目）。この7種に入らない操作が `grant_action`（36枚）・`spend_resource`（36枚）・`plow_field`（12枚）・`renovate`（4枚）・`build_room`（1枚）として現れる。原子操作の不足は件数が多く、しかも上位に集中している。
- **`predicate` は項目数が多い（134）が、1項目あたりの枚数が小さい（平均1.7枚）。** 条件判定はカードごとに固有の条件が多く、汎用化できるものと、そのカード専用の判定にしかならないものが混在している。
- **`other.kind` は1項目あたりの枚数が大きい（平均2.6枚）。** 既存の `SUPPORTED_OTHER_KINDS` が5種（`allow_major_via_minor`・`gain_each_with_at_least`・`fence_pasture`・`add_good_to_empty_fields`・`forbid_house_animals`、同 130〜138行目）しかなく、実際のカードが必要とする操作の種類との差が大きい。

### 4.2 カードの種別・デッキ

止まっているカード422枚の内訳:

| 区分 | 枚数 |
|---|---:|
| 職業（occupation） | 215 |
| 小改善（minor_improvement） | 207 |
| デッキA | 82 |
| デッキB | 98 |
| デッキC | 67 |
| デッキD | 78 |
| デッキE | 97 |
| `review.status = bga_checked` | 242 |
| `review.status = needs_resolution`（`partial` を含む） | 180 |

特定デッキへの偏りは小さい（67〜98枚）。ただし `needs_resolution` の180枚は、語彙を足すだけでは実装できない（仕様の確定が先）。

### 4.3 上位語彙を足したときの到達点

「止まっているカード422枚のうち、上位N項目の語彙を足すと何枚が1つ以上解消するか」の累積（同じカードが複数項目を持つため、単純な足し算にはならない）:

| 上位N項目 | その語彙で1つ以上解消するカード | 割合 |
|---:|---:|---:|
| 1 | 55 | 13.0% |
| 3 | 128 | 30.3% |
| 5 | 188 | 44.5% |
| 10 | 219 | 51.9% |
| 15 | 239 | 56.6% |
| 20 | 257 | 60.9% |
| 30 | 279 | 66.1% |
| 50 | 311 | 73.7% |
| 100 | 357 | 84.6% |
| 148 | 379 | 89.8% |
| 200 | 395 | 93.6% |
| 250 | 407 | 96.4% |
| 300 | 420 | 99.5% |
| 316（全項目） | 422 | 100% |

上位20項目で6割、上位100項目で8割半ばに届く。残りは1枚しかカードを持たない項目（235項目）が大半で、**長い裾（すそ）**を成している。

なお、422枚を覆うのに必要な項目数の最小値は不明（集合被覆問題であり、本稿では計算していない）。貪欲法（枚数の多い項目から順に取る）では**149項目**で422枚すべてを覆える。カード1枚あたり平均1.75項目の不足があるため、1項目を足しても平均2枚強しか動かない。

## 5. 単独阻害グループ（この語彙1つで実装できるカード）

単独阻害のカードを2枚以上持つ項目（21項目）。ここに載るカードは、**その1つの語彙を実装すれば最小の変更で実装できる候補**になる（ただし第7節の重複と第8節の仕様確定が前提）。

| 語彙 | 単独阻害の枚数 | カード（ID 名前） |
|---|---:|---|
| `<unspecified>` | 29 | B011 畝、B012 家畜収容所、B024 投げ縄、B069 陶工市、B072 農業愛、B076 天井、B083 泥溜り、B086 トリュフ探し、B089 馬手、B113 苗床の管理人、C046 マンドリン、D121 左官、D122 粘土運搬人、D123 改築準備、D124 密使、D125 森林交易人、D126 畑の耕作者、D127 稼ぎ頭、D128 建設の獅子、D130 日曜大工、D132 隠れ農夫、D134 牡蠣食べ、D135 園芸事務長、D136 家畜活動家、E075 石斧、E076 材木の山、E078 手品、E080 石の庭、E088 柵作りの達人 |
| `place_on_round_spaces` | 22 | A044 池の小屋、A046 蹄ナイフ、A047 格子垣、A069 大温室、B041 ハウベルグ、B043 料理店、B044 ひな小屋、B046 会館、B047 ニシン鍋、B066 荷車、C065 穀物倉庫、D043 ウサギ小屋、D047 教会墓地、D057 卸売市場、D078 葦の池、D120 粘土配達人、E041 泥水、E042 水路、E043 納屋の猫、E044 飼料ビート、E045 折りたたみはしご、E046 睡蓮の池 |
| `grant_action` | 7 | A139 窪地のみはり、B001 裕福な生活、B025 パン焼き棒、C024 小麦畑のベッド、D002 住居計画、D003 あぜの溝、E013 石の家改築 |
| `spend_resource` | 9 | A030 パン焼き天板、A138 もり打ち、A147 家畜追い、A159 海の指物師、A168 動物訓練士、B123 屋根付け、C085 ねぐら作り、D108 石工、E054 密輸品 |
| `choice` | 20 | A086 調教師、A114 季節労働者、B146 イリュージョニスト、B147 緑衣の狩人、B150 大規模農家、B152 駆け出し画家、B156 倉庫番、B166 牛飼いの女、B167 厩舎長、C110 自家醸造師、D070 わら肥料、D073 補給ボート、D097 無心する学生、D101 菓子職人、D103 運河の船頭、D113 食料商人、D115 飼い葉の栽培人、E009 物々交換所、E039 絵筆、E167 酪農家 |
| `round_end` | 2 | A141 カブ農家、D052 麺棒 |
| `other_player_only` | 3 | A039 礼拝所、A160 リュート奏者、E160 海藻集め |
| `action_space_name` | 3 | D137 交易教師、D141 種屋、E121 丘の耕作者 |
| `after_renovation` | 3 | C119 熟練改築屋、D077 再生レンガ、E154 辺境伯 |
| `after_room_construction` | 3 | A123 梁打ち、D015 レンガの柱、D096 家具調達人 |
| `any_time` | 2 | B080 硬磁器、C139 籠造りの妻 |
| `substitute_cost` | 4 | A016 踏み粘土、D082 狩りの記念品、D088 石臼職人、D117 木の専門家 |
| `before_bake_bread` | 2 | B067 手押し台車、D066 陶磁器 |
| `renovate` | 2 | A013 改築事業所、E002 改築資材 |
| `raw_text` | 2 | C117 補助作業員、D080 レンガハンマー |
| `after_field_gained` | 4 | A105 猫車押し、C080 岩石地帯、D104 耕作者、E164 山の耕作者 |
| `harvest` | 2 | E132 野菜愛好家、E153 石の彫刻家 |
| `ignore_occupation` | 2 | B129 隣り合わせた人、E021 羊皮の絨毯 |
| `action_space_used` | 2 | C121 陶土こね、C130 郊外指導者 |
| `rounds_remaining` | 2 | C135 村長、C136 牧場長 |
| `work_phase_start` | 2 | A076 わら粘土、B081 手引き車 |

残りの単独阻害カード（1枚だけの項目）は付録Bの235項目に含まれる。

## 6. 不足語彙の機構分類

「語彙が無い」と一口に言っても、エンジン側の状況は3つに分かれる。以下では `src/` の該当箇所を挙げて分類する（コードは変更していない）。

### 6.1 分類の定義

- **A. 部品あり・語彙未接続**: エンジンに必要な処理部品（選択の中断・アクション付与・リソース支払い・耕しなど）は既にあり、仕様側の語彙名との対応付け（または小さな語彙の追加）だけで実装できる。
- **B. 機構なし**: エンジンに状態そのものが無い、または特定の用途にしか汎用化されていないため、語彙を足すだけでは足りず、状態・イベント・APIの設計が必要。
- **C. 仕様未整備**: 語彙の問題ではなく、仕様JSONの記述（`params.kind` の欠落など）が未整備。

### 6.2 分類A: 部品あり・語彙未接続

| 語彙 | 枚数 | エンジン側の既存部品 | 接続に必要なこと |
|---|---:|---|---|
| `grant_action` | 36 | `PendingKind`（`src/pending.rs` 124行目の `pub enum PendingKind`）に付与アクションの部品が揃っている: `ImprovementAction`（218行目）・`BakeBread`（238行目）・`AfterRenovationBuildStable`（249行目）・`SowAction`（259行目）・`BuildRoomsAction`（268行目）・`BuildRoomOrRenovate`（278行目）・`RenovateDiscount`（286行目）・`PlayOccupationAction`（295行目）・`BuildFencesAction`（305行目）・`BuildStable`（180行目）・`PlowFields`（192行目）。実装済みカード24枚は `grant_action` を使わず `AfterWorkerSpace*` 系の効果で同じ動作を実現している。 | 仕様側の `grant_action` を既存の `CardEffect` に読み替える規則を語彙表に書くか、`grant_action` を受けて `PendingKind` に振り分ける `CardEffect` を1つ新設する。 |
| `spend_resource` | 36 | 資源の支払いは `Supply::pay`（`src/model.rs` 164行目）、選択を伴う支払いは `PendingKind::ChoosePayment`（`src/pending.rs` 132行目）。`AfterWorkerPayToScheduleFood`（B060）は「支払って予約する」処理を既に持つ（`src/card_events.rs` 4514行目、解決は `src/model.rs` 3017行目）。 | 「任意で資源を払う」判断を表す汎用の語彙が無い。`spend_resource` を「任意・必須」「払えない場合の代替」「対象（自分/他プレイヤー）」付きで型にする。 |
| `plow_field` | 12 | 畑を耕す処理は `plow`（`src/engine.rs` 3390行目）と `PendingKind::PlowFields`（`src/pending.rs` 192行目）にあり、`OnPlayPlowField`・`AfterWorkerSpacePlowFields`・`AfterWorkerSpaceOptionalPlow` として実装済みカード13枚が使用している。 | `plow_field` は「アクションの一部としての耕し」を表す語で、既存の効果型に畑の指定を渡せば足りる場合が多い。`plow_field` の `params` 仕様を語彙表で確定する。 |
| `stack_goods_on_card`・`place_food_on_card` など | 5・1 | カード上への品物の積み降ろしは `PlaceGoodsOnCard`・`AddGoodsToCard`・`TakeGoodsFromCard`・`RestockGoodsOnCard`・`GainPerGoodsOnCard`（`src/cards/mod.rs`）と `CardCounterWhen`（15種、1305行目）で実装済み。実装済みカード8枚が `stack_goods_on_card` を使用。 | 仕様側の `other.kind` 名を既存の `CardCounterWhen` に読み替える対応表を語彙表に追記する。 |
| `after_renovation` | 9 | 改築の識別は `renovation_qualifies`（`src/card_events.rs` 6547行目、`EventKind::ClayConstruction` かつ直前スナップショットの `house` の変化）で実装済み。`AfterRenovationGain`（`src/cards/mod.rs` 794行目）・`AfterRenovationBuildStable`・`CardCounterWhen::AfterRenovation`（同 1336行目付近）があり、実装済みカード5枚が使用。 | `after_renovation` という独立のイベント種別（`EventKind`）は無い。既存の「改築の識別」を `trigger` として語彙表に正式に位置づける。 |
| `after_room_construction` | 8 | `CardCounterWhen::RoomConstructionAny`（`src/cards/mod.rs` 1339行目）と手動発火 `fire_card_counter_manual_site`（`src/card_events.rs` 2568行目、部屋建設時に `src/engine.rs` 2759行目から呼ぶ）がある。部屋数の前後比較（`rooms_after`）は `PhaseTriggerData`（`src/card_events.rs` 1652行目の型、フィールドは1700行目）に既にある。 | 現在の手動発火は自カードへの積み込み専用で、汎用の「部屋を建てた後」の効果には使われていない。汎用の契機として語彙にする。 |
| `round_in` | 13 | ラウンド条件は `CardRequirement::RoundAtMost`（`src/cards/mod.rs` 1966行目、`RoundAtMost(5)` 等）と `OnPlayGainIfRound`・`OnPlayGainIfRoundAtMost`（1255行目）で実装済み。実装済みカード4枚が使用。 | 「ラウンドの集合（3・6・9・12など）」を表す条件が無い。`RoundAtMost` の集合版を追加する。 |
| `other_player_only` | 13 | 他プレイヤー向けの配賦は `DispatchContext.beneficiary`（`src/card_events.rs` 285行目）と `AfterAnyWorkerOthersGain`（`src/cards/mod.rs` 266行目）・`AfterOtherPlayerFirstPersonFamilyGrowthGain`・`AfterOtherPlayerStoneConstructionGain`（`src/card_events.rs` 215行目で any-player 走査に接続）で実装済み。 | 「発動主体が他プレイヤーのときに限定する」述語を語彙表に追加し、既存の any-player 走査に条件として渡す。 |
| `worker_on_space` | 6 | スペースの占有は `PublicState::space_occupants`（`src/model.rs` 860行目）と `space_occupant_owner`（877行目）、未使用集合は `PublicState::used`（853行目）にあり、エンジンは合法性判定で読んでいる（`src/engine.rs` 784・916・1048行目）。カード効果から読むコードは0。 | 述語としての語彙（`worker_space_used` は既に `SUPPORTED_PREDICATES` にある）と意味を確定し、カード効果から `space_occupants` を読めるようにする。 |
| `occupations_played_count` | 5 | 職業の数は `CountKind::Occupations`（`src/cards/mod.rs` 1704行目）と `occupation_count()` で実装済み。プレイ前提条件では `CardRequirement::MinimumOccupations`・`MaximumOccupations`（1917〜1918行目、判定は3021〜3022行目）がある。 | 「ちょうどN枚」「N枚以下」を前提条件として書けるが、仕様側の `occupations_played_count` とは名前が対応していない（C035・C040は「0枚」、C036・C039・C048は「1枚」を `params` で表す）。名前の対応を語彙表に書き、必要なら「ちょうど」を足す。 |
| `has_improvement` | 5 | 大小進歩の所有は `Player::improvements`（`src/model.rs`）で管理され、`Improvement`（`src/model.rs` 557行目）は10種（かまど2種 `Fireplace2`/`Fireplace3`・調理場2種 `Hearth4`/`Hearth5`・`ClayOven`・`StoneOven`・`Well`・`Joinery`・`Pottery`・`Basketry`）。`CardRequirement::MinimumImprovements`（`src/cards/mod.rs` 1932行目）はあるが「特定の進歩を持っているか」は無い。 | カード効果から `improvements` を読む述語を追加する。C052 猟師の帽子は「かまど（Fireplace）とかまど（Cooking Hearth）を持っているか」を要求するため、`Improvement` の種別を指定できる引数が要る。 |
| `before_worker_space` | 5 | フックの種類 `HookTiming::BeforeWorker` が `src/hooks.rs` 8〜15行目の `HookTiming`（`RoundOpened`・`BeforeWorker`・`AfterWorker`・`HarvestField`・`HarvestFeeding`・`HarvestBreeding`・`Scoring` の7種）に定義されているが、`CardEffectHook` は M1 の「カード無し」用で、本番のカード効果からは使われていない。C015・D016 は「スペースの本体アクションの直後に前処理をする」形で実装済み（`src/cards/action_space_trigger_cards.rs`）。 | 「スペースを使う直前」に効果を差し込む順序保証。既存の `HookTiming` を本番経路に接続するか、`AfterWorkerSpace` の前段を語彙化する。 |
| `after_sow`・`before_sow`・`sow_unconditional` | 5・5・7 | 種まきは `PendingKind::SowAction`（`src/pending.rs` 259行目）・`AfterWorkerSpaceSow`・`Detail::Sow`（`src/engine.rs` 96行目）で実装済み。`sow_unconditional` は「制約のない種まきアクション」を指す語で、`SUPPORTED_PREDICATES` には無いが語彙表（`docs/bga-card-effect-vocabulary.md` 144行目）には記載がある。 | 仕様側だけが語彙表より先に進んでいる状態。語彙表144行目の記述を `SUPPORTED_PREDICATES` に反映し、`after_sow`・`before_sow` を `EventKind` または `CardEffect` の契機として正式化する。 |
| `after_work_phase`・`end_of_work_phase` | 6・2 | `EventKind::WorkPhaseEnd`（`src/registry.rs` 213行目）と `WorkPhaseEndOfferSow`・`WorkPhaseEndOfferRenovate`（`src/cards/mod.rs` 1148・1160行目）があり、E023・E026（`src/cards/band_e.rs` 500行目）・E087（525行目）が定義済み。ただし**本番コードで `EventKind::WorkPhaseEnd` を発火する箇所は無い**（`site: EventKind::WorkPhaseEnd` の設定は `src/card_events.rs` 15275行目のテスト内のみ）。`src/card_events.rs` 1534行目付近のハンドラはどれも何もしない空実装。 | ラウンドの労働フェイズ終了（全員が配置を終えた時点、`src/engine.rs` 2273行目の `next_worker_or_round`）から `WorkPhaseEnd` を発火し、E023/E026/E087 の効果を実際に走らせる。語彙は既にあるが、発火点とハンドラが未接続。 |
| `harvest` | 4 | `EventKind::Harvest` は `dispatch_harvest_field`（`src/card_events.rs` 8299行目）から畑フェイズ前に発火する（`src/registry.rs` 184行目の定義コメント）。`SUPPORTED_TRIGGERS` には `harvest_field_phase` があるが `harvest` は無い。 | 仕様の `harvest` が「畑フェイズ前」か「収穫全体」かを確定する（E132・E153は各収穫の交換なので、畑フェイズ前の `Harvest` で足りる可能性が高い）。別名として語彙表に追記する。 |
| `round_end`（A054 の1枚） | 19のうち1 | A054 信用貸しは `CardEffect::RoundEndPayOrBegging` を持ち、ラウンド非収穫時の支払いを `src/engine.rs` 2287〜2317行目で直書きしている（`src/card_events.rs` 78行目で `TriggerPhase::Before`）。 | A054だけは「ラウンド終了時の効果」が既に動いている。残り18枚は帰宅フェイズ（分類B）の問題。 |

### 6.3 分類B: 機構なし

| 語彙 | 枚数 | 無いもの | 設計が必要な理由 |
|---|---:|---|---|
| `place_on_round_spaces` | 41 | ラウンドスペース（各ラウンドに1枚ずつ公開されるアクションスペース）へ品物・畑・マーカーを置く台帳 | エンジンが持つラウンド関連の状態は、`PublicState::accumulations`（資源スペースの累積、`BTreeMap<Space, u32>`、`src/model.rs` 855行目）と `well_food_schedule`（井戸の食料予約、889行目）だけ。ラウンドスペースごとの「あとで置いた品物」を持てない。`StartRoundPlaceFoodOnNextRoundSpaces`（`src/cards/mod.rs` 534行目）はあるが、ハンドラ `handle_start_round_place_food_on_next_round_spaces`（`src/card_events.rs` 7278行目）は**休眠の空実装**（コメントに「Dormant by design」と明記）。`StartRoundGainIfGoodsOnRoundSpaces`（`src/cards/mod.rs` 514行目）は既存の `accumulations` を読むだけで、ラウンドスペースへの配置はしない。 |
| `round_space_has_placed_good` | 11 | 上と同じ台帳（ラウンドスペース上に置かれた品物の読み出し） | 置く側が無いので、読む側も作れない。 |
| `round_space_has_marker` | 7 | ラウンドスペース上のマーカー（畑タイル等） | `marker` を保持する型が `Space`（`src/model.rs` 700行目）にも `RoundCard` にも無い。 |
| `take_from_accumulations`・`take_good_from_accumulation`・`take_from_other_accumulation`・`use_cumulative_space_food` | 2〜1 | 累積スペースから品物を取る汎用操作 | エンジンのアクション解決は `accumulations.remove(&space)` を直書きしており（`src/engine.rs` 2353・2589行目）、カード効果から「累積を取る」を呼ぶ入口が無い。 |
| `round_end`（A054以外の18枚） | 18 | 帰宅フェイズ（ラウンド終了時のフェイズ）そのもの | エンジンはラウンド終了時に「収穫→ラウンド開始」を直接呼ぶ（`src/engine.rs` 2273行目以降）。帰宅フェイズの状態遷移・イベント・カード走査点が無い。`EventKind` 9種にも `RoundEnd` が無い。 |
| `any_time`・`anytime` | 7・2 | いつでも使えるフリーアクションのAPI（手番の境界、連続実行、取り消し、再演の同一性） | `docs/bga-card-effect-vocabulary.md` 291行目が「フリーアクションAPI（手番境界・連続実行・取消・再演ハッシュ）が定義されるまで実装禁止」と明記。カード効果の走査は「イベント発生時」に限られており、任意のタイミングでの発動を表現できない。 |
| `harvest_end`・`harvest_breeding` | 2・2 | 収穫内のフェイズの区切り（繁殖フェイズの開始・収穫の終わり） | `EventKind::Harvest`（畑フェイズ前）と `EventKind::AfterHarvestComplete`（収穫全体の後）はあるが、繁殖フェイズの開始・終了はイベント化されていない。 |
| `after_field_gained` | 4 | 「畑が増えた」イベント | 畑の増加は `plow`（`src/engine.rs` 3390行目）で行われ、`fields()` で前後比較はできるが、イベントとして発火していない。走査点が無い。 |
| `before_bake_bread` | 5 | 「パンを焼く」アクションの直前のフック | `EventKind::Bake` は「焼いた後」（`src/card_events.rs` 8468行目）のみ。`HookTiming` にも該当が無い。 |
| `after_stable_construction`・`stone_accumulation_space_revealed`・`on_take_from_accumulation`・`your_turn_in_work_phase` など | 3〜1 | それぞれの事象のイベント化 | `EventKind` 9種（`src/registry.rs` 174行目）で表現できない事象が多い。`EventKind` の拡張と、拡張時の直列化互換（`serde` の variant 追加位置）を設計する必要がある。 |
| `family_growth_without_room`・`remove_person_if_no_housing`・`use_other_space_with_same_person`・`recall_first_placed_person` など | 1〜2 | 家族・配置の特殊操作 | `PendingKind` の付与アクション（家族増 `AfterWorkerSpaceFamilyGrowth`、`src/card_events.rs` 5441行目）はあるが、「部屋が無くても家族を増やす」「配置済みの人物を戻す」「同じ人物で別スペースも使う」は人物の配置台帳（`space_occupants`・`used`）を書き換える新規操作であり、語彙追加では済まない。 |
| `substitute_cost` | 6 | 「ある資源の支払いを別の資源で置き換える」汎用ルール | 既存の割引・置換は `PassiveRule`（`FenceWoodDiscount`・`ImprovementWoodDiscount`・`RoomCost` など）という**用途別の専用ルール**として23種ある。`substitute_cost` は「対象（柵・改築・進歩・厩）」「置換前後の資源」「回数上限」を引数に持つ汎用版で、D082・D088 は複数用途を1枚で指定する。用途別ルールの一般化が必要。 |
| `choice`（30枚が単純な選択以外） | 32 | 選択肢の一般化 | 既存の `OnPlayChoiceGain`（`src/cards/mod.rs` 177行目、選択肢は `ChoiceGainOption { good, amount, per_animal }`（1728行目））と `PendingKind::ChooseGain`（`src/pending.rs` 126行目）・`ChoosePayment`（132行目）は「品物を選ぶ」形に固定されている。`choice` 32枚のうち、`on_play` で `good`・`amount` だけの単純な選択は**2枚のみ**で、残り30枚は「交換の選択」「カードの選択」「対象スペースの選択」など選択肢の型が異なる。 |
| `grant_action`（24枚が既存部品の対応外） | 36のうち24 | 付与するアクションの一般化 | `PendingKind` は「部屋建設」「改築」「種まき」「パン焼き」「職業」「柵」の6種のアクションを個別に持つ（前掲の列挙）。`grant_action` は `action` 引数で任意のアクション（`family_growth`・`minor_improvement`・`major_or_minor_improvement`・`additional_worker_placement` など）を指定する形で、既存の6種に無いアクションが15種類ある。 |
| `action_space_name`・`action_space_used`・`space_is` | 10・3・3 | スペースの名前（`Space` 32種）と仕様中の `name` の対応 | `Space` には `TravelingPlayers`（小劇場）があるが、仕様の `name` は日本語・英語・状態名が混在（`"小劇場"`・`lesson`・`wood_accumulation` など）。42種類の `space` 値のうち25種類が `Space` の32種に一致しない。名前の正規化表が要る。 |
| `raw_text` | 4 | 仕様の効果文（自由文）をそのまま解釈する機構 | 仕様JSONの `params.description` などに効果文が入っており、機械可読な語彙になっていない。C117・D001・D071・D080 は効果文の解釈自体が未確定（`needs_resolution`）。語彙追加では解決しない。 |

### 6.4 分類C: 仕様未整備（語彙の問題ではない）

| 状態 | 枚数 | 内容 |
|---|---:|---|
| `effects` が `null` | 69 | 効果文の確定前。`review.status` はすべて `needs_resolution`。 |
| `effects` が空配列（C153〜C168） | 16 | `unresolved_fields` に「効果文が既存語彙で表現できない」とだけ書かれ、効果文は `review.notes` に日本語で書かれている。C160は「最も新しく公開されたアクションスペースを使う前に小麦1」で、分類Bの「ラウンドスペースの最新公開」に該当するが、仕様側が空のため語彙以前。 |
| `effects` が空配列（E029） | 1 | `bga_checked`。`review.notes` に「印刷された2点のみで追加効果なし（確認済みの空効果リスト）」とある。ただし `play.prerequisites` に `worker_on_space`（`day_laborer`）があり、この述語が未接続のため「止まっているカード」に数えている。**実装するには前提条件の述語だけを足せばよい。** |
| `params.kind` 未指定（`<unspecified>`） | 55 | `operation: other` なのに `params.kind` が無い。内訳: `params.action` のみ29件、`params` が `description` だけ14件、その他（`amount`・`resource`・`rounds_ahead` などだけ）12件。**語彙以前に仕様JSONの記述が未整備**。`review.status` は `bga_checked` 23枚・`needs_resolution` 32枚で、確認済みのカードにも記述漏れがある。 |
| 仕様JSONなし | 23 | C088・C089・C093・C094・C096〜C104（13枚）・E099〜E106・E108・E109（10枚）。 |

## 7. 重複の回避（既存のオープンPR・文書との関係）

- 2026-12-09 03:36 UTC 時点のオープンPRは142件。PRの差分パス・仕様JSONの変更・タイトルから機械的にカードIDを拾うと、**和集合621枚**（840枚のうち）が既にいずれかのPRの対象になっている。
- 本稿の「止まっているカード」422枚のうち、**310枚がオープンPRの対象（重複）**、**112枚が対象外**。第3節の「進行中PRの対象外」列はこの112枚の内訳である。
- 近接する既存文書（本稿はこれらを作り直さず、参照のみ）:
  - `docs/a-band-a085-a168-selection-2026-12-08.md`（PR #903。A帯 A085〜A168 の84枚を全数選定。実装0枚・阻害10枚 A107・A124・A127・A128・A139・A146・A150・A156・A158・A159。本稿の A124・A128・A139・A150・A159 が止まっているカードとして現れ、A156・A158 は spec 上の不足が無い（実装可否は別判定））
  - PR #898（B帯 B001〜B168 の実装可否判定。26候補→0枚）
  - PR #620（ラウンド開始時カード46枚の棚卸し）・PR #600（ラウンド開始フェイズの章）
  - PR #395（未解決の掃き出し）・PR #408・#411〜#414（実装仕様の監査）
  - `docs/bga-card-effect-vocabulary.md`（語彙の正本。本稿執筆時点で21件のオープンPRが同ファイルを変更しているため、**本稿では同ファイルを編集せず、別ファイルとして追加する**）
  - `docs/impl-spec-audit.md`・`docs/same-shape-remainder-ledger.md`・`docs/card-verification-blockers.md`・`docs/outband-unimplemented-records.md`
- Hermes のカンバンはこのリポジトリ内に参照が無く、`gh gist list` も権限エラー（`Resource not accessible by integration`）で照会できない。カンバンとの重複判定はできていない。**オープンPR・オープンIssueの一覧をもって代替した。**

## 8. 語彙不足以外のブロッカー（本稿の枚数に含まれないもの）

本稿の422枚は「仕様JSONに効果があり、語彙が不足している」カードである。次のカードは語彙を足しても実装できないため、別の作業が必要になる。

| ブロッカー | 枚数 | 内容 |
|---|---:|---|
| 仕様JSONなし | 23 | 第6.4節。C088・C089・C093・C094・C096〜C104・E099〜E106・E108・E109。 |
| `effects` が `null` | 69 | 第6.4節。効果文の確定待ち。 |
| 効果文の解釈未確定（C153〜C168） | 16 | `unresolved_fields` に「語彙で表現できない」とだけあり、日本語の効果文だけが残っている。 |
| 座標・人数条件の食い違い | 4 | D165 は盤面の座標が `Space` に無く、「累積スペースの左右」を決められないと `review.unresolved_fields` に明記。ほかに小劇場（`TravelingPlayers`）が2人戦に存在しない場合の扱いが未確定のカードがある。 |
| 手札ゾーンの扱い | 89 | `post_play.destination = left_neighbor_hand`（左隣へ渡す）のカード89枚。カードの移動自体は `PostPlayDestination::LeftNeighborHand`（`src/cards/mod.rs` 2094行目）で実装済みだが、「渡した後どこに置くか」の表現が仕様ごとに揺れている。本稿の止まっているカードと重なるのは33枚。 |
| 仕様の語彙名とエンジンの型名のずれ | 17項目・24件 | 別名で書かれているトリガー（`harvest`→`harvest_field_phase`、`harvest_end`→`after_harvest`、`game_end_scoring`→`end_scoring`、`continuous`→`passive`、`accumulation_space_used`→`after_worker_space` など）が17項目・24件ある。うち**4枚（B082・B100・E132・E153）は、この別名だけが不足**で、語彙表への追記だけで解消しうる。 |

## 9. まとめと次の作業

1. **止まっているカードは422枚（未実装584枚の72%）。** 語彙の不足は316項目・のべ738件。1枚あたり平均1.75項目。
2. **枚数が集中しているのは `other.kind` と `operation`。** 上位5項目（`<unspecified>`・`place_on_round_spaces`・`grant_action`・`spend_resource`・`choice`）で全体の約46%を占める。うち `<unspecified>` と `choice` の一部は仕様記述の問題（分類C）。
3. **機構の状況は3つに分かれる。** 分類A（部品あり・語彙未接続）は `grant_action`・`spend_resource`・`plow_field`・`stack_goods_on_card`・`after_renovation`・`after_room_construction`・`round_in`・`other_player_only`・`worker_on_space`・`occupations_played_count`・`has_improvement`・`before_worker_space`・`after_sow`/`before_sow`/`sow_unconditional`・`after_work_phase`/`end_of_work_phase`・`harvest`。分類B（機構なし）は `place_on_round_spaces` 系・`round_end` 系・`any_time`・`harvest_end`/`harvest_breeding`・`after_field_gained`・`before_bake_bread` など。分類C（仕様未整備）は `<unspecified>` 55枚と `effects` が空/null の86枚。
4. **エンジン側の語彙は既にかなり揃っている。** `CardEffect` 124種・`PendingKind` 17種・`EventKind` 9種・`CardCounterWhen` 15種。316項目の語彙が一律に足りないのではなく、**既にある部品に仕様側の名前を接続する作業（分類A）と、状態そのものが無い作業（分類B）を分けて進める必要がある。**
5. **本稿の後続（このPRでは実施しない）**:
   - 分類Cの是正（`<unspecified>` 55枚の `params.kind` を確定し、`needs_resolution` の仕様JSONを更新する）。
   - 分類Aのうち、`docs/bga-card-effect-vocabulary.md` の追記だけで解消する項目（`after_sow`・`before_sow`・`sow_unconditional`・`harvest` の別名4件、`worker_on_space`・`occupations_played_count`・`has_improvement` の名前対応）。
   - 分類Bのうち、効果の大きい `place_on_round_spaces`（41枚）と `round_end`（19枚）の設計。前者はラウンドスペース台帳の新設、後者は帰宅フェイズのイベント化。
   - `EventKind::WorkPhaseEnd` の発火点とハンドラの接続（E023/E026/E087 の3枚が動く。`src/card_events.rs` 1534行目付近の空実装）。
6. **本稿の数値の限界**: 語彙名の一致だけを機械的に見ている。`find_missing_vocabulary` は「語彙が登録されているか」を見るもので、「その語彙が実際にどのアクションまで動くか」までは見ない。たとえば `grant_action` は実装済み24枚で使われているが、それは `AfterWorkerSpace*` 系の効果で読み替えているからで、`grant_action` という語彙自体が実装されているわけではない。「実装済みカードでの使用」列は、読み替えの手掛かりとして使う。

## 付録A: 全316項目（枚数順・カードID付き）

- 「枚数」はその語彙項目を持つ未実装カードの枚数。
- カードIDは、その語彙名が仕様JSONで一致したカードをすべて挙げる（`find_missing_vocabulary` の出力）。
- ここに載る語彙が、そのまま `docs/bga-card-effect-vocabulary.md` に載っているわけではない。316項目のうち**220項目は語彙表に記載が無い**（語彙表側の追記も必要）。

| 順位 | 種別 | 語彙 | 枚数 | カードID |
|---:|---|---|---:|---|
| 1 | その他の操作の種類 | `<unspecified>` | 55 | B011,B012,B014,B023,B024,B027,B028,B030,B069,B072,B076,B083,B086,B089,B093,B096,B113,B119,C046,D121,D122,D123,D124,D125,D126,D127,D128,D130,D132,D134,D135,D136,D147,D150,D151,E070,E072,E075,E076,E078,E080,E081,E084,E085,E086,E088,E090,E092,E093,E094,E095,E096,E097,E119,E120 |
| 2 | その他の操作の種類 | `place_on_round_spaces` | 41 | A019,A043,A044,A045,A046,A047,A069,A074,A089,A111,A120,B020,B041,B043,B044,B045,B046,B047,B065,B066,B125,C065,C074,C077,C079,C118,D043,D047,D057,D078,D091,D111,D120,E028,E041,E042,E043,E044,E045,E046,E047 |
| 3 | 原子操作 | `grant_action` | 36 | A073,A093,A096,A131,A139,B001,B025,B088,B092,B093,B094,B096,B127,C021,C024,C042,C072,C151,C152,D002,D003,D010,D021,D129,E013,E014,E015,E022,E023,E028,E062,E063,E064,E095,E125,E136 |
| 4 | 原子操作 | `spend_resource` | 36 | A029,A030,A084,A093,A100,A102,A132,A138,A147,A154,A156,A159,A166,A168,B017,B123,B127,B130,B138,B149,C029,C037,C085,C149,C150,C152,D010,D017,D019,D099,D108,D129,E015,E018,E022,E054 |
| 5 | その他の操作の種類 | `choice` | 32 | A086,A114,A142,A150,B053,B141,B146,B147,B150,B152,B156,B165,B166,B167,C110,D070,D071,D073,D091,D093,D097,D101,D102,D103,D107,D113,D115,D119,E009,E039,E163,E167 |
| 6 | 発動条件 | `round_end` | 19 | A029,A035,A053,A058,A070,A084,A100,A127,A141,A165,B053,B139,D010,D052,D079,D102,D107,E022,E125 |
| 7 | 条件判定 | `other_player_only` | 13 | A039,A128,A132,A150,A154,A160,C051,C146,C149,C151,C152,E156,E160 |
| 8 | 条件判定 | `round_in` | 13 | A058,A081,A126,A127,A165,B042,B051,B127,B134,B139,C073,D079,E010 |
| 9 | 原子操作 | `plow_field` | 12 | A017,B017,B018,B020,D001,D017,D019,E017,E018,E020,E069,E128 |
| 10 | 条件判定 | `round_space_has_placed_good` | 11 | A074,A111,A120,B125,C074,C077,C079,C118,E047,E119,E120 |
| 11 | 条件判定 | `action_space_name` | 10 | C042,C045,D137,D138,D139,D141,D147,D149,D151,E121 |
| 12 | 発動条件 | `after_renovation` | 9 | A045,A120,B134,C119,C146,C149,D077,D111,E154 |
| 13 | 発動条件 | `after_room_construction` | 8 | A014,A093,A111,A123,D015,D094,D096,E049 |
| 14 | 条件判定 | `round_space_has_marker` | 7 | A019,A022,A089,B018,B020,D091,E028 |
| 15 | 条件判定 | `sow_unconditional` | 7 | A065,A079,A094,A132,A154,C073,D017 |
| 16 | 発動条件 | `any_time` | 7 | B032,B080,B104,C050,C139,E014,E086 |
| 17 | その他の操作の種類 | `substitute_cost` | 6 | A016,A028,D082,D088,D095,D117 |
| 18 | 条件判定 | `worker_on_space` | 6 | B056,D094,E003,E010,E020,E029 |
| 19 | 発動条件 | `after_work_phase` | 6 | B140,D093,E010,E020,E023,E158 |
| 20 | その他の操作の種類 | `stack_goods_on_card` | 5 | A081,A102,B137,D099,E040 |
| 21 | 条件判定 | `has_improvement` | 5 | A027,A131,C052,C060,E062 |
| 22 | 条件判定 | `occupations_played_count` | 5 | C035,C036,C039,C040,C048 |
| 23 | 発動条件 | `after_sow` | 5 | A079,C073,E050,E071,E079 |
| 24 | 発動条件 | `before_bake_bread` | 5 | A097,B067,D066,E063,E064 |
| 25 | 発動条件 | `before_sow` | 5 | A065,A132,A154,D017,E017 |
| 26 | 発動条件 | `before_worker_space` | 5 | A124,A126,B138,C112,D119 |
| 27 | 原子操作 | `renovate` | 4 | A013,B088,E002,E094 |
| 28 | その他の操作の種類 | `build_improvement` | 4 | A027,C060,C095,D095 |
| 29 | 条件判定 | `raw_text` | 4 | C117,D001,D071,D080 |
| 30 | 条件判定 | `round_number` | 4 | C037,C073,D092,D099 |
| 31 | 発動条件 | `after_field_gained` | 4 | A105,C080,D104,E164 |
| 32 | 発動条件 | `harvest` | 4 | B101,E132,E134,E153 |
| 33 | その他の操作の種類 | `ignore_occupation` | 3 | A028,B129,E021 |
| 34 | その他の操作の種類 | `move_all_goods_on_card_to_supply` | 3 | A081,D091,D116 |
| 35 | その他の操作の種類 | `place_unplaced_person` | 3 | A094,C003,D094 |
| 36 | 条件判定 | `action_space_used` | 3 | C121,C126,C130 |
| 37 | 条件判定 | `custom` | 3 | B052,B056,B065 |
| 38 | 条件判定 | `has_empty_room` | 3 | C021,D021,D092 |
| 39 | 条件判定 | `round_lte` | 3 | B014,B023,B038 |
| 40 | 条件判定 | `space_is` | 3 | B042,E055,E067 |
| 41 | 発動条件 | `after_stable_construction` | 3 | A043,A167,E114 |
| 42 | 発動条件 | `on_take_from_accumulation` | 3 | D140,D143,D146 |
| 43 | 発動条件 | `stone_accumulation_space_revealed` | 3 | A096,C021,D116 |
| 44 | 発動条件 | `your_turn_in_work_phase` | 3 | B161,C150,E062 |
| 45 | その他の操作の種類 | `build_room_with_discount` | 2 | A128,C149 |
| 46 | その他の操作の種類 | `count_as_field` | 2 | B141,D075 |
| 47 | その他の操作の種類 | `family_growth_without_room` | 2 | C127,C129 |
| 48 | その他の操作の種類 | `pay_for_resource` | 2 | C124,C126 |
| 49 | その他の操作の種類 | `run_field_phase` | 2 | C072,E025 |
| 50 | その他の操作の種類 | `take_from_accumulations` | 2 | D098,E005 |
| 51 | その他の操作の種類 | `take_top_good_from_card` | 2 | A102,E040 |
| 52 | その他の操作の種類 | `use_other_space_with_same_person` | 2 | A129,B130 |
| 53 | 条件判定 | `accumulation_resource_count_at_least` | 2 | D140,D146 |
| 54 | 条件判定 | `animal_is` | 2 | E053,E085 |
| 55 | 条件判定 | `declined_improvement` | 2 | B103,D021 |
| 56 | 条件判定 | `field_is` | 2 | E068,E069 |
| 57 | 条件判定 | `is_cumulative_space` | 2 | B092,E066 |
| 58 | 条件判定 | `new_pasture_created` | 2 | A083,B124 |
| 59 | 条件判定 | `occupation_count_gte` | 2 | B039,B040 |
| 60 | 条件判定 | `occupation_count_is` | 2 | E089,E097 |
| 61 | 条件判定 | `pre_rounds_at_least` | 2 | E135,E136 |
| 62 | 条件判定 | `resource_count` | 2 | C029,D076 |
| 63 | 条件判定 | `room_type_is` | 2 | B111,C149 |
| 64 | 条件判定 | `rooms_exceed_people` | 2 | A004,D010 |
| 65 | 条件判定 | `round_is` | 2 | B110,E119 |
| 66 | 条件判定 | `round_space_in` | 2 | A124,B137 |
| 67 | 条件判定 | `rounds_remaining` | 2 | C135,C136 |
| 68 | 条件判定 | `wood_on_this_round_space` | 2 | B096,B119 |
| 69 | 発動条件 | `action_space_used` | 2 | C042,C045 |
| 70 | 発動条件 | `after_improvement_declined` | 2 | B103,D021 |
| 71 | 発動条件 | `after_wood_gain` | 2 | A048,E047 |
| 72 | 発動条件 | `anytime` | 2 | B157,C069 |
| 73 | 発動条件 | `end_of_work_phase` | 2 | B158,D142 |
| 74 | 発動条件 | `game_start` | 2 | E135,E136 |
| 75 | 発動条件 | `harvest_breeding` | 2 | E084,E133 |
| 76 | 発動条件 | `harvest_end` | 2 | A166,B082 |
| 77 | 発動条件 | `on_other_player_action` | 2 | D139,D149 |
| 78 | 発動条件 | `on_play_occupation` | 2 | B109,D152 |
| 79 | 発動条件 | `on_use_fishing_or_reed_accumulation` | 2 | B040,E055 |
| 80 | 発動条件 | `other_player_action` | 2 | B159,E066 |
| 81 | 発動条件 | `work_phase_start` | 2 | A076,B081 |
| 82 | 原子操作 | `build_room` | 1 | E127 |
| 83 | その他の操作の種類 | `add_good_to_matching_fields` | 1 | A113 |
| 84 | その他の操作の種類 | `add_good_to_single_crop_type_fields` | 1 | A072 |
| 85 | その他の操作の種類 | `allow_family_member_to_act` | 1 | D092 |
| 86 | その他の操作の種類 | `award_most_rooms_bonus` | 1 | B136 |
| 87 | その他の操作の種類 | `bake_single_grain` | 1 | A061 |
| 88 | その他の操作の種類 | `become_vegetable_field` | 1 | C070 |
| 89 | その他の操作の種類 | `bonus_for_stored_wood` | 1 | B162 |
| 90 | その他の操作の種類 | `breed_animal` | 1 | A084 |
| 91 | その他の操作の種類 | `build_fences_now` | 1 | C016 |
| 92 | その他の操作の種類 | `build_stable_alternate_cost` | 1 | C056 |
| 93 | その他の操作の種類 | `buy_animal` | 1 | C009 |
| 94 | その他の操作の種類 | `buy_major_via_minor_action` | 1 | C027 |
| 95 | その他の操作の種類 | `buy_stone` | 1 | C143 |
| 96 | その他の操作の種類 | `capacity` | 1 | D086 |
| 97 | その他の操作の種類 | `combine_reed_bank_and_clay_pit` | 1 | A162 |
| 98 | その他の操作の種類 | `conditional_gain_after_use` | 1 | C058 |
| 99 | その他の操作の種類 | `cooking_double_food` | 1 | C062 |
| 100 | その他の操作の種類 | `disable_one_stable_pasture` | 1 | E033 |
| 101 | その他の操作の種類 | `discard_field_goods_plow_one` | 1 | C018 |
| 102 | その他の操作の種類 | `discard_field_grain` | 1 | E004 |
| 103 | その他の操作の種類 | `discount_cost` | 1 | D074 |
| 104 | その他の操作の種類 | `family_score_override` | 1 | E159 |
| 105 | その他の操作の種類 | `feeding_requirement_modifier` | 1 | E159 |
| 106 | その他の操作の種類 | `field_internal_exchange` | 1 | C069 |
| 107 | その他の操作の種類 | `forbid_renovation` | 1 | A010 |
| 108 | その他の操作の種類 | `free_breeding_if_room` | 1 | A165 |
| 109 | その他の操作の種類 | `free_outer_edge_fences` | 1 | E016 |
| 110 | その他の操作の種類 | `gain_animals_in_stabled_pastures` | 1 | B168 |
| 111 | その他の操作の種類 | `gain_from_common_stock` | 1 | B159 |
| 112 | その他の操作の種類 | `gain_from_other_supply` | 1 | A156 |
| 113 | その他の操作の種類 | `grant_action` | 1 | D087 |
| 114 | その他の操作の種類 | `grant_extra_person` | 1 | A022 |
| 115 | その他の操作の種類 | `grant_private_action_space` | 1 | E161 |
| 116 | その他の操作の種類 | `grant_public_action_space` | 1 | B042 |
| 117 | その他の操作の種類 | `grant_residence_slot` | 1 | D085 |
| 118 | その他の操作の種類 | `mark_round_space` | 1 | A022 |
| 119 | その他の操作の種類 | `move_card_animals_to_fields` | 1 | A148 |
| 120 | その他の操作の種類 | `move_field_good_to_supply` | 1 | A070 |
| 121 | その他の操作の種類 | `move_person_to_unoccupied_space_and_act` | 1 | E010 |
| 122 | その他の操作の種類 | `move_resource_pair_to_supply` | 1 | C146 |
| 123 | その他の操作の種類 | `newborn_food_requirement` | 1 | E030 |
| 124 | その他の操作の種類 | `pay_animal` | 1 | B157 |
| 125 | その他の操作の種類 | `place_animals_on_fenced_pasture` | 1 | A083 |
| 126 | その他の操作の種類 | `place_clay_on_unused_farmyard` | 1 | A040 |
| 127 | その他の操作の種類 | `place_field_on_round_space` | 1 | B018 |
| 128 | その他の操作の種類 | `place_food_on_card` | 1 | E022 |
| 129 | その他の操作の種類 | `place_food_on_future_rounds` | 1 | B157 |
| 130 | その他の操作の種類 | `place_harvested_on_card` | 1 | E134 |
| 131 | その他の操作の種類 | `place_resource_pairs_on_improvements` | 1 | C146 |
| 132 | その他の操作の種類 | `place_rewards_on_card` | 1 | A144 |
| 133 | その他の操作の種類 | `place_sheep_on_future_rounds` | 1 | B164 |
| 134 | その他の操作の種類 | `place_wood_from_supply_on_rooms` | 1 | C132 |
| 135 | その他の操作の種類 | `place_worker_on_accumulation_space` | 1 | C125 |
| 136 | その他の操作の種類 | `play_occupation_without_cost` | 1 | A097 |
| 137 | その他の操作の種類 | `play_via_major_improvement_only` | 1 | A010 |
| 138 | その他の操作の種類 | `rebuild_fences` | 1 | C001 |
| 139 | その他の操作の種類 | `recall_first_placed_person` | 1 | C022 |
| 140 | その他の操作の種類 | `reduce_sown_goods` | 1 | E017 |
| 141 | その他の操作の種類 | `remove_person_if_no_housing` | 1 | A127 |
| 142 | その他の操作の種類 | `remove_stables` | 1 | B149 |
| 143 | その他の操作の種類 | `require_empty_pasture` | 1 | E036 |
| 144 | その他の操作の種類 | `return_person_from_space` | 1 | E003 |
| 145 | その他の操作の種類 | `reuse_neighbor_used_space` | 1 | C150 |
| 146 | その他の操作の種類 | `reuse_second_person_space` | 1 | A130 |
| 147 | その他の操作の種類 | `substitute_reed_with_wood` | 1 | B145 |
| 148 | その他の操作の種類 | `take_all_goods_from_round_space` | 1 | A111 |
| 149 | その他の操作の種類 | `take_clay_from_space` | 1 | A040 |
| 150 | その他の操作の種類 | `take_field_from_round_space` | 1 | A019 |
| 151 | その他の操作の種類 | `take_from_other_accumulation` | 1 | A137 |
| 152 | その他の操作の種類 | `take_good_from_accumulation` | 1 | A082 |
| 153 | その他の操作の種類 | `take_vegetable_from_one_field` | 1 | A058 |
| 154 | その他の操作の種類 | `tax_space_use` | 1 | C051 |
| 155 | その他の操作の種類 | `use_action_space` | 1 | E129 |
| 156 | その他の操作の種類 | `use_action_space_even_if_occupied` | 1 | C129 |
| 157 | その他の操作の種類 | `use_cumulative_space_food` | 1 | B155 |
| 158 | その他の操作の種類 | `use_resource_from_card` | 1 | E123 |
| 159 | その他の操作の種類 | `use_two_spaces_one_person` | 1 | C023 |
| 160 | 条件判定 | `accumulation_exactly` | 1 | A107 |
| 161 | 条件判定 | `accumulation_has_at_least_3_of_non_wood_resource` | 1 | D143 |
| 162 | 条件判定 | `accumulation_space_has_exactly_one` | 1 | D138 |
| 163 | 条件判定 | `accumulation_space_name` | 1 | C039 |
| 164 | 条件判定 | `accumulation_space_unoccupied` | 1 | D142 |
| 165 | 条件判定 | `action_space_is` | 1 | E066 |
| 166 | 条件判定 | `action_space_is_animal_accumulation` | 1 | D165 |
| 167 | 条件判定 | `action_space_not_accumulating` | 1 | E129 |
| 168 | 条件判定 | `action_type` | 1 | D150 |
| 169 | 条件判定 | `all_accumulated_animals_accommodated` | 1 | A017 |
| 170 | 条件判定 | `all_other_players_have_unplaced_people` | 1 | E062 |
| 171 | 条件判定 | `all_other_players_more_family` | 1 | E014 |
| 172 | 条件判定 | `all_persons_placed` | 1 | E125 |
| 173 | 条件判定 | `animal_count_at_most` | 1 | E037 |
| 174 | 条件判定 | `animal_type_at_least_2_3_bred` | 1 | E133 |
| 175 | 条件判定 | `any_player_has_card` | 1 | B101 |
| 176 | 条件判定 | `board_wood_empty` | 1 | B139 |
| 177 | 条件判定 | `both_cumulative_spaces_used` | 1 | B158 |
| 178 | 条件判定 | `build_room_or_renovate` | 1 | B145 |
| 179 | 条件判定 | `cooking_conversion_goods` | 1 | C053 |
| 180 | 条件判定 | `cost_paid_with` | 1 | C040 |
| 181 | 条件判定 | `cultivated_fields_at_least` | 1 | C018 |
| 182 | 条件判定 | `current_round_lte` | 1 | E119 |
| 183 | 条件判定 | `exact_sheep_count` | 1 | C038 |
| 184 | 条件判定 | `family_size_lte` | 1 | B022 |
| 185 | 条件判定 | `farmyard_goods_placed` | 1 | B140 |
| 186 | 条件判定 | `farmyard_unused_became_used` | 1 | A073 |
| 187 | 条件判定 | `fenced_stable_count` | 1 | E033 |
| 188 | 条件判定 | `field_adjacent_to_pasture` | 1 | E071 |
| 189 | 条件判定 | `field_vegetable_stacked` | 1 | C057 |
| 190 | 条件判定 | `food_taken_in` | 1 | A146 |
| 191 | 条件判定 | `grain_converted_at_least` | 1 | E057 |
| 192 | 条件判定 | `harvest_number` | 1 | C124 |
| 193 | 条件判定 | `harvested_from` | 1 | C070 |
| 194 | 条件判定 | `harvested_last_vegetable` | 1 | E069 |
| 195 | 条件判定 | `harvested_last_wood` | 1 | E068 |
| 196 | 条件判定 | `harvested_this_card_at_least` | 1 | E072 |
| 197 | 条件判定 | `has_grain_field` | 1 | B032 |
| 198 | 条件判定 | `has_person_on_action_space` | 1 | E129 |
| 199 | 条件判定 | `has_pottery_or_upgrade` | 1 | B031 |
| 200 | 条件判定 | `has_sheep` | 1 | E084 |
| 201 | 条件判定 | `has_sheep_on_farm` | 1 | B104 |
| 202 | 条件判定 | `has_stone_in_stock` | 1 | B110 |
| 203 | 条件判定 | `house_has_exactly_2_rooms` | 1 | E092 |
| 204 | 条件判定 | `house_surrounded_by_4_fields` | 1 | E092 |
| 205 | 条件判定 | `house_type` | 1 | C123 |
| 206 | 条件判定 | `improvement_cost_includes` | 1 | E156 |
| 207 | 条件判定 | `improvement_is_baking` | 1 | C137 |
| 208 | 条件判定 | `is_action_space` | 1 | B094 |
| 209 | 条件判定 | `is_action_space_above_most_recent_round_space_card` | 1 | B120 |
| 210 | 条件判定 | `is_first_occupation` | 1 | E098 |
| 211 | 条件判定 | `is_most_recently_revealed_action_space` | 1 | B112 |
| 212 | 条件判定 | `max_score_categories_at_4` | 1 | E127 |
| 213 | 条件判定 | `most_pastures` | 1 | E136 |
| 214 | 条件判定 | `most_vegetables` | 1 | E135 |
| 215 | 条件判定 | `no_livestock` | 1 | B034 |
| 216 | 条件判定 | `no_unused_farm_spaces` | 1 | E093 |
| 217 | 条件判定 | `not_harvest_breeding` | 1 | E053 |
| 218 | 条件判定 | `not_renovation_from_wood` | 1 | B111 |
| 219 | 条件判定 | `not_stone_room` | 1 | B111 |
| 220 | 条件判定 | `occupation_played_after_this` | 1 | D152 |
| 221 | 条件判定 | `occupation_played_from_hand` | 1 | E163 |
| 222 | 条件判定 | `occupies_accumulation_space` | 1 | D142 |
| 223 | 条件判定 | `offspring_at_least` | 1 | E090 |
| 224 | 条件判定 | `only_owner_with_two_room_house` | 1 | B163 |
| 225 | 条件判定 | `other_of_pair_occupied` | 1 | C145 |
| 226 | 条件判定 | `own_placement_index_this_round` | 1 | A107 |
| 227 | 条件判定 | `owner_occupies_space_adjacent_to_used_space` | 1 | D165 |
| 228 | 条件判定 | `pasture_adjacent_to_house` | 1 | E011 |
| 229 | 条件判定 | `pastures_count` | 1 | C050 |
| 230 | 条件判定 | `pay_wood` | 1 | B109 |
| 231 | 条件判定 | `person_is_second_placed_this_round` | 1 | D150 |
| 232 | 条件判定 | `person_returned_from_fishing` | 1 | A035 |
| 233 | 条件判定 | `persons_returned_from_accumulation_at_least` | 1 | A100 |
| 234 | 条件判定 | `player_places_adjacent_field` | 1 | B159 |
| 235 | 条件判定 | `reed_taken_at_least` | 1 | A142 |
| 236 | 条件判定 | `renovation_to_stone_house` | 1 | C132 |
| 237 | 条件判定 | `resource_count_of_owner_at_least` | 1 | D129 |
| 238 | 条件判定 | `resource_in_hand` | 1 | B074 |
| 239 | 条件判定 | `resources_gained_in_work_phase_at_least` | 1 | A053 |
| 240 | 条件判定 | `right_neighbor_last_used` | 1 | C150 |
| 241 | 条件判定 | `rooms_built_at_once_at_least` | 1 | A014 |
| 242 | 条件判定 | `round_at_least` | 1 | B092 |
| 243 | 条件判定 | `round_in_range` | 1 | E129 |
| 244 | 条件判定 | `round_is_odd` | 1 | B096 |
| 245 | 条件判定 | `same_good_already_taken_this_work_phase` | 1 | A161 |
| 246 | 条件判定 | `sown_at_least_one_field` | 1 | E079 |
| 247 | 条件判定 | `space_is_animal_accumulation` | 1 | E116 |
| 248 | 条件判定 | `stable_number_built` | 1 | E114 |
| 249 | 条件判定 | `stables_at_least` | 1 | A167 |
| 250 | 条件判定 | `stables_built_on_own_turn` | 1 | A074 |
| 251 | 条件判定 | `stables_count` | 1 | C050 |
| 252 | 条件判定 | `stored_exact_wood` | 1 | B162 |
| 253 | 条件判定 | `takes_reed_or_stone_from_space` | 1 | E077 |
| 254 | 条件判定 | `unfenced_stable_without_animal` | 1 | E083 |
| 255 | 条件判定 | `unused_cumulative_space_goods_ge_5` | 1 | B161 |
| 256 | 条件判定 | `unused_farmyard_spaces_at_least` | 1 | A057 |
| 257 | 条件判定 | `user_is_not_owner` | 1 | E081 |
| 258 | 条件判定 | `vegetable_field_count` | 1 | B045 |
| 259 | 条件判定 | `vegetables_planted` | 1 | A079 |
| 260 | 条件判定 | `wood_rooms_built_at_least` | 1 | E049 |
| 261 | 条件判定 | `worker_ordinal` | 1 | E116 |
| 262 | 発動条件 | `accumulation_space_used` | 1 | C039 |
| 263 | 発動条件 | `after_animal_accommodation` | 1 | A017 |
| 264 | 発動条件 | `after_animal_acquisition` | 1 | E053 |
| 265 | 発動条件 | `after_brick_accumulation_used` | 1 | C036 |
| 266 | 発動条件 | `after_cooking_conversion` | 1 | C053 |
| 267 | 発動条件 | `after_event` | 1 | B145 |
| 268 | 発動条件 | `after_farmyard_space_used` | 1 | A040 |
| 269 | 発動条件 | `after_final_harvest` | 1 | D099 |
| 270 | 発動条件 | `after_harvest_vegetable_gain` | 1 | A059 |
| 271 | 発動条件 | `after_play_occupation` | 1 | E089 |
| 272 | 発動条件 | `after_stable_built` | 1 | C056 |
| 273 | 発動条件 | `after_stables_built` | 1 | A074 |
| 274 | 発動条件 | `after_upgrade_fireplace` | 1 | A041 |
| 275 | 発動条件 | `before_final_harvest` | 1 | D098 |
| 276 | 発動条件 | `before_harvest` | 1 | B165 |
| 277 | 発動条件 | `before_play_improvement` | 1 | B075 |
| 278 | 発動条件 | `breeding` | 1 | E090 |
| 279 | 発動条件 | `breeding_phase_start` | 1 | E083 |
| 280 | 発動条件 | `build_room` | 1 | B111 |
| 281 | 発動条件 | `check_card_becomes_room` | 1 | E085 |
| 282 | 発動条件 | `continuous` | 1 | B115 |
| 283 | 発動条件 | `convert_animal_to_food` | 1 | E085 |
| 284 | 発動条件 | `each_field_phase` | 1 | B039 |
| 285 | 発動条件 | `field_placed` | 1 | C037 |
| 286 | 発動条件 | `first_time_all_livestock_fed_from_accumulation` | 1 | B034 |
| 287 | 発動条件 | `first_turn_of_round` | 1 | E093 |
| 288 | 発動条件 | `game_end_scoring` | 1 | B100 |
| 289 | 発動条件 | `harvest_field` | 1 | C070 |
| 290 | 発動条件 | `major_improvement_built` | 1 | C043 |
| 291 | 発動条件 | `on_any_player_take_accumulation` | 1 | B079 |
| 292 | 発動条件 | `on_build_fence` | 1 | B030 |
| 293 | 発動条件 | `on_build_major_improvement` | 1 | E128 |
| 294 | 発動条件 | `on_build_room_or_play_improvement_or_renovate` | 1 | E123 |
| 295 | 発動条件 | `on_build_room_stable_fence` | 1 | B027 |
| 296 | 発動条件 | `on_build_stable` | 1 | B085 |
| 297 | 発動条件 | `on_card_played_or_built` | 1 | E122 |
| 298 | 発動条件 | `on_harvest` | 1 | D129 |
| 299 | 発動条件 | `on_use_day_laborer` | 1 | E059 |
| 300 | 発動条件 | `on_use_forest_accumulation` | 1 | B028 |
| 301 | 発動条件 | `on_use_grain_utilization` | 1 | E067 |
| 302 | 発動条件 | `on_use_lesson_and_major_improvement` | 1 | B029 |
| 303 | 発動条件 | `on_use_this_card` | 1 | E081 |
| 304 | 発動条件 | `on_use_wood_accumulation` | 1 | E015 |
| 305 | 発動条件 | `other_player_uses_grain_seeds` | 1 | E095 |
| 306 | 発動条件 | `pay_occupation_cost` | 1 | B155 |
| 307 | 発動条件 | `reed_bed_cumulative_space_receives_reed` | 1 | B116 |
| 308 | 発動条件 | `renovate` | 1 | B168 |
| 309 | 発動条件 | `round_1_work_phase_start` | 1 | E096 |
| 310 | 発動条件 | `setup_phase_end` | 1 | B110 |
| 311 | 発動条件 | `sow` | 1 | B115 |
| 312 | 発動条件 | `sow_action_declined` | 1 | A094 |
| 313 | 発動条件 | `store_from_cumulative_space` | 1 | B162 |
| 314 | 発動条件 | `unused_farm_space_used` | 1 | C048 |
| 315 | 発動条件 | `use_family_growth` | 1 | E092 |
| 316 | 発動条件 | `when_last_crop_removed_from_card` | 1 | E070 |

## 付録B: 1枚しかカードを持たない項目（235項目・語彙名とカードID）

1項目につきカードは1枚だけである。この235項目のうち60項目は、そのカードの唯一の不足語彙でもある（単独阻害）。

| 語彙 | カードID |
|---|---|
| `build_room`（原子操作） | E127 |
| `add_good_to_matching_fields`（その他の操作の種類） | A113 |
| `add_good_to_single_crop_type_fields`（その他の操作の種類） | A072 |
| `allow_family_member_to_act`（その他の操作の種類） | D092 |
| `award_most_rooms_bonus`（その他の操作の種類） | B136 |
| `bake_single_grain`（その他の操作の種類） | A061 |
| `become_vegetable_field`（その他の操作の種類） | C070 |
| `bonus_for_stored_wood`（その他の操作の種類） | B162 |
| `breed_animal`（その他の操作の種類） | A084 |
| `build_fences_now`（その他の操作の種類） | C016 |
| `build_stable_alternate_cost`（その他の操作の種類） | C056 |
| `buy_animal`（その他の操作の種類） | C009 |
| `buy_major_via_minor_action`（その他の操作の種類） | C027 |
| `buy_stone`（その他の操作の種類） | C143 |
| `capacity`（その他の操作の種類） | D086 |
| `combine_reed_bank_and_clay_pit`（その他の操作の種類） | A162 |
| `conditional_gain_after_use`（その他の操作の種類） | C058 |
| `cooking_double_food`（その他の操作の種類） | C062 |
| `disable_one_stable_pasture`（その他の操作の種類） | E033 |
| `discard_field_goods_plow_one`（その他の操作の種類） | C018 |
| `discard_field_grain`（その他の操作の種類） | E004 |
| `discount_cost`（その他の操作の種類） | D074 |
| `family_score_override`（その他の操作の種類） | E159 |
| `feeding_requirement_modifier`（その他の操作の種類） | E159 |
| `field_internal_exchange`（その他の操作の種類） | C069 |
| `forbid_renovation`（その他の操作の種類） | A010 |
| `free_breeding_if_room`（その他の操作の種類） | A165 |
| `free_outer_edge_fences`（その他の操作の種類） | E016 |
| `gain_animals_in_stabled_pastures`（その他の操作の種類） | B168 |
| `gain_from_common_stock`（その他の操作の種類） | B159 |
| `gain_from_other_supply`（その他の操作の種類） | A156 |
| `grant_action`（その他の操作の種類） | D087 |
| `grant_extra_person`（その他の操作の種類） | A022 |
| `grant_private_action_space`（その他の操作の種類） | E161 |
| `grant_public_action_space`（その他の操作の種類） | B042 |
| `grant_residence_slot`（その他の操作の種類） | D085 |
| `mark_round_space`（その他の操作の種類） | A022 |
| `move_card_animals_to_fields`（その他の操作の種類） | A148 |
| `move_field_good_to_supply`（その他の操作の種類） | A070 |
| `move_person_to_unoccupied_space_and_act`（その他の操作の種類） | E010 |
| `move_resource_pair_to_supply`（その他の操作の種類） | C146 |
| `newborn_food_requirement`（その他の操作の種類） | E030 |
| `pay_animal`（その他の操作の種類） | B157 |
| `place_animals_on_fenced_pasture`（その他の操作の種類） | A083 |
| `place_clay_on_unused_farmyard`（その他の操作の種類） | A040 |
| `place_field_on_round_space`（その他の操作の種類） | B018 |
| `place_food_on_card`（その他の操作の種類） | E022 |
| `place_food_on_future_rounds`（その他の操作の種類） | B157 |
| `place_harvested_on_card`（その他の操作の種類） | E134 |
| `place_resource_pairs_on_improvements`（その他の操作の種類） | C146 |
| `place_rewards_on_card`（その他の操作の種類） | A144 |
| `place_sheep_on_future_rounds`（その他の操作の種類） | B164 |
| `place_wood_from_supply_on_rooms`（その他の操作の種類） | C132 |
| `place_worker_on_accumulation_space`（その他の操作の種類） | C125 |
| `play_occupation_without_cost`（その他の操作の種類） | A097 |
| `play_via_major_improvement_only`（その他の操作の種類） | A010 |
| `rebuild_fences`（その他の操作の種類） | C001 |
| `recall_first_placed_person`（その他の操作の種類） | C022 |
| `reduce_sown_goods`（その他の操作の種類） | E017 |
| `remove_person_if_no_housing`（その他の操作の種類） | A127 |
| `remove_stables`（その他の操作の種類） | B149 |
| `require_empty_pasture`（その他の操作の種類） | E036 |
| `return_person_from_space`（その他の操作の種類） | E003 |
| `reuse_neighbor_used_space`（その他の操作の種類） | C150 |
| `reuse_second_person_space`（その他の操作の種類） | A130 |
| `substitute_reed_with_wood`（その他の操作の種類） | B145 |
| `take_all_goods_from_round_space`（その他の操作の種類） | A111 |
| `take_clay_from_space`（その他の操作の種類） | A040 |
| `take_field_from_round_space`（その他の操作の種類） | A019 |
| `take_from_other_accumulation`（その他の操作の種類） | A137 |
| `take_good_from_accumulation`（その他の操作の種類） | A082 |
| `take_vegetable_from_one_field`（その他の操作の種類） | A058 |
| `tax_space_use`（その他の操作の種類） | C051 |
| `use_action_space`（その他の操作の種類） | E129 |
| `use_action_space_even_if_occupied`（その他の操作の種類） | C129 |
| `use_cumulative_space_food`（その他の操作の種類） | B155 |
| `use_resource_from_card`（その他の操作の種類） | E123 |
| `use_two_spaces_one_person`（その他の操作の種類） | C023 |
| `accumulation_exactly`（条件判定） | A107 |
| `accumulation_has_at_least_3_of_non_wood_resource`（条件判定） | D143 |
| `accumulation_space_has_exactly_one`（条件判定） | D138 |
| `accumulation_space_name`（条件判定） | C039 |
| `accumulation_space_unoccupied`（条件判定） | D142 |
| `action_space_is`（条件判定） | E066 |
| `action_space_is_animal_accumulation`（条件判定） | D165 |
| `action_space_not_accumulating`（条件判定） | E129 |
| `action_type`（条件判定） | D150 |
| `all_accumulated_animals_accommodated`（条件判定） | A017 |
| `all_other_players_have_unplaced_people`（条件判定） | E062 |
| `all_other_players_more_family`（条件判定） | E014 |
| `all_persons_placed`（条件判定） | E125 |
| `animal_count_at_most`（条件判定） | E037 |
| `animal_type_at_least_2_3_bred`（条件判定） | E133 |
| `any_player_has_card`（条件判定） | B101 |
| `board_wood_empty`（条件判定） | B139 |
| `both_cumulative_spaces_used`（条件判定） | B158 |
| `build_room_or_renovate`（条件判定） | B145 |
| `cooking_conversion_goods`（条件判定） | C053 |
| `cost_paid_with`（条件判定） | C040 |
| `cultivated_fields_at_least`（条件判定） | C018 |
| `current_round_lte`（条件判定） | E119 |
| `exact_sheep_count`（条件判定） | C038 |
| `family_size_lte`（条件判定） | B022 |
| `farmyard_goods_placed`（条件判定） | B140 |
| `farmyard_unused_became_used`（条件判定） | A073 |
| `fenced_stable_count`（条件判定） | E033 |
| `field_adjacent_to_pasture`（条件判定） | E071 |
| `field_vegetable_stacked`（条件判定） | C057 |
| `food_taken_in`（条件判定） | A146 |
| `grain_converted_at_least`（条件判定） | E057 |
| `harvest_number`（条件判定） | C124 |
| `harvested_from`（条件判定） | C070 |
| `harvested_last_vegetable`（条件判定） | E069 |
| `harvested_last_wood`（条件判定） | E068 |
| `harvested_this_card_at_least`（条件判定） | E072 |
| `has_grain_field`（条件判定） | B032 |
| `has_person_on_action_space`（条件判定） | E129 |
| `has_pottery_or_upgrade`（条件判定） | B031 |
| `has_sheep`（条件判定） | E084 |
| `has_sheep_on_farm`（条件判定） | B104 |
| `has_stone_in_stock`（条件判定） | B110 |
| `house_has_exactly_2_rooms`（条件判定） | E092 |
| `house_surrounded_by_4_fields`（条件判定） | E092 |
| `house_type`（条件判定） | C123 |
| `improvement_cost_includes`（条件判定） | E156 |
| `improvement_is_baking`（条件判定） | C137 |
| `is_action_space`（条件判定） | B094 |
| `is_action_space_above_most_recent_round_space_card`（条件判定） | B120 |
| `is_first_occupation`（条件判定） | E098 |
| `is_most_recently_revealed_action_space`（条件判定） | B112 |
| `max_score_categories_at_4`（条件判定） | E127 |
| `most_pastures`（条件判定） | E136 |
| `most_vegetables`（条件判定） | E135 |
| `no_livestock`（条件判定） | B034 |
| `no_unused_farm_spaces`（条件判定） | E093 |
| `not_harvest_breeding`（条件判定） | E053 |
| `not_renovation_from_wood`（条件判定） | B111 |
| `not_stone_room`（条件判定） | B111 |
| `occupation_played_after_this`（条件判定） | D152 |
| `occupation_played_from_hand`（条件判定） | E163 |
| `occupies_accumulation_space`（条件判定） | D142 |
| `offspring_at_least`（条件判定） | E090 |
| `only_owner_with_two_room_house`（条件判定） | B163 |
| `other_of_pair_occupied`（条件判定） | C145 |
| `own_placement_index_this_round`（条件判定） | A107 |
| `owner_occupies_space_adjacent_to_used_space`（条件判定） | D165 |
| `pasture_adjacent_to_house`（条件判定） | E011 |
| `pastures_count`（条件判定） | C050 |
| `pay_wood`（条件判定） | B109 |
| `person_is_second_placed_this_round`（条件判定） | D150 |
| `person_returned_from_fishing`（条件判定） | A035 |
| `persons_returned_from_accumulation_at_least`（条件判定） | A100 |
| `player_places_adjacent_field`（条件判定） | B159 |
| `reed_taken_at_least`（条件判定） | A142 |
| `renovation_to_stone_house`（条件判定） | C132 |
| `resource_count_of_owner_at_least`（条件判定） | D129 |
| `resource_in_hand`（条件判定） | B074 |
| `resources_gained_in_work_phase_at_least`（条件判定） | A053 |
| `right_neighbor_last_used`（条件判定） | C150 |
| `rooms_built_at_once_at_least`（条件判定） | A014 |
| `round_at_least`（条件判定） | B092 |
| `round_in_range`（条件判定） | E129 |
| `round_is_odd`（条件判定） | B096 |
| `same_good_already_taken_this_work_phase`（条件判定） | A161 |
| `sown_at_least_one_field`（条件判定） | E079 |
| `space_is_animal_accumulation`（条件判定） | E116 |
| `stable_number_built`（条件判定） | E114 |
| `stables_at_least`（条件判定） | A167 |
| `stables_built_on_own_turn`（条件判定） | A074 |
| `stables_count`（条件判定） | C050 |
| `stored_exact_wood`（条件判定） | B162 |
| `takes_reed_or_stone_from_space`（条件判定） | E077 |
| `unfenced_stable_without_animal`（条件判定） | E083 |
| `unused_cumulative_space_goods_ge_5`（条件判定） | B161 |
| `unused_farmyard_spaces_at_least`（条件判定） | A057 |
| `user_is_not_owner`（条件判定） | E081 |
| `vegetable_field_count`（条件判定） | B045 |
| `vegetables_planted`（条件判定） | A079 |
| `wood_rooms_built_at_least`（条件判定） | E049 |
| `worker_ordinal`（条件判定） | E116 |
| `accumulation_space_used`（発動条件） | C039 |
| `after_animal_accommodation`（発動条件） | A017 |
| `after_animal_acquisition`（発動条件） | E053 |
| `after_brick_accumulation_used`（発動条件） | C036 |
| `after_cooking_conversion`（発動条件） | C053 |
| `after_event`（発動条件） | B145 |
| `after_farmyard_space_used`（発動条件） | A040 |
| `after_final_harvest`（発動条件） | D099 |
| `after_harvest_vegetable_gain`（発動条件） | A059 |
| `after_play_occupation`（発動条件） | E089 |
| `after_stable_built`（発動条件） | C056 |
| `after_stables_built`（発動条件） | A074 |
| `after_upgrade_fireplace`（発動条件） | A041 |
| `before_final_harvest`（発動条件） | D098 |
| `before_harvest`（発動条件） | B165 |
| `before_play_improvement`（発動条件） | B075 |
| `breeding`（発動条件） | E090 |
| `breeding_phase_start`（発動条件） | E083 |
| `build_room`（発動条件） | B111 |
| `check_card_becomes_room`（発動条件） | E085 |
| `continuous`（発動条件） | B115 |
| `convert_animal_to_food`（発動条件） | E085 |
| `each_field_phase`（発動条件） | B039 |
| `field_placed`（発動条件） | C037 |
| `first_time_all_livestock_fed_from_accumulation`（発動条件） | B034 |
| `first_turn_of_round`（発動条件） | E093 |
| `game_end_scoring`（発動条件） | B100 |
| `harvest_field`（発動条件） | C070 |
| `major_improvement_built`（発動条件） | C043 |
| `on_any_player_take_accumulation`（発動条件） | B079 |
| `on_build_fence`（発動条件） | B030 |
| `on_build_major_improvement`（発動条件） | E128 |
| `on_build_room_or_play_improvement_or_renovate`（発動条件） | E123 |
| `on_build_room_stable_fence`（発動条件） | B027 |
| `on_build_stable`（発動条件） | B085 |
| `on_card_played_or_built`（発動条件） | E122 |
| `on_harvest`（発動条件） | D129 |
| `on_use_day_laborer`（発動条件） | E059 |
| `on_use_forest_accumulation`（発動条件） | B028 |
| `on_use_grain_utilization`（発動条件） | E067 |
| `on_use_lesson_and_major_improvement`（発動条件） | B029 |
| `on_use_this_card`（発動条件） | E081 |
| `on_use_wood_accumulation`（発動条件） | E015 |
| `other_player_uses_grain_seeds`（発動条件） | E095 |
| `pay_occupation_cost`（発動条件） | B155 |
| `reed_bed_cumulative_space_receives_reed`（発動条件） | B116 |
| `renovate`（発動条件） | B168 |
| `round_1_work_phase_start`（発動条件） | E096 |
| `setup_phase_end`（発動条件） | B110 |
| `sow`（発動条件） | B115 |
| `sow_action_declined`（発動条件） | A094 |
| `store_from_cumulative_space`（発動条件） | B162 |
| `unused_farm_space_used`（発動条件） | C048 |
| `use_family_growth`（発動条件） | E092 |
| `when_last_crop_removed_from_card`（発動条件） | E070 |

## 付録C: 再現に使ったコマンドと前提

- Python 3（標準ライブラリのみ）。
- 実装済み判定: `scripts/analyze_card_unlocks.py` の `extract_implemented_card_ids(Path("src/cards"))`。
- 語彙の対応表: 同スクリプトの `SUPPORTED_TRIGGERS`（15）・`SUPPORTED_OPERATIONS`（7）・`SUPPORTED_PREDICATES`（40）・`SUPPORTED_OTHER_KINDS`（5）。
- オープンPRとの突き合わせ: `gh pr list --limit 300 --state open --json number,title,files` と `gh pr view <番号> --json files`。カードIDはPRの差分パス（`src/cards/*.rs`）・仕様JSONの変更・タイトルの文字列から抽出。
- 本稿の数値はコミット `8f8ca71` 時点。オープンPRは日々変わるため、「進行中PRの対象外」列は執筆時点のスナップショットである。
