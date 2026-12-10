# 全840枚の仕様の棚卸し（2026-12-09）

- 対象リポジトリは cueikusuta/agricola-re-ai（公開、プログラミング言語は Rust）。ルールの正本は『アグリコラ リバイズド』2016年改訂版です。
- この文書の目的は、全840枚のカードについて「仕様が確定しているか」「Rust で実装されているか」、実装されていないカードは「何が理由で止まっているか」を1枚ごとに記録し、集計と一覧を出すことです。本PRではカードの実装は行いません。文書の追加のみです。
- 数えた時点の基点は main のコミット `a1859af8` です。

## 1. 用語（初めて出てくる言葉には意味を添えます）

| 用語 | 意味 |
|---|---|
| 仕様JSON（しかくジェイソン） | カード1枚の効果を、機械が読み取れる形式で書いたデータファイルです。`data/bga-card-specs/<カードID>.json` にあります。実行時には読み込まれません。 |
| Rust | このリポジトリのプログラムを書いている言語です。 |
| 語彙（ごい） | エンジン（ゲームのルールを実行するプログラム）が解釈できる、効果の型のことです。カードの効果は、次の4種類の語の組み合わせで書かれます。 |
| 発動条件（trigger、トリガー） | 「いつ効果が起きるか」です。例: `on_play`（出したとき）、`round_start`（ラウンド開始時）、`after_worker_space`（アクションスペースを使った後）。 |
| 条件判定（predicate、プレディケート） | 「条件が成り立つか」です。例: `room_count`（部屋の数）、`occupation_count`（職業の数）。 |
| 原子操作（operation、オペレーション） | 「何をするか」です。例: `gain_resource`（資源を得る）、`exchange`（交換する）。 |
| その他の操作の種類（other.kind） | 原子操作が `other` のときに、その具体的な中身を指定する名前です。例: `choice`（選択）、`place_on_round_spaces`（ラウンドスペースへの配置）。 |
| 仕様の確認状態（review.status） | 仕様JSONに書かれた確認の進み具合です。`bga_checked` は BGA（Board Game Arena、オンラインで遊べるボードゲームのサービス）の情報で確認済み、`needs_resolution` は未解決の点が残っている、`partial` は一部だけ確認済み、を意味します。仕様JSONが無いカードは「仕様なし」と書きます。 |
| 実装済み | Rust の本番コード（テストコードとコメントを除く）に、そのカードの効果が書かれていることです。この文書では `scripts/analyze_card_unlocks.py` の `extract_implemented_card_ids` という関数と同じ数え方を使い、`src/cards` の本番コードにカードIDの文字列が現れるカードを実装済みとします。加えて、収穫処理 `src/harvest.rs` がカードIDで分岐して実装している3枚（D072・E058・E112）も実装済みに数えます。 |
| 不足している語彙 | 仕様JSONに書かれている発動条件・条件判定・原子操作・その他の操作の種類のうち、エンジンがまだ解釈できないものです。数え方は `scripts/analyze_card_unlocks.py` の `find_missing_vocabulary` という関数と同じです。 |
| 単独阻害（たんどくそがい） | その語彙1つだけが足りなくて実装できないカードのことです。 |
| 準備完了 | 仕様JSONがあり、効果が書かれていて、不足している語彙がゼロのカードです。「既存の語彙だけで実装できる」という意味であり、仕様の確認状態が未解決でもこの分類になることがあります。 |

「止まっている理由」の分類は次の順番で1枚に1つだけ付けます。上の分類に当てはまらなければ次の分類を見ます。

1. 実装済み（Rust の本番コードにある）
2. 仕様未作成（仕様JSONが無い）
3. 効果が未確定（仕様JSONの `effects` が `null`、つまり効果の内容がまだ書かれていない）
4. プレイ条件の語彙不足（効果は無いか書けているが、カードを出すときの前提条件だけが既存の語彙で書けていない）
5. 効果なし（仕様JSONの `effects` が空の配列で、効果が書かれていない）
6. 語彙不足（効果の中の発動条件・条件・操作のいずれかが既存の語彙で書けていない）
7. 準備完了（既存の語彙だけで実装できる）

## 2. 数え方（再現手順）

1. カード全体は A〜E のデッキ（山札）ごとに168枚、合計840枚です。台帳 `data/bga-card-base-ledger.csv` の840行が母集団です。
2. 実装済みの判定には、台帳と仕様JSONの `implementation_status`（実装の進み具合を記録した欄）は使いません。理由は、この欄が2026-12-07 の PR #548 で古い値に戻っており、実際のコードとずれているためです。代わりに、本番コードの実態で判定します（第1節の「実装済み」の定義）。
3. 不足している語彙は `find_missing_vocabulary` で数えます。この関数は、プレイ前提条件の条件判定、効果の発動条件、効果の条件判定、効果の原子操作、`operation: other` のときの `params.kind` を、既存の語彙の集合と突き合わせます。
4. 「止まっている理由」は第1節の順番で付けます。

再現用の読み取り専用コマンド（ファイルは書き換えません）は次のとおりです。

```bash
python3 scripts/analyze_card_unlocks.py   # 実装済み枚数と不足語彙の上位
python3 scripts/validate_bga_card_specs.py  # 仕様JSON全体の検査と集計
```

## 3. 集計結果

### 3.1 仕様の確認状態と実装の有無

仕様JSONは840枚中816枚にあり、無いカードは24枚です。確認状態の内訳は、`bga_checked` が504枚、`needs_resolution` が297枚、`partial` が15枚です。実装済みは262枚、未実装は578枚です。

| 仕様の確認状態（review.status） | 実装済み | 未実装 |
|---|---|---|
| bga_checked | 238 | 266 |
| needs_resolution | 9 | 288 |
| partial | 14 | 1 |
| 仕様なし | 1 | 23 |
| 合計 | 262 | 578 |

デッキごとの内訳は次のとおりです。

| デッキ | 実装済み | 未実装 | 仕様確認済み（bga_checked） |
|---|---|---|---|
| A | 70 | 98 | 156 |
| B | 63 | 105 | 131 |
| C | 51 | 117 | 86 |
| D | 41 | 127 | 55 |
| E | 37 | 131 | 76 |

### 3.2 記録欄と実際のコードのずれ

仕様JSONの `implementation_status` と実際のコードを比べると、ずれがあります。コード上は実装済みなのに仕様JSONが「未着手（not_started）」と書いているカードが103枚あります。逆に、コード上は未実装なのに仕様JSONが「実装済み」または「テスト済み」と書いているカードが1枚（A134）あります。このため本書では記録欄ではなくコードの実態で判定します。

### 3.3 未実装カード578枚の止まっている理由

| 止まっている理由 | 枚数 |
|---|---|
| 語彙不足 | 398 |
| 効果が未確定 | 69 |
| 準備完了 | 60 |
| 仕様未作成 | 23 |
| 効果なし | 16 |
| プレイ条件の語彙不足 | 12 |

デッキごとの内訳は次のとおりです。

| デッキ | 仕様未作成 | 効果が未確定 | プレイ条件の語彙不足 | 効果なし | 語彙不足 | 準備完了 |
|---|---|---|---|---|---|---|
| A | 0 | 4 | 1 | 0 | 76 | 17 |
| B | 0 | 1 | 6 | 0 | 91 | 7 |
| C | 13 | 6 | 4 | 16 | 61 | 17 |
| D | 0 | 43 | 0 | 0 | 76 | 8 |
| E | 10 | 15 | 1 | 0 | 94 | 11 |

未実装のうち「効果が未確定」は69枚で、すべて仕様の確認状態が `needs_resolution`（69枚中69枚）です。仕様JSON全体では `effects: null` は70枚あり、うち1枚（E141）は実装済みです。「効果なし」は未実装のうち16枚（C153〜C168）で、確認状態はすべて `needs_resolution` です。仕様JSON全体では `effects: []` は20枚あり、うち3枚（B036・C032・D037）は実装済みで、1枚（E029、`bga_checked`）はプレイ条件の語彙不足に分類されます。「プレイ条件の語彙不足」は、効果が書けていて効果側の語彙は足りているのに、カードを出すときの前提条件だけが既存の語彙で書けていないカードです。

### 3.4 不足している語彙のランキング

効果が書かれていて語彙不足で止まっている398枚について、不足している語彙は310項目、のべ686件です。1枚のカードが平均して1.72項目の語彙を必要としています。上位30項目を次に示します。

