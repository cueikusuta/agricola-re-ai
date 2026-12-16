# D帯 main 実装済み25枚 テスト網羅性・境界条件監査（DeepAI Deck D）

## 1. 対象範囲・基準コミット・実測方法

- 対象: `main` の実コードに実装済みのD帯25枚（本番定義の実測で確認。台帳の
  `implementation_status` 列は使っていない）。
- 基準コミット: `2cd95f770532cf68e980952d6d011074650e87f3`
  （`origin/main` / `main` / 監査開始HEADで一致を確認。2026-12-10 merge）。
- 作業ブランチ: `docs/deepai-test-audit-deck-d`（成果物は本ファイルの新規追加のみ）。
- 実測方法（再現コマンド・参照ファイル）:
  - 実装済み判定: `src/cards/*.rs` の `#[cfg(test)]` を除く本番コードから
    `D###` 定義を抽出。`src/cards/band_d.rs:verified_band_d_cards()` の19枚
    （D100/D105/D109/D005/D032/D034/D065/D063/D030/D035/D012/D062/D084/D007/
    D140/D143/D146/D164/D043）と、`src/cards/presets.rs` 本番コードの6枚
    （D004=`presets.rs:778`, D061=`:1323`, D054=`:1410`, D081=`:1428`,
    D026=`:2793`, D009=`:3050`）で合計25枚。他の `src/**/*.rs` 本番コードに
    D帯定義は無いことを全域grepで確認した（`src/registry.rs:1327` のD035特例は
    マージ処理であり新規定義ではない）。
  - 突き合わせ5点: (1)カード定義 (2)イベント配線
    （`src/cards/mod.rs` / `src/card_events.rs` / `src/harvest.rs` /
    `src/registry.rs` 等） (3)`src/cards/` 単体テストと関連 `src/` 内テスト
    (4)`tests/` 統合テスト (5)`data/bga-card-tests/D###.json` テスト契約ケースと
    `data/bga-card-specs/D###.json` 仕様（コスト・前提・人数適性・post_play）。
  - テスト数の数え方: 関数名にカードIDを含む `#[test]` 関数をカード帰属として
    数えた（補助ヘルパーは除外）。共有関数はカードごとに重複計上する旨を明記する。
  - 検証実行: Pythonゲート3本と対象を絞った `cargo test`（§8）。
    ローカル全件 `cargo test` は AGENTS.md 第18項に従い必須手順とせず、
    全PRの全件実行は GitHub Actions（`ci.yml`）が担う。
  - サブエージェント: 並列調査を試みたが、開始時点で他セッションの
    サブエージェント枠（上限2）が埋まっており委譲できなかったため、
    本監査は親セッションでの実測のみで実施した（§10参照）。

- ルール正本は2016年改訂版Lookout公式ルール、基本設計は `docs/design.md`
  （D帯固有の記述は検索範囲では確認できず、相違は検出していない）。
  一次資料（公式PDF等）には本タスクでアクセスしていないため、コード・仕様JSON・
  テスト契約の3者で食い違う点は「未確定」として選択肢・影響を明記した（§5）。
  カード原文の転記はしていない（IDと自分の言葉による要約のみ）。

## 2. 全体サマリー

| 区分 | 件数 | 内訳 |
|---|---:|---|
| 実装済みD帯（実測） | 25 | band_d 19 + presets 6 |
| 種別 | 職業7 / 小改良18 | 職業: D100 D105 D109 D140 D143 D146 D164 |
| テスト契約ケース総数 | 64 | 1枚あたり1〜5件（§3表。spec `review.test_case_ids` と全件一致） |
| カード帰属テスト関数 | 87（ユニーク86） | D140/D146共有の1関数を両カードに計上 |
| 評価: Strong | 10 | D007 D009 D026 D030 D032 D043 D054 D063 D065 D081 |
| 評価: Moderate | 9 | D004 D005 D034 D035 D061 D100 D109 D140 D143 |
| 評価: Weak | 6 | D012 D062 D084 D105 D146 D164 |

評価基準: Strong=発動・非発動・境界の主要値を直接assertし、コスト/前提/人数の
うち該当軸も実プレイ経路で検証。Moderate=主要な発動/境界はあるが、軸の欠落
（コスト不足・人数・一部の境界値・定義のみの検証）が1〜2軸ある。
Weak=テストが1〜3関数に限られ、主要ケース（on-play効果・負例・境界・実定義）が
未検証か、検証が複製定義/迂回フィクスチャに依存する。

深刻度の高い発見（詳細は§4）:

- **High**: D043の印刷点が仕様1点に対しコード0点（F-01）。
- **High**: D100のカテゴリ集合と `>=4`/`==4` が仕様契約・テスト・コードで不一致（F-02）。
- **High**: D004/D005のpost_playが仕様`left_neighbor_hand`に対しコード`PlayedArea`（F-03、未確定）。
- **High**: D012の受動効果（家畜を家に置けない旨）が未実装で契約ケースが宙吊り（F-04）。
- **High〜中**: D062/D084は定義の交換オプションではなくハードコード実行器が実効で、
  テスト側の複製定義が実定義と食い違う（F-05、F-13）。
- **中〜高**: レジストリの人数適性が仕様JSONの適性を無視し、D140/D143/D146/D164が
  書面上の不適人数でも実験プールに入る（F-06）。

