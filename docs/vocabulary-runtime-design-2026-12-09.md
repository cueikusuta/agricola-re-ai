# 未実装カードの共通語彙 実行時設計案

- 対象リポジトリ: `cueikusuta/agricola-re-ai`（公開、Rust）。ルールの正本は『アグリコラ リバイズド』2016年改訂版。
- 基準コミット: `68a8864a`（`origin/main`）。
- 作成日: 2026-12-09。
- この文書の範囲: **設計案の文書化のみ**。カードの実装、`src/` の変更、仕様JSON（`data/bga-card-specs/`）の変更、台帳（`data/bga-card-base-ledger.csv`）の変更は行わない。

## 0. この文書の位置づけ

未実装カードの語彙不足については、すでに PR #922 が「不足している語彙の棚卸し（316項目・枚数順）」を出している。本PRはその棚卸しを置き換えるものではない。**PR #922 を入力データとして、実行時に必要になる共通機構の設計に進むもの**である。

したがって、本文では316項目の順位表を再掲しない。代わりに、315項目を**設計グループ**（同じ状態・操作・既存機構を共有するまとまり）に分け、グループごとに必要な状態、操作、既存機構との関係、設計案、未決事項を書く。付録Aには全315項目を設計グループ別に一度だけ並べ、各項目の対象カード枚数を添える。

数値が PR #922 と一致しないのは、#922 が `8f8ca71` を基準にしているのに対し、本稿が現在の `68a8864a` を基準に再計算しているためである。カードの実装が進んだ分、未実装カードも語彙項目も減っている。

### 0.1 「不足」の意味

本稿で「語彙が不足している」とは、`scripts/analyze_card_unlocks.py` の `find_missing_vocabulary(spec)` が、そのカードの仕様JSONに現れる `trigger`、`predicate`、`operation`、`other.kind` を、同スクリプトの `SUPPORTED_TRIGGERS`、`SUPPORTED_PREDICATES`、`SUPPORTED_OPERATIONS`、`SUPPORTED_OTHER_KINDS` と突き合わせた結果、一致しない項目を返した状態を指す。

これは**計画用の機械判定**であり、意味論的な実装可能性の証明ではない。

- 逆に、`SUPPORTED_*` に名前がある項目でも、実行時の意味が部分的にしか実装されていない場合がある（例: `spend_resource` は名前があるが、カード効果からの一般的な支払いを表す型は限定的である）。
- `effects: null`（未取得）や `effects: []`（効果なしの確認済み）のカードは、この315項目の判定対象外である。
- `review.status` が `bga_checked` でも、`needs_resolution` のカードは仕様の未解決点を持つ。語彙が揃うことと、実装してよいことは同義ではない。

### 0.2 母集団と件数

| 項目 | 件数 |
|---|---:|
| 仕様JSONがあるカード | 816 |
| 実装済みカード（`src/cards` の本番コード＋`src/harvest.rs` の3枚） | 262 |
| 未実装かつ仕様JSONがあるカード | 555 |
| そのうち `effects` が非空のカード | 469 |
| そのうち不足語彙が1つ以上あるカード | **409** |
| 不足語彙が0のカード | 60 |
| 設計対象の語彙項目 | **315** |
| カード×語彙項目の延べ件数 | **697** |
| 不足語彙が1つだけのカード（単独阻害） | **206** |
| 1枚のカードにしか現れない語彙項目 | **236** |

409枚の内訳は、`bga_checked` が231枚、`needs_resolution` が178枚である。不足語彙が1つのカードは206枚、2つは134枚、3つは53枚、4つは16枚である。

`effects` が `null` の未実装カードは69枚、`effects` が空配列の未実装カードは17枚ある。これらは語彙以前の仕様整備（効果文の取得・確認）が必要であり、本稿の315項目には含めていない。

### 0.3 用語

| 用語 | 意味 |
|---|---|
| 語彙（ごい） | エンジンが解釈できる効果・条件・操作の型の総体。 |
| 語彙項目 | 仕様JSONに現れる `(種別, 名前)` の組。例: `trigger:round_end`、`predicate:round_in`、`other.kind:choice`。 |
| 実行時語彙 | 語彙項目を、実際のゲーム状態の読み書きに結び付けるエンジン側の仕組み。 |
| 効果文 | カードに書かれた効果の要約。公式原文・画像はリポジトリに置かない。 |
| 仕様JSON | `data/bga-card-specs/<カードID>.json`。カード1枚の効果を語彙で記述した設計資料。実行時には読み込まれない。 |
| 述語（predicate） | 条件判定。例: ラウンドが4以上か、部屋が3つ以上か。 |
| 原子操作（operation） | 状態を1回だけ変化させる単位。例: 資源を1つ得る、畑を1つ耕す。 |
| 設計グループ | 本稿で、同じ状態・操作・既存機構を共有する語彙項目をまとめた単位。 |
| 単独阻害（たんどくそがい） | 不足語彙がその1項目だけのカード。その項目を足せば、少なくとも語彙の機械判定は通る。 |
| 中間表現（IR） | 仕様JSONの効果を、実行時に解釈できる型付きの木構造にしたもの。本稿では `EffectProgram` と呼ぶ。 |
| スナップショット | イベント発生前後の状態の写し。条件判定を「いつの状態で行うか」を固定するために使う。 |
| 決定（pending decision） | プレイヤーの選択待ちで処理を中断した状態。再開に必要な情報を保存する。 |
| 継続（continuation） | 中断した効果プログラムのどこから再開するかを示す位置。 |
| 公開状態 / 非公開状態 | 全プレイヤーが見られる状態 / 手札など見てはいけない状態。 |
| 状態ハッシュ | 保存・復元・ログ再演の一致を検査するためのハッシュ。 |
| 語彙レジストリ | 語彙項目と、その意味論・実装・テストを対応付ける一覧。 |

## 1. 結論

315項目は、315個の独立した機能ではない。大きく次の5つの機構と、語彙ではない仕様の未分類に集約できる。

| 機構 | 対応する設計グループ | 語彙項目数 | 対象カード |
|---|---|---:|---:|
| イベント（出来事）と発動タイミング | T1〜T5 | 83 | 169 |
| 条件式と数量の評価 | P1〜P5 | 132 | 187 |
| 状態を変更する原子操作 | O1〜O7＋4つの `operation` | 96 | 215 |
| 選択・支払い・中断再開 | O4、Q2、Q3、R2 | 14＋横断 | 51（O4） |
| カード・プレイヤー・履歴の状態 | O1、O5、R3、R4 | 25＋横断 | 65（O1とO5の和集合） |
| 仕様の未分類（語彙ではない） | P6、O8 | 2 | 63 |

対象カードの列は、その機構に属する語彙項目を持つカードの和集合であり、互いに重複する。合計は409にならない。

設計上の結論は次の5点である。

1. **`CardEffect` の列挙子を315個増やさない。** 現在の `CardEffect` はカードごとの型付き列挙子で、既存カードの互換性には強いが、組み合わせが増えると列挙子とディスパッチが爆発する。未実装カード向けには、`EventPattern`、`Expr`、`Step`、`Decision` の4つの中間表現（IR）を用意し、既存の `CardEffect` は互換アダプタとして残す。
2. **イベントを「いつ・誰が・何をしたか」の不変な事実として記録する。** 現在の `EventKind` は8種類で、`round_end`、`after_renovation`、`before_sow`、`any_time` などを表現できない。フェイズの前後、アクションスペースの使用前後、収穫の子フェイズを区別したイベント種別が必要である。
3. **条件は述語名の追加ではなく、式（`Expr`）と比較（`Cmp`）に正規化する。** `round_in`、`round_lte`、`round_at_least` は別々の述語ではなく、同じラウンド値に対する比較演算として表せる。数量の取得元（`CountSource`）を型で限定し、任意のJSON式を実行しない。
4. **操作は状態遷移のトランザクションとして実行する。** 資源の移動、建設、人物の配置、ラウンドスペースへの配置は、途中で失敗したら状態を巻き戻す。効果の途中で選択が必要になったら、`Decision` を保存して中断し、同じ `Step` から再開する。
5. **カード上の品物・マーカー・使用回数は、カードインスタンスの状態として持つ。** `PublicState.card_accumulations` はすでにあるが、読み書きの一般APIと、マーカー・使用回数・フラグを含む状態モデルが不足している。

### 1.1 最初に決めるべきこと

実装に入る前に、次の5点を決める必要がある。

1. 既存の `CardEffect` を残したままIRを併設するか、IRへ全面移行するか。
2. イベント履歴を公開状態に持つか、`PhaseTriggerData` のような一時コンテキストに留めるか。
3. カード上の品物を `card_accumulations` に統合するか、新しい `CardRuntimeState` に移すか。
4. 仕様JSONの `target`、`amount`、`cost`、`frequency` をどこまで拡張するか。
5. 最初の実装バッチを、イベント基盤（T1〜T5）と式基盤（P1〜P5）のどちらから始めるか。

## 2. 既存機構の棚卸し

### 2.1 現在のカード効果の表現

`src/cards/mod.rs` の `CardEffect` は、カードごとの効果を型付きの列挙子として持つ。`src/card_events.rs` の `resolve_phase` が、`EventKind` と `PhaseTriggerData` を使って、プレイ済みカードの効果を走査する。

この方式の長所は、各効果の意味がRustの型で検査され、既存カードの挙動が安定していることである。短所は、次のとおり。

- 効果の組み合わせごとに列挙子が必要で、315項目を足すと列挙子が過大になる。
- `EventKind` が8種類しかなく、フェイズの前後、収穫の子フェイズ、建設の種類、他者行動を区別できない。
- `PhaseTriggerData` は `space`、`improvement`、`baked`、`previous_player`、`used_spaces` など、その時点で必要だった一部の情報しか持たない。
- `PendingKind` が効果ごとの列挙子になっており、新しい選択肢を足すたびに型を増やす必要がある。

