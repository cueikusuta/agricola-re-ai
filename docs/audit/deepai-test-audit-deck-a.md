# DeepAI テスト監査レポート — A帯主要カード67枚（テスト網羅性・境界条件）

- 対象リポジトリ: `cueikusuta/agricola-re-ai`
- 基準コミット（`origin/main`）: `2cd95f770532cf68e980952d6d011074650e87f3`（Merge pull request #636、2026-12-10）
- 監査日: 2026-12-10（基準コミット時点）
- 成果物種別: 調査・設計・監査レポート。本PRでは本ファイルの新規追加のみを行い、ソースコードと `data/` は変更していない。
- ルール正本: 2016年改訂版 Lookout 公式ルール（本監査では実コード・仕様JSON・コード内コメントに記録された典拠表示のみを根拠とし、公式PDF・カード画像・カード原文の新規取り込みはしていない。`AGENTS.md` 6項）。

## 1. 対象範囲と実測方法

### 1.1 「実装済み67枚」の確定方法

`data/bga-card-base-ledger.csv` の `implementation_status` は巻き戻っているため判定に使わず、基準コミット時点の `src/cards/*.rs` 本番コード（`#[cfg(test)] mod` を除く）で実測した。

- 実測手順: `src/cards/*.rs` の各ファイルについて `#[cfg(test)] mod` の範囲（ブレース対応で特定）を除外し、本番部に現れる `"Axxx"` 文字列リテラルを列挙した。
- 結果: 相異なる67 ID が本番部にだけ現れ、`#[cfg(test)]` 部にだけ現れる A ID は0件だった。すなわち「テストだけが存在するが本番定義がない A カード」はこの範囲にはない。
- 定義サイト（初出）内訳: `src/cards/presets.rs` 37枚、`src/cards/band_a.rs` 25枚、`src/cards/after_worker_space.rs` 5枚。
- 種別内訳（コード定義で確認）: 小改善（Minor Improvement）34枚、職業（Occupation）33枚。
- 対象67 ID: A001 A002 A005 A008 A012 A015 A018 A019 A021 A023 A024 A025 A026 A032 A036 A037 A038 A042 A044 A047 A049 A050 A051 A052 A062 A063 A065 A066 A067 A068 A075 A077 A078 A080 A085 A087 A088 A090 A098 A099 A101 A104 A106 A107 A109 A110 A112 A116 A117 A118 A119 A121 A122 A125 A133 A134 A135 A140 A143 A145 A146 A151 A152 A153 A155 A157 A163

台帳・仕様側の状態表示との乖離（参考。いずれも「コードに定義がある」事実の判定には使わない）:

| 典拠 | 67枚の分布 | 備考 |
|---|---|---|
| `data/bga-card-base-ledger.csv` `implementation_status` | implemented 18 / not_started 49 | コード定義がある49枚を `not_started` と表示 |
| `data/bga-card-specs/Axxx.json` `review.implementation_status` | implemented 22 / in_progress 7 / tested 5 / not_started 33 | 同様に33枚が `not_started` のまま |
| `scripts/card_verification_blockers.py` 出力 | blocked に A005 を含む | A005 はコード定義があるが検証ブロッカーに残っている（§5.1） |

### 1.2 突き合わせた5点と分類軸

各カードについて以下を突き合わせた。

1. カード定義（`src/cards/*.rs` 本番部）: 種別・コスト・印刷点・`use_limit`・`post_play`・効果 variant・前提条件（`Prerequisite`）。
2. イベント配線: その `CardEffect` variant を本番で処理するハンドラ（主として `src/card_events.rs` の `handle_*`／dispatch、`src/cards/mod.rs` の旧経路関数、`src/harvest.rs`・`src/model.rs`・`src/engine.rs` の計画駆動／消費側）。「定義はあるが本番経路で発火しない（休眠・no-op）」ものはこの軸で検出した。
3. `src/cards/` 内単体テスト（および `src/` 配下他モジュール内の単体テスト。実態として後者が多いため区別して数えた）。
4. `tests/` 統合テスト。
5. テスト契約 `data/bga-card-tests/Axxx.json`（全67枚にファイルあり）と仕様 `data/bga-card-specs/Axxx.json`（全67枚にあり）。

テストの観点は次の6分類で評価した: 発動（肯定ケース）／非発動（否定ケース）／コスト（不足時拒否・支払い後の状態）／前提条件（境界の両側）／人数制限（2・3・4人の扱い）／境界条件（閾値・段数・上限・下限）。加えて、契約ケースの意味的な写像（Rust テストが契約の setup→expected を再現しているか）と、本番経路（エンジン通し）で検証されているかを別軸で見た。

### 1.3 数値の数え方（再現可能性）

- 「名前付きテスト数」: `src/**/*.rs` と `tests/**/*.rs` 中で、テスト関数名に当該カードID（小文字化）を含むものの数。関数名への言及がない汎用テスト（例: `m2_on_play_handlers_produce_observable_gains_via_production_path`、`m6_passive_branches_produce_observable_effects_via_production_path`）や、関数名にIDを含まないが本文でカードを参照するテストは数えないため、**過小評価**である（例: A063 は名前付き0でも本文参照のテストが2件ある）。詳細表の判定はこの数値だけで決めず、本文参照と汎用テストも含めて個別に確認した。
- 契約ケース総数: 67ファイル合計156ケース。ケースIDが Rust コード中に文字通り言及されるものは30件（19.2%）。ただし言及の有無と意味的なカバーは別で、IDを書かずに同一状況を検証しているテストも多い。§4では「文字通り未言及」と「意味的に未カバー」を分けて論じる。
- 契約ケースの `scope` 分布: `effect_only` のみ 64枚、`legal_play` のみ 2枚（A087, A125）、混在 1枚（A038）。`legal_play` は「出せるか」までを契約に含むケースである。

## 2. 全体サマリー

### 2.1 判定分布（67枚）

判定基準: ○十分 = 発動・非発動・境界に加え該当する軸（コスト／前提／人数）の検証があり、本番経路でも確認されている。△概ね = 中核は検証済みだが軸の欠落・経路の偏り・契約との細部不一致がある。×不足 = 境界・否定・コスト/前提/人数のいずれかが実質未検証、または契約と数字が合わない。✕重大 = 効果が本番で発火しない／効果自体が無い／本番経路で死んでいる。

| 判定 | 件数 | カード |
|---|---|---|
| ○ 十分 | 20 | A015 A018 A019 A021 A023 A024 A025 A047 A066 A068 A078 A087 A104 A112 A117 A121 A134 A135 A140 A153 |
| △ 概ね（軸の欠落あり） | 26 | A012 A026 A038 A042 A044 A049 A050 A051 A052 A063 A065 A075 A085 A088 A099 A101 A106 A107 A109 A110 A116 A118 A119 A122 A143 A155 |
| × 不足 | 16 | A001 A002 A005 A008 A032 A036 A062 A067 A077 A080 A098 A125 A133 A145 A146 A163 |
| ✕ 重大（無効・休眠） | 5 | A037 A090 A151 A152 A157 |
| 合計 | 67 | |

