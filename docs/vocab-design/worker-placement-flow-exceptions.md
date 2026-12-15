# 語彙設計：労働フェイズ内の配置順序・配置スキップ・連続配置・占有スペース割り込み配置

## 対象範囲・基準コミット・実測方法

- 対象テーマ：労働フェイズにおける (1) 最初の手番・最終（直近）手番の判定、(2) 2人目配置のスキップと後手番への繰り延べ、(3) 直後の別ワーカー連続配置、(4) 占有済みスペースへの割り込み配置。これらを `src/pending.rs` の状態機械・決定プロトコル上で破綻なく表現するための語彙設計。
- 対象カード（6枚）：E093 牽引役 (Motivator)、C025 蒸気機械 (Steam Machine)、D053 茶屋 (Tea House)、B094 家畜警護 (Stock Protector)、C042 激しい空腹 (Ravenous Hunger)、D151 スピンドクター (Spin Doctor)。
- 基準コミット：`main` = `2cd95f770532cf68e980952d6d011074650e87f3`（`git fetch origin` 後の `origin/main` 先端と作業開始時の `HEAD` が一致することを確認）。
- 実測方法：
  - 実装有無は `data/bga-card-base-ledger.csv` の `implementation_status` 列を使わず（巻き戻っているため）、`src/` 配下全 `*.rs` に対するカード ID の出現有無（本番コード／テストコードを区別）で実測した。再現コマンドは本書末尾「検証コマンド」参照。
  - 仕様・テスト契約は `data/bga-card-specs/<ID>.json` / `data/bga-card-tests/<ID>.json`、語彙の正本は `docs/bga-card-effect-vocabulary.md`、状態機械は `src/pending.rs`（本番部は 1–568 行、以降は `#[cfg(test)]`）、手番進行は `src/model.rs` / `src/engine.rs` / `src/validation.rs` を参照。
  - ルールの正本は 2016 年改訂版 Lookout 公式ルール（本書では公式 PDF・カード原文の新規取り込みはせず、リポジトリ内の仕様 JSON の要約と実コードのみを根拠にする）。根拠が弱い論点は「未確定」として選択肢・根拠の強さ・影響を明記する。
- 本書の範囲外：対戦 AI（探索・評価）の設計・改善。本書は語彙・仕様・テスト・台帳・ルールエンジンの整合性に集中する。

## 全体サマリー

| 分類 | カード | 効果の骨格（要約） | 本番コードでの実装 | 仕様JSONの review 状態 | 主要な欠落 |
|---|---|---|---|---|---|
| 最初の手番条件 | E093 | 各ラウンド、自分の最初の手番に未使用の農場スペースが無ければストックから人物1人を配置できる（任意） | **なし**（ID が `src/` 全体に 0 件） | `bga_checked`／未解決論点なしと記録 | 手番入口フック自体が存在しない。配置先と割当（quota）への影響が仕様上未定義 |
| 最終（直近）手番条件 | C025 | 直前に使ったスペースが累積スペースなら直後に「パンを焼く」 | **なし**（同上） | `bga_checked`／未解決論点なしと記録 | A024 の汎用化で概ね表現可能だが、累積の範囲と発動頻度の解釈が未確定 |
| 配置スキップ | D053 | 各ラウンド1回、2人目の配置をスキップして食料1を得る（その人物は後の手番で配置） | **なし**（同上） | `needs_resolution`（`effects: null`） | スキップと繰り延べを表す状態がエンジンに無い。手番進行は現在「配置済み数と割当」から導出されるため、そのままでは表現不能 |
| 連続配置 | B094 | 「柵の建設」の使用ごとに、その前に木材2を得て、直後に別の人物を1人配置する | **なし**（同上） | `bga_checked`／未解決論点なしと記録 | 「追加配置」を実行する仕組みがエンジンに無い（盤面への人物配置を行う効果ハンドラは本番コードに 0 件）。木材の「前後」タイミングも現行の発動順序と合わない |
| 連続配置 | C042 | 「野菜の種」の使用ごとに直後、他の人物1人を（同スペースに）配置してよい。さらに累積品1を得る | **なし**（同上） | `bga_checked`／未解決論点なしと記録 | 同上。配置先が使用直後のスペース自体（自己占有）である点が通常の合法性検査と衝突する |
| 占有割り込み | D151 | 累積スペース「小劇場」の使用ごとに直後、他の人物を好きなスペースに配置してよい（占有済みでもよい） | **なし**（同上）。トリガー先の `Space` 列挙子自体も未定義 | `needs_resolution` | 占有許可の意味（再実行の有無）、配置の会計処理、スペース自体の同一性がすべて未確定 |

件数まとめ：対象6枚すべてについて、本番コード（`#[cfg(test)]` を除く `src/cards/*.rs` および関連モジュール）にカード定義・効果ハンドラ・テストのいずれも存在しないことを実測した。`data/bga-card-specs/<ID>.json` の `review.implementation_status` は6枚とも `not_started` であり実測と一致する（本書の判定には使っていない）。

派生影響のある近接カード（仕様JSONに同一語彙の断片を持つが未実装）として、A094（`place_unplaced_person`／`allow_occupied`）、D134（次回配置のスキップ）、D150（2人目配置時の条件）、E131（`last_person_of_round`）、C150（`reuse_neighbor_used_space`）、E022／E125（ストックからの人物配置）、A018／C091（`first_person_of_round`）などがある。詳細は「近接カードの棚卸し」節参照。

## 現状アーキテクチャ（実測）

語彙設計の土台として、現在の状態機械・決定プロトコル・手番進行の実測事実をまとめる。

### 決定プロトコル（`src/pending.rs`、本番部 1–568 行）