### 2.2 既存の状態

| 型・場所 | 現在の内容 | 本設計での扱い |
|---|---|---|
| `PublicState`（`src/model.rs`） | ラウンド、手番、使用済みスペース、公開ラウンドカード、累積資源、家畜累積、占有者、カード使用回数、`card_accumulations` | 拡張の中心。イベント履歴、マーカー、配置順を追加する候補。 |
| `Player`（`src/model.rs`） | 家族、家、供給、農場、牧場、柵、改善、プレイ済みカード、カード点、各種ボーナス | カード効果の主な読み書き先。変更はドメインサービス経由にする。 |
| `CardState`（`src/cards/mod.rs`） | 手札と未配布札のみ | カードインスタンス状態は持たない。`card_accumulations` が別にある。 |
| `Game.pending`（`src/model.rs`） | 選択待ちの `PendingDecision` | 汎用の決定型へ拡張する。 |
| `GameLog`（`src/model.rs`） | アクションログ | リプレイ用。効果のイベント履歴とは別に扱う。 |

`card_accumulations` は「プレイヤー→カードID→資源→枚数」の公開台帳（`BTreeMap`）で、カード上の資源を保存する場所としてはすでに存在し、状態ハッシュにも含まれている。ただし、本稿の調査範囲では、効果からこれを読み書きする汎用APIは確認できておらず、利用はカード個別のコードに閉じている。O1の設計は、この台帳を捨てるのではなく、読み書きのAPIと不変条件を足す方向にする。

### 2.3 既存のイベントと決定

| 型 | 現在の値・用途 | 不足していること |
|---|---|---|
| `EventKind`（`src/registry.rs`） | `WorkerPlaced`、`CardPlayed`、`RoundStart`、`Harvest`、`ClayConstruction`、`Bake`、`AfterHarvestComplete`、`ImprovementPlayed` の8種 | ラウンド終了、作業フェイズ終了、収穫の子フェイズ、建設の種類、他者行動、使用前後 |
| `PhaseTriggerData`（`src/card_events.rs`） | 使用スペース、購入改善、パン焼き有無、直前のプレイヤー、使用済みスペース、公開ラウンドカード | イベントの一意ID、対象プレイヤー、変更前後のスナップショット、発生順 |
| `PendingKind`（`src/pending.rs`） | 利得選択、支払い選択、井戸の遅延、同時発動順、動物配置、厩、畑、改善、パン焼き、改築後厩 | 汎用の選択肢、対象プレイヤー、継続位置、複数ステップの決定 |
| `PassiveRule`（`src/cards/mod.rs`） | 牧場容量、柵・改善・部屋の割引、住居容量など | パラメータ付きの一般則、条件付き常時効果 |
| `CardRequirement`（`src/cards/mod.rs`） | カードを出せる条件 | すべての述語を一般化した式 |

### 2.4 仕様JSON側の語彙

仕様JSONの `effects[]` は、`trigger`、`conditions[]`、`steps[]`、`optional`、`frequency`、`duration`、`snapshot`、`order`、`decision_owner` を持つ。`steps[].params` は自由なオブジェクトで、`amount` には整数・文字列・`{op, args}` 形式の式が混在する。

現行スキーマ `schemas/bga-card-spec.schema.json` の `expression` は `constant`、`resource_count`、`room_count` などの限定された `op` しか許さないが、実際の仕様JSONには `per`、`count`、`floor_div` などのより広い表現が現れる。**スキーマと実データの間にずれがある**ため、実行時IRを設計する前に、仕様側の式の語彙を確定する必要がある。

## 3. 設計の共通原則

### 3.1 イベントは不変の事実、トリガーはその上の条件

イベントは「ラウンド4の作業フェイズが終わった」「プレイヤー1が森に人物を置いた」のような、起きた事実を表す。トリガーは、イベントの種類とペイロードに対する条件である。

```text
Event { id, kind, round, phase, actor, payload, sequence }
Trigger { event_pattern, timing: Before | After | Interrupt, conditions: [Expr] }
```

- `id` は保存・再演のために安定した連番とする。
- `sequence` は同一フェイズ内の発生順を表す。同時発動の順序決定に使う。
- `Before` は「これから起きる」、`After` は「起きた後」、`Interrupt` は「置き換え・中断」を表す。
- イベントの発行は状態変更のコミット後に行い、失敗した操作のイベントを残さない。

### 3.2 条件は式と比較に正規化する

```text
Expr = Const(int) | Count(CountSource, Scope) | Ref(Path)
     | Add(Expr, Expr) | Sub(Expr, Expr) | Mul(Expr, Expr)
     | FloorDiv(Expr, Expr) | Min(Expr, Expr) | Max(Expr, Expr)
Cmp  = Eq | Ne | Lt | Le | Gt | Ge
Condition = Cmp(Expr, Expr) | And([Condition]) | Or([Condition]) | Not(Condition)
```

- `CountSource` は列挙型で、資源、部屋、家族、畑、牧場、厩、動物、職業、改善、カード、得点カテゴリ、ラウンド、収穫回数などに限定する。
- `Scope` は `Self`、`Left`、`Right`、`AllOther`、`Selected`、`Owner`、`Card` など。
- `Ref(Path)` はイベントのペイロード（使用したスペース、建設した部屋の数など）を参照する。任意のJSONパス評価はしない。
- 式は純粋関数として評価し、状態を変更しない。評価時のスナップショット（`before_event`、`after_event`、`live_state`）を明示する。

### 3.3 操作はトランザクション、決定は継続

```text
EffectProgram { trigger, steps: [Step], optional, frequency, duration, snapshot, order }
Step { op: Op, target: Target, args: Args, decision: Option<DecisionSpec> }
```

- `Step` は1つの原子操作。複数ステップは順に実行する。
- 途中で選択が必要なら `Decision` を作り、`(program_id, step_index)` を継続位置として保存する。
- 状態変更は「検証→適用→イベント発行」の順にし、失敗時はスナップショットへ巻き戻す。
- 同じ決定を二重に適用しないよう、`DecisionId` と適用済みフラグを持つ。

### 3.4 状態は公開・非公開を分ける

- プレイ済みカード、カード上の品物、マーカー、使用回数は公開状態に置く。
- 手札、山札、未公開のラウンドカード順は非公開状態に置く。
- 効果が非公開情報を参照する場合は、対象プレイヤーだけに見える決定を作る。
- 観測API（`Observation`）には公開状態だけを投影する。

### 3.5 互換性と再演

- 既存の `CardEffect` の直列化形式は変えない。IRは新しいカードにだけ使い、既存カードはアダプタで動かす。
- 新しい状態フィールドは `#[serde(default)]` と `skip_serializing_if` を付け、空のときに既存の保存形式と状態ハッシュを変えない。
- 状態ハッシュの計算対象を変える場合は `LOG_VERSION` を上げ、旧バージョンの再演テストを残す。
- イベントID・決定ID・乱数消費順は、保存・復元・再演で同一にする。

### 3.6 テスト契約

語彙項目ごとに、次の4層のテストを必須にする。

1. **式・述語の単体テスト**: 境界値、0、上限、所有者、スナップショット。
2. **操作の単体テスト**: 正常系、資源不足、容量不足、二重適用、巻き戻し。
3. **カード統合テスト**: 仕様JSONの1カードにつき1つ以上の固定テスト。
4. **保存・復元・再演テスト**: 決定待ちの途中で保存し、再開して同じ状態ハッシュになること。

## 4. 設計グループ別の設計案

以下、`対象カード` はそのグループの語彙項目を1つ以上持つ未実装カードの枚数（重複あり）、`単独阻害` はそのグループの語彙項目だけが不足しているカードの枚数である。