### 2.2 問題の分類別内訳（重複あり）

| 分類 | 件数 | 対象（代表） |
|---|---|---|
| 定義はあるが本番で発火しない（休眠 no-op ハンドラ） | 3 | A090 A151 A152（`src/card_events.rs:6179,6199,6219`） |
| 本番経路で常に不発（発火前に判定材料が消える） | 1 | A157（`src/model.rs:1855` で `used` を消してから dispatch） |
| 定義に効果が無い（`effects: []`） | 1 | A037（`src/cards/presets.rs:1472`、`effects` は1476行目で空） |
| 効果の一部のみ実装（第2効果欠落をコードが自認） | 1 | A077（`src/cards/presets.rs:734-736`） |
| `post_play` が仕様と不一致（左隣へ渡す仕様だが前方に置く） | 4 | A001 A002 A005 A008（仕様 `post_play.destination = left_neighbor_hand`。エンジン側の搬送処理自体は存在する: `src/card_zones.rs:412`, `src/card_events.rs:6795`） |
| registry に未登録のため通常ゲームで入手不能 | 1 | A036（`verified_exchange_cards` は `src/registry.rs` の収集列に無い。テストからのみ参照） |
| 人数制限が定義に無くプール側の除外に依存（registry の資格導出と不一致） | 4 | A145（仕様3人+） A146（仕様3人+） A157（仕様4人のみ） A163（仕様4人のみ） |
| 閾値表の境界が未検証（中間段・上限・下限のどれか） | 7 | A032 A038（羊4） A098 A125 A133 A146（tier 3/4） A062（中間 tier） |
| 専用テストが旧経路（`src/cards/mod.rs` の `play`/`after_worker` 等）のみで、本番 dispatcher 経路のカード別検証が無い | 8 | A042 A051 A067 A080 A116 A119 A122（AfterWorkerGain 系）、A063 |
| 契約ケースの数値とコード／仕様が合わない | 4 | A012 A118 A152 A005（詳細は§5） |

### 2.3 テスト量の分布（名前付きテスト数）

| 名前付きテスト数 | カード数 |
|---|---|
| 0 | 1（A063。本文参照テストは2件あるため「無テスト」ではない） |
| 1 | 21 |
| 2 | 8 |
| 3 | 8 |
| 4〜5 | 12 |
| 6〜10 | 11 |
| 11以上 | 6（11が4件: A018/A104/A112/A140、16が1件: A068、20が1件: A135） |

※上の帯は「1件=21枚」が最大で、単一テスト関数に複数アサーションを詰める流派（A107, A146, A163, A050 等）は件数が少なく見える。件数だけで薄いと断定せず、§4で内容を見た。合計は1+21+8+8+12+11+6=67件。

## 3. 配線構造に関する横断所見

監査で最も効いた構造的事実は、効果の実行経路が variant ごとに複数併存することである。定義の variant を変更しても「効く場所」が変わるため、テストが旧経路しか見ていないカードでは、本番経路の欠落に気付けない。

1. 本番 dispatcher（`src/card_events.rs` の `handle_*`）と旧経路（`src/cards/mod.rs` の `apply_on_play_effects` / `after_worker` / `harvest_field_rewards` / `end_game_bonus` 等）が variant ごとに並存する。`EndGameBonus` は `card_events` 側では走査対象外として扱われ、実働は `src/cards/mod.rs:2985` の集計（呼び出し元 `src/score.rs:145`）にある。`HarvestFeedingOptionalExchange`（A062）は dispatcher 側では `Resolved` のスタブ（`src/card_events.rs:1383,2799`）で、実働は `src/harvest.rs:579` の計画駆動で、しかも `owns("A062")` と計画フィールド直書きのため、定義にある交換選択肢（1/2/3穀→食料3+点0/1/2）は実行時に読まれない。同種の二重管理は A118 の任意交換（dispatcher 不達、実効は `FeedingPlan::a118_wood_buys`）にもある。
2. AfterWorkerGain 系の小改善・職業（A042 A051 A067 A080 A116 A119 A122）は、専用テストがすべて旧 `after_worker` 経由（`src/cards/presets.rs` 内）であり、本番 dispatcher（`src/card_events.rs:3415` の `handle_after_worker_gain`）のカード別 e2e は A078・A121 にしかない。汎用テスト（例: `src/engine.rs:6976` 付近）はカードを特定しないため、カード別の空間対応の写し間違いはこの層では検出できない。
3. 人数制限の表現方式が3つ混在する: (a) 定義内の `MinimumPlayers` 前提（A133 A134 A135 A140 A143 A151 A152 A153 A155）、(b) プール関数の生成条件（A133 は `players>=3` でのみ生成、A143 は `players<3` で空を返す）、(c) 2人用プリセットからの除外（A145 A157 は定義に前提が無く `src/cards/mod.rs:3758` の filter とプリセット側テストで担保）。registry の資格は定義内の `MinimumPlayers`/`MaximumPlayers` から導出される（`src/registry.rs:1350-1367`、既定は2〜4人）ため、方式(c)のカードは registry 経由では人数制限が効かず、プリセット経由でのみ効く。方式(a)についても `can_play` は人数前提を無条件に真とする（`src/cards/mod.rs:2504`）ため、実効はゲーム入口の投影（`projected_for_players`, `src/cards/mod.rs:2027` 付近）に依存する。「定義に前提がある」だけでは人数制限のテストとして不十分であり、投影・プールのテストとセットで見る必要がある（A155 はこの形で担保されている。§4参照）。
4. `use_limit` は67枚すべて `None`。頻度制限（生涯1回など）は定義からは読み取れず、ハンドラ側の使用回数台帳で担保される（例: A018 の生涯1回、A153 の1回のみ）。仕様側の `frequency`（67枚の効果77件中 `once_per_game` は2件、`every_use` 35件、`once_per_play` 15件、`every_harvest` 6件、`every_round` 6件、`end_of_game` 8件、`always` 5件）と、コードの担保方式の対応表はコード上に明示されていない。頻度が仕様の要であるカード（A018, A153）はテストで担保済みだが、対応の明示がないため将来の variant 変更時に壊れやすい。

## 4. 詳細一覧（67枚）

凡例: 「定義」は本番定義の要点（種別は 小=小改善、職=職業）。「契約」は `data/bga-card-tests/Axxx.json` のケース数とIDの要点。「名前付き」は関数名にIDを含むテスト数（§1.3）。判定の根拠は右端に集約し、詳細は§5・§6。