- 決定は「同時1件のみ」：`Game.pending: Option<PendingDecision>`（`src/model.rs:1231`）。保留中の決定がある間、`available_spaces()` は空を返し（`src/engine.rs:966`）、通常の配置は受け付けられない。
- `PendingKind`（`src/pending.rs:126`）の現行バリアントは `ChooseGain`、`ChoosePayment`、`DelayedWellRelief`、`ChooseTriggerOrder`、`Custom`、`ChooseAnimalPlacement`、`BuildStable`、`PlowFields`、`ImprovementAction`、`BakeBread`、`AfterRenovationBuildStable`、`RoundSpace` の12種。「スペースを選んでワーカーを置く」決定の型は無い。「任意のアクションを得る」系は A024 専用の `BakeBread { source_card, trigger_space }`（`src/pending.rs:217`）のみで、解決時に `engine::bake_bread_max` を直接実行する（`src/model.rs:3399` 付近）。`FreeAction`（`src/engine.rs:506`）に配置系のアクションは無い。
- 継続（続き）は `Continuation`（`src/pending.rs:108`）の3種のみ：`None`、`PostWork { player, resume, completion }`、`RoundSpace`。`PostWork` は労働アクションの効果チェーン途中での中断・再開用で、`ChainStep`（`src/pending.rs:53`：`AfterHarvestBake` → `AfterClayConstruction` → `AfterWorker`）と `ChainPosition`（カード番号・効果番号）で再開位置を保持する。`WorkCompletion`（`src/pending.rs:83`）が元の `Action` を保持し、再開時にスペース使用とワーカー数の帳尻（commit）をちょうど1回だけ行う（`PostWorkResume.space_applied`、`src/pending.rs:66` 付近）。
- 中断時点の状態は「アクション実行済み・commit 前」：`execute_work` 実行後、効果チェーンで決定が発生すると、スペースはまだ `used` に入っておらず、`workers_placed` も進んでいない（`src/pending.rs:88-90` のコメントおよび `commit_pause_decision`、`src/engine.rs:1847`）。この「commit 前に中断できる」性質が、後述の連続配置の設計余地になる。
- 再開検証は厳格：`resolve_pending_and_resume`（`src/model.rs:2197`）は保存時ハッシュとの一致、resume 対象スペースの再検証（`available_spaces_for_resume` または `passive_shared_space_allowed`、自己占有の場合は `space_applied` の明示状態）を行い、失敗時は保留中の決定を壊さず全体を巻き戻す。
- 二重中断（再開中に再度決定が発生）も型付きで処理される（`commit_second_pause`、`src/model.rs:2965` 付近）。したがって「効果 → 追加配置 → その配置の効果 → さらに決定」という連鎖は、原則として1件ずつの保留として表現可能である。
- ヘッドレス実行（ワンショット `apply`）では、決定に `default_resolution()`（`src/pending.rs:353`）が定義されているものだけが自動解決される。現行でデフォルトを持つのは `BuildStable`／`PlowFields`／`ImprovementAction`／`BakeBread`／`AfterRenovationBuildStable`／`RoundSpace` の6種であり、選好を要する決定は正確にエラーになる。新規の決定型を追加する場合は、このデフォルト方針の決定が必須になる（未確定事項 U10）。
- ラウンド開始時の決定は「溜め込み」方式のみ：`dispatch_start_round`（`src/card_events.rs:7174`）は `pause_permitted: false` で実行され、ラウンド開始効果から保留決定は作れない。例外として、ラウンドスペース予約（`RoundSpace`）は `queue_due_round_space`（`src/model.rs:1962`）がラウンド開始後に開始プレイヤー順で1件ずつキューし、通常の労働開始をブロックする方式で処理される。これが「ラウンド開始直後の決定」の唯一の前例である。

### 手番進行と配置の会計（導出式）

- 手番は状態として持たず、導出される：`expected_active_player(start, workers_placed, work_quota)`（`src/engine.rs:2398`）が「開始プレイヤーの次から順に、`workers_placed[p] < work_quota[p]` を満たす最初のプレイヤー」を返す。ラウンド終了条件は全員の `workers_placed == work_quota` で、`next_worker_or_round`（`src/engine.rs:2624`）が判定する。
- `work_quota[p]` はラウンド開始時に `p.family` から固定される（`src/model.rs:1873`。`Player.family: u8` は `src/model.rs:225`）。`workers_placed` はラウンド開始時に 0 にリセットされる（`src/model.rs:1872`）。
- 配置の commit は `commit_worker_placement`（`src/engine.rs:1245`）に集約され、`used` への挿入、占有者数・最初の占有者の記録、`workers_placed[player] += 1`、`first_non_accum_space_used` の記録を同時に行う。
- 「そのラウンドで N 人目」の序数は `workers_placed[player]`（commit 直後の値）として `DispatchContext.worker_ordinal`（`src/card_events.rs:276`）にスレッドされ、エンジン側では `src/engine.rs:934` で渡される。序数連動の既存実装は `AfterWorkerOrdinalAccumulationGain`（A107／A163／E116 等）であり、序数が未知の経路では 0 とされ、効果は何も与えずに失敗する（fail-closed）。
- 不変条件：`workers_placed[p] <= work_quota[p]`（`src/model.rs:3682`）、および検証層の「ラウンド途中で `work_quota` は変化しない」（`src/validation.rs:162`）。増分検証は `DeltaExpectation { worker_delta, used_added }`（`src/validation.rs:113`）で、通常移動は `{1, 1}`（`src/validation.rs:119`）、再開完了セグメントは `{0, 0}`（`src/validation.rs:128`）。`Verdict::Fail` はフォールバックで救済されず即エラーになるため、1手番で配置が2回起きる設計は検証の期待値拡張なしには通らない。
- 占有済みスペースへの通常配置は、受動権限でのみ例外許可される：`passive_shared_space_allowed`（`src/engine.rs:1268`、A025／A026／B151）。条件は「1人だけ使用中・占有者は他人」等であり、自己占有の再配置は明示的に禁止される（ベースルールの「1フェイズに同一スペース2回使用禁止」への準拠としてコメントされている）。
- スペースの合法性は2段：`available_spaces()`（`src/engine.rs:966`）＝公開済み・未使用・追加スペースの排他ルール適用後、に `passive_shared_space_allowed` の例外が OR される（`src/engine.rs:977`、`src/engine.rs:1643-1647`）。
- ラウンド開始時効果の発動順序上の注意：`start_round`（`src/model.rs:1844`）は「決定を持ち越せない」ことを前提にし（`src/model.rs:1848`）、決定が残っていればラウンド開始自体をエラーにする。

### 既存の類例とその限界