| ID | 設計グループ | 語彙数 | 対象カード | 単独阻害 | 主な語彙（枚数） | 代表カード |
|---|---|---:|---:|---:|---|---|
| T1 | ラウンド・フェイズ・ゲーム進行 | 11 | 39 | 7 | `trigger:round_end`（19枚）, `trigger:after_work_phase`（6枚）, `trigger:your_turn_in_work_phase`（3枚） | A029, A035, A053, A058, A070 |
| T2 | 収穫・畑・家畜・調理 | 25 | 45 | 12 | `trigger:after_sow`（5枚）, `trigger:before_bake_bread`（5枚）, `trigger:before_sow`（5枚） | A017, A059, A065, A079, A094 |
| T3 | アクションスペース使用・他者行動 | 22 | 36 | 8 | `trigger:before_worker_space`（6枚）, `trigger:on_take_from_accumulation`（3枚）, `trigger:stone_accumulation_space_revealed`（3枚） | A040, A048, A096, A124, A126 |
| T4 | 建設・カード使用・農場変化 | 22 | 41 | 11 | `trigger:after_renovation`（9枚）, `trigger:after_room_construction`（8枚）, `trigger:after_stable_construction`（3枚） | A014, A041, A043, A045, A074 |
| T5 | 任意タイミング・常時 | 3 | 10 | 2 | `trigger:any_time`（7枚）, `trigger:anytime`（2枚）, `trigger:continuous`（1枚） | B032, B080, B104, B115, B157 |
| P1 | 数量・ラウンド・比較 | 37 | 60 | 14 | `predicate:round_in`（13枚）, `predicate:occupations_played_count`（5枚）, `predicate:round_number`（4枚） | A014, A053, A057, A058, A081 |
| P2 | スペース・占有・累積 | 32 | 61 | 8 | `predicate:round_space_has_placed_good`（11枚）, `predicate:action_space_name`（10枚）, `predicate:round_space_has_marker`（7枚） | A019, A022, A074, A089, A107 |
| P3 | 農場・家・カードの性質 | 26 | 33 | 7 | `predicate:has_improvement`（5枚）, `predicate:has_empty_room`（3枚）, `predicate:animal_is`（2枚） | A004, A027, A131, B031, B032 |
| P4 | 直前の出来事・履歴 | 28 | 35 | 4 | `predicate:sow_unconditional`（7枚）, `predicate:declined_improvement`（2枚）, `predicate:new_pasture_created`（2枚） | A017, A035, A065, A073, A074 |
| P5 | 他者・順位・所有者 | 9 | 21 | 4 | `predicate:other_player_only`（13枚）, `predicate:all_other_players_have_unplaced_people`（1枚）, `predicate:all_other_players_more_family`（1枚） | A039, A128, A132, A150, A154 |
| P6 | 未解決条件 | 2 | 7 | 3 | `predicate:raw_text`（4枚）, `predicate:custom`（3枚） | B052, B056, B065, C117, D001 |
| O1 | 資源・カード上在庫の移動 | 17 | 21 | 5 | `other.kind:stack_goods_on_card`（5枚）, `other.kind:move_all_goods_on_card_to_supply`（3枚）, `other.kind:take_from_accumulations`（2枚） | A040, A070, A081, A082, A102 |
| O2 | 建設・農場・家畜 | 20 | 37 | 14 | `operation:plow_field`（10枚）, `operation:renovate`（4枚）, `other.kind:build_improvement`（4枚） | A013, A017, A027, A083, A084 |
| O3 | アクション付与・人物配置 | 23 | 60 | 18 | `operation:grant_action`（35枚）, `other.kind:place_unplaced_person`（3枚）, `other.kind:use_other_space_with_same_person`（2枚） | A022, A073, A093, A094, A096 |
| O4 | 選択・支払い・コスト変更 | 14 | 51 | 29 | `other.kind:choice`（31枚）, `other.kind:substitute_cost`（6枚）, `other.kind:ignore_occupation`（3枚） | A010, A016, A028, A086, A097 |
| O5 | ラウンドスペースへの配置・回収 | 8 | 46 | 23 | `other.kind:place_on_round_spaces`（41枚）, `other.kind:mark_round_space`（1枚）, `other.kind:place_field_on_round_space`（1枚） | A019, A022, A040, A043, A044 |
| O6 | 畑・収穫物の直接操作 | 12 | 13 | 7 | `other.kind:count_as_field`（2枚）, `other.kind:add_good_to_matching_fields`（1枚）, `other.kind:add_good_to_single_crop_type_fields`（1枚） | A058, A061, A072, A113, A148 |
| O7 | 得点 | 2 | 2 | 1 | `other.kind:award_most_rooms_bonus`（1枚）, `other.kind:family_score_override`（1枚） | B136, E159 |
| O8 | 未分類・制約 | 2 | 56 | 29 | `other.kind:<unspecified>`（55枚）, `other.kind:forbid_renovation`（1枚） | A010, B011, B012, B014, B023 |

### T1. ラウンド・フェイズ・ゲーム進行

- 対象カード: 39枚 / 語彙: 11 / 単独阻害: 7。
- 主な語彙: `trigger:round_end`（19枚）、`trigger:after_work_phase`（6枚）、`trigger:your_turn_in_work_phase`（3枚）、`trigger:work_phase_start`（2枚）、`trigger:game_start`（2枚）。

**必要な状態**: 現在のフェイズ（準備、作業、収穫、給餌、繁殖、終了）、ラウンド番号、手番プレイヤー、開始プレイヤー、作業量、ゲーム終了フラグ。

**必要な操作**: 状態変更ではなく、フェイズ遷移のイベント発行。ラウンド終了時、作業フェイズ終了時、ゲーム開始時、ゲーム終了時、手番開始・終了時。

**既存の仕組みとの関係**: `EventKind::RoundStart`、`Harvest`、`AfterHarvestComplete` と、エンジンのフェイズループがある。`round_end` と `after_work_phase` は `EventKind` にない。

**設計案**: `GamePhase` を明示的な列挙型にし、`PhaseTransition` イベントを発行する。ラウンド終了は「収穫前」と「収穫後」のどちらかを仕様で固定する。`after_work_phase` は作業フェイズの最後の人物が戻った後、収穫の前に行う。`your_turn_in_work_phase` は手番開始イベントとして、`actor` と `round` を持たせる。

**未決事項**: `round_end` が収穫の前か後か。開始プレイヤーの交代をイベントに含めるか。最終ラウンドの `round_end` と `game_end` の順序。

### T2. 収穫・畑・家畜・調理

- 対象カード: 45枚 / 語彙: 25 / 単独阻害: 12。
- 主な語彙: `trigger:before_sow`（5枚）、`trigger:before_bake_bread`（5枚）、`trigger:after_sow`（5枚）、`trigger:harvest`（4枚）、`trigger:harvest_breeding`（2枚）。

**必要な状態**: 畑の作物、家畜の配置、収穫の子フェイズ、パン焼きの有無、食料変換の内容、収穫前後のスナップショット。

**必要な操作**: トリガーの発行のみ。畑・家畜の変更はO2/O6、食料変換はO4が担う。

**既存の仕組みとの関係**: `EventKind::Harvest`、`Bake`、`AfterHarvestComplete`、`harvest.rs`、`HarvestFieldRule`、`PhaseTriggerData.baked` / `previous_player` がある。畑フェイズ・給餌・繁殖の開始/終了はイベント化されていない。

**設計案**: 収穫を `FieldPhaseStarted`、`FieldPhaseEnded`、`FeedingStarted`、`FeedingEnded`、`BreedingStarted`、`BreedingEnded`、`HarvestEnded` に分割する。`before_sow` / `after_sow` は種まきアクションの前後に出し、収穫の畑フェイズとは別にする。`before_bake_bread` はパン焼きアクションの直前、`harvest` は畑フェイズの直前とする。

**未決事項**: 「収穫の前」が畑フェイズの前か、給餌の前か。最終収穫の特別扱い。家畜の収容と繁殖の順序。

### T3. アクションスペース使用・他者行動

- 対象カード: 36枚 / 語彙: 22 / 単独阻害: 8。
- 主な語彙: `trigger:before_worker_space`（6枚）、`trigger:stone_accumulation_space_revealed`（3枚）、`trigger:on_take_from_accumulation`（3枚）、`trigger:other_player_action`（2枚）。

**必要な状態**: 使用したスペース、行為者、カード所有者、使用前後の占有者、使用済みか、累積資源、公開ラウンドカード、人物の種類（通常・追加）。

**必要な操作**: 人物の配置・移動・返却、アクションの付与。状態変更はO3が担う。

**既存の仕組みとの関係**: `EventKind::WorkerPlaced`、`DispatchContext.space` / `actor` / `beneficiary`、`PublicState.space_occupants` / `space_occupant_owner` / `used`、A025/A026の「他のプレイヤーが1人で使っている」判定がある。

**設計案**: `WorkerPlacementEvent` に `space`、`actor`、`occupants_before`、`occupants_after`、`is_extra`、`source` を持たせる。`before_worker_space` は配置前、`on_use` は配置後、`on_take_from_accumulation` は累積資源の取得時、`other_player_action` は行為者が所有者と異なる場合に発火する。`action_space_used` は「このラウンドで誰かが使った」の履歴を参照する。

**未決事項**: 配置前のイベントで配置を拒否できるか。追加人物と通常人物でイベントを分けるか。使用済みスペースの再使用を許すカードの優先順位。

### T4. 建設・カード使用・農場変化

- 対象カード: 41枚 / 語彙: 22 / 単独阻害: 11。
- 主な語彙: `trigger:after_renovation`（9枚）、`trigger:after_room_construction`（8枚）、`trigger:after_stable_construction`（3枚）、`trigger:on_play_occupation`（2枚）。

**必要な状態**: 建設の種類（部屋・厩・柵・改築）、建設前後の家の材質、部屋数、厩の位置、支払ったコスト、プレイしたカード、改善の種類。

**必要な操作**: 建設・改築・カードプレイのイベント発行。状態変更はO2が担う。

**既存の仕組みとの関係**: `EventKind::CardPlayed`、`ClayConstruction`、`ImprovementPlayed`、`PhaseTriggerData.improvement` / `previous_player` がある。`after_renovation` と `after_room_construction` は `ClayConstruction` に混在している。

**設計案**: `BuildEvent` を `RoomBuilt`、`StableBuilt`、`FenceBuilt`、`Renovated`、`ImprovementPlayed`、`OccupationPlayed` に分ける。各部屋・各厩ごとに1イベントを出し、同時建設か一括建設かを `batch_id` で区別する。`after_renovation` は改築1回につき1イベントとし、部屋数や材質の変更前後を持たせる。

**未決事項**: 部屋と改築を同時に行うアクションの順序。無料建設を「建設」に含めるか。改善購入と職業プレイの同時発動の順序。

### T5. 任意タイミング・常時

- 対象カード: 10枚 / 語彙: 3 / 単独阻害: 2。
- 主な語彙: `trigger:any_time`（7枚）、`trigger:anytime`（2枚）、`trigger:continuous`（1枚）。

**必要な状態**: フリーアクションの実行可能ウィンドウ、常時効果の適用条件、1回制限の使用履歴。

**必要な操作**: フリーアクションの列挙・実行、常時補正の登録・解除。

**既存の仕組みとの関係**: 設計原則7のフリーアクション構想と、`PassiveRule` の常時補正がある。`any_time` を `EventKind` に足すのは誤りで、イベントではない。

**設計案**: `Timing::AnyTime` をフリーアクションの合法性判定として実装し、`ContinuousEffect` を常時補正のレジストリとして分ける。`any_time` は「自分の手番でなくてもよい」の意味か、「自分の手番の間のいつでも」の意味かをカードごとに確定する。フリーアクションはAI・UIが列挙できる形にし、無限ループを防ぐため1回の決定ごとに使用回数を記録する。

**未決事項**: 他者の手番中の割り込みを許すか。1ラウンド・1ゲームの回数制限。常時効果の適用順序。

### P1. 数量・ラウンド・比較