| ID | 定義（場所・要点） | 契約 | 名前付き | 判定 | 主な不足・乖離 |
|---|---|---|---|---|---|
| A001 | presets:2581 小・無料・0点 `OnPlayBuildStable{1, 一つ柵牧場}` | 3（normal/not-triggered/outside-pasture） | 3 | × | `post_play` 仕様は左渡しだが定義は前方。契約は配置cell指定と範囲外拒否を期待するが本番は候補を決定的に選ぶだけで、該当なしでもプレイは成功し無言で何も建てない。dispatcher向け専用テストなし（`tests/ch05_build_stable.rs` は `cards::play` 直通し） |
| A002 | band_a:468 小・食2・0点 `OnPlayPlowField{1,隣接}` | 2（normal/boundary） | 5 | × | 職業的な耕しは単体・エンジン両面で厚いが、`post_play` 左渡し未実装（band_a:463-467 の根拠コメントは陳腐化。搬送処理は `src/card_zones.rs:412` に存在） |
| A005 | presets:694 小・食1・0点 `OnPlayGainPerStored{粘÷2→粘1}` | 1（basic-6-clay） | 1 | × | 仕様は cost/prereq/点/eligibility が未解決（`null`、review=partial）なのにコードは食1を課す。契約は「粘6→9かつ左隣の手札へ」を期待し、コードのテストは前方に置くことを固定。粘1→+0、粘0 の境界なし。ブロッカー表にも残存 |
| A008 | band_a:193 小・葦1・0点 前提 職業2+進歩2、`OnPlayGain{穀1,野菜1}` | 2（normal/not-triggered） | 1 | × | 前提境界の両側は1テスト内に徹底（職業0/1/2×進歩不足/充足/超過）。ただし `post_play` 左渡しの言及すら定義コメントに無く、旧 `play()` 経路のみ。葦不足拒否の明示ケースなし |
| A012 | presets:2234 小・粘1・0点 `Passive{PastureCapacity(2)}` | 2（normal/not-triggered） | 2 | △ | 容量式は「倍化の後に+2」で仕様 `ignore_stables` と整合するが、契約の数値（4セル: 有2で8/無で4）は基本容量1/セル前提に見え、コード式（2/セル）と両立しない。契約側の訂正要否を要確認（§6 U-4） |
| A015 | after_worker_space:33 小・木1 `AfterWorkerSpaceBuildStable{木系3種, 木7+, 1木で厩}` | 2 | 9 | ○ | 任意判定・decline・木6以下不発・保存/再生まであり |
| A018 | after_worker_space:45 小・木2 `AfterWorkerSpacePlowFields{2}` 生涯1回 | 2（normal/once） | 11 | ○ | 先頭者・iter外・耕地不足・生涯1回・改変保存まで。生涯1回は `use_limit=None` で定義からは読めない点のみ留意 |
| A019 | band_a:565 小・木1 `OnPlayPlaceOnRoundSpaces{+5,畑タイル}`+回収 | 2 | 4 | ○ | 遅プレイで範囲外に置かないケースまであり。企画書（残ラウンド数）と仕様（+5）の相違は人間決定として記録済み（band_a:558-564） |
| A021 | after_worker_space:57 小・無料 前提 職業1+、`AfterWorkerSpaceFamilyGrowth` | 2 | 5 | ○ | 部屋＞人数の境界・非対象スペース不発まであり |
| A023 | after_worker_space:73 小・粘2葦1・1点 `AfterWorkerSpaceImprovementAction{大/小・石必須}` | 3 | 7 | ○ | 大進歩・手札の小進歩を候補化し、実効費用に石が残る選択だけを許す。西/東石切り場と非対象スペースを契約・Rustテストで確認 |
| A024 | after_worker_space:84 小・木1・1点 前提 職業2+、`AfterWorkerSpaceBakeBread` | 2 | 7 | ○ | 穀なし・炉なしの不発まで検証 |
| A025 | presets:2291 小・木1葦1 `Passive{BassinetFirstOccupied}` | 2（normal/crowded） | 8 | ○ | presets側テストは「playedにある」ことだけだが engine 側に初回共有・占有済み拒否・自己共有拒否・保存まで厚い |
| A026 | presets:2299 小・木1・1点 前提 穀畑2、`Passive{SleepingCorner}` | 2 | 5 | △ | 前提の数え方が経路で割れる: `can_play` は石畑も穀畑として数える（`src/cards/mod.rs:2487-2493`）が実行判定は穀物作柄のみ（`src/card_events.rs:2954-2967`）。石畑2枚では「列挙できるが出せない」可能性。穀畑ちょうど1枚の否定も未検証 |
| A032 | presets:27 小・木2 `EndGameBonus{PastureArea}` 閾値6/7/8/10 | 2（boundary-5/boundary-10） | 1 | × | Rust は 0→0 と7→2のみ。契約の境界5→0・10→4も、中間段6→1・8→3も未検証 |
| A036 | presets:3029 小・粘2 `OnPlayExchange{食→点, 収穫完了数で上限}` | 2（normal/capped） | 7 | × | 効果テスト自体は本番dispatchで厚い（上限・任意・粘不足・コストは粘）が、registry収集列に無く通常ゲームでは入手不能。交換量は常に最大で「任意量の選択」になっていない。旧経路は1回のみで本番と乖離 |
| A037 | presets:1472 小・木1 `effects:[]` | 2（normal/declined） | 1 | ✕ | 改築時の任意交換（木1→穀1+点1）を表す語彙が無く意図的に未実装。ただし効果空のままプリセットに入るため「買っても何も起きないカード」が配られる（除外filterはA145/A157のみ） |
| A038 | presets:33 小・無料 前提 羊5、`EndGameBonus{HouseMaterial}` 木3粘2石0 | 2（normal-wood/not-triggered） | 2 | △ | 家材質3段と羊1→5の可否はあるが、契約の「羊ちょうど4で拒否」は未検証（1→5へ跳ぶ）。スコア側が前提によらず加点する点は前提がプレイ時ゲートのため仕様として妥当 |
| A042 | presets:326 小・粘2・1点 Fishing→木、木系→食 | 3 | 4 | △ | コスト境界（粘1不可/2可）と全スペース＋否定スペースは旧経路で検証済み。本番dispatcherのカード別検証なし |
| A044 | band_a:588 小・木1・1点 `PlaceOnRoundSpaces{+1,+2,+3 食1}` | 2（normal/late） | 5 | △ | 配置と回収は厚いが、前提の記録不一致（出典「ちょうど職業2」vs 仕様 `prerequisites:[]`）が未確定のまま。終盤プレイ時の扱いは A019 側で汎用的には検証 |
| A047 | band_a:613 小・木1 `PlaceOnRoundSpaces{既建柵数分}` | 2 | 4 | ○ | 残ラウンド超過の境界まであり |
| A049 | presets:1375 小・食1 `StartRoundGainIfAccumulationGrew{葦池}` | 2 | 2 | △ | 「増えた」境界（1=空から/2+=継続）は dispatch 単体で検証。実ゲームのラウンド開始通し・食料不足拒否なし |
| A050 | presets:1302 小・粘1 `AfterAnyWorkerGain{牛市場,食3}`+他人分1 | 2 | 1 | △ | 1関数内に自他・非対象スペースまで詰めている。粘不足拒否・手札にあるだけでは発動しない否定なし |
| A051 | presets:338 小・木1葦1・1点 Fishing→食2 | 2 | 3 | △ | コスト・肯定・否定は旧経路で揃う。本番dispatcher検証なし |
| A052 | band_a:337 小・木1 `AfterWorkerGainIfAnimalAccumulationAtLeast` 豚市場1+で食2 | 2 | 9 | △ | `src/card_events.rs` 内の単体は3スペース×在庫有無×所有者のみ受益まで厚い。`tests/` のエンジン通し・保存/再生なし |
| A062 | band_a:397 小・木1 `HarvestFeedingOptionalExchange` 穀1/2/3→食3+点0/1/2 | 3（one/three/not-enough） | 4 | × | variantは実行時読まれず計画側直書きに依存（§3）。契約にも中間段（穀2→点1）が無く、Rustも一見その段を検証していない。合成Player単体のみで定義を経由しない |
| A063 | presets:2782 小・木2石2・2点 `AfterHarvestBakeGain{3}` | 2 | 0 | △ | 旧経路2件（発動条件・コスト/点）はあるが名前付きは0で追跡性が低い。本番pathは汎用等価テストのみでカード別e2eなし |
| A065 | band_a:246 小・無料 `AfterSowGain{穀1}`（無条件の種まきに付随） | 2 | 3 | △ | 焼きを伴う種まきで不発、は検証済み。「種まき前」に相当する発火を後置で実現する近似は明記済み。`tests/` なし |
| A066 | band_a:303 小・木1 `AfterWorkerGainIfOwnsAnimal` 市場×動物3種 | 2 | 10 | ○ | 同市場で得た家畜も数えること・所有者以外に渡らないことまで検証 |
| A067 | presets:345 小・木1 GrainSeeds→穀1 | 2 | 1 | × | 1関数・アサーション2つ（肯定1・否定スペース1）のみ。コスト（木1）不足・点0・所有者/未プレイ時の否定なし |
| A068 | band_a:376 小・無料 前提 空畑1+、`AfterWorkerGainIfFencesAtLeastRound` | 3 | 16 | ○ | 「その行動で建てた柵数」であること、FarmRedevelopment経路、前提の厳密さまで検証。定義の `space` は死にフィールドで意味はコメント頼り |
| A075 | presets:2241 小・石2・2点 前提 職業≤3、`Passive{ImprovementWoodDiscount(1)}` | 2 | 2 | △ | 小・主要それぞれの割引は検証済み。前提の境界（職業3可/4不可）のカード別テストなし（汎用の上限判定テストは別カードで実施） |
| A077 | presets:739 小・木1 `OnPlayGain{粘1}` のみ | 3（normal/other-player/not-triggered） | 2 | × | 第2効果（誰かが豚市場を使ったら粘+2）が未実装で契約の other-player は未検証。コードが自認（presets:734-736） |
| A078 | presets:352 小・木2・1点 前提 職業1+、Fishing→食1葦1 | 2 | 3 | ○ | 前提境界（職業0不可/1可 `can_play` で確認）と本番e2e（registry経由・一時停止再開）あり |
| A080 | presets:365 小・木1 Western/Eastern→石1 | 2 | 1 | × | 肯定2・否定1のみ。コスト不足・点0なし |
| A085 | presets:2318 職 `Passive{HomekeeperRoomCapacity}` | 3 | 3 | △ | 旗設定+三経路一致+engineの容量検証はある。契約 boundary（適格部屋が複数でも+1まで）のカード別検証は薄い。部屋材質はモデル上家屋単位の近似である旨はコードに明記 |
| A087 | presets:2325 職 `Passive{ConservatorWoodToStone}` | 3 | 5 | ○ | 改築の境界（石不足で不可）までengineで検証 |
| A088 | presets:2262 職 `Passive{FenceWoodDiscount(3)}` | 2（normal/boundary） | 2 | △ | 1区画無料化はengineで検証。契約 boundary「4区画で木1払い」と複数行動での再適用は未検証 |
| A090 | presets:2838 職 `StartRoundPlowFieldIfHouse{石家,食1}` 任意 | 3 | 1 | ✕ | ハンドラは意図的no-op（`src/card_events.rs:6179`、「条件は常にfalse」）。テストは形状確認と「眠っていることの固定」のみ。定義はregistryに収集されるため入手は可能だが効果は死んでいる |
| A098 | presets:39 職 `EndGameBonus{UnfencedStables}` | 2（normal/not-triggered） | 1 | × | アサーション1つ（未柵1→1点）のみ。契約の2→2点・0件→0点の両方は未検証 |
| A099 | band_a:23 職 `EndGameBonus{LargePastures}` 3マス以上×2点 | 3 | 1 | △ | 閾値の両側（2マス0点/3マス2点/4マス合算4点）は単体で十分。最終スコア通しの統合検証なし |
| A101 | band_a:36 職 `EndGameBonus{CookingImprovements}` | 3 | 1 | △ | かまど系2種def・窯/井戸の除外は固定済み。ただし「調理用進歩」に窯（粘土窯/石窯）を含まない根拠が仕様JSON側に列挙されておらず、石窯は未検証。共有定義 `is_cooking`（src/model.rs:778）の変更に引っ張られる |
| A104 | band_a:55 職 `HarvestFieldGain` 木蓄2→木1/3+→食1 | 3 | 11 | ○ | 境界・非木スペース除外・所有者のみ・人数別engineまで検証 |
| A106 | band_a:78 職 `HarvestFieldGain` 最後穀→食2/最後野菜→食1 | 3 | 3 | △ | 単体は残2では不発〜残1発動までよい。収穫フェーズ通しのengine検証は `card_events` 単体止まり |
| A107 | band_a:489 職 `AfterWorkerOrdinalAccumulationGain` 1/2/3人目×5/4/3材 | 5 | 1 | △ | 1関数内に3段+境界+序数0/4の不発まで詰めている。未検証: 食料スペースでの不発（契約 food-space）、Grove/Hollow（仕様の列挙6スペース外だが matcher は材全般で受ける）、所有者以外 |
| A109 | band_a:156 職 `AfterImprovementPlayedGain{食3}` | 5（normal/renovation-combined/meeting-place-not-triggered/major-purchase-not-triggered/not-triggered） | 10 | △ | 主要経由・家族増員経由の不発・入手後しか発動しないことは検証済み。ただし**本番のエンジンは決定と不一致**（集会所 + `PlayMinor` が true、`PlayMinorChoice` が false、改築併用は手札の小進歩を出す経路が無い）。2026-12-12 に発火経路を決定（`docs/rule-decisions.md` の Issue #390 節）したが実装は未追随で、集会所・大進歩購入・付与アクションの Rust テストも無い |
| A110 | presets:2487 職 `AfterClayConstructionGain{食3}` | 3（normal/not-triggered/renovate） | 1 | △ | 粘部屋・石改築・木部屋不発は旧経路で確認。本番dispatchは汎用等価のみ。同一行動で複数建てても1回、繰り返し発動可否、所有者以外は未検証 |
| A112 | band_a:104 職 `OnPlayGain{穀1}`+`HarvestFieldGain{成長中穀畑}` | 3 | 11 | ○ | ゼロ畑・保存/再生の二重発動防止まで検証 |
| A116 | presets:946 職 Forest/Copse/Grove→木1 | 2 | 1 | △ | 肯定3・否定1は旧経路で確認。本番dispatcher検証なし |
| A117 | band_a:125 職 `OnPlayGainPerImprovementPlayed{木1}` | 2（normal/zero） | 3 | ○ | ゼロ進歩・三経路一致まで検証 |
| A118 | presets:1219 職 `HarvestFieldGain{固定 木1}`+任意交換 食1→木1（上限2） | 2（normal/boundary） | 4 | △ | 固定発火と上限2買/3買拒否は検証。契約 boundary は「3買要求を2に丸める」期待だが本番は計画自体を拒否（`src/harvest.rs:129`）する非互換。交換はdispatcher不達で計画側のみが実効 |
| A119 | presets:953 職 農系4行動→木1 | 2 | 1 | △ | 肯定4・否定1は旧経路で確認。本番dispatcher検証なし |
| A121 | presets:397 職 `OnPlayGain{粘1}`+Lessons/ExtraLessons/ClayPit→粘1 | 3 | 10 | ○ | 厚い。ただし仕様JSONの効果は Lessons/ClayPit のみで、ExtraLessons はコード側の拡張（仕様未反映。§6 U-7） |
| A122 | presets:966 職 GrainUtilization→粘2木1 | 2 | 3 | △ | 肯定・否定・無料で出せることは旧経路で確認。本番dispatcher検証なし |
| A125 | presets:708 職 `OnPlayGainIfHouse{粘土家,部屋2ちょうど}`×3効果 | 2（normal/not-triggered） | 1 | × | テスト名は「2部屋粘土家」だが部屋数は設定しておらず既定値に依存。契約の否定ケース「粘土3部屋→0」に相当する検証が無い（粘土1部屋・石家も未検証）。実装は部屋数完全一致 |
| A133 | presets:67 職 前提 3人+、`EndGameBonus{ImprovementCount}` 5→2…≥10→9 | 2（boundary-4/boundary-9） | 1 | × | 計5→2・6→3と2人用不在のみ。契約の境界4→0・9→7、上限10→9は未検証 |
| A134 | band_a:437 職 `OnPlayGain{木1粘1}`+`EndGameBonus{FullPastures}` 前提 3人+（末尾） | 3 | 8 | ○ | 満杯判定（厩込み容量再利用）・人数・読時計算（キャッシュしない）まで検証 |
| A135 | band_a:262 職 前提 3人+、`OnPlayGainIfRemainingRounds` 残1/3/6/9→木1/2/3/4 + 得点表 | 3 | 20 | ○ | 残ラウンド表の全段・非発動残値・動物3種の得点境界・3人制限まで網羅 |
| A140 | band_a:223 職 前提 3人+、相手側粘土蓄積→食 | 2（normal/empty） | 11 | ○ | 空蓄積で0・使った側を読まないこと・人数別engineまで検証 |
| A143 | presets:2961 職 前提 3人+、`Passive{StoneDiscount(1)}` | 2（normal/minimum-zero） | 2 | △ | 主要・改築での割引はengineで検証。石家の部屋代割引の専用ケースは薄い（0下限は `saturating_sub` で担保） |
| A145 | presets:1244 職 `AfterHarvestGain{葦1}`（人数前提なし） | 1（normal のみ） | 4 | × | 収穫末尾の発火時期と非収穫ラウンド不発は検証済みだが、仕様は3人+なのに定義にガードが無く、2人用プリセット除外に依存（registry資格は2人でも可になる）。契約自体も否定ケースが無い |
| A146 | band_a:511 職 `AfterWorkerAccumulationCountGain{食 2→石/3→葦/4→粘/5→木}` | 3（two/five/six） | 1 | × | tier 2と5、境界1と6は検証済みだが tier 3（葦）・4（粘）は未検証。仕様は条件スペースを fishing に限定するが定義は食蓄積全般。仕様3人+に対し定義に人数ガードなし |
| A151 | presets:2855 職 前提 4人、`StartRoundCopyUnusedRoundSpace{≤4}` | 2 | 1 | ✕ | ハンドラは引数を無視するno-op（`src/card_events.rs:6199`）。テストは定義形状のみで、`max_round` 判定すら実行されない |
| A152 | presets:2872 職 前提 4人、`StartRoundPlayOccupationIfLessonsUnderused{食1}` 任意 | 2 | 1 | ✕ | ハンドラはno-op（`src/card_events.rs:6219`）。加えて契約 normal の setup は `players:3` で、仕様の「4人のみ」と自己矛盾 |
| A153 | band_a:172 職 前提 4人、`AfterAnimalAcquisitionBonusPoints{猪5+, +3点}` 生涯1回 | 4 | 5 | ○ | 境界ちょうど5・4で不発・生涯1回・繁殖経路まで検証（本文参照を含めると計11関数前後） |
| A155 | band_a:139 職 前提 4人、`AfterWorkerGain{TravelingPlayers, 木1穀1}` | 2 | 10 | △ | 発動/不発/所有者は厚い。ただし単体テスト `a155_requires_four_players`（band_a:812）は `can_play` に人数を渡さず前提の存在だけを見て「出せること」を主張しており名実不一致。2〜3人での実効は投影テスト（`tests/p1_2_player_projection.rs`）が担保する二段構え |
| A157 | presets:1359 職 `StartRoundGainIfLessonsOccupants{1+,食1}`（人数前提なし） | 2 | 2 | ✕ | 本番 `Game::start_round` は dispatch 前に `public.used` を消すため常時不発（コードが自認: `src/card_events.rs:5335-5339`、needs_resolution）。単体テストは used を直接渡して迂回成功しているため本番死活を検出できない。仕様4人のみに対し定義にガードなし |
| A163 | band_a:538 職 `AfterWorkerOrdinalAccumulationGain{ResourceMarket, 1〜5人目→木粘葦石石}` | 2（first/fifth） | 1 | × | 5人目までの払いは直接dispatchで全段検証済み。ただし非対象スペース・所有者・engine通しなし。仕様JSONはスペースと1/2人目の払いがコードと違い（コード側が訂正経緯を明記）、仕様4人のみに対し定義に人数ガードなし |