| 類例 | 実装場所 | 何を証明するか | 本テーマへの限界 |
|---|---|---|---|
| A024 脱穀板「追加のパン焼き」 | `AfterWorkerSpaceBakeBread`（`src/cards/mod.rs:412`）、ハンドラ `src/card_events.rs:4884`、`PendingKind::BakeBread`（`src/pending.rs:217`） | 「効果チェーン中の決定 → 権利行使（焼成）→ 再開」の往復が既に成立している。ただし行使内容は焼成の固定処理であり、スペース選択を伴わない | `source_card: "A024"` の直書き、焼成可能（かまど有り・穀物有り）でなければ決定を作らないガード（`src/card_events.rs:4900-4926`）が埋め込まれている。C025 への流用には汎用化が必要 |
| A018 車輪鋤「ラウンドの最初の人物」 | ハンドラ `src/card_events.rs:4712` | 「最初の」という条件判定の前例。ただし実装は `actor == start_player`（ラウンドで最初に配置した人物＝開始プレイヤー）であり、各プレイヤー自身の初手番ではない | 仕様述語 `first_person_of_round` の意味が曖昧なまま実装に固定されている。E093 の「あなたの最初の手番」とは別概念であり、混同すると誤実装する |
| A025／A026／B151 の占有例外 | `passive_shared_space_allowed`（`src/engine.rs:1268`）、受動規則 `PassiveRule`（`src/cards/presets.rs:2289` 付近） | 占有済みスペースへの「通常配置」の例外許可は表現可能。commit・占用者管理も通常配置と共通化できる | これは「自分の手番での配置」の例外であり、「効果の途中で他人（自分）の番外として配置する」割り込みとは実行経路が異なる |
| ラウンドスペース予約のキュー | `queue_due_round_space`（`src/model.rs:1962`）、`Continuation::RoundSpace` | ラウンド開始直後・労働開始前の決定を「開始プレイヤー順に1件ずつキュー」する方式が成立している。`available_spaces()` が空になることで労働開始が自然にブロックされる | キュー対象はラウンド開始時点で確定する予約のみ。途中の手番入口で発生する決定（E093／D053）への転用は、評価時点の意味論がずれる |
| 二重中断（再開中の再中断） | `space_applied`（`src/pending.rs:76`）、`commit_second_pause`（`src/model.rs:2965`） | 1つの論理的手番の中で決定が2回発生しても、帳尻（commit）は1回に統一できる | 「commit を2回行う」連続配置（後述）にはこの統一がそのままでは使えず、検証の期待値拡張が必要 |

### 不足している部品（総括）

1. **手番入口フックが存在しない。**「手番が始まった時点」で効果を評価・決定提示する経路が無い。現行の発動サイトは (a) ラウンド開始（決定不可）、(b) 配置実行後・commit 前の効果チェーン、(c) カードプレイ時、の3系統のみ。
2. **人物を盤面スペースに配置する効果ハンドラが存在しない。**「別の人物を置く」系の効果は、エンジン本番コードに実装例が1件も無い（`src/cards/mod.rs:43` の `CardEffect` 列挙子にも配置系は無い）。
3. **繰り延べ（deferred）の状態が無い。**手番進行は `workers_placed < work_quota` の導出式のみで、「今はスキップしたが後で置く」や「次回配置をスキップせよ」（D134）のための持ち越し状態を持たない。
4. **「小劇場」に相当する `Space` 列挙子が無い。**`Space`（`src/model.rs:836`）に小劇場は無く、候補とされる `TravelingPlayers`（`src/model.rs:868`、食料累積・4人盤面）との同一性は未確認（`docs/same-shape-remainder-ledger.md:76-98` 参照）。

## 語彙設計案

以下は提案であり、確定仕様ではない。既存の語彙体系（`docs/bga-card-effect-vocabulary.md` の trigger／predicate／operation、`src/cards/mod.rs` の `CardEffect`、`src/pending.rs` の `PendingKind`）への写像を意識した。

### 述語の設計（条件）

現行の序数述語は散らばっている：仕様JSONには `first_person_of_round`（A018／C091）、`worker_ordinal`（E116 他5件）、`person_is_second_placed_this_round`（D150）、`last_person_of_round`（E131）が混在し、Rust 側は `worker_ordinal`（commit 後の `workers_placed`）と `start_player` 比較（A018）の2通りに実装されている。

提案：序数を単一の述語に統一する前に、意味を3つに分離して名付ける。

| 提案述語 | 意味（定義） | 評価時点 | 対応する `workers_placed` 判定 |
|---|---|---|---|
| `owner_turn_ordinal`（params: `value` = 整数 \| `"first"` \| `"last"`） | 所有者の「今の手番が、そのラウンドで何人目か」。手番入口では「これから置く人物の番号」、配置後評価では「置いたばかりの人物の番号」として読む | 手番入口／配置後（`snapshot` で明示） | 入口：`workers_placed[owner] + 1`、配置後：`workers_placed[owner]`。`first` ≡ 1、`last` ≡ `work_quota[owner]` |
| `is_round_first_person`（既存 `first_person_of_round` の改名候補） | ラウンドで最初に配置した人物（＝開始プレイヤーの1人目） | 配置後 | `actor == start_player && worker_ordinal == 1` |
| `vacant_farmyard_none` | 未使用の農場スペースが無い | 任意時点 | 既存の `farmyard_all_used(player)`（`src/cards/mod.rs:2966`、空タイルに厩があるマスは使用済みとして数える定義）をそのまま流用 |

留意点：

- A018 の現行実装（`src/card_events.rs:4728-4731` の `actor != start_player` 判定）は `is_round_first_person` の意味であり、E093 の「あなたの最初の手番」は `owner_turn_ordinal == first` である。述語名を統一する場合は既存仕様JSON（A018／C091）の意味を変えないこと（未確定事項 U11）。
- 「最終手番」も `owner_turn_ordinal == last` として同じ述語で表せる。C025 が「毎回」か「最終手番のみ」かは述語ではなく発動頻度の解釈問題であり、未確定事項 U3 で切り分ける。

### トリガーの設計（発動時点）

現行トリガーは「ラウンド開始」「配置後」を中心に並ぶが、「手番入口」が欠けている。提案：