- 対象カード: 60枚 / 語彙: 37 / 単独阻害: 14。
- 主な語彙: `predicate:round_in`（13枚）、`predicate:occupations_played_count`（5枚）、`predicate:round_number`（4枚）、`predicate:round_lte`（3枚）。

**必要な状態**: ラウンド、収穫回数、資源、家族、畑、牧場、厩、動物、職業、改善、部屋、得点カテゴリ。

**必要な操作**: なし（読み取りのみ）。

**既存の仕組みとの関係**: `CountKind`、`CardRequirement`、各 `CardEffect` 内の個別カウントがある。`round_in` のような複合条件は型で表現されていない。

**設計案**: P1の37語彙を、`CountSource`＋`Cmp` に分解する。`round_in` は `round >= a && round <= b`、`round_is_odd` は `round % 2 == 1`、`resource_count` は `Count(Resource, scope)`、`occupations_played_count` は `Count(Occupations, Self)` とする。`family_size_lte` と `animal_count_at_most` は上限比較、`stables_at_least` は下限比較として同じ `Cmp` を使う。

**未決事項**: 0件のときの真偽。所有者の範囲（自分・全員・他者）。「資源」に食料・家畜を含めるか。ラウンドの数え方（1始まり）。

### P2. スペース・占有・累積

- 対象カード: 61枚 / 語彙: 32 / 単独阻害: 8。
- 主な語彙: `predicate:round_space_has_placed_good`（11枚）、`predicate:action_space_name`（10枚）、`predicate:round_space_has_marker`（7枚）、`predicate:worker_on_space`（5枚）。

**必要な状態**: スペースID、ラウンドカード、占有者、使用済み、累積資源、マーカー、配置順、隣接関係、ペアの相手。

**必要な操作**: なし（読み取りのみ）。マーカーの書き込みはO5。

**既存の仕組みとの関係**: `Space`、`RoundCard`、`PublicState.used` / `accumulations` / `animal_accumulations` / `space_occupants` / `space_occupant_owner` / `first_non_accum_space_used` がある。`round_space_has_marker` と `wood_on_this_round_space` は未実装。

**設計案**: `SpaceQuery` を1つの型にし、`SpaceFacts`（種類、名前、占有者、累積、マーカー、配置順、公開順）を返す。`action_space_name` は文字列ではなく `Space` のメタデータから導出する。`is_action_space_above_most_recent...` は公開順（`reveal_seq`）を、`worker_ordinal` は `placement_seq` を使う。`round_space_has_placed_good` はラウンドカードのスロットを直接見る。

**未決事項**: 累積スペースとアクションスペースの境界。マーカーの所有者と寿命。「上にある」の幾何学的定義。ペアの対象。

### P3. 農場・家・カードの性質

- 対象カード: 33枚 / 語彙: 26 / 単独阻害: 7。
- 主な語彙: `predicate:has_improvement`（5枚）、`predicate:has_empty_room`（3枚）、`predicate:rooms_exceed_people`（2枚）、`predicate:room_type_is`（2枚）。

**必要な状態**: 農場のセル、家の材質、部屋の材質と数、畑、牧場、厩、動物、改善、カードの種別・タグ。

**必要な操作**: なし（読み取りのみ）。

**既存の仕組みとの関係**: `Player.farm`、`House`、`Improvement`、`Tile`、`CardRequirement` がある。カードの性質を問い合わせる汎用の仕組みはない。

**設計案**: `FarmQuery`（部屋・畑・牧場・厩・動物の配置）と `PropertyQuery`（家・改善・カードのタグ）に分ける。`room_type_is` は `RoomMaterial`、`house_type` は `House`、`improvement_is_baking` は `Improvement::is_cooking` のような既存の分類を使う。`field_adjacent_to_pasture` は農場セルの隣接グラフで判定する。

**未決事項**: 仮想の畑（`count_as_field`）を `fields()` に含めるか。牧場の定義（柵で囲まれた領域）。改善のカテゴリ。

### P4. 直前の出来事・履歴

- 対象カード: 35枚 / 語彙: 28 / 単独阻害: 4。
- 主な語彙: `predicate:sow_unconditional`（7枚）、`predicate:new_pasture_created`（2枚）、`predicate:declined_improvement`（2枚）、`predicate:vegetables_planted`（1枚）。

**必要な状態**: 直前のイベント、そのイベントの対象、このラウンドの使用履歴、このゲームのフラグ、最後に収穫した作物、最後に取った資源。

**必要な操作**: 履歴の記録。状態変更は各操作が行う。

**既存の仕組みとの関係**: `PhaseTriggerData.previous_player` は直前のプレイヤー状態のスナップショット、`card_uses` / `card_uses_game` は使用回数、`animal_acquisition_bonus_fired` はゲーム内フラグの例である。汎用のイベント履歴はない。

**設計案**: 1ラウンド分の `EventJournal` と、ゲーム全体の小さな `PlayerCounters` を持つ。履歴は `(sequence, kind, actor, payload)` の列で、`same_good_already_taken_this_work_phase` や `occupation_played_after_this` を引けるようにする。全履歴を永久に持たず、ラウンド境界で圧縮する。`sow_unconditional` は「種まきが無条件で行われた」フラグとして、種まき操作の結果に持たせる。

**未決事項**: 履歴の保持期間。公開情報か非公開情報か。同時イベントの順序。過去のカードの「後」の定義。

### P5. 他者・順位・所有者

- 対象カード: 21枚 / 語彙: 9 / 単独阻害: 4。
- 主な語彙: `predicate:other_player_only`（13枚）、`predicate:user_is_not_owner`（1枚）、`predicate:only_owner_with_two_room_house`（1枚）、`predicate:most_vegetables`（1枚）。

**必要な状態**: プレイヤー配列、手番順、所有者、家族、カード、牧場、野菜、順位。

**必要な操作**: なし（読み取りのみ）。対象プレイヤーの解決はQ3。

**既存の仕組みとの関係**: `DispatchContext.beneficiary`、`actor`、`card_owner`、`all_players` がある。「最も多い」の同点処理は個別実装されている。

**設計案**: `PlayerQuery` に `Relative`（自分・左隣・右隣・他全員・全員・所有者・非所有者）と `Rank`（最大・最小・同点含む）を持たせる。`other_player_only` は「行為者がカード所有者と異なる」ではなく「効果の対象が他者」の意味かを確認し、`Target::OtherPlayers` として解決する。`only_owner_with_two_room_house` は「2部屋の家の所有者が自分だけ」を、全プレイヤーの家の状態から判定する。

**未決事項**: 同点時の扱い。2人戦と3〜4人戦で「他者」の範囲。手番順の左右。

### P6. 未解決条件（`raw_text` / `custom`）

- 対象カード: 7枚 / 語彙: 2 / 単独阻害: 3。
- 主な語彙: `predicate:raw_text`（4枚）、`predicate:custom`（3枚）。

**必要な状態**: なし。これは実行時語彙ではなく、仕様の未解決を表す逃げ道である。

**必要な操作**: なし。

**既存の仕組みとの関係**: 仕様JSONの `conditions[].predicate` に任意の文字列を許すスキーマと、`analyze_card_unlocks.py` の未知語彙判定が、これらを「不足語彙」として数えている。

**設計案**: `raw_text` と `custom` は実行時に解釈しない。`bga_checked` の仕様では禁止し、`needs_resolution` の間だけ許す。7枚を個別にトリアージし、型付きの述語へ置き換える。**語彙レジストリに `custom` を追加してはならない。**

**未決事項**: 7枚の効果文の確定。`raw_text` を許す暫定状態の期限。

### O1. 資源・カード上在庫の移動

- 対象カード: 21枚 / 語彙: 17 / 単独阻害: 5。
- 主な語彙: `other.kind:stack_goods_on_card`（5枚）、`other.kind:move_all_goods_on_card_to_supply`（3枚）、`other.kind:take_top_good_from_card`（2枚）、`other.kind:take_from_accumulations`（2枚）。

**必要な状態**: プレイヤーの供給、カード上の品物（`card_accumulations`）、農場の畑、共有の累積、カードの所有者。

**必要な操作**: 品物をカードへ置く、カードから取る、供給へ戻す、山から上を取る、カード上の品物に応じたボーナス。

**既存の仕組みとの関係**: `PublicState.card_accumulations` は存在するが、汎用の読み書きAPIと不変条件が不足している。`Supply` と `Player.supply` は資源の移動先として使える。

**設計案**: `GoodsLocation`（`Supply`、`Card`、`Field`、`Farmyard`、`Accumulation`）を定義し、`move_goods(from, to, good, amount)` をトランザクションで実行する。`CardStore` は `card_accumulations` を唯一の保存先とし、資源保存則（移動前後の合計が一致）を検査する。カード上の品物は公開状態とし、観測APIにも出す。`take_top_good_from_card` は「上」の順序をスタックとして持つのか、資源種別ごとの枚数として持つのかを決める必要がある。

**未決事項**: カード上の品物の順序。カードが手札に戻ったときの品物の扱い。容量の有無。家畜をカード上に置けるか。

### O2. 建設・農場・家畜

- 対象カード: 37枚 / 語彙: 20 / 単独阻害: 14。
- 主な語彙: `operation:plow_field`（10枚）、`other.kind:build_improvement`（4枚）、`operation:renovate`（4枚）、`other.kind:family_growth_without_room`（2枚）。

**必要な状態**: 農場のセル、家、部屋、柵、厩、牧場、家畜、供給、建設コスト、配置の合法性。

**必要な操作**: 畑を耕す、部屋を建てる、厩を建てる、柵を建てる、改築する、改善を建てる、家畜を買う・繁殖させる・配置する、容量を変更する。

**既存の仕組みとの関係**: エンジンの建設・改築・柵・家畜のドメイン関数と、`CardEffect` の `PlowField`、`BuildRoom`、`Renovate`、`BuildStable` などがある。カード効果から同じ合法性検査を再利用する必要がある。