| 順位 | 種別 | 不足している語彙 | 止まっている枚数 | この語彙だけで止まる枚数 | うち仕様確認済み |
|---|---|---|---|---|---|
| 1 | other.kind | `<unspecified>` | 55 | 29 | 23 |
| 2 | other.kind | `place_on_round_spaces` | 41 | 22 | 31 |
| 3 | operation | `grant_action` | 35 | 7 | 28 |
| 4 | other.kind | `choice` | 31 | 19 | 16 |
| 5 | trigger | `round_end` | 19 | 3 | 14 |
| 6 | predicate | `other_player_only` | 13 | 3 | 8 |
| 7 | predicate | `round_in` | 12 | 0 | 10 |
| 8 | predicate | `round_space_has_placed_good` | 11 | 0 | 7 |
| 9 | operation | `plow_field` | 10 | 1 | 7 |
| 10 | predicate | `action_space_name` | 10 | 3 | 2 |
| 11 | trigger | `after_renovation` | 9 | 3 | 4 |
| 12 | trigger | `after_room_construction` | 8 | 3 | 6 |
| 13 | predicate | `round_space_has_marker` | 7 | 0 | 5 |
| 14 | predicate | `sow_unconditional` | 7 | 0 | 6 |
| 15 | trigger | `any_time` | 7 | 2 | 4 |
| 16 | other.kind | `substitute_cost` | 6 | 4 | 3 |
| 17 | trigger | `after_work_phase` | 6 | 1 | 3 |
| 18 | trigger | `before_worker_space` | 6 | 3 | 4 |
| 19 | other.kind | `stack_goods_on_card` | 5 | 0 | 3 |
| 20 | predicate | `worker_on_space` | 5 | 0 | 3 |
| 21 | trigger | `after_sow` | 5 | 1 | 5 |
| 22 | trigger | `before_bake_bread` | 5 | 2 | 2 |
| 23 | trigger | `before_sow` | 5 | 0 | 5 |
| 24 | operation | `renovate` | 4 | 2 | 3 |
| 25 | other.kind | `build_improvement` | 4 | 1 | 2 |
| 26 | predicate | `has_improvement` | 4 | 0 | 2 |
| 27 | predicate | `occupations_played_count` | 4 | 0 | 3 |
| 28 | predicate | `raw_text` | 4 | 2 | 0 |
| 29 | predicate | `round_number` | 4 | 0 | 2 |
| 30 | trigger | `after_field_gained` | 4 | 4 | 2 |

種別ごとの内訳は次のとおりです。

| 種別 | 項目数 | のべ件数 |
|---|---|---|
| trigger | 83 | 171 |
| predicate | 129 | 222 |
| operation | 4 | 50 |
| other.kind | 94 | 243 |

### 3.5 準備完了のカード

準備完了は60枚です。このうち仕様の確認状態が `bga_checked` のものは34枚で、`scripts/analyze_card_unlocks.py` の「既存語彙だけで実装できる」一覧（34枚）と一致します。一覧は次のとおりです。

A011、A030、A033、A034、A056、A108、A134、A136、A138、A147、A158、A159、A163、A164、B059、B070、B078、B084、B133、B148、C010、C011、C012、C030、C034、C061、C085、C086、C105、C114、D011、D108、E012、E082

残り26枚は、語彙は足りていますが仕様の確認状態が `needs_resolution` か `partial` のため、仕様の確定が先に必要です。

## 4. カード別の一覧（全840枚）

「不足している語彙」欄は、仕様JSONと既存の語彙の差を示します。実装済みのカードでこの欄に語彙が出ることがありますが、それは仕様JSONのほうが後から書かれた語彙を使っているためであり、実装の誤りではありません。