| 提案トリガー | 意味 | Rust 側の発動サイト候補 | 決定（保留）の可否 |
|---|---|---|---|
| `turn_entry`（新設） | プレイヤーが手番のアクティブプレイヤーになり、配置を提出する直前 | `apply_with_plans_impl`（`src/engine.rs:1636`）の合法性ゲート前、または `next_worker_or_round`（`src/engine.rs:2624`）で次プレイヤーを確定した直後 | 可（新規 `Continuation` を追加）。ただし後述の課題あり |
| `after_worker_space`（既存流用） | 配置実行後・commit 前の効果チェーン | 現行の後処理チェーン（`src/engine.rs:903` の `dispatch_after_worker_with_previous`） | 可（現行方式どおり） |

`turn_entry` の課題：現在の `apply` 系 API は「プレイヤーが選んだ `Action` を受け取って適用する」入口であり、手番入口で決定を挟むと、その `Action` を継続情報に保存して「差し戻し→行使→元の `Action` 再適用」という往復が必要になる（`WorkCompletion` と同型の持ち越し）。代替案として、決定提示を「次プレイヤー確定時」にキューする方式（`RoundSpace` 前例の拡張）もあるが、評価時点が実際の手番開始より早くなる（条件が手番開始までに変わる場合の意味論ズレ）。どちらの方式を採るかは未確定（U2、および D053 の提示時点 U5 と共通の問題）。

### 操作の設計（効果ステップ）

仕様JSON語彙（`effects[].steps[]`）と Rust 側の対応を想定した提案：

| 提案操作 | params | 意味 | Rust 側の対応候補 |
|---|---|---|---|
| `grant_action`（既存拡張） | `action: "bake_bread"`、`matcher`（累積の範囲） | 直後に焼成権を与える | `PendingKind::BakeBread` の汎用化（`source_card` をパラメータ化）。新規 `CardEffect` は「累積マッチャ付き焼成」として末尾追加 |
| `place_additional_worker`（新設） | `target: { kind: "any_free_space" \| "trigger_space" \| "any_space", space? }`、`allow_occupied: bool`、`execute_space_action: bool`、`person_source: "next_quota" \| "from_supply"` | 効果チェーンの途中で、追加の人物配置を決定・実行する | 新規 `PendingKind::PlaceAdditionalWorker`。候補スペースは決定作成時に列挙し、解決時にも再検証する（B016 の厩建設と同型） |
| `skip_person_placement`（新設） | `which: { ordinal: 2 }`、`defer: true`、補償は通常の `gain_resource` ステップで表現 | 指定した序数の配置をスキップし、人物を後の手番に繰り延べる | 繰り延べ状態（後述）を新設。提示は `turn_entry` 決定としてキューする |
| `place_person_from_supply`（新設） | `destination`、`quota_effect`（いずれも未確定、U1） | ストックの人物を盤面／家族に加える | 既存の家族増員（`grow`、`src/engine.rs:3718`）とは別系統の新設が必要見込み |

`AccumulationMatcher`（`src/cards/mod.rs:1366`）には「任意の累積」というバリアントが無い（`BuildingMaterials`／`Wood`／`Food`／`NonWoodGoods`／`Livestock`／`Space(Space)` の6種）。C025 を「全ての品物累積」として表すには `AnyGoods` のようなバリアントの末尾追加が必要。家畜市場は `Space::accumulation()` が `None`（`src/model.rs:953`）で家畜台帳側のため、「累積スペース」の範囲に家畜市場を含むかは別途の解釈が要る（U3）。

### 繰り延べ状態の設計（D053／D134 共通）

手番進行の導出式（`workers_placed < work_quota`）を壊さずに「スキップして後に置く」を表す最小案：

- `PublicState` に `deferred_placements: Vec<u8>`（プレイヤーごとの繰り延べ残数）を追加する（`serde(default)`＋空なら省略、の既存パターンに従う。例：`space_occupant_owner`、`src/model.rs:1010` 付近）。
- スキップ時：`workers_placed[p] += 1`（手番は消費したことにする）＋`deferred_placements[p] += 1`（置くべき人物が1人残る）。
- 手番導出の残数判定を「`work_quota[p] - workers_placed[p] + deferred_placements[p] > 0`」に一般化する（`expected_active_player` は検証層と共用される単一実装のため、シグネチャ変更の影響範囲を明示すること）。
- 配置時：通常割当が残っていれば通常分から、無ければ繰り延べ分から消費する。ラウンド終了（収穫・次ラウンド開始）条件も「全員の残数0」への一般化が必要（該当箇所：`src/engine.rs:1743`、`src/model.rs:2406`、検証層、`src/validation.rs:1916` 付近ほか）。
- 順序の意味：繰り延べ分は通常の手番が全て終わった後に、開始プレイヤー順の巡回で置かれる形になる。「次の自分の手番で置く」という読み方（D053 の仕様メモの書き方）とは順序が異なるため、公式解釈の確認が要る（U5）。

### 連続配置の会計設計（B094／C042／D151 共通）

「追加配置」の人物の出所と割当への影響で、会計は3通りに分岐する。現行の不変条件（検証の増分期待値 `{worker_delta: 1, used_added: 1}`、および `workers_placed <= work_quota`）と両立する形は (a) のみである。

| 案 | 意味 | `workers_placed` | 検証との整合 | 備考 |
|---|---|---|---|---|
| (a) 次の割当人物の先行配置（推奨候補） | 効果の途中で「次の自分の人物」を今置く。通常の手番の人物＋追加の人物で計2人置かれ、以降の自分の手番はその分減る（割当総数は不変） | 追加配置でも +1（論理的手番全体で +2） | 増分期待値を `{worker_delta: 2, used_added: 1..=2}` のような新期待値として追加すれば可能。`DeltaExpectation`（`src/validation.rs:113`）の拡張が必要 | 「別の人物」という文言とも整合する（自分の次の未配置人物）。ただし公式解釈の裏付けは無い（U6） |
| (b) 割当外の追加人物が全アクションを実行 | ストック／新生児などの余剰人物が置かれ、スペースのアクションも実行する | 増加しない（または `family` 自体を増やす） | `work_quota` 不変の検証（`src/validation.rs:162`）と `workers_placed <= work_quota` の下では、割当超過分の「置いたこと」の記録場所が別途必要 | 人物の供給源（誰が置くのか）の根拠が仕様に無い |
| (c) トークンだけ置く（アクション不実行） | スペースに人物を立てるだけで、累積の受け取り・カードプレイ等のアクションは発生しない | 増加しない | `used` と占有者数の扱い（他人が既にいるスペースで何が起きるか）を別途定義する必要がある | D151 の「占有されていてもよい」は (c) と相性が良いが、仕様テストは逆の解釈も許容するデータになっている（U7） |