**設計案**: 効果から直接 `Player.farm` を書き換えず、`BuildIntent`（種類、位置、支払い、割引）をドメインサービスに渡す。サービスは既存のアクションと同じ合法性検査を通し、成功後に `BuildEvent` を発行する。家畜は `AnimalPlacement`（種類、数、牧場/厩の位置）で配置し、容量と異種混在を検査する。`family_growth_without_room` は「部屋なしの家族増員」を特別扱いせず、家族増員の前提条件を差し替える。

**未決事項**: 無料建設のコスト0の扱い。割引の重複。配置の選択肢を誰が選ぶか。家畜の収容上限。

### O3. アクション付与・人物配置

- 対象カード: 60枚 / 語彙: 23 / 単独阻害: 18。
- 主な語彙: `operation:grant_action`（35枚）、`other.kind:grant_action`（1枚）、`other.kind:place_unplaced_person`（3枚）、`other.kind:use_other_space_with_same_person`（2枚）。

**必要な状態**: 各家の人物、配置済み人物、使用済みスペース、占有者、作業量、アクションスペースの種類、追加人物・追加アクションの使用回数。

**必要な操作**: アクションの付与、人物の配置・移動・返却、同じ人物で別スペースを使う、占有スペースの使用、2スペースの結合、課税。

**既存の仕組みとの関係**: `EventKind::WorkerPlaced`、`DispatchContext.space` / `actor`、`PublicState.used` / `space_occupants`、`legal_spaces` と人物配置のエンジンがある。`CardEffect::GrantAction` は限定的で、汎用の「アクション付与」はない。

**設計案**: `ActionGrant` を「誰に・どのスペース/アクションを・いつまで・何回」の型で表す。`WorkerPlacement` は `WorkerToken`（通常/追加/借り物）と `ActionUse`（スペース、行為者、消費した人物）を持ち、二重使用を防ぐ。`use_other_space_with_same_person` は人物を動かさずに `ActionUse` を追加する操作として表す。`combine_reed_bank_and_clay_pit` は2スペースの結合を1つの `ActionGrant` にまとめる。再帰的なアクション付与は深さ制限とイベント予算で防ぐ。

**未決事項**: 追加アクションが人物の配置を伴うか。使用済みスペースの例外の優先順位。付与したアクションの期限（この手番限りか、ラウンド限りか）。

### O4. 選択・支払い・コスト変更

- 対象カード: 51枚 / 語彙: 14 / 単独阻害: 29。
- 主な語彙: `other.kind:choice`（31枚）、`other.kind:substitute_cost`（6枚）、`other.kind:ignore_occupation`（3枚）、`other.kind:pay_for_resource`（2枚）。

**必要な状態**: 選択肢、支払い方法、コスト、割引、代替資源、対象プレイヤー、選択待ちの継続位置。

**必要な操作**: 選択、支払い、コストの代替・割引、職業コストの無視、資源の購入、動物の支払い。

**既存の仕組みとの関係**: `PendingKind::ChooseGain`、`ChoosePayment`、`Custom`、`Supply::pay`（`src/model.rs`）と、`CardEffect::OnPlayChoiceGain`（選択肢型 `ChoiceGainOption` による利得の選択）がある。ただし選択肢の型が「資源の利得」に固定されており、カード・スペース・支払い方法・対象プレイヤーを選ぶ一般的な選択型はないため、その種の選択は効果ごとの `Custom` に頼っている。

**設計案**: `Decision` を「選択肢の集合」と「選択後に実行する継続」に分ける。`ChoiceStep` は `OptionSet`（資源、カード、スペース、プレイヤー、支払い）を持ち、選ばれた選択肢を `Step` の引数に束縛する。`CostAlternative` は `AnyOf<Bundle>` と `AllOf<Bundle>` を持ち、`alternative_cost_notes` の自由文を実行時に解釈しない。`substitute_cost` は `CostAlternative` の一種として扱い、支払い後にコストの事後条件を検査する。

**未決事項**: 選択肢の順序。選択の途中で割り込みできるか。コスト割引の適用順序。AIが選択肢を列挙できる形。

### O5. ラウンドスペースへの配置・回収

- 対象カード: 46枚 / 語彙: 8 / 単独阻害: 23。
- 主な語彙: `other.kind:place_on_round_spaces`（41枚）、`other.kind:mark_round_space`（1枚）、`other.kind:place_field_on_round_space`（1枚）、`other.kind:place_food_on_future_rounds`（1枚）。

**必要な状態**: ラウンド番号、公開ラウンドカード、各スペースのスロット、マーカー、配置された資源・畑・羊、解決済みフラグ。

**必要な操作**: 将来のラウンドスペースへの配置、マーカー、回収、ラウンド開始時の解決。

**既存の仕組みとの関係**: `RoundCard`、`PublicState.revealed_round_cards`、`StartRoundPlaceFoodOnNextRoundSpaces`、`delayed_well` がある。汎用の「ラウンドスペースへの配置」はない。

**設計案**: `RoundSpaceSchedule` を `(round, space)` のエントリ列として持つ。各エントリは `kind`（資源・畑・羊・マーカー）、`amount`、`owner`、`source_card`、`resolved` を持つ。ラウンド開始時に、公開済みのラウンドカードとスケジュールを突き合わせ、未公開スペースへの配置は保留する。複数カードの配置は `sequence` で順序を固定する。

**未決事項**: 未公開スペースへの配置を許すか。マーカーの寿命。複数カードが同じスペースに置いたときの順序。配置が取り消されたときの返却。

### O6. 畑・収穫物の直接操作

- 対象カード: 13枚 / 語彙: 12 / 単独阻害: 7。
- 主な語彙: `other.kind:count_as_field`（2枚）、`other.kind:take_vegetable_from_one_field`（1枚）、`other.kind:run_field_phase`（1枚）、`other.kind:reduce_sown_goods`（1枚）。

**必要な状態**: 畑の作物、畑の上の品物、収穫の子フェイズ、家畜、農場のセル。

**必要な操作**: 畑の作物の追加・削除、畑として数える、1つの畑から野菜を取る、畑フェイズの実行、種まきの取り消し、家畜を畑へ移す。

**既存の仕組みとの関係**: `HarvestFieldRule`、`harvest.rs`、`Tile::Field`、`Player.vegetable_only_fields` がある。`run_field_phase` は収穫処理の再利用が必要。

**設計案**: `FieldOp` を定義し、畑の不変条件（作物は1つ、収穫量、野菜専用畑、仮想畑）を検査する。`count_as_field` は `VirtualField` として `fields()` の数え方に含めるが、収穫の対象にはしない、といった区別を明示する。`run_field_phase` は `harvest.rs` の畑フェイズ関数を呼び、カード用の別実装を作らない。

**未決事項**: 仮想畑の収穫・得点・種まき。畑の上の品物の得点。収穫フェイズの再実行回数。

### O7. 得点

- 対象カード: 2枚 / 語彙: 2 / 単独阻害: 1。
- 主な語彙: `other.kind:award_most_rooms_bonus`（1枚）、`other.kind:family_score_override`（1枚）。

**必要な状態**: 最終得点のカテゴリ、部屋数、家族数、順位。

**必要な操作**: 得点の加算、得点規則の上書き。

**既存の仕組みとの関係**: `ScoreBonusRule` と `score.rs` の得点計算がある。

**設計案**: `ScoreRule` を「カテゴリ、条件、係数、上限、対象」の型にし、`ScoreBonusRule` の列挙子を一般化する。`family_score_override` は家族カテゴリの計算を置き換えるのではなく、`ScoreRule` の `Override` として明示し、他のカードとの適用順序を固定する。

**未決事項**: 「最も多い部屋」の同点。上書きと加算の順序。マイナス点の扱い。

### O8. 未分類・制約（`<unspecified>` / `forbid_renovation`）

- 対象カード: 56枚 / 語彙: 2 / 単独阻害: 29。
- 主な語彙: `other.kind:<unspecified>`（55枚）、`other.kind:forbid_renovation`（1枚）。

**必要な状態**: なし。`<unspecified>` は語彙ではなく、仕様JSONの `params.kind` が書かれていない状態である。

**必要な操作**: `forbid_renovation` は制約（禁止）であり、操作ではない。

**既存の仕組みとの関係**: `other` 操作の `params.kind` を自由文字列で許すスキーマと、`find_missing_vocabulary` の未知語彙判定が、これを1項目として数えている。

**設計案**: `operation: other` には `params.kind` を必須にし、`bga_checked` では `<unspecified>` を禁止する。55枚を個別にトリアージし、実行可能な型付き操作へ置き換える。`forbid_renovation` は `Restriction`（禁止条件）として `CardRequirement` 側に置く。**`<unspecified>` を語彙レジストリに登録してはならない。**

**未決事項**: 55枚の効果文の確定。`forbid_renovation` が自分の改築だけを禁じるか、他者の改築も禁じるか。

## 5. 横断設計（Q・R）

### Q1. 数量式・カウント源

- 対象カード: 32枚（式引数を持つカード）/ 未実装カードの効果全体では178個の式引数。

**設計案**: `Expr` と `CountSource` を1か所に集約する。`CountSource` は「誰の」「何を」「いつ」の3つを持つ。

| 要素 | 例 |
|---|---|
| 対象 | 自分、左隣、右隣、他全員、選択したプレイヤー、カード所有者 |
| 数量 | 資源、食料、部屋、家族、畑、牧場、厩、動物、職業、改善、カード、得点カテゴリ、ラウンド、収穫回数 |
| 時点 | イベント前、イベント後、効果前、現在 |

これにより、`resource_count`、`occupation_count_gte`、`family_size_lte`、`rooms_built_at_once_at_least` などを個別の述語にせず、同じ評価器で扱える。

### Q2. コスト・前提の選択肢

- 未実装カードのうち、`play.cost` が非空: 177枚、`null`: 21枚、`alternative_cost_notes` あり: 34枚。