## 5. 重大・要注意の個別指摘

### 5.1 A005 — 仕様未解決のまま実装され、契約と真っ向から矛盾

- 仕様（`data/bga-card-specs/A005.json`）: `play.cost/prerequisites/printed_points` は `null`、`bga.eligibility` と `effects.0.engine_mapping` を含む5項目が `unresolved_fields`、review は `partial`。効果そのもの（粘土÷2→粘土）は「before_effect」スナップショットとして記録されている。
- コード（`src/cards/presets.rs:694`）: コスト食料1・印刷点0を課し、`post_play=PlayedArea`。
- 契約（`data/bga-card-tests/A005.json`）: 粘土6→9（+3はコードと一致）に加え「左隣プレイヤーの手札へ移り、所有者の前方には無い」ことを期待。
- Rust テスト（`src/cards/presets.rs:806`）: 粘土5→+2（床算は一致）と食料不足拒否を検証するが、`played_cards == ["A005"]` を固定しており、契約の移動期待と矛盾する状態を正として固定している。
- `scripts/card_verification_blockers.py` の blocked 一覧に A005 が残る。影響: コストが公式と異なる可能性、左渡しの欠落をテストが追認していること。

### 5.2 効果が死んでいる5枚（A037, A090, A151, A152, A157）

- A037 は定義に効果が無く、改築時の任意交換（木1→穀1+点1）を表す語彙が無いため意図的に未実装（`src/cards/presets.rs:1462-1472`）。ただし2人用プリセットには入り続けるため、プレイヤーからは「買えても何も起きないカード」に見える。`src/renovation_followup_tests.rs:497` は空であることを固定している。対処は (i) 語彙を足して実装、(ii) 実装までプールから外す、のいずれかが必要で、現状は中間状態（配られて無効）。
- A090/A151/A152 はハンドラが意図的 no-op で、条件判定も常に false に固定されている（`src/card_events.rs:6179,6199,6219` および条件箇所 `1992-1994`）。理由は選択チャネル（畑の位置・手札の選択・全員の使用状況分析）がラウンド開始ディスパッチャに無いためで、PR #385 の finding (c)（持ち越された保留が次ラウンド境界を壊す）の回避として妥当な判断ではあるが、カードとしては無効であり、`tests/ch06_round_start_gains.rs:119,136,155` の「handler_integration」というテスト名とは裏腹に発火は検証されていない（形状確認のみ）。
- A157 はハンドラ自体は正しく書かれているが、本番 `Game::start_round` が「ラウンド開始」処理の冒頭で前ラウンドの使用スペース集合を消去してからディスパッチするため（`src/model.rs:1855` の `self.public.used.clear()` の後に `dispatch_start_round` へ同じ集合を渡す）、本番では常時不発である。コード内コメントが needs_resolution として自認している（`src/card_events.rs:5335-5339`）。単体テスト（`src/cards/presets.rs:1975`）は集合を直接渡すため成功し、この死活を検出できない。加えて占有者数は集合の bool（0/1）でしか得られないため、`min>=2` の前提では破綻する形になっている。