実行経路上の注意（実測に基づく）：決定が作られる時点ではトリガースペースはまだ `used` にも占有者数にも入っていない（commit 前）。このため C042 の「使用直後のスペース自体に追加配置」は、候補列挙の時点では「まだ空いているスペース」として見える。逆に言えば、候補の列挙・再検証ロジックは「commit 前の状態」を前提に設計しなければならず、`available_spaces_for_resume`（`src/engine.rs:977`、commit 前提のフィルタ）とは別に「トリガー自身をどう扱うか」を明示する必要がある。追加スペースの排他ルール（2人用4択の排他等）も commit 前状態では判定がずれるため、候補列挙時の扱いに注意が要る。

連鎖の扱い：追加配置が通常の配置として実行されれば、その配置に対する後処理（他カードの「配置後」効果）が再帰的に発動するかどうかが次の問題になる。現行の再開スキャンは「元の `Action` の効果チェーンの残り」を進める設計であり、追加配置を独立した論理的手番として挟むには、再開位置の管理（`ChainPosition`）に「追加配置セグメント」をどう織り込むかの設計が要る。イベント予算（`DEFAULT_EVENT_BUDGET`）による無限連鎖の遮断は現行機構で担保される見込みだが、追加配置が追加配置を誘発する自己増殖シナリオのテストが必要になる。

### 占有スペース配置の設計（D151）

- 通常配置の例外許可（`passive_shared_space_allowed`）は「1人だけ使用中・他人・同一スペースの再配置禁止」という制限付きであり、D151 の「占有されていてもよい（人数・占有者・自己占有の制限なしと読める）」とは条件が異なる。しかも D151 は自分の手番中の通常配置ではなく、効果チェーン中の割り込み配置であるため、受動権限の流用では足りない。
- 設計上の分岐は会計案 (a)/(c) と直結する：(a) 案では占有済みスペースでも「全アクション再実行」となり、累積の二重受け取り・カードプレイの二重実行等が発生しうる。(c) 案では再実行は無いが、占有者数の会計と `used` の意味を定義し直す必要がある。
- 候補スペースの列挙は、決定作成時点で「公開済みスペース − （除外条件）」として offered list を固定し、解決時に再検証する型（B016 前例：`AfterRenovationBuildStable { cells }`、`src/pending.rs:228`）が安全である。

## カード別詳細

### E093 牽引役（Motivator）— 最初の手番条件

- 仕様の要約（`data/bga-card-specs/E093.json`）：各ラウンド1回、自分の最初の手番に「未使用の農場スペースが無い」場合に限り、任意でストックの人物1人を配置できる。トリガー `first_turn_of_round`、条件 `no_unused_farm_spaces`、ステップは `other`（`place_person_from_supply`）。テスト契約は `E093-normal`／`E093-spaces-available`／`E093-multiple-rounds`（`data/bga-card-tests/E093.json`）で、期待値は「ストックの人物が減る」「農場スペースが有る場合は配置されない」「複数ラウンドで毎回発生する」。
- 実測：本番コードに定義なし。「手番入口」フック自体が存在せず、`farmyard_all_used`（`src/cards/mod.rs:2966`）という条件部品だけが既にある。
- 設計案：述語は `owner_turn_ordinal == first` かつ `farmyard_all_used(owner)`。発動は `turn_entry` 決定として提示し、解決で人物を加える。提示を `apply_with_plans_impl` 入口のゲート前で行う案と、次プレイヤー確定時にキューする案がある（U2）。
- 未定義のままでは設計できない点（U1）：配置先（農場の空きマスか、家族への加入か）と、ラウンド内の割当への影響（そのラウンド中に行動できる人物になるのか、新生児扱いで次ラウンドからなのか）。テスト契約は「ストックが減る」ことしか検証しておらず、配置先を固定していない。`work_quota` はラウンド開始時に `family` から固定されるため（`src/model.rs:1873`）、「そのラウンドで行動できる」解釈を採る場合は割当の扱い（繰り延べ状態とは別の「今ラウンドの追加割当」）の新設が必要になる。

### C025 蒸気機械（Steam Machine）— 直近手番条件

- 仕様の要約（`data/bga-card-specs/C025.json`）：労働フェイズで直前に使ったスペースが累積スペースの場合、その直後に「パンを焼く」を得る。トリガー `after_worker_space`、条件 `worker_space_used`（`space: accumulation_any`）、ステップ `grant_action: bake_bread`、`optional: false`、頻度 `every_use`。テスト契約は `C025-normal`（森林使用で焼成付与）／`C025-non-accumulation`（畑使用では付与なし）／`C025-points`（1点）。
- 実測：本番コードに定義なし。ただし同型の A024 が実装済みであり、差分は (1) 対象スペースの指定方法（固定リスト → 「任意の累積」マッチャ）、(2) 発動頻度の解釈、(3) 焼成できない場合の扱い、の3点に集約される。
- 設計案：`AccumulationMatcher` に `AnyGoods` 相当を末尾追加し、A024 のハンドラをマッチャ対応に一般化する（`source_card` の直書き除去を含む）。焼成の決定型は既存の `PendingKind::BakeBread` を共用できる。
- 未確定点：仕様 JSON の `every_use` は「配置のたびに（累積なら）毎回」を支持するが、「自分の最終手番のスペースが累積ならその直後」という読み方も文面からは排除できない（U3）。テスト契約は単一配置のケースしか固定しておらず、複数配置時の回数を検証していない。焼成できない状態（かまど無し・穀物0）での扱いも、A024 の「決定を作らない」ガードをそのまま流用するのか、必須効果として決定を出すのかが決まっていない（U4）。なお「最終手番のみ」という読み方を採る場合の述語は `owner_turn_ordinal == last` で表せるため、解釈の確定は後付け可能である。

### D053 茶屋（Tea House）— 配置スキップ