**設計案**: `Cost` を `AnyOf<Bundle>` / `AllOf<Bundle>` に正規化する。`Bundle` は資源・食料・家畜・カード・ポイントなどの支払い単位を持つ。`alternative_cost_notes` は人間向けの注記であり、実行時には使わない。E052のように「A または B」のコストが現行の配列で表せないカードは、`partial` のままにし、無理に固定コストへ変換しない。

**未決事項**: コストの支払い順序。代替コストの選択を誰が行うか。コストの割引との相互作用。

### Q3. 対象・任意性・頻度

- `optional: true` の効果を持つカード: 146枚。条件を持つカード: 221枚。所有者以外を対象にするカード: 44枚。標準外の頻度名を持つカード: 161枚。

**設計案**: `Target`、`Optional`、`Frequency` を正規化する。

| 項目 | 正規化案 |
|---|---|
| 対象 | `Owner`、`Left`、`Right`、`AllOther`、`Selected`、`Card`、`Board`、`Other` |
| 任意性 | `Required` / `May`（プレイヤーが拒否できる） |
| 頻度 | `OncePerPlay`、`OncePerRound`、`OncePerGame`、`EveryUse`、`EveryHarvest`、`Continuous`、`EndOfGame` |
| 継続 | `Instant`、`Permanent`、`Persistent`、`Delayed(rounds)` |

頻度名は現在40種類以上ある。意味が同じものを正規化し、意味が異なるものだけを残す。

### R1. 効果コンテキストと解決順

**設計案**: `EffectContext` に `event_id`、`event_kind`、`round`、`phase`、`actor`、`owner`、`beneficiary`、`source_card`、`step_index`、`snapshot`、`decision_id` を持たせる。同時発動は、プレイ順→カードID→効果順の安定した順序で並べ、プレイヤーが順序を選べる場合は `ChooseTriggerOrder` を使う。`Interrupt` は `Replace` と `Cancel` に分け、置き換え後のイベントを再発行する。

### R2. 中断決定と再開

**設計案**: `PendingKind` を効果ごとの列挙子から、`Decision { id, owner, options, continuation }` に一般化する。`continuation` は `(program_id, step_index, bound_args)` を持つ。決定の適用はトランザクションとし、検証に失敗したら決定を消費しない。保存・復元・再演のテストを必須にする。

### R3. スナップショットと履歴

**設計案**: `Snapshot` は「イベント前」「イベント後」「効果前」「現在」の4種類に限定する。履歴は1ラウンド分の `EventJournal` と、ゲーム全体の小さなカウンタに分ける。状態ハッシュには履歴を含めるかを含めないかを決め、再演の一致条件を明示する。

### R4. カードインスタンス状態

- 対象カード: カード上在庫を持つもの13枚、ラウンドスペース配置を持つもの46枚。

**設計案**: `CardRuntimeState` を次のように持つ。

| フィールド | 内容 | 公開性 |
|---|---|---|
| `goods` | カード上の資源（`card_accumulations` と統合可） | 公開 |
| `markers` | カード・スペース上のマーカー | 公開 |
| `uses_round` / `uses_game` | 使用回数 | 公開 |
| `flags` | カード固有のブール値（1回限りなど） | 公開 |
| `attached` | 接続されたカード・スペース | 公開 |

カードIDは文字列のままにせず、`CardInstanceId`（カードID＋所有者＋発生源）で一意にする。手札に戻ったカードの状態をどうするか（保持・消去・所有者変更）をカードごとに決める。

### R5. 仕様検証とテスト契約

**設計案**: 語彙レジストリに、各語彙項目の「型」「意味論」「実装箇所」「テストID」「仕様上の制約」を登録する。CIでは次を検査する。

1. 仕様JSONの `trigger`、`predicate`、`operation`、`other.kind` がレジストリに存在する。
2. `bga_checked` のカードに `raw_text`、`custom`、`<unspecified>`、`null` の必須フィールドがない。
3. 各語彙項目に1つ以上の単体テストがある。
4. 各カードに固定テストと保存・再演テストがある。
5. 新しい状態フィールドが既存の状態ハッシュを変えない（または `LOG_VERSION` を上げる）。

## 6. 実装順序の案（実装はしない）

設計を実装に移す場合の順序案である。本PRではコードを変更しない。

| 段階 | 内容 | 完了条件 |
|---|---|---|
| 0 | 仕様の棚卸しとスキーマ拡張の合意 | 315項目のレジストリ、55枚の `<unspecified>` のトリアージ方針、コスト・対象・頻度のスキーマ案 |
| 1 | 状態とイベントの基盤（R1〜R4、T1〜T5） | イベントID、スナップショット、履歴、決定の保存・再演テスト |
| 2 | 式と述語（Q1、P1〜P5） | 32枚の式カード、187枚の述語カードの単体テスト |
| 3 | 操作（O1、O2、O5、O6、O7） | 資源移動、建設、ラウンドスペース、畑、得点の統合テスト |
| 4 | アクション付与と選択（O3、O4、Q2、Q3） | 60枚のアクション付与、51枚の選択・支払いの統合テスト |
| 5 | 未分類の解消（P6、O8） | 7枚＋56枚の仕様確定、CIで未分類を禁止 |

最初の1バッチは、イベント基盤（T1〜T5）と式基盤（P1〜P5）に限定するのが安全である。O3とO4は状態遷移が複雑で、イベントと決定の基盤が先に必要になる。

## 7. リスクと未決事項

### 7.1 ルール解釈

- `round_end`、`after_work_phase`、`before_harvest` の正確な順序。
- 「任意のタイミング」が他者の手番を含むか。
- 「他者」が2人戦と3〜4人戦でどう変わるか。
- 同時発動の順序と、置き換え効果の優先順位。
- コストの代替と割引の適用順序。
- カード上の品物が公開情報か。

### 7.2 設計・実装

- IRの一般化が過剰になり、既存の型付き `CardEffect` より保守しにくくなる危険性。
- イベント履歴を公開状態に持つと、状態が大きくなりMCTSの複製コストが増える。
- 決定の汎用化で、AIが選択肢を列挙できず、人間UIだけが使える形になる。
- 既存の保存形式・状態ハッシュ・再演との互換性。
- 315項目のうち236項目は1枚のカードにしか現れないため、汎用化の効果が小さい項目が多い。

### 7.3 データ整備

- `effects: null` 69枚、`effects: []` 17枚、`play.cost: null` 21枚。
- `review.status` が `needs_resolution` のカードが409枚中178枚。
- `<unspecified>` 55枚、`raw_text` 4枚、`custom` 3枚。

これらは実行時語彙を足しても解決しない。仕様の確定を先に進める必要がある。

## 8. 付録A: 全315項目の設計グループ別一覧

各項目の括弧内は、その項目を持つ未実装カードの枚数である。同じカードが複数の項目に現れるため、枚数の合計は409にならない。

### T1. ラウンド・フェイズ・ゲーム進行

- 対象カード: 39枚 / 語彙: 11 / 単独阻害: 7
- `trigger:round_end`（19枚）、`trigger:after_work_phase`（6枚）、`trigger:your_turn_in_work_phase`（3枚）、`trigger:end_of_work_phase`（2枚）
- `trigger:game_start`（2枚）、`trigger:work_phase_start`（2枚）、`trigger:after_event`（1枚）、`trigger:first_turn_of_round`（1枚）
- `trigger:game_end_scoring`（1枚）、`trigger:round_1_work_phase_start`（1枚）、`trigger:setup_phase_end`（1枚）

### T2. 収穫・畑・家畜・調理

- 対象カード: 45枚 / 語彙: 25 / 単独阻害: 12
- `trigger:after_sow`（5枚）、`trigger:before_bake_bread`（5枚）、`trigger:before_sow`（5枚）、`trigger:after_field_gained`（4枚）
- `trigger:harvest`（4枚）、`trigger:harvest_breeding`（2枚）、`trigger:harvest_end`（2枚）、`trigger:after_animal_accommodation`（1枚）
- `trigger:after_animal_acquisition`（1枚）、`trigger:after_cooking_conversion`（1枚）、`trigger:after_final_harvest`（1枚）、`trigger:after_harvest_vegetable_gain`（1枚）
- `trigger:before_final_harvest`（1枚）、`trigger:before_harvest`（1枚）、`trigger:breeding`（1枚）、`trigger:breeding_phase_start`（1枚）
- `trigger:convert_animal_to_food`（1枚）、`trigger:each_field_phase`（1枚）、`trigger:field_placed`（1枚）、`trigger:first_time_all_livestock_fed_from_accumulation`（1枚）
- `trigger:harvest_field`（1枚）、`trigger:on_harvest`（1枚）、`trigger:sow`（1枚）、`trigger:sow_action_declined`（1枚）
- `trigger:when_last_crop_removed_from_card`（1枚）

### T3. アクションスペース使用・他者行動

- 対象カード: 36枚 / 語彙: 22 / 単独阻害: 8
- `trigger:before_worker_space`（6枚）、`trigger:on_take_from_accumulation`（3枚）、`trigger:stone_accumulation_space_revealed`（3枚）、`trigger:action_space_used`（2枚）
- `trigger:after_wood_gain`（2枚）、`trigger:on_other_player_action`（2枚）、`trigger:on_use_fishing_or_reed_accumulation`（2枚）、`trigger:other_player_action`（2枚）
- `trigger:accumulation_space_used`（1枚）、`trigger:after_brick_accumulation_used`（1枚）、`trigger:after_farmyard_space_used`（1枚）、`trigger:on_any_player_take_accumulation`（1枚）
- `trigger:on_use_day_laborer`（1枚）、`trigger:on_use_forest_accumulation`（1枚）、`trigger:on_use_grain_utilization`（1枚）、`trigger:on_use_lesson_and_major_improvement`（1枚）
- `trigger:on_use_this_card`（1枚）、`trigger:on_use_wood_accumulation`（1枚）、`trigger:other_player_uses_grain_seeds`（1枚）、`trigger:reed_bed_cumulative_space_receives_reed`（1枚）
- `trigger:store_from_cumulative_space`（1枚）、`trigger:unused_farm_space_used`（1枚）