### 5.3 左渡し（`post_play = left_neighbor_hand`）の未実装4枚

仕様側で左渡しとされる A001/A002/A005/A008 のいずれも定義は `PlayedArea` である。エンジンには搬送処理（`src/card_zones.rs:412` の左隣計算と手札への追加、ディスパッチ側 `src/card_events.rs:6795`）が存在し、B帯カードは既にこの行き先を使っている（`src/cards/band_b.rs:623` 等、`src/cards/presets.rs:3075` の D009）。したがって A002 の定義コメント「engineに相手が無い」（`src/cards/band_a.rs:463-467`）は陳腐化した根拠になっている。A001 はプリセット側コメントで未モデルを明記するが、A005/A008 は無言である。いずれも「左隣への移動」を検証するテストは無い（A002 の単体テストは前方にあることを固定している）。

### 5.4 A036 は定義があるが通常ゲームでは入手できない

`verified_exchange_cards()`（A036 を含む）は `src/registry.rs` のプール収集列（`src/registry.rs:1148-1208`）に含まれず、2人用プリセットからも意図的に外されている（`src/cards/presets.rs:3021-3022,3165`）。参照は定義自身とテスト（`tests/ch06_onplay_exchange.rs`）のみ。効果のテスト（上限・任意・粘不足・コストは粘であり食料でないこと）は本番dispatchで厚いため「テスト不足」ではなく「到達可能性の問題」として分けた。同プールの他カード（build_stable、band系、after_worker_space等）は registry に収集されており、A036 だけが外れる理由はコード上に説明がない。