## 3. 全対象詳細一覧

凡例: 発=発動, 非=非発動, コ=コスト（支払い/不足）, 前=前提条件, 人=人数制限,
界=境界条件。●=直接検証あり, ◐=部分的/定義のみ/間接, ○=なし, —=該当なし（コスト0等）。
「契約」は `data/bga-card-tests/<ID>.json` のケース数とID要約（自分の言葉）。
配線は代表Handlerのファイル:行（同種のdispatcher複製箇所は§4で補足）。

| ID | 定義（cost/pts/効果要約） | 配線 | 単体 | 統合 | 契約ケース | 発非コ前人界 | 総合 |
|---|---|---|---|---|---|---|---|
| D004 | minor, food1/0, OnPlayGainPerStored(stone/div1→wood) `presets.rs:778` | `mod.rs:2603`, `card_events.rs:716` | 2 | 0 | 2 (normal石3→木3 / zero石0→木0) | ●◐●—○◐ | Moderate |
| D005 | minor, food1/0, OnPlayGainPerCount(SownFields→clay) `band_d.rs:78` | `mod.rs:2667`, `card_events.rs:762` | 0（band_d内に無し） | 4 (`ch03`,うち3件は複製定義) | 2 (normal畑2→粘土2 / zero→0) | ●●●—○● | Moderate |
| D007 | minor, wood1/0, OnPlayGainIfRound{3,6,9,12}+PostPlayPassLeft `band_d.rs:277` | `card_events.rs:782,1400`, `mod.rs:2910` | 11 | 0（unit内にengine経路・replay含む） | 3 (round3→食3 / round12→食6 / round4→0) | ●●◐—●● | Strong |
| D009 | minor, cost[]+前提 羊2+OnPlayExchange(羊2→猪1牛1), LeftNeighbor `presets.rs:3050` | `mod.rs:2728`, `card_events.rs:733` | 2 | 4 (`ch06`,実定義+dispatcher) | 2 (normal / no-sheep拒否) | ●●●●◐● | Strong |
| D012 | minor, grain1/1, HarvestFeedingGain(food1) `band_d.rs:197` | `harvest.rs:600`（定義駆動） | 1（複製定義） | 0 | 2 (normal / house-animals) | ●○○—○○ | **Weak** |
| D026 | minor, wood1+reed1/1, Passive AllowMajorViaMinor(joinery&well限定) `presets.rs:2793` | `mod.rs:1437`付近のPassiveRule | 0 | 5 (`d026_e024`,実定義) | 2 (normal許可集合 / other-major不可) | ●●◐—◐● | Strong |
| D030 | minor, stone1/1, 前提 職業3 + EndGameBonus(下段major 3/4/5+→2/5/8) `band_d.rs:140` | `mod.rs:3095`付近 | 5 | 0 | 2 (three / less-than-three) | ●●●●●● | Strong |
| D032 | minor, wood1/0, EndGameBonus(最終収穫前畑貨物≥7→+2) `band_d.rs:90` | snapshot `harvest.rs:177`, scoring `mod.rs:3086` | 3 | 0 | 2 (normal7 / boundary6) | ●●◐—●● | Strong |
| D034 | minor, wood1+clay2/0, EndGameBonus(石部屋>家族→+4) `band_d.rs:100` | `mod.rs:3094`付近 | 2 | 0 | 2 (normal / boundary同数) | ●●◐—◐● | Moderate |
| D035 | minor, stone3+grain3/2, 人数ガード付きEndGameBonus(家畜閾値 2p7/3p5/4p4) `band_d.rs:161` | projection `registry.rs:1327`, scoring `mod.rs:3108`付近 | 0 | 3 (`d035`) +投影検証`p1_2_player_projection.rs:382` | 2 (2p / 4p。3p契約は無し) | ●●○—●● | Moderate |
| D043 | minor, wood1+reed1/**0**（仕様pts1）, OnPlayPlaceOnRoundSpaces[0,1,2,3]+回収 `band_d.rs:408` | `card_events.rs:1362,1377` | 0 | 4 (`ch04`,実定義) | 2 (normal / late12→[0,1]) | ●●◐—○◐ | Strong※F-01参照 |
| D054 | minor, clay2/1, StartRoundGainIfAccumulationAtLeast(Fishing≥3→食1) `presets.rs:1410` | `card_events.rs:1161` | 0 | 6 (`d054_trout_pond`,実定義) | 2 (normal=3 / not-triggered=2) | ●●◐—◐● | Strong |
| D061 | minor, 0/0, HarvestStartGainIfFields(grain畑≥3→食2) `presets.rs:1323` | `card_events.rs:1271` | 2 | 0 | 2 (normal3 / not-triggered2) | ●●—◐● | Moderate |
| D062 | minor, wood1/0, OnPlayGain(食2)+FeedingOptionalExchange(穀2/3/4→食3/6/9) `band_d.rs:211` | 交換は`harvest.rs:699`ハードコード（定義は無効） | 2（複製定義） | 0 | 5 (normal/onplay, exchange-2/3/4, not-enough) | ◐◐○—○○ | **Weak** |
| D063 | minor, 0/0, HarvestFieldGain(家隣接・収穫畑→食1/枚) `band_d.rs:125` | `card_events.rs:5913,8011`, `mod.rs:3556` | 0 | 10 (`d063_lynchet`,実定義) | 2 (normal2 / zero) | ●●—●●● | Strong※F-07参照 |
| D065 | minor, wood1/0, HarvestFieldGainIfGrainHarvestedAtLeast(2→穀+1) `band_d.rs:112` | `card_events.rs:1181`, `mod.rs:3601` | 3 | 3 (`harvest_feeding`) | 2 (normal2 / boundary1) | ●●◐—○● | Strong |
| D081 | minor, wood1/0, Passive RenovationReedDiscount1 + AfterRenovationGain(石1) `presets.rs:1428` | `mod.rs:2866`, `card_events.rs:1193` | 0（`renovation_followup_tests`4） | 0 | 2 (normal / stone-house) | ●●◐—◐◐ | Strong |
| D084 | minor, 0/0, OnPlayGainAnimal(羊1)+FeedingExchange(野菜1→保有種1) `band_d.rs:251` | 交換は`harvest.rs:720`ハードコード | 3（複製定義） | 0 | 3 (normal/onplay羊 / exchange / not-triggered) | ◐●——○◐ | **Weak** |
| D100 | occupation, 0/0, EndGameBonus CategoriesAtMaxFour `band_d.rs:39` | `mod.rs:3061` | 2 | 0 | 3 (one / multiple / at-5) | ●●—○○◐ | Moderate※F-02 |
| D105 | occupation, 0/0, AfterWorkerGain{ClayPit→食1, Western/EasternQuarry→穀1} `band_d.rs:50` | `mod.rs` after_worker経路 | 1 | 0 | 3 (clay / stone / other) | ●●—○○◐ | **Weak** |
| D109 | occupation, 0/0, OnPlayGain(木1)+AfterWorkerGain{穀種/野菜種/耕作→食2} `band_d.rs:63` | `mod.rs` after_worker経路 | 1 | 0 | 3 (on-play木 / sow食 / non-sow) | ●●—○○◐ | Moderate |
| D140 | occupation, 0/0, AccumCountGain{BuildingMaterials≥4→食1, Livestock≥4→食1} `band_d.rs:311` | `card_events.rs:999,3624` | 0 | 1共有 (`t_128`,実定義) | 4 (木4 / 羊4 / 木3 / mixed2+2) | ●◐—○○◐ | Moderate※F-06,F-09 |
| D143 | occupation, 0/0, AccumCountGain{NonWoodGoods≥3→木1} `band_d.rs:338` | `card_events.rs:3835` | 0 | 1 (`t_128`) | 5 (粘土/葦/石/食料3→木1 / 粘土2→0) | ●●—○○◐ | Moderate※F-10 |
| D146 | occupation, 0/0, AccumCountGain{BuildingMaterials≥4→食1, bonus_same_good1} `band_d.rs:356` | `card_events.rs:999,3624` | 0 | 1共有 (`t_128`) | 4 (木4 / 粘土4 / 木3→0 / mixed→0) | ◐○—○○◐ | **Weak**※F-09 |
| D164 | occupation, 0/0, AfterWorkerGainAnimalIfHomeEmpty{羊/豚/牛market→羊1} `band_d.rs:375` | `card_events.rs:1022,3700` | 0 | 1 (`t_128`,迂回フィクスチャ) | 1 (no-animals のみ、期待値が弱い) | ◐◐—○○○ | **Weak**※F-08 |

補足（数え方の内訳）:

- band_d単体テストモジュール全体は29テスト（`cargo test --lib band_d` で29 passed）。
  そこに含まれないカード（D005/D012/D035/D043/D062/D063/D084/D140/D143/D146/D164）は
  すべて他ファイルの単体/統合テストで担保されている（D012/D062/D084は複製定義）。
- 2人用プリセット（`verified_basic_card_set(2)`, `mod.rs:3737`）に実在するD帯は
  D026/D054/D061/D081の4枚のみ（D004は `!D` フィルタで除外、D009は
  `verified_exchange_cards` 自体がプリセット外、band_d 19枚は全てプリセット外）。
  一方、既定レジストリ（`registry.rs:1177-1195`）には独立プールとして全数が入り、
  人数適性は定義のMin/Maxガードから導出される（F-06）。
- 仕様JSONの `review.implementation_status` は25枚中15枚が `not_started`、
  5枚が `in_progress`、1枚が `tested`、4枚が `implemented` と、実コードと
  大幅にずれている。本監査の判定には使用していない（台帳列の巻き戻りと同種）。

## 4. 発見事項（優先度順）

### F-01（High）D043 印刷点の不一致: 仕様1点 / コード0点、固定するテストが無い

- 仕様: `data/bga-card-specs/D043.json` の `play.printed_points=1`。
- コード: `band_d.rs:408` は汎用 `card()` ヘルパー（`band_d.rs:23` で `points: 0`
  固定）経由で定義され `points=0`。明示定義のD012/D030/D035はいずれも仕様値通り
  （1/1/2点）なので、D043のみの取りこぼしと読める。
- テスト: `tests/ch04_place_on_round_spaces.rs` のD043 4件は配置量・回収・遅延プレイを
  検証するが、定義のcost/pointsは一切固定していない（`ch04_d043_amounts_are_0_1_2_3`
  はpayloadのみ）。
- 影響: 合計点・評価・MCTS報酬が1点ずれる。修正はコード側が濃厚だが、仕様JSONが
  正かどうかは一次資料で裏付ける必要がある（§5 U-1）。
- 次アクション（P0）: 定義テストで `cost=[wood1,reed1], points=仕様値` を固定し、
  仕様とコードのどちらかに寄せて不一致を解消する。

### F-02（High）D100 カテゴリ集合と閾値の意味が契約・コード・テストで不一致

- コード: `mod.rs:3061` は固定8カテゴリ（fields/pastures/grain/vegetables/sheep/
  boar/cattle/fenced_stables）について点数 `>=4` を数える。`score.rs` では
  前7カテゴリは最大4点にキャップされるが、fenced_stablesだけは無制限の個数であり、
  `>=4` と `==4` で挙動が変わる。
- 契約: `D100-scoring-multiple-categories-at-4` は rooms=4点も数えて期待+4だが
  コードはroomsを数えないため期待+3になる。`D100-scoring-category-at-5` は
  「5点は数えない」期待0（pureな点数値の抽象設定）だが、コードのfieldsは
  5畑でも4点にキャップされ数える側になる。仕様review自体が
  `needs_resolution`（`>=4` か `==4` か未解決と明記）。
- テスト: `d100_bonus_point_per_category_at_max_four` と
  `d100_three_point_categories_do_not_count` は fields/pastures/grain/fenced の
  4カテゴリのみ。vegetables/sheep/boar/cattleの境界、fencedが5個以上の場合、
  roomsが4点の場合のいずれも未検証。
- 次アクション（P0）: 人間判断（§5 U-2）の後、カテゴリ全数×{3点,4点,（可能なものは）
  5点相当}とrooms投入ケースを単体テストに追加し、契約JSONの期待値を是正する。

### F-03（High・未確定）D004/D005 の post_play: 仕様「左隣の手札」/ コード「プレイ済みエリア」

- 仕様: 両JSONとも `post_play.destination=left_neighbor_hand`。
  ただしD007/D009も同じ値で、両者は実際に左送りを実装済み・テスト済み。
- コード: D004 `presets.rs:790`、D005 `band_d.rs:78` の汎用経路はともに
  `PlayedArea`。D004単体テスト `d004_on_play_gains_wood_per_stone`
  （`presets.rs:893`）は `played_cards==["D004"]` をassertしており、
  仕様と正反対の挙動を固定している。D005の `ch03` テストはゾーンをassertしない。
- 検証ゲート（`validate_bga_card_specs.py`）はコードとの突き合わせをしないため
  この不一致は検出されない。
- 影響: 左送りなら再利用・手札枚数が変わるためゲーム性影響が大きい。
  どちらが正かはリポジトリ内資料だけでは確定できない（§5 U-3）。
- 次アクション（P0・人間判断）: 仕様JSON参照先（BGA wiki系URLは仕様JSON内）
  で裏付けを取り、誤り側（仕様JSONかコード+テスト）を修正する。

### F-04（High）D012 受動効果が未実装。契約ケース house-animals が宙吊り

- 仕様第2効果は「家に動物を置けなくなる旨の受動制限」
  （`data/bga-card-specs/D012.json` effects[1], passive/forbid系）。
- コード側に明記: `band_d.rs:190-194` のコメントが「印刷された受動効果は
  モデル化していない（家畜を家に置く状態がエンジンに無い）」と認めている。
- テスト: `d012_automatic_food_gain`（`harvest.rs:1310`）は食料+1のみ。
  契約 `D012-house-animals` に対応するRustテストは存在しない。
- 加えて同テストは複製定義を使い、複製側は `cost=[]/points=0`
  （実定義はgrain1/1点）と食い違う（F-13）。
- 次アクション（P0）: 受動効果を実装するか、仕様JSON側を「未実装」として
  明示的に切り分ける判断を記録し、後者なら契約ケースを除外理由付きで更新する。

### F-05（High〜中）D062/D084 の交換実効は定義ではなくハードコード。定義変更が効かない

- 定義側: D062/D084とも `HarvestFeedingOptionalExchange` に交換条件を保持する
  （`band_d.rs:219,259`）。しかし汎用dispatcherは同variantを
  `EffectResult::Resolved` の無効処理として扱い（`card_events.rs:1383,2799`）、
  実際の交換は `harvest.rs` の `FeedingPlan`（`d062_grain`/`d084_animal`）と
  `owns("D062")`/`owns("D084")` のID直書き（`harvest.rs:699-729`）で実行される。
- D012だけは定義駆動（`harvest.rs:594-608` が効果リストを走査）であり、
  3枚で実装方式が混在する。定義の `options` を書き換えても実ゲームは追随しない。
- テスト: D062は交換4（成功）と「交換3を計画したが穀2しかない（失敗）」の2件のみで、
  契約の exchange-2/exchange-3 はRustで未実行。on-play食料+2（契約normal）も
  Rustテスト無し。D084も on-play羊+1（契約normal）は無く、餌交換3件のみ。
  `FeedingPlan` 検証（`harvest.rs:135`、穀0/2/3/4以外を拒否）のテストも無い。
- 次アクション（P0/P1）: 定義駆動へ寄せるか、少なくとも「定義optionsは表示/評価用、
  実効はFeedingPlan」の二重管理をコメントとテストで固定する。exchange-2/3・
  on-play効果・プラン検証拒否のテストを追加する。

### F-06（中〜高）レジストリ人数適性が仕様の適性を反映せず、全人数で実験プールに入る

- 仕様適性: D140/D143/D146は2人不可、D164は2・3人不可（各仕様JSON `bga.eligibility`）。
- コード: `build_default_registry` はband_d等を `players=2..=4` で無条件収集し
  （`registry.rs:1177-1186`）、マージ時の既定経路（`registry.rs:1343-1371`）は
  Min/MaxPlayersガードが無いカードを「全人数適性」と判定する。レビュー状態は
  全カード `Unverified` 固定（`registry.rs:1220`）のため、公式プールには入らないが
  実験プール（`CardPool::new`, `registry.rs:1008`）には不適人数でも入る。
- テスト: 不適人数での除外をassertするテストは無い。band_d内の
  `band_d_cards_are_absent_from_the_two_player_preset`（`band_d.rs:911`）は
  対象IDが8枚しか列挙されておらず、D140/D143/D146/D164やD005等を含まない。
- 次アクション（P1）: 仕様適性をマージ時に参照するか、定義にMinPlayersガードを
  付けて投影で落とすか等、適性反映先を決めて（§5 U-4）、プール包含テストを追加。

### F-07（中・未確定）D063「収穫された畑」の数え方が remaining==1 固定で、コメントと矛盾

- コード3か所（`mod.rs:3556`, `card_events.rs:5913,8011`）は
  「作物あり かつ remaining==1」の畑のみを数える。一方コメントは
  「このフェイズに実る畑をちょうど数える」と書き、remaining>=2の畑も
  このフェイズに1つ実るため、文言と実装がずれている。
- テスト `d063_remaining_two_field_adjacent_to_house_does_not_count` は
  remaining==1実装を明示固定する（意図的な解釈であることは分かる）。
- 契約JSONは `harvested_fields_adjacent_house` という抽象カウントのみで、
  remainingの扱いを定めていない。どちらが公式解釈かはリポジトリ内で確定できない（§5 U-5）。
- 次アクション（P1・人間判断）: 解釈を確定し、コメント・契約・テストの3者を揃える。

### F-08（中）D164 は迂回フィクスチャでのみ検証。実経路（市場で取る→以後の家判定）と配置失敗が未検証

- テスト `d164_animal_market_with_empty_home_pays_sheep`（`t_128...rs:378`）は
  `dispatch_after_worker_with_previous` を直接叩き、市場から実際に動物を
  「取る」解決を経ず、プレイヤーは空のまま用意される。実ゲームでは市場動物は
  配置解決の後に家（放牧区/厩舎/ペット）にいるため「取った直後の空判定」は
  空市場で労働者を使った場合等にしか起きないはずで、その実経路の検証が無い。
- 2件目の検証は「ペットを1匹置いた状態でブロック」であり、市場で取った動物が
  ブロック要因になるケース（ハンドラのコメントで主張される順序）は
  フィクスチャとして再現されていない。
- 市場3種のうちCattleMarketの行は未検証（SheepMarketとPigMarketのみ）。
  配置先の内訳（放牧区/厩舎/ペット枠のどこに入ったか）はcountのみで未固定。
  収容余地が無い場合ハンドラは `Err("pet grower placement failed")` を返す
  （`card_events.rs:3726` 付近）ため、余地なしで失敗する境界も未検証。
- 仕様JSONは `effects=null`・review `needs_resolution`・契約1件のみ
  （期待値は `effect_verified:true` と弱い）で、仕様側の整備も追いついていない。
- 次アクション（P1）: `Game::apply` 経路の統合テスト（空市場/有り市場/余地なし）を追加。

### F-09（中）D140/D146 の mixed ケースと D146 負例が未検証。契約の mixed は抽象設定

- D140契約 `D140-take-mixed`（木2+粘土2→食+1）は「複数資源を合計4取る」抽象設定だが、
  実コードは使用した1スペースの事前蓄積数（単一資源の山）で判定する
  （`card_events.rs:3624`）ため、混合取得という事態自体が実エンジンに存在しない。
- Rustテストは単一資源4（発動）と3（非発動、D140のみ）を検証。D146は発動のみで
  3での非発動・mixed非発動の双方が未検証（契約には両方ある）。
- 事前スナップショット欠落時は「推測せず無効」（fail-closed）が仕様だが、
  このカード群に対するテストは無い。
- 次アクション（P1）: 契約のmixedケースを実エンジンで表現可能な形に直すか
  「抽象ケース」として注記し、D146の3→0境界テストを追加する。

### F-10（中・未確定）D143 の対象資源範囲が仕様JSON内部で矛盾

- 仕様の述語パラメータは対象資源に家畜・魚等を含み食料を含まないが、
  同仕様の契約ケースは「食料3→木+1」を期待する。JSON内部で矛盾する。
- コードは `NonWoodGoods` マッチャ（`card_events.rs:3835`）で、
  蓄積スペースの資源（粘土/葦/石/食料の山。木以外）が対象となり、
  家畜市場は資源を持たないため対象外。コメント（`band_d.rs:331-335`）は
  「食料も資源に数える。家畜は資源ではない」と明記しコード寄りの解釈を示す。
- Rustテストは粘土3（発動）と食料山3（Fishing、発動）、木3/粘土2（非発動）のみで、
  契約の葦3・石3は実行されていない。追加スペース系の食料山（行商人等）が
  対象に含まれるかも未検証（マッチャ上はMeetingPlace以外なら含まれる）。
- 次アクション（P1・人間判断）: 資源範囲を確定し（§5 U-6）、仕様述語を是正。

### F-11（中・未確定の疑い）D105 の「粘土蓄積」対象に Hollow が含まれない

- 定義はClayPitのみを列挙（`band_d.rs:50-54`）。しかしモデル上Hollowも
  粘土蓄積スペースであり（`model.rs:947`）、3人以上の盤面に現れる
  （`model.rs:913,917`）。印刷効果の「粘土の蓄積スペース」が単一スペース名を
  指すのか種別を指すのかはリポジトリ内では確定できない。
- 同様にD143のNonWoodGoodsはHollow（粘土）も拾うため、種別解釈の不統一があり得る。
- テストはClayPit×2 + 両採石場 + Forest非発動の1件のみで、所有者でない労働者や
  他蓄積（葦の河岸等）の負例も無い（単体1件としては発動経路は押さえている）。
- 次アクション（P2・人間判断）: 対象スペース集合を確定し、Hollow使用行を追加。

### F-12（中）コスト不足の検証が「定義の数値固定のみ」のカードが多い

- 支払いと不足拒否の双方を実プレイで検証するのは D004/D005/D009/D030 のみ。
- 定義数値の固定のみ（不足プレイ未検証）: D032/D034/D065（定義テストあり）、
  D043/D054/D026/D081（統合プレイは成功経路のみが多い）。
- 定義固定すら無い: D035（コストstone3+grain3・2点はRustで未固定。
  `tests/d035_fodder_chamber.rs` はボーナスのみ）、D007（definitionテストは
  あるが木不足での拒否は未検証）、D012/D062/D084（F-05/F-13の複製問題）。
- コスト0の職業カード群は該当なし。
- 次アクション（P1）: 各カードに「不足時は状態不変で拒否」の1件を追加する
  （汎用 `play` 経路の既存テストで足りる場合はその参照でよいが、カード別の
  固定は推奨）。

### F-13（中）複製定義によるテストが実定義の乖離を検出できない

| テスト箇所 | 複製側の主な乖離 | 検出されないもの |
|---|---|---|
| `harvest.rs:1024` (D012) | cost[] / points0（実: grain1 / 1点） | コスト・印刷点 |
| `harvest.rs:1036` (D062) | cost grain1 / points1（実: wood1 / 0点） | コスト・印刷点・on-play効果 |
| `harvest.rs:1069` (D084) | 一致（cost0/points0） | on-play効果（複製に無い） |
| `tests/ch03_onplay_per_count.rs:330` (D005) | 数値は一致 | 効果本体・ゾーン（costだけは実定義で固定`[960]`あり） |

- D062/D084は実行器が定義を読まない（F-05）ため複製の乖離がテストを壊さずに通過する。
- 次アクション（P1）: 複製を実定義参照へ置換し、少なくとも
  `cost/points/effects` の一致assertを1件ずつ追加する。

### F-14（低〜中）その他の個別の穴

- D004: 契約 `D004-zero`（石0→木0）の直接テストが無い（石3成功と食料不足拒否のみ）。
  また仕様のban_status=`strong` とeligibility 2=yesが併記され、プリセット除外理由が
  `!D` フィルタに依存する点も注記が必要。
- D007: テーブル外ラウンドは1,2,4,5,7,8,10,11を検証するが13,14が無い
  （14ラウンド目に小改良を出す経路は到達可能）。
- D026: 「他プレイヤーがD026を持つ状態で自分は使えない」（所有者限定）の検証が無い。
  MajorImprovement側スペースからはD026有無によらず買えることの確認も無い。
- D034: 粘土の家で部屋が家族を超える境界（石部屋でないため無効のはず）が未検証
  （木造ケースはあり）。
- D035: 契約に3人ケースが無い（Rustテストは補っているため実害は小さい）。
  生産物側は良好（3人数・境界・異種合計を検証）。
- D043: 12ラウンド目プレイ（契約late）に対応。13ラウンド目プレイ（翌14に0のみ）と
  14ラウンド目プレイ（何も残らない）の境界は未検証。cost不足も未検証。
- D054: `d054_accumulation_is_not_depleted` は複製したMapの不変性を見るだけで
  実処理の非消費を証明していない（ほぼ恒真のテスト）。
- D061: 休耕（remaining0）の穀畑を「畑数」に数えるかの境界が未検証。
- D081: 契約の正確な引算（葦2→1支払い）は、葦0で全額免除される経路の検証で
  代替されており、部分支払いの正確な残量assertが無い。2回目の改築でも
  石+1が再発する（every_use）ことの検証も無い。
- D084: on-play羊の配置先・余地なし時の扱いが未検証（F-05と同一）。
  餌交換の「保有種のうち放牧可能種のみ」という境界はテスト済み（良好）。
- D109: 契約の非発動ケースはDayLaborerだがRustはFarmlandで代替（実害小さい）。
  3種の播種スペースの完全性（盤面バリアントで増減しないか）は未固定。
- D140: 食料の山（Fishing等）はBuildingMaterials対象外だが、その負例は無い。
  石・葦の山での発動も未検証（木・粘土のみ）。
- D146: `bonus_same_good` は使用スペースの資源を+1する仕様だが、
  同一ラウンド複数回発動や、受け取り後に山が空になることの検証は無い（構造上問題なしと判断）。

## 5. 未確定事項・人間判断が必要な点

いずれも「リポジトリ内資料だけでは確定できない」論点。公式一次資料での確認が前提。

| ID | 論点 | 選択肢 | 根拠の強さ（リポジトリ内） | 影響 |
|---|---|---|---|---|
| U-1 (F-01) | D043印刷点 0か1か | (a)仕様JSON通り1点にコード修正 (b)0点が正でJSON修正 | (a)がやや強い（他3枚は仕様=コードで一致、D043のみ乖離） | 計1点。評価・報酬 |
| U-2 (F-02) | D100の対象カテゴリ集合と `>=4`/`==4` | (a)現コードの8カテゴリ`>=4`を正とし契約を是正 (b)roomsを含む集合に拡張 (c)fencedは`==4`のみ | いずれも決定的根拠なし（仕様reviewが未解決と明記）。カテゴリはscore定義上4点キャップのものが自然というコード側の理屈はある | ボーナス最大で数点差 |
| U-3 (F-03) | D004/D005のpost_play | (a)左隣送りが正（コード・D004テストを修正） (b)PlayedAreaが正（JSONを修正） | ほぼ互角。JSONには他カードで左送り実績があり形式は整っているが、コードには審議の痕跡が見当たらない | 再利用可否・手札循環 |
| U-4 (F-06) | 人数不適カードのプール制御 | (a)レジストリに仕様適性を反映 (b)定義に人数ガードを付与し投影で落とす (c)実験モードでは許容を明記 | 現状は(c)とも読めるが明記が無い。3人用カードの既存パターン（A145等の除外実績）は(a)(b)を支持 | 不適人数での出現（実験モード時） |
| U-5 (F-07) | D063の「収穫された畑」=remaining1のみか>=1か | (a)現行==1（テスト固定済み） (b)>=1（コメント文言通り） | (a)はテストに固定された意図的解釈。(b)は3か所のコメントが支持。決定的根拠なし | 発動頻度が変わる |
| U-6 (F-10) | D143の対象資源（食料・家畜・魚等） | (a)現行の非木資源の山（コード+コメント） (b)仕様述語パラメータ通り | 契約の食料ケースは(a)を支持し、述語パラメータは(b)。JSON内部矛盾のため(a)寄りが自然だが未確定 | 発動条件の広狭 |
| U-7 (F-11) | D105「粘土蓄積」の範囲（Hollow含むか） | (a)ClayPitのみ (b)粘土の山全般 | 根拠なし（定義は列挙型、D143は種別型で不統一） | 3人以上での発動有無 |
| U-8 (F-04) | D012受動効果の扱い | (a)実装する (b)当面見送りを仕様側に明記 | コードコメントは(b)の事情説明だが、JSON上は未解決扱いになっていない | 家畜配置の可否 |

補足: U-2/U-3/U-5/U-6/U-7は「推測で決めず、人間が一次資料で確定してから
コード・契約・テストを揃える」べき論点であり、本監査では現行挙動を正とは断定しない。

## 6. 優先度別 次アクション

### P0（設計・定義の不一致を潰す。人間判断とセット）

1. U-1: D043印刷点の確定と、定義固定テスト（cost/points/effects）の追加。
2. U-2: D100のカテゴリ集合・閾値の確定、契約JSON是正、全カテゴリ境界テスト追加。
3. U-3: D004/D005 post_playの確定、誤り側の修正（D004のplayed固定テストを含む）。
4. F-05: D062/D084の二重管理（定義options vs FeedingPlan）の解消方針決定。
   少なくとも exchange-2/3、on-play効果、FeedingPlan検証拒否のテスト追加。
5. F-04/U-8: D012受動効果の扱いを記録し、契約を実装か除外理由付き更新に落とす。

### P1（テスト追加で境界・コスト・人数を埋める）

1. F-06/U-4: 仕様適性の反映先を決め、人数プール包含/除外テストを追加。
   `band_d_cards_are_absent...` の列挙を網羅化する。
2. F-12: コスト不足（状態不変で拒否）のカード別テストを D007/D012/D026/D032/D034/
   D035/D043/D054/D065/D081 に追加。D035はcost/points定義の固定も。
3. F-13: 複製定義（harvest.rs/ch03）5箇所を実定義参照へ置換。
4. F-08: D164を `Game::apply` 経路で検証（空市場・有市場・余地なし・牛市場）。
5. F-09: D146の非発動境界（3→0、mixed→0）を追加。D140のmixed契約を実表現に直す。
6. F-07/U-5, F-10/U-6: 解釈確定後にコメント・契約・テストを統一。
7. F-14のうち D026所有者限定、D034粘土家境界、D043の13/14ラウンド目プレイ、
   D081の部分支払い残量assertと連発検証。

### P2（網羅の平滑化）

1. F-11/U-7: D105のHollow行。D143の葦/石3発動、D140の葦/石/食料山の負例。
2. D054の非消費テストを実処理で検証する形に置換。
3. D004-zero（石0→木0）、D007の13/14ラウンド目、D061の休耕穀畑の各境界。
4. 仕様JSONの `implementation_status` と `review.status`（needs_resolution 6枚）の
   棚卸し。コード実装済みとの乖離をこの監査の結果として更新する運用を決める。

## 7. 設計提案（テスト構造）

- **定義固定テストの型を統一する**: D054/D065/D007にある
  「cost/points/effectsを実定義からassert」パターンを全25枚へ横展開する。
  これだけでF-01、F-12（定義側）、F-13の大半が検出可能になる。
- **契約ケース↔Rustテストの対応表を機械化する**: 契約IDの文字列を
  Rustテストのコメント/名前に含める運用（D007/D030等は既にこの形）を全カードに広げ、
  契約ケースが「Rustで実行されたか」をgrepで数えられるようにする。
  本監査では §3 のように手作業で対応付けたが、継続運用には自動化が要る。
- **負例の型を統一する**: 「拒否時は状態不変」を `player` 全体比較でassertする
  パターン（D009の `assert_d009_rejected_without_state_change`）を、
  コスト不足・前提不足の検証に流用する。
- **人数適性はプールで固定する**: 定義個別のテストではなく
  `CardPool`/clone投影の包含表で固定し、仕様JSONの適性表と突き合わせる。
- **フィクスチャの実経路化**: D164のような「dispatcher直叩き+空プレイヤー」型は
  採取・配置の解決を飛ばすため、少なくとも1件は `Game::apply` 経路を併設する。

## 8. 検証ログ（ローカル実測）

Pythonゲート3本（Windows環境のため `python3` スタブではなく `python` 3.12で実行。
スクリプト本体は同一。catalogレポートの出力先は `/tmp` の代替として
OS一時ディレクトリ配下を使用）:

- `python scripts/validate_bga_card_specs.py` → `errors: []`（exit 0）
- `python scripts/card_verification_blockers.py` → `problems: []`, `register_holds: true`（exit 0）
- `python scripts/validate_card_catalog.py --report <temp>/catalog-report.json` →
  `errors: []`, 構造検証 `error_count: 0`（exit 0）

対象を絞ったRustテスト（いずれも全件passを確認。docs-only PRのため
ローカル全件実行は行わず、最終判定はPRのGitHub Actionsチェックに委ねる）:

- `cargo test --lib band_d` → 29 passed
- `cargo test --lib d0` → 41 passed（band_d + presetsのD004/D009/D061 +
  renovation_followupのD081等を含むフィルタ）
- `cargo test --test d035_fodder_chamber --test d054_trout_pond
  --test d063_lynchet --test d026_e024_major_via_minor` → 全binary pass
- `cargo test --test t_128d1f02_action_space_triggers --test ch03_onplay_per_count
  --test ch04_place_on_round_spaces --test ch06_onplay_exchange
  --test harvest_feeding` → 30+27+9+12+12 passed

## 9. 参照したファイル（抜粋）

- 定義: `src/cards/band_d.rs`, `src/cards/presets.rs`
- 配線: `src/cards/mod.rs`, `src/card_events.rs`, `src/harvest.rs`,
  `src/registry.rs`, `src/score.rs`, `src/policy.rs`
- 単体: `src/cards/band_d.rs`（verified_band_d_tests）, `src/cards/presets.rs`
  （各cfg(test)）, `src/harvest.rs`（tests）, `src/renovation_followup_tests.rs`
- 統合: `tests/t_128d1f02_action_space_triggers.rs`, `tests/d026_e024_major_via_minor.rs`,
  `tests/d035_fodder_chamber.rs`, `tests/d054_trout_pond.rs`, `tests/d063_lynchet.rs`,
  `tests/ch03_onplay_per_count.rs`, `tests/ch04_place_on_round_spaces.rs`,
  `tests/ch06_onplay_exchange.rs`, `tests/harvest_feeding.rs`,
  `tests/p1_2_player_projection.rs`
- 契約/仕様: `data/bga-card-tests/D*.json`（25件・64ケース）,
  `data/bga-card-specs/D*.json`（25件）
- 規約: `AGENTS.md`, `docs/design.md`（D帯固有記述の有無のみ検索）

## 10. 監査の限界

- 公式一次資料（2016年改訂版ルール本文・BGAカードページ本文）にはアクセスせず、
  リポジトリ内のコード・仕様JSON・契約JSON・コメントのみで突き合わせた。
  §5の未確定事項はこの限界によるもので、人間による一次資料確認が必要。
- サブエージェント枠が他セッションで占有されていたため並列調査は実施できず、
  単独調査の結果である（委譲自体は3区分で試行し、いずれも枠上限で失敗を確認）。
- テストの「実行結果」は上記対象テストのpassを確認したが、カバレッジ計測
  （行カバレッジ等）は行っていない。突き合わせは「どの値・条件がassertされているか」
  の静的監査である。
- 本監査ではコード・データの修正を行っていない。§6の次アクションは別Issue/PRでの
  実施を想定する（カード実装は仕組み単位バッチの原則、AGENTS.md第19項）。