### T4. 建設・カード使用・農場変化

- 対象カード: 41枚 / 語彙: 22 / 単独阻害: 11
- `trigger:after_renovation`（9枚）、`trigger:after_room_construction`（8枚）、`trigger:after_stable_construction`（3枚）、`trigger:after_improvement_declined`（2枚）
- `trigger:on_play_occupation`（2枚）、`trigger:after_play_occupation`（1枚）、`trigger:after_stable_built`（1枚）、`trigger:after_stables_built`（1枚）
- `trigger:after_upgrade_fireplace`（1枚）、`trigger:before_play_improvement`（1枚）、`trigger:build_room`（1枚）、`trigger:check_card_becomes_room`（1枚）
- `trigger:major_improvement_built`（1枚）、`trigger:on_build_fence`（1枚）、`trigger:on_build_major_improvement`（1枚）、`trigger:on_build_room_or_play_improvement_or_renovate`（1枚）
- `trigger:on_build_room_stable_fence`（1枚）、`trigger:on_build_stable`（1枚）、`trigger:on_card_played_or_built`（1枚）、`trigger:pay_occupation_cost`（1枚）
- `trigger:renovate`（1枚）、`trigger:use_family_growth`（1枚）

### T5. 任意タイミング・常時

- 対象カード: 10枚 / 語彙: 3 / 単独阻害: 2
- `trigger:any_time`（7枚）、`trigger:anytime`（2枚）、`trigger:continuous`（1枚）

### P1. 数量・ラウンド・比較

- 対象カード: 60枚 / 語彙: 37 / 単独阻害: 14
- `predicate:round_in`（13枚）、`predicate:occupations_played_count`（5枚）、`predicate:round_number`（4枚）、`predicate:round_lte`（3枚）
- `predicate:occupation_count_gte`（2枚）、`predicate:occupation_count_is`（2枚）、`predicate:pre_rounds_at_least`（2枚）、`predicate:resource_count`（2枚）
- `predicate:round_is`（2枚）、`predicate:rounds_remaining`（2枚）、`predicate:animal_count_at_most`（1枚）、`predicate:cultivated_fields_at_least`（1枚）
- `predicate:current_round_lte`（1枚）、`predicate:exact_sheep_count`（1枚）、`predicate:family_size_lte`（1枚）、`predicate:fenced_stable_count`（1枚）
- `predicate:food_taken_in`（1枚）、`predicate:grain_converted_at_least`（1枚）、`predicate:harvest_number`（1枚）、`predicate:has_stone_in_stock`（1枚）
- `predicate:max_score_categories_at_4`（1枚）、`predicate:offspring_at_least`（1枚）、`predicate:pastures_count`（1枚）、`predicate:reed_taken_at_least`（1枚）
- `predicate:resource_count_of_owner_at_least`（1枚）、`predicate:resource_in_hand`（1枚）、`predicate:resources_gained_in_work_phase_at_least`（1枚）、`predicate:rooms_built_at_once_at_least`（1枚）
- `predicate:round_at_least`（1枚）、`predicate:round_in_range`（1枚）、`predicate:round_is_odd`（1枚）、`predicate:stables_at_least`（1枚）
- `predicate:stables_count`（1枚）、`predicate:unused_cumulative_space_goods_ge_5`（1枚）、`predicate:unused_farmyard_spaces_at_least`（1枚）、`predicate:vegetable_field_count`（1枚）
- `predicate:wood_rooms_built_at_least`（1枚）

### P2. スペース・占有・累積

- 対象カード: 61枚 / 語彙: 32 / 単独阻害: 8
- `predicate:round_space_has_placed_good`（11枚）、`predicate:action_space_name`（10枚）、`predicate:round_space_has_marker`（7枚）、`predicate:worker_on_space`（5枚）
- `predicate:action_space_used`（3枚）、`predicate:space_is`（3枚）、`predicate:accumulation_resource_count_at_least`（2枚）、`predicate:is_cumulative_space`（2枚）
- `predicate:round_space_in`（2枚）、`predicate:wood_on_this_round_space`（2枚）、`predicate:accumulation_exactly`（1枚）、`predicate:accumulation_has_at_least_3_of_non_wood_resource`（1枚）
- `predicate:accumulation_space_has_exactly_one`（1枚）、`predicate:accumulation_space_name`（1枚）、`predicate:accumulation_space_unoccupied`（1枚）、`predicate:action_space_is`（1枚）
- `predicate:action_space_is_animal_accumulation`（1枚）、`predicate:action_space_not_accumulating`（1枚）、`predicate:action_type`（1枚）、`predicate:both_cumulative_spaces_used`（1枚）
- `predicate:has_person_on_action_space`（1枚）、`predicate:is_action_space`（1枚）、`predicate:is_action_space_above_most_recent_round_space_card`（1枚）、`predicate:is_most_recently_revealed_action_space`（1枚）
- `predicate:occupies_accumulation_space`（1枚）、`predicate:other_of_pair_occupied`（1枚）、`predicate:own_placement_index_this_round`（1枚）、`predicate:owner_occupies_space_adjacent_to_used_space`（1枚）
- `predicate:person_is_second_placed_this_round`（1枚）、`predicate:right_neighbor_last_used`（1枚）、`predicate:space_is_animal_accumulation`（1枚）、`predicate:worker_ordinal`（1枚）

### P3. 農場・家・カードの性質

- 対象カード: 33枚 / 語彙: 26 / 単独阻害: 7
- `predicate:has_improvement`（5枚）、`predicate:has_empty_room`（3枚）、`predicate:animal_is`（2枚）、`predicate:field_is`（2枚）
- `predicate:room_type_is`（2枚）、`predicate:rooms_exceed_people`（2枚）、`predicate:animal_type_at_least_2_3_bred`（1枚）、`predicate:board_wood_empty`（1枚）
- `predicate:field_adjacent_to_pasture`（1枚）、`predicate:field_vegetable_stacked`（1枚）、`predicate:has_grain_field`（1枚）、`predicate:has_pottery_or_upgrade`（1枚）
- `predicate:has_sheep`（1枚）、`predicate:has_sheep_on_farm`（1枚）、`predicate:house_has_exactly_2_rooms`（1枚）、`predicate:house_surrounded_by_4_fields`（1枚）
- `predicate:house_type`（1枚）、`predicate:improvement_cost_includes`（1枚）、`predicate:improvement_is_baking`（1枚）、`predicate:no_livestock`（1枚）
- `predicate:no_unused_farm_spaces`（1枚）、`predicate:not_renovation_from_wood`（1枚）、`predicate:not_stone_room`（1枚）、`predicate:pasture_adjacent_to_house`（1枚）
- `predicate:renovation_to_stone_house`（1枚）、`predicate:unfenced_stable_without_animal`（1枚）

### P4. 直前の出来事・履歴

- 対象カード: 35枚 / 語彙: 28 / 単独阻害: 4
- `predicate:sow_unconditional`（7枚）、`predicate:declined_improvement`（2枚）、`predicate:new_pasture_created`（2枚）、`predicate:all_accumulated_animals_accommodated`（1枚）
- `predicate:build_room_or_renovate`（1枚）、`predicate:cooking_conversion_goods`（1枚）、`predicate:cost_paid_with`（1枚）、`predicate:farmyard_goods_placed`（1枚）
- `predicate:farmyard_unused_became_used`（1枚）、`predicate:harvested_from`（1枚）、`predicate:harvested_last_vegetable`（1枚）、`predicate:harvested_last_wood`（1枚）
- `predicate:harvested_this_card_at_least`（1枚）、`predicate:is_first_occupation`（1枚）、`predicate:not_harvest_breeding`（1枚）、`predicate:occupation_played_after_this`（1枚）
- `predicate:occupation_played_from_hand`（1枚）、`predicate:pay_wood`（1枚）、`predicate:person_returned_from_fishing`（1枚）、`predicate:persons_returned_from_accumulation_at_least`（1枚）
- `predicate:player_places_adjacent_field`（1枚）、`predicate:same_good_already_taken_this_work_phase`（1枚）、`predicate:sown_at_least_one_field`（1枚）、`predicate:stable_number_built`（1枚）
- `predicate:stables_built_on_own_turn`（1枚）、`predicate:stored_exact_wood`（1枚）、`predicate:takes_reed_or_stone_from_space`（1枚）、`predicate:vegetables_planted`（1枚）

### P5. 他者・順位・所有者

- 対象カード: 21枚 / 語彙: 9 / 単独阻害: 4
- `predicate:other_player_only`（13枚）、`predicate:all_other_players_have_unplaced_people`（1枚）、`predicate:all_other_players_more_family`（1枚）、`predicate:all_persons_placed`（1枚）
- `predicate:any_player_has_card`（1枚）、`predicate:most_pastures`（1枚）、`predicate:most_vegetables`（1枚）、`predicate:only_owner_with_two_room_house`（1枚）
- `predicate:user_is_not_owner`（1枚）

### P6. 未解決条件

- 対象カード: 7枚 / 語彙: 2 / 単独阻害: 3
- `predicate:raw_text`（4枚）、`predicate:custom`（3枚）

### O1. 資源・カード上在庫の移動