### 5.5 人数制限のガード欠落（A145, A146, A157, A163）

仕様の eligibility では A145/A146 は「2人不可・3人以上」、A157/A163 は「4人のみ」だが、4枚とも定義に `MinimumPlayers` 前提が無い（A145 `src/cards/presets.rs:1244`、A146 `src/cards/band_a.rs:511`、A157 `src/cards/presets.rs:1359`、A163 `src/cards/band_a.rs:538`）。registry の資格導出は定義内の人数前提からのみ行われるため（`src/registry.rs:1350-1367`）、これら4枚は registry 経由では2人でもeligibleになる。2人用プリセットでの除外（A145/A157は `src/cards/mod.rs:3758` の filter、テストは `tests/harvest_feeding.rs:285` と `src/cards/presets.rs:2211`）はプリセット経由のゲームでのみ効く。A146/A163 にはプリセット除外のテストすら無い。なお A146/A163 の仕様eligibility 自体の正しさも未検証であり（特に A163 は仕様のスペース・払い表が既に誤りと判明している）、「ガードを足す」か「仕様を訂正する」かは§6 U-3 で分ける。

### 5.6 閾値表の境界未検証（スコア系と段数系）

- A032 PastureArea: 閾値6/7/8/10 のうち検証は7のみ。契約境界5→0・10→4も未写像（`src/cards/presets.rs:121`）。
- A133 ImprovementCount: 5→2・6→3のみ。4→0、9→7、10→9は未検証（`src/cards/presets.rs:154`）。
- A098 UnfencedStables: 1→1のみ。0件と複数件は未検証。
- A125 の「粘土家・部屋2」の部屋数はテストが設定しておらず既定値に依存。契約の否定ケース（粘土3部屋→0）に相当する検証が無い。
- A146 の tier 3（葦）・4（粘土）は未検証で、2と5の入れ替え検出はできるが3/4の相互入れ替えは検出できない。
- A062 の中間段（穀2→食3+点1）は契約にもテストにも無い。
- A038 の羊ちょうど4（契約 not-triggered）は、単体テストが羊1→5へ跳ぶため未検証。

### 5.7 経路の偏り（旧経路テストのみ）

A042/A051/A067/A080/A116/A119/A122 の専用テストはすべて旧 `after_worker`（`src/cards/mod.rs:2932`）経由であり、新 dispatcher（`src/card_events.rs:3415`）でのカード別確認は A078/A121 に限られる。両経路は variant 単位では並存しているため、旧経路のテストが通っても新経路での配線ミス（空間対応の写し間違い等）は検出できない。同様に A063（旧 `after_harvest_baking` のみ）、A099/A101/A106（最終スコア・収穫フェーズ通しなし）、A052/A065（`tests/` なし）、A008（旧 `play()` のみ）は経路の偏りとして指摘する。逆に三経路一致を明示的に検証するテストがあるカード（A117 `equivalence_a117_three_paths_match`、A025/A026/A085/A087 の三経路一致テスト `src/card_events.rs:11715` 付近）はこの点で模範的である。

### 5.8 契約JSON自体の疑義（コードを正とする前に決める必要があるもの）