- 仕様の要約（`data/bga-card-specs/D053.json`）：各ラウンド1回、2人目の人物の配置をスキップして代わりに食料1を得られる。ただし `effects: null` で `review.status: needs_resolution`、未解決論点として「スキップした人物がそのラウンドで失われるかどうか」「労働フェイズでの正確なタイミング」が明示されている。テスト契約はコスト・前提条件の確認のみ（`D053-cost-prereq`）。
- 実測：本番コードに定義なし。スキップも繰り延べも表す状態がエンジンに無い（手番進行は導出式のみ）。
- 設計案：本書「繰り延べ状態の設計」のとおり、`deferred_placements` の新設＋手番導出式の一般化。提示は `turn_entry` 決定（`owner_turn_ordinal == 2` の入口で「スキップして食料1を得るか」を問う）として設計する。スキップ受諾時は「補償（食料1）＋繰り延べ登録＋手番消費」の3点を原子的に行い、元の `Action` は破棄する。
- 影響範囲：手番導出式は検証層と共用される単一実装（`src/engine.rs:2398` のコメントが明示）であり、ラウンド終了判定も複数箇所に散らばる。繰り延べ分の配置順序（通常手番の後で巡回するか、次の自分の手番に前倒しされるか）はルール解釈に依存する（U5）。なお同じ繰り延べ機構は D134（次回配置のスキップ、必須）にも共用できる。

### B094 家畜警護（Stock Protector）— 連続配置＋事前獲得

- 仕様の要約（`data/bga-card-specs/B094.json`）：「柵の建設」使用ごとに、その前に木材2を得て、直後に別の人物を1人配置する。トリガー `on_action_space_use`（対象スペース「柵の建設」）、ステップは `gain_resource: wood 2` と `grant_action: additional_worker_placement`、頻度 `per_use`。テスト契約は `B094-build-fences-wood-and-extra-worker`（木材+2と追加配置1回を期待）。
- 実測：本番コードに定義なし。「配置後」チェーンで木材を付ける部品は揃っているが、「配置前」に付与する労働用フックは無い（`TriggerPhase::Before` はカードプレイ時のみに使われる）。柵の建設コストは `execute_work` 内の `build_pastures`（`src/engine.rs:3019`）で支払われるため、「前に木材2を得る」を文字どおり採ると、木材2が柵の支払いに使えることになり、合法手の列挙（`can_fence`、`src/engine.rs:733`）側にも波及する。
- 設計案：木材付与は「配置前フックの新設」か「配置後への近似」かの二択（U9）。追加配置は `place_additional_worker` 操作として設計し、会計案 (a)（次の割当人物の先行配置）を推奨候補とする（U6）。
- 未確定点：追加配置の対象範囲（任意の空きスペースか）、追加配置自体が「柵の建設」だった場合の再発動可否（連鎖の上限はイベント予算で歯止め可能だが、意味論としての可否が要る）。

### C042 激しい空腹（Ravenous Hunger）— 同一スペースへの連続配置

- 仕様の要約（`data/bga-card-specs/C042.json`）：「野菜の種」使用ごとに直後、他の人物1人を配置してよい。さらに累積品1を得る。トリガー `action_space_used`、条件はスペース名「野菜の種」、ステップは `grant_action`（`additional_worker: true`）と `gain_resource`（累積品1）。テスト契約は2件ともプレイ可否の確認のみで、効果そのものを検証していない（`data/bga-card-tests/C042.json`）。
- 実測：本番コードに定義なし。配置先が「使用直後のスペース自体」である点が本テーマで最も特殊であり、commit 前の中断状態（スペース未使用・占有者未記録）を利用しないと通常の合法性検査で弾かれる。自己占有への再配置を禁止する現行ルール（`src/engine.rs:1294` の自己再入禁止）とは別経路の設計が要る。
- 設計案：`place_additional_worker` の `target.kind: "trigger_space"` として設計する。「累積品1の追加獲得」は配置とは独立した通常の獲得ステップとして表現できるが、「追加配置がアクション再実行か否か」で「野菜の種」の二重取得の有無が変わる（U6／U7 と共通）。
- 留意点：テスト契約が効果を固定していないため、設計確定後にテスト契約の追補が前提になる。

### D151 スピンドクター（Spin Doctor）— 占有スペース割り込み

- 仕様の要約（`data/bga-card-specs/D151.json`）：「小劇場」使用ごとに直後、他の人物を好きなアクションスペースに配置してよい（占有済みでもよい）。トリガー `on_action_use`、条件はスペース名 `small_theater`、ステップは `other`（`allow_occupied: true`）。`review.status: needs_resolution` で、未解決論点に「`action_space_name` 述語の形式化」「占有スペース配置の正式定義（通常の配置ルールとの相互作用）」「追加アクションか無料配置か、同一スペース可否」が挙がっている。テスト契約は占有先配置・空き先配置・辞退・他スペース無効の4件（`data/bga-card-tests/D151.json`）で、「人物がもう1人置かれる」ことは固定しているが、会計（割当を消費するか）は固定していない（辞退時も他アクション時も「利用可能人数」が減るデータになっており、読み取りが一意でない）。
- 実測：本番コードに定義なし。さらにトリガー先のスペース自体が `Space` 列挙子に無く、仕様JSON側の表記もカード間で揺れている（`small_theater` という文字列。関連は B155／D143／E166 の4枚で、`docs/same-shape-remainder-ledger.md:76-98` が「小劇場＝`traveling_players` の同一性未確認」と明示している）。対象は4人戦のみ（仕様JSONの eligibility）。
- 設計案：会計と候補列挙の設計自体は B094／C042 と共通化できる（`place_additional_worker` の `target.kind: "any_space"`＋`allow_occupied: true`）。ただし (1) スペースの同一性確定と `Space` への追加の要否、(2) 占有先でのアクション再実行の有無、(3) トリガースペース自体を対象にできるか、の3点が先行する（U7／U8）。

## 近接カードの棚卸し（同じ語彙を必要とする周辺）

仕様JSON 840枚を走査し、上記6枚以外で同一テーマの語彙断片を持つものを抽出した（実装有無は `src/` 全体の ID 出現で実測）。