- 対象カード: 21枚 / 語彙: 17 / 単独阻害: 5
- `other.kind:stack_goods_on_card`（5枚）、`other.kind:move_all_goods_on_card_to_supply`（3枚）、`other.kind:take_from_accumulations`（2枚）、`other.kind:take_top_good_from_card`（2枚）
- `other.kind:bonus_for_stored_wood`（1枚）、`other.kind:gain_from_common_stock`（1枚）、`other.kind:gain_from_other_supply`（1枚）、`other.kind:move_field_good_to_supply`（1枚）
- `other.kind:move_resource_pair_to_supply`（1枚）、`other.kind:place_clay_on_unused_farmyard`（1枚）、`other.kind:place_food_on_card`（1枚）、`other.kind:place_harvested_on_card`（1枚）
- `other.kind:place_resource_pairs_on_improvements`（1枚）、`other.kind:place_rewards_on_card`（1枚）、`other.kind:place_wood_from_supply_on_rooms`（1枚）、`other.kind:take_from_other_accumulation`（1枚）
- `other.kind:take_good_from_accumulation`（1枚）

### O2. 建設・農場・家畜

- 対象カード: 37枚 / 語彙: 20 / 単独阻害: 14
- `operation:plow_field`（10枚）、`operation:renovate`（4枚）、`other.kind:build_improvement`（4枚）、`other.kind:build_room_with_discount`（2枚）
- `other.kind:family_growth_without_room`（2枚）、`operation:build_room`（1枚）、`other.kind:breed_animal`（1枚）、`other.kind:build_fences_now`（1枚）
- `other.kind:buy_animal`（1枚）、`other.kind:buy_major_via_minor_action`（1枚）、`other.kind:buy_stone`（1枚）、`other.kind:capacity`（1枚）
- `other.kind:disable_one_stable_pasture`（1枚）、`other.kind:free_breeding_if_room`（1枚）、`other.kind:free_outer_edge_fences`（1枚）、`other.kind:gain_animals_in_stabled_pastures`（1枚）
- `other.kind:place_animals_on_fenced_pasture`（1枚）、`other.kind:rebuild_fences`（1枚）、`other.kind:remove_stables`（1枚）、`other.kind:require_empty_pasture`（1枚）

### O3. アクション付与・人物配置

- 対象カード: 60枚 / 語彙: 23 / 単独阻害: 18
- `operation:grant_action`（35枚）、`other.kind:place_unplaced_person`（3枚）、`other.kind:use_other_space_with_same_person`（2枚）、`other.kind:allow_family_member_to_act`（1枚）
- `other.kind:combine_reed_bank_and_clay_pit`（1枚）、`other.kind:grant_action`（1枚）、`other.kind:grant_extra_person`（1枚）、`other.kind:grant_private_action_space`（1枚）
- `other.kind:grant_public_action_space`（1枚）、`other.kind:grant_residence_slot`（1枚）、`other.kind:move_person_to_unoccupied_space_and_act`（1枚）、`other.kind:place_worker_on_accumulation_space`（1枚）
- `other.kind:recall_first_placed_person`（1枚）、`other.kind:remove_person_if_no_housing`（1枚）、`other.kind:return_person_from_space`（1枚）、`other.kind:reuse_neighbor_used_space`（1枚）
- `other.kind:reuse_second_person_space`（1枚）、`other.kind:tax_space_use`（1枚）、`other.kind:use_action_space`（1枚）、`other.kind:use_action_space_even_if_occupied`（1枚）
- `other.kind:use_cumulative_space_food`（1枚）、`other.kind:use_resource_from_card`（1枚）、`other.kind:use_two_spaces_one_person`（1枚）

### O4. 選択・支払い・コスト変更

- 対象カード: 51枚 / 語彙: 14 / 単独阻害: 29
- `other.kind:choice`（31枚）、`other.kind:substitute_cost`（6枚）、`other.kind:ignore_occupation`（3枚）、`other.kind:pay_for_resource`（2枚）
- `other.kind:build_stable_alternate_cost`（1枚）、`other.kind:conditional_gain_after_use`（1枚）、`other.kind:cooking_double_food`（1枚）、`other.kind:discount_cost`（1枚）
- `other.kind:feeding_requirement_modifier`（1枚）、`other.kind:newborn_food_requirement`（1枚）、`other.kind:pay_animal`（1枚）、`other.kind:play_occupation_without_cost`（1枚）
- `other.kind:play_via_major_improvement_only`（1枚）、`other.kind:substitute_reed_with_wood`（1枚）

### O5. ラウンドスペースへの配置・回収

- 対象カード: 46枚 / 語彙: 8 / 単独阻害: 23
- `other.kind:place_on_round_spaces`（41枚）、`other.kind:mark_round_space`（1枚）、`other.kind:place_field_on_round_space`（1枚）、`other.kind:place_food_on_future_rounds`（1枚）
- `other.kind:place_sheep_on_future_rounds`（1枚）、`other.kind:take_all_goods_from_round_space`（1枚）、`other.kind:take_clay_from_space`（1枚）、`other.kind:take_field_from_round_space`（1枚）

### O6. 畑・収穫物の直接操作

- 対象カード: 13枚 / 語彙: 12 / 単独阻害: 7
- `other.kind:count_as_field`（2枚）、`other.kind:add_good_to_matching_fields`（1枚）、`other.kind:add_good_to_single_crop_type_fields`（1枚）、`other.kind:bake_single_grain`（1枚）
- `other.kind:become_vegetable_field`（1枚）、`other.kind:discard_field_goods_plow_one`（1枚）、`other.kind:discard_field_grain`（1枚）、`other.kind:field_internal_exchange`（1枚）
- `other.kind:move_card_animals_to_fields`（1枚）、`other.kind:reduce_sown_goods`（1枚）、`other.kind:run_field_phase`（1枚）、`other.kind:take_vegetable_from_one_field`（1枚）

### O7. 得点

- 対象カード: 2枚 / 語彙: 2 / 単独阻害: 1
- `other.kind:award_most_rooms_bonus`（1枚）、`other.kind:family_score_override`（1枚）

### O8. 未分類・制約

- 対象カード: 56枚 / 語彙: 2 / 単独阻害: 29
- `other.kind:<unspecified>`（55枚）、`other.kind:forbid_renovation`（1枚）


## 9. 付録B: 再現手順

読み取りのみで、ファイルを書き換えない。Python 3.12想定。

```python
import json, sys
from pathlib import Path
sys.path.insert(0, "scripts")
import analyze_card_unlocks as A

root = Path(".")
specs = {}
for p in sorted((root / "data" / "bga-card-specs").glob("*.json")):
    d = json.loads(p.read_text(encoding="utf-8"))
    specs[d["card_id"]] = d

impl = set(A.extract_implemented_card_ids(root / "src" / "cards"))
impl |= {"D072", "E058", "E112"}
eff = {c: s for c, s in specs.items() if c not in impl and s.get("effects")}
miss = {c: (A.find_missing_vocabulary(s) or set()) for c, s in eff.items()}
blocked = {c: m for c, m in miss.items() if m}
terms = sorted({t for m in blocked.values() for t in m})
print(len(eff), len(blocked), len(terms), sum(len(m) for m in blocked.values()))
```

実行結果（`68a8864a`）: `469 409 315 697`。

## 10. 付録C: PR #922 との関係

| 項目 | PR #922 | 本PR |
|---|---|---|
| 目的 | 不足語彙の棚卸し・枚数順 | 共通機構の設計 |
| 基準コミット | `8f8ca71` | `68a8864a` |
| 主な出力 | 316項目のランキング、付録A〜C | 19の設計グループ、横断設計、全315項目のグループ別一覧 |
| カード実装 | なし | なし |
| 仕様JSON変更 | なし | なし |

本PRは #922 の316項目を再ランキングしない。#922 が持つ「どの語彙が何枚を止めているか」の一覧はそのまま参照し、本PRは「その語彙を実行時にどう支えるか」を設計する。

## 2026-12-10 追記：D051 アーチ道の語彙（実装済み・語彙名の対応表）

D051 アーチ道（Archway）の実装（PR: D051 アーチ道）で仕様JSONに使う新語彙4件を記録する。
**この4件は共通機構（本設計案のランタイム）ではなく、エンジンに構造的に実装済み**であり、
`scripts/analyze_card_unlocks.py` の `SUPPORTED_TRIGGERS` / `SUPPORTED_PREDICATES` /
`SUPPORTED_OTHER_KINDS` に同名で登録してある（名前は必ずこの表と一致させること）。

| 語彙名（analyzer 登録名） | 種別 | 本設計案の分類 | 意味 | Rust 実装（構造的） |
|---|---|---|---|---|
| `before_returning_home_phase` | trigger | T1（ラウンド・フェイズ・ゲーム進行） | 帰宅フェイズの直前＝労働フェイズとその終了時トリガーの後、収穫より前。全ラウンドに1回。 | 労働完了時（`workers_placed == work_quota`）に開くウィンドウ（`Continuation::ArchwayWindow` の凍結キュー）。`round_end`（収穫後）とは別タイミングなのでエイリアスしない。 |
| `person_on_this_card` | predicate | P2（スペース・占有・累積） | カード定義アクションスペースの上に誰かの家族が立っている。 | ウィンドウ開始時の `space_occupants > 0` 判定（`space_occupant_players` で人物ごとに記録）。 |
| `create_action_space` | other.kind | O3（アクション付与・人物配置） | プレイされたカードが、全プレイヤーが使用できるアクションスペースを立ち上げる。 | `CardEffect::CardActionSpace { space }` マーカー＋`model::CARD_ACTION_SPACES` 対応表＋`Space::Archway`。使用時の獲得（`use_gain`）は `execute_work` で解決。 |
| `move_person_to_unoccupied_space` | other.kind | O3（アクション付与・人物配置） | カード上の家族を未占有のアクションスペースへ移動させ、そのスペースのアクションを使用したのと同じ形で解決する。 | `PendingKind` / `PendingResolution::MovePersonToUnoccupiedSpace`（`None` は辞退）＋`Continuation::ArchwayWindow`。対象は真に未占有のスペースのみ。 |

この実装は本設計案の汎用ランタイム（`GamePhase` / `SpaceQuery` / `ActionGrant` 等）を先行するものではなく、
将来これらを共通機構へ移す際は上表の語彙名を保ったまま置き換えること。