- A012: 契約の数値（4セル・厩0: 有効で容量8/無効で4）は、基本容量2/セル＋有効時+2というコード／仕様の式（それぞれ10/8）と両立しない。契約側の前提（1/セル）が誤っている可能性が高い。
- A118: 契約 boundary は「3買を要求しても2買に丸まる」期待だが、本番は `FeedingPlan` の検証で3買を拒否する（`src/harvest.rs:129-131`）。拒否は不正な計画に対する防御として妥当でありうるが、契約と実装で意味が違う。
- A152: 契約 normal の setup `players:3` は仕様 eligibility（4人のみ）と矛盾する。
- A163: 仕様JSONのスペース（`traveling_players`）と1/2人目の払い（粘土/木）はコードと違い、コード側のコメントが wiki 根拠で訂正経緯を明記している（`src/cards/band_a.rs:528-537`）。仕様JSON側の訂正が未反映。
- A121: 仕様JSONの効果スコープは Lessons/ClayPit のみで、コードが持つ ExtraLessons（と専用テスト `tests/a121_extralessons.rs`）が仕様に無い。
- A107: 仕様は対象スペースを6種に列挙するが、コードの matcher は材蓄積全般（Grove/Hollow を含む）を受ける。A146: 仕様は条件を fishing に限定するがコードは食蓄積全般。いずれも「仕様の列挙が正」か「コードの一般形が正」かが未確定。

## 6. 未確定事項（人間の判断が必要な点）

推測で仕様を確定していない。選択肢・根拠の強さ・影響を記す。いずれも公式ルール（2016年改訂版）または BGA wiki のカードページでの確認が必要であり、本監査では一次資料の新規取り込みをしていない。

| # | 論点 | 選択肢 | 根拠の現状 | 影響範囲 |
|---|---|---|---|---|
| U-1 | A005 のコスト・印刷点・左渡し | (a) 食1課金＋前方 (現行コード) (b) 仕様の未解決を解消してから確定 | 仕様は `null` かつ review=partial。契約のみ左渡しを主張。コード側に典拠表示なし | コストが誤れば全ゲームの資源収支が変わる。ブロッカー解除条件 |
| U-2 | A001/A002/A008 の左渡し | (a) `LeftNeighborHand` へ変更 (b) 仕様側を前方へ訂正 | 仕様4枚とも左渡し。エンジン搬送は実装済みでB帯が使用中。A002の旧根拠コメントは陳腐化 | カードの行き先＝対戦相手への譲渡の有無。変更時は既存テストの前方固定を反転させる必要あり |
| U-3 | A145/A146/A157/A163 の人数eligibility | (a) 定義へ `MinimumPlayers` を追加 (b) 仕様eligibilityを訂正 | 仕様JSONは4枚とも制限ありと明記するが根拠欄（basis）は無く、特にA163は他欄が誤りと判明済み。A145/A157はプリセット除外で運用中 | (a)は registry/投影の挙動が変わり既存の2人用テスト・ハッシュへの影響調査が必要。(b)は知識ベースの訂正のみ |
| U-4 | A012 契約の容量数値 | (a) 契約をコード式（10/8）へ訂正 (b) 容量式自体を見直し | 仕様は modify_capacity +2 / ignore_stables でコードと整合。契約のみ基本容量1/セルに見える | 契約テストを将来実行可能にした場合の成否 |
| U-5 | A037 の実装可否とプール配置 | (a) 語彙を追加して実装 (b) 実装までプールから除外 | 任意交換＋点という組合せが現語彙に無いことだけが判明。印刷効果自体は仕様に記録済み | (b)はプール構成・ハッシュに影響。(a)はエンジン変更を伴う |
| U-6 | A090/A151/A152 の休眠解消方針 | (a) 選択チャネルを新設して発火させる (b) 休眠を仕様として明記しプールから外す | 休眠理由はチャネル不在で明確。現状は「入手可能だが無効」の中間状態 | (a)はラウンド開始ディスパッチの設計変更。(b)はプール変更 |
| U-7 | A121 ExtraLessons / A107・A146 のスペース範囲 / A101 の調理内包 | 各々「コードの一般形」を公式文面で裏付けるか、仕様の列挙形へ寄せるか | A121はコード拡張の経緯がテストに残るが仕様未反映。A107/A146は一般形の根拠がコメントに部分的にあるのみ。A101は窯の除外根拠が仕様に列挙なし | 発動スペース集合・スコア対象が変わる |
| U-8 | A044 の前提（ちょうど職業2 か） | (a) 前提追加 (b) 現行どおり前提なし | 出典ページの条件欄と仕様JSONで不一致とコードコメントが記録（`src/cards/band_a.rs:580-586`）。仕様JSON優先の暫定判断は記録済み | プレイ可能条件が変わる |
| U-9 | A118 の3買要求の扱い | (a) 計画検証で拒否（現行） (b) 契約どおり上限2へ丸める | 「上限2」自体は両者一致。入力が不正な場合の意味論の違い | AI/人間の計画入力の受け方のみ。ルール効果自体は同じ |
| U-10 | A036 の registry 未登録が意図的か | (a) 意図的除外として明記 (b) 収集へ追加 | プリセット除外は明記されているが registry 除外の理由記載なし | (b)はプール・ハッシュ・列挙テストへの影響調査が必要 |
| U-11 | A157 の本番死活の直し方 | (a) 消去前に前ラウンドの使用状況を退避して渡す (b) 一旦プールから外す | 死活自体はコードが自認済み。占有者数の数え方（集合boolでは `min>=2` が破綻）も合わせて決める必要あり | ラウンド開始処理の順序変更。A049/B106 等の同系統への波及確認が必要 |
| U-12 | A026 の前提の数え方（石畑を含むか） | (a) `can_play` に寄せる（石畑を数える） (b) 実行判定に寄せる（穀作柄のみ） | 両経路の不一致を実コードで確認済み。印刷文の「穀物畑」の定義に依存 | 「列挙できるが出せない」状態の解消。enumeraion と実行の意味統一 |

## 7. 優先度別の次アクション（設計案）

コードは変更していないため、以下はすべて提案である。優先度は「誤ったまま固定化される危険」と「検出漏れの可能性」で付けた。

### P1 — 仕様と実装の不一致（テストで誤りを固定しているもの）

1. **A005**: 契約ケース `A005-basic-6-clay`（粘6→9＋左隣手札）を、そのままの期待で実行するテストを追加し、現行コードでは移動側が失敗することを可視化する（`cost_resolution: skip_not_yet_checked` の部分は実行対象外として分ける）。コスト食1の典拠を仕様側で確定してから、コードと契約のどちらを直すか決める（U-1）。現行テスト（`src/cards/presets.rs:806`）の `played_cards` 固定はこの決定まで暫定である旨をコメントに残す。
2. **左渡し4枚（A001/A002/A005/A008）**: `post_play` を仕様に合わせるか仕様を訂正するかを決め（U-2）、搬送先（左隣の手札）と前方に残らないことを検証するテストを各カードに1件追加する。A002 の陳腐化コメント（band_a:463-467）は合わせて更新する。
3. **A157 の本番死活**: `Game::start_round` を通す統合テスト（Lessons使用ラウンドの翌開始で食+1）を追加し、現行では失敗することを確認してから、消去前に使用状況を退避する修正を行う（U-11）。合わせて `min` の意味（スペース使用の bool か、占有人数か）を決め、`min>=2` のテストを追加する。
4. **A026 の前提不一致**: 石畑（穀作柄なし＋石あり）2枚の状態で `can_play` と実行時前提の両方を検証するテストを追加し、結果をもって U-12 を決め、数え方を一本化する。
5. **A037**: 語彙追加まではプールから外すか、少なくとも「無効カードである」ことを対戦面で分かるようにするかを決める（U-5）。現状のままでは「テストが無効であることを固定」し続けることになる。