| カード | 仕様JSON上の関連語彙 | 本番コード | 本テーマとの関係 |
|---|---|---|---|
| A018 車輪鋤 | `first_person_of_round` 述語 | 実装済み（開始プレイヤー意味で固定） | 「最初の」の意味論の前例であり混同源でもある（U11） |
| C091 | `first_person_of_round` 述語 | なし | 同述語の第2の利用者。改名する場合は両方に影響 |
| E116 刃付き櫛 | `worker_ordinal` 述語×5 | 実装済み（`AfterWorkerOrdinalAccumulationGain`） | 序数の配線（`worker_ordinal`）の前例として流用可能 |
| A107／A163 | 同上（序数連動） | 実装済み | 同上 |
| D150 神の配偶者 | `person_is_second_placed_this_round`＋「最初の人物を家に戻す」 | なし | 「2人目」の条件は序数で表せるが、人物の帰還（配置の取り消し）は別機構。D053 の序数条件と共通 |
| E131 市場名人 | `last_person_of_round` 述語 | なし | 「最終手番」の第2の利用者（C025 の最終読みと共通の述語が要る） |
| D134 牡蠣喰い | 「釣り使用ごとに得点1、ただしそのラウンドの次の人物配置をスキップ（後の手番で配置可）」 | なし | D053 と同じ繰り延べ機構の必須版。設計は共用できる |
| A094 眠そうな人夫 | `place_unplaced_person`（`destination: any_action_space`、`allow_occupied: true`） | なし | D151 とほぼ同型の追加配置。語彙は既に仕様側に存在し、Rust 側の型が無い |
| C150 | `right_neighbor_last_used`＋`reuse_neighbor_used_space`（`allow_occupied: true`） | なし | 占有再使用の別形態。他プレイヤーの直近配置を参照する点が特殊 |
| A129／B130／C023 | `use_other_space_with_same_person` 等（既占有でもよい変種あり） | なし | 「1人で2スペース」系。連続配置とは人物の出所が異なるため同一機構にはできない |
| E022／E125 | `grant_action: place_person`／`from_stock: 1` | なし | E093 と同系統の「ストックから配置」。配置先・会計の解釈が共通化できる |
| B161 | `your_turn_in_work_phase` トリガー | 実装済み（ただし実装は配置後スキャン） | 「手番」トリガーの既存表記。`turn_entry` 新設時の既存語義との整理が要る |

述語・トリガーの出現実測（仕様JSON 840枚）：`first_turn_of_round` トリガーは E093 のみ1件、`your_turn_in_work_phase` は3件、`first_person_of_round` 述語は2件、`worker_ordinal` は5件、`last_person_of_round` は1件。新たな語彙の追加は影響範囲が限定的である。

## 表記の不整合（仕様JSON側の是正候補）

1. スペース名の表記揺れ：B094 は日本語スペース名「柵の建設」、C042 は「野菜の種」、D151 はスラッグ `small_theater` を条件パラメータに使う。Rust 側の `Space` 列挙子（`src/model.rs:836`）に対応付ける正規のスラッグ表記への統一が望ましい（対象カード実装時の前提作業）。
2. C042 のステップは `grant_action` のパラメータに `space: "野菜の種"` と `additional_worker: true` を同居させており、対象スペースと追加配置の意味が1ステップに混ざっている。上の `place_additional_worker` 操作への分離を推奨する。
3. D053 は `effects: null` のまま `needs_resolution` で、スキップの語彙が存在しない。U5 の解釈確定後に形式化する（本書の設計案はその下敷き）。
4. C042 のテスト契約は効果を検証していない（プレイ可否のみ）。設計確定後に効果テスト契約の追補が必要。

## 未確定事項（人間の判断が必要な点）

| 番号 | 論点 | 選択肢 | 根拠の強さ | 決まらない場合の影響 |
|---|---|---|---|---|
| U1 | E093 の人物の配置先と割当への影響 | (i) 農場マスへの配置でそのラウンドの行動には使えない（人数だけ増える）、(ii) 家族に加入し次ラウンドから行動可能、(iii) そのラウンドの追加割当として行動可能 | 弱い（仕様JSON・テスト契約とも配置先を固定していない）。公式ルール／BGA の一次資料での確認が必要 | 配置先と割当の状態設計が決まらない。E022／E125 の解釈にも波及 |
| U2 | E093（および D053）の提示時点 | (a) 手番入口で決定提示（`Action` 持ち越しが必要）、(b) 次プレイヤー確定時にキュー（`RoundSpace` 前例） | 中程度（(b) は前例がある一方で評価時点がずれる） | `Continuation` の新設要否と `apply` API の往復設計が変わる |
| U3 | C025 の発動頻度と「累積」の範囲 | 頻度：毎配置発動／最終手番のみ発動。範囲：品物累積のみ／家畜市場を含む | 頻度は「毎配置」がやや有利（仕様JSON の `every_use` とテスト契約）。範囲は弱い | 述語は共通化できるため後付け可能だが、テスト契約の期待値が変わる |
| U4 | 焼成できない場合の C025 | (a) A024 型のガードで無言で解決、(b) 決定を出して辞退可能にする、(c) 決定を出して必須として扱う | 弱い（A024 のガードはコメント上「仕様の条件ではない」と明記されている設計判断であり、C025 にそのまま適用できる根拠は無い） | 必須／任意の語彙（`optional`）とハンドラのガード設計が変わる |
| U5 | D053 の繰り延べ順序とタイミング | 配置順序：通常の全手番の後／次の自分の手番。提示時点：2人目の手番入口で受諾可否を問う形が自然だが要確認。家族2人の場合に繰り延べ分でラウンドが延びるか | 弱い（仕様JSON が `needs_resolution` で論点を明示済み） | 繰り延べ状態の設計（本書案は「通常手番の後」前提）と手番導出式の一般化範囲が変わる。D134 にも波及 |
| U6 | 追加配置の会計と連鎖 | 会計：(a) 次の割当人物の先行配置、(b) 割当外の人物、(c) トークンのみ。連鎖：追加配置の後処理効果の再帰可否、追加配置で同種効果を再度誘発できるか | (a) は現行の不変条件と両立する唯一の案として中程度の技術的根拠があるが、ルール上の根拠は無い | 検証の期待値拡張、resume スキャンの織り込み方、テストの前提が変わる。B094／C042／D151 共通 |
| U7 | 占有先配置でのアクション再実行 | 再実行する／しない。トリガースペース自体を対象にできるか | 弱い（D151 の仕様JSON が論点として明示済み。テスト契約は「人が置かれる」ことしか固定していない） | `execute_work` の再実行要否と commit の扱いが変わる |
| U8 | 「小劇場」スペースの同一性 | `TravelingPlayers` と同一か、別スペースか | 弱い（`docs/same-shape-remainder-ledger.md:88` が未確認と明示。E166 の仕様メモも同一性を疑問視） | `Space` 列挙子と4人盤面構成への追加要否が決まる。B155／D143／E166 に波及 |
| U9 | B094 の木材2の付与時点 | 配置前（柵の支払いに使える）／配置後（近似） | 中程度（仕様JSON の注記は「before」を明示するが、一次資料側の確認は本書では未実施） | 配置前を選ぶと合法手列挙（`can_fence`）への波及とBeforeフック新設が必要 |
| U10 | 新規決定型のヘッドレス・デフォルト | 追加配置は「辞退」をデフォルトにするか「先頭候補」を取るか。E093 は「辞退」、D053 は「スキップしない」が自然候補 | 設計判断（ルール解釈ではない）。A024 は「取る」がデフォルト、B016 は「辞退」がデフォルトと既に混在している | ワンショット `apply` パスの挙動と固定シード再現の期待値が変わる |
| U11 | 「最初の」の意味論の整理 | 既存 `first_person_of_round`（A018＝開始プレイヤー）を改名し、所有者初手番を別述語にするか、現名のまま意味を文書で切り分けるか | 中程度（実装側の意味は固定済み。仕様側の2利用者 A018／C091 の意味の同一性は未確認） | 述語改名を採る場合は仕様JSON・語彙文書・検証ゲートとの整合作業が別途必要 |