| カードID | 名前（日本語） | デッキ | 種類 | 仕様の確認状態 | 実装 | 止まっている理由 | 不足している語彙 |
|---|---|---|---|---|---|---|---|
| A001 | 雨除け | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A002 | 移動耕作 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| A003 | ペーパーナイフ | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:pick_random_from_hand |
| A004 | 幅木 | A | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:rooms_exceed_people |
| A005 | 粘土積み場 | A | 小進歩（minor improvement） | partial | 済 | 実装済み | - |
| A006 | 納屋 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:gain_matching_improvement |
| A007 | 園芸用ナイフ | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A008 | 食材かご | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A009 | 子供の動物市場 | A | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| A010 | 板張りの小屋 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:forbid_renovation; other.kind:play_via_major_improvement_only |
| A011 | ぬかるんだ畑 | A | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| A012 | 水飲み場 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A013 | 改築事業所 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:renovate |
| A014 | 大工の金槌 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:rooms_built_at_once_at_least; trigger:after_room_construction |
| A015 | 大工の手斧 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A016 | 踏み粘土 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:substitute_cost |
| A017 | 開墾鋤 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; predicate:all_accumulated_animals_accommodated; trigger:after_animal_accommodation |
| A018 | 車輪鋤 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field; predicate:first_person_of_round |
| A019 | 手押し鋤 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; other.kind:take_field_from_round_space; predicate:round_space_has_marker |
| A020 | 畝立て鋤 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field; predicate:round_at_most |
| A021 | 家族向け住宅 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; predicate:rooms_exceed_people |
| A022 | 電報 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:grant_extra_person; other.kind:mark_round_space; predicate:round_space_has_marker |
| A023 | 採石事業所 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| A024 | 脱穀板 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| A025 | 乳母車 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:use_first_space_of_work_phase |
| A026 | 寝室 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:ignore_occupation |
| A027 | 窯置き場 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:build_improvement; predicate:has_improvement |
| A028 | 森の学校 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:ignore_occupation; other.kind:substitute_cost |
| A029 | ビールベンチ | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:round_end |
| A030 | パン焼き天板 | A | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| A031 | 担保 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A032 | かいば桶 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A033 | 新しい土地 | A | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| A034 | 剪定ばさみ | A | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| A035 | 水泳教室 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:person_returned_from_fishing; trigger:round_end |
| A036 | ファサード彫刻 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A037 | 大枠のこぎり | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:after_renovation |
| A038 | 羊の毛布 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A039 | 礼拝所 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:other_player_only |
| A040 | 陶工の中庭 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_clay_on_unused_farmyard; other.kind:take_clay_from_space; trigger:after_farmyard_space_used |
| A041 | キッチンスライサー | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_upgrade_fireplace |
| A042 | 森の湖畔荘 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A043 | 堆肥 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; trigger:after_stable_construction |
| A044 | 池の小屋 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| A045 | 防火用貯水池 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; trigger:after_renovation |
| A046 | 蹄ナイフ | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| A047 | 格子垣 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| A048 | 削り馬 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_wood_gain |
| A049 | 営巣地 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A050 | ミルクがめ | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A051 | 流し網船 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A052 | 手投げ斧 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A053 | 陶器パイプ | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:resources_gained_in_work_phase_at_least; trigger:round_end |
| A054 | 信用貸し | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:round_end |
| A055 | 物置 | A | 小進歩（minor improvement） | partial | 未 | 準備完了 | - |
| A056 | かご | A | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| A057 | 搾乳施設 | A | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:unused_farmyard_spaces_at_least |
| A058 | アスパラガスナイフ | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:take_vegetable_from_one_field; predicate:round_in; trigger:round_end |
| A059 | じゃがいも畝立て機 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_harvest_vegetable_gain |
| A060 | 東洋かまど | A | 複合（multi type） | needs_resolution | 未 | 効果が未確定 | - |
| A061 | 箕 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:bake_single_grain |
| A062 | 樽詰ビール | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A063 | オランダ式風車 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:round_after_harvest |
| A064 | 大麦製粉機 | A | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| A065 | ペレット種子 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:sow_unconditional; trigger:before_sow |
| A066 | 餌皿 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A067 | 穀物スコップ | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A068 | アスパラガスの贈り物 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A069 | 大温室 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| A070 | 掘り取り機 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:move_field_good_to_supply; trigger:round_end |
| A071 | 掘り返しシャベル | A | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| A072 | 石灰肥料 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:add_good_to_single_crop_type_fields |
| A073 | 農業用肥料 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:farmyard_unused_became_used |
| A074 | 厩の木 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good; predicate:stables_built_on_own_turn; trigger:after_stables_built |
| A075 | 木挽水車 | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A076 | わら粘土 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:work_phase_start |
| A077 | 背負いかご | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A078 | カヌー | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A079 | 園芸用くわ | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:sow_unconditional; predicate:vegetables_planted; trigger:after_sow |
| A080 | 石ばさみ | A | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| A081 | 一時保管庫 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:move_all_goods_on_card_to_supply; other.kind:stack_goods_on_card; predicate:round_in |
| A082 | 労働証明書 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:take_good_from_accumulation |
| A083 | 羊飼いの杖 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_animals_on_fenced_pasture; predicate:new_pasture_created |
| A084 | 穀物飼料 | A | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:breed_animal; trigger:round_end |
| A085 | 家政婦 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A086 | 調教師 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| A087 | 修理屋 | A | 職業 | bga_checked | 済 | 実装済み | other.kind:allow_wood_to_stone_renovation |
| A088 | 生け垣管理人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A089 | 厩設計士 | A | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_marker |
| A090 | 鋤職人 | A | 職業 | bga_checked | 済 | 実装済み | operation:plow_field |
| A091 | 焼畑農家 | A | 職業 | bga_checked | 済 | 実装済み | operation:plow_field |
| A092 | 養父母 | A | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| A093 | ベッド造り | A | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; trigger:after_room_construction |
| A094 | 怠惰な種まき | A | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_unplaced_person; predicate:sow_unconditional; trigger:sow_action_declined |
| A095 | 釣り師 | A | 職業 | bga_checked | 済 | 実装済み | operation:grant_action; predicate:accumulation_at_most |
| A096 | 受注生産職人 | A | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; trigger:stone_accumulation_space_revealed |
| A097 | 新入生 | A | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:play_occupation_without_cost; trigger:before_bake_bread |
| A098 | 厩建築士 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A099 | 放牧人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A100 | 後見人 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:persons_returned_from_accumulation_at_least; trigger:round_end |
| A101 | 調理器具商 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A102 | 小売人 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:stack_goods_on_card; other.kind:take_top_good_from_card |
| A103 | 港の商人 | A | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| A104 | 木材収穫者 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A105 | 猫車押し | A | 職業 | bga_checked | 未 | 語彙不足 | trigger:after_field_gained |
| A106 | 液肥散布人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A107 | 待ち構え | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:accumulation_exactly; predicate:own_placement_index_this_round |
| A108 | キノコ探し | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A109 | 小商人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A110 | 仕立屋 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A111 | 壁装飾人 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; other.kind:take_all_goods_from_round_space; predicate:round_space_has_placed_good; trigger:after_room_construction |
| A112 | 大鎌使い | A | 職業 | bga_checked | 済 | 実装済み | - |
| A113 | 異端教師 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:add_good_to_matching_fields |
| A114 | 季節労働者 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| A115 | 森林官 | A | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| A116 | 木こり | A | 職業 | bga_checked | 済 | 実装済み | - |
| A117 | 木材調達人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A118 | 樹木庭師 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A119 | 薪集め | A | 職業 | bga_checked | 済 | 実装済み | - |
| A120 | レンガ大工 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good; trigger:after_renovation |
| A121 | レンガの刻印打ち | A | 職業 | bga_checked | 済 | 実装済み | - |
| A122 | 鍋パン作り | A | 職業 | bga_checked | 済 | 実装済み | - |
| A123 | 梁打ち | A | 職業 | bga_checked | 未 | 語彙不足 | trigger:after_room_construction |
| A124 | 石材研磨師 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:round_space_in; trigger:before_worker_space |
| A125 | 聖職者 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A126 | 熟練職人 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:round_in; trigger:before_worker_space |
| A127 | 間借り人 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:remove_person_if_no_housing; predicate:round_in; trigger:round_end |
| A128 | 岸辺の建築士 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:build_room_with_discount; predicate:other_player_only |
| A129 | 放浪者 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:use_other_space_with_same_person |
| A130 | ママっ子 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:reuse_second_person_space |
| A131 | 工芸指南 | A | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:has_improvement |
| A132 | 居酒屋の店主 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:other_player_only; predicate:sow_unconditional; trigger:before_sow |
| A133 | ほら吹き | A | 職業 | bga_checked | 済 | 実装済み | - |
| A134 | 満載畜産家 | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A135 | 家畜官 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A136 | 監督官 | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A137 | 川辺の羊飼い | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:take_from_other_accumulation |
| A138 | もり打ち | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A139 | 窪地のみはり | A | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action |
| A140 | ショベル運搬人 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A141 | カブ農家 | A | 職業 | bga_checked | 未 | 語彙不足 | trigger:round_end |
| A142 | 紐編み | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice; predicate:reed_taken_at_least |
| A143 | 石切り | A | 職業 | bga_checked | 済 | 実装済み | - |
| A144 | 係争物取り扱い人 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_rewards_on_card |
| A145 | 綱作り | A | 職業 | bga_checked | 済 | 実装済み | - |
| A146 | 倉庫管理係 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:food_taken_in |
| A147 | 家畜追い | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A148 | 綿羊飼い | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:move_card_animals_to_fields |
| A149 | 塗装美術家 | A | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| A150 | 舞台の裏方 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice; predicate:other_player_only |
| A151 | 吟遊楽人 | A | 職業 | bga_checked | 済 | 実装済み | other.kind:copy_unused_round_card_effect; predicate:round_space_in; predicate:round_space_unused |
| A152 | 夜学生 | A | 職業 | bga_checked | 済 | 実装済み | operation:grant_action; predicate:lessons_used_by_fewer_players |
| A153 | 豚持ち | A | 職業 | bga_checked | 済 | 実装済み | trigger:after_animal_acquisition |
| A154 | 主計官 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:other_player_only; predicate:sow_unconditional; trigger:before_sow |
| A155 | 奇術師 | A | 職業 | bga_checked | 済 | 実装済み | - |
| A156 | 買い付け人 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:gain_from_other_supply |
| A157 | ボヘミアン | A | 職業 | bga_checked | 済 | 実装済み | - |
| A158 | 台所の芸術家 | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A159 | 海の指物師 | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A160 | リュート奏者 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:other_player_only |
| A161 | 菜園の世話人 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:same_good_already_taken_this_work_phase |
| A162 | 森の監督者 | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:combine_reed_bank_and_clay_pit |
| A163 | 熟練建築家 | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A164 | 柴刈り | A | 職業 | bga_checked | 未 | 準備完了 | - |
| A165 | 猪飼い | A | 職業 | bga_checked | 未 | 語彙不足 | other.kind:free_breeding_if_room; predicate:round_in; trigger:round_end |
| A166 | 草干し | A | 職業 | bga_checked | 未 | 語彙不足 | trigger:harvest_end |
| A167 | 種畜買い付け人 | A | 職業 | bga_checked | 未 | 語彙不足 | predicate:stables_at_least; trigger:after_stable_construction |
| A168 | 動物訓練士 | A | 職業 | bga_checked | 済 | 実装済み | - |
| B001 | 裕福な生活 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| B002 | 小牧場 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B003 | 密造酒 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:pick_random_from_hand |
| B004 | 薪の山 | B | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| B005 | 経験の蓄積 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B006 | 採石場見学 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B007 | 賃金 | B | 小進歩（minor improvement） | partial | 済 | 実装済み | - |
| B008 | 露店 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B009 | むち | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:choice |
| B010 | 移動住宅 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B011 | 畝 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| B012 | 家畜収容所 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| B013 | 家具職人小屋 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B014 | 鷹の塔 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:round_lte |
| B015 | 工作台 | B | 小進歩（minor improvement） | partial | 済 | 実装済み | other.kind:<unspecified>; trigger:on_use_wood_accumulation |
| B016 | 解体ハンマー | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:after_renovation |
| B017 | 森林鋤 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| B018 | 草地鍬 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; other.kind:place_field_on_round_space; predicate:round_space_has_marker |
| B019 | 突き鋤 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_field_tiles_on_card; other.kind:plow_extra_from_card |
| B020 | 鎖状農具 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; other.kind:place_on_round_spaces; predicate:round_space_has_marker |
| B021 | 干し草小屋 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; other.kind:place_food_on_card; predicate:card_food_empty; trigger:after_grain_stored |
| B022 | 旅行靴 | B | 小進歩（minor improvement） | needs_resolution | 未 | プレイ条件の語彙不足 | predicate:family_size_lte |
| B023 | 最終章 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:round_lte |
| B024 | 投げ縄 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| B025 | パン焼き棒 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| B026 | 耕地の垣根 | B | 小進歩（minor improvement） | partial | 済 | 実装済み | other.kind:<unspecified>; trigger:on_use_grain_utilization |
| B027 | 工具箱 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; trigger:on_build_room_stable_fence |
| B028 | 林学教育 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; trigger:on_use_forest_accumulation |
| B029 | 料理教室 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | trigger:on_use_lesson_and_major_improvement |
| B030 | 棒杭柵 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; trigger:on_build_fence |
| B031 | 製陶所の敷地 | B | 小進歩（minor improvement） | needs_resolution | 未 | プレイ条件の語彙不足 | predicate:has_pottery_or_upgrade |
| B032 | 煮沸釜 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:has_grain_field; trigger:any_time |
| B033 | 暖炉 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:forbid_renovation |
| B034 | 特別な餌 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:no_livestock; trigger:first_time_all_livestock_fed_from_accumulation |
| B035 | 装蹄刀 | B | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| B036 | ガラスビン | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B037 | 大農場の称号 | B | 小進歩（minor improvement） | partial | 済 | 実装済み | - |
| B038 | 建設予定地 | B | 小進歩（minor improvement） | needs_resolution | 未 | プレイ条件の語彙不足 | predicate:round_lte |
| B039 | 機織り機 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:occupation_count_gte; trigger:each_field_phase |
| B040 | 醸造所の池 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:occupation_count_gte; trigger:on_use_fishing_or_reed_accumulation |
| B041 | ハウベルグ | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B042 | 森の宿屋 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:grant_public_action_space; predicate:round_in; predicate:space_is |
| B043 | 料理店 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B044 | ひな小屋 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B045 | イチゴ花壇 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:vegetable_field_count |
| B046 | 会館 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B047 | ニシン鍋 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B048 | 森の石 | B | 小進歩（minor improvement） | needs_resolution | 済 | 実装済み | other.kind:place_food_on_card |
| B049 | 天秤 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:improvements_equal_occupations |
| B050 | 撹乳器 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B051 | 採掘シャベル | B | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:round_in |
| B052 | 成育農場 | B | 小進歩（minor improvement） | needs_resolution | 未 | プレイ条件の語彙不足 | predicate:custom |
| B053 | 彫刻学科 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:choice; trigger:round_end |
| B054 | 肥料運搬車 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:sow_unconditional; trigger:after_sow |
| B055 | 整備保証 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_food_on_card; other.kind:restock_food_on_card; trigger:after_renovation |
| B056 | 小川 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:custom; predicate:worker_on_space |
| B057 | 食器洗い場 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B058 | 雑草掻き | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B059 | 食料箱 | B | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| B060 | 仕込み水 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_on_round_spaces |
| B061 | 三圃式農業 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B062 | フォーク型くわ | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B063 | 味見 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:before_worker_space |
| B064 | 水車の輪 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B065 | 小麦貯蔵庫 | B | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:custom |
| B066 | 荷車 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| B067 | 手押し台車 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:before_bake_bread |
| B068 | マメ畑 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| B069 | 陶工市 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B070 | 新規購入 | B | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| B071 | 収穫小屋 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:harvests_equal_occupations |
| B072 | 農業愛 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B073 | 贈り物かご | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B074 | 深い森 | B | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:resource_in_hand |
| B075 | 木工作業場 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:before_play_improvement |
| B076 | 天井 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B077 | 粘土層の窪地 | B | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| B078 | 葦の群生帯 | B | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| B079 | 荷揚げかご | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:on_any_player_take_accumulation |
| B080 | 硬磁器 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:any_time |
| B081 | 手引き車 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:work_phase_start |
| B082 | 資産価値 | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:harvest_end |
| B083 | 泥溜り | B | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B084 | どんぐりいっぱいのカゴ | B | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| B085 | 作手 | B | 職業 | bga_checked | 未 | 語彙不足 | trigger:on_build_stable |
| B086 | トリュフ探し | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B087 | 日雇い農夫 | B | 職業 | bga_checked | 済 | 実装済み | operation:grant_action; trigger:on_use_day_laborer |
| B088 | 成功者 | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; operation:renovate |
| B089 | 馬手 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B090 | 組合の鋤手 | B | 職業 | bga_checked | 済 | 実装済み | operation:plow_field; trigger:on_use_cultivation |
| B091 | 鋤手助手 | B | 職業 | bga_checked | 済 | 実装済み | operation:plow_field; trigger:on_use_day_laborer |
| B092 | 靴下編み | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:is_cumulative_space; predicate:round_at_least |
| B093 | 腹心の友 | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; other.kind:<unspecified> |
| B094 | 家畜警護 | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:is_action_space |
| B095 | レンガ積み職人 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B096 | 養樹園の指物師 | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; other.kind:<unspecified>; predicate:round_is_odd; predicate:wood_on_this_round_space |
| B097 | 学者 | B | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| B098 | 有機農業者 | B | 職業 | bga_checked | 済 | 実装済み | trigger:game_end |
| B099 | 家庭教師 | B | 職業 | bga_checked | 済 | 実装済み | trigger:game_end |
| B100 | 散らかし屋 | B | 職業 | bga_checked | 未 | 語彙不足 | trigger:game_end_scoring |
| B101 | 建具大工 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:any_player_has_card; trigger:harvest |
| B102 | 女性顧問 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B103 | 畑の取引人 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:declined_improvement; trigger:after_improvement_declined |
| B104 | 夢羊病者 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:has_sheep_on_farm; trigger:any_time |
| B105 | 箱造り | B | 職業 | bga_checked | 済 | 実装済み | - |
| B106 | 清廉潔白な人 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B107 | 召使 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B108 | かまど焚き | B | 職業 | bga_checked | 済 | 実装済み | operation:grant_action; predicate:is_cumulative_space |
| B109 | 紙すき | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:pay_wood; trigger:on_play_occupation |
| B110 | 路面舗装工 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:has_stone_in_stock; predicate:round_is; trigger:setup_phase_end |
| B111 | 純朴な人 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:not_renovation_from_wood; predicate:not_stone_room; predicate:room_type_is; trigger:build_room |
| B112 | サイロ番 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:is_most_recently_revealed_action_space |
| B113 | 苗床の管理人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| B114 | 子なし | B | 職業 | bga_checked | 済 | 実装済み | other.kind:<unspecified> |
| B115 | 板金工の親方 | B | 職業 | bga_checked | 未 | 語彙不足 | trigger:continuous; trigger:sow |
| B116 | 岸辺の林業者 | B | 職業 | bga_checked | 未 | 語彙不足 | trigger:reed_bed_cumulative_space_receives_reed |
| B117 | 情報屋 | B | 職業 | bga_checked | 済 | 実装済み | trigger:after_work_phase |
| B118 | 小作人 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B119 | 杣人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:wood_on_this_round_space |
| B120 | 掃除屋 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:is_action_space_above_most_recent_round_space_card |
| B121 | 地質学者 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B122 | 鉱物学者 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B123 | 屋根付け | B | 職業 | bga_checked | 済 | 実装済み | - |
| B124 | 整地人 | B | 職業 | needs_resolution | 未 | 語彙不足 | predicate:new_pasture_created |
| B125 | 借地農夫 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good |
| B126 | 大工 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B127 | 女たらし | B | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:round_in |
| B128 | 配管工 | B | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| B129 | 隣り合わせた人 | B | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:ignore_occupation |
| B130 | 汎農 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:use_other_space_with_same_person |
| B131 | 装備品揃え | B | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| B132 | 地主 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B133 | 村の農婦 | B | 職業 | bga_checked | 未 | 準備完了 | - |
| B134 | 名家録の編纂者 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:round_in; trigger:after_renovation |
| B135 | 栄養士 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B136 | 執事 | B | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:award_most_rooms_bonus |
| B137 | 卸売業者 | B | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:stack_goods_on_card; predicate:round_space_in |
| B138 | 森の守護者 | B | 職業 | needs_resolution | 未 | 語彙不足 | trigger:before_worker_space |
| B139 | 森林科学者 | B | 職業 | needs_resolution | 未 | 語彙不足 | predicate:board_wood_empty; predicate:round_in; trigger:round_end |
| B140 | 農場労働者 | B | 職業 | needs_resolution | 未 | 語彙不足 | predicate:farmyard_goods_placed; trigger:after_work_phase |
| B141 | 畑の世話人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice; other.kind:count_as_field |
| B142 | 八百屋 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B143 | 粘土守 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B144 | 坑夫 | B | 職業 | bga_checked | 済 | 実装済み | - |
| B145 | 柴結び | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:substitute_reed_with_wood; predicate:build_room_or_renovate; trigger:after_event |
| B146 | イリュージョニスト | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B147 | 緑衣の狩人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B148 | ペット仲買人 | B | 職業 | bga_checked | 未 | 準備完了 | - |
| B149 | 屋外飼育人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:remove_stables |
| B150 | 大規模農家 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B151 | 小百姓 | B | 職業 | bga_checked | 済 | 実装済み | other.kind:ignore_occupation |
| B152 | 駆け出し画家 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B153 | 寮長 | B | 職業 | bga_checked | 済 | 実装済み | other.kind:score_major_improvements; trigger:final_scoring |
| B154 | 羊持ち | B | 職業 | bga_checked | 済 | 実装済み | predicate:animal_count_less; trigger:after_animal_acquisition |
| B155 | Art Teacher(美術教師) | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:use_cumulative_space_food; trigger:pay_occupation_cost |
| B156 | 倉庫番 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B157 | 塩作り | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:pay_animal; other.kind:place_food_on_future_rounds; trigger:anytime |
| B158 | 森林地区管理 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:both_cumulative_spaces_used; trigger:end_of_work_phase |
| B159 | 農家の大将 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:gain_from_common_stock; predicate:player_places_adjacent_field; trigger:other_player_action |
| B160 | 飲み屋の亭主 | B | 職業 | bga_checked | 済 | 実装済み | predicate:all_cumulative_spaces_occupied; trigger:end_of_work_phase |
| B161 | 軟弱者 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:unused_cumulative_space_goods_ge_5; trigger:your_turn_in_work_phase |
| B162 | 伐採人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:bonus_for_stored_wood; predicate:stored_exact_wood; trigger:store_from_cumulative_space |
| B163 | 牧師 | B | 職業 | bga_checked | 未 | 語彙不足 | predicate:only_owner_with_two_room_house |
| B164 | 羊使い | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_sheep_on_future_rounds |
| B165 | 獲物調達人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice; trigger:before_harvest |
| B166 | 牛飼いの女 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B167 | 厩舎長 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:choice |
| B168 | 牧畜の達人 | B | 職業 | bga_checked | 未 | 語彙不足 | other.kind:gain_animals_in_stabled_pastures; trigger:renovate |
| C001 | オーバーホール | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:rebuild_fences |
| C002 | 厩 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C003 | 馬車旅行 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_unplaced_person |
| C004 | 筆記板 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C005 | 改修 | C | 小進歩（minor improvement） | partial | 済 | 実装済み | - |
| C006 | 石取り作業 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C007 | 刈り鋏 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:choice |
| C008 | 植物性肥料 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:add_good_to_single_good_fields |
| C009 | 自動水受け皿 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:buy_animal |
| C010 | 二段ベッド | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C011 | 動物園 | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C012 | Cattle Farm | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C013 | 木製スライドハンマー | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C014 | わら葺き屋根 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:ignore_cost |
| C015 | 猟師の囲い | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; trigger:before_worker_space |
| C016 | 畑の柵 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:build_fences_now |
| C017 | 新しい畑 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| C018 | 回転鋤 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:discard_field_goods_plow_one; predicate:cultivated_fields_at_least |
| C019 | 耕運鋤 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field; other.kind:stack_field_tiles_on_card |
| C020 | もぐら鋤 | C | 小進歩（minor improvement） | partial | 済 | 実装済み | operation:plow_field |
| C021 | 石の心臓 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:has_empty_room; trigger:stone_accumulation_space_revealed |
| C022 | 籠椅子 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:recall_first_placed_person |
| C023 | 雇用契約 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:use_two_spaces_one_person |
| C024 | 小麦畑のベッド | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| C025 | 蒸気機械 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| C026 | 脱穀棒 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| C027 | 建築設計図 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:buy_major_via_minor_action |
| C028 | 教師机 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| C029 | ビアテーブル | C | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:resource_count |
| C030 | 木骨の屋敷 | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C031 | 書斎 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C032 | 張出便所 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:max_cards_in_play_any_player |
| C033 | 緑化計画 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C034 | ナピアグラス培養機 | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C035 | ランタンの家 | C | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:occupations_played_count |
| C036 | 粘土地帯 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:occupations_played_count; trigger:after_brick_accumulation_used |
| C037 | 人工丘の集落 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:round_number; trigger:field_placed |
| C038 | キリスト教 | C | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:exact_sheep_count |
| C039 | アトリエボート | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:accumulation_space_name; predicate:occupations_played_count; trigger:accumulation_space_used |
| C040 | ズタ袋 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:cost_paid_with; predicate:occupations_played_count |
| C041 | 農産店 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:after_harvest_feeding |
| C042 | 激しい空腹 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:action_space_name; trigger:action_space_used |
| C043 | 農舎 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:major_improvement_built |
| C044 | 鶏小屋 | C | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| C045 | シチュー | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:action_space_name; trigger:action_space_used |
| C046 | マンドリン | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| C047 | 園芸用熊手 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C048 | 農園 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:occupations_played_count; trigger:unused_farm_space_used |
| C049 | ビール屋台 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:harvest_feeding_phase |
| C050 | 厩の庭 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:pastures_count; predicate:stables_count; trigger:any_time |
| C051 | 漁網 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:tax_space_use; predicate:other_player_only |
| C052 | 猟師の帽子 | C | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:has_improvement |
| C053 | 三つ足やかん | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:cooking_conversion_goods; trigger:after_cooking_conversion |
| C054 | 露店 | C | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| C055 | アトリエ | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C056 | 給餌柵 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:build_stable_alternate_cost; trigger:after_stable_built |
| C057 | 生野菜 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:field_vegetable_stacked |
| C058 | 木彫 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:conditional_gain_after_use |
| C059 | シュナップス蒸留所 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C060 | 陶工の小窯 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:build_improvement; predicate:has_improvement |
| C061 | ビールジョッキ | C | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| C062 | 調理場の拡張 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:cooking_double_food |
| C063 | クラフトビール醸造所 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C064 | 穀物蒸留酒製造所 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_on_round_spaces |
| C065 | 穀物倉庫 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| C066 | 永遠のライ麦畑 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C067 | ミネラルフィーダー | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C068 | 書棚 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C069 | 区画整理 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:field_internal_exchange; trigger:anytime |
| C070 | レタス畑 | C | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:become_vegetable_field; predicate:harvested_from; trigger:harvest_field |
| C071 | 液体肥料 | C | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| C072 | 収穫祭計画 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; other.kind:run_field_phase |
| C073 | 海藻肥料 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:round_in; predicate:round_number; predicate:sow_unconditional; trigger:after_sow |
| C074 | 私有林 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good |
| C075 | 薪 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; other.kind:take_goods_from_card; predicate:improvement_is_cooking; trigger:before_improvement_built |
| C076 | 木材荷車 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C077 | 粘土補給 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good |
| C078 | ヒキガエル | C | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| C079 | 石車 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good |
| C080 | 岩石地帯 | C | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_field_gained |
| C081 | 資源拠点 | C | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| C082 | よろず屋 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C083 | 若牛 | C | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| C084 | ライ麦飼料 | C | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| C085 | ねぐら作り | C | 職業 | bga_checked | 未 | 準備完了 | - |
| C086 | 家畜の餌係 | C | 職業 | bga_checked | 未 | 準備完了 | - |
| C087 | 左官屋 | C | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| C088 | 見習い大工 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C089 | 厩の親方 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C090 | 畑番 | C | 職業 | bga_checked | 済 | 実装済み | operation:plow_field |
| C091 | 耕作の英雄 | C | 職業 | bga_checked | 済 | 実装済み | predicate:first_person_of_round |
| C092 | 秋の母 | C | 職業 | partial | 済 | 実装済み | operation:grant_action; predicate:has_empty_room |
| C093 | 内地管理者 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C094 | 厩掃除人 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C095 | カゴ編み | C | 職業 | bga_checked | 未 | 語彙不足 | other.kind:build_improvement |
| C096 | 販売人 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C097 | 種子研究者 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C098 | サイコロ彫り | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C099 | ガーデンデザイナー | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C100 | 使用人頭 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C101 | 屋台の所有者 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C102 | 森林保護者 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C103 | 青果商 | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C104 | コレクター | C | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| C105 | かご運び | C | 職業 | bga_checked | 未 | 準備完了 | - |
| C106 | じゃがいも収穫者 | C | 職業 | bga_checked | 済 | 実装済み | predicate:harvested_from |
| C107 | パン職人 | C | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| C108 | 居候 | C | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| C109 | シュナップス蒸留者 | C | 職業 | needs_resolution | 未 | 準備完了 | - |
| C110 | 自家醸造師 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| C111 | 小動物飼育員 | C | 職業 | needs_resolution | 済 | 実装済み | predicate:raw_text |
| C112 | 脱穀者 | C | 職業 | bga_checked | 未 | 語彙不足 | trigger:before_worker_space |
| C113 | 冬場の管理人 | C | 職業 | bga_checked | 済 | 実装済み | - |
| C114 | 土壌科学者 | C | 職業 | bga_checked | 未 | 準備完了 | - |
| C115 | 種まき人 | C | 職業 | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; other.kind:take_goods_from_card; predicate:raw_text |
| C116 | 調度品職人 | C | 職業 | bga_checked | 済 | 実装済み | predicate:occupation_played_after_this |
| C117 | 補助作業員 | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:raw_text |
| C118 | 木材集め | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good |
| C119 | 熟練改築屋 | C | 職業 | bga_checked | 未 | 語彙不足 | trigger:after_renovation |
| C120 | 農作業従事者 | C | 職業 | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card |
| C121 | 陶土こね | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_used |
| C122 | レンガ貼り | C | 職業 | needs_resolution | 未 | 準備完了 | - |
| C123 | フリーメイソン | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:house_type |
| C124 | 石材輸入業者 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:pay_for_resource; predicate:harvest_number |
| C125 | 夜間労働者 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_worker_on_accumulation_space |
| C126 | 発掘者 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:pay_for_resource; predicate:action_space_used |
| C127 | 愛人 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:family_growth_without_room |
| C128 | 木の家増築士 | C | 職業 | needs_resolution | 未 | 準備完了 | - |
| C129 | 二人目の配偶者 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:family_growth_without_room; other.kind:use_action_space_even_if_occupied |
| C130 | 郊外指導者 | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_used |
| C131 | 個人教師 | C | 職業 | partial | 済 | 実装済み | other.kind:play_occupation_from_hand_free; predicate:action_space_occupied; predicate:action_space_used |
| C132 | こけら葺き職人 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_wood_from_supply_on_rooms; predicate:renovation_to_stone_house |
| C133 | 兵士 | C | 職業 | needs_resolution | 未 | 準備完了 | - |
| C134 | 牛の王子 | C | 職業 | needs_resolution | 未 | 準備完了 | - |
| C135 | 村長 | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:rounds_remaining |
| C136 | 牧場長 | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:rounds_remaining |
| C137 | 炭焼き | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:improvement_is_baking |
| C138 | 家畜餌やり | C | 職業 | bga_checked | 済 | 実装済み | other.kind:choice; trigger:on_use_day_laborer |
| C139 | 籠造りの妻 | C | 職業 | needs_resolution | 未 | 語彙不足 | trigger:any_time |
| C140 | 包装の達人 | C | 職業 | bga_checked | 済 | 実装済み | other.kind:substitute_action; trigger:on_use_minor_improvement_space |
| C141 | 羊の世話人 | C | 職業 | bga_checked | 済 | 実装済み | - |
| C142 | てき屋 | C | 職業 | bga_checked | 済 | 実装済み | - |
| C143 | 石買い付け人 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:buy_stone |
| C144 | 葦屋根の改装業者 | C | 職業 | bga_checked | 済 | 実装済み | predicate:other_player_only; trigger:after_renovation |
| C145 | 森林評論家 | C | 職業 | needs_resolution | 未 | 語彙不足 | predicate:other_of_pair_occupied |
| C146 | 工房の助手 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:move_resource_pair_to_supply; other.kind:place_resource_pairs_on_improvements; predicate:other_player_only; trigger:after_renovation |
| C147 | 牛の飼育士 | C | 職業 | bga_checked | 済 | 実装済み | - |
| C148 | 泥だらけの入居者 | C | 職業 | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; predicate:card_clay_at_least; predicate:is_cumulative_space; trigger:card_clay_reaches |
| C149 | 資材再生業者 | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:build_room_with_discount; predicate:other_player_only; predicate:room_type_is; trigger:after_renovation |
| C150 | オウムブリーダー | C | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:reuse_neighbor_used_space; predicate:right_neighbor_last_used; trigger:your_turn_in_work_phase |
| C151 | 種まきの指導者 | C | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:other_player_only |
| C152 | 人形使い | C | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:other_player_only |
| C153 | 原型製作者 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C154 | 双子の研究者 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C155 | 食料供給人 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C156 | 装蹄師 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C157 | 資源分析者 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C158 | 森林活動家 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C159 | 漁師の友人 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C160 | 先行騎手 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C161 | 芋掘り | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C162 | 森林所有者 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C163 | 素材運び | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C164 | 黒羊飼い | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C165 | 獲物捕り | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C166 | 牛使い | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C167 | 家畜買い取り人 | C | 職業 | needs_resolution | 未 | 効果なし | - |
| C168 | 動物捕り | C | 職業 | needs_resolution | 未 | 効果なし | - |
| D001 | ジグザグ鍬 | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:plow_field; predicate:raw_text |
| D002 | 住居計画 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| D003 | あぜの溝 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| D004 | 横挽きの木材 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D005 | 畑の粘土 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D006 | 珪化木 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:choice |
| D007 | 三つ又の矛 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:round_in |
| D008 | シダの胞子 | D | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| D009 | 獲物の交換 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D010 | コウノトリの巣 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:rooms_exceed_people; trigger:round_end |
| D011 | 芝生用肥料 | D | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| D012 | 搾乳所 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D013 | こて | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D014 | ハンマー破砕機 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D015 | レンガの柱 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_room_construction |
| D016 | 木製ホエイ桶 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:before_worker_space |
| D017 | ドリル鍬 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; predicate:sow_unconditional; trigger:before_sow |
| D018 | 蒸気鋤 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D019 | 粉砕鋤 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field |
| D020 | 折り返し鋤 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_field_tiles_on_card; other.kind:plow_extra_from_card |
| D021 | 男児希望 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:declined_improvement; predicate:has_empty_room; trigger:after_improvement_declined |
| D022 | 労働許可証 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:raw_text |
| D023 | 開拓者の魂 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D024 | 兄弟愛 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D025 | 魔女の踊り場 | D | 複合（multi type） | needs_resolution | 未 | 効果が未確定 | - |
| D026 | 大工の敷地 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D027 | 再教育 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D028 | 書き机 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action |
| D029 | 畜糞用くまで | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D030 | 職人地区 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D031 | 貯蔵部屋 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D032 | 木のくまで | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D033 | 避暑地の別荘 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:raw_text |
| D034 | 豪華な宿泊所 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D035 | 飼料部屋 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D036 | 品種登録 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:raw_text |
| D037 | 彫像 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:unplayed_rounds_exceed_unused_farmyard_spaces |
| D038 | 搾乳台 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D039 | トリュフスライサー | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D040 | 汚水溜め | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D041 | 馬力船 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D042 | 教育手当 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D043 | ウサギ小屋 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| D044 | 森の井戸 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D045 | 羊の井戸 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D046 | ペレット圧縮機 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D047 | 教会墓地 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| D048 | 市民のはりぼて | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D049 | 本棚 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D050 | 対外援助 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:forbid_round_spaces; predicate:round_at_most |
| D051 | アーチ道 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D052 | 麺棒 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:round_end |
| D053 | 茶屋 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D054 | マスの池 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:work_phase_start |
| D055 | 新しい市場 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D056 | 屠畜場 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D057 | 卸売市場 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| D058 | 種子散布機 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D059 | 掘り土窯 | D | 複合（multi type） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D060 | 大製陶所 | D | 複合（multi type） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D061 | わらのたわら | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D062 | ビールタップ | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:choice |
| D063 | 段地 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D064 | 焼き菓子教室 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D065 | 麦ふるい | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D066 | 陶磁器 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:before_bake_bread |
| D067 | 刈り取りフック | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | - |
| D068 | 小さなかご | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D069 | 小温室 | D | 小進歩（minor improvement） | needs_resolution | 未 | 効果が未確定 | predicate:custom |
| D070 | わら肥料 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:choice |
| D071 | 植え替え | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:choice; predicate:raw_text |
| D072 | 厩舎肥料 | D | 小進歩（minor improvement） | needs_resolution | 済 | 実装済み | - |
| D073 | 補給ボート | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D074 | 王家の木材 | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:discount_cost |
| D075 | 樹木畑 | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:count_as_field |
| D076 | 生活保護 | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:resource_count |
| D077 | 再生レンガ | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | trigger:after_renovation |
| D078 | 葦の池 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| D079 | 人参博物館 | D | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:round_in; trigger:round_end |
| D080 | レンガハンマー | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:raw_text |
| D081 | 屋根梯子 | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:after_renovation |
| D082 | 狩りの記念品 | D | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:substitute_cost |
| D083 | 残飯 | D | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| D084 | 飼料ペレット | D | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| D085 | 読書家 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:grant_residence_slot |
| D086 | 羊仲介者 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:capacity |
| D087 | 建築士 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:grant_action |
| D088 | 石臼職人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:substitute_cost |
| D089 | 厩番 | D | 職業 | needs_resolution | 未 | 準備完了 | - |
| D090 | 鋤鍛冶 | D | 職業 | partial | 済 | 実装済み | other.kind:choice |
| D091 | 鋤手 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; other.kind:move_all_goods_on_card_to_supply; other.kind:place_on_round_spaces; predicate:round_space_has_marker |
| D092 | 児童相談員 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:allow_family_member_to_act; predicate:has_empty_room; predicate:round_number |
| D093 | 羊調査員 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; trigger:after_work_phase |
| D094 | 恐妻家 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_unplaced_person; predicate:worker_on_space; trigger:after_room_construction |
| D095 | 現場監督 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:build_improvement; other.kind:substitute_cost |
| D096 | 家具調達人 | D | 職業 | needs_resolution | 未 | 語彙不足 | trigger:after_room_construction |
| D097 | 無心する学生 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D098 | 交渉使節 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:take_from_accumulations; trigger:before_final_harvest |
| D099 | 土器作り | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:stack_goods_on_card; predicate:round_number; trigger:after_final_harvest |
| D100 | 君主 | D | 職業 | needs_resolution | 済 | 実装済み | other.kind:gain_points_per_max_category |
| D101 | 菓子職人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D102 | 厩の見本作り | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; trigger:round_end |
| D103 | 運河の船頭 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D104 | 耕作者 | D | 職業 | needs_resolution | 未 | 語彙不足 | trigger:after_field_gained |
| D105 | 彫刻家 | D | 職業 | needs_resolution | 済 | 実装済み | - |
| D106 | ウイスキー蒸留者 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D107 | 釣鐘鋳造師 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; trigger:round_end |
| D108 | 石工 | D | 職業 | bga_checked | 未 | 準備完了 | - |
| D109 | 種まきの達人 | D | 職業 | bga_checked | 済 | 実装済み | - |
| D110 | 養魚家 | D | 職業 | needs_resolution | 未 | 準備完了 | - |
| D111 | 内装業者 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces; trigger:after_renovation |
| D112 | 若い農夫 | D | 職業 | bga_checked | 済 | 実装済み | operation:grant_action |
| D113 | 食料商人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D114 | 種商人 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D115 | 飼い葉の栽培人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| D116 | 樹木検査人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:move_all_goods_on_card_to_supply; trigger:stone_accumulation_space_revealed |
| D117 | 木の専門家 | D | 職業 | bga_checked | 未 | 語彙不足 | other.kind:substitute_cost |
| D118 | 唐変木 | D | 職業 | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; other.kind:take_top_good_from_card |
| D119 | 森の労役者 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; trigger:before_worker_space |
| D120 | 粘土配達人 | D | 職業 | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| D121 | 左官 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D122 | 粘土運搬人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D123 | 改築準備 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D124 | 密使 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D125 | 森林交易人 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D126 | 畑の耕作者 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D127 | 稼ぎ頭 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D128 | 建設の獅子 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D129 | 材木の名手 | D | 職業 | needs_resolution | 未 | 語彙不足 | operation:grant_action; predicate:resource_count_of_owner_at_least; trigger:on_harvest |
| D130 | 日曜大工 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D131 | 職人技術奨励者 | D | 職業 | bga_checked | 済 | 実装済み | other.kind:<unspecified> |
| D132 | 隠れ農夫 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D133 | ビール露店経営者 | D | 職業 | bga_checked | 済 | 実装済み | trigger:on_harvest_feeding |
| D134 | 牡蠣食べ | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D135 | 園芸事務長 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D136 | 家畜活動家 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| D137 | 交易教師 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_name |
| D138 | 動物好き | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:accumulation_space_has_exactly_one; predicate:action_space_name |
| D139 | 議長 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_name; trigger:on_other_player_action |
| D140 | 大口たたき | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:accumulation_resource_count_at_least; trigger:on_take_from_accumulation |
| D141 | 種屋 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_name |
| D142 | じゃがいも植え | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:accumulation_space_unoccupied; predicate:occupies_accumulation_space; trigger:end_of_work_phase |
| D143 | 木材裁断師 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:accumulation_has_at_least_3_of_non_wood_resource; trigger:on_take_from_accumulation |
| D144 | 水辺の労働者 | D | 職業 | bga_checked | 済 | 実装済み | predicate:action_space_used_by_owner_in; predicate:space_is_round_card_of_round |
| D145 | 屋根点検者 | D | 職業 | needs_resolution | 未 | 準備完了 | - |
| D146 | 荷物運搬人 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:accumulation_resource_count_at_least; trigger:on_take_from_accumulation |
| D147 | 罠づくり | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:action_space_name |
| D148 | 屋内飼育の専門家 | D | 職業 | needs_resolution | 未 | 準備完了 | - |
| D149 | 臨時労働者 | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_name; trigger:on_other_player_action |
| D150 | 信仰深い配偶者 | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:action_type; predicate:person_is_second_placed_this_round |
| D151 | スピンドクター | D | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:action_space_name |
| D152 | パトロン | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:occupation_played_after_this; trigger:on_play_occupation |
| D153 | 裕福な男 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D154 | 煙突掃除人 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D155 | 黒檀細工職人 | D | 職業 | bga_checked | 済 | 実装済み | trigger:on_harvest_feeding |
| D156 | 小売業者 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D157 | パーティー主催者 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D158 | マメな会計士 | D | 職業 | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; other.kind:take_goods_from_card; predicate:card_food_at_least; predicate:round_in |
| D159 | 葦売り | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D160 | 助産師 | D | 職業 | bga_checked | 済 | 実装済み | predicate:action_space_used_by_actor_in; predicate:actor_is_other_player; predicate:owner_action_ordinal_is_first_in_round |
| D161 | キャベツ買い | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D162 | レンガ焼き | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D163 | 旅する壁職人 | D | 職業 | bga_checked | 済 | 実装済み | predicate:actor_constructed_stone; predicate:actor_is_other_player; trigger:when_played |
| D164 | ペット育成人 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D165 | 猪追い | D | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_is_animal_accumulation; predicate:owner_occupies_space_adjacent_to_used_space |
| D166 | 厩の乳搾り | D | 職業 | bga_checked | 済 | 実装済み | predicate:stables_built_by_this_action_at_least; trigger:on_action_build_stable |
| D167 | 純血種の育成者 | D | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| D168 | 家畜の世話人 | D | 職業 | bga_checked | 済 | 実装済み | predicate:stable_ordinal_built_this_action; trigger:on_action_build_stable |
| E001 | 簡易納屋 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E002 | 改築資材 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:renovate |
| E003 | ティータイム | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:return_person_from_space; predicate:worker_on_space |
| E004 | 落雷 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:discard_field_grain |
| E005 | 夜の戦利品 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:take_from_accumulations |
| E006 | 再集計 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E007 | ライ麦パン | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E008 | 農産物直売所 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E009 | 物々交換所 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:choice |
| E010 | 麦わら帽子 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:move_person_to_unoccupied_space_and_act; predicate:round_in; predicate:worker_on_space; trigger:after_work_phase |
| E011 | ふれあい動物園 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:pasture_adjacent_to_house |
| E012 | 家畜の寝床 | E | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| E013 | 石の家改築 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action |
| E014 | 伐採のこぎり | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; predicate:all_other_players_more_family; trigger:any_time |
| E015 | 釘入れかご | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; trigger:on_use_wood_accumulation |
| E016 | 茨の垣根 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:free_outer_edge_fences |
| E017 | 地ならし鋤 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; other.kind:reduce_sown_goods; trigger:before_sow |
| E018 | 種子図鑑 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| E019 | 牛突き棒 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:plow_field |
| E020 | 鉄のくわ | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:plow_field; predicate:worker_on_space; trigger:after_work_phase |
| E021 | 羊皮の絨毯 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:ignore_occupation |
| E022 | ゲストルーム | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:grant_action; other.kind:place_food_on_card; trigger:round_end |
| E023 | 養蜂場 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; trigger:after_work_phase |
| E024 | 野心 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E025 | 豊作 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:run_field_phase |
| E026 | 日時計 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; predicate:round_in; trigger:after_work_phase |
| E027 | 貯金箱 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | operation:grant_action; other.kind:discard_food_from_card; other.kind:stack_goods_on_card; predicate:card_food_at_least; trigger:after_work_phase; trigger:any_time |
| E028 | しおり | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | operation:grant_action; other.kind:place_on_round_spaces; predicate:round_space_has_marker |
| E029 | 家宝 | E | 小進歩（minor improvement） | bga_checked | 未 | プレイ条件の語彙不足 | predicate:worker_on_space |
| E030 | 子供のおもちゃ | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:newborn_food_requirement |
| E031 | 室内装飾品 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_reed_for_point |
| E032 | 身廊 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E033 | ビーバーの巣 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:disable_one_stable_pasture; predicate:fenced_stable_count |
| E034 | 登記簿 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E035 | 人間不信 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | - |
| E036 | ハーブ園 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:require_empty_pasture |
| E037 | 牛の頭骨 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:animal_count_at_most |
| E038 | 釣竿集め | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:place_up_to_two_wood_on_card |
| E039 | 絵筆 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:choice |
| E040 | 蜂の彫像 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:stack_goods_on_card; other.kind:take_top_good_from_card |
| E041 | 泥水 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E042 | 水路 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E043 | 納屋の猫 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E044 | 飼料ビート | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E045 | 折りたたみはしご | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E046 | 睡蓮の池 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:place_on_round_spaces |
| E047 | 樹液採取器 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:place_on_round_spaces; predicate:round_space_has_placed_good; trigger:after_wood_gain |
| E048 | 町役場 | E | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| E049 | 両頭つるはし | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:wood_rooms_built_at_least; trigger:after_room_construction |
| E050 | 野草 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | trigger:after_sow |
| E051 | 鯨油 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:stack_goods_on_card; trigger:on_play_occupation |
| E052 | 小部屋 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:rooms_built_at_once_at_least; trigger:after_room_construction |
| E053 | ボアスピア | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:animal_is; predicate:not_harvest_breeding; trigger:after_animal_acquisition |
| E054 | 密輸品 | E | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| E055 | 石の堰 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:space_is; trigger:on_use_fishing_or_reed_accumulation |
| E056 | ローマ土器 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | predicate:own_placement_index_this_round |
| E057 | チーズフォンデュ | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:grain_converted_at_least |
| E058 | 昼どきのビール | E | 小進歩（minor improvement） | needs_resolution | 済 | 実装済み | other.kind:skip_field_and_breeding_for_food |
| E059 | 刃付き櫛 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | trigger:on_use_day_laborer |
| E060 | 軍手 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | trigger:pay_occupation_cost |
| E061 | 揚げ床 | E | 小進歩（minor improvement） | needs_resolution | 済 | 実装済み | - |
| E062 | 発酵生地 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:grant_action; predicate:all_other_players_have_unplaced_people; predicate:has_improvement; trigger:your_turn_in_work_phase |
| E063 | 鉄窯 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:grant_action; trigger:before_bake_bread |
| E064 | 簡易窯 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:grant_action; trigger:before_bake_bread |
| E065 | お布施袋 | E | 小進歩（minor improvement） | needs_resolution | 未 | 準備完了 | - |
| E066 | 穀物小屋 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:action_space_is; predicate:is_cumulative_space; trigger:other_player_action |
| E067 | 穀物袋 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:space_is; trigger:on_use_grain_utilization |
| E068 | サクランボ果樹園 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | predicate:field_is; predicate:harvested_last_wood |
| E069 | スイカ畑 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | operation:plow_field; predicate:field_is; predicate:harvested_last_vegetable |
| E070 | 輪作畑 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; trigger:when_last_crop_removed_from_card |
| E071 | 牛糞 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:field_adjacent_to_pasture; trigger:after_sow |
| E072 | アーティチョーク畑 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:harvested_this_card_at_least |
| E073 | 大鎌 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:<unspecified> |
| E074 | トネリコの木 | E | 小進歩（minor improvement） | bga_checked | 済 | 実装済み | other.kind:<unspecified>; predicate:cultivated_fields_at_least |
| E075 | 石斧 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| E076 | 材木の山 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| E077 | 根掘り鍬 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:takes_reed_or_stone_from_space |
| E078 | 手品 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| E079 | 土起こしシャベル | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:sown_at_least_one_field; trigger:after_sow |
| E080 | 石の庭 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified> |
| E081 | 錬金術師の研究室 | E | 小進歩（minor improvement） | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:user_is_not_owner; trigger:on_use_this_card |
| E082 | 不当利得 | E | 小進歩（minor improvement） | bga_checked | 未 | 準備完了 | - |
| E083 | 牧人の笛 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | predicate:unfenced_stable_without_animal; trigger:breeding_phase_start |
| E084 | ドリーの母 | E | 小進歩（minor improvement） | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:has_sheep; trigger:harvest_breeding |
| E085 | 皮なめし職人 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:animal_is; trigger:check_card_becomes_room; trigger:convert_animal_to_food |
| E086 | 檻作り | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; trigger:any_time |
| E087 | 改築名人 | E | 職業 | bga_checked | 済 | 実装済み | operation:renovate; predicate:round_is; trigger:end_of_work_phase |
| E088 | 柵作りの達人 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified> |
| E089 | 厩大工 | E | 職業 | bga_checked | 未 | 語彙不足 | predicate:occupation_count_is; trigger:after_play_occupation |
| E090 | 肥料収集家 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:offspring_at_least; trigger:breeding |
| E091 | 畑作り | E | 職業 | bga_checked | 済 | 実装済み | other.kind:<unspecified>; predicate:improvement_is; trigger:harvest_use_joinery; trigger:play_minor_improvement |
| E092 | 村医者 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:house_has_exactly_2_rooms; predicate:house_surrounded_by_4_fields; trigger:use_family_growth |
| E093 | 牽引役 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:no_unused_farm_spaces; trigger:first_turn_of_round |
| E094 | 預言者 | E | 職業 | bga_checked | 未 | 語彙不足 | operation:renovate; other.kind:<unspecified> |
| E095 | 製粉業者 | E | 職業 | bga_checked | 未 | 語彙不足 | operation:grant_action; other.kind:<unspecified>; trigger:other_player_uses_grain_seeds |
| E096 | 長老 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; trigger:round_1_work_phase_start |
| E097 | 受益者 | E | 職業 | bga_checked | 未 | 語彙不足 | other.kind:<unspecified>; predicate:occupation_count_is |
| E098 | 神童 | E | 職業 | bga_checked | 未 | 語彙不足 | predicate:is_first_occupation |
| E099 | 無関心な親 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E100 | 博物館の館長 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E101 | はみだし者 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E102 | 獲得者 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E103 | 狼 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E104 | スパイス商人 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E105 | 開拓者 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E106 | 急ぎの売り手 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E107 | 土地調査士 | E | 職業 | 仕様なし | 済 | 実装済み | - |
| E108 | ブラックベリー農家 | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E109 | 編みひも作り | E | 職業 | 仕様なし | 未 | 仕様未作成 | - |
| E110 | 歯医者 | E | 職業 | bga_checked | 済 | 実装済み | other.kind:place_goods_on_card |
| E111 | 世捨て人 | E | 職業 | needs_resolution | 済 | 実装済み | predicate:minor_improvement_count |
| E112 | 穀物泥棒 | E | 職業 | needs_resolution | 済 | 実装済み | other.kind:<unspecified>; predicate:harvesting_grain_field |
| E113 | 教母 | E | 職業 | bga_checked | 済 | 実装済み | - |
| E114 | 物置小屋作り | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:stable_number_built; trigger:after_stable_construction |
| E115 | 種の下僕 | E | 職業 | partial | 済 | 実装済み | operation:grant_action |
| E116 | もみの木切り | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:space_is_animal_accumulation; predicate:worker_ordinal |
| E117 | パイプ喫煙家 | E | 職業 | bga_checked | 済 | 実装済み | - |
| E118 | 薪切り | E | 職業 | bga_checked | 済 | 実装済み | - |
| E119 | 土地相続人 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:current_round_lte; predicate:round_is; predicate:round_space_has_placed_good |
| E120 | くず回収者 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:<unspecified>; predicate:round_space_has_placed_good |
| E121 | 丘の耕作者 | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:action_space_name |
| E122 | 小作農 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:on_card_played_or_built |
| E123 | 資材ためこみ屋 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:use_resource_from_card; trigger:on_build_room_or_play_improvement_or_renovate |
| E124 | 市長候補者 | E | 職業 | needs_resolution | 未 | 準備完了 | - |
| E125 | 遅れてきた旅人 | E | 職業 | needs_resolution | 未 | 語彙不足 | operation:grant_action; predicate:all_persons_placed; trigger:round_end |
| E126 | 収税官 | E | 職業 | needs_resolution | 未 | 準備完了 | - |
| E127 | 勤勉な農夫 | E | 職業 | needs_resolution | 未 | 語彙不足 | operation:build_room; predicate:max_score_categories_at_4 |
| E128 | 馬具屋 | E | 職業 | needs_resolution | 未 | 語彙不足 | operation:plow_field; trigger:on_build_major_improvement |
| E129 | 模倣者 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:use_action_space; predicate:action_space_not_accumulating; predicate:has_person_on_action_space; predicate:round_in_range |
| E130 | やり手 | E | 職業 | partial | 済 | 実装済み | other.kind:play_or_build_improvement; predicate:action_space_name |
| E131 | 市場長 | E | 職業 | partial | 済 | 実装済み | operation:move_card; predicate:action_space_name; predicate:last_person_of_round |
| E132 | 野菜愛好家 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:harvest |
| E133 | チャンピオンブリーダー | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:animal_type_at_least_2_3_bred; trigger:harvest_breeding |
| E134 | 総合農家 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:place_harvested_on_card; trigger:harvest |
| E135 | ピクルス作り | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:most_vegetables; predicate:pre_rounds_at_least; trigger:game_start |
| E136 | 畜産労働者 | E | 職業 | needs_resolution | 未 | 語彙不足 | operation:grant_action; predicate:most_pastures; predicate:pre_rounds_at_least; trigger:game_start |
| E137 | 亜麻農家 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E138 | 家畜の専門家 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E139 | ウサギ飼い | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E140 | 荷馬車の運転手 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E141 | 野菜販売人 | E | 職業 | partial | 済 | 実装済み | - |
| E142 | 密輸業者 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E143 | 炭鉱夫 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E144 | セールスマン | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E145 | 成金 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E146 | 転売人 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E147 | 家畜追い立て人 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E148 | 怠け者 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E149 | 真夜中の柵作り | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E150 | 石打ち | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E151 | 分娩看護師 | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E152 | バーゲンハンター | E | 職業 | needs_resolution | 未 | 効果が未確定 | - |
| E153 | 石の彫刻家 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:harvest |
| E154 | 辺境伯 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:after_renovation |
| E155 | 空想家 | E | 職業 | bga_checked | 済 | 実装済み | other.kind:forbid_family_growth; predicate:round_in |
| E156 | 粘土坑所有者 | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:improvement_cost_includes; predicate:other_player_only |
| E157 | 使用権利人 | E | 職業 | needs_resolution | 未 | 準備完了 | - |
| E158 | 石材保管人 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:after_work_phase |
| E159 | 老いた守銭奴 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:family_score_override; other.kind:feeding_requirement_modifier |
| E160 | 海藻集め | E | 職業 | needs_resolution | 未 | 語彙不足 | predicate:other_player_only |
| E161 | パン職人の長老 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:grant_private_action_space |
| E162 | 起業家 | E | 職業 | bga_checked | 済 | 実装済み | other.kind:choice |
| E163 | 女パトロン | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice; predicate:occupation_played_from_hand |
| E164 | 山の耕作者 | E | 職業 | needs_resolution | 未 | 語彙不足 | trigger:after_field_gained |
| E165 | 熟練猟師 | E | 職業 | needs_resolution | 未 | 準備完了 | - |
| E166 | 肉焼き名人 | E | 職業 | needs_resolution | 未 | 準備完了 | - |
| E167 | 酪農家 | E | 職業 | needs_resolution | 未 | 語彙不足 | other.kind:choice |
| E168 | 見習い調教師 | E | 職業 | needs_resolution | 未 | 準備完了 | - |

## 5. 付録

### 5.1 仕様JSONが無い24枚

C088、C089、C093、C094、C096、C097、C098、C099、C100、C101、C102、C103、C104、E099、E100、E101、E102、E103、E104、E105、E106、E107、E108、E109。このうち E107 は Rust で実装済みですが仕様JSONがありません。

### 5.2 効果が未確定（effects: null）の70枚と、効果なし（effects: []）の20枚

効果が未確定の未実装カード: A060、A071、A092、A103、B004、C071、C078、C081、C084、C087、C108、D013、D014、D018、D022、D023、D024、D025、D027、D029、D031、D033、D036、D039、D040、D041、D042、D044、D045、D046、D048、D049、D051、D053、D055、D056、D058、D059、D060、D064、D067、D068、D069、D106、D114、D153、D154、D156、D157、D159、D161、D162、D164、D167、E137、E138、E139、E140、E142、E143、E144、E145、E146、E147、E148、E149、E150、E151、E152

効果なし: C153、C154、C155、C156、C157、C158、C159、C160、C161、C162、C163、C164、C165、C166、C167、C168

プレイ条件の語彙不足: A057、B022、B031、B038、B051、B052、B074、C029、C035、C038、C052、E029