### P2 — 境界・段数の未検証の補完

6. **スコア閾値表**: A032（5→0, 6→1, 8→3, 10→4）、A133（4→0, 9→7, 10→9）、A098（0→0, 2→2）を契約ケースの数値そのまま写像するテストを追加する。A032/A133 は閾値の両側を1件ずつで足りる。
7. **A125**: 部屋数を明示的に設定したうえで、粘土1部屋（不発）・粘土2部屋（発動）・粘土3部屋（不発、契約写像）・石家2部屋（不発）の4ケースを追加する。現行テストは既定の部屋数に依存しており、言明と実装がずれうる。
8. **A146**: tier 3→葦・4→粘土の2ケースを追加する（現行は2と5のみで3/4の入替えを検出できない）。
9. **A062**: 中間段（穀2→食3+点1）の契約ケース追加と、定義の選択肢が実行時に読まれること（現行は計画側直書き）のどちらを正とするかの整理。少なくとも定義経由のテストを1件追加し、二重管理を可視化する。
10. **人数ガード4枚（A145/A146/A157/A163）**: U-3 の決定後、定義へのガード追加なら投影テスト（2人で拒否/3人で可 等）を、仕様訂正なら eligibility の根拠記録を先に行う。

### P3 — 経路の偏りの解消と追跡性

11. **AfterWorkerGain 系（A042/A051/A067/A080/A116/A119/A122）**: 旧経路テストに加えて、本番 dispatcher 経由の検証を各カードに最低1件（肯定＋否定スペース）追加する。A078/A121 の形（dispatcher直接呼出し＋full engine のどちらか）が雛形になる。あわせて A067/A080 はコスト不足拒否と印刷点（A080=0点の確認）を追加する。
12. **A008/A052/A063/A065/A099/A101/A106**: `tests/` でのエンジン通し（少なくとも1件）を追加するか、単体で十分と判断する理由をテストコメントに明記する（保存/再生、二重発動防止の要否を含む）。
13. **A107**: 契約 food-space ケース（食料スペースでは不発）と Grove/Hollow の扱い（U-7決定後）を検証するケースを追加する。A146 は非 fishing の食蓄積スペースでの発動有無を U-7 の決定に沿って固定する。
14. **契約の追跡性**: 契約ケースIDを Rust テストのコメントに書く運用を徹底する（現在は156件中30件のみ言及）。言及が無くても意味的に写像済みのもの（例: A042, A051, A052 の各ケース）は「写像済み、ID未記載」と区別できるよう、各テストファイルの冒頭コメントに契約ID一覧を列挙する（`tests/a068_asparagus_gift.rs` や `tests/a066_feeding_dish.rs` の形が参考になる）。
15. **台帳・仕様の状態同期**: `implementation_status`（台帳18/67、仕様 not_started 33/67）は実コードと乖離しているため、同期手順を決める（例: 定義の存在を自動検出するゲートを本監査の実測手順で再現可能にし、CIで乖離を検出する）。本監査の数え方（本番部のID列挙）はそのままゲートに使える。

## 8. 検証結果

### 8.1 Python検証ゲート3本（本PR作成前に実施）

この実行環境では `python3` エイリアスが Microsoft Store のプレースホルダを指し失敗するため、同一のPython 3.12.10を `python` で実行した（Actions 上は `python3` で実行される）。

| ゲート | コマンド | 結果 |
|---|---|---|
| 仕様検証 | `python scripts/validate_bga_card_specs.py` | エラー0件（`"errors": []`、spec_records=840） |
| ブロッカー検証 | `python scripts/card_verification_blockers.py` | エラー0件（`"problems": []`。blocked は A005 を含む6件で、これは検証状態の表示でありゲートの失敗ではない） |
| カタログ検証 | `python scripts/validate_card_catalog.py --report <一時ファイル>` | エラー0件（`"errors": []`、`structure_validation.error_count=0`） |

本PRはドキュメントのみの追加であり、Rustコード・`data/` には変更が無いため、上記ゲートの結果は基準コミット時点のままである。ローカルでの `cargo test` 全件実行は `AGENTS.md` 18項（PR検証のActions逃がし）に従い行わず、レビュー・マージ判断は GitHub Actions のチェック状態を根拠とする（PR本文に run URL を記載する）。

### 8.2 監査作業における検証メモ

- サブエージェントによる並列調査（band_a/after_worker_space 担当、presets 担当）を統合時に再検証した。相違が見つかった2件は親側の実測を採用した: (i) A135 の残ラウンド表は全段（1/3/6/9）が `tests/a135_animal_reeve.rs` に検証済みであり「6のみ未検証」ではない。(ii) A140 の空蓄積ケースは `tests/a140_shovel_bearer.rs:89` に検証済みであり「未検証」ではない。
- A157 の死活、A026 の前提の経路不一致、A036 の registry 未登録、A012 の容量式と契約数値の不一致は、統合時に実コードの該当行を直接確認したうえで本文に採用した。

## 9. 参照したファイル（抜粋。行番号は基準コミット時点）

- カード定義: `src/cards/band_a.rs`, `src/cards/presets.rs`, `src/cards/after_worker_space.rs`, `src/cards/mod.rs`（variant定義・前提判定・投影・スコア集計）
- 配線: `src/card_events.rs`（dispatcher・handle_*・休眠ハンドラ）、`src/harvest.rs`（A062/A118 の計画駆動）、`src/model.rs`（牧場容量・ラウンド開始処理・`is_cooking`）、`src/registry.rs`（プール収集と資格導出）、`src/card_pool.rs`、`src/card_zones.rs`（左渡し搬送）、`src/score.rs`
- テスト: `src/cards/` 各ファイルの `#[cfg(test)]` 部、`src/card_events.rs` / `src/engine.rs` / `src/harvest.rs` / `src/renovation_followup_tests.rs` の単体テスト、`tests/` 配下（特に ch03/ch04/ch05/ch06 章別テスト、A055系のカード別テスト、`tests/t_128d1f02_action_space_triggers.rs`、`tests/p1_2_player_projection.rs`）
- 契約・仕様・台帳: `data/bga-card-tests/A*.json`（67件、計156ケース）、`data/bga-card-specs/A*.json`（67件）、`data/bga-card-base-ledger.csv`
- 検証スクリプト: `scripts/validate_bga_card_specs.py`, `scripts/card_verification_blockers.py`, `scripts/validate_card_catalog.py`
- 運用規則: `AGENTS.md`, `docs/design.md`