## 優先度別の次アクション

本書自体は設計文書の追加のみであり、以下の実装は別 Issue（1 Issue = 1 ブランチ = 1 PR）で実施する前提で列挙する。

### P0：解釈確定と仕様JSONの形式化（エンジン変更なし）

1. U1・U3・U5・U7・U8 について、公式ルール／BGA 一次資料での確認結果を Issue に記録し、人間の判断を得る（推測で確定しない）。
2. 確定した解釈に基づき、6枚の仕様JSONを形式化する：D053 の `effects: null` 解消、C042 のステップ混在の分離、スペース名表記のスラッグ統一（`docs/bga-card-effect-vocabulary.md` への追記を含む）。
3. C042 のテスト契約に効果検証ケース（追加配置の成立・辞退・累積品の獲得）を追補する設計を固める。

### P1：エンジン共通部品の新設

4. `turn_entry` の発動サイトと `Continuation` の拡張（U2 の決定に従う）。`RoundSpace` キュー方式を採る場合の評価時点の意味論ドキュメント化を含む。
5. `deferred_placements` 状態の新設と、手番導出式・ラウンド終了判定・検証層の一般化（保存互換は `serde(default)` パターン。`src/model.rs:1872` 付近の初期化と `src/validation.rs:1916` 付近の終了判定の追随を含む）。
6. `PendingKind::PlaceAdditionalWorker` の新設（候補固定＋解決時再検証、ヘッドレス・デフォルト方針 U10 の決定）。`apply_pending_resolution`（`src/model.rs:3025`）への解決時実行の配線。
7. 検証層への新期待値の追加（追加配置を含む論理的手番の `worker_delta`／`used_added` の扱い）。`DeltaExpectation` の拡張を含む。
8. （U9 で配置前を選ぶ場合）労働アクション前の効果フックの新設と、合法手列挙側（`can_fence` 等）への波及対応。

### P2：カード実装（部品の依存順）

9. C025（既存の焼成決定の汎用化のみで最小）→ B094／C042（追加配置の共通部品を使用）→ D151（U8 の解決後）→ E093／D053（`turn_entry` 部品を使用）。
10. 各カードについて、仕様JSON のテスト契約に対応する Rust テスト（正常系・条件外・辞退・連鎖・保存／再演・固定シード再現）を同 PR に添える。

### P3：近接カードへの波及対応

11. A094（追加配置）、D134（必須スキップ）、E131（最終手番述語）、E022／E125（ストック配置）の順で、共通部品の上への実装可能性を評価する。A018／C091 の述語整理（U11）を採る場合は、仕様JSON と語彙文書の改名をこの段階で一括して行う。

## 検証コマンド

基準コミット（`main` = `2cd95f770532cf68e980952d6d011074650e87f3`）における再現手順：

```bash
# カードIDの実装有無の実測（src/ 全体で 0 件であること）
grep -rn -E '"(E093|C025|D053|B094|C042|D151)"' src/ --include='*.rs'   # 何も出力されない

# 仕様JSONの状態確認
python -c "import json; [print(c, json.load(open(f'data/bga-card-specs/{c}.json'))['review']) for c in ['E093','C025','D053','B094','C042','D151']]"

# Python検証ゲート3本（errors が空であること）
python scripts/validate_bga_card_specs.py
python scripts/card_verification_blockers.py
python scripts/validate_card_catalog.py --report /tmp/catalog-report.json
```

注：本調査環境（Windows）では `python3` が Microsoft Store のスタブを指し実行できないため `python`（Python 3.12）で実行した。ゲート script 自体は Python 3.10+ 前提であり、解釈器名の差異のみである。

## 検証結果

- Python検証ゲート3本はすべてエラー0件（`validate_bga_card_specs.py`、`card_verification_blockers.py`、`validate_card_catalog.py` ともに出力中の `errors: []`／`problems: []` を確認済み。いずれも文書追加前のクリーンな `main` でも通過することを確認した）。
- 本書の追加のみでソースコード・`data/` は変更していない（成果物は本ファイルの新規追加のみ）。

## 既存記述との相違に関する報告

- `docs/archive/DEEPAI_PROGRESS.md:273,527` は E093 を「ラウンド最初の手番条件」として実装済みのように記録しているが、現行 `main` の本番コードには E093 の定義が存在しない。同文書は削除済みの旧モノリス実装時代の進捗ログであり、現行のモジュール構成（`src/cards/band_*.rs`、`src/cards/presets.rs`）への移植対象から外れたものと推測される。現行 `main` を正本とする本書の実測（不在）と相違するため、ここに報告する。
- `data/bga-card-base-ledger.csv` の6枚の `implementation_status` はいずれも `not_started` で実測と矛盾しないが、判定には使用していない（列自体が巻き戻っているため）。
