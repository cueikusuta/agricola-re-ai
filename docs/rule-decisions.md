# ルール解釈記録

実装中に公式ルールと設計の不一致・曖昧さを発見したら、ここに典拠・候補・影響範囲・人間の決定を記録。

- 現状：未判断事項なし（公式ルールの照合は未完了）。

## E098 / E101 のボーナス点と v5 の再演（#689）

旧 PR #327 の独立台帳は採用しない。E098・E101の獲得点は正規の職業プレイ時に既存の `Player::bonus_points` に加え、印刷点と分けて採点時に一度だけ合算する。v5のハッシュ材料や旧カードセットの受理条件は変更しない。E098・E101の対象効果を含むセットを読み込む場合は、イベントを正規に再演した各席のボーナス残高を保存値と照合する。他の正規効果による得点も同じ残高に含め、E098・E101だけの小計とは比較しない。

実盤対照は `tests/e098_prodigy.rs` の `e098_and_e101_accumulate_in_one_replayed_player_balance`。二つの進歩を持ってE098を出し、次のラウンド境界でE101を出す。両時点の得点、保存の再読、同一バイトの再保存、イベントと状態ハッシュを照合する。旧v5全体の再演保証を広げる変更ではない。


## 2026-11-04 公式付録に基づく確認済み修正

- **畑の得点**：0〜1枚は-1点、2/3/4/5枚以上は1/2/3/4点（Appendix p.11、"Field Tiles"）。初期ドラフトの誤った計算を修正。
- **パン窯**：Clay Ovenは1回のパン焼きにつき穀物ちょうど1→食料5、Stone Ovenは最大2→各4（Appendix p.2、"Major Improvements"）。上限を修正。
- **調理による野菜の食料化**：暖炉は野菜1→食料2、調理場は野菜1→食料3（Appendix p.2）。フリー変換を更新。
- **追加タイル**：4択の1つを選ぶとラウンド中ほか3つも使用不可。林の木材は選ばれなくても保持（Appendix p.8）。

### 追加で公式照合が必要

- パン焼きに複数の改善を同時利用する場合の細部指定を、現在の`bake: u32`から改善ごとの割当へ拡張すること。
- 柵の内部仕切り・牧場の拡張と分割の一般形を実装すること。
- [確認済み] 動物・資源・作物の一般供給は、物理トークンが不足したら代用品を使える。ルール上の有限上限にはしない。

## 畑タイル・カード畑・作物の数え方（#728）

- **畑**：農場の畑タイルと、カード自体が畑であると明記されたものを含む。単に畑と同じように使えるだけのカードは、畑の枚数には含めない。畑の枚数を指定するカード条件は `Player::fields()` を参照する。[公式付録 p.3](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=3)
- **畑タイル**：農場ボードに置いたタイルだけを指す。耕作時の隣接と終了時の「畑」点にはカード畑を含めない。[C017印刷面](https://agricola.cloudfree.jp/wp-content/uploads/C017.jpg)が指定する「ちょうど畑タイル3」も同じ。得点とこの条件は `Player::farm_fields()` で数える。[公式付録 p.5](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=5)、[同 p.11](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=11)
- **C017の飛び地**：畑タイルがちょうど3枚あるとき、C017で耕す1枚に限って既存の畑タイルへの隣接は不要。通常の耕作の隣接条件はそのままに、プレイ済みのC017で生じる畑の2区画は対局中と保存読込で合法。部屋や牧場の条件は変えない。[C017印刷面](https://agricola.cloudfree.jp/wp-content/uploads/C017.jpg)
- **小麦畑・野菜畑**：その作物が畑に現に残っている場合だけ該当する。手持ちの種や空の畑は対象外。A112/A064の収穫報酬はこの区分で、カードが宣言した畑数を超えて数えない。終了時の作物点には、畑に残っている所有作物も含める。[公式付録 p.5](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=5)、[同 p.11](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=11)
- **E070の輪作**：最後の作物を取り除いた時の本人の任意選択で、収穫だけに限らない。印刷文は反対種の作物をまけるだけで、作物や種を得るとは書いていない。通常の播種として手持ちの反対種1を使うと読む。[E070印刷面](https://agricola.cloudfree.jp/wp-content/uploads/E070.jpg)、[公式ルールブック p.9](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=9)

本節はカード畑への通常播種、E070の選択、B072の容量処理を実装・配布済みとするものではない。

## A042 と A077：印刷面にあるスペース名と受け取り先（#782）

- [A042 印刷面](https://agricola.cloudfree.jp/wp-content/uploads/A042.jpg)は「漁」と「森林」のみ。本人が利用すると順に木材1・食料1を追加する。小森・林は別のスペースなので対象外。
- [A077 印刷面](https://agricola.cloudfree.jp/wp-content/uploads/A077.jpg)は出した時にレンガ1。本人を含む誰かが猪市場を使うたび、カードの所有者だけがレンガ2を得る。動物を受け取るプレイヤーとレンガの受取人は一致する必要がない。 猪市場の配置で一度だけ確定し、配置した人のA017による耕作の選択や再開で二重に発動しない。他カードの全席効果の既存順は変更しない。
- 標準59枚・実験プールの収録IDと順序は変更しない。新規対局の2定義だけが変わる。保存に埋め込まれた旧定義は従来どおり再演し、保存形式は変更しない。旧監査PR #411の親ブランチや他カードの変更は取り込まない。

## A057 搾乳施設：遊休スペースと頭数別の段階（#750）

[印刷面](https://agricola.cloudfree.jp/wp-content/uploads/A057.jpg)では木2、1点、未使用スペース4以上が前提。建物・畑・牧場がなくても厩があれば使用済み。プレイした本人だけが羊1/3/4頭以上で食料2/3/4、牛1/2/3頭以上で食料2/3/4を得る。種別ごとに到達した最高段階のみを一度取り、羊と牛の結果は合算する。後から家畜を増やしても再発動しない。追加は実験2〜4席のみで通常59とカードなしは維持する。

## 2026-11-04 M1追加検証：柵とパン焼き

- **牧場内の分割**：既存牧場を内部柵で分けることは認められる。2016年リバイズド版公式付録 p.7（Fencing）・ルールブック p.8（Animal Husbandry）。完成済みの外周柵を取り壊すことは認められない。`FenceDetailed` は分割後の牧場領域と家畜の配置を明示する。
- **パン焼き時の設備選択**：公式ルールブック p.10・付録 p.2。交換はいつでも自由な「パン焼き」アクションがある時だけ。各Clay Ovenは1粒を食料5、Stone Ovenは最大2粒を各食料4にする。複数設備の選択は新しい `BakeAllocation` で外部ポリシーから明示できるようにする。
- **追加したモデル**：`SowDetailed`・`BuyDetailed`。旧来の整数 `bake` はテスト互換のため残し、決定的な割当を実行する。
- **未解決**：入手した動物をどの牧場に割り当てるかと繁殖後の移動のルール細部、カードフックと収穫ポリシーのログ完全再現性は引き続き受け入れ前の検証対象。


## Issue #27: 大きな進歩の購入方法（2016改訂版）

- 公式付録 p.2「Major Improvements」：全10枚の建築費・得点・工房変換。かまど（Fireplace）を保有していても、調理場（Cooking Hearth）を**建築費で購入**できる。既存のかまどを返却するのは代替手段であり強制ではない。
- 新しい `Detail::BuyWithMode` は `PurchaseMode::Pay` と `PurchaseMode::Exchange(Fireplace2/Fireplace3)` を明示できる。従来の `Detail::Buy` は互換性のため自動交換を継続。
- 2016年版の付録 p.2 は https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf 。カード本文や画像を公開リポジトリへ含めない。

## 2026-11-04 公式ルールブックp.12：一般供給の有限性

- 公式ルールブック末尾の「Number of Components」は、各プレイヤーの**人5、厩4、柵15**だけを意図的な個数上限とし、それ以外の共有トークンが不足した場合はgoods tilesまたは代用品を使用できると明記する。
- よって羊18/猪15/牛13、木30/粘土24等は同梱の物理的なコマの数であり、ゲーム内の獲得数の上限ではない。シミュレーターでは一般供給を有限化しない。Game::validate は個人コマの上限をチェックする。
- 根拠：https://lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf p.12、Number of Components。

## Issue #45: 厩の設置場所（2016版ルールブック p.8）

- 「Farm Expansion」で新しい厩を建設できるのは、部屋・畑・牧場タイルのない農場マスだけ。すでに牧場になったマスに厩を後付けするのは不可。
- 逆方向（先にタイルのないマスに厩を建て、後からそのマスを柵で囲う）は合法。囲いの中の厩はその牧場の収容能力を倍増する。
- `build_stable` は `Tile::Empty` のみ受け入れ、`build_pastures` は既存の厩を囲う処理を維持する。失敗時の不変性と順序の回帰テストを追加。
- 根拠： https://lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf p.8。

## 2026-11-08 M8-2 詳細操作API監査（#109）

対象：`Game::validate_action` / `Game::apply` / `Game::apply_free` と `SimpleDetails` の候補集合。
回帰テスト：`tests/m8_detail_api_audit.rs`（18件、`cargo test --test m8_detail_api_audit`）。

- **確認できた受理**：`SimpleDetails` が作らない詳細も、共通検証器が受理することを確認した。柵の複数牧場（1アクションで2牧場）、畑の任意マス・2マス目以降の隣接要求、部分播種と作物混在、2室+厩の同時建設、牧場/厩/ペット/調理/破棄の混在配置、炉→かまどの順の明示パン焼き、かまどを購入費で買う選択、給餌順序の明示、収穫前の作業取消不能性、フリーアクションの変換・調理・破棄・再配置、播種のみ／新規開墾マスへの播種。
- **確認できた拒否**：重複・非連結・重なり牧場、未接続の2枚目畑、種不足・重複播種、厩の部屋マス設置、牧場の異種混在・頭数不一致、設備の重複使用・炉の能力超過、非炉への即時パン焼き、不正な給餌順序、家畜を増やす再配置。いずれも状態ハッシュ・ログ・使用済みスペースを変えない。
- **回帰**：非既定詳細を含む操作列が `save_json`/`load_json` と `Game::replay` で同一ハッシュになることを確認（状態を改変しない自然な対戦列で検証）。

### 確定（Muse 経由で共有された 2026-12-26 の裁定）

1. **柵と牧場**：牧場はすべて柵で囲い、新しい牧場は既存牧場（初回は同時に作る他の牧場）と辺で接続し、全体で一つのネットワークになる。既存牧場を新しい内部柵で分割してよい。すでに置いた柵の撤去・移動は不可。通常アクション、仕様上の例外がないカード付与、および候補表示・保存検証で同じ幾何的条件を確認する。
2. **部屋数の上限**：人物数上限と別の規則であり、部屋に独自の上限はない。農場15マス、建設場所の辺接続、占有・資材の制約は維持する。6部屋以上も合法。
3. **生の作物→食料**：小麦・野菜はそのまま、1個あたり食料1に変換できる。暖炉・調理場等を使用する料理はこれと別の選択で、設備の変換率と料理に伴うカード効果を適用する。生食は設備を使用した扱いにしない。保留中のゲームへの割込みの実装は、既存継続・収穫決定の正準契約を維持する別課題。


## C005（改修）・D109（種まきの達人）の照合（PR #669 / #1308）

### C005 の進歩カウントと移動先

- 第三者資料の [BGA カード Wiki](https://agricola.cloudfree.jp/?p=3084) と非公式 Compendium v4.1（C005 Remodeling）に基づく #669 の調査は、所有する大進歩のみを数え、使用後に左隣へ渡す解釈を示している。これらは公式一次資料ではなく、今回原典を新たに照合していない。
- **未解決・未実装**：現行 `src/cards/band_c.rs` は `CountKind::Improvements` を使い、プレイ済み小進歩と大進歩を数える。C005 自身も数える現行シナリオがある。カード定義も `card()` の既定移動先を使用しており、左隣へ渡す仕様と一致しない。大進歩のみへの変更・移動先の修正と回帰検証は未実施。
- `data/bga-card-specs/C005.json` と `scripts/build_bga_card_specs.py` は `count[improvement]` の語義を未解決（`partial`、Issue #349）としている。公式印刷カード等の一次資料との照合および実装・テストの追従が必要であり、`bga_checked` に変更しない。

### D109 の発火主体

- [BGA カード Wiki](https://agricola.cloudfree.jp/?p=2812) と非公式 Compendium v4.1（D109 Sowing Master）を参照した #669 の調査では、種まきアクションを持つスペースの使用者がカード所有者のときに食料を得る解釈となる。いずれも二次資料であり、公式一次資料の新規照合は行っていない。
- 現行 `data/bga-card-specs/D109.json` は所有者の使用と記載済み。`src/cards/band_d.rs` の既存ディスパッチテストは、所有者自身の使用で発火し、他プレイヤーの使用では所有者にも他プレイヤーにも食料を与えないことを検証する。#1308 が主張した `tests/card_scenarios/band_d.rs` への追加は行っていない。

## 2026-12-04 シナリオテスト移行（PR #665）に伴うルール確定：C005（改修）・D109（種まきの達人）

### C005 改修（Remodeling）の進歩カウント範囲

- **確定内容**：C005 が数える進歩は**所有する大きい進歩（Major Improvements）のみ**であり、小進歩および C005 自身は含めない（C005 自体は小進歩であり、プレイ後に左隣の手札へ渡されるため自分の前にも残らない）。
- **出典**：
  - Agricola: Revised Edition Unofficial Compendium v4.1（C005 Remodeling）：*"You immediately get 1 clay for each clay room and for each major improvement you have."*
  - BGA カード Wiki（https://agricola.cloudfree.jp/?p=3084）：「すぐに、レンガの部屋1つにつきレンガ1を得て、所有する大きい進歩1つにつきレンガ1を得る。このカードを出したあと、あなたの前に置かず、左隣のプレイヤーの手札に入れる。」
- **実装・仕様反映（未実施・語彙拡張を要する後続タスク）**：未実施。現行 `src/cards/band_c.rs` の C005 は `CountKind::Improvements` のまま（プレイ済み小進歩＋所有大進歩＋C005 自身を数えるため、確定ルール「大進歩のみ」と不一致）。`CountKind::MajorImprovements` バリアントは存在せず、`docs/agents/card-worker.md` §3および AGENTS.md §3により既存語彙への新バリアント追加は語彙拡張タスクとして分離するため、本PRでは実施しない。`data/bga-card-specs/C005.json` は `review.status: "partial"`、`unresolved_fields` に `count[improvement]` 語義不一致を残し、`bga_checked` へ昇格していない。`band_c.rs` / `C005.json` / `scripts/build_bga_card_specs.py` の実装・テスト追従および `bga_checked` 昇格は、`CountKind::MajorImprovements` の語彙拡張を含む別Issue/PR に譲る。

### C005 改修（Remodeling）の実装（Issue #1967：大進歩のみ数え・石造り部屋確定、2026-12-21）

- **実装済み**：Issue #1967 により、上記「確定内容（大進歩のみ）」を実装した。
  - `src/cards/types.rs` の `CountKind` に `MajorImprovements` バリアントを追加。`CountKind::Improvements`（小進歩＋大進歩を数える既存語彙）は他カード向けに維持し、C005 のみが新バリアントを使用する。
  - `src/cards/band_c.rs` の C005 は第2エフェクトを `CountKind::Improvements` → `CountKind::MajorImprovements` に変更。カウント対象は `player.improvements.len()`（所有する大進歩のみ）。小進歩（C005 自身を含む）は数えない。
  - ディスパッチ腕を `src/cards/mod.rs`・`src/card_events/on_play.rs`・`src/policy/card_choice.rs`（AI 評価用推定）に追加。
- **石造り部屋（石室）の扱いを BGA で確定・記録**：
  - BGA カード Wiki（https://agricola.cloudfree.jp/?p=3084）の C005 本文は「レンガの部屋1つにつきレンガ1」と明記。レンガの部屋（clay room）は石造り部屋（stone room）を含まない。石の家は石の部屋を持ち、レンガの部屋ではない。
  - これに基づき `src/cards/play_cost.rs` の `clay_room_count` を「`House::Clay` のみ」に変更（`House::Clay | House::Stone` → `House::Clay`）。石造り部屋はレンガの部屋として数えない（石の家では部屋からのレンガは0）。
  - 確定：C005 の「レンガの部屋」カウントは石造り部屋を含まず、BGA の扱い（石室はレンガ室に非該当）に合致する。
- **テスト**：`tests/card_scenarios/band_c.rs` の `c005_normal_and_pass_left`（2部屋＋大進歩1 → レンガ3、C005 自身は不参入）、`c005_zero_clay_rooms_and_improvements`（木の家・大進歩なし → 0）、新規 `c005_counts_only_major_improvements_not_minor`（小進歩を前に置いても大進歩のみ計上 → 3）、`c005_stone_rooms_not_counted_as_clay_rooms`（石の家・大進歩1 → 部屋0＋大進歩1＝レンガ1）で「数える場合／数えない場合」を検証。
- **仕様 JSON の残課題**：`data/bga-card-specs/C005.json` の `review.unresolved_fields`（count[improvement] 語義不一致）は本実装で解消されたが、本 PR では spec/ビルダの再現性担保（bga-card-contract）を乱さないよう JSON を手動更新せず、解決事実を本記録に残す。spec の `count[improvement]` → `count[major_improvement]` への書き換えと `bga_checked` 昇格は別途実施する。

### D109 種まきの達人（Sowing Master）の発火主体

- **確定内容**：D109 の「種をまく」アクションを持つアクションスペース使用時の食料2獲得は**所有者本人の使用のみ**で発動し、他のプレイヤーの使用では発動しない。
- **出典**：
  - Agricola: Revised Edition Unofficial Compendium v4.1（D109 Sowing Master）：*"When you play this card, you immediately get 1 wood. Each time after you use an action space with the 'Sow' action, you get 2 food."*
  - BGA カード Wiki（https://agricola.cloudfree.jp/?p=2812）：「このカードを出したとき、すぐに木材1を得る。「種をまく」アクションを持つアクションスペースを使用するたび、食料2を得る。」（他プレイヤー言及なし）
- **実装・仕様反映**：Rust 実装はもともと所有者限定で正しいため（`src/cards/band_d.rs` の D109 は `AfterWorkerGain` で所有者のみ発火し、`d109_dispatcher_route_matches_the_helper_boundary` テストで他プレイヤー使用時の不発をピン留め済み）。`data/bga-card-specs/D109.json` の `effects[1].notes` は PR #428 で「any player」誤記から所有者限定へ修正済み。本PR（#1308）はドキュメント記録のみでコード・テスト追加は行わず、`tests/card_scenarios/band_d.rs` への新規追加も行わない。

## Issue #390: A109 小商人 の発火経路（2026-12-12 決定）

- **状態**: 決定済み（人間の決定を記録。実装は未反映。下記「未反映の実装差分」を参照）
- **対象**: A109 小商人（`AfterImprovementPlayedGain`）と、同じ述語 `improvement_played_from_hand` / `via_major_or_minor_action` を使う仕様（C137・D117・D118・E165）。本節が決めるのは**発火経路の分類**であり、他カード固有の残論点は決めない。
- **仕様JSON**: `data/bga-card-specs/A109.json`、テスト契約 `data/bga-card-tests/A109.json`（本決定に同期済み）

### 決定

発火条件は「**大進歩または小進歩（Major or Minor Improvement）アクションのときに、手札から小進歩を出した**」場合。判定は**アクションの種類**で行い、置いたマスや人物の有無では判定しない。市場からの大進歩購入は「手札から出す」ではないため対象外。

| 経路 | 公式付録のアクション名 | A109 | 根拠 |
|---|---|---|---|
| 大進歩マス（Major Improvement）で小進歩プレイ | Major or Minor Improvement | **発火** | アクション名が一致し、手札から出す |
| 改築併用（House Redevelopment の後段） | 1 Renovation **and afterward Major or Minor Improvement** | **発火** | 後段が文字どおり Major or Minor Improvement アクション。手札から出せる |
| 集会所（Meeting Place の後段） | Become the Starting Player **and afterward Minor Improvement** | **不発** | 付与されるのは Minor Improvement アクションであり Major or Minor ではない |
| 家族成長（Basic Wish for Children の後段） | Family Growth with Room Only **and afterward Minor Improvement** | **不発** | 同上（Minor Improvement のみ） |
| レッスン（Lessons） | Play an Occupation | **不発** | 職業アクションであり進歩アクションではない |
| 大進歩の購入（`Detail::Buy` / `BuyDetailed` / `BuyWithMode`） | （Major Improvement アクション内の購入） | **不発** | 供給ボードからの購入で、手札から出す行為ではない |
| 農場再開発（Farm Redevelopment） | 1 Renovation and afterward Build Fences | **不発** | 後段は柵建設で進歩アクションが無い |
| カードが付与する **Minor のみ**のアクション（例: B093/B096 の付与） | Minor Improvement | **不発**（下記「導出」） | 付与されるのは Minor のみで Major or Minor ではない |
| カードが付与する **Major or Minor** アクション（`grant_action: major_or_minor_improvement`） | Major or Minor Improvement | **発火**（下記「導出」） | アクション名が一致し、手札から小進歩を出す |

### 導出した範囲（人間が明示した3点以外は、同じ規則を当てはめた結果）

人間が明示的に決めたのは、改築併用=発火、集会所=不発、大進歩購入=不発の3点（大進歩マス・家族成長・レッスンは公式文言と実装で一致済み）。カードが付与するアクションは決定文に無いため、**アクション名で判定する**という同じ規則を当てはめて分類した。異論があれば Issue #390 で差し替える。

- 付与が **Minor のみ**（B093「Sow or Build Fences」・B096「Minor Improvement action」など）→ 不発。
- 付与が **Major or Minor** を明示する効果（語彙 `grant_action: major_or_minor_improvement`）→ 発火。ただし現行エンジンの `RoundSpaceGrantedAction` は `MinorImprovement` しか持たず、本番でこの形を出すカードは未実装。実装時にフラグを true にする。

### 典拠

- **公式（2016年改訂版 Lookout 付録）**: 第6節 Action Spaces のアクションスペース名。Major Improvement マスは "Major or Minor Improvement"、House Redevelopment は "1 Renovation and afterward Major or Minor Improvement"、Meeting Place は "Become the Starting Player and afterward Minor Improvement"、Basic Wish for Children は "Family Growth with Room Only and afterward Minor Improvement"、Farm Redevelopment は "1 Renovation and afterward Build Fences"。URL: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
- **裁定（第三者）**: BGG thread 2941472 と BGA フォーラム t=26686。BGA 実装者（Tisaac）が「集会所（Meeting Place）の小進歩では発動しない」「改築（renovation）では発動する」と回答。BGG 側の要約も「major or minor の**選択肢がある**マス（Major/Minor マスと Stage 2 の改築）」と整理している。
- **wiki 寸評**（https://agricola.cloudfree.jp/?p=3316）: 効果欄は公式文言どおり。寸評に「改築＋進歩のマスでも発動する」とあり、本決定と一致する。
- **カード原文は収録しない**（`AGENTS.md` 6項）。上記はアクション名と裁定の要約のみ。

### Issue #390 内の過去コメントとの関係（重要）

- 2026-11-22 の「決定訂正」コメント（**改築併用は発火 / 大進歩購入は不発**）と本決定は**一致**する。本決定はこれを正とする。
- 2026-11-30 の「確認結果」コメントは「改築併用は不発」としており、**本決定が上書きする**（改築併用は発火）。同コメントの他の判断（大進歩購入・家族成長・レッスンは不発、集会所は未確定→本決定で不発）は維持する。
- PR #564（2026-12-09 マージ）は 11-30 の判断に合わせて仕様JSONを「改築併用=不発」に書き換えたが、そのマージコミット `deb3e9ea` は現在の `main`（`dfa59e7`）の祖先ではない。`git show origin/main:data/bga-card-specs/A109.json` は #564 以前の文面と一致し、`gh api` の該当パス履歴も `070414b9`（2026-11-08）以降の変更を示さない。同様に #840（`PlayMinorChoice` を true に変更）も `main` の `src/engine.rs` には入っていない（同 2913 行は `false`）。したがって本決定の適用は「差し戻し」ではなく、正本を一度だけ決定に合わせる作業になる。

### 未反映の実装差分（本決定に対する実装の現状。`src/` は本 PR で変更しない）

行番号は `main` のマージ（2026-12-12、`18bf9aa`）を取り込んだ後の実測値。以後の変更でずれるため、探すときは括弧内のアンカーを使う。

A109 の判定は `dispatch_play` の `is_improvement_action` 引数（`src/card_events/dispatch.rs:275`、Phase 4b は同 460 行）で行う。**特に断らない限り、経路は正しいがフラグだけが違う。**

| 経路 | 位置 | 現在のフラグ | 決定との差 |
|---|---|---|---|
| `Space::MeetingPlace` + `Detail::PlayMinor` | `src/engine.rs` 2401 の `Space::MeetingPlace` 腕 → 2450 の `dispatch_play` | true | **不一致**（不発とすべき） |
| `Space::MeetingPlace` + `Detail::PlayMinorChoice` | `src/engine.rs` 2486 の腕 → 2973 の `dispatch_play` | false | 一致 |
| `Space::MajorImprovement` + `Detail::PlayMinor` | `src/engine.rs` 2896 の `dispatch_play` | true | 一致 |
| `Space::MajorImprovement` + `Detail::PlayMinorChoice` | `src/engine.rs` 2932 の腕 → 2973 の `dispatch_play` | false | **不一致**（発火すべき） |
| 家族成長 + `Detail::GrowWithMinor` | `src/engine.rs` 2731 以降 → 2755 の `dispatch_play` | false | 一致 |
| レッスン + `Detail::PlayOccupation` | `src/engine.rs` 2645 の `dispatch_play` | false | 一致 |
| カード付与の `RoundSpaceAction::ChooseAction` → `RoundSpaceGrantedAction::MinorImprovement` → `execute_work(Space::MajorImprovement, …)` | `src/engine.rs` 2131 の `ChooseAction` 腕（2142-2150 で `MinorImprovement` / `Space::MajorImprovement` に対応づけ）→ `execute_work` → 2896 の `dispatch_play` | **true**（同じ 2896 行を通るため） | **不一致**（不発とすべき）。経路自体は正しいが、盤面の `MajorImprovement` と区別が付かない |
| 改築併用（`Space::HouseRedevelopment` の `Detail::Renovate { bonus_improvement, .. }`） | `src/engine.rs` 3074-3100（`bonus_improvement` → 3571 `buy_improvement`） | 手札の小進歩を出す経路なし | **未実装**。`bonus_improvement` は `Option<Improvement>`（市場の大進歩10種、`src/model.rs`）で、手札の小進歩を出す道が無い |
| 大進歩購入（`Detail::Buy` 系、`buy_improvement`） | `src/engine.rs` 3571 | `dispatch_play` を通らない | 一致（不発） |
| 農場再開発（`Space::FarmRedevelopment`） | `src/engine.rs` 3135 以降 | 進歩アクションなし | 一致（不発） |

**B049 天秤との結合（重要）**: B049 の `AfterPlacementGainIfImprovementsEqualOccupations` ハンドラは `src/card_events/dispatch.rs:433` にあり、A109 と同じ `if is_improvement_action`（同 460-505 行）の内側で呼ばれる。B049 の文面は「進歩か職業をあなたの前に置くたびに」であり、**アクション種別に依存しない**。したがって集会所のフラグを false にすると B049 が集会所経路で発火しなくなる（退行）。実装時は A109 用の「アクション種別」ゲートと B049 用の「配置された」ゲートを分離する必要がある。

### 後続の作業（本 PR の範囲外）

1. `src/engine.rs` の 2 箇所（`MajorImprovement` + `PlayMinorChoice`（2932 の腕）を true、`MeetingPlace` + `PlayMinor`（2450 の `dispatch_play`）を false）を直し、B049 のゲートを分離する。
2. カード付与の Minor Improvement アクションが A109 を発火しないよう、付与経路を盤面の `MajorImprovement` と区別してフラグを false にする（B049 は別ゲートで維持）。
3. 改築併用で手札の小進歩を出せる詳細形（`Detail::Renovate` の `bonus_improvement` 拡張）を追加し、その経路だけ true にする（`docs/vocab-design/improvement-action-remapping.md` の設計と接続）。
4. `tests/ch04_after_improvement_played.rs` に、集会所・付与アクションの不発、`PlayMinorChoice` の発火、改築併用の発火を追加する。

## 2026-12-04 プロジェクト方針（人間の決定）：出典間の食い違いは BGA を優先

- **決定事項**：カード仕様の照合において出典同士が食い違う場合は、**BGA（Board Game Arena / BGA アグリコラカード情報 wiki）のものを優先する**。
- **適用範囲**：今回の未確定5件（`A036`・`B005`・`B168`・`C083`・`D057`）だけでなく、**今後のすべてのカード仕様照合・再照合にもこの方針を適用する**。
- **運用上の注意**：新しい一次証拠で覆ったわけではなくプロジェクト方針（人間の決定）としてBGA優先を採用した箇所は、一次出典による確定と区別して記録する。

## 2026-12-04 BGA wiki と Unofficial Compendium v4.1 の食い違い9件の出典検証・確定記録

対象9件（`A036`・`B005`・`B117`・`B120`・`B168`・`C006`・`C034`・`C083`・`D057`）について、一次出典の優先順で検証し、一次出典のみで確定できなかった5件については上記の人間の決定（2026-12-04、出典が食い違う場合は BGA 優先）に基づき確定とした（全9件確定：一次出典で確定4件・人間の決定で確定5件）。

**仕様JSONの扱い（進行中PRとの重複チェック結果）**：対象9件はいずれもオープン中のPRが `data/bga-card-specs/{ID}.json` を変更しているため（`A036`: #395/#618、`B005`: #617、`B117`: #652、`B120`: #395、`B168`: #652、`C006`: #406、`C034`: #651、`C083`: #613、`D057`: #648）、本PRでは仕様JSON・テストJSONには触れず、本ファイルへの記録のみを行う。進行中PRが片付いた後、各項目の「進行中PR解消後の仕様JSON反映内容」に従って仕様JSONへ反映し、`needs_resolution` となっているカードは `bga_checked` に戻す。

### 一次出典で確定できたもの（4件）

1. **B117 情報屋（Informant）— 確定：プレイ時に即時の木材1あり**
   - **確定した読み**：プレイ時に即座に木材1を得て、さらに各労働フェイズ終了後にストックの石材がレンガより多ければ木材1を得る（BGA wiki 側が正）。
   - **根拠**：PlayAgricola カードDB（`id=8900`）に `"When you play this card, you immediately get 1 wood. After each work phase, if you have more stone than clay in your supply, you get 1 wood."` と登録されており、2018-11-04 の更新ログに `UPDATE added "When you play this card, you immediately get 1 wood."` と明記されている。BGA フォーラムでもプレイ時即時1木の実機挙動が言及されており、BGA wiki および日本語解説とも一致する。Unofficial Compendium v4.1 は 2018-11-04 更新前の旧文面を残している。
   - **進行中PR解消後の仕様JSON反映内容（重複：#652）**：`effects[0]` のプレイ時即時木材1を維持し、`review.status` を `needs_resolution` → `bga_checked`、`review.unresolved_fields` を `[]` に戻す。
   - **出典**：
     - PlayAgricola (`id=8900`): http://playagricola.com/Agricola/Cards/index.php?id=8900
     - BGA Forum (`t=31973`): https://hu.boardgamearena.com/forum/viewtopic.php?t=31973
     - BGA Help (`Gamehelpagricola`): https://en.doc.boardgamearena.com/Gamehelpagricola
     - BGA wiki (`?p=3140`): https://agricola.cloudfree.jp/?p=3140
     - note.com 解説: https://note.com/gamecafe_level/n/n897504036772

2. **B120 掃除屋（Sweep）— 確定：印刷カード原文は「最新のラウンドカードの左隣」（BGA版のみ盤面適合で「上隣」に独自改変）**
   - **確定した読み**：印刷カード（物理版）の原文は **「一番新しくラウンドスペースに置かれたカードの左隣（left of the card that has been most recently placed on a round space）」**（Compendium v4.1 側が印刷原文として正。物理ボード上ではラウンド1〜6または8〜12のアクションスペースが対象）。
   - **根拠**：Compendium v4.1 および BGA フォーラム（`t=46225`）が物理版原文として `"Each time before you use the action space card left of the card that has been most recently placed on a round space, you get 2 clay."` を引用している。BGA ではボード配置が物理版と異なるため、BGA 開発者が意図的に `"above the most recent round 1-14 action space"` へ文面を改変したことが BGA フォーラム（`t=46225`・`t=49896`）で確認できる。BGA wiki（`?p=3137`）の「上にあるアクションスペース」および寸評の「BGA仕様となり、上に隣接するアクションスペースで発動する」はこの BGA 独自改変（`above`＝上隣）の反映であり、印刷カード原文とは異なる。
   - **出典**：
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA Forum (`t=46225`, 開発者説明): https://lv.boardgamearena.com/forum/viewtopic.php?t=46225
     - BGA Forum (`t=49896`, 物理版とBGA版の差異): https://forum.boardgamearena.com/viewtopic.php?t=49896
     - BGA wiki (`?p=3137`): https://agricola.cloudfree.jp/?p=3137

3. **C006 石取り作業（Stone Clearing）— 確定：前提条件なし**
   - **確定した読み**：コストは食料1、**前提条件なし**（Compendium v4.1 側が正）。なお収穫時の処理文言には公式エラッタ（`"Harvest the fields with stone normally."`）があるが、前提条件に関するエラッタはない。
   - **根拠**：PlayAgricola カードDB（`id=6869`）に `Cost=1F, Vps=0, Prereq=none.` と登録されており、2015-01-05 のコメント（`"I don't think the prerequisite is necessary."`）から初期プレイテスト案の前提が製品化前に削除された経緯が確認できる。Compendium v4.1 も `Stone Clearing (Cost 1F.) C006`（前提なし）で一致し、BGA フォーラムのエラッタ一覧（`p=157878`）でも C006 の修正は収穫文言のみ。BGA wiki（`?p=3083`）の「職業1」は一次出典と一致しない。
   - **出典**：
     - PlayAgricola (`id=6869`): http://playagricola.com/Agricola/Cards/index.php?id=6869
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA Forum (`p=157878`, エラッタ一覧): https://de.boardgamearena.com/forum/viewtopic.php?p=157878
     - BGA wiki (`?p=3083`): https://agricola.cloudfree.jp/?p=3083

4. **C034 ナピアグラス培養機（Elephantgrass Plant）— 確定：前提条件は「職業2」**
   - **確定した読み**：コストはレンガ2・石材1、**前提条件は「職業2」**（Compendium v4.1 側が正）。
   - **根拠**：PlayAgricola カードDB（`id=9377`）に `Cost=2C,1S, Vps=0, Prereq=2 Occupations.` と登録されており、Compendium v4.1（`Req 2 Occs. Cost 2C 1S.`）および BGA フォーラム（`t=39894`）の引用とも一致する。Lookout 公式付録およびホビージャパン公式コルバリウスデッキ正誤表にも前提条件削除のエラッタはない。なお印刷カード実物スキャンは未取得のため、将来実物カード画像または BGA 実機 UI で前提削除が確認された場合は再改定する。
   - **出典**：
     - PlayAgricola (`id=9377`): http://playagricola.com/Agricola/Cards/index.php?id=9377
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA Forum (`t=39894&start=30`): https://hu.boardgamearena.com/forum/viewtopic.php?t=39894&start=30
     - Hobby Japan コルバリウスデッキ正誤表: https://hobbyjapan.co.jp/game/?p=19628
     - BGA wiki (`?p=3055`): https://agricola.cloudfree.jp/?p=3055

### 人間の決定（BGA優先）により確定したもの（5件）

以下の5件は一次出典（印刷カード実物画像・公式エラッタ・BGA実機挙動ログ等）では確定できなかったが、**2026-12-04 の人間の決定（出典が食い違う場合は BGA 優先）**に基づき BGA wiki 側の読みで確定とした（新しい一次証拠の追加による確定ではない）。

1. **A036 ファサード彫刻（Facades Carving）— 確定（人間の決定・BGA優先）：コストは粘土2（葦1なし）**
   - **確定した読み**：コストは **粘土2（`clay: 2`、葦1なし）**（BGA wiki 側の読み）。
   - **根拠**：**2026-12-04 人間の決定（出典が食い違う場合は BGA 優先）**。
     - 照合時の両論：Compendium v4.1 は `Cost 2C 1R`（粘土2・葦1）、BGA wiki（`?p=3389`、寸評に「謎の1葦が修正されて2レンガになった」）および荒川アグリ倶楽部（`cosen.se/agriclub`）は `粘土2`。Lookout 公式付録・ホビージャパン正誤表には記載がなく、印刷カード実物スキャン・BGA実機UIの直接確認は未取得のまま人間の決定で確定した。
   - **進行中PR解消後の仕様JSON反映内容（重複：#395・#618）**：`data/bga-card-specs/A036.json` の `play.cost` を `[{"good": "clay", "amount": 2}]`（粘土2・葦1なし）とし、`review.status` が `needs_resolution` の場合は `bga_checked` へ戻す（`review.unresolved_fields` を `[]` にする）。
   - **参照した出典**：
     - BGA wiki (`?p=3389`): https://agricola.cloudfree.jp/?p=3389
     - 荒川アグリ倶楽部: https://cosen.se/agriclub/C030_%E6%9C%A8%E9%AA%A8%E3%81%AE%E9%83%A8%E5%B1%8B
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA Forum (`t=39894&start=30`): https://hu.boardgamearena.com/forum/viewtopic.php?t=39894&start=30
     - Lookout Appendix EN: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

2. **B005 経験の蓄積（Store of Experience）— 確定（人間の決定・BGA優先）：手札の職業枚数区分は 0〜4枚／5枚／6枚／7枚**
   - **確定した読み**：手札に残っている職業カードが **0〜4枚／5枚／6枚／7枚** のとき、それぞれ **石材1／葦1／レンガ1／木材1** を得る（BGA wiki 側の読み）。
   - **根拠**：**2026-12-04 人間の決定（出典が食い違う場合は BGA 優先）**。
     - 照合時の両論：Compendium v4.1 は `0-3/4/5/6-7`、BGA wiki（`?p=3252`）は `0-4/5/6/7`。Lookout 公式資料・BGA バグ報告 `#134755` では閾値が確認できず、印刷カード実物スキャン・BGA実機閾値の直接確認は未取得のまま人間の決定で確定した。
   - **進行中PR解消後の仕様JSON反映内容（重複：#617）**：`data/bga-card-specs/B005.json` の `effects[0]` の手札職業枚数テーブルを `{"0-4": "stone", "5": "reed", "6": "clay", "7": "wood"}` とし、`review.status` が `needs_resolution` の場合は `bga_checked` へ戻す（`review.unresolved_fields` を `[]` にする）。
   - **参照した出典**：
     - BGA wiki (`?p=3252`): https://agricola.cloudfree.jp/?p=3252
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA Bug `#134755`: https://en.boardgamearena.com/bug?id=134755

3. **B168 牧畜の達人（Pasture Master）— 確定（人間の決定・BGA優先）：改築するたびに食料2を得る効果あり**
   - **確定した読み**：改築するたびに **食料2を得る**。さらに、厩のある牧場1つにつき、そこで飼っている家畜を1頭ずつ追加で得る（BGA wiki 側の読み）。
   - **根拠**：**2026-12-04 人間の決定（出典が食い違う場合は BGA 優先）**。
     - 照合時の両論：Compendium v4.1 は食料2の記載なし（家畜増加のみ）、BGA wiki（`?p=3089`）は改築時の食料2あり（寸評に「2飯」の実戦目撃談あり）。Lookout『泥沼からの出発』改訂版ルールブック・BGA バグ報告 `#116988` では食料2の有無が確認できず、印刷カード実物スキャン・PlayAgricola 登録・BGA実機ログの直接確認は未取得のまま人間の決定で確定した。
   - **進行中PR解消後の仕様JSON反映内容（重複：#652）**：`data/bga-card-specs/B168.json` の `effects[0]` に改築時の食料2獲得（`gain_resource`: `food: 2`）を含めた形を確定仕様とし、`review.status` を `needs_resolution` から `bga_checked` へ戻す（`review.unresolved_fields` を `[]` にする）。
   - **参照した出典**：
     - BGA wiki (`?p=3089`): https://agricola.cloudfree.jp/?p=3089
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - Lookout Farmers of the Moor RE Rules EN: https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf
     - BGA Bug `#116988`: https://br.boardgamearena.com/bug?id=116988

4. **C083 若牛（Early Cattle）— 確定（人間の決定・BGA優先）：前提条件なし**
   - **確定した読み**：**前提条件なし**（コストなし、印刷得点 `-3`、プレイ時に牛2を得る。BGA wiki 側の読み）。
   - **根拠**：**2026-12-04 人間の決定（出典が食い違う場合は BGA 優先）**。
     - 照合時の両論：Compendium v4.1 は `Req 1 Pasture.`（前提：牧場1）、BGA wiki（`?p=3006`）および現行台帳は前提条件なし。印刷カード実物スキャン・PlayAgricola 登録・BGA実機での牧場0時プレイ可否確認は未取得のまま人間の決定で確定した。
   - **進行中PR解消後の仕様JSON反映内容（重複：#613）**：`data/bga-card-specs/C083.json` の `play.prerequisites` を `[]`（前提なし）とし、`review.status` が `needs_resolution` の場合は `bga_checked` へ戻す（`review.unresolved_fields` を `[]` にする）。
   - **参照した出典**：
     - BGA wiki (`?p=3006`): https://agricola.cloudfree.jp/?p=3006
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - コルバリウスデッキ誤訳一覧（note.com）: https://note.com/mar_3104/n/n3aee4d2d0c64

5. **D057 卸売市場（Wholesale Market）— 確定（人間の決定・BGA優先）：コストは木1・野菜2**
   - **確定した読み**：コストは **木1・野菜2（`wood: 1`, `vegetable: 2`）**（印刷得点3、残りのラウンドスペースに食料1ずつ置く。BGA wiki 側の読み）。
   - **根拠**：**2026-12-04 人間の決定（出典が食い違う場合は BGA 優先）**。
     - 照合時の両論：Compendium v4.1 は `Cost 2W 2V`（木2・野菜2）、BGA wiki（`?p=2864`）は `1 木, 2 野菜`。公式エラッタの言及はなく、印刷カード実物スキャン・PlayAgricola 登録・BGA実機UIのコスト確認は未取得のまま人間の決定で確定した。
   - **進行中PR解消後の仕様JSON反映内容（重複：#648）**：`data/bga-card-specs/D057.json` の `play.cost` を `[{"good": "wood", "amount": 1}, {"good": "vegetable", "amount": 2}]`（木1・野菜2）とし、`review.status` を `needs_resolution` から `bga_checked` へ戻す（`review.unresolved_fields` を `[]` にする）。
   - **参照した出典**：
     - BGA wiki (`?p=2864`): https://agricola.cloudfree.jp/?p=2864
     - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1

## 2026-12-04 A151・A152・A157 の発動タイミング・条件解釈（帰宅フェイズ）

読み取り専用の `bga_checked` 再照合で、以下の3枚について現行仕様JSONの記録誤りを確認した。3枚とも進行中 PR #618 と重複しているため、仕様JSONの修正は PR #618 のマージまたはクローズ後に実施し、先行して確定解釈のみをここに記録する。

### A151 吟遊楽人（Minstrel）
- **現在の仕様JSON記録（`data/bga-card-specs/A151.json`）**：`trigger: "round_start"`、`optional: false`（`decision_owner: "none"`）、条件 `round_space_in([1, 2, 3, 4])` + `round_space_unused`（1か所「だけ」空いている条件が不完全）。
- **正しい解釈**：発動タイミングは**各帰宅フェイズのはじめ**（`returning_home_phase`）。ラウンド1〜4のアクションスペースカードが**ちょうど1か所だけ**空いていれば、**任意**（`optional: true`, `decision_owner: "owner"`）でそのアクションスペースの効果を得られる（人物配置や「アクションスペースを使う」扱いにはしない）。
- **出典**：
  - Unofficial Agricola (Revised Edition) Compendium v4.1（`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`）：*"At the start of each returning home phase, if only one action space card on round space 1 to 4 is unoccupied, you can use the effect of that action space."*
  - BGA アグリコラカード情報 wiki：https://agricola.cloudfree.jp/?p=3274

### A152 夜学生（Night-School Student）
- **仕様JSON（`data/bga-card-specs/A152.json`）**：`returning_home_phase`、`lessons_returned_count(equals: 0)`。
- **正しい解釈**：発動タイミングは**各帰宅フェイズ**（`returning_home_phase`）。条件は「アクションスペース『授業』から人物を戻したプレイヤーが**0人（1人もいない）**」であること。条件を満たせば、任意で職業コストとして食料1を払って職業を1枚出せる。
- **出典**：
  - Unofficial Agricola (Revised Edition) Compendium v4.1（`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`）：*"Each returning home phase in which no player returns a person from a "Lessons" action space, you can play an occupation for an occupation cost of 1 food."*
  - BGA アグリコラカード情報 wiki：https://agricola.cloudfree.jp/?p=3273

### A157 ボヘミアン（Bohemian）
- **現在の仕様JSON記録（`data/bga-card-specs/A157.json`）**：`trigger: "round_start"`、条件 `lessons_occupants_at_least(n: 1)`（授業に1人以上配置されている＝逆条件）。
- **正しい解釈**：発動タイミングは**各帰宅フェイズのはじめ**（`returning_home_phase`）。条件は「アクションスペース『授業』が**1か所以上空いている（unoccupied）**」こと（現行の `lessons_occupants_at_least: 1` は正反対）。条件を満たせば食料1を得る。
- **出典**：
  - Unofficial Agricola (Revised Edition) Compendium v4.1（`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`）：*"At the start of each returning home phase, if at least one "Lessons" action space is unoccupied, you get 1 food."*
  - BGA アグリコラカード情報 wiki：https://agricola.cloudfree.jp/?p=3268

- **反映予定**：PR #618 のマージまたはクローズ後に、`data/bga-card-specs/A151.json` / `A152.json` / `A157.json`（および必要に応じて対応テストJSON）を上記解釈へ修正する。

## 2026-12-04 B139 森林科学者・C155 食料供給人の効果解釈調査（#633 関連）

帰宅フェイズ基盤（Issue #633）で `needs_resolution` となっていた B139・C155 について、英語原文（Unofficial Agricola Revised Edition Compendium v4.1）、Lookout 公式ルールブック・公式付録、BGA バグレポートを照合した結果を記録する。`AGENTS.md` §6 に従い、カード原文・公式PDFの抜粋は収録せず、要点と出典ポインタのみを残す。

### B139 森林科学者（Forest Scientist、職業）

- **英語原文の表現と公式用語の範囲**：
  - 英語原文は「ゲームボード上（on the game board）に木材が残っていないこと」を条件としており、木材の累積スペース（wood accumulation space）のみに限定する表現は用いていない（他カードで累積スペース限定を示す際の書き分けと異なる）。
  - 公式付録 p.3–4（"Game Board" / "Preparation phase"）および公式ルールブック p.2, p.6, p.10 によれば、「ゲームボード」はメインボードと接続した人数用拡張ボードを指し、その上にアクションスペースとラウンドスペース（1〜14）の双方が含まれる。プレイヤーの前に置かれる職業・小進歩カード上や農場ボード・個人ストックはゲームボード外である。
- **未確定事項（推測で1つに決めず保留）**：
  - 公式FAQ・Compendium v4.1 に B139 固有の裁定注釈がなく、以下の境界が一次資料で未確定のまま残る。
    1. **選択肢1（公式用語の字義どおり：ゲームボード全体＝全アクションスペース＋ラウンドスペース1〜14、プレイヤー前のカード上は除外）**：根拠【強】。英語原文の語句と公式付録 p.3–4 の定義に最も忠実。将来のラウンドスペースへ予約配置された木材も判定対象となる。
    2. **選択肢2（木材累積スペースのみ）**：根拠【中〜弱】。労働フェイズ後に取り切られたかを問う語感には沿うが、累積スペース限定の明記がなく公式裏付けを欠く。
    3. **選択肢3（カード上の木材累積スペースも含む）**：根拠【弱】。公式付録のゲームボード定義に反するが、BGA バグレポート #89842 で D116（Tree Inspector）共存時に不発となった報告がある（開発者回答なしで自動クローズのため傍証止まり）。
  - 以上より `data/bga-card-specs/B139.json` は `needs_resolution` を維持し、人間の決定または公式回答／BGA実機検証を待つ。
- **出典**：
  - Lookout 公式付録 p.3–4（Game Board / Preparation phase / The Card Text）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Lookout 公式ルールブック p.2, p.6, p.10: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B139 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（B139）: https://agricola.cloudfree.jp/?p=3118
  - BGA バグレポート #89842（傍証・未解決自動クローズ）: https://br.boardgamearena.com/bug?id=89842

### C155 食料供給人（Food Distributor、職業）

- **確定した解釈**：
  1. **数える対象**：盤面全体ではなく、**ラウンド1〜14のラウンドスペースに公開されたアクションスペースカードのうち、占有されているカードの枚数**を数える（基本スペース・人数用拡張スペースは含まない）。1枚のアクションスペースカードに複数人が置かれていてもカード単位で1として数える。
  2. **人物の所有者**：**全プレイヤーの人物**を対象とする（誰の人物が置かれていても占有とみなす）。
  3. **発動タイミングと回数**：プレイ時に即座に小麦1を得て、**プレイしたそのラウンドの帰宅フェイズ開始時に1回限り**、上記の枚数と同じ食料を得る。
- **根拠の整理**：
  - 公式ルールブック p.2, p.6 および公式付録 p.3（"Game Board"）で「アクションスペースカード」はラウンド1〜14のラウンドスペースに置かれる14枚のカードと定義されており、Compendium v4.1 の C155 注釈でもラウンド1〜14のアクションスペースを指すと明記されている。
  - 英語原文に所有者限定の修飾はなく、公式ルールブック p.6・公式付録 p.4・Compendium 用語集で「占有（occupied）」はプレイヤーを問わず1人以上の人物が置かれた状態と定義されている。
- **BGA 実装に関する既知の注意**：
  - BGA バグレポート #85053（2023年、自動クローズ）では、BGA のカード表示はラウンド1〜14のアクションスペースと記しつつ、実際の挙動でアクションスペースとして機能する職業カード（例：Forest Owner）まで加算した疑いが報告されている。本リポジトリでは公式ルール・Compendium・BGA表記に一致する「ラウンド1〜14のアクションスペースカードのみ」を正とする。
- **仕様JSONの扱い**：
  - 解釈自体は確定したため `data/bga-card-specs/C155.json` に構造化効果を記述し、`data/bga-card-tests/C155.json` に期待ケースを追加した。ただし、語彙正本（`docs/bga-card-effect-vocabulary.md`）へのカウント源登録と #633 帰宅フェイズ基盤への接続が未完了のため、`review.status` は引き続き `needs_resolution` とする。
- **出典**：
  - Lookout 公式付録 p.3–4（Game Board / Work phase）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Lookout 公式ルールブック p.2, p.6: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（C155 項・Occupied 定義）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C155）: https://agricola.cloudfree.jp/?p=2934
  - BGA バグレポート #85053（BGG スレッド 2618511 参照含む）: https://br.boardgamearena.com/bug?id=85053

## 2026-12-04 A帯 `needs_resolution` カードの効果解釈整理（A089/A092/A094/A097/A103）

A帯で `review.status: needs_resolution` となっていたカード（対象外 A060 を除く10枚）を精査し、解釈の問題（A）に該当する5枚について英語原文（Unofficial Agricola Revised Edition Compendium v4.1）、Lookout 公式ルールブック・公式付録、BGA バグレポートを照合した。`AGENTS.md` §6 に従い、カード原文・公式PDFの抜粋は収録せず、要点と出典URLのみを残す。残る5枚（A004/A009/A020/A064/A071）は語彙・基盤不足（B）のため `needs_resolution` を維持する。

### A009 子供の動物市場（Young Animal Market、小進歩）

- **シナリオ契約の解釈**：印刷本文の記録（`data/bga-card-base-ledger.csv` の A009 行）は、プレイ時に羊1を牛1へ交換し、その後カードを左隣の手札へ渡す内容である。羊1は交換の入力として一度だけ消費する。`play.cost_expr` はその同じ羊1の代替支払いを記録するメタデータであり、交換ステップに加えて別途もう1頭を請求する意味ではない。交換対象は所有者自身で、効果はプレイ時に一度だけ解決する。
- **仕様・契約の修正**：A009 の仕様に羊1以上の実行要件と効果条件を明記し、`play.cost_expr` の羊1は交換の同じ支払いを指すと注記した。基本の印刷プレイコストは台帳で `unknown` のままのため、`review.status: needs_resolution` として保持する。これは公式照合済みへの昇格を意味しない。
- **根拠と出典の区別**：Lookout / Asmodee の『Agricola: Consul Dirigens』カード資料（台帳の `consul_dirigens_rule` 出典欄: https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf）を印刷本文の出典として扱う。A009 の BGA Wiki ページ（https://agricola.cloudfree.jp/?p=3416）は二次資料であり、羊1を二重に消費する根拠には用いない。資料のページ番号は確認できていないため記載しない。

### A089 厩設計士（Stable Planner、職業）

- **確定した解釈**：プレイ時に、現在ラウンド +3/+6/+9 のうち実在する14以下のラウンドを、手元の厩の数まで所有者が個別に選ぶ。どこにも置かなくてよい。選んだ厩は予約したラウンドまで建てられず、そのラウンドの開始時だけ無料で建設するか辞退できる。ラウンド開始時の建設では、手番中の厩建設トリガー（A074 等）は発火しない。配置を「置いてもよい」とする根拠は[日本語の印刷カード画像](https://agricola.cloudfree.jp/wp-content/uploads/A089.jpg)。
- **根拠**：公式ルールブック p.6（全14ラウンド・ラウンドスペース1〜14）、公式付録 p.2（Well の項：残りラウンド数が不足する場合は実際に残っているラウンドスペースのみに置く）、Compendium v4.1 A089 注釈。
- **仕様JSONの扱い**：`A089.json` に `max_round: 14` / `overflow: "ignore"` を明記し、`review.status` を `bga_checked` へ昇格。`data/bga-card-tests/A089.json` の境界ケースを更新。
- **出典**：
  - Lookout 公式ルールブック p.6: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Lookout 公式付録 p.2（Well）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（A089 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（A089）: https://agricola.cloudfree.jp/?p=3336

### A092 養父母（Adoptive Parents、職業）

- **確定した解釈**：家族を増やした同じラウンドに食料1を支払うことで、その新たに得た子でそのラウンド中にアクションを実行できる。その場合、その子は「新生児（newborn）」とみなされず、同ラウンドの収穫では大人として食料2を要する。
- **仕様JSONの扱い**：解釈は確定したが、増員人物ごとの同ラウンド行動窓・食料支払いタイミング・新生児フラグ解除を扱うエンジン契約（`allow_family_member_to_act`）が未整備のため、`review.status` は `needs_resolution` を維持し、不足基盤のみを `unresolved_fields` に残した。
- **出典**：
  - Lookout 公式ルールブック p.3（A092 図版・本文）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（A092 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA バグレポート #48234: https://en.boardgamearena.com/bug?id=48234
  - BGA アグリコラカード情報 wiki（A092）: https://agricola.cloudfree.jp/?p=3333

### A094 怠惰な種まき（Lazy Sowman、職業）

- **確定した解釈**：自分の手番中に「制約のない種まき（unconditional Sow）」を辞退するたび、未配置の人物1人を任意のアクションスペース（占有済み含む）に即座に配置できる。公式付録 p.5 の定義により、人物配置由来かカード効果由来かを問わず制約なし種まきが対象となる。ただし公式エラッタにより、占有済みの「集会所（Meeting Place）」は選べない。
- **仕様JSONの扱い**：`A094.json` に `except_space: "meeting_place"` を追記し、全要素が既存語彙（`sow_action_declined` / `sow_unconditional` / `place_unplaced_person`）で表現できるため `review.status` を `bga_checked` へ昇格。カード由来種まき辞退のテストケースを追加。
- **出典**：
  - Lookout 公式付録 p.5（Unconditional "Sow" action）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（A094 項・ERRATA）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（A094）: https://agricola.cloudfree.jp/?p=3331

### A097 新入生（Freshman、職業）

- **確定した解釈**：アクションスペース由来・カード効果由来を問わず「パンを焼く」アクションを得るたび、代わりに職業コストなしで職業1枚をプレイできる（小麦や窯を所持していなくても「穀物活用」等で置換可能）。公式エラッタにより、発動は**1手番につき1回（once per turn）**に制限される（B025 Bread Paddle 等との無限連鎖防止）。
- **仕様JSONの扱い**：解釈を反映して `effects[0]` とテスト `A097-boundary` を更新したが、`play_occupation_without_cost` によるアクション置換操作が `docs/bga-card-effect-vocabulary.md` に未登録のため `review.status` は `needs_resolution` を維持した。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（A097 項・p.26 公式 ERRATA 脚注36）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（A097）: https://agricola.cloudfree.jp/?p=3328

### A103 港の商人（Portmonger、職業）

- **確定した解釈**：食料の累積スペース（漁・小劇場）から食料を 1 / 2 / 3以上 取るたび、**位置対応の択一（非累積）**で野菜1 / 小麦1 / 葦1を得る（ちょうど1食料→野菜1、ちょうど2食料→小麦1、3食料以上→葦1）。
- **根拠**：公式付録 p.4（"The Card Text" のスラッシュ規則）および Compendium v4.1 A103 項。
- **仕様JSONの扱い**：登録済み語彙 `gain_good_by_food_tier`（`mode: "positional"`）で `A103.json` の `effects` を構造化し、`review.status` を `bga_checked` へ昇格。`data/bga-card-tests/A103.json` から保留ケースを除去し期待値を確定。
- **出典**：
  - Lookout 公式付録 p.4（The Card Text スラッシュ規則）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（A103 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（A103）: https://agricola.cloudfree.jp/?p=3322

## 2026-12-04 B帯 `needs_resolution` カードの効果解釈整理（B040/B042/B043/B048/B056/B065/B137/B138）

B帯で `review.status: needs_resolution` となっていたカード（対象外 B139 を除く36枚）を精査し、解釈の問題（A）を含んでいた8枚について一次資料を照合した。残る28枚は純粋な語彙・基盤不足（B）のため `needs_resolution` を維持する。

### B040 醸造所の池（Brewery Pond、小進歩）
- **確定した解釈**：印刷勝利点は **-1点**、前提は職業2以上、累積スペース「漁」または「葦原」を使用するたび小麦1・木材1を追加獲得する。
- **仕様JSONの扱い**：既存語彙（`occupation_count`, `after_worker_space`, `worker_space_used`, `gain_resource`）で表現できるため `B040.json` を更新し `bga_checked` へ昇格。
- **出典**：Compendium v4.1 (https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1) / BGA #82681 (https://br.boardgamearena.com/bug?id=82681)

### B042 森の宿屋（Forest Inn、小進歩）
- **確定した解釈**：5/7/9木材 → 8木材＋2/4/7食料はプレイヤー人数別ではなく、**使用者が都度選べる3択の交換**。他プレイヤーは使用前に所有者へ食料1を支払う。
- **仕様JSONの扱い**：3択交換へ修正。全員用アクションスペースと事前課税語彙が未登録のため `needs_resolution` 維持。
- **出典**：Compendium v4.1 (https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1)

### B043 料理店（Chophouse、小進歩）
- **確定した解釈**：次の 3/2 ラウンドスペースは「小麦の種」使用時に次3ラウンド、「野菜の種」使用時に次2ラウンドの1対1対応。
- **仕様JSONの扱い**：効果を2要素に構造化。OR選択コスト（2木/2レンガ）語彙不足のため `needs_resolution` 維持。
- **出典**：Compendium v4.1 / Lookout 公式付録 p.4 (https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf)

### B048 森の石（Forest Stone、小進歩）
- **確定した解釈**：「石材の累積スペース」は西の石切場だけでなく東の石切場（3-4人戦）も含む。
- **仕様JSONの扱い**：`western_quarry` / `eastern_quarry` の両方を明記。OR選択コスト（2木/1石）語彙不足のため `needs_resolution` 維持。
- **出典**：Compendium v4.1

### B056 小川（Brook、小進歩）
- **確定した解釈**：基本ボード右列の「漁」直上4マス＝**ラウンド1のアクションスペースカード、森林、粘土採掘場、葦原**（累積スペース限定ではない）。
- **仕様JSONの扱い**：対象4スペースを明記。ラウンド1スペースの動的位置参照語彙が未登録のため `needs_resolution` 維持。
- **出典**：Compendium v4.1

### B065 小麦貯蔵庫（Grain Depot、小進歩）
- **確定した解釈**：支払った資材に対応して木2→次2R、レンガ2→次3R、石2→次4Rに小麦1ずつ配置。（D117 等のコスト代替支払い時でも小麦2を得る旨の BGG 公式回答が BGA #189848 で言及あり。）
- **仕様JSONの扱い**：OR選択コスト・支払資材依存語彙不足のため `needs_resolution` 維持。
- **出典**：Compendium v4.1 / BGA #189848 (https://gl.boardgamearena.com/bug?id=189848)

### B137 卸売業者（Wholesaler、職業）
- **確定した解釈**：ラウンド番号固定ではなく、**ラウンド8〜11に公開された4枚のアクションスペースカードの種別**（野菜の種→野菜、猪市場→猪、西の石切場→石、牛市場→牛）に対応し、ゲーム中の任意のラウンドで該当スペース使用時にカード上から得る。
- **仕様JSONの扱い**：スペース種別対応へ構造化。カード上の特定品物取り出し語彙が未登録のため `needs_resolution` 維持。
- **出典**：Compendium v4.1 / BGA #72146 (https://br.boardgamearena.com/bug?id=72146)

### B138 森の守護者（Forest Guardian、職業）
- **確定した解釈**：他プレイヤーが累積スペースから木材5以上を取る前に所有者へ食料1を支払う必須条件であり、食料0の他プレイヤーはそのスペースを使用できない。文理上は累積スペース上の木材5以上が対象（他カード追加木材込みの公式FAQは未確認）。
- **仕様JSONの扱い**：他プレイヤー事前課税語彙不足のため `needs_resolution` 維持。
- **出典**：Compendium v4.1

## 2026-12-04 C帯 `needs_resolution` カードの効果解釈整理（C009/C109/C117/C121〜C137/C143/C146/C150/C153〜C168）

C帯で `review.status: needs_resolution` となっていたカード（PR #641 対象の C155 を除く77枚）を精査し、解釈確認・未構造化解消の対象38枚について Compendium v4.1、Lookout 公式付録、BGA バグ報告を照合した。残る39枚は純粋な語彙・基盤不足（B）のため `needs_resolution` を維持する。

### `bga_checked` へ昇格した9枚
- **C009 自動水受け皿（Automatic Water Trough）**：`immediately buy` によりプレイ時1回限りの即時購入（動物収容可能時）。`trigger` を `on_play` に確定。
- **C109 シュナップス蒸留者（Schnapps Distiller）**：日英差分を英語原文・BGA #72527 に基づき**各収穫の給餌フェイズ**で確定（C059 と同型）。
- **C121 陶土こね（Clay Kneader）**：プレイ時木1・レンガ2、小麦の種/野菜の種使用時は**レンガ1**（旧メモの木1を訂正）。同ラウンド両方使用で両方発動。
- **C122 レンガ貼り（Bricklayer）**：全進歩（大小）と改築がレンガ-1、全部屋建設がレンガ-2（下限0、他割引と重複可）。
- **C123 フリーメイソン（Freemason）**：ちょうど2部屋のレンガ家/石家に住む限り、各労働フェイズ開始時にレンガ2/石2。
- **C126 発掘者（Excavator）**：日雇い労働者使用ごとに木1+レンガ1、任意で食料1→石1購入。
- **C161 芋掘り（Potato Digger）**：プレイ時、未作付け畑タイル2/4/5枚以上で野菜1/2/3（単一段）。
- **C164 黒羊飼い（German Heath Keeper）**：誰か（自分含む）が猪市場を使うたび羊1。
- **C166 牛使い（Cattle Whisperer）**：現在ラウンド+5/+8のラウンドスペースに牛1ずつ（14R超過は無視）。

### 解釈確定・語彙/基盤不足のため `needs_resolution` 維持（29枚）
- **C117 補助作業員**：公式付録 p.4 の直交隣接定義（ボード間の隙間越しも含み辺を共有、斜め不可、複数配置可）。
- **C124 石材輸入業者**：第1〜6収穫の繁殖フェイズに食料2/2/3/3/4/1で石2購入（各収穫1回）。
- **C125 夜間労働者**：労働フェイズ開始前、未所持建築資材（木/レンガ/葦/石）の累積スペースへ家族1人配置（通常人数を消費）。
- **C127 愛人**：未開始の完全ラウンド数分の食料支払いが必須（部屋なし家族増員）。
- **C128 木の家増築士**：木の部屋基本コストの置換（葦1＋R1-5木5/R6-7木4/R8+木3。他の基本コスト置換とは重複不可、割引とは重複可）。
- **C129 二人目の配偶者**：R12-13の急ぐ子供欲しいに他プレイヤーの1人目だけが置かれている場合に使用可（2人目以降は不可）。
- **C130 郊外指導者**：自分の林/くぼ地使用時、もう一方へ一般ストックから葦2を置けば即座に追加配置可（連鎖可）。
- **C131 個人教師**：誰かの家族でいずれかの授業スペースが占有されている時、小麦の種使用で食料1払って職業プレイ可。
- **C132 こけら葺き職人**：石家改築時に個人ストックから各部屋へ最大木1配置、置いた木1つにつき1点。
- **C133 兵士**：個人ストックの石1+木1ペアごとに1点（この得点に使った資材は他カードの追加得点に使えない）。
- **C134 牛の王子**：牛1頭以上いる農場スペース（部屋含む15マス）1マスにつき1点。
- **C135 村長**：残り完全ラウンド1/3/6/9で木1/2/3/4（単一段）。マイナス点なし（物乞い・負のVPカード・空きマス等含む）の各プレイヤー3点。
- **C136 牧場長**：残り完全ラウンド3/6/9で木2/3/4（単一段）。最大収容牧場を持つ全プレイヤー（同率全員）3点。
- **C137 炭焼き**：公式付録のパン焼き進歩定義（パン焼きアイコンを持ち1小麦→2食料以上の全大小進歩。調理専用は除外）。
- **C143 石買い付け人**：プレイ時1食料→石2、次ラウンド以降は1ラウンド1回いつでも2食料→石1。
- **C146 工房の助手**：公式付録 p.3 に従い一般ストックから各進歩へ異なる建築資材ペアを配置。
- **C150 オウムブリーダー**：空の累積スペースは対象外。手番条件＋小麦1コスト以外に1ラウンド回数制限の明記なし。
- **C153〜C154, C156〜C160, C162〜C163, C165, C167〜C168**：Compendium v4.1 で各効果を確定し、不足する語彙・基盤を各仕様JSONの `unresolved_fields` に具体化。

- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - Lookout 公式付録 p.2–5: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - BGA バグ報告・フォーラム: #72527 (https://en.boardgamearena.com/bug?id=72527), #98231 (https://br.boardgamearena.com/bug?id=98231), フォーラム (https://hu.boardgamearena.com/forum/viewtopic.php?p=105353)

## D帯 `needs_resolution` 解釈確定記録（2026-12-03）

一次出典（Unofficial Agricola (Revised Edition) Compendium v4.1・公式ルールブック／付録・BGAバグ報告）に基づき、D帯の対象122枚のうち解釈上の疑問が残っていた63枚の読みを確定した（対象外の `D018`, `D059`, `D102`, `D107` には触れていない）。

### 共通出典
- Lookout Games Official Rules: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
- Lookout Games Official Appendix: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
- Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
- Agricola Norge Compendium: https://agricola.no/wp-content/uploads/2024/07/compendium.pdf

### `bga_checked` へ昇格したカード（5枚）
- **D073 補給ボート (Supply Boat)**: 漁使用後に任意で食料1→小麦1または食料3→野菜1を購入可。プレイ後は左隣の手札へ渡る（`left_neighbor_hand`）。
  - **2026-12-13 訂正（Issue #715）**: 左隣へ渡す（traveling）のは各デッキ `001`–`009` のみで、D073 は該当しない。`post_play.destination` は `played_area` が正しい。詳細は本稿末尾の「Issue #715」節。
- **D090 鋤鍛冶 (Plow Maker)**: 農地または耕作使用後に任意で食料1を支払い畑1を耕せる。
- **D104 耕作者 (Cultivator)**: 新しい畑タイル1枚を得るたび（耕作・カード効果の畑タイル獲得を含む。畑カードは除外）木1・食料1を得る。
- **D105 彫刻家 (Sculptor)**: レンガ累積スペース（レンガ採掘場／窪地）で食料1、石材累積スペース（西の石切り場／東の石切り場）で小麦1を得る（仕様JSONの石材側への食料誤混入を修正）。
- **D141 種屋 (Seed Seller)**: プレイ時に小麦1。「小麦の種（Grain Seeds）」使用ごとに小麦1（種まき／穀物活用ではない）。テストケース `D141.json` も `grain_seeds` に修正。

### 解釈確定（語彙・基盤不足のため `needs_resolution` 維持、58枚）
- **D014 / D020 / D023 / D024 / D027 / D037**: D014は石改築直前の1回限り効果＋部屋建設、D020はカード上の畑タイル2枚を消費、D023はR3–5改築／R6–8野菜・猪・牛1の永続専用スペース、D024はちょうど4人の間のみ有効、D027は改築手番終了時に任意1回交換、D037の2点は印刷点。
- **D039–D042 / D044–D046 / D048–D051 / D053 / D055–D056 / D058 / D060 / D064 / D067–D069**:
  - D039は食料1→ボーナス1点。D040/D041は残り全ラウンドへ自動交互配置。D042の6枚目職業は畑1（非遡及）。D044/D045は所持木/羊と同数の連続次ラウンド（最大R14）へ自動配置。D046は各ラウンド1回任意タイミングで葦1→次4ラウンド食料1。D048は手札未プレイ枚数比較。D049は回数上限なしで職業コスト支払い直前に食料3。
  - D050はR12–14アクションスペースカードのみ禁止（傍証: https://gl.boardgamearena.com/bug?id=65179 ）。
  - D051は全員使用可の永続スペースで帰宅直前に空きスペースを使用（傍証: https://br.boardgamearena.com/bug?id=140636 ）。
  - D053の2人目スキップは公式付録 p.5 Skipping により人物を失わず後続手番で配置。
  - D055はR8–11配置のアクションスペースカード全般（累積含む）。D056はボウルアイコン付き調理進歩（大小進歩）全般。D058は野菜をまくアクション全般で新規畑も計上。
  - D060はいつでも無制限1レンガ→2食料、終了時3/5/6/7レンガ→1/2/3/4点（傍証: https://en.boardgamearena.com/bug?id=126647 ）。
  - D064は非収穫ラウンド終了時にパン焼きアクション＋1小麦→2食料。D067は4,7,9,11,13,14のうち次の3ラウンドへ自動配置。D068は4人以上戦で支払った葦を葦原スペース上へ置く。D069は+4/+7（14超無視）に野菜を置き、開始時に食料1を支払って購入（同時獲得ではない）。
- **D082 / D089 / D095–D097**: D082のコストは猪1返却または調理。D089は柵建設アクション1回につき無料厩1。D095は建設資材各種1つずつ（最大4）食料代用可。D096は大進歩・小進歩ともに1部屋につき1枚木1割引（傍証: https://en.boardgamearena.com/bug?id=51078 ）。D097はプレイ時に物乞いカード1枚獲得、各収穫開始時に手札から職業コストなしで1枚。
- **D135–D139 / D144–D145 / D147 / D149 / D151–D152**:
  - D135/D136は単一段階木材＋終了時最多タイ全員2点（Official Rules p.11、傍証: https://zh.boardgamearena.com/bug?id=111957 ）。
  - D137は自身の授業プレイには非適用で異なる品物最大2種購入（傍証: https://en.boardgamearena.com/bug?id=78314 ）。
  - D138はちょうど1頭の任意家畜累積スペースでスペース上の家畜を残しストックから同種1＋食料3＋小麦1。D139は他者会合場所の解決前に双方食料1（自身は食料1）。
  - D144は漁・葦原・日雇い・ラウンド4アクションスペースカード（R4全アクションではない、傍証: https://gl.boardgamearena.com/bug?id=187826 ）。
  - D145は1/2/3/4+大進歩で単一段階2/3/4/5葦。D147は日雇いで次3ラウンドに食料1・食料1・猪1。D149は食料1または無料厩の排他選択。D151は小劇場直後に別人物を任意スペース（使用済み・同一含む）へ配置（傍証: https://en.boardgamearena.com/bug?id=119051 ）。D152は以降すべての職業プレイでコスト支払い直前に食料2。
- **D153–D168**: 全16枚の英語原文効果を Compendium v4.1 に基づき確定（`D159` の公式英名は `Reed Seller`、BGA永久無効化）。いずれもカード上トークン・他プレイヤートリガー・ボード隣接・非収穫ラウンド繁殖等の基盤不足により `needs_resolution` 維持。

## E帯 `needs_resolution` 解釈確定記録（2026-12-03）

一次出典（Unofficial Agricola (Revised Edition) Compendium v4.1・公式ルールブック／付録・BGAバグ報告）に基づき、E帯の対象94枚のうち解釈上の疑問・未構造化が残っていた43枚の読みを確定した。

### 共通出典
- Lookout Games Official Rules: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
- Lookout Games Official Appendix: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
- Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
- Agricola Norge Compendium: https://agricola.no/wp-content/uploads/2024/07/compendium.pdf

### `bga_checked` へ昇格したカード（7枚）
- **E037 牛の頭骨 (Ox Skull)**: 英語原文（Compendium v4.1）により、プレイ時の即座の食料1獲得が確定（日本語Wikiの要約漏れを解消）。終了時牛0頭でボーナス3点。テストケース `E037.json` も更新。
- **E061 揚げ床 (Raised Bed)**: 日本語の「レンガ」は `clay` と同義でありコスト不一致なし。前提は小麦畑2（`grain_field_count`）、各収穫開始時に食料4獲得。
- **E121 丘の耕作者 (Hill Cultivator)**: 選択式ではなくスペース固定で、小麦の種→レンガ2、野菜の種→レンガ3。
- **E122 小作農 (Cottar)**: 大小進歩のプレイ・建設ごとに木1またはレンガ1の排他選択。
- **E126 収税官 (Tax Collector)**: 職業のためプレイ前提条件なし（石の家改築前から出せる）。石の家に住んでいる間の各ラウンド開始時、木2／レンガ2／葦1／石1から1つを排他選択。
- **E137 亜麻農家 (Flax Farmer)**: 葦原使用で小麦1、小麦の種使用で葦1（傍証: https://en.boardgamearena.com/bug?id=133097 ）。
- **E141 野菜販売人 (Vegetable Vendor)**: 大進歩スペース使用で野菜1、野菜の種使用で任意の大進歩／小進歩アクション追加。

### 解釈確定（語彙・基盤不足のため `needs_resolution` 維持、35枚）
- **E027 / E086 / E109 / E153 / E155 / E164 / E166 / E168**:
  - E027は労働フェイズ終了時に個人ストックからカード上へ食料を不可逆移動（6食料破棄で無料大進歩、傍証: https://en.boardgamearena.com/bug?id=150643 ）。
  - E086は木材を破棄せずカード上へ不可逆配置し、配置木材×2頭の任意種混在家畜を収容（傍証: https://en.boardgamearena.com/bug?id=102014 ）。
  - E109は各収穫1回限り1葦→2食料＋小進歩アクションで1葦1石のカゴ製作所。
  - E153は各収穫1回限りちょうど1石→1食料＋1点（傍証: https://br.boardgamearena.com/bug?id=101727 ）。
  - E155はラウンド11以降解禁（R10まで家族成長不可、他全員が成長済みなら解除、傍証: https://br.boardgamearena.com/bug?id=168788 ）。
  - E164は耕作（plow）による畑獲得限定。E166は小劇場と漁（使用前に食料1以上必要）。E168は空き部屋の材質に応じて木=羊1／レンガ=猪1／石=牛1。
- **E123–E125 / E127–E136**: E123は下から石・レンガ・石・葦・木・レンガのスタック最上位使用。E124は木・石の任意破棄不可（支払いは可）、終了時個人ストックの木・石1個につき-1点。E125は全プレイヤーの配置終了後にストックから1人配置。E127は柵内厩を独立カテゴリ扱いとして最大4点カテゴリ3つ以上で無料部屋。E128は大進歩建設ごとに任意食料1→畑1耕作。E129は日雇い配置中にR1–9の既占有非累積スペース使用可。E130は家族を増やす使用時に任意資材1軽減で大小進歩。E131は自分の最後の人物で小劇場（3人戦推奨エラッタは資材市場）使用時に食料1で職業。E132は収穫時1小麦+1野菜→6食料＋終了時非累積1/2/3組→2/4/6点（傍証: https://en.boardgamearena.com/bug?id=98497 ）。E133は繁殖フェイズで農場に配置された新生家畜2頭→1点・3頭以上→2点（分数や種類数ではない）。E134は各収穫で作物または新生家畜1個を保管しゲーム中1回限り異種2/3/4/5種で3/5/7/9点。E135はカード本文どおりコストなし・印刷点0。プレイ時に未開始完全ラウンド1/3/6/9以上の最高段階だけ木1/2/3/4（累積しない）、終了時は全席の総野菜数を比べ最多タイ全員（E135非保持者を含む）に3点（0同率も対象、供給・畑・カード畑の野菜は各1回計上、`data/bga-card-base-ledger.csv` の E135 `card_text` と `data/bga-card-specs/E135.json` を参照）。E136は単一段階木材＋終了時最多タイ全員2点（Official Rules p.11）。
- **E138–E140 / E142–E152**: 全14枚の未構造化職業効果を Compendium v4.1（および E144 傍証: https://en.boardgamearena.com/bug?id=110323 ）に基づき確定。いずれも動的倍増・任意未来ラウンド予約・翌ラウンド限定効果・カード能力タグ参照・スペース上トークン配置・他プレイヤー柵取得等の基盤不足により `needs_resolution` 維持。

## 2026-12-04 D帯 `bga_checked` 仕様の再照合（対象9枚、進行中PR重複33枚除外）

D帯の `review.status: bga_checked` 42枚のうち、進行中PRが触っていない9枚を台帳本文・BGA wiki・Unofficial Compendium v4.1 と照合した。

### 転記誤りの修正（4枚）
- **D108 石工（Stone Carver）**：`trigger` を `harvest_field_phase` → `harvest_feeding`、`frequency` を `once_per_game` → `once_per_harvest`、`duration` を `instant` → `permanent` に修正（テスト `D108.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=2813`)。
- **D112 若い農夫（Young Farmer）**：`duration` を `instant` → `permanent` に修正し、強制の小麦1獲得（`optional: false`）と任意の種まきアクション（`optional: true`、不要な `without_room: true` を削除）の2効果に分離。出典：Compendium v4.1 / BGA wiki (`?p=2809`)。
- **D118 唐変木（Bonehead）**：`duration` を `instant` → `permanent` に修正し、`after_improvement`（`via_major_or_minor_action: true` 削除）と `after_occupation`（`include_this_card: true`）の双方で手札からのカードプレイを拾う形に修正（テスト `D118-on-play-stack` も自身プレイ分の1木即時獲得を反映）。出典：Compendium v4.1 / BGA wiki (`?p=2803`)。
- **D120 粘土配達人（Clay Deliveryman）**：資材名の非標準表記 `brick` を標準語彙 `clay` に修正（テスト `D120.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=2801`)。

### 出典食い違いの確認・確定（1枚）
- **D057 卸売市場（Wholesale Market）**：コストについて BGA wiki（`?p=2864`：`1 木, 2 野菜`）と Compendium v4.1（`Cost 2W 2V`＝木2・野菜2）が食い違い一時 `needs_resolution` に戻したが、PR #654 および 2026-12-04 の人間の決定（出典が食い違う場合は BGA 優先）に基づきコスト「木1・野菜2」で確定し `bga_checked` に戻した。あわせてテスト `D057.json` の残りラウンド数計算誤り（R9→5、R14→0）を修正（`scripts/build_bga_card_specs.py` 同期済み）。

## 2026-12-04 E帯 `bga_checked` 仕様の再照合（対象48枚、進行中PR重複26枚除外）

E帯の `review.status: bga_checked` 74枚のうち、進行中PRが触っていない48枚を台帳本文・BGA wiki・Unofficial Compendium v4.1 と照合した（一致42枚、修正6枚、`needs_resolution` 戻し0枚）。

### 転記誤りの修正（6枚）
- **E004 落雷（Thunderbolt）**：`effects[0]` を任意（`optional: true`）→強制（`optional: false`, `decision_owner: "none"`）に修正（テスト `E004.json` も `E004-declined` を `E004-no-grain-field` に更新）。出典：Compendium v4.1 / BGA wiki (`?p=2749`)。
- **E033 ビーバーの巣（Beaver Colony）**：葦獲得条件を `reed_bank` 限定からアクションスペース経由の葦獲得全般（`takes_reed_or_stone_from_space`, `goods: ["reed"]`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=2720`)。
- **E051 鯨油（Whale Oil）**：職業プレイ前の食料獲得元を `source: "card"` → `"general_supply"`、`duration: "instant"` → `"permanent"` に修正（カード上の食料は消費しない。テスト `E051-occupation` も `food_on_card: 2` 維持に修正）。出典：Compendium v4.1 / BGA wiki (`?p=2702`)。
- **E085 皮なめし職人（Master Tanner）**：家畜種別 `"boar"` → 標準語彙 `"wild_boar"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=2668`)。
- **E089 厩大工（Stallwright）**：`effects[0..3]` を強制（`optional: false`）→任意（`optional: true`）、`duration: "instant"` → `"permanent"`、パラメータ `cost: 0` → `wood_cost: 0` に修正。出典：Compendium v4.1 / BGA wiki (`?p=2664`)。
- **E094 預言者（Prophet）**：最初の改築アクションを任意（`optional: true`）→強制（`optional: false`, `decision_owner: "none"`）に修正（改築なしで柵のみ建設するテストケース `E094-fences-only` を削除）。出典：Compendium v4.1 / BGA wiki (`?p=2659`)。

## 2026-12-04 A帯 `bga_checked` 仕様の再照合（対象74枚、進行中PR重複81枚除外）

A帯の `review.status: bga_checked` 155枚のうち、進行中PRが触っていない74枚を台帳本文・BGA wiki・Unofficial Compendium v4.1 と照合した（一致62枚、修正12枚、`needs_resolution` 戻し0枚）。

### 転記誤りの修正（12枚）
- **A019 手押し鋤（Handplow）**：`effects[1]` のラウンド開始時畑配置を強制→任意（`optional: true`, `decision_owner: "owner"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3406`)。
- **A126 熟練職人（Master Workman）**：条件を `round_in` → `round_space_in`、テーブルキーを `round` → `round_space` に修正（テスト `A126.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3299`)。
- **A131 工芸指南（Craft Teacher）**：3種進歩のAND所有条件を、いずれかの建設イベント条件（`improvement_built_in`）に修正（テスト `A131.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3294`)。
- **A136 監督官（Drudgery Reeve）**：残りラウンド表の不要な `"1": 1` を削除し、終了時得点対象を `owner` → `all_players` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3289`)。
- **A149 塗装美術家（House Artist）**：誤転記されていた農地/耕作効果を、小劇場（`traveling_players`）使用時の部屋建設（葦1割引）へ修正（テスト `A149.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3276`)。
- **A161 菜園の世話人（Patch Caretaker）**：`grain_seeds` / `grain` の誤転記を、累積スペース（`space_kind: "accumulation"`）/ `vegetable` へ修正（テスト `A161.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3264`)。
- **A162 森の監督者（Forest Tallyman）**：`reed_bank` の誤転記を `forest`（`combine_forest_and_clay_pit` / `combined_forest_clay`）へ修正（テスト `A162.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3263`)。
- **A163 熟練建築家（Building Expert）**：`traveling_players` を `resource_market` に、1番目/2番目の資源 `clay`/`wood` 逆転を `wood`/`clay` に修正（テスト `A163.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3262`)。
- **A164 柴刈り（Wood Worker）**：`trigger: passive` を木材累積スペース使用時に、交換先 `reed` を `sheep` に修正し `return_to: "accumulation_space"` を追記（テスト `A164.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3261`)。
- **A166 草干し（Haydryer）**：`harvest_end` → `harvest_start`、対象家畜を `cattle` のみ、割引基準を所有家畜数→牧場数（`max(0, 4 - count(pasture))`）に修正（テスト `A166.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3259`)。
- **A167 種畜買い付け人（Breeder Buyer）**：同一手番での部屋1以上＋厩1以上建設の複合条件（`after_worker_space` + `rooms_built_this_turn_at_least` + `stables_built_this_turn_at_least`）に修正（テスト `A167.json` も同期）。出典：Compendium v4.1 / BGA wiki (`?p=3258`)。
- **A168 動物訓練士（Animal Teacher）**：テーブルキーの非標準名 `"pig"` を `"wild_boar"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3257`)。

## 2026-12-04 C帯 `bga_checked` 仕様の再照合（対象50枚、進行中PR重複39枚除外）

C帯の `review.status: bga_checked` 89枚のうち、進行中PRが触っていない50枚を台帳本文・BGA wiki・Unofficial Compendium v4.1 と照合した（一致33枚、修正14枚、`needs_resolution` 戻し3枚；C034はPR #654の確定を反映して `bga_checked` へ復帰）。

### 転記誤りの修正（13枚）
- **C016 畑の柵（Field Fences）**：`effects[0]` を強制→任意（`optional: true`, `decision_owner: "owner"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3073`)。
- **C022 籠椅子（Basket Chair）**：`effects[0]` を強制→任意（`optional: true`, `decision_owner: "owner"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3067`)。
- **C029 ビアテーブル（Beer Table）**：他プレイヤー食料獲得ステップの `target` を `owner` → `all_other_players` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3060`)。
- **C036 粘土地帯（Clay Deposit）**：非標準語彙（`occupations_played_count` / `after_brick_accumulation_used` / `brick`）を標準語彙（`occupation_count` / `after_worker_space` + `clay_pit`,`hollow` / `clay` + `return_to: "accumulation_space"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3053`)。
- **C042 激しい空腹（Ravenous Hunger）**：追加人物の配置先 `space: "野菜の種"` を `accumulation_any` に、トリガー条件を標準語彙 `after_worker_space` + `vegetable_seeds` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3047`)。
- **C043 農舎（Farm Building）**：誤用されていた `modify_capacity` を `operation: "other"`, `kind: "place_on_round_spaces"`（3ラウンド）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3046`)。
- **C045 シチュー（Stew）**：誤用されていた `modify_capacity` を `operation: "other"`, `kind: "place_on_round_spaces"`（4ラウンド）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3044`)。
- **C047 園芸用熊手（Garden Claw）**：誤用されていた `modify_capacity` / `multiply` / `planted_fields` を `place_on_round_spaces` / `per` / `sown_field` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3042`)。
- **C052 猟師の帽子（Huntsman's Hat）**：前提条件を2要素AND（かまど＋調理場）→単一条件 `cooking_improvement` に修正し、不要な `any_player` を削除（テスト `C052.json` も所有者使用に修正）。出典：Compendium v4.1 / BGA wiki (`?p=3037`)。
- **C061 ビールジョッキ（Beer Stein）**：`after_worker_space` + `space: "bake_bread"` を標準トリガー `after_bake_bread` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3028`)。
- **C066 永遠のライ麦畑（Eternal Rye Cultivation）**：小麦2限定の `resource_count(n=2)` と小麦3以上の排他強制分岐（`optional: false`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3023`)。
- **C088 見習い大工（Carpenter's Apprentice）**：3・4軒目の厩割引条件を `stable_count min: 3` → `min: 2` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3001`)。
- **C114 土壌科学者（Soil Scientist）**：レンガ累積スペースに `hollow` を追加し、両効果の交換に `return_to: "accumulation_space"` を追記。出典：Compendium v4.1 / BGA wiki (`?p=2975`)。

### `needs_resolution` へ戻したカード（3枚）
- **C025 蒸気機械（Steam Machine）**：「労働フェイズの最後に使ったアクションスペース」判定語彙の未確定および日英間の任意/強制表現揺れ。
- **C039 アトリエボート（Studio Boat）**：1〜3人戦での小劇場化（追加アクションスペース化）の語彙未定義・未構造化。
- **C046 マンドリン（Mandoline）**：「各ラウンド1度」の任意タイミング・フリーアクション受付窓の語彙未確定（現行 `round_start` 限定）。

### 出典食い違いの確認・確定（1枚）
- **C034 ナピアグラス培養機（Elephantgrass Plant）**：前提条件について一時 `needs_resolution` に戻したが、PR #654（一次出典：PlayAgricola `id=9377`・Compendium v4.1・BGAフォーラム `t=39894`）に基づき前提条件「職業2（`occupation_count: n=2`）」を反映し `bga_checked` に戻した。

## 2026-12-04 B帯 `bga_checked` 仕様の再照合（対象52枚、進行中PR重複77枚除外）

B帯の `review.status: bga_checked` 129枚のうち、進行中PRが触っていない52枚を台帳本文・BGA wiki・Unofficial Compendium v4.1 と照合した（一致32枚、修正17枚、`needs_resolution` 戻し1枚、出典食い違い確定2枚；B117・B168はPR #654および2026-12-04人間の決定を反映して `bga_checked` へ復帰）。

### 転記誤りの修正（17枚）
- **B020 鎖状農具（Chain Float）**：`effects[1]` のラウンド開始時耕作を強制→任意（`optional: true`, `decision_owner: "owner"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3237`)。
- **B067 手押し台車（Hand Truck）**：小麦獲得量を固定値 `1` から `per(count(person_on_accumulation_space), 1)` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3190`)。
- **B075 木工作業場（Wood Workshop）**：`post_play.destination` を `left_neighbor_hand` → `played_area`、`frequency` を `once` → `every_use` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3182`)。
- **B079 荷揚げかご（Corf）**：`post_play.destination` を `left_neighbor_hand` → `played_area`、`frequency` を `once` → `every_use` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3178`)。
- **B080 硬磁器（Hard Porcelain）**：`post_play.destination` を `left_neighbor_hand` → `played_area`、任意（`optional: true`, `decision_owner: "owner"`）、`frequency: "every_use"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3177`)。
- **B081 手引き車（Handcart）**：`post_play.destination` を `left_neighbor_hand` → `played_area`、任意（`optional: true`, `decision_owner: "owner"`）、`frequency: "once_per_round"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3176`)。
- **B082 資産価値（Value Assets）**：`post_play.destination` を `left_neighbor_hand` → `played_area`、任意（`optional: true`, `decision_owner: "owner"`）、`frequency: "every_use"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3175`)。
- **B085 作手（Farm Hand）**：`effects[0]` を強制→任意（`optional: true`, `decision_owner: "owner"`）に修正。出典：Compendium v4.1 / BGA wiki (`?p=3172`)。
- **B087 日雇い農夫（Cottager）**：`effects[0]` を強制→任意（`optional: true`, `decision_owner: "owner"`）にし、部屋建設上限 `max_rooms: 1` を追記。出典：Compendium v4.1 / BGA wiki (`?p=3170`)。
- **B102 女性顧問（Consultant）**：`player_count_table` に1人プレイ時（`"1": "grain"`, `"1": 2`）を補完。出典：Compendium v4.1 / BGA wiki (`?p=3155`)。
- **B123 屋根付け（Roof Ballaster）**：二重計上されていた先頭の `spend_resource(food: 1)` を削除し、`exchange` 単一ステップに修正。出典：Compendium v4.1 / BGA wiki (`?p=3134`)。
- **B147 緑衣の狩人（Huntsman）**：非標準家畜名 `boar` → `wild_boar`、`duration: "instant"` → `"permanent"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3110`)。
- **B149 屋外飼育人（Open Air Farmer）**：誤記されていた `build_stable` を `fence_pasture`（`spaces: 2, wood_cost: 2`）に修正し、前提条件 `stable_in_supply_at_least(n=3)` を追記。出典：Compendium v4.1 / BGA wiki (`?p=3108`)。
- **B150 大規模農家（Large-Scale Farmer）**：`frequency: "once_per_round"` → `"every_use"` + `max_per_turn: 1`（Compendium ERRATA：各手番1回まで）、`duration: "instant"` → `"permanent"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3107`)。
- **B157 塩作り（Salter）**：非標準家畜名 `boar` → `wild_boar`、`frequency: "once_per_play"` → `"every_use"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3100`)。
- **B165 獲物調達人（Game Provider）**：非標準家畜名 `boar` → `wild_boar`、`duration: "instant"` → `"permanent"` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3092`)。
- **B167 厩舎長（Stable Sergeant）**：非標準家畜名 `boar` → `wild_boar` に修正。出典：Compendium v4.1 / BGA wiki (`?p=3090`)。

### `needs_resolution` へ戻したカード（1枚）
- **B131 装備品揃え（Equipper）**：Compendium v4.1 の「小さい進歩アクションではない」裁定と現行 `grant_action(minor_improvement)` の整合が未確定。

### 出典食い違いの確認・確定（2枚）
- **B117 情報屋（Informant）**：プレイ時即時「木材1」について一時 `needs_resolution` に戻したが、PR #654（一次出典：PlayAgricola `id=8900` の 2018-11-04 更新および BGA wiki）に基づきプレイ時即時木材1ありで確定し `bga_checked` に戻した（`scripts/build_bga_card_specs.py` 同期済み）。
- **B168 牧畜の達人（Pasture Master）**：改築時「食料2」について一時 `needs_resolution` に戻したが、PR #654 および 2026-12-04 の人間の決定（出典が食い違う場合は BGA 優先）に基づき改築するたびに食料2を得る形で確定し `bga_checked` に戻した。

## 2026-12-04 Issue #155：4人戦 10-7 ドラフトの進め方（出典調査・計測条件の確定）

AI の強さの正式計測は「4人戦・10-7ドラフト」を前提としている。Lookout Games 2016年改訂版の公式資料（ルールブック・付録）を一次出典として確認したうえで、BGA（Board Game Arena）の実装・フォーラム・バグ報告・トーナメント／アリーナ設定で裏付けを行った。出典同士が食い違う箇所には 2026-12-04 の人間の決定（**出典が食い違う場合は BGA を優先する**）を適用し、出典のみで一意に定まらない項目については **2026-12-04 の人間の決定**により計測条件を確定（タイムアウト処理のみ仮の扱いとして分離）した。

### 1. 各論点の確定結果

1. **各プレイヤーへの初期配布枚数（確定）**
   - **確定内容**：各プレイヤーに **職業10枚・小進歩10枚** を重複なくランダム配布する（4人戦で計 職業40枚・小進歩40枚＝合計80枚）。職業カードは4人戦適格（`[1+]`・`[3+]`・`[4]`）のプールから抽出する。
   - **根拠**：公式基本ルール（Rules p.3）は7枚+7枚の通常配布であり、公式付録（Appendix §7 pp.8–9）のパス式ドラフト例も7枚+7枚または8枚+8枚のみだが、BGA の `Draft 7 out of 10 cards` では各プレイヤーに職業10枚・小進歩10枚（4人計80枚）が配布される。

2. **ピックの進め方（1枚選択＆パス・方向・同時選択）（確定）**
   - **1枚ずつ選んで隣へ回すか（確定）**：**はい**。各巡目で職業1枚＋小進歩1枚（計2枚）を選び、残りの束を隣へ回す。4人戦では束の枚数が 10 → 9 → 8 → 7 → 6 → 5 → 4 と減り、1巡目に見た束が5巡目に1周して戻る（計7巡）。
   - **回す方向（確定）**：**手番順の次のプレイヤー（時計回り：`1P → 2P → 3P → 4P → 1P`）**、職業・小進歩とも同方向。
     - 公式付録 p.8 のドラフト例はいずれも「左隣へ渡す（pass to the left）」と記述しており、物理卓上では左隣＝時計回り＝次の手番のプレイヤーを指す（従来の Issue #155 や `docs/draft-protocol-m11.md` で「左パス」を反時計回りと対比していた箇所は、物理卓上の「左隣渡し＝時計回り（1→2→3→4→1）」と整理すべき）。
     - BGA フォーラム（`t=46623`）でも、ドラフトの束は「自分の次の手番のプレイヤーへ渡される」と確認できる。
     - 本プロジェクトの 2026-11-09 人間決定（Issue #155 / #200）で確定済みの「**職業・小進歩とも時計回り（`1P → 2P → 3P → 4P → 1P`）**」と整合する。
   - **同時に選ぶのか順番か（確定）**：**全プレイヤー同時選択（並列コミット）**。各巡目で4人全員が独立にピックを確定し、全員の確定が揃った時点で一斉に束を隣へ回す（1人ずつ手番順にピックする逐次方式ではない）。公式付録のドラフト手順および BGA のマルチアクティブ挙動（バグ報告 `#45222` 等）とも一致する。

3. **最終手札と残りカードの扱い（確定）**
   - **最終手札（確定）**：各プレイヤーは **職業7枚・小進歩7枚**（計14枚）を手札として保持し、通常ルールと同じ手札枚数でゲームを開始する。
   - **残りカードの扱い（確定）**：7巡目のピック完了時点で各束に残る **職業3枚・小進歩3枚（4束合計で職業12枚・小進歩12枚＝24枚）はゲームから除外（破棄）** され、どのプレイヤーの手札にもならずゲーム中も使用されない（公式付録 p.8 の台湾大会8-7方式でも、余剰カードをゲームから除外して 7+7 枚に揃える点が明記されている）。
   - **除外カードの公開可否（確定・2026-12-04 人間の決定）**：**非公開のまま除外する**（`discarded_private`）。BGA の一次記述は未取得だが、2026-12-04 の人間の決定により計測条件として確定した。

4. **職業と小進歩で進め方が違うか（確定）**
   - **1種別あたりの手順（確定）**：職業・小進歩ともに「10枚配布 → 1枚選択＆隣へパスを7回 → 7枚保持・残り3枚除外」で**同一**。
   - **進行順（確定・2026-12-04 人間の決定）**：**職業と小進歩は同時進行（7巡）** とする（各巡目で職業1枚＋小進歩1枚を同時に選択し、計7巡で完了）。
   - **根拠**：BGA 実装には「同時進行（`Occupations with Minors`、BGA アリーナ Season 16・2024年1月〜の公式ランク戦設定）」と「職業先行（`Occupations then Minors`、`OPTION_DRAFT_10_OCCUPATIONS`、計14巡）」の2オプションが並存している（開発者投稿 `p=91553`・`p=91556`、トーナメント設定 `tournament?id=424894`・`425744`）。このうち **同時進行（7巡）** を 2026-12-04 の人間の決定により採用・確定した。なお「小進歩先行（Minors then Occupations）」は BGA オプションに見当たらない。

5. **BGA 実装と公式ルールのドラフト手順の違い（確定）**
   - **公式基本ルール（2016 Rules p.3）との違い**：公式基本ルールはドラフトを行わず、職業7枚・小進歩7枚をランダム配布してそのままゲームを開始する。
   - **公式付録（2016 Appendix §7「Variants」pp.8–9）との違い**：
     - 公式付録が変則ルール例として紹介しているパス式ドラフトは、**7-7**（play-agricola.com の職業→小進歩・左渡し／Agricola app の職業＋小進歩同時・左渡し）と **8-7**（台湾大会の職業8→7のあと小進歩8→7・残り1枚除外）のみである。
     - 公式付録 p.9 で「10枚配って7枚選ぶ」として紹介されている変則は **パスを行わない選択方式（非パス／シールド式）** であり、**10枚を配って1枚ずつ回して7枚残す「10-7パス式ドラフト」は公式資料に記載がない**。
     - 一方 BGA では、公式付録の非パス式に対応する `Keep 7 out of 10`（バグ報告 `#45222`・`#81088`・`#195340` で確認）に加えて、独自に **10-7パス式ドラフト（`Draft 7 out of 10 cards`）** を実装し、BGA アリーナ公式設定にも採用している。
   - **方針適用**：2026-12-04 の人間決定（出典が食い違う場合は BGA を優先）に従い、本プロジェクトの AI 正式計測における「4人戦 10-7 ドラフト」は公式付録の非パス式（`Keep 7 out of 10`）ではなく、**BGA のパス式 10-7 ドラフト（`Draft 7 out of 10 cards` / `Occupations with Minors`）** を基準とする。

### 2. AI 計測条件として確定した項目一覧（4人戦 10-7 ドラフト）

| 項目 | 状態 | 確定値 | 根拠 |
|---|---|---|---|
| ドラフト種別（パス有無） | **確定** | **パス式 10-7 ドラフト**（BGA `Draft 7 out of 10 cards` 相当、`Keep 7 out of 10` 非パス式ではない） | BGA 実装・アリーナ設定＋2026-12-04 人間決定（BGA優先） |
| 対象人数・必要プール | **確定** | **4人戦**（4人適格 `[1+]`/`[3+]`/`[4]` 職業40枚以上・小進歩40枚以上、重複配布なし） | 公式 Rules p.3、BGA 実装、`docs/draft-protocol-m11.md` |
| 初期配布枚数 | **確定** | 各プレイヤーに **職業10枚・小進歩10枚**（計80枚配布） | BGA 実装（`Draft 7 out of 10 cards`） |
| 初回スタートプレイヤー決定 | **確定** | **ドラフト開始前にランダム決定し公開**（固定 seed で再現、1R 手番・初期食料にそのまま引き継ぐ） | 2026-11-09 人間決定（Issue #155）、BGA 実戦挙動とも整合 |
| 職業と小進歩の進行順 | **確定** | **職業と小進歩の同時進行（計7巡）**（BGA `Occupations with Minors` 相当） | 2026-12-04 人間決定＋BGA アリーナ Season 16〜公式標準 |
| 1巡のピック枚数・巡数 | **確定** | 各巡目で **職業1枚＋小進歩1枚** を選択して残りをパス、**計7巡**（各束サイズ 10→9→8→7→6→5→4） | BGA 実装・実戦記録＋2026-12-04 人間決定 |
| プレイヤー間の選択方式 | **確定** | **全員同時選択（並列コミット）**。4人全員の確定後に一斉移送 | 公式付録 p.8、BGA マルチアクティブ挙動（`#45222`） |
| パス方向 | **確定** | **時計回り（次手番へ：`1P → 2P → 3P → 4P → 1P`）**、職業・小進歩とも同方向 | 2026-11-09 人間決定（Issue #155）、公式付録 p.8（左隣渡し）、BGA フォーラム（`t=46623`） |
| 最終手札枚数 | **確定** | 各プレイヤー **職業7枚・小進歩7枚**（計14枚） | 公式 Rules p.3、BGA 実装 |
| 残りカードの扱い | **確定** | 7巡目終了時の各束の残り **職業3枚・小進歩3枚（4束計24枚）はゲームから除外** | 公式付録 p.8（8-7 除外原則）、BGA 実装 |
| 除外カード（計24枚）の公開可否 | **確定** | **非公開のまま除外**（`discarded_private`） | 2026-12-04 人間決定 |

### 3. 仮の扱い（未確定・AI実装段階で再検討）

以下は上記の確定項目とは分けて管理する**仮の扱い**であり、**確定ではない**。

- **AI 計測でドラフトの制限時間を超えたときの扱い（仮の扱い・未確定）**
  - **仮の方針（2026-12-04 人間指示）**：制限時間を超過した場合は **合法手から選んで続行し、タイムアウトによる代理選択が発生した事実を記録に残す**。
  - **再検討時期**：**AI を実装する段階で再検討する**（公式ルールにも BGA ルール文書にも AI 計測向けのタイムアウト規定はなく、待機続行・合法手フォールバックの選定基準・失格／集計除外の扱い等を含めて実装段階であらためて決定する）。

### 4. 出典確認上の補足（一次証拠が未取得の点）

以下の2点は、計測条件としては人間の決定により確定済みだが、BGA 側の直接的な一次記述が未取得であることを記録として残す（新しい一次証拠による確定ではなく、人間決定による確定であることを区別するため）。

1. **BGA 実装における職業・小進歩の同方向パス**：計測条件は 2026-11-09 の人間決定で「両種別とも時計回り（`1P→2P→3P→4P→1P`）」に確定済み。BGA フォーラム（`t=46623`）の単一方向の回答と公式付録 p.8 の app 方式記述は同方向を示唆するが、BGA 実装コード／公式ヘルプでの明言は未取得。
2. **BGA 実装における除外カード（残り3枚ずつ・計24枚）の非公開性**：計測条件は 2026-12-04 の人間決定で「非公開のまま除外」に確定済み。BGA 公式ヘルプ・フォーラム・バグ報告に公開可否を明記した一次記述は未取得であり、BGA 実機の7巡目終了画面／ログによる直接確認は未完。

### 5. 出典一覧

- **Lookout Games 公式ルールブック（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（p.3「Setup / Improvements and Occupations」：通常配布7+7・4人戦適格カード）
- **Lookout Games 公式付録（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`（pp.8–9 §7「Variants」：Drafting〔play-agricola.com 7-7 左渡し・Agricola app 7+7同時左渡し・台湾大会 8-7 残り1枚除外〕、Quick Drafting〔10枚から7枚選ぶ非パス変則〕）
- **BGA ヘルプ（Agricola）**：`https://en.doc.boardgamearena.com/Gamehelpagricola` / `https://ja.boardgamearena.com/gamepanel?game=agricola`
- **BGA フォーラム（開発者によるドラフトオプション定義投稿）**：`https://lv.boardgamearena.com/forum/viewtopic.php?p=91553` / `https://lv.boardgamearena.com/forum/viewtopic.php?p=91556`（`Keep 7 out of 10`、`Draft 7 out of 10 cards, Occupations with Minors`、`OPTION_DRAFT_10_OCCUPATIONS`＝`Draft 7 out of 10 cards, Occupations then Minors`）
- **BGA アリーナ Season 16 公式告知**：`https://pt.boardgamearena.com/forum/viewtopic.php?f=10&t=34262`（Agricola アリーナ公式設定：`Draft 7 out of 10 cards, Occupations with Minors`）
- **BGA トーナメント設定ページ（現行オプション表記）**：`https://gl.boardgamearena.com/tournament?id=424894` / `https://br.boardgamearena.com/tournament?id=425744`（`Draft mode: Draft 7 out of 10 cards`、`Draft order: Occupations with Minors`）
- **BGA フォーラム（ドラフトのパス方向）**：`https://forum.boardgamearena.com/viewtopic.php?t=46623`（次手番のプレイヤーへ渡される旨の回答）
- **BGA バグ報告（Keep 7 out of 10 と 10-7 ドラフトの区別・同時選択挙動）**：
  - `#45222`: `https://br.boardgamearena.com/bug?id=45222`（他3名が独立に確定できる同時選択挙動、10-7ドラフトで2枚選択して確定する報告）
  - `#81088`: `https://en.boardgamearena.com/bug?id=81088`（開発者 Tisaac による `keep 7 out of 10` の挙動説明）
  - `#195340`: `https://en.boardgamearena.com/bug?id=195340`（開発者 Acerbic による `keep 7 out of 10` の位置づけ説明）
- **BGA 4人戦 10-7 ドラフト実戦記録（補助資料）**：
  - `https://note.com/maki_agricola/n/ne007bbe5a30e`（4人戦・10-7ドラフト同時、開始時に1R手番順を確認し各巡目で職業＋小進歩をピック）
  - `https://note.com/luck_higucho/n/n7b5cb142b2c6` / `https://note.com/luck_higucho/n/n83565427ade8`（4人戦・10-7ドラフトで各巡目1+1枚ピックし1周する進行の記録）

### 台帳との突合（2026-12-12 追記）

`main` の #1122 で `scripts/check_bga_card_status_consistency.py` が入り、`data/bga-card-base-ledger.csv` の `implementation_status` と仕様JSONの `review.implementation_status` の一致が `validate_bga_card_specs.py` のゲートになった。A109 は台帳が `not_started` のままだったため、本 PR で台帳側も `implemented` に揃えた（台帳の変更は A109 の当該セル1つだけ）。ゲートの `target` 判定も `implemented`（Rust 定義あり・所有テスト10件ありだが、`implemented` を保持する扱い）。

以後 A109 の `implementation_status` を変えるときは、仕様JSONと台帳の両方を同時に更新すること。

## 2026-12-13 Lane-C Batch C1-4：`C051`・`C053`・`C058`・`C071`・`C075` の一次出典・BGA 照合記録

未解決（`needs_resolution`）の C 帯小進歩 5 枚について、Lookout 2016 年改訂版公式ルール／付録、Unofficial Compendium v4.1、BGA カード情報 wiki、および BGA バグ報告（開発者回答を含む）を照合した。**全 5 枚ともルール意味論の主要部分は整理・確定したが、確立済み語彙／エンジン基盤（V01・V02・V03・V07・V12）または未確認の BGA 挙動エッジケースが残るため、フェイルクローズ原則に従い全 5 枚を `needs_resolution` 維持**とした。

### 1. C051 漁網（Fishing Net）— 意味論確定・語彙/基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト葦 1、印刷得点 1、前提条件なし、プレイエリアに残る。
  1. 他プレイヤーが累積スペース「漁（`fishing`）」を使用する直前（`before_worker_space`）、所有者に食料 1 を支払わなければならない。支払えない場合は「漁」を使用不可（`if_cannot_pay: "illegal"`）。所有者自身の「漁」使用では課税も補充も起きない。
  2. 他プレイヤーが「漁」を使用して食料 1 を支払ったラウンドの帰宅フェイズ（`returning_home_phase`）に、**一般サプライから**食料 2 を「漁」へ置く（BGA Bug `#55062` で開発者 Tisaac が、明示がない限りプレイヤーではなく一般サプライから取る旨を回答済み）。
- **仕様JSON修正**：旧仕様では課税と帰宅フェイズ補充が単一の `after_worker_space` 効果に混在していたため、`before_worker_space`（課税）と `returning_home_phase`（一般サプライから食料 2 補充）の 2 効果へ分離した。
- **残るブロッカー**：V12 `tax_space_use`、V03 `add_good_to_accumulation`、および「当該ラウンドで他者が課税を支払った」ことを帰宅フェイズへ引き継ぐラウンド内状態フラグ述語が未実装。
- **出典**：
  - BGA wiki (`?p=3038`): https://agricola.cloudfree.jp/?p=3038
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#55062`（開発者 Tisaac 回答）: https://br.boardgamearena.com/bug?id=55062

### 2. C053 三つ足やかん（Gypsy's Crock）— 主要意味論確定・語彙/エッジケース待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト粘土 2、印刷得点 1、前提条件なし、プレイエリアに残る。調理アイコン（鍋マーク）を持つ進歩（かまど・調理場・東洋かまど A060 等の調理小進歩）を使って品物 2 つを同時に食料へ変換するたび、追加で食料 1 を得る。Compendium v4.1（Fireplace / Cooking Hearth / Oriental Fireplace A060 の各注記）により、パン焼きアクション時の小麦変換と他の品物の調理変換を同時に行って C053 を発動させることも認められる。
- **残る未確認エッジケース（候補整理）**：
  - **候補 A**：単一の調理進歩上で同時バッチ変換された 2 品単位（`floor(n/2)`）のみを対象とする。
  - **候補 B**：複数の調理進歩にまたがる同時変換、またはアクションスペースから直獲した家畜とストック品物の同時変換（BGA Bug `#168989` で報告）も 1 バッチとして合算する。
  - 現状は BGA 開発者の確定回答が未取得のため、仕様JSONの `unresolved_fields` に残す。
- **残るブロッカー**：V01 `after_cooking_conversion` および同時複数品変換バッチ（パン焼き＋調理の同時バッチ含む）を表す `cooking_conversion_goods` 述語・エンジンイベントが未実装。
- **出典**：
  - BGA wiki (`?p=3036`): https://agricola.cloudfree.jp/?p=3036
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#168989`（傍証）: https://lv.boardgamearena.com/bug?id=168989

### 3. C058 木彫（Woodcraft）— 意味論確定・語彙/順序基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コストなし、前提「職業 1」、印刷得点 0、プレイエリアに残る。**すべての木材累積スペース**（`forest`・`copse`・`grove`、C076 木材荷車と同一集合）を使用するたび、木材を取得した直後（`snapshot: "after_event"`）に自分のストックの木材が 5 以下であれば食料 1 を得る。Compendium v4.1 により、「その後すぐ（immediately afterward）」の判定は「〜の後（after）」で発動する他カード（例：C102 森林保護者）より先に評価する。
- **仕様JSON修正**：旧仕様は対象スペースを `forest` のみに限定していたため、`spaces: ["forest", "copse", "grove"]` に修正し、条件を V02 `resource_at_most(wood, 5)`＋`gain_resource(food, 1)` で整理した。
- **残るブロッカー**：V02 `resource_at_most` は語彙案段階でありコア語彙／エンジン未実装。また「直後（immediately afterward）」を他の `after_worker_space` カード（C102 等）より先に評価するトリガー優先順位契約も未整備。
- **出典**：
  - BGA wiki (`?p=3031`): https://agricola.cloudfree.jp/?p=3031
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1

### 4. C071 液体肥料（Slurry）— 意味論確定・語彙/基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コストなし、印刷得点 0、前提条件なし、プレイエリアに残る。各収穫の繁殖フェイズに、**2 種類以上の家畜**（羊・猪・牛のうち 2 種以上）の新生家畜を獲得できた場合、**その繁殖フェイズ中に即座に**任意の「種をまく」アクションを得る。
  - Compendium v4.1 および公式ルールブック（繁殖フェイズ中は家畜の調理・変換不可）に従い、新生家畜は農場に収容できた場合のみ「獲得」と数える（2 種が 2 頭以上いても 1 種しか収容できなければ不発）。
  - 旧仕様JSONの注記にあった「(usable in the following harvest)」は誤解を招く表現だったため、繁殖フェイズ中に即時実行する任意アクションである旨に訂正した（ラウンド 14 の最終収穫でも合法に種まき可能で、畑上の作物は最終得点計算に含まれる：公式付録 p.11）。
- **残るブロッカー**：V01 `harvest_breeding_phase`、V02 `animal_types_bred_at_least`（収容済み新生家畜の種類数判定）、および繁殖フェイズ内での対話的 `Sow` アクション実行窓が未実装（運用ルール 5 に従い `effects: null` を維持）。
- **出典**：
  - BGA wiki (`?p=3018`): https://agricola.cloudfree.jp/?p=3018
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - Lookout Official Appendix EN (p.11 Scoring): https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

### 5. C075 薪（Firewood）— 主要意味論確定・語彙/BGAエッジケース待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト食料 2、印刷得点 0、前提条件なし、プレイエリアに残る。
  1. 各ラウンドの帰宅フェイズに、一般サプライからこのカード上へ木材 1 を置く。
  2. かまど・調理場・窯を建設する**直前**（`before_improvement`）に、このカード上から自分のストックへ木材を最大 4 個まで移す。
  3. **窯（oven）の範囲確定**：BGA Bug `#122767`（開発者 `titanxxh` 確認・`Acerbic` 修正済み）により、大進歩のレンガ窯・石窯だけでなく、名前に「Oven」を含むパン焼き小進歩（例：掘り土窯 `D059`）も対象に含まれる。
- **残る未確認エッジケース（候補整理）**：
  - **小進歩のかまど（例：東洋かまど `A060`）の対象可否**：BGA Bug `#190929`（2025-11-02）で `Oriental Fireplace` 建設時に C075 が発動しなかった報告があるが、開発者回答が未確認。
    - **候補 A（名称一致・広義）**：`Oven` と同様に名前に `Fireplace` / `Cooking Hearth` を含む小進歩も対象とする。
    - **候補 B（BGA 現行挙動優先）**：大進歩のかまど・調理場＋名前に `Oven` を含む進歩のみを対象とする（BGA 優先方針だが、BGA 側のバグか意図仕様か未確定のため保留）。
  - なお BGA Bug `#102573`（C096 販売人併用時のタイミング報告）は開発者回答なしの自動クローズのため弱い傍証にとどめる。
- **残るブロッカー**：V07 `add_to_card_storage`／`take_from_card_storage`（上限 4 の部分移動）、V01 `before_improvement`、V02 `improvement_matches` が未実装（運用ルール 5 に従い `effects: null` を維持）。
- **出典**：
  - BGA wiki (`?p=3014`): https://agricola.cloudfree.jp/?p=3014
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#122767`（開発者確認・修正済み）: https://br.boardgamearena.com/bug?id=122767
  - BGA Bug `#190929`（未確認報告）: https://en.boardgamearena.com/bug?id=190929
  - BGA Bug `#102573`（自動クローズ・弱傍証）: https://br.boardgamearena.com/bug?id=102573

- **状態**: 決定済み（人間の決定を記録。実装は未反映。下記「未反映の実装差分」を参照）
- **対象**: `A083` 羊飼いの杖、`A167` 種畜買い付け人、`B149` 屋外飼育人、`C085` ねぐら作り、`E076` 材木の山、`E090` 肥料収集家。本節が決めるのは**共通基盤の判定方式と選択経路**であり、各カードの未確定論点（U-1〜U-8）は設計書側に残す。
- **設計書**: [`docs/vocab-design/fence-stable-livestock-six-cards.md`](vocab-design/fence-stable-livestock-six-cards.md)（実測・対応表・実装順序・他 PR との境界）
- **仕様JSON / テスト契約**: `data/bga-card-specs/{A083,A167,B149,C085,E076,E090}.json`、`data/bga-card-tests/{same}.json`。**本 PR では 1 件も変更しない**（A167 は #975、E076 の `post_play` は #715 / #1144 が担当）

### 決定

| # | 論点 | 決定 |
|---|---|---|
| 1 | 柵・厩・部屋の「建設イベント」 | **`EventKind` を増やさない**。`EventKind::WorkerPlaced` サイトで、`PhaseTriggerData::previous_player`（`src/engine.rs:1505` で取得）と現在状態の差分として 1 回だけ評価する。サイト不一致・スナップショット欠落時は発動しない（fail closed）。先例は A068 の柵本数差分（`src/card_events/conditions.rs:40`）と粘土建設の部屋数差（`src/card_events.rs:1687`） |
| 2 | 「新規牧場」述語 `new_pasture_created{min_spaces}` | 新規牧場 = 現在の牧場のうち**全セルが手番前スナップショットの牧場セルに含まれない**もの。分割・拡張は旧セルを含むため除外され、`id` の新旧では判定しない。条件成立時は**対象牧場ごとに 1 回**効果を適用する（A083 の 2 牧場ケース）。A083（4 マス）と B124（1 マス）が同一述語を共有する |
| 3 | 同一手番の建設カウンタ（A167） | `rooms_built = current.rooms() - prev.rooms()`、`stables_built = current.occupied_stables() - prev.occupied_stables()`。**ラウンドスペースに予約した厩は数えない**。アクション種別ではゲートしない（`Space::FarmExpansion` の `Detail::Build` で 1 アクション同時建設が可能） |
| 4 | 厩の予算台帳 | `stables_committed()`（農場＋予約・既存）と `stables_removed_from_stock`（新規・B149）を分離し、`stables_committed() + stables_removed_from_stock <= 4` を不変条件にする。E076 の農場→供給の撤去と B149 のストック除去は**逆方向なので兼用しない**。柵側は #1138 の `fences_paid` / `fence_budget_used()` を正とし、再定義しない |
| 5 | 収穫中の任意支払い（E090） | 決定型を増やさない。`BreedingPlan`（`src/breeding.rs:38`）に検証つきフィールド（例 `e090_plows: u32`）を追加し、畑は `plow_at`（`src/engine.rs:3429`）を `pub(crate)` 化して置く。先例は `FeedingPlan::a118_wood_buys`（`src/harvest.rs:60`、上限検証 `:129`、実行 `:331`）。収穫経路は `pause_permitted = false`（`src/card_events/dispatch.rs:1778`）で、`Continuation` に収穫用の再開型が無いため |
| 6 | C085 のタイミング | 本文はプレイ時限定ではない。**目標は手番内の任意時点**だが、`anytime` の受付窓（V10 / 基盤 B5）が未定義のため、**当面は `trigger: on_play` の近似を維持**し、`review.notes` に近似であることを明記する。支払い／辞退の選択は `Detail::PlayMinorChoice` と同じ形の**職業版アクションデータ**で受ける（Before フェイズの `Pending` は `dispatch_play` の `pause_permitted = false` で `Err` になる。#268 R2-P0-2） |
| 7 | カード住居の定員 | `card_housing` 集合（`docs/vocab-design/housing-and-renovation-exceptions.md` D-4）に `"C085"` を入れる方式。失効条件は設けない。定員計算は単一関数 `Player::housing_capacity()` に集約し、`rooms() + extra_housing + homekeeper` の手書き 3 か所（`src/engine.rs:704`-`716`、`:3495` の `grow` ほか）を置き換える。`has_room_for_family_growth` という関数は存在しない（Issue #807 本文の記述を訂正） |
| 8 | 人数適格（A167） | `src/cards/mod.rs:4849` の `no_2p` クロージャを**カード ID → 適格人数の表**へ一般化する。A167 は 2 人・3 人で登録しない。2 人プリセットの `content_hash` 再計測の運用は維持する（`src/cards/mod.rs:4985` の A145/A157 個別 filter も表へ寄せる） |
| 9 | 追加状態の保存互換 | 新フィールドは `serde(default)`（0/空が既定のものは `skip_serializing_if`）。v5 ハッシュ材へ入れる場合も同じ skip を付け、0/空で保存・再生したハッシュが現行とバイト一致することをテストで固定する。先例は `bonus_points` と、未マージながら #1138 の `fences_paid` |

### 導出した範囲（設計書の U-1〜U-8 は未確定として残す）

決定 1〜3 は「手番前スナップショット差分」という単一規則から導いた。したがって **カード効果で作る牧場・建てる厩を建設イベントに含めるか（U-1）**、**容量不足で羊を置けない場合の処理（U-2）**、**新規牧場が未囲い厩の動物を畳み込む場合（U-2 の一部）**、**E090 の「子 2 頭以上」を種ごとか収穫全体か（U-6）**、**E090 の耕起に隣接条件を課すか（U-7）** は、本書では決めない。実装 PR では決定 1〜9 の範囲だけを実装し、未確定部分は `review.notes` に選択肢つきで残す。

### 典拠

- **公式（2016年改訂版 Lookout）**: ルールブック p.8（柵・牧場・家畜の収容、厩は後から囲える）、付録 p.2（主要改善の費用・変換）、付録 p.7（Fencing の分割）。URL は本ファイル「2026-12-04 Issue #155」節の出典一覧と同じ。**新しい一次資料の取得は行っていない**。
- **第三者 BGA 向け wiki**: 各仕様 JSON の `bga.references` に既出の URL（A083 p=3342、A167 p=3258、B149 p=3108、C085 p=3004、E076 p=2677、E090 p=2663）を再取得せず、台帳 `card_text` と仕様 `review.notes` の要約で判断した（`docs/card-text-transcription.md` §6）。
- **カード原文は収録しない**（`AGENTS.md` 6 項）。表の効果は自分の言葉による要約のみ。

### 未反映の実装差分（本決定に対する実装の現状。`src/` は本 PR で変更しない）

| 対象 | 現在 | 決定との差 |
|---|---|---|
| A083 | `src/` に 0 件 | 未実装。`CardEffect` 新変種＋`WorkerPlaced` 登録＋`new_pasture_created` 述語（設計 1・2） |
| A167 | `src/` に 0 件。仕様は #975 が改稿中（`CONFLICTING`） | 未実装。設計 3・8。#975 側の `wild_boar`（廃止別名）・独自 `kind`・条件削除を解消してから着手 |
| B149 | `src/cards/mod.rs:4875` 定義、ハンドラ `src/card_events.rs:1602` | **本文と相違**：農場の厩を撤去して動物を消す、柵 15 上限を迂回（`build_specified_pasture` は検査なし）。設計 4 の台帳へ置換し、仕様・台帳の `implementation_status` を一度戻す |
| C085 | `src/` に 0 件。仕様はビルダー `scripts/build_bga_card_specs.py:1750` が生成 | 未実装。設計 6・7 |
| E076 | `src/` に 0 件。`post_play` は #715 / #1144 が担当 | 未実装。設計 4 の農場方向＋`ReturnStables` 決定型（形は `PlowFields`、空選択＝辞退） |
| E090 | `src/` に 0 件。`EventKind` に繁殖イベントなし | 未実装。設計 5。`offspring_at_least` は適用される出生計画の本数 |

### 後続の作業（本 PR の範囲外）

1. 共通基盤 PR：スナップショット差分述語ヘルパー（新規牧場・部屋・厩・柵）を `src/card_events/conditions.rs` に追加し A068 と共通化、`ReturnStables` 決定型、`plow_at` の `pub(crate)` 化と `BreedingPlan` フィールド、カード住居ラッチと `housing_capacity()`。
2. カード実装 PR（依存順）：E076（`post_play` 確定後）→ B149 修正 → A083（＋B124）→ A167（＋人数適格の一般化）→ E090（U-6 判断後）→ C085（近似実装は U-5 を待たず可能）。
3. C085 の任意時点化は V10/B5 の後。A018 `PlowFields` の `plow_at` 統一と `fences_built_this_event` の語彙文書追記（E108 と同時）も後続。
4. #975 / #715 / #1144 / #1138 / #978 / #583 / #590 / #573 との重複調整は設計書 §9 のとおり。

## 2026-12-04 Issue #155：4人戦 10-7 ドラフトの進め方（出典調査・計測条件の確定）

AI の強さの正式計測は「4人戦・10-7ドラフト」を前提としている。Lookout Games 2016年改訂版の公式資料（ルールブック・付録）を一次出典として確認したうえで、BGA（Board Game Arena）の実装・フォーラム・バグ報告・トーナメント／アリーナ設定で裏付けを行った。出典同士が食い違う箇所には 2026-12-04 の人間の決定（**出典が食い違う場合は BGA を優先する**）を適用し、出典のみで一意に定まらない項目については **2026-12-04 の人間の決定**により計測条件を確定（タイムアウト処理のみ仮の扱いとして分離）した。

### 1. 各論点の確定結果

1. **各プレイヤーへの初期配布枚数（確定）**
   - **確定内容**：各プレイヤーに **職業10枚・小進歩10枚** を重複なくランダム配布する（4人戦で計 職業40枚・小進歩40枚＝合計80枚）。職業カードは4人戦適格（`[1+]`・`[3+]`・`[4]`）のプールから抽出する。
   - **根拠**：公式基本ルール（Rules p.3）は7枚+7枚の通常配布であり、公式付録（Appendix §7 pp.8–9）のパス式ドラフト例も7枚+7枚または8枚+8枚のみだが、BGA の `Draft 7 out of 10 cards` では各プレイヤーに職業10枚・小進歩10枚（4人計80枚）が配布される。

2. **ピックの進め方（1枚選択＆パス・方向・同時選択）（確定）**
   - **1枚ずつ選んで隣へ回すか（確定）**：**はい**。各巡目で職業1枚＋小進歩1枚（計2枚）を選び、残りの束を隣へ回す。4人戦では束の枚数が 10 → 9 → 8 → 7 → 6 → 5 → 4 と減り、1巡目に見た束が5巡目に1周して戻る（計7巡）。
   - **回す方向（確定）**：**手番順の次のプレイヤー（時計回り：`1P → 2P → 3P → 4P → 1P`）**、職業・小進歩とも同方向。
     - 公式付録 p.8 のドラフト例はいずれも「左隣へ渡す（pass to the left）」と記述しており、物理卓上では左隣＝時計回り＝次の手番のプレイヤーを指す（従来の Issue #155 や `docs/draft-protocol-m11.md` で「左パス」を反時計回りと対比していた箇所は、物理卓上の「左隣渡し＝時計回り（1→2→3→4→1）」と整理すべき）。
     - BGA フォーラム（`t=46623`）でも、ドラフトの束は「自分の次の手番のプレイヤーへ渡される」と確認できる。
     - 本プロジェクトの 2026-11-09 人間決定（Issue #155 / #200）で確定済みの「**職業・小進歩とも時計回り（`1P → 2P → 3P → 4P → 1P`）**」と整合する。
   - **同時に選ぶのか順番か（確定）**：**全プレイヤー同時選択（並列コミット）**。各巡目で4人全員が独立にピックを確定し、全員の確定が揃った時点で一斉に束を隣へ回す（1人ずつ手番順にピックする逐次方式ではない）。公式付録のドラフト手順および BGA のマルチアクティブ挙動（バグ報告 `#45222` 等）とも一致する。

3. **最終手札と残りカードの扱い（確定）**
   - **最終手札（確定）**：各プレイヤーは **職業7枚・小進歩7枚**（計14枚）を手札として保持し、通常ルールと同じ手札枚数でゲームを開始する。
   - **残りカードの扱い（確定）**：7巡目のピック完了時点で各束に残る **職業3枚・小進歩3枚（4束合計で職業12枚・小進歩12枚＝24枚）はゲームから除外（破棄）** され、どのプレイヤーの手札にもならずゲーム中も使用されない（公式付録 p.8 の台湾大会8-7方式でも、余剰カードをゲームから除外して 7+7 枚に揃える点が明記されている）。
   - **除外カードの公開可否（確定・2026-12-04 人間の決定）**：**非公開のまま除外する**（`discarded_private`）。BGA の一次記述は未取得だが、2026-12-04 の人間の決定により計測条件として確定した。

4. **職業と小進歩で進め方が違うか（確定）**
   - **1種別あたりの手順（確定）**：職業・小進歩ともに「10枚配布 → 1枚選択＆隣へパスを7回 → 7枚保持・残り3枚除外」で**同一**。
   - **進行順（確定・2026-12-04 人間の決定）**：**職業と小進歩は同時進行（7巡）** とする（各巡目で職業1枚＋小進歩1枚を同時に選択し、計7巡で完了）。
   - **根拠**：BGA 実装には「同時進行（`Occupations with Minors`、BGA アリーナ Season 16・2024年1月〜の公式ランク戦設定）」と「職業先行（`Occupations then Minors`、`OPTION_DRAFT_10_OCCUPATIONS`、計14巡）」の2オプションが並存している（開発者投稿 `p=91553`・`p=91556`、トーナメント設定 `tournament?id=424894`・`425744`）。このうち **同時進行（7巡）** を 2026-12-04 の人間の決定により採用・確定した。なお「小進歩先行（Minors then Occupations）」は BGA オプションに見当たらない。

5. **BGA 実装と公式ルールのドラフト手順の違い（確定）**
   - **公式基本ルール（2016 Rules p.3）との違い**：公式基本ルールはドラフトを行わず、職業7枚・小進歩7枚をランダム配布してそのままゲームを開始する。
   - **公式付録（2016 Appendix §7「Variants」pp.8–9）との違い**：
     - 公式付録が変則ルール例として紹介しているパス式ドラフトは、**7-7**（play-agricola.com の職業→小進歩・左渡し／Agricola app の職業＋小進歩同時・左渡し）と **8-7**（台湾大会の職業8→7のあと小進歩8→7・残り1枚除外）のみである。
     - 公式付録 p.9 で「10枚配って7枚選ぶ」として紹介されている変則は **パスを行わない選択方式（非パス／シールド式）** であり、**10枚を配って1枚ずつ回して7枚残す「10-7パス式ドラフト」は公式資料に記載がない**。
     - 一方 BGA では、公式付録の非パス式に対応する `Keep 7 out of 10`（バグ報告 `#45222`・`#81088`・`#195340` で確認）に加えて、独自に **10-7パス式ドラフト（`Draft 7 out of 10 cards`）** を実装し、BGA アリーナ公式設定にも採用している。
   - **方針適用**：2026-12-04 の人間決定（出典が食い違う場合は BGA を優先）に従い、本プロジェクトの AI 正式計測における「4人戦 10-7 ドラフト」は公式付録の非パス式（`Keep 7 out of 10`）ではなく、**BGA のパス式 10-7 ドラフト（`Draft 7 out of 10 cards` / `Occupations with Minors`）** を基準とする。

### 2. AI 計測条件として確定した項目一覧（4人戦 10-7 ドラフト）

| 項目 | 状態 | 確定値 | 根拠 |
|---|---|---|---|
| ドラフト種別（パス有無） | **確定** | **パス式 10-7 ドラフト**（BGA `Draft 7 out of 10 cards` 相当、`Keep 7 out of 10` 非パス式ではない） | BGA 実装・アリーナ設定＋2026-12-04 人間決定（BGA優先） |
| 対象人数・必要プール | **確定** | **4人戦**（4人適格 `[1+]`/`[3+]`/`[4]` 職業40枚以上・小進歩40枚以上、重複配布なし） | 公式 Rules p.3、BGA 実装、`docs/draft-protocol-m11.md` |
| 初期配布枚数 | **確定** | 各プレイヤーに **職業10枚・小進歩10枚**（計80枚配布） | BGA 実装（`Draft 7 out of 10 cards`） |
| 初回スタートプレイヤー決定 | **確定** | **ドラフト開始前にランダム決定し公開**（固定 seed で再現、1R 手番・初期食料にそのまま引き継ぐ） | 2026-11-09 人間決定（Issue #155）、BGA 実戦挙動とも整合 |
| 職業と小進歩の進行順 | **確定** | **職業と小進歩の同時進行（計7巡）**（BGA `Occupations with Minors` 相当） | 2026-12-04 人間決定＋BGA アリーナ Season 16〜公式標準 |
| 1巡のピック枚数・巡数 | **確定** | 各巡目で **職業1枚＋小進歩1枚** を選択して残りをパス、**計7巡**（各束サイズ 10→9→8→7→6→5→4） | BGA 実装・実戦記録＋2026-12-04 人間決定 |
| プレイヤー間の選択方式 | **確定** | **全員同時選択（並列コミット）**。4人全員の確定後に一斉移送 | 公式付録 p.8、BGA マルチアクティブ挙動（`#45222`） |
| パス方向 | **確定** | **時計回り（次手番へ：`1P → 2P → 3P → 4P → 1P`）**、職業・小進歩とも同方向 | 2026-11-09 人間決定（Issue #155）、公式付録 p.8（左隣渡し）、BGA フォーラム（`t=46623`） |
| 最終手札枚数 | **確定** | 各プレイヤー **職業7枚・小進歩7枚**（計14枚） | 公式 Rules p.3、BGA 実装 |
| 残りカードの扱い | **確定** | 7巡目終了時の各束の残り **職業3枚・小進歩3枚（4束計24枚）はゲームから除外** | 公式付録 p.8（8-7 除外原則）、BGA 実装 |
| 除外カード（計24枚）の公開可否 | **確定** | **非公開のまま除外**（`discarded_private`） | 2026-12-04 人間決定 |

### 3. 仮の扱い（未確定・AI実装段階で再検討）

以下は上記の確定項目とは分けて管理する**仮の扱い**であり、**確定ではない**。

- **AI 計測でドラフトの制限時間を超えたときの扱い（仮の扱い・未確定）**
  - **仮の方針（2026-12-04 人間指示）**：制限時間を超過した場合は **合法手から選んで続行し、タイムアウトによる代理選択が発生した事実を記録に残す**。
  - **再検討時期**：**AI を実装する段階で再検討する**（公式ルールにも BGA ルール文書にも AI 計測向けのタイムアウト規定はなく、待機続行・合法手フォールバックの選定基準・失格／集計除外の扱い等を含めて実装段階であらためて決定する）。

### 4. 出典確認上の補足（一次証拠が未取得の点）

以下の2点は、計測条件としては人間の決定により確定済みだが、BGA 側の直接的な一次記述が未取得であることを記録として残す（新しい一次証拠による確定ではなく、人間決定による確定であることを区別するため）。

1. **BGA 実装における職業・小進歩の同方向パス**：計測条件は 2026-11-09 の人間決定で「両種別とも時計回り（`1P→2P→3P→4P→1P`）」に確定済み。BGA フォーラム（`t=46623`）の単一方向の回答と公式付録 p.8 の app 方式記述は同方向を示唆するが、BGA 実装コード／公式ヘルプでの明言は未取得。
2. **BGA 実装における除外カード（残り3枚ずつ・計24枚）の非公開性**：計測条件は 2026-12-04 の人間決定で「非公開のまま除外」に確定済み。BGA 公式ヘルプ・フォーラム・バグ報告に公開可否を明記した一次記述は未取得であり、BGA 実機の7巡目終了画面／ログによる直接確認は未完。

### 5. 出典一覧

- **Lookout Games 公式ルールブック（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（p.3「Setup / Improvements and Occupations」：通常配布7+7・4人戦適格カード）
- **Lookout Games 公式付録（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`（pp.8–9 §7「Variants」：Drafting〔play-agricola.com 7-7 左渡し・Agricola app 7+7同時左渡し・台湾大会 8-7 残り1枚除外〕、Quick Drafting〔10枚から7枚選ぶ非パス変則〕）
- **BGA ヘルプ（Agricola）**：`https://en.doc.boardgamearena.com/Gamehelpagricola` / `https://ja.boardgamearena.com/gamepanel?game=agricola`
- **BGA フォーラム（開発者によるドラフトオプション定義投稿）**：`https://lv.boardgamearena.com/forum/viewtopic.php?p=91553` / `https://lv.boardgamearena.com/forum/viewtopic.php?p=91556`（`Keep 7 out of 10`、`Draft 7 out of 10 cards, Occupations with Minors`、`OPTION_DRAFT_10_OCCUPATIONS`＝`Draft 7 out of 10 cards, Occupations then Minors`）
- **BGA アリーナ Season 16 公式告知**：`https://pt.boardgamearena.com/forum/viewtopic.php?f=10&t=34262`（Agricola アリーナ公式設定：`Draft 7 out of 10 cards, Occupations with Minors`）
- **BGA トーナメント設定ページ（現行オプション表記）**：`https://gl.boardgamearena.com/tournament?id=424894` / `https://br.boardgamearena.com/tournament?id=425744`（`Draft mode: Draft 7 out of 10 cards`、`Draft order: Occupations with Minors`）
- **BGA フォーラム（ドラフトのパス方向）**：`https://forum.boardgamearena.com/viewtopic.php?t=46623`（次手番のプレイヤーへ渡される旨の回答）
- **BGA バグ報告（Keep 7 out of 10 と 10-7 ドラフトの区別・同時選択挙動）**：
  - `#45222`: `https://br.boardgamearena.com/bug?id=45222`（他3名が独立に確定できる同時選択挙動、10-7ドラフトで2枚選択して確定する報告）
  - `#81088`: `https://en.boardgamearena.com/bug?id=81088`（開発者 Tisaac による `keep 7 out of 10` の挙動説明）
  - `#195340`: `https://en.boardgamearena.com/bug?id=195340`（開発者 Acerbic による `keep 7 out of 10` の位置づけ説明）
- **BGA 4人戦 10-7 ドラフト実戦記録（補助資料）**：
  - `https://note.com/maki_agricola/n/ne007bbe5a30e`（4人戦・10-7ドラフト同時、開始時に1R手番順を確認し各巡目で職業＋小進歩をピック）
  - `https://note.com/luck_higucho/n/n7b5cb142b2c6` / `https://note.com/luck_higucho/n/n83565427ade8`（4人戦・10-7ドラフトで各巡目1+1枚ピックし1周する進行の記録）

### 台帳との突合（2026-12-12 追記）

`main` の #1122 で `scripts/check_bga_card_status_consistency.py` が入り、`data/bga-card-base-ledger.csv` の `implementation_status` と仕様JSONの `review.implementation_status` の一致が `validate_bga_card_specs.py` のゲートになった。A109 は台帳が `not_started` のままだったため、本 PR で台帳側も `implemented` に揃えた（台帳の変更は A109 の当該セル1つだけ）。ゲートの `target` 判定も `implemented`（Rust 定義あり・所有テスト10件ありだが、`implemented` を保持する扱い）。

以後 A109 の `implementation_status` を変えるときは、仕様JSONと台帳の両方を同時に更新すること。

## 2026-12-13 Lane-C Batch C1-1（B004/B028/B034/B048/B052）出典調査・仕様整理

未着手の `needs_resolution` 5枚（`B004`・`B028`・`B034`・`B048`・`B052`）について、Lookout 公式ルールブック・公式付録、Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki、BGA フォーラムを照合し、解釈確定事項と残存する語彙・エンジン基盤ブロッカーを分離した。`AGENTS.md` §6 に従いカード原文の逐語転記は行わず、自分の言葉による要約と出典 URL のみを記録する。5枚ともルール意味論は確定した一方、語彙または Rust エンジン基盤が未整備のため、フェイルクローズ原則に従い全5枚とも `review.status: "needs_resolution"` を維持した。

### B004 薪の山（Wood Pile、小進歩）
- **確定した解釈**：コストなし・前提なし・印刷0点。プレイした時点で累積スペースに配置されている自分の人物1人につき木材1を即座に得る。解決後、自分の前に置かず左隣のプレイヤーの手札へ渡す（`left_neighbor_hand`、2人戦は相手・ソロはゲームから除外。公式付録のパスカード規則に準拠）。非累積スペースに置かれた人物は数えない。
- **仕様JSON・テストの扱い**：既存語彙（`on_play` / `gain_resource` / `per(count("person_on_accumulation_space"), 1)`、`snapshot: "before_effect"`）で構造化効果を記述し、`scripts/build_bga_card_specs.py` と同期した。`data/bga-card-tests/B004.json` に非累積スペース除外ケースを追加。
- **残存ブロッカー（`needs_resolution` 維持）**：`PublicState` / `DispatchContext` に自分の累積スペース配置人数（`person_on_accumulation_space`）が露出していない（Issue #347）。
- **出典**：
  - Lookout 公式付録（パスカード・累積スペース定義）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Unofficial Compendium v4.1（B004 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（B004）: https://agricola.cloudfree.jp/?p=3253

### B028 林学教育（Forestry Studies、小進歩）
- **確定した解釈**：コスト食料2・前提なし・印刷0点。対象は累積スペース「森林（Forest）」のみ（林・雑木林は対象外）。森林の使用後（`after_worker_space`）に任意で木材2を森林スペースへ戻せば、職業コスト（0/1/2食料）を支払わずに手札から職業を1枚プレイできる（職業カード固有の追加コストは免除されない）。
- **補足（エッジケース）**：森林に木材1しか残っていない状態で手元ストックの木材と合わせて2木戻せるかについて、B028 固有の公式 FAQ・BGA 裁定は未取得だが、同種の文言を持つ B017（Forest Plow）の Compendium 注釈と整合する形で「使用後に手元から2木戻せるなら発動可」と整理している（将来 BGA 実機で「森林から取った木のみ」と確認された場合は再改定する）。
- **仕様JSON・テストの扱い**：非標準だった `on_use_forest_accumulation`・`duration: "instant"` を標準語彙 `after_worker_space` + `worker_space_used(space="forest")`・`duration: "permanent"` に修正し、辞退・他木材スペース（Copse）・木材不足のテストケースを追加。
- **残存ブロッカー（`needs_resolution` 維持）**：V03 累積スペースへの資源返却（`return_to: "accumulation_space"` / `add_good_to_accumulation`）および `after_worker_space` での無料職業プレイ付与の Rust エンジン基盤が未実装。
- **出典**：
  - Unofficial Compendium v4.1（B028 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA フォーラム（`t=27938`、開発者 Tisaac による森林使用後タイミング言及）: https://ca.boardgamearena.com/forum/viewtopic.php?t=27938
  - BGA アグリコラカード情報 wiki（B028）: https://agricola.cloudfree.jp/?p=3229

### B034 特別な餌（Special Food、小進歩）
- **確定した解釈**：コストなし・印刷0点・前提は「農場に家畜が1頭もいないこと」（ペット枠・カード上収容を含む）。プレイ以降、ゲーム中1回限り、累積スペースから取得した家畜をすべて農場に収容できた最初の機会に、その取得・収容した家畜の頭数と同数のボーナス点を強制的に得る。累積スペースから家畜を取得しても全頭を収容しなかった場合（収容可能でもかまど等で調理して意図的に回避した場合を含む）、効果は発動せず消費もされない（次回以降へ持ち越し）。
- **仕様JSON・テストの扱い**：非標準だった `first_time_all_livestock_fed_from_accumulation` / `gain_resource(bonus_points)` / `frequency: "once"` を標準語彙 `after_animal_accommodation` + `all_accumulated_animals_accommodated` / `gain_points` / `frequency: "once_per_game"` / `duration: "permanent"` へ修正し、前提述語を V02 の `no_livestock_on_farm` に統一。テスト契約を単一種累積・部分収容持ち越し・2回目不発・前提不成立の4ケースへ刷新。
- **残存ブロッカー（`needs_resolution` 維持）**：V02 `no_livestock_on_farm` 前提述語、イベント単位の収容頭数カウント源（`animals_accommodated_this_event`）、および `after_animal_accommodation` / `all_accumulated_animals_accommodated` の Rust エンジン配線が未実装。
- **出典**：
  - Unofficial Compendium v4.1（B034 項・調理による意図的非収容の注釈）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（B034）: https://agricola.cloudfree.jp/?p=3223

### B048 森の石（Forest Stone、小進歩）
- **確定した解釈**：印刷1点・前提職業1・コストは「木材2 または 石材1」の択一（OR コスト）。プレイ時に一般ストックからカード上へ食料2を置く。木材の累積スペース（森林・林・雑木林）を使うたびにカード上の食料1を自分のストックへ移し（カード上が0なら変化なし）、石材の累積スペース（西の石切場・東の石切場）を使うたびに一般ストックからカード上へ食料2を追加する（上限なし）。
- **仕様JSON・テストの扱い**：2026-12-04 記録済みの石材スペース範囲に加えて、V08 閉じた語彙で `play.cost_expr`（`one_of`: `wood: 2` / `stone: 1`）を追記し、3効果の `order`（0/1/2）と `effects[2].notes` の西石切場限定誤記を修正。テスト契約にカード上食料0時の木材使用・東の石切場ケースを追加。
- **残存ブロッカー（`needs_resolution` 維持）**：台帳 `cost: unknown`（`alternative_cost_notes: "2 木/1 石"`）および V08 `cost_expr`・V07 カード上食料保管（Issue #595）の Rust エンジン基盤が未実装。
- **出典**：
  - Unofficial Compendium v4.1（B048 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（B048）: https://agricola.cloudfree.jp/?p=3209

### B052 成育農場（Growing Farm、小進歩）
- **確定した解釈**：コスト粘土2＋葦1・印刷2点。前提条件は「牧場スペースの数（牧場の個数ではなく、柵で囲まれた農場マス総数）が終了済みラウンド数（`current_round - 1`、ラウンド1では0）以上であること」。プレイ時に現在のラウンド番号（1〜14）と同数の食料を即座に得る。
- **仕様JSON・テストの扱い**：`snapshot` を `"before_effect"` に整え、前提の「牧場マス総数 >= 終了済みラウンド数」を明記。テスト契約にラウンド1（牧場0マスで合法・食料1）および単一4マス牧場（ラウンド5で合法・食料5）ケースを追加。
- **残存ブロッカー（`needs_resolution` 維持）**：V02 述語 `pasture_spaces_at_least_completed_rounds`（牧場マス総数と `current_round - 1` の比較）およびカウント源 `current_round` が語彙正本・Rust エンジンに未登録。
- **出典**：
  - Unofficial Compendium v4.1（B052 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA フォーラム（`t=29192`、牧場スペースが囲い内マス総数であることの確認）: https://ca.boardgamearena.com/forum/viewtopic.php?t=29192
  - BGA アグリコラカード情報 wiki（B052）: https://agricola.cloudfree.jp/?p=3205
## 2026-12-14 Lane-C Batch C0：高リスクブロッカー6枚（A005・D159・A060・D025・D059・D060）および未解決ルール論点3件の一次出典調査

`docs/card-verification-blockers.json` に登録された高リスク6枚および関連する未解決ルール論点3件について、2016年改訂版 Lookout 公式PDF（Appendix EN / Farmers of the Moor RE Rules EN）、Unofficial Compendium v4.1、PlayAgricola カードDB、Lookout 開発者 BGG 裁定、BGA フォーラム／バグ報告、および BGA wiki を照合した。**本記録は仕様JSON・テスト契約の確定と残課題の分離を目的とし、`docs/card-catalog-ae-audit.csv`（公式印刷カード実物照合台帳）・`docs/card-verification-blockers.json`（fail-closed 不変条件）・Rust ソース（`*.rs`）は変更しない。**

### 1. カード別の調査結果（6枚）

1. **A005 粘土積み場（Clay Embankment、小進歩・2016基本セット）**
   - **確定した仕様**：コストは **食料1（`food: 1`）**、前提条件なし、印刷得点 **0**、2/3/4人戦適格（`001–084`）。プレイ時に即座に手元ストックのレンガ2個につきレンガ1個（切り捨て、効果適用前の個数で算出）を得る。
   - **移動系カード（Traveling card）規則**：Lookout 公式付録 EN p.3（"traveling card"）により、イラスト横に矢印のある移動系小進歩はプレイ後に自分の場へ置かず**左隣のプレイヤーの手札へ移す**（同一労働フェイズ内に別プレイヤーが再度プレイ可能）。Compendium v4.1 でも全デッキの `001–009` が移動系小進歩であることが確認できる。
   - **仕様JSON反映**：`data/bga-card-specs/A005.json` を `partial` → `bga_checked`（`unresolved_fields: []`）へ更新し、`data/bga-card-tests/A005.json` を3ケースへ拡充した。
   - **検出した Rust 実装との不一致（本PR対象外・後続修正が必要）**：現行 `src/cards/presets.rs:705` は `post_play: PostPlayDestination::PlayedArea` となっており、移動系カードの仕様（`LeftNeighborHand`）と食い違っている。
   - **残る公式照合ギャップ**：2016改訂版基本セットの実物印刷カード（A005）の目視照合が未完のため、`docs/card-catalog-ae-audit.csv` の `unverified` および `docs/card-verification-blockers.json` の登録は維持する。
   - **出典**：
     - Lookout Appendix EN (p.3, traveling card): `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - PlayAgricola (`id=7383`): `http://playagricola.com/Agricola/Cards/index.php?id=7383`
     - BGA wiki (`?p=3420`): `https://agricola.cloudfree.jp/?p=3420`

2. **D159 葦売り（公式英名：Reed Seller、台帳英名：Reed Gourd Merchant、職業・Dulcinaria デッキ 4人用）**
   - **確定した仕様**：Dulcinaria デッキ（2020年拡張、2016基本セット外）の4人用職業（`148–168`、`eligible_2: no, eligible_3: no, eligible_4: yes`）、コストなし、前提なし、印刷得点0。BGA では実装枠に存在しつつ**永久無効化（playable=no）**されている（BGA フォーラム `t=43330`）。
   - **効果の意味論**：いつでも自分の葦1を食料3に変換できる。ただし他のプレイヤーは所有者へ食料2を支払ってその葦1を買い取ることで変換を阻止できる（複数人が希望した場合は所有者が買い手を1人選ぶ）。
   - **残課題**：(a) `anytime` フリーアクション受付窓＋他プレイヤーの同期割り込み購入プロトコル（V10+V12）の語彙・エンジン未定義（`review.status: "needs_resolution"`・`effects: null` を維持）、(b) 実物印刷カード（D159）の目視照合未完（`docs/card-catalog-ae-audit.csv` は `unverified` 維持）。
   - **出典**：
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - BGA Forum (`t=43330`, permanently disabled list): `https://lv.boardgamearena.com/forum/viewtopic.php?t=43330`
     - BGA wiki (`/unimplemented/`): `https://agricola.cloudfree.jp/unimplemented/`

3. **A060 東洋かまど（Oriental Fireplace、複合カード：小進歩＋大進歩・Artifex デッキ）**
   - **確定した仕様**：Lookout 公式『泥沼からの出発』改訂版ルール PDF が Artifex デッキの `Oriental Fireplace, A060` を名指しし、「**小進歩かつ大進歩（both minor and major improvements）**であり、小進歩アクションまたは大進歩アクションのいずれでもプレイでき、指定の大進歩を供給ボードの定位置へ返却してアップグレードする」と明記している。コストはかまどまたは調理場1枚の返却（追加資源なし、`play.cost_expr` に V08 `return_improvement` で構造化）、前提なし、印刷得点1。いつでも野菜1→食料4・羊1→食料3・牛1→食料5（猪は変換不可）、パンを焼くアクションで小麦1→食料2。場では小進歩1枚または大進歩1枚の有利な方として数えるが、同時に2枚の進歩としては数えない（Compendium v4.1 / Lookout ルール責任者 Grzegorz Kobiela 裁定 BGG `#1993849`）。
   - **残課題**：`multi_type` のエンジン表現、V08 `return_improvement` の実行処理、V04/V10 変換施設フックの基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - PlayAgricola (`id=8237`, citing BGG `#1993849`): `http://playagricola.com/Agricola/Cards/index.php?id=8237`
     - BGA wiki (`?p=3365`): `https://agricola.cloudfree.jp/?p=3365`

4. **D025 魔女の踊り場（公式英名：Witches' Dance Floor、台帳英名：Witch's Dance Floor、複合カード：畑＋職業＋効果なし大進歩かまど・Dulcinaria デッキ）**
   - **存在確認**：欠番ではなく Dulcinaria デッキ（2020年拡張）に実在するカードである。BGA 未実装のため BGA wiki の通常一覧から外れ `/unimplemented/` にのみ掲載されており、Compendium v4.1 では「Banned Card Considerations」にも挙げられている。
   - **確定した仕様と公式エラッタ**：コストなし、印刷得点0、**「小さい進歩」アクションでのみプレイ可能**（職業アクションではプレイ不可）。場では「種をまける畑（畑タイルではない）」「職業」「大進歩の『かまど』」の3役を持つ。英語版初版には「かまどの全効果を持つ」旨の誤植があったが、Lookout 開発チームが BGG（`#2592254`）で「**誤植であり、かまどの変換・パン焼き効果は持たない（ただし調理場等への交換返却は可能）**」と公式訂正している（日本語版は訂正済み）。また、単一の条件判定で同時に複数役を兼ねることはできない（例：畑2＋職業1の前提を、別の畑1枚＋D025 だけで満たすことは不可。BGG `#2555413`）。
   - **残課題**：3役複合ロール・仮想畑・条件判定時の単一役制約の語彙・エンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - BGG Lookout 開発者エラッタ (`#2592254`): `https://boardgamegeek.com/thread/2592254/article/37202260#37202260`
     - BGG Dデッキ裁定 (`#2555413`): `https://boardgamegeek.com/thread/2555413/many-cards-questions-about-d-deck`
     - BGA wiki (`/unimplemented/`): `https://agricola.cloudfree.jp/unimplemented/`

5. **D059 掘り土窯（Earth Oven、複合カード：小進歩＋大進歩・Dulcinaria デッキ）**
   - **確定した仕様**：A060 と同じく小進歩＋大進歩の複合アップグレードカード。コストは**かまど（Fireplace）1枚の返却のみ**（追加資源なし、調理場の返却は不可；`play.cost_expr` に `return_improvement: ["fireplace_2", "fireplace_3"]` を構造化）、前提なし、印刷得点 **3**。いつでも野菜1→食料3・羊1→食料2・猪1→食料3・牛1→食料3、パンを焼くアクションで小麦1→食料2。場では小進歩1枚または大進歩1枚の有利な方として数え、同時に2枚には数えない（Compendium v4.1）。
   - **残課題**：`multi_type`・V08 返却・V04/V10 変換施設のエンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - BGA wiki (`?p=2862`): `https://agricola.cloudfree.jp/?p=2862`

6. **D060 大製陶所（Large Pottery、複合カード：小進歩＋大進歩・Dulcinaria デッキ）**
   - **確定した仕様**：小進歩＋大進歩の複合アップグレードカード。コストは**製陶所（Pottery）1枚の返却＋レンガ1・石材1**（`play.cost_expr` に `all_of` で構造化）、前提なし、印刷得点 **3**。いつでも回数制限なくレンガ1→食料2に変換できる。最終得点計算時にストックからレンガ3/5/6/7個を**支払う**ことで1/2/3/4ボーナス点を得る（BGA Bug `#126647` の開発者回答および Compendium v4.1 より、支払ったレンガは消費されるため通常製陶所のボーナスやタイブレーカーには重複使用できない）。
   - **残課題**：`multi_type`・V08 返却・V10 無制限変換・採点時資源支払いボーナスのエンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
     - BGA Bug `#126647`: `https://br.boardgamearena.com/bug?id=126647`
     - BGA wiki (`?p=2861`): `https://agricola.cloudfree.jp/?p=2861`

### 2. 未解決ルール論点3件（`related_open_rule_questions`）の整理

1. **Issue #91：A055 物置（Junk Room）の支払い資源と効果適用範囲**
   - **文献上の結論**：支払い資源は **木材1かつレンガ1（`1W 1C`、選択ではなく両方支払い）**、前提なし、印刷得点0。効果は「**（大進歩・小進歩を問わず）進歩を建てるたびに食料1を得る（A055 自身のプレイ時も含む）**」。Compendium v4.1（`Junk Room (Cost 1W 1C.) A055` / `Each time after you build an improvement, including this one, you get 1 food.`）と BGA wiki（`?p=3370`）で完全に一致する。
   - **残る公式照合ギャップ**：2016基本セット実物印刷カード（A055）の目視照合が未完のため、`docs/card-catalog-ae-audit.csv` は `unverified` のまま維持する。

2. **`multi_type_counting`：複合カード（A060・D059・D060 等）の配布枚数カウント規則**
   - **文献上の結論（配布枠 vs プレイ後カウントの分離）**：
     - **配布・ドラフト時のデッキ枠**：Artifex / Dulcinaria 等の120枚拡張は小進歩60枚＋職業60枚で構成され、A060・D059・D060（および D025）はいずれも `001–084` 帯の**小進歩カード裏面**を持つため、初期配布・10-7ドラフトでは**小進歩1枚**として配布・カウントする（職業枠には数えず、大進歩供給ボードにも置かない。PlayAgricola `id=8237`・拡張デッキ構成仕様）。
     - **プレイ経路と場でのカウント**：Lookout 公式『泥沼からの出発』改訂版ルール PDF および Compendium v4.1 により、A060・D059・D060 は小進歩アクション・大進歩アクションのいずれでもプレイ可能であり、場に出た後は他カードの効果判定において**小進歩1枚または大進歩1枚の有利な方1つ**として数える（同時に2枚の進歩としては数えない）。
     - **40+40 公式検証ゲートとの整合**：`scripts/card_verification_blockers.py` の `summary()` は `multi_type` を40+40ゲートに加算しない fail-closed 設計を維持しており、公式実物照合および `multi_type` エンジン対応が完了するまでこの保守的扱いを継続する。

3. **`D025_existence`：D025 の存在確認（BGA Wiki で欠番）**
   - **文献上の結論**：**実在確定**。D025 は Dulcinaria デッキの `Witches' Dance Floor`（魔女の踊り場）であり欠番ではない。BGA 未実装のため BGA wiki の通常一覧（D001–D084）から欠落しているだけで、`/unimplemented/`・Compendium v4.1・BGG 公式開発者エラッタ（`#2592254`）で確認済み。公式印刷カードの実物目視確認のみが `docs/card-catalog-ae-audit.csv` 昇格の残条件となる。


## 2026-12-14 Lane-C Batch C2-6：`D142` / `D143` / `D146` / `E022` / `E053` 一次出典調査・仕様整理

対象5枚（すべて `review.status == "needs_resolution"` の未着手カード）を、Agricola: Revised Edition (2016) Lookout 公式付録・Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 記載URL）・BGA フォーラム／バグ報告と照合し、仕様JSON・テスト契約を更新した。出典間に不一致がある場合は 2026-12-04 決定に従い **BGA 優先** とする。**全5枚ともルール意味論は整理できたが、語彙・エンジン基盤（V01/V02/V03/V05/V07/V10）が未実装のためフェイルクローズ原則に従い `review.status: "needs_resolution"` を維持**した。

### 1. `D142` じゃがいも植え（Potato Planter）— `needs_resolution` 維持（語彙1点のみ残存）

- **確定したルール意味論**：
  - タイミングは各ラウンドの労働フェイズ終了時（帰宅フェイズ前、`after_work_phase`）。既存の未解決メモにあった `end_of_work_phase` は `docs/bga-card-effect-vocabulary.md` の正本 `after_work_phase` で解消済み。
  - 条件は「所有者が粘土坑（`clay_pit`）を占有し、かつ葦原（`reed_bank`）がいずれのプレイヤーにも占有されていない」またはその逆。成立時は強制で野菜1を得る（`optional: false`, `frequency: "once_per_round"`）。
  - 2分岐は構造上排他であり同一ラウンドに二重発動しない（両方を所有者が占有した場合も「もう片方が未占有」を満たさず0個。他プレイヤーがもう片方を占有した場合も不発）。
- **残存ブロッカー（V02/V03）**：
  - 所有者の配置判定は正本述語 `worker_on_space` に置換したが、「指定スペースが全プレイヤーを通じて未占有である」を表す述語（`accumulation_space_unoccupied` / `space_unoccupied`）が語彙正本に未登録（`worker_on_space` の否定では所有者不在しか表せない）。
- **典拠**：Lookout 2016 公式付録（Work Phase・Clay Pit / Reed Bank 定義）、Unofficial Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2779`）。

### 2. `D143` 木材裁断師（Tree Cutter）— `needs_resolution` 維持（V01 + V03 待ち）

- **確定したルール意味論**：
  - 累積スペース使用時、取得前の累積在庫（`snapshot: "before_event"`。旧仕様の `after_event` は誤りのため修正）に木材以外の同種品物が3個以上あるたび、強制で追加の木材1を得る（`frequency: "every_use"`）。
  - **食料の扱い（確定）**：Compendium v4.1・BGA wiki ともに「食料も品物とみなす」旨を明記しており、漁（`fishing`）や小劇場（`small_theater`）で食料3以上を取得する場合も発動する。対象品物は `clay` / `reed` / `stone` / `sheep` / `boar` / `cattle` / `food` のいずれか単一種で3以上。木材累積スペース（森林等）および異種合計3は対象外。
- **残存ブロッカー（V01 + V03）**：
  - 取得前累積在庫ペイロードを持つ `after_take_from_accumulation`（V01）および単一種別閾値述語 `accumulation_per_good_threshold`（V03）は `docs/bga-card-effect-vocabulary.md` の 2026-12-04 追補（設計案）段階であり未実装。
- **典拠**：Lookout 2016 公式付録、Unofficial Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2778`）。

### 3. `D146` 荷物運搬人（Porter）— `needs_resolution` 維持（V01 + V03 待ち）

- **確定したルール意味論**：
  - 累積スペースから同種の建築資材（`wood` / `clay` / `reed` / `stone` のみ。食料・作物・家畜は対象外）を4個以上取るたび、その同種の建築資材1と食料1を追加で得る（強制、`frequency: "every_use"`）。
  - Compendium v4.1 の補足裁定により、**取得前にその累積スペース上に同種の建築資材が4個以上置かれていること**が必要（`snapshot: "before_event"`。旧仕様の `after_event` を修正）。他カードの追加獲得分を合算して4個にすることや、異種資材の合計4個（例：木2＋レンガ2）は対象外。
- **残存ブロッカー（V01 + V03）**：
  - `after_take_from_accumulation`（V01）、建築資材4以上判定の `accumulation_per_good_threshold`（V03）、取得資源と同種を返す動的参照 `same_good_as_taken`（V03）がいずれも未実装。
- **典拠**：Lookout 2016 公式付録（建築資材の定義）、Unofficial Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2775`）。

### 4. `E022` ゲストルーム（Guest Room）— `needs_resolution` 維持（V10 + V07 + V05 待ち）

- **確定したルール意味論**：
  - コスト木4＋葦1、前提なし、印刷0点、プレイ後は `played_area`。プレイ時に手元ストックから任意の個数（0個以上）の食料をこのカード上に置く。
  - 各ラウンド1回まで（**このカードをプレイしたラウンド自身も含む**ことは BGA フォーラム `p=256451` で確認済み）、カード上の食料1を捨てることで、手元ストックにある未配置の人物（家族が5人未満であること）1人をそのラウンドに配置できる。
  - **一時人物のライフサイクル**：改訂版 Compendium v4.1 の「ストックから人物を配置する」共通規則（`A022` 電報等と同様）により、配置した人物は帰宅フェイズに手元ストックへ戻る（家族増員ではなく、部屋不要・収穫時の給餌不要・最終得点3点対象外）。
- **未確定・残存論点と候補（V10 + V07 + V05）**：
  - **論点A（労働フェイズ内の配置タイミング）**：
    - 候補1（BGA / Compendium 準拠）：そのラウンドの労働フェイズ中に通常の追加1手番（人物配置手番）として配置する（旧仕様の `round_end` は語彙不足による暫定近似であり不正確）。
    - 候補2：カード発動直後に連続配置する（`C003` 型）。ただし文言は「そのラウンドに配置できる（in that round）」であり候補1が自然。
  - **語彙・基盤ブロッカー**：`V10`（労働フェイズ内の各ラウンド1回任意発動窓 `anytime` / `round_purchase_window`）、`V07`（カード上食料保管・消費）、`V05`（ストック人物の一時配置・帰宅フェイズ回収・非給餌ライフサイクル）。
  - `E022` は `scripts/build_bga_card_specs.py` 管理対象のため、同スクリプトの `CARDS["E022"]` と生成JSONを同期済み。
- **典拠**：Unofficial Compendium v4.1（`E022`・`A022` 一時人物規則）、BGA wiki（`https://agricola.cloudfree.jp/?p=2731`）、BGA フォーラム（`https://sl.boardgamearena.com/forum/viewtopic.php?p=256451`）。

### 5. `E053` ボアスピア（Boar Spear）— `needs_resolution` 維持（V01 + V02 待ち）

- **確定したルール意味論**：
  - コスト木1＋石1、前提なし、印刷1点、プレイ後は `played_area`（なお `data/bga-card-base-ledger.csv` は表記揺れ `"1 木, 1_石"` により `cost=unknown` のままだが、本バッチでは台帳を変更しない）。
  - 収穫の繁殖フェイズ**以外**で猪を1頭以上得るたび（猪市場のほか、ラウンドスペース配送・カード効果・繁殖フェイズとみなさない `D167` 純血種の育成者や羊追い等を含む。BGA バグ報告 `#168416`・`#198628` で確認）、その直後に今回得た猪のうち任意の頭数（`0..=獲得頭数`、既所有の猪は不可）を1頭につき食料4へ変換できる（変換した猪は農場収容力を消費しない）。
  - 収穫の繁殖フェイズに生まれた猪には使用できない。
- **残存ブロッカー（V01 + V02）**：
  - `after_good_gain`（`exclude_sources: ["harvest_breeding"]`、V01）と、`animal_is` / `not_harvest_breeding` 述語および収容判定バイパス付きの部分変換選択（`0..=gained_count`、V02）がいずれも未実装。
- **典拠**：Unofficial Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2700`）、BGA バグ報告（`https://br.boardgamearena.com/bug?id=168416`、`https://en.boardgamearena.com/bug?id=198628`）。

## 2026-12-13 Lane-C Batch C2-1：`needs_resolution` 精査（C115 / C117 / C120 / C128 / C130）

一次出典（Lookout 2016年改訂版公式付録・Unofficial Compendium v4.1・BGA バグ報告/フォーラム・BGA Wiki）を照合し、C帯5枚のルール意味論と語彙/基盤ブロッカーを切り分けた。5枚すべて現行コア語彙（`docs/bga-card-effect-vocabulary.md`）で近似なく表現できないため、フェイルクローズ原則に従い `review.status: "needs_resolution"` を維持した。

- **C115 種まき人（Sower）** — `needs_resolution` 維持
  - **確定した意味論**：大進歩の建設時のみ発動（小進歩では不発）。一般ストックから葦1を置く。葦を「種をまく」アクションと交換する場合、葦を一般ストックへ戻し、無条件の「種をまく」アクション（公式付録 p.4 / Compendium v4.1 の Unconditional Sow）を実行する。「いつでも」の受付窓はラウンド14の最終収穫終了後には適用されない（BGA `#115289`）。
  - **未確定論点・選択肢**：
    - 葦の配置先について、英語原文/Compendium v4.1 は建設した大進歩カード上（`"on that card"`）、BGA日本語Wiki（`?p=2974`）は本カード上（`このカードの上に`）と記載が異なる。選択肢A：BGA実機が本カード（C115）上に保持する（かまど→調理場等の大進歩返却時も消えない）、選択肢B：英語原文どおり大進歩カード上に置く（返却時の扱い要確認）。BGA優先方針に従い実機ログ確認まで未確定とする。
  - **語彙/基盤ブロッカー**：`improvement_matches(kind="major")`（V02）、`take_from_card_storage`（V07）、`anytime` フリーアクション受付窓API（V10）。

- **C117 補助作業員（Legworker）** — `needs_resolution` 維持（`implementation_status: "implemented"` は台帳一致のため保持）
  - **確定した意味論**：公式付録 p.4 の直交隣接定義（ボード間の隙間越しも含み辺を共有、斜め不可）および BGA 開発者 `alexwjb` の投稿（`t=45435`）により、すでに自分の人物が置かれている別のアクションスペースに直交隣接するスペースを使うたび（2手目以降）木材1を得る。隣接する自駒スペースが複数あっても1使用につき木材1のみ（ブール判定）。
  - **語彙/基盤ブロッカー**：`orthogonally_adjacent_to`（V11）がコア語彙未登録のため `raw_text` 条件が残存。また全14ラウンドカードスペースと基本/拡張ボード間の継ぎ目隣接を含む盤面幾何モデルの整備が必要。

- **C120 農作業従事者（Agricultural Labourer）** — `needs_resolution` 維持
  - **確定した意味論**：公式付録および Compendium v4.1 の **Obtain** 定義（累積スペース、一般ストック、収穫の畑フェイズ、カード上からの取得など、経路を問わず個人ストックへ入るすべての獲得を包含）により、プレイ時に本カード上へレンガ8を置き、個人ストックへ小麦が1粒入るごとに本カードからレンガ1を得る（収穫で小麦3を同時取得すればレンガ3、カード上残高8が上限）。畑上へ直接播種される等、個人ストックを経由しない小麦は対象外。
  - **語彙/基盤ブロッカー**：`after_good_gain`（V01、取得個数 `obtained_amount` ペイロード付き）および `take_from_card_storage`（V07）がコア語彙未登録。

- **C128 木の家増築士（Wooden Hut Extender）** — `needs_resolution` 維持
  - **確定した意味論**：木の部屋の基本コストを「葦1＋R1-5木5 / R6-7木4 / R8-14木3」に置換する（Compendium v4.1）。他の基本コスト置換（大工の作業場等）とは重複不可、コスト割引や代替支払（雑木林の収集者等）とは重複可（BGA `#56478` で開発者 `alexwjb` が R8 木の部屋3室＝木12 を確認済み）。
  - **仕様JSON修正と語彙ブロッカー**：旧仕様JSONの `modify_capacity` 誤用を撤去し、運用ルール5に従い `effects: null` とした。ラウンド帯別コスト上書き `cost_override` と `non_stacking_with`（V04）がコア語彙未登録。
  - **一次出典状況**：本カードは基本セット外の C デッキ（拡張）カードであり、2016年改訂版公式ルールブック・付録には記載がない。カード原文（印刷カード）が一次出典となるが未取得。記載は Compendium v4.1 および BGA 開発者裁定（二次資料）に基づく暫定記述であり、実物カード原文による一次確認は未完了。

- **C130 郊外指導者（Outskirts Director）** — `needs_resolution` 維持
  - **確定した意味論**：自分が「小さな森（Grove）」または「窪地（Hollow）」の累積スペースを使うたび、任意で一般ストックからもう一方のスペースへ葦2を置き、即座に未配置の人物1人を配置できる。追加配置で他方のスペースを使えば再発動する連鎖が可能（BGA `#171530` で開発者 `alexwjb` が窪地→小さな森→森の連続配置を確認済み）。
  - **未確定論点・選択肢**：未配置の人物が0人の状態で「もう一方へ葦2だけ置く」ことが可能か（選択肢A：追加配置が不可能なため発動不可、選択肢B：葦2配置のみ許可）。BGA実機確認まで未確定とする。
  - **仕様JSON/テスト修正と語彙ブロッカー**：旧仕様JSON・テストにあった誤った資源獲得ダミー（小さな森でレンガ1／窪地で木1）を撤去し `effects: null` および正しいテストケースへ修正した。`add_good_to_accumulation` + `other_of_pair`（V03）と連鎖可能な即時追加配置 `place_unplaced_person`（V05）がコア語彙未登録。
  - **一次出典状況**：本カードも C デッキ（拡張）カードであり、2016年改訂版公式ルールブック・付録には記載がない。カード原文（印刷カード）が一次出典となるが未取得。記載は Compendium v4.1 および BGA 開発者裁定（二次資料）に基づく暫定記述であり、実物カード原文による一次確認は未完了。

### 参照出典（Lane-C Batch C2-1）
- Lookout Games Official Appendix (2016 Revised Edition): https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
- Agricola Revised Edition Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
- BGA Wiki: `C115` (`https://agricola.cloudfree.jp/?p=2974`), `C117` (`https://agricola.cloudfree.jp/?p=2972`), `C120` (`https://agricola.cloudfree.jp/?p=2969`), `C128` (`https://agricola.cloudfree.jp/?p=2961`), `C130` (`https://agricola.cloudfree.jp/?p=2959`)
- BGA バグ報告・フォーラム: `#115289` (`https://en.boardgamearena.com/bug?id=115289`), `t=45435` (`https://nl.boardgamearena.com/forum/viewtopic.php?t=45435`), `#56478` (`https://gl.boardgamearena.com/bug?id=56478`), `#171530` (`https://br.boardgamearena.com/bug?id=171530`)

## 2026-12-14 Lane-C Batch C2-5：D129 / D130 / D131 / D133 / D140 一次出典・BGA照合と仕様整理

対象5枚（いずれも D帯 3人以上用職業・コストなし・印刷0点・場に残る）について、Lookout Games 2016年改訂版公式ルール、Agricola Revised Edition Unofficial Compendium v4.1、BGA Wiki（`agricola.cloudfree.jp`）、および BGA バグ報告・フォーラムを照合した。**D131 のみ既存登録語彙で近似なく表現可能なため `bga_checked` へ昇格し、残り4枚（D129 / D130 / D133 / D140）は未解決論点または未登録語彙・エンジン基盤不足（V01/V02/V03/V05）のため `needs_resolution` を維持（fail-closed）**した。

### 1. D131 職人技術奨励者（Craftsmanship Promoter）— **`bga_checked` へ昇格**

- **確定仕様**：
  - プレイ時即時（`on_play`）：石材1を獲得する（`gain_resource(good="stone", amount=1)`）。
  - 常時効果（`passive`）：「小さい進歩」アクションを行うとき、サプライボード下段の大きい進歩5種（`clay_oven` / `stone_oven` / `joinery` / `pottery` / `basketry`）のいずれかを通常コストを支払って建設できる。
- **語彙適合**：既存登録語彙 `on_play` + `gain_resource` および `passive` + `other(kind="allow_major_via_minor", improvements=["clay_oven", "stone_oven", "joinery", "pottery", "basketry"])`（`D026` 大工の敷地と同型）で近似なく表現可能。
- **根拠**：
  - 公式2016年改訂版ルールブック（`Rules_Agricola-RE_EN.pdf`）：基本大進歩10枚はサプライボード上段5枚（かまど2・かまど3・調理場4・調理場5・井戸）と下段5枚（レンガ窯・石窯・家具製作所・製陶所・カゴ製作所）に配置される。
  - Unofficial Compendium v4.1：D131 本文および D030（職人地区：下段大進歩3/4/5枚で2/5/8点）の枚数一致。
  - BGA バグ報告 `#103994`（`https://br.boardgamearena.com/bug?id=103994`）：井戸（`well`）は上段であり D131 の対象外であることを明記。
  - BGA バグ報告 `#73640`（`https://br.boardgamearena.com/bug?id=73640`、開発者 Acerbic 2022-10-17）：D131 は「Minor Improvement アクション」にのみ適用され、「小さい進歩を1枚プレイする（play a minor improvement）」効果（例：装備品揃え B131）には適用されないと確定。

### 2. D129 材木の名手（Lumber Virtuoso）— **`needs_resolution` 維持**

- **確定した意味論**：
  - 任意発動（`optional: true`, `decision_owner: "owner"`）、各収穫につき最大1回。
  - ストックに木材が5以上ある収穫において、木材がちょうど5になるまで余剰木材を捨て（ちょうど5個で収穫に入った場合は0個捨てて発動可：Compendium v4.1）、通常コストを支払って「厩の建設」または「木の部屋の建設」の**いずれか一方のみ**を実行できる（両方は不可：BGA バグ報告 `#162615` 開発者 alexwjb 2026-08-02 修正）。
  - 収穫中の手番外イベントであるため、自分の手番中のみ反応する厩トリガー（例：厩の並木 A074）は発火しない（BGA フォーラム `t=51060`）。
- **残る未解決論点・語彙ブロッカー（fail-closed）**：
  - **収穫内サブフェイズの厳密なタイミング**：
    - 案A：`harvest_start`（畑フェイズ開始前。Compendium v4.1 の「enter the harvest with exactly 5 wood」と整合）。
    - 案B：収穫中の任意時点または畑フェイズ後（畑から木材を得るカードとの順序に影響）。
    - 公式ルール・BGA 開発者回答による明示的確定が未取得のため保留。
  - **家の材質制約**：「木の部屋の建設」が標準ルールどおり木の家在住時に限られるかの BGA 明示確認が未取得。
  - **語彙・基盤不足**：`discard_down_to(wood, 5)` 操作、および収穫中の排他選択アクション付与（V01/V05）が未登録・未実装。

### 3. D130 日曜大工（Recreational Carpenter）— **`needs_resolution` 維持**

- **確定した意味論**：
  - 任意発動（`optional: true`, `decision_owner: "owner"`）、各ラウンドの労働フェイズ終了時（`after_work_phase`）。
  - 当該ラウンドの労働フェイズ中にアクションスペース「集会所（`meeting_place`）」を使用しなかった場合、人物を配置せずに通常の「部屋の建設」アクション（現在の家の材質に応じた通常コストを支払い）を行える。
  - アーチ道（D051）の人物移動で日曜大工をプレイしたラウンドは発火しない（BGA バグ報告 `#196177`・BGA Wiki 注記：労働フェイズ終了→帰宅フェイズの境界）。
- **残る未解決論点・語彙ブロッカー（fail-closed）**：
  - **語彙・基盤不足**：ラウンド履歴の否定述語（今ラウンド `meeting_place` 未使用、V02 `game_history_constraint` 案）および `after_work_phase` での人物非配置アクション付与窓（V05 `grant_action(without_person=true)` 案）・複数プレイヤー同時保有時の解決順が未登録・未実装。
  - **フェイズ境界**：アーチ道（D051）との正確なフェイズ境界契約。

### 4. D133 ビール露店経営者（Beer Tent Operator）— **`needs_resolution` 維持**

- **確定した意味論**：
  - 任意発動（`optional: true`, `decision_owner: "owner"`）、各収穫の食料供給フェイズ中に最大1回（`once_per_harvest`：改訂版の「use this card」定型表現で、ビール樽 A062 や工芸大進歩、石の彫刻家 E153 と同様）。
  - 木材1＋小麦1を支払い、ボーナス1点＋食料2を得る（食料が足りている場合でもボーナス点目的で任意使用可）。
- **残る未解決論点・語彙ブロッカー（fail-closed）**：
  - **語彙・基盤不足**：食料供給フェイズ変換トリガー（V01 `harvest_feeding_start` 案）、`once_per_harvest` 頻度管理、および資源＋ボーナス点同時出力の給餌フェイズ任意選択窓が未登録・未実装。

### 5. D140 大口たたき（Loudmouth）— **`needs_resolution` 維持**

- **確定した意味論**：
  - 強制発動（`optional: false`, `decision_owner: "none"`）、常時有効、`frequency: "every_use"`、BGA 弱禁止（weak banlist）。
  - 累積スペースから建設資材（`wood`/`clay`/`reed`/`stone`、食料・小麦・野菜は含まない）を合計4つ以上取るか、家畜（`sheep`/`boar`/`cattle`）を合計4頭以上取るたび、追加で食料1を得る。
  - 旧仕様 JSON にあった非標準語彙（`on_take_from_accumulation` / `per_use` / `snapshot: "after_event"` / 二重発火し得る2効果分割）を撤去し、語彙整備まで `effects: null` の fail-closed に整理した。
- **残る未解決論点・語彙ブロッカー（fail-closed）**：
  - **語彙・基盤不足**：V01 `after_take_from_accumulation`（`snapshot: "before_event"`）およびカテゴリ合算取得数述語（V02/V03）が未登録・未実装。
  - **エッジケース**：
      - 案A：1回の累積スペース取得で建設資材4以上かつ家畜4以上が同時に成立した場合（他カードで累積スペースへ品物が置かれた稀少ケース）、1回のみ食料1（単一OR条件）。
      - 案B：条件別に2回発火（食料2）。
      - また、人物配置を伴わないカード効果による累積スペース取得が対象に含まれるかも含め、V01/V02/V03 基盤設計時に確定する。

## 2026-12-14 Lane-C Batch C4-3：`E002`・`E021`・`E030`・`E047`・`E054` の出典検証と仕様整理

対象5枚（いずれも未着手の `needs_resolution`、Rust・`docs/card-catalog-ae-audit.csv` は変更なし）について、Agricola: Revised Edition (2016) の一次・準一次資料（Lookout 公式ルール・公式付録、Unofficial Compendium v4.1、BGA wiki、BGA フォーラム／バグ報告）を照合し、仕様JSON（`data/bga-card-specs/{ID}.json`）とテスト契約（`data/bga-card-tests/{ID}.json`）を更新した。`E002`・`E021` はルール意味論・既存語彙ともに欠落なく確定できたため `bga_checked` へ昇格し、`E030`・`E047`・`E054` はコストや基本仕様を確定しつつ語彙／エンジン未整備の論点を分離して `needs_resolution` を維持した（fail-closed）。

### `bga_checked` へ昇格したカード（2枚）

1. **E002 改築資材（Renovation Materials）— `bga_checked` 昇格**
   - **確定内容**：プレイコストは固定で **レンガ3・葦1**（台帳の `cost=unknown` は wiki 表記 `3 レンガ, 1_葦` の機械抽出失敗によるもので、代替コストではない）。前提は木の家（`house_is: wood`）、印刷得点0。プレイ時に改築用の建築資材を支払わず即座にレンガの家へ改築し、左隣の手札へ渡す（`left_neighbor_hand`）。部屋数にかかわらず改築費は免除され、支払うのは本カードのプレイコスト（レンガ3・葦1）のみ。
   - **語彙充足**：`play.cost`（固定資源）＋`house_is`＋`on_play`＋`renovate(to: clay, free_building_resources: true)`＋`left_neighbor_hand` のすべてが `docs/bga-card-effect-vocabulary.md` の既存語彙で表現可能。
   - **出典**：BGA wiki (`https://agricola.cloudfree.jp/?p=2751`)、Unofficial Compendium v4.1 (`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`)。

2. **E021 羊皮の絨毯（Sheep Rug）— `bga_checked` 昇格**
   - **確定内容**：プレイコストは **羊1** のみ（追加資材コストなし。`D009` と同じく `play.cost: null` + `play.cost_expr(kind: animal, sheep: 1)`、`alternative_cost_notes: null` で表現）。前提は羊4以上（`animal_count_at_least` へ正規化。公式付録 p.3 の前提判定順に従いコスト支払い前に羊4を満たせばよく、支払い後は羊3が残る）、印刷得点1。常時効果として、他プレイヤーの人物が置かれている「子供が欲しい」系アクションスペースを使用できる（自分の人物が置かれている場合は不可。`A026` と同一の `ignore_occupation` 語彙）。
   - **語彙充足**：V08 `cost_expr(kind: animal)`（`D009` で `bga_checked` 実績あり）・`animal_count_at_least`・`passive`・`ignore_occupation(space: wish_for_children, occupied_by_others: true)`（`A026` と同一）ですべて表現可能。
   - **出典**：BGA wiki (`https://agricola.cloudfree.jp/?p=2732`)、Unofficial Compendium v4.1、Lookout 公式付録 p.3 (`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`)、BGA フォーラム `t=38971` (`https://forum.boardgamearena.com/viewtopic.php?t=38971`)・バグ報告 `#140636` (`https://et.boardgamearena.com/bug?id=140636`)。

### `needs_resolution` を維持したカード（3枚）

3. **E030 子供のおもちゃ（Child's Toy）— コスト確定・語彙不足により `needs_resolution` 維持**
   - **確定したルール意味論**：印刷プレイコストは **木材1 または レンガ1** の選択コスト（`cost_expr: one_of(wood:1, clay:1)`、別の基本コストは存在しないため `alternative_cost_notes: null`）。前提は「ちょうど大人2人」（新生児を除く大人人数が2人であることを要求するため、同ラウンドに増員した直後の大人2＋新生児1でもプレイ可能、大人3人では不可）。印刷得点2。各収穫の給餌フェイズにおいて、自分の新生児1人あたりの必要食料が1ではなく2になる。
   - **残ブロッカー（語彙・エンジン未登録）**：
     1. 前提 `family_exactly(count: 2, adults_only: true)`（新生児除外の大人人数判定）が `docs/bga-card-effect-vocabulary.md` 未登録（V02 `family_size_compare` にも `adults_only` なし）。
     2. `effects[0].trigger: harvest_feeding` が正式表未登録（V01 案では `harvest_feeding_start`）。
     3. `effects[0].steps[0]` の `newborn_food_requirement`（V11 案 `modify_feeding_requirement` 相当）が未登録。
   - **出典**：BGA wiki (`https://agricola.cloudfree.jp/?p=2723`)、Unofficial Compendium v4.1。

4. **E047 樹液採取器（Syrup Tap）— コスト確定・語彙／V09基盤不足により `needs_resolution` 維持**
   - **確定したルール意味論**：印刷プレイコストは固定で **木材1・石材1**（台帳 `cost=unknown` は wiki の `+` 表記によるもので代替コストではない。`play.cost` へ反映し `alternative_cost_notes: null`）。前提なし、印刷得点1。アクションスペースから木材を1個以上得るたびに、次のラウンドのラウンドスペースに食料1を置き、そのラウンド開始時に回収する。同一ラウンドに複数回木材アクションスペースを使った場合は複数個が積まれ、次ラウンド開始時に全量を回収する（`effects[1]` を `take_all_goods_from_round_space` へ修正）。ラウンド14で発動した場合はラウンド15が存在しないため配置しない（V09 `overflow: discard`）。
   - **残ブロッカー（語彙・エンジン未登録）**：
     1. `effects[0].trigger: after_wood_gain` が `docs/bga-card-effect-vocabulary.md` 未登録であり、「アクションスペースから木材を1以上得た」ことを表す正式述語もない（既存の `resource_at_least(wood, 1)` はストック残高の近似であり不正確）。
     2. `on_play` 以外のトリガーからの `place_on_round_spaces`（同ラウンド複数積載・ラウンド14超過破棄を含む V09 基盤）が未整備。
   - **出典**：BGA wiki (`https://agricola.cloudfree.jp/?p=2706`)、Unofficial Compendium v4.1。

5. **E054 密輸品（Contraband）— 基本意味論整理・語彙不足と1件の細部未確定により `needs_resolution` 維持**
   - **確定したルール意味論**：コストは食料1、前提なし、印刷得点0。本カードを出した**後**に（自身は対象外）小進歩を出すか大進歩を建設するたび、任意でその進歩の**印刷コスト**に含まれる種類の建築資材（木・レンガ・葦・石のみ。食料・穀物・野菜・家畜は対象外）を1個追加支払いして食料3を得られる。1回の進歩プレイ／建設につき最大1個のみ追加支払い可。印刷コストに建築資材を含まない進歩（無料・食料のみ等）では発動できない。大進歩も対象であるため、旧仕様の誤った `improvement_played_from_hand` 条件を削除し、`frequency: every_use`・`duration: permanent` に整えた。
   - **残ブロッカー（語彙未登録・細部候補）**：
     1. **V02 述語不足**：大小進歩の双方（自身を除く）を対象にし、印刷コストに建築資材が含まれるかを判定する `improvement_matches` が未整備。
     2. **V04 動的選択コスト不足**：対象進歩の印刷コストに含まれる建築資材種別の集合から所有者が1種を選んで追加支払いする表現がなく、現行仕様の `wood: 1` は近似のまま。
     3. **未確定の細部（かまど返却による調理場建設）**：かまどを返却して調理場を建設した場合に、調理場の印刷コスト（レンガ4または5）を参照してレンガ1の追加支払いが可能かについて、公式FAQ・BGA実機ログの一次裏付けが未取得。
        - 案A（印刷コスト文言どおり可）：調理場のカード記載コストにレンガが含まれるため、かまど返却経路でもレンガ1追加支払いで食料3を得られる。
        - 案B（代替支払い時は不可）：返却経路ではレンガコストを支払っていないため対象外。
   - **出典**：BGA wiki (`https://agricola.cloudfree.jp/?p=2699`)、Unofficial Compendium v4.1、BGA バグ報告 `#168281` (`https://br.boardgamearena.com/bug?id=168281`)、BGA フォーラム `t=39634` (`https://sv.boardgamearena.com/forum/viewtopic.php?t=39634`)。

## 2026-12-14 Lane-C Batch C2-2：`needs_resolution` 5枚（C131・C145・C149・C165・D001）の一次出典調査・仕様/テスト整合記録

対象5枚（`C131` 個人教師、`C145` 森林評論家、`C149` 資材再生業者、`C165` 獲物捕り、`D001` ジグザグ鍬）について、Agricola: Revised Edition (2016) の一次/準一次出典（Unofficial Compendium v4.1・PlayAgricola・BGA wiki・BGA フォーラム／バグ報告）を再照合し、既存仕様JSON・テストJSONの誤転記を修正した。5枚ともコア語彙（`docs/bga-card-effect-vocabulary.md`）またはエンジン基盤が未整備であるため、フェイルクローズ原則に従い全5枚 `review.status: "needs_resolution"` を維持する。

### 1. カード別の調査結果・修正点・残ブロッカー

1. **C131 個人教師（Private Teacher）— `needs_resolution` 維持（仕様/テスト誤記修正）**
   - **確定したルール意味論**：3〜4人戦適格、コストなし、前提なし、0点。いずれかの「授業（Lessons）」アクションスペース（基本・3+/4人用を含む）が誰かの人物で占有されている状態で自分が「小麦の種（Grain Seeds）」を使うたび、**任意**で**職業コスト食料1**を支払って手札から職業1枚を出せる。この効果で出した職業が「小麦の種」使用時効果を持つ場合、その効果も即座に発動する（Compendium v4.1、BGA フォーラム `p=119236` の Field Watchman 事例と一致）。
   - **仕様/テスト修正**：旧 `C131.json` と `data/bga-card-tests/C131.json` が「無料（`play_occupation_from_hand_free`）」「強制（`optional: false`）」「`trigger: passive`」と誤記していた点を、食料1コスト・任意（`optional: true`）・`after_worker_space`（`every_use`）へ修正し、授業未占有時の不発ケースと新規プレイ職業の即時発火ケースを追加した。
   - **残る語彙・エンジン論点**：
     - 複数の授業スペースを対象とする「いずれかの授業スペースが占有済み」述語がコア語彙に未登録。
     - 固定1食料コストでの職業プレイ＋新規プレイ職業の同一アクション即時発火の語彙・発火順序基盤が未整備。なお BGA バグ報告 `#136771`（情報待ち・未解決）では「小麦取得前に個人教師の職業プレイを尋ねられる」挙動が報告されており、小麦取得と職業プレイの解決順（(A) プレイヤー任意順 vs (B) BGA 実機どおり職業プレイ先行）は実装時に BGA 優先方針と照合して確定する。

2. **C145 森林評論家（Forest Reviewer）— `needs_resolution` 維持（参照・テスト補強）**
   - **確定したルール意味論**：3〜4人戦適格、コストなし、前提なし、0点。いずれかのプレイヤー（所有者自身を含む）が、「小さな森（Grove）」または「森林（Forest）」のうち**未占有だった一方**の累積スペースを使用した際、**もう一方が占有済み**であれば、所有者は葦1を得る（Compendium v4.1、BGA wiki `?p=2944` で一致）。占有無視カード等で既に占有済みのマスを再使用した場合は対象外。
   - **仕様/テスト修正**：Compendium v4.1 を参照へ追加し、所有者自身による発火ケース（`C145-owner-uses-grove-while-forest-occupied`）および既占有マス再使用時の不発ケース（`C145-already-occupied-no-trigger`）を追加した。
   - **残る語彙・エンジン論点**：V03 提案の対スペース関係述語 `other_of_pair([grove, forest])` および配置前未占有判定がコア語彙・エンジンに未実装。

3. **C149 資材再生業者（Resource Recycler）— `needs_resolution` 維持（仕様/テスト誤記修正）**
   - **確定したルール意味論**：4人戦適格、コストなし、前提なし、0点。他のプレイヤーが石の家に改築するたび（**木の家から石の家への直接改築も含む**：Compendium v4.1）、所有者がレンガの家に住んでいれば、**任意**で食料2を支払い、**建築資材コストなし**でレンガの部屋1を建設できる（通常の部屋建設の隣接空きマス規則に従う）。他者のレンガ家への改築や所有者自身の改築では発動しない。
   - **仕様/テスト修正**：旧 `C149.json` の誤記 `discount: {reed: 1, clay: 1}`（正しくは建築資材不要の無料レンガ部屋）および `duration: "instant"`（正しくは `"permanent"`）を修正し、述語を V02 案の `renovation_target_is(house="stone")` に揃えた。テストへ木→石直接改築の発火ケースとレンガ改築時の不発ケースを追加した。
   - **残る語彙・エンジン論点**：他プレイヤー改築を監視する `after_renovation` + `other_player_only` + `renovation_target_is`（V01/V02 案）および、他プレイヤーの手番中に所有者が食料2支払い＋隣接マス選択を行う手番外 `PendingDecision`（V05/B5 案）が未実装。

4. **C165 獲物捕り（Game Catcher）— `needs_resolution` 維持（BGA 一次証跡・テスト補強）**
   - **確定したルール意味論**：4人戦適格、コストなし（印刷コスト）、前提なし、0点。このカードをプレイしたとき、**通常の職業プレイコストに加えて**、残りの収穫数（R4/7/9/11/13/14 の未完了収穫数；R1〜R4 労働フェイズは 6、R14 労働フェイズは 1）と同じ数の食料を支払い、即座に牛1と猪1を得る。BGA バグ報告 `#200695`（開発者 `alexwjb` 2026-01-31「Not a bug」）により、残り2収穫＋授業コスト1食料で計3食料を支払う実機挙動が確認された。Compendium v4.1 により、強制プレイ（例：`A003` ペーパーナイフ）で追加食料を払えない場合はプレイできずゲームから除外される。
   - **仕様/テスト修正**：`effects: null` は語彙運用ルール5に従い維持し、BGA バグ報告 `#200695` を参照追加、残り2収穫（＋職業コスト1食料＝計3食料）・R1（6食料）・食料不足拒否の契約テストを追加した。
   - **残る語彙・エンジン論点**：`remaining_harvests` は V02 提案段階でありコア効果式に未登録。また V08 節のとおり台帳 `cost: none` との兼ね合いで `play.cost_expr` は保留されており、通常職業コスト＋動的追加コストのプレイ可否ゲートおよび強制プレイ時除外処理が未実装。

5. **D001 ジグザグ鍬（Zigzag Harrow）— `needs_resolution` 維持（任意性修正・幾何エッジケース記録）**
   - **確定したルール意味論**：2〜4人戦適格、コスト木1、前提「L字型の畑3」、0点、使用後は自分の前に置かず左隣の手札へ渡す（`left_neighbor_hand`）。プレイ時、**任意**で（`"You can immediately plow 1 field"`／「耕せる」）ジグザグ型（テトリスの S/Z テトロミノ、回転・反転含む4種）を完成させるように畑1を耕せる（Compendium v4.1・PlayAgricola `id=9936`・BGA wiki `?p=2920`）。
   - **仕様/テスト修正**：旧 `D001.json` の `optional: false` / `decision_owner: "none"` を `optional: true` / `decision_owner: "owner"` へ修正し、テストの座標を明示化するとともに耕作辞退ケース（`D001-declined-plow`）を追加した。
   - **残る語彙・幾何論点**：
     - V11 提案の農場幾何述語（Lトロミノ前提・S/Zテトロミノ完成制約）がコア語彙に未登録（`play.prerequisites` は `raw_text` 維持）。
     - **未検証エッジケース（畑4枚以上の部分集合 vs 孤立判定）**：既に4枚以上の畑がある場合に、他の畑と隣接する部分集合としてのL字3マス／ジグザグ4マスを認めるか（選択肢 A：部分集合としてL字・S/Zを含めば可 / 選択肢 B：連結成分全体が厳密にL字・S/Zである必要あり）について、Compendium v4.1 の補足文全文および BGA バグ報告 `#169917`（報告者取り下げで開発者説明なし）から一次確定できなかったため、推測せず未解決として保持する。

### 2. 出典一覧
- Lookout Games 公式ルールブック／付録（2016年改訂版）：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf` / `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
- Unofficial Compendium v4.1：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
- BGA wiki：`https://agricola.cloudfree.jp/?p=2958`（C131）、`?p=2944`（C145）、`?p=2940`（C149）、`?p=2924`（C165）、`?p=2920`（D001）
- PlayAgricola：`http://playagricola.com/Agricola/Cards/index.php?id=9936`（D001）
- BGA フォーラム／バグ報告：
  - C131 フォーラム（`p=119236`）：`https://fi.boardgamearena.com/forum/viewtopic.php?p=119236`
  - C131 バグ報告（`#136771`）：`https://br.boardgamearena.com/bug?id=136771`
  - C165 バグ報告（`#200695`、開発者 `alexwjb` 回答）：`https://gl.boardgamearena.com/bug?id=200695`
  - D001 バグ報告（`#169917`）：`https://zh.boardgamearena.com/bug?id=169917`

## 2026-12-14 Lane-C Batch C4-4: E063 / E064 / E075 / E112 の一次出典調査と仕様整理

対象：`E063` 鉄窯（Iron Oven）、`E064` 簡易窯（Simple Oven）、`E075` 石斧（Stone Axe）、`E112` 穀物泥棒（Grain Thief）。Rust コードおよび `docs/card-catalog-ae-audit.csv` は変更しない。

### 判定サマリー

| カード | 判定 | 確定した意味論 | 残存ブロッカー（`needs_resolution` 維持理由） |
|---|---|---|---|
| `E063` 鉄窯 | `needs_resolution` 維持 | コスト石3・2点・前提なし・パン焼き進歩。プレイ時に任意で即時「パンを焼く」アクション可。各「パンを焼く」アクションで最大1回、小麦1→食料6に変換可能（他のパン焼き進歩と併用可・置換ではない）。 | **V04 語彙・エンジン基盤**: 小進歩のパン焼き枠（`modify_cooking_or_baking` / `max_uses_per_action=1` / `BakeAllocation` への小進歩スロット登録・パン焼き進歩タグ）が確定コア語彙・エンジン未整備（旧 spec の誤記由来だった `V01/V05` タグは除去）。 |
| `E064` 簡易窯 | `needs_resolution` 維持 | コストレンガ2・1点・前提なし・パン焼き進歩。プレイ時に任意で即時「パンを焼く」アクション可。各「パンを焼く」アクションで最大1回、小麦1→食料3に変換可能（他のパン焼き進歩と併用可・置換ではない）。 | **V04 語彙・エンジン基盤**: `E063` と同一（旧 spec の誤記由来だった `V01/V05` タグは除去）。 |
| `E075` 石斧 | **`bga_checked` へ昇格** | コスト **木1＋レンガ1（AND）**・前提 職業2・1点。木材累積スペース（`forest`/`copse`/`grove`）使用後、任意で石1を一般供給へ戻し追加で木3を得る（`after_worker_space` + `worker_space_used` + `exchange`）。 | なし（確定コア語彙で過不足なく表現可能。E帯の人数適格 `unknown` は `docs/bga-card-eligibility.md` の全E帯共通方針に従う。台帳 CSV の `cost=unknown` 列は本 PR の編集対象外）。 |
| `E112` 穀物泥棒 | `needs_resolution` 維持 | 職業・追加コストなし・前提なし・0点。各収穫の畑フェイズで、収穫する**各小麦畑ごと**に独立して「小麦を畑に残し、代わりに一般供給から小麦1を得る」かを選択可能。野菜畑には非適用。`E073` 大鎌とは同一畑で併用不可。 | (1) **V11 語彙・エンジン基盤**: 畑単位の収穫置換操作（`gain_grain_without_removing_from_field`）と畑フェイズ選択フックが未整備。(2) **副次トリガー相互作用**: 本効果で畑から取り除かなかった小麦畑が「小麦畑を収穫した」系トリガー（例：`A064` 大麦製粉機）に数えられるか（下記候補）。 |

### 個別論点・候補と典拠

1. **`E063` 鉄窯 / `E064` 簡易窯**
   - **修正した旧仕様の誤り**：旧 `E063.json` / `E064.json` は `trigger: "before_bake_bread"`, `optional: false`, `"instead of normal conversion"` としており、他のパン焼き進歩を置換する強制効果に見えていた（これにより誤って `V01/V05` に分類されていた）。
   - **確定内容**：公式2016改訂版付録 p.2（Major Improvements / Bake Bread）および Unofficial Compendium v4.1・BGA wiki（`?p=2690` / `?p=2689`）により、両カードは基本セットのレンガ窯（Clay Oven）と同型の「パン焼き進歩（1回のパン焼きアクションにつき最大1小麦を変換）」であり、他のパン焼き進歩（かまど・調理場・レンガ窯・石窯等）と同一の「パンを焼く」アクション内で併用できる。プレイ時の即時「パンを焼く」アクションでも所有する全パン焼き進歩を利用できる。
   - **残存課題**：小進歩を `BakeAllocation` の独立スロット（上限1回）および「パン焼き進歩」カテゴリ（`E062` 発酵生地・`E067` 穀物袋・`C137` 炭焼き等が参照）として登録する V04 語彙・エンジン基盤。

2. **`E075` 石斧**
   - **コスト表記の確定**：BGA wiki（`?p=2678`）の `1 木, 1_レンガ` は、旧仕様ではカンマ＋アンダースコア混在のため OR 費用候補・基本コスト不明と誤認されていた。しかし Unofficial Compendium v4.1 は明確に `Cost 1W+1C.`（木1＋レンガ1の固定 AND コスト）と記載しており、同 wiki 上の他 E 帯カード（`E053` ボアスピア `1 木, 1_石`＝木1＋石1、`E002` 改築資材 `3 レンガ, 1_葦`＝レンガ3＋葦1）と同一の AND 表記（OR は `E030` のように `/` を使用）であることが確認できた。
   - **語彙適合**：`after_worker_space` + `worker_space_used(spaces: ["forest", "copse", "grove"])` + 任意 `exchange(stone: 1 -> wood: 3)` は、`bga_checked` 済みの `A015` 大工の手斧・`A164` 柴刈りと完全に同一の確定コア語彙で表現可能。よって `bga_checked` へ昇格した。

3. **`E112` 穀物泥棒**
   - **畑単位の粒度確定**：BGA バグ報告 `#100442`（開発者確認・修正済み）および Compendium v4.1 により、収穫の畑フェイズに複数の小麦畑がある場合、各小麦畑について個別に適用有無を選べる（例：3畑のうち2畑に適用し、残り1畑は通常収穫する）ことが確定。あわせて `data/bga-card-tests/E112.json` の野菜畑ケースで通常収穫量が誤って `2` になっていた箇所を `1`（2個植えられた畑から1個収穫し1個残る）へ修正した。
   - **`E073` 大鎌との相互作用（確定）**：BGA バグ報告 `#119328` により、大鎌（1畑の全作物を収穫する置換効果）と穀物泥棒は同一畑では併用できず、別の小麦畑に適用する。
   - **未確定の相互作用（候補記録）**：穀物泥棒で小麦を畑に残して一般供給から1小麦を得た場合、その畑が「小麦畑を収穫した」ことを参照する他カード（例：`A064` 大麦製粉機）に計上されるか。
     - **候補 A（非計上・置換解釈）**：英語テキストが「収穫する代わりに（instead）」述べる置換効果であり、畑から小麦を実際に収穫していないため計上しない（BGA UI 文言も `"choose grain fields not to harvest"`）。
     - **候補 B（計上・みなし収穫解釈）**：畑フェイズの収穫対象になった小麦畑ごとに1小麦を得ているため、畑数ベースのトリガーには計上する。
     - 一次裁定・BGA 実測コードの直接確認が未取得のため、V11 語彙導入・実装時に BGA 挙動を確認して確定する。

### 典拠一覧

- Lookout Games 公式付録（2016年改訂版・英語）p.2（Major Improvements / Bake Bread）：`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
- Agricola Revised Edition Unofficial Compendium v4.1（E063 / E064 / E075 / E112）：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
- BGA アグリコラカード情報 wiki：
  - `E063`: `https://agricola.cloudfree.jp/?p=2690`
  - `E064`: `https://agricola.cloudfree.jp/?p=2689`
  - `E075`: `https://agricola.cloudfree.jp/?p=2678`
  - `E112`: `https://agricola.cloudfree.jp/?p=2641`
  - 英語一覧：`https://agricola.cloudfree.jp/cardlist_en/`
- BGA バグ報告（E112）：
  - `#100442`（畑単位の複数選択と供給獲得）：`https://br.boardgamearena.com/bug?id=100442`
  - `#119328`（E073 大鎌との同一畑非併用）：`https://et.boardgamearena.com/bug?id=119328`

## 2026-12-14 Lane-C Batch C3-4：`D162`〜`D166` 一次出典照合・仕様整理

対象5枚（`D162` レンガ焼き・`D163` 旅する壁職人・`D164` ペット育成人・`D165` 猪追い・`D166` 厩の乳搾り、いずれも 4人戦専用職業 `2: no, 3: no, 4: yes`、コストなし、前提なし、印刷0点）について、2016年改訂版 Lookout 公式付録・Unofficial Compendium v4.1・BGA wiki・BGA ヘルプ/バグ報告を照合した。出典間の食い違いは0件。フェイルクローズ方針に従い、既存語彙で近似なく表現できる `D164` のみ `bga_checked` へ昇格し、残り4枚は `needs_resolution` を維持して確定済みルール解釈と未整備の語彙・エンジン基盤／細部論点を分離記録した。

| ID | カード名 | 判定 | 確定したルール解釈（要点） | 残ブロッカー / 未確定論点 |
|---|---|---|---|---|
| `D162` | レンガ焼き（Clay Firer） | `needs_resolution` 維持 | プレイ時即時レンガ2。以後いつでもレンガ2→石1またはレンガ3→石2に変換可（回数制限なし・連続適用可）。 | **V10**（`anytime` フリーアクション受付窓・取消境界・再演ハッシュ）＋ **V04**（`multi_rate_exchange`）未実装。 |
| `D163` | 旅する壁職人（Journeyman Bricklayer） | `needs_resolution` 維持 | プレイ時即時石2。他プレイヤーが石の家に改築するか石の部屋を建設するたび石1（自分の改築・建設やレンガ改築では不発）。 | **V01/V02**（他プレイヤーの `after_renovation`＋`renovation_target_is: stone` / `after_room_construction`＋`house_is: stone`）未実装。**細部論点**: 他者が1アクションで石の部屋を2部屋以上建設した場合の付与単位（案A: 部屋ごと＝改訂版標準文言 "builds a stone room" 準拠・有力 / 案B: アクションごと＝1回のみ、BGA実機挙動未確認）。 |
| `D164` | ペット育成人（Pet Grower） | **`bga_checked` 昇格** | 家畜累積スペース（`sheep_market` / `pig_market` / `cattle_market`）使用・収容解決後（`after_event`）に自宅内家畜が0頭（`no_animals_in_home`）なら羊1を得る（空の累積スペース使用も有効）。 | なし（語彙 `after_worker_space` + `worker_space_used` + `no_animals_in_home` + `gain_resource` で完全表現可能。なお `src/cards/band_d.rs` に実装ありだが、`data/bga-card-base-ledger.csv` の `implementation_status` 同期は別PRで実施）。参考：BGA Bug `#122453`（Animal Tamer 併用時の挙動報告）は開発者回答なしの自動クローズにつき弱い傍証とし、公式文言どおり自宅内（全室含む）に家畜がいれば不発とする。 |
| `D165` | 猪追い（Pig Stalker） | `needs_resolution` 維持 | 家畜累積スペース使用時、その直上または直下のアクションスペースの少なくとも一方を自分の人物が占有していれば猪1（`boar`）を追加獲得（上下両方占有でも最大1頭・他者占有は無効）。BGA 4+ weak banlist 掲載を確認。 | **V03**（`adjacent_vertical_spaces`）および2次元アクションボード隣接トポロジ未実装。**盤面配置論点**: 物理2016ボードとBGA盤面でラウンドスペースの上下隣接関係が異なる可能性（`B120` 掃除屋と同構造）があり、2026-12-04 の BGA 優先方針に基づき BGA 4人戦盤面の上下隣接テーブルを正式定義する必要がある。 |
| `D166` | 厩の乳搾り（Stable Milker） | `needs_resolution` 維持 | 同一自分の手番中に厩を2棟以上建設するたび牛1（`cattle`）を追加獲得（3〜4棟建てても1頭のみ、別手番に1棟ずつは不発、通常アクション＋カード効果の合算を含む）。 | **V01**（`on_turn_end` / 1手番1回上限）＋ **V02**（`stables_built_this_turn` 手番累積カウンタ）未実装。既存の `after_stable_built` + `stables_built_on_own_turn` のみでは同一手番内の複数イベント合算と2棟目・3棟目の二重発火防止を近似なしに表現できないため `needs_resolution` 維持。 |

### 参照出典（`D162`〜`D166`）

- Lookout Games 2016年改訂版 公式ルールブック／付録：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf` / `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
- Consul Dirigens デッキ人数適格規則：`https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf`
- Agricola Revised Edition Unofficial Compendium v4.1：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA アグリコラカード情報 wiki：`https://agricola.cloudfree.jp/?p=2759`（D162）、`?p=2758`（D163）、`?p=2757`（D164）、`?p=2756`（D165）、`?p=2755`（D166）
- BGA ヘルプ（4+ weak banlist）：`https://en.doc.boardgamearena.com/Gamehelpagricola`
- BGA バグ報告（補助参考）：`https://en.boardgamearena.com/bug?id=115259`（D162）、`https://es.boardgamearena.com/bug?id=122453`（D164・自動クローズ）

## 2026-12-14 Lane-C Batch C2-9（E116 / E157 / E158 / E163 / E165）

一次出典（Lookout Games 2016年改訂版公式ルールブック／公式付録、Unofficial Agricola (Revised Edition) Compendium v4.1）および BGA Wiki 台帳（`data/bga-card-base-ledger.csv`）を照合し、未着手 `needs_resolution` 5枚（`E116`・`E157`・`E158`・`E163`・`E165`）のルール解釈を確定・整理した。いずれも `docs/bga-card-effect-vocabulary.md` の 2026-12-04 追補（V01〜V03 提案語彙・エンジン未実装）に依存するため、フェイルクローズ方針に従い全5枚とも `review.status: "needs_resolution"` を維持し、確定済み仕様と残る語彙・エンジン不足を分離した。

### 共通出典
- Lookout Games Official Rules (2016 Revised Edition): https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
- Lookout Games Official Appendix (2016 Revised Edition): https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
- Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
- BGA Wiki 各カードページ: `E116` (`?p=2637`) / `E157` (`?p=2596`) / `E158` (`?p=2595`) / `E163` (`?p=2590`) / `E165` (`?p=2588`)

### カード別の確定結果と残課題（全5枚 `needs_resolution` 維持）

- **E116 もみの木切り（Fir Cutter）**：
  - **確定仕様**：プレイ時即座に食料1。以後、自分のそのラウンドにおける 1/2/3/4/5 番目の人物で家畜累積スペース（羊市場・猪市場・牛市場、公式付録 p.4）を使用した後にそれぞれ木 1/1/2/2/3 を得る（序数はラウンドごとにリセット）。BGA Wiki と Compendium v4.1 は完全一致。
  - **仕様・テスト整理**：`effects[1-5]` の条件を V02 `worker_placement_ordinal` (`scope: "owner"`)・V03 `worker_space_used(space: "any_animal_accumulation")` に揃え、テスト契約 `E116.json` のスペース名を標準ID（`sheep_market` / `boar_market` / `cattle_market` / `forest`）に正規化し 2・4 番目人物ケースを追加。
  - **残ブロッカー**：V02 `worker_placement_ordinal`（1〜5番目）および V03 `any_animal_accumulation` のエンジン未登録・未実装。

- **E157 使用権利人（Usufructuary）**：
  - **確定仕様**：プレイ前提条件はない。自分の1枚目の職業として出した場合のみ、すでに場に出ている他の職業（全プレイヤー合計、自身を除く）1枚につき食料1を即座に得る（最大7食料）。2枚目以降の職業として出すことも合法だが食料は0。BGA Wiki と Compendium v4.1 は完全一致。
  - **仕様・テスト整理**：`effects[0].snapshot` を `after_event` → `before_event` に修正し（場に出る前の自職業数 0 判定と自身除外を整合）、カウント源を V02 `all_occupations_in_play_excluding_this` に揃えた。テスト契約 `E157.json` に他職業0枚境界ケースを追加。
  - **残ブロッカー**：V02 `all_occupations_in_play_excluding_this` カウント源および `on_play` における `before_event` の `occupation_count(n=0)` 評価のエンジン未実装。

- **E158 石材保管人（Stone Custodian）**：
  - **確定仕様**：各労働フェイズの終了時、石材が1個以上置かれている公開済み石材累積スペース1か所につき食料1を得る（石の総個数ではなくスペース数）。なお旧 `unresolved_fields` にあった「2人戦1か所・3–4人戦2か所」の記述は誤りであり、2016年改訂版公式ルール p.2–3 の通り西の石切り場（ステージ2）と東の石切り場（ステージ4）は1〜4人戦すべてでラウンドカードとして登場するため、公開状況に応じて 0/1/2 か所となる。BGA Wiki と Compendium v4.1 は完全一致。
  - **仕様・テスト整理**：`unresolved_fields` と `notes` の人数依存誤記を訂正し、テスト契約 `E158.json` に「1スペースに石3個でも食料1」の境界ケースを追加。
  - **残ブロッカー**：V02/V03 `stone_accumulation_spaces_with_stone`（`any_stone_accumulation` + `accumulation_resource_count`）のエンジン未実装。

- **E163 女パトロン（Patroness）**：
  - **確定仕様**：このカードを出した後で自分が職業を出すたびに、建築資材（木・レンガ・葦・石、公式ルール p.2）から好きな1つを得る。E163 自身・E163 より前に出した職業・他プレイヤーの職業では発動しない。BGA Wiki と Compendium v4.1 は完全一致（補足：BGA バグ報告 `#158035` https://br.boardgamearena.com/bug?id=158035 は E097 との1手番2職業同時プレイ時の挙動報告だが開発者回答なしのため傍証扱い）。
  - **仕様・テスト整理**：テスト契約 `E163.json` に自身プレイ（`E163-self-play`）および他プレイヤー職業プレイ（`E163-other-player`）の非発火ケースを追加。
  - **残ブロッカー**：V02 述語 `occupation_played_from_hand(after_this_card=true)` および `after_occupation` 内の所有者4択選択チャネルのエンジン未実装。

- **E165 熟練猟師（Master Huntsman）**：
  - **確定仕様**：このカードを出したとき、および自分が大きい進歩を建設するたびに猪1を得る。大きい進歩は市場ボードから建設するものであり（公式付録 p.3）、大進歩スペース・改築併用（House Redevelopment）・カード効果付与のどの合法経路でも発動する（小進歩では不発）。BGA Wiki と Compendium v4.1 は完全一致。
  - **仕様/テスト整理**：旧 `E165.json` は `improvement_played_from_hand(via_major_or_minor_action=true)` を誤用していたが、Issue #390（2026-12-12 決定）により同述語は市場からの大進歩購入を除外する定義であるため、V02 述語 `improvement_matches(kind="major")` へ修正した。テスト契約 `E165.json` に改築経由の大進歩建設ケース（`E165-major-via-renovation`）を追加。
  - **残ブロッカー**: V02 述語 `improvement_matches(kind="major")` のエンジン未登録・未実装。

  ## 2026-12-13 Lane-C Batch C1-2: B帯 `needs_resolution` 5枚（B056 / B124 / B129 / B131 / B137）の一次出典検証・語彙ブロッカー整理

対象5枚はいずれもルール解釈自体は一次出典・BGA 開発者回答・2026-12-04 の BGA 優先方針で確定できたが、`docs/bga-card-effect-vocabulary.md` の現行確定語彙およびエンジン基盤が未整備であるため、フェイルクローズ原則に従い全5枚とも `review.status: "needs_resolution"` を維持し、確定済み仕様と残存語彙ブロッカーを分離記録した（`AGENTS.md` §6 に従いカード原文の転記は行わない）。

### B056 小川（Brook、小進歩）
- **確定した解釈**: 前提条件は「自分の人物1人が漁にいること」。標準メインボードで「漁」の上部にある4つのアクションスペース＝**ラウンド1のアクションスペースカード、森林、粘土採掘場、葦原**のいずれかを使うたび、強制で食料1を追加獲得する。BGA フォーラムでも印刷版と同じ文面が確認でき、出典間の食い違いはない。
- **残存ブロッカー（`needs_resolution` 維持）**: V03 語彙・基盤不足。ゲームごとにシャッフルされるラウンド1のアクションスペースカードを盤面位置（`round_slot_space(slot=1)`）で参照する語彙・エンジン対応が未整備。
- **出典**:
  - Lookout 公式ルールブック p.2（メインボード配置）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B056 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA フォーラム（`p=234758`）: https://hu.boardgamearena.com/forum/viewtopic.php?p=234758
  - BGA アグリコラカード情報 wiki（B056）: https://agricola.cloudfree.jp/?p=3201

### B124 整地人（Trimmer、職業）
- **確定した解釈**:
  - **発動対象**: 柵で新たな農場スペースを1マス以上囲って牧場を作った（または広げた）直後に石材2を得る。既存牧場の内部仕切り（分割）、畑の耕作、部屋や厩の建設では発動しない（BGA バグ報告 `#149263`・`#157946` で開発者確認済み）。
  - **出典間の差異と確定方針**: Unofficial Compendium v4.1（英語版）には回数上限の記載がない一方、BGA アグリコラカード情報 wiki（`?p=3133`）および台帳は**「各労働フェイズに1回まで（once per work phase）」**の上限を記載している。2026-12-04 のプロジェクト方針（出典同士が食い違う場合は BGA 優先）に基づき、**各労働フェイズ1回まで**を確定解釈とする（一次出典による確定ではなくプロジェクト方針による確定として区別して記録）。
- **残存ブロッカー（当時）**: V01 語彙・基盤不足。`frequency: "once_per_work_phase"` は当時 `docs/bga-card-effect-vocabulary.md` の V01 提案段階であり、現行確定語彙・エンジンで未実装だった。
- **解消（2026-12-28）**: `frequency: "once_per_work_phase"` を確定語彙に昇格し、`src/card_events/conditions.rs` と `src/card_events/resolve/build_and_card_hooks.rs` で労働フェイズ1回の上限を記録・検証する実装を追加。`B124.json` は `bga_checked`/`tested`、台帳は `bga_checked`/`tested` へ昇格。
- **出典**:
  - BGA アグリコラカード情報 wiki（B124）: https://agricola.cloudfree.jp/?p=3133
  - Agricola Revised Edition Unofficial Compendium v4.1（B124 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#149263`（開発者回答）: https://gl.boardgamearena.com/bug?id=149263
  - BGA バグ報告 `#157946`: https://en.boardgamearena.com/bug?id=157946

### B129 隣り合わせた人（Seatmate、職業）
- **確定した解釈**: ラウンドスペース13に置かれたアクションスペースカード（ステージ5の「耕作」または「急ぐ子供欲しい」のうち13番目に配られた方）について、自分の**すぐ左隣または右隣のプレイヤー**の人物（1人以上、両隣同時も可）が占有していても使用できる。4人戦で対面に座るプレイヤーの人物、および自分自身の人物による占有は免除されない。3人戦では他プレイヤー2名とも隣接プレイヤーとなる。
- **残存ブロッカー（`needs_resolution` 維持）**: V03 + V05 語彙・基盤不足。シャッフル結果に依存する `round_slot_space(slot=13)` 参照（V03）と、隣接プレイヤー限定で占有を無視する `ignore_occupation(occupied_by_scope="neighbors_only")`（V05）が現行確定語彙・エンジンで未整備。
- **出典**:
  - Lookout 公式ルールブック p.2, p.6（ステージ5・ラウンドスペース12–13）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B129 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（B129）: https://agricola.cloudfree.jp/?p=3128

### B131 装備品揃え（Equipper、職業）
- **確定した解釈**：木材の累積スペース（森林・雑木林・林）を使うたび、その直後に任意で手札から小さい進歩を1枚プレイできる（通常の前提条件・コストは支払う）。Compendium v4.1 の裁定および BGA バグ報告 `#73640` での開発者回答がいずれも一致しており、**この効果は「小さい進歩（Minor Improvement）」アクションではない**。したがって、「小さい進歩」アクションを要求する効果（例：D131 職人技術奨励者の `allow_major_via_minor` や、進歩アクション辞退トリガー `after_improvement_declined`）とは連鎖しない（通常の小進歩配置トリガーは対象）。
- **残存ブロッカー（`needs_resolution` 維持）**：語彙・基盤不足。現行の `docs/bga-card-effect-vocabulary.md` には `grant_action(action: "minor_improvement")` しかなく、アクション扱いを伴わない小進歩プレイ（`counts_as_minor_improvement_action: false` 相当）を区別する語彙・エンジン契約が未整備。
- **出典**：
  - Lookout 公式付録 p.4（The Card Text：引用符付きアクション名との区別）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（B131 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#73640`（開発者回答）: https://br.boardgamearena.com/bug?id=73640
  - BGA アグリコラカード情報 wiki（B131）: https://agricola.cloudfree.jp/?p=3126

### B137 卸売業者（Wholesaler、職業）
- **確定した解釈**：プレイ時にカード上へ野菜1・猪1・石材1・牛1を（積載順のない集合として）置く。ラウンドスペース8〜11に公開される4種のアクションスペースカード（野菜の種→野菜、猪市場→猪、西の石切場→石、牛市場→牛）を使うたび、公開後であればラウンド14等を含む任意のラウンドで、対応する品物をカード上から1回限り受け取る（家畜の収容・調理・返却は通常ルールに従う）。2026-12-04 記録を再確認し、後半ラウンド使用・2回目不発のテスト契約を補完した。
- **残存ブロッカー（`needs_resolution` 維持）**：V07 語彙・基盤不足。現行確定語彙の `stack_goods_on_card` / `take_top_good_from_card` は LIFO スタック前提であり、順序のないカード上保管と指定品物の個別取り出し（V07 `add_to_card_storage` / `take_from_card_storage`）が未整備。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（B137 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA バグ報告 `#72146`: https://br.boardgamearena.com/bug?id=72146
  - BGA アグリコラカード情報 wiki（B137）: https://agricola.cloudfree.jp/?p=3120

#### 2026-12-29 B137 石切場の訂正（#4317 / #3866）

上記2件の「西の石切場」を「東の石切場」に訂正する。台帳の card_text が指定するラウンドスペース8〜11はステージ3・4に当たる。[Lookout 公式付録 p.7](https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=7) では西はステージ2、東はステージ4。西を使っても石はカード上に残り、東を使うと蓄積分に加えてその石を1回だけ得る。上記の非公式資料は公式裁定として扱わない。

## Lane-C Batch C2-4（D110 / D114 / D115 / D121 / D124）仕様調査・裁定記録（2026-12-14）

対象5枚（いずれも D デッキ職業・コストなし・前提なし・0点・2/3/4人適格）について、2016年改訂版 Lookout 公式ルール、Unofficial Compendium v4.1、BGA カード情報 Wiki、および BGA バグ報告を照合し、確定したルール意味論と未解決の語彙・エンジン制約／ルール論点を分離した。

### サマリー

| ID | カード名 | `review.status` | ルール意味論 | 残存ブロッカー |
|---|---|---|---|---|
| `D110` | 養魚家 / Fish Farmer | **`bga_checked`** | **確定**（漁の累積食料 `==1` → 葦原、`==2` → 粘土坑、`>=3` → 森林の排他3分岐。印刷版「Grove」は「Forest」の誤植） | なし（既登録語彙 `after_worker_space` / `worker_space_used` / `accumulation_at_least` / `accumulation_at_most` / `gain_resource` の3要素分割で正確に表現可能） |
| `D114` | 種商人 / Seed Trader | `needs_resolution` | **確定**（プレイ時に小麦2＋野菜2をカード上へ配置。いつでも小麦1＝食料2、野菜1＝食料3で購入可。未購入品は最終得点に含めない） | V10（`anytime` フリーアクション受付窓・最終収穫後の得点前窓含む）＋ V07（カード上在庫の非スタック購入） |
| `D115` | 飼い葉の栽培人 / Fodder Planter | `needs_resolution` | **確定**（各収穫の繁殖フェイズで、収容して実際に得た家畜の子1頭につき任意で空畑1に通常種まき。収容不可で廃棄された子は対象外） | V01（`harvest_breeding_phase` トリガー）＋ V02（`baby_animals_gained` 収容済み新生児数）＋ 畑数上限付き `grant_action(sow)` |
| `D121` | 左官 / Clay Plasterer | `needs_resolution` | **確定**（レンガ家改築の基本コストを部屋数によらずレンガ1＋葦1に固定上書き、レンガ部屋建設を1部屋レンガ3＋葦2に固定上書き。他の基本コスト上書きとは併用不可、相対割引・置換とは併用可） | V04（`discount_cost` の `cost_override`・基本コスト上書き間の `non_stacking_with`・相対割引／置換との適用順序） |
| `D124` | 密使 / Emissary | `needs_resolution` | **一部未確定**（いつでも品物1をカード上へ返却不可で置き石材1を得る。同種品物の重複配置は不可。食料は品物に含む。**家畜・石材の可否は未確定**） | ルール未確定（対象品物集合：案A vs 案B）＋ V10（`anytime` 受付窓）＋ V07（`add_to_card_storage` の `unique_types: true` / `irretrievable: true`） |

### カード別の根拠・論点

1. **`D110` 養魚家 / Fish Farmer（`bga_checked` へ昇格）**
   - **誤植修正（Errata）**：Compendium v4.1 は英語印刷版の `"Grove"` を `"Forest"` の誤植として明記しており、BGA 実装および日本語 Wiki（`森林`）と一致する。
   - **排他分岐の確定**：従来の仕様JSONは「葦原1+ / 粘土坑2+ / 森林3+」と累積解釈していたが、BGA バグ報告 `#91989`（開発者 Tisaac が `Not a bug` 判定）・`#133717` および BGA Wiki（`?p=2811`）により、**漁がちょうど1飯のときのみ葦原、ちょうど2飯のときのみ粘土坑、3飯以上のときのみ森林**が `+2食料` となる排他分岐と確定した（漁が先に取られて0飯の場合はいずれも不発）。
   - **語彙適合**：`effects[]` を `order: 0, 1, 2` の3要素に分け、既登録の `accumulation_at_least` と `accumulation_at_most`（`snapshot: "before_event"`）で `== 1` / `== 2` / `>= 3` を近似なしで記述できるため `bga_checked` とした。

2. **`D114` 種商人 / Seed Trader（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2807`）により、プレイ時に一般ストックから小麦2・野菜2をカード上に置き、いつでも小麦1を食料2・野菜1を食料3で自分のストックへ購入できる。公式ルール（2016）の一般原則どおり、畑カードではないカード上に残った農作物は最終得点に含めない。
   - **残存ブロッカー**：V10 `anytime` フリーアクション受付窓（BGA `#55375` で指摘された最終収穫後の得点前タイミングを含む）および V07 非スタック型カード上在庫の購入語彙が未確定のため `effects: null`・`needs_resolution` を維持する。

3. **`D115` 飼い葉の栽培人 / Fodder Planter（`needs_resolution` 維持）**
   - **確定事項**：公式ルール（2016 Rules p.9 繁殖フェイズ）・Compendium v4.1・BGA バグ報告 `#56462`（Tisaac 確認・Acerbic 2023-09-26 修正済み）により、**収容できず廃棄された家畜の子は「得た」に含まれず、種まき回数を増やさない**。また旧仕様JSONの `harvest_start` / `once_per_game` / `must_pay_cost: false` は誤りであり、正しくは**各収穫の繁殖フェイズ（`once_per_harvest`）**に、収容できた新生児1頭につき任意で空畑1に通常ルール（手元ストックから種1消費）で種まきできる。
   - **残存ブロッカー**：V01 `harvest_breeding_phase`・V02 `baby_animals_gained`・上限畑数付き `grant_action(sow)` が未確定のため `effects: null`・`needs_resolution` を維持する。

4. **`D121` 左官 / Clay Plasterer（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2800`）により、レンガ家への改築コストは部屋数によらず固定で `レンガ1＋葦1`、レンガ部屋の建設コストは1部屋あたり `レンガ3＋葦2` に上書きされる。
   - **他カードとの併用規則**：
     - **基本コスト上書き同士は併用不可**：`D015` レンガの柱（`Clay Supports`：レンガ2＋木1＋葦1）等の基本コスト置換カードとは同じ部屋に対して併用できず、複数部屋建設時は部屋ごとにいずれかを選ぶ（Play-Agricola / Compendium 裁定）。
     - **相対割引・置換とは併用可**：BGA バグ報告 `#51354`（Tisaac / vincentt 修正済み）で `C122` レンガ貼り（`Bricklayer`：改築-1レンガ、部屋-2レンガ）との併用（改築 `葦1`、部屋 `レンガ1＋葦2`）、BGA `#53451`（Tisaac 修正済み）で `B145` 柴集め（`Brushwood Collector`：必要葦1〜2を木1で代用）との併用（部屋 `レンガ3＋木1`）が確定している。
   - **残存ブロッカー**：V04 `discount_cost` の `cost_override` / `non_stacking_with` / 相対割引・置換との適用順がコア語彙・エンジン未確定のため `effects: null`・`needs_resolution` を維持する（旧JSONの `brick` 表記は Issue #423 に従い `clay` へ正規化）。

5. **`D124` 密使 / Emissary（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2797`）・BGA バグ報告 `#165015`（alexwjb 2026-03-04 修正済み）により、いつでもストックから品物1をこのカード上へ置き石材1を得られる。カード上の品物は回収不可かつ得点外で、**同種品物の重複配置は不可**、**食料も品物として扱う**。
   - **未確定論点（対象品物集合）**：
     - **案A（公式付録の「ストック（personal supply）」厳密解釈）**：個人ストックに置かれる7種（`wood` / `clay` / `reed` / `stone` / `grain` / `vegetable` / `food`）のみを対象とし、農場上の家畜（`sheep` / `boar` / `cattle`）は除外する（根拠：Compendium の `"a good from your supply"` および 2016 公式ルールにおける personal supply vs farmyard の区別）。
     - **案B（家畜含む10種解釈）**：BGA Wiki（`?p=2797`）解説欄の「羊や小麦も大量に手に入れやすくGood」との記述どおり、BGA 実機が家畜も対象に含めている可能性。BGA 実機画面または開発者言及の直接一次確認が未取得のため、案A・案Bの両案を保持し fail-closed とする。
   - **残存ブロッカー**：上記ルール未確定に加え、V10 `anytime` 受付窓および V07 `add_to_card_storage(unique_types: true, irretrievable: true)` が未確定のため `effects: null`・`needs_resolution` を維持する。

### 参照出典（Lane-C Batch C2-4）

- **Lookout Games 公式ルールブック（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（p.9 繁殖フェイズの収容条件、得点計算におけるカード上農作物の扱い）
- **Agricola Revised Edition Unofficial Compendium v4.1**：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`（`D110` / `D114` / `D115` / `D121` / `D124`）
- **BGA アグリコラカード情報 Wiki**：`https://agricola.cloudfree.jp/?p=2811`（D110）、`https://agricola.cloudfree.jp/?p=2807`（D114）、`https://agricola.cloudfree.jp/?p=2806`（D115）、`https://agricola.cloudfree.jp/?p=2800`（D121）、`https://agricola.cloudfree.jp/?p=2797`（D124）
- **BGA バグ報告**：
  - `#91989`（D110・Not a bug・Tisaac）：`https://en.boardgamearena.com/bug?id=91989`
  - `#133717`（D110・排他分岐）：`https://et.boardgamearena.com/bug?id=133717`
  - `#55375`（D114・最終収穫後 `anytime` 窓）：`https://br.boardgamearena.com/bug?id=55375`
  - `#56462`（D115・未収容新生児除外・Fixed・Acerbic）：`https://en.boardgamearena.com/bug?id=56462`
  - `#51354`（D121 + C122 併用・Fixed・Tisaac/vincentt）：`https://fr.boardgamearena.com/bug?id=51354`
  - `#53451`（D121 + B145 併用・Fixed・Tisaac）：`https://en.boardgamearena.com/bug?id=53451`
  - `#165015`（D124 重複品物禁止・Fixed・alexwjb）：`https://zh.boardgamearena.com/bug?id=165015`
## 2026-12-14 Lane-C Batch C3-5：`needs_resolution` 5枚（D168 / E027 / E060 / E109 / E123）の一次出典再照合

対象5枚について、Lookout 2016年改訂版公式ルール・付録、Agricola Revised Edition Unofficial Compendium v4.1、BGA向け第三者Wiki（台帳URL）、および BGA バグ報告・フォーラム開発者投稿を照合した。5枚すべて**規則意味論は確定**したが、いずれも現行 `docs/bga-card-effect-vocabulary.md` の未実装語彙案（V01 / V02 / V04 / V05 / V07 / V10）に依存するため、フェイルクローズ方針に従い全5枚とも `review.status: "needs_resolution"` を維持し、確定済み意味論と残存語彙・基盤ブロッカーを分離記録した。

### 1. カード別の確認結果と残存ブロッカー

1. **D168 家畜の世話人（Stockman）** — `needs_resolution` 維持（残存：V02）
   - **確定した規則意味論**：本カードを出した後、2/3/4棟目の厩を建てた際に即座に牛1・猪1・羊1をそれぞれ得る。遡及適用はなく、同一手番に複数棟の厩を建てた場合も該当する各序数で発動する。得た家畜は通常どおり収容・調理・破棄が必要（Official Rules p.8）。
   - **未確定の小エッジケース（候補記録）**：`C054`（露店）等で建設済み厩を返却したあとに再度厩を建てた場合、「2/3/4棟目」を農場上の現在厩数で数える（案A）か、ゲーム通算の建設序数で数える（案B）かは Compendium v4.1・BGA Wiki に明示がない。実装時に BGA 挙動を確認するか、既定方針（農場上の到達棟数）を確定する。
   - **残存ブロッカー**：V02 `stable_ordinal_built`（同一手番複数建設時の逐次発火を含む）の語彙・エンジン未実装。
   - **出典**：Compendium v4.1、BGA Wiki (`?p=2753`)、Official Rules PDF p.8。なお BGA bug `#74417`（自動クローズ・開発者回答なし）は弱い傍証扱い。

2. **E027 貯金箱（Piggy Bank）** — `needs_resolution` 維持（残存：V07 + V10 + V05）
   - **確定した規則意味論**：各労働フェイズ終了時に、所有者の個人ストックから食料1を不可逆でカード上へ移せる。いつでもカード上から厳密に食料6を破棄することで、人物を置かずに供給上の大進歩1枚を無料で建設できる。BGA bug `#150643`（2026-07-31 開発者 `alexwjb` 修正済み）により、カード上に7個以上の食料がある状態で発動しても破棄するのは厳密に6個だけであり、余剰（1個以上）はカード上に残ることが確定した（したがって条件を満たせば複数回発動可能）。
   - **残存ブロッカー**：V07（個人ストックからの不可逆保管 `add_to_card_storage`・厳密6個消費 `take_from_card_storage`・`card_food_at_least`）、V10（`anytime` フリーアクション受付窓）、V05（人物配置なし無料大進歩建設）。
   - **出典**：Compendium v4.1、BGA Wiki (`?p=2726`)、BGA bug `#150643`（`https://en.boardgamearena.com/bug?id=150643`）。

3. **E060 軍手（Working Gloves）** — `needs_resolution` 維持（残存：V01 + V04）
   - **確定した規則意味論**：プレイ時に即座に食料1を得る。以後、職業コストを支払うたびに任意で建築資材（木・レンガ・葦・石のいずれか）1つを食料2までの代わりとして支払える。「食料2まで」のため、職業コストが食料1のみの場合でも建築資材1で代用できる（差額の食料返還はなし）。1回の職業プレイにつき代用できるのは建築資材1つまで（例：コスト食料3なら建築資材1＋食料1）。既存テスト契約 `E060-cost-sub` にあった算術誤り（コスト3に対し2代用で `food_spent: 0` と誤記）を `food_spent: 1` に修正し、1食料代用ケースを追加した。
   - **残存ブロッカー**：V01（`before_pay_occupation_cost` トリガー）、V04（比率付き `substitute_cost` およびプレイヤー支払い選択計画API）。
   - **出典**：Compendium v4.1、BGA Wiki (`?p=2693`)、BGA フォーラム開発者投稿 `t=48901`（`https://forum.boardgamearena.com/viewtopic.php?t=48901`）。

4. **E109 編みひも作り（Braid Maker）** — `needs_resolution` 維持（残存：V01 + V04）
   - **確定した規則意味論**：各収穫中に1回限り、葦1を食料2に交換できる（工房系と同じ各収穫1回変換窓。BGA bug `#110323`・2024-01-12 開発者 `Huang-Yuxiao` 修正済みにより、建築資材を食料へ変換するカードとして `E144` 等を誘発する扱いも確認済み）。また、大進歩「かご製作所（Basketmaker's Workshop、通常コスト葦2＋石2、Official Appendix p.2）」を「小さい進歩」アクションでも建設でき、コストは葦1＋石1に上書きされる。この軽減コストは大進歩アクション・小進歩アクションの両方に適用される。
   - **残存ブロッカー**：V01（収穫中1回変換トリガーおよび `once_per_harvest` 頻度制御）、V04（`allow_major_via_minor` の `cost_override` と大進歩アクション側への同時適用）。
   - **出典**：Compendium v4.1、BGA Wiki (`?p=2644`)、BGA bug `#110323`（`https://en.boardgamearena.com/bug?id=110323`）、Official Appendix PDF p.2。

5. **E123 資材ためこみ屋（Resource Hoarder）** — `needs_resolution` 維持（残存：V07 + V04）
   - **確定した規則意味論**：プレイ時に一般供給から下から「石・レンガ・石・葦・木・レンガ」の順で6個の建築資材をカード上に重ねる。部屋建設・大小進歩のプレイ／建設・改築の支払い時に、上から順であれば1個だけでなく**一度に複数の品物を連続して使用できる**（既存 `E123.json` の `review.notes` / `unresolved_fields` にあった「最上位1個」という誤記を修正し、`on_play` 積載ステップを明示追加した）。下段の資材だけを上段を飛ばして使うことは不可。カード上の資材は個人ストック扱いではなく、割引カードとの併用は可能（BGA bug `#110169` で確認）。
   - **残存ブロッカー**：V07（カード上順序付きスタックの連続ポップ `take_from_card_storage`）、V04（支払い計画APIへの統合）。
   - **出典**：Compendium v4.1、BGA Wiki (`?p=2630`)、BGA bug `#110169`（`https://en.boardgamearena.com/bug?id=110169`）、BGA フォーラム開発者投稿 `t=48901`.

## 2026-12-14 Lane-C Batch C3-6：E帯 `needs_resolution` 5枚（E125 / E128 / E130 / E134 / E150）の一次出典照合と fail-closed 整理

対象5枚（`E125`・`E128`・`E130`・`E134`・`E150`）について、2016年改訂版 Lookout 公式ルールブック／付録、Agricola Revised Edition Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki（台帳 URL）、および BGA バグ報告・開発者裁定を照合した。全5枚とも既存仕様・テストの誤記を修正しつつ、語彙・エンジン基盤の未整備または未確認境界条件が残るため `review.status: "needs_resolution"` を fail-closed で維持した。

1. **E125 遅れてきた旅人（Delayed Wayfarer）— `needs_resolution` 維持（仕様・テスト誤記修正）**
   - **確定した意味論**：プレイ時に好きな建築資材1（木・レンガ・葦・石、公式付録 §5）を即時獲得する。さらに**このカードを出したラウンド限り**、全プレイヤーが全人物を配置し終えた後（労働フェイズ末尾・帰宅フェイズ前）に、任意で個人ストックに残っている人物1人を空きアクションスペースへ配置できる（既に家族5人でストック残0の場合は不可。一時配置人物は帰宅フェイズで個人ストックへ戻る）。
   - **修正した誤記**：旧仕様JSONの `trigger: "round_end"`・`frequency: "once_per_round"`・`optional: false` および「各ラウンド」という注記を、`after_work_phase`・`once_per_play`・`optional: true`（プレイしたラウンド限り）へ修正し、テスト契約へ次ラウンド非発火・ストック残0ケースを追加。
   - **残るブロッカー（語彙・基盤・境界）**：V05/V09 相当の一時ストック人物配置および「プレイしたラウンド限定の労働フェイズ末尾」トリガーが語彙・エンジン未定義。複数プレイヤーが労働フェイズ末尾の追加配置効果（例: E010・他プレイヤーの E125）を持つ場合の解決順（スタートプレイヤー順か手番順か）も未規定。
   - **出典**：Compendium v4.1、BGA wiki (`?p=2628`)、公式ルール PDF (p.3/p.7)、公式付録 PDF (§5)、BGA フォーラム (`t=48901`)。

2. **E128 馬具屋（Saddler）— `needs_resolution` 維持（語彙正規化・テスト拡充）**
   - **確定した意味論**：所有者が大きい進歩を建設するたび（かまど返却による調理場への改良を含む、公式付録 §3–§4；小進歩プレイや他プレイヤー建設は対象外）、任意で食料1を支払い通常隣接規則に従って畑1を耕せる。BGA バグ報告 `#101078` でも大進歩建設での発火挙動が言及されている。
   - **修正した誤記**：非標準の `trigger: "on_build_major_improvement"`・`cost_food`・`duration: "instant"` を、標準構造 `after_improvement` + V02 `improvement_matches(kind: "major")` + `spend_resource(food: 1)` / `plow_field(amount: 1)`・`frequency: "every_use"`・`duration: "permanent"` へ整理し、テスト契約に小進歩非発火・食料不足・任意辞退を追加。
   - **残るブロッカー（語彙・基盤）**：大進歩建設のみを選別する V02 述語 `improvement_matches(kind: "major")` が語彙正本・エンジンに未実装（`E165` 熟練猟師と同系のゲート）。
   - **出典**：Compendium v4.1、BGA wiki (`?p=2625`)、公式付録 PDF (§3–§4)、BGA バグ報告 (`#101078`)。

3. **E130 やり手（Overachiever）— `needs_resolution` 維持（タイミング確定・正規スペースID化）**
   - **確定した意味論**：「基本の子供がほしい（Basic Wish for Children）」「急ぎの子供がほしい（Urgent Wish for Children）」使用時、追加で大きい進歩または小さい進歩1つを任意の資源1軽減で建設／プレイできる。発動タイミングは **BGA バグ報告 `#188362` の開発者・出版社裁定（`alexwjb`, 2026-07-31）** により「人物をスペースに置いた直後、家族増員および『基本の子供がほしい』自身の小進歩アクションより前（`before_worker_space`）」と確定（Compendium v4.1 の `Each time you use` 一般規則とも一致）。
   - **修正した誤記**：日本語スペース名 `"子供がほしい"` と `on_action_space_used` / `after_event` を、正規ID `["basic_wish_for_children", "urgent_wish_for_children"]` と `before_worker_space` / `before_event`・`frequency: "every_use"`・`duration: "permanent"` へ修正。
   - **残るブロッカー（語彙・基盤・未確認選択肢）**：
     - 語彙・基盤：V04 `discount_cost` 拡張（任意資源1軽減）と付与大小進歩アクションの結合操作が未定義。
     - 軽減対象資源の範囲（未確認選択肢）：(A) 公式付録 §5 の `resources` 定義どおり「建築資材4種＋農作物2種（小麦・野菜）」（食料・家畜は除外）、(B) BGA 日本語訳「資材」に沿い「建築資材4種のみ」。2026-12-04 方針に従い BGA 実機挙動の確認待ちとして fail-closed 維持。
   - **出典**：Compendium v4.1、BGA wiki (`?p=2623`)、公式付録 PDF (§5–§6)、BGA バグ報告 (`#188362`, `#112336`)。

4. **E144 セールスマン（Wares Salesman）— 出典確定・裁定記録**
   - **確定した意味論**：(あなたを含む)いずれかのプレイヤーが建築資材を食料に変換する効果を持つカードを出すか建設するたびに、その建築資材ちょうど1つと葦1を得る。変換対象が複数資源種のときは所有者が1種を選ぶ。BGA bug `#168281`（2026-07 開発者裁定：Not a bug）により、変換カードが複数の建築資材を対象とする場合、資材を選択するのはカードの所有者であることが確認されている。この効果は、27枚のBGA qualifying cards一覧（agricola.cloudfree.jp/?p=2609）に該当するカードがプレイ・建設されたトリガーで発動する。
   - **確認済み一次資料**: BGA公式バグ報告 `#168281` 開発者裁定、BGAカードウィキ（?p=2609、27枚一覧）、印刷カード本文（`data/bga-card-base-ledger.csv` E144行の台帳転記）。
   - **裁定の要点**: 変換対象が複数資源種のとき所有者が1種を選択することは一次資料で確定。
   - **残存ブロッカー（語彙・基盤境界）**: エンジン実装の選択メカニズム（`choice_when_multiple` 動作）は別タスクで対応。本作業は語彙・裁定の記録に限定。
   - **出典**: BGA bug `#168281`（`https://en.boardgamearena.com/bug?id=168281`）、BGA card wiki (`?p=2609`)、Agricola Revised Edition Unofficial Compendium v4.1、印刷カード本文


5. **E134 総合農家（Omnifarmer）— `needs_resolution` 維持（得点テスト誤記・発動窓修正）**
   - **確定した意味論**：各収穫において、畑フェイズの収穫作物（小麦・野菜）1個または繁殖フェイズの新生家畜（羊・猪・牛）1頭の合計最大1個を、**返却不可（irretrievable）** でカード上に置ける（カード上の品物は他の用途や通常得点に使えない；収穫外の繁殖は対象外、BGA `#112699`）。ゲーム中1回限り任意時点（`anytime`）で、カード上の異なる2/3/4/5種類をボーナス3/5/7/9点へ交換できる。
   - **修正した誤記**：(a) `data/bga-card-tests/E134.json` の `E134-scoring` が3種で `points_delta: 7` となっていた誤記を **5点** へ修正（4種=7点のケースも追加）、(b) `effects[1].trigger` が `end_scoring` 限定になっていた誤記を `anytime`（ゲーム中1回）へ修正。
   - **残るブロッカー（語彙・基盤・境界）**：
     - 語彙・基盤：V07 返却不可カード保管＋収穫内（畑／繁殖フェイズ跨ぎ）合計1個排他、および V10 `anytime` フリーアクション受付窓が未定義。
     - 境界論点：繁殖フェイズで農場に収容枠がない場合の新生家畜を直接カードへ置けるか。BGA バグ報告 `#156603` では「破棄された家畜は誕生していないため総合農家で使えない」旨が言及されており、通常繁殖で誕生・収容可能な個体に限られる可能性が高い（エンジン実装時に最終確認）。
   - **出典**：Compendium v4.1、BGA wiki (`?p=2619`)、BGA バグ報告 (`#112699`, `#156603`)。

6. **E150 石打ち（Rock Beater）— `needs_resolution` 維持（意味論・境界整理）**
   - **確定した意味論**：(1) 石材と別の建築資材（木・レンガ・葦）の両方を与えるアクションスペース（4人戦の「資材市場（Resource Market）」等；石材のみの「西／東の採石場」は対象外）を、**他プレイヤー**に占有されていても使用できる（自分自身の人物が占有中の場合は不可；BGA `#122906` でも資材市場での適用を確認）。(2) 石の部屋を建設する際、1部屋ごとに石材コストが2軽減される（公式付録 §6 の通常コスト 石5＋葦2 → 石3＋葦2）。
   - **残るブロッカー（語彙・基盤・未確認選択肢）**：
     - 語彙・基盤：動的スペース選択付きの `ignore_occupation`（V03/V05）および `discount_cost` の `scope: "stone_room"`（V04）が未定義のため、運用ルール5に従い `effects: null` を維持。
     - 対象スペースの境界（未確認選択肢）：(A) 盤面印刷の資材市場等のみ対象、(B) カード由来のアクションスペース（例: `E081` 錬金術師の研究室のように条件次第で石材＋別建築資材を与え得るスペース）も対象に含めるか。一次出典未確認のため fail-closed 維持。
   - **出典**：Compendium v4.1、BGA wiki (`?p=2603`)、公式付録 PDF (§5–§6)、BGA バグ報告 (`#122906`)。

## 2026-12-14 Lane-C Batch C4-1 一次出典調査・仕様確定記録（B007 / B069 / C060 / C111 / C139）

対象5枚（`B007`・`B069`・`C060`・`C111`・`C139`）について、2016年改訂版 Lookout 公式ルールブック PDF・公式付録 PDF・Unofficial Compendium v4.1・BGA アグリコラカード情報 wiki を一次出典優先順で照合し、仕様JSON・テスト契約を更新した（Rust `.rs` および `docs/card-catalog-ae-audit.csv` は本 PR で変更しない）。

### 1. `bga_checked` へ昇格（1枚）

- **B007 賃金（Wage）**（`partial` → `bga_checked`、`unresolved_fields: []`）
  - **確定したルール意味論**：コストなし・前提なし・印刷0点。プレイ時に即座に食料2を得て、さらに「大きい進歩ボードの下段にあった大きい進歩」を所有している1枚につき食料1を得る。プレイ後は自分の前に置かず左隣のプレイヤーの手札へ渡す（`post_play.destination: "left_neighbor_hand"`）。
  - **下段5種の確定根拠（一次出典）**：2016年改訂版 Lookout 公式ルールブック PDF（`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`）p.2「Components → 1 supply board for the major improvements」のボード図版により、大きい進歩ボード（2段×5列＝全10枚）の構成は以下のとおり確定した。
    - **上段（5枚）**：かまど（レンガ2）、かまど（レンガ3）、調理場（レンガ4）、調理場（レンガ5）、井戸（Well）
    - **下段（5枚）**：**レンガ窯（Clay Oven）、石窯（Stone Oven）、家具製作所（Joinery）、製陶所（Pottery）、カゴ製作所（Basketmaker's Workshop）**
  - 傍証として `D030 職人地区` のボーナス閾値が「下段の大進歩 3/4/5 枚以上で 2/5/8 点」であり、基本ゲームで下段が5枚存在することとも整合する。
  - **語彙適合**：`on_play`・`gain_resource`・`per`・`count`・`major_improvement_bottom_row`・`left_neighbor_hand` はいずれも `docs/bga-card-effect-vocabulary.md` の既存語彙で近似なく表現可能であるため `bga_checked` へ昇格した（`scripts/build_bga_card_specs.py` と `data/bga-card-specs/B007.json` を同期済み）。
  - **Rust 反映（#1968）**：下段の分類は両窯を含むこの5種を1か所に定義し、B007の食料・D030の得点・対応する進歩アクションの範囲判定で共用する。B007の左隣への受け渡しは既存処理のまま。

### 2. ルール意味論確定・語彙／基盤未整備のため `needs_resolution` 維持（4枚・fail-closed）

1. **B069 陶工市（Potters Market）**（`needs_resolution` 維持）
   - **確定したルール意味論**：コスト木2・前提なし・印刷1点・`played_area` 残留。いつでも（回数制限なし）レンガ3と食料2を支払って、次の2つのラウンドスペース（ラウンド14上限、R13発動時はR14のみ1個）に野菜1ずつを置き、各ラウンド開始時にカードが置いた全野菜を得る（複数回発動時は同一ラウンドスペースへ重複積載）。出典：Compendium v4.1・BGA wiki（`?p=3188`）・公式ルールブック PDF p.9–10。
   - **残存ブロッカー（V10）**：`anytime` フリーアクション受付窓・連続実行・取消境界・決定論的リプレイの V10 エンジン契約が未確定。
   - **選択肢**：(A) V10 共通フリーアクション基盤（`allowed_windows`・取消境界・状態ハッシュ契約）導入後に `bga_checked` 昇格・実装（推奨・fail-closed 維持）／(B) 特定フェイズ限定へ近似する案は不可（ルール逸脱）。

2. **C060 陶工の小窯（Small Potter's Oven）**（`needs_resolution` 維持）
   - **確定・解消した事項**：
     - 従来の `unresolved_fields` にあった「2レンガ＋1石／4レンガ」のコスト食い違い記載は誤りであり、Compendium v4.1・BGA wiki（`?p=3029`）・台帳の3出典すべてが **「レンガ2＋大きい進歩『レンガ窯』または『石窯』をボードへ返却」**、印刷5点で一致することを確認した。これを V08 構造化コスト `play.cost_expr`（`all_of(clay:2, one_of(return_improvement(clay_oven), return_improvement(stone_oven)))`）として記録した。
     - `effects[1]` の誤った仮表現 `after_worker_space(bake_bread)` を、既存語彙 `before_bake_bread`（`snapshot: "before_event"`）へ修正した。プレイ時即時食料5、以後は「パンを焼く」アクションの直前に通常コストでレンガ窯または石窯を建設可能。
     - Compendium v4.1 脚注25（Hanno on BGG）および BGA wiki（`?p=3029`）により、本カード自体は「窯（oven）」扱い（例：`C075 薪` の誘発対象）であり、アップグレードではなく、自身ではパン焼きできないことを確認した。
   - **残存ブロッカー（V08・エッジケース・カードタグ）**：
     - (1) V08 `return_improvement` 返却コストのエンジン実装契約が未確定。
     - (2) `before_bake_bread` + `build_improvement` のエッジケース：(a) レンガ窯/石窯を返却済みで他にパン焼き進歩を持たない状態でも、「穀物活用」等で「パンを焼く」アクションを宣言して直前に本カードで窯を建設できるか（候補A: 建設後にパン焼き可能となるため宣言可／候補B: 宣言時点で既存のパン焼き進歩が必要）、(b) 本カードで建設したレンガ窯/石窯の「建設時即座にパンを焼く」アクションが誘発して元のパン焼きと二重になるか、さらにその即座のパン焼き直前にもう一方の窯を建設できるか。
     - (3) カード種別タグ `"oven"`（`C075 薪` 等が参照）を表す語彙フィールドが未定義。

3. **C111 小動物飼育員（Small Animal Breeder）**（`needs_resolution` 維持）
   - **確定したルール意味論**：コストなし・前提なし・印刷0点。各ラウンドの開始前（井戸等のラウンド開始時予約食料が配られる前）に、現在ラウンド数以上の食料（例：R8で8以上）を持っていれば食料1を得る。出典：Compendium v4.1・BGA wiki（`?p=2978`）。`snapshot` を `"after_event"` → `"before_event"` に修正し、`C111-pre-well-boundary`（R8開始直前7飯＋井戸1飯→不発、既存の `tests/c111_well_food_timing.rs` と一致）をテスト契約へ追加した。
   - **残存ブロッカー（V02 正式登録）**：Rust 実装・回帰テスト（`implementation_status: "tested"`）は完了済みだが、`docs/bga-card-effect-vocabulary.md` において `resource_at_least_expr` と `current_round` が未だ V02 追加案（2026-12-04 追補）に留まり正規の述語表へ未登録のため、語彙規則に従い `raw_text` と `needs_resolution` を維持する。正規述語表への登録完了後に `bga_checked` へ昇格可能。

4. **C139 籠造りの妻（Basketmaker's Wife）**（`needs_resolution` 維持）
   - **確定したルール意味論**：3〜4人用職業（`[3+]`）・コストなし・前提なし・印刷0点。プレイ時に即座に葦1と食料1を得る。さらに、いつでも（回数制限なし・カゴ製作所のような収穫1回制限なし）葦1を食料2に変換できる。出典：Compendium v4.1・BGA wiki（`?p=2950`）・公式ルールブック PDF p.9–10。
   - **残存ブロッカー（V10）**：`B069` と同じく、V10 `anytime` フリーアクション受付窓・連続実行・取消境界・決定論的リプレイのエンジン契約が未確定。

### 3. 出典一覧

- Lookout Games 公式ルールブック（2016年改訂版・英語）: `https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（p.2 大きい進歩ボード図版、pp.9–10 いつでも変換・未来ラウンドスペース配置）
- Lookout Games 公式付録（2016年改訂版・英語）: `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`（p.2 大きい進歩のコスト・レンガ窯／石窯の即時パン焼き）
- Agricola Revised Edition Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`（`B007` / `B069` / `C060` / `C111` / `C139`）
- BGA アグリコラカード情報 wiki:
  - `B007`: `https://agricola.cloudfree.jp/?p=3250`
  - `B069`: `https://agricola.cloudfree.jp/?p=3188`
  - `C060`: `https://agricola.cloudfree.jp/?p=3029`
  - `C111`: `https://agricola.cloudfree.jp/?p=2978`
  - `C139`: `https://agricola.cloudfree.jp/?p=2950`

## 2026-12-14 Lane-C Batch C2-3：`D008` / `D085` / `D087` / `D100` / `D101` の一次出典照合・仕様確定記録

`needs_resolution` 5件（`D008` シダの胞子・`D085` 読書家・`D087` 建築士・`D100` 君主・`D101` 菓子職人）について、Lookout 2016年改訂版公式付録・Unofficial Compendium v4.1・BGA wiki・BGA ヘルプおよび BGA 開発者バグ回答を照合した。全5件で**ルール上の意味論は確定**し、既存語彙と Rust 実装・テストが揃っている `D100` のみ `bga_checked` へ昇格、残り4件（`D008`・`D085`・`D087`・`D101`）は語彙／エンジン基盤（V02/V03/V05/V10/V11）の未実装を理由に fail-closed で `needs_resolution` を維持した（Rust コードおよび `docs/card-catalog-ae-audit.csv` は変更なし）。

### 1. `D100` 君主（Lord of the Manor）— `bga_checked` へ昇格（意味論・語彙・実装すべて確定）

- **確定した意味論**：最終得点計算時（`end_scoring`）、基礎得点表で最大点が4点に設定されている**8カテゴリ**（畑・牧場・小麦・野菜・羊・猪・牛、および柵で囲われた厩〔上限4棟＝4点〕）のうち、最大点の4点に達しているカテゴリ1つにつきボーナス1点を得る。上限が4点ではないカテゴリ（部屋・家族・カード点・未使用マス・物乞い）や他カード由来のボーナス点は対象外。対象8カテゴリはいずれも基礎点が4点を超えないため、`== 4` と `>= 4` は数学的に同値である。
- **語彙・実装整合**：`docs/bga-card-effect-vocabulary.md` の `end_scoring` + `gain_points` + `custom(["count", "max_scoring_categories_count"])`（V06 登録済）で近似なく表現可能であり、Rust 実装（`src/cards/mod.rs` の `ScoreBonusRule::CategoriesAtMaxFour`・`src/cards/band_d.rs` の単体テスト群）も正確に8カテゴリを判定している。旧テスト契約の `rooms: 4` 誤計上と不可能な `fields: 5` 点ケースを修正し、`bga_checked`（`unresolved_fields: []`）へ昇格した。
- **出典**：
  - Lookout Appendix EN (2016) p.11 Scoring: `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
  - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki (`?p=2821`): `https://agricola.cloudfree.jp/?p=2821`

### 2. `D008` シダの胞子（Fern Seeds）— 意味論確定・`needs_resolution` 維持（語彙/基盤ブロッカー: V11・V02）

- **確定した意味論**：コスト無料・前提条件は「空の畑1つ以上かつ栽培中の畑2つ以上」。プレイ時に食料2と小麦1を得て、**その得た小麦1を即座に空の畑へまく義務**がある（前提条件により空の畑は必ず1つ以上存在し、複数ある場合は所有者が選ぶ。一般の「種をまく」アクション付与ではなく、手元ストックの他作物はまけない）。プレイ後は左隣プレイヤーの手札へ渡す（`left_neighbor_hand`）。
- **残ブロッカー（fail-closed 理由）**：(1) 獲得小麦1の即時播種義務 `must_sow_immediately`（V11 案・エンジン未実装）、(2) 前提条件の畑状態複合判定（`empty_field_count` + `cultivated_fields_at_least` / V02 `field_state_count` のエンジン前提配線）。
- **出典**：
  - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
  - BGA wiki (`?p=2913`): `https://agricola.cloudfree.jp/?p=2913`

### 3. `D085` 読書家（Reader）— 意味論確定・`needs_resolution` 維持（語彙/基盤ブロッカー: V11・V02）

- **確定した意味論**：常時有効（`passive` / `live_state`）。自分の前に（`D085` 自身を含めて）規定枚数の職業が並んだ時点で、このカードが人物1人分の居住枠を提供する（部屋あり家族増員に使用可能）。カードの居住枠は家の部屋タイルではないため、部屋点・改築コスト・部屋数条件には数えない。
  - **必要枚数の確定（BGA 開発者裁定）**：通常（完全ランダム手札の非ドラフト戦）は **6枚**、ドラフトバリアント使用時は **7枚**。BGA バグ報告 `#195340`（開発者 Acerbic、2025-12-03）により、BGA ではパス式ドラフトだけでなく `Keep 7 out of 10`（簡易ドラフト）もドラフト扱いとなり **7枚** が必要と確定している。
- **残ブロッカー（fail-closed 理由）**：(1) 非部屋居住枠を付与する V11 `grant_residence_slot` がエンジン未実装、(2) 非ドラフト（6枚）とドラフトバリアント（7枚、`Keep 7 out of 10` 含む）を分岐させるゲーム設定述語（V02）が未登録。
- **出典**：
  - BGA Bug `#195340`（開発者 Acerbic 回答）: `https://en.boardgamearena.com/bug?id=195340`
  - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
  - BGA wiki (`?p=2836`): `https://agricola.cloudfree.jp/?p=2836`

### 4. `D087` 建築士（Master Builder）— 意味論確定・`needs_resolution` 維持（語彙/基盤ブロッカー: V10・V02・V05）

- **確定した意味論**：自分の家の部屋数が **5部屋以上**（`>= 5`、非部屋の居住枠カードは含めない）になった後、ゲーム中1回限り「いつでも」（`anytime`・任意・`once_per_game`）、コスト無料で現在の家と同材質の部屋を1部屋追加できる（通常の隣接配置規則に従い、既存部屋に直交隣接する未使用マスへ配置）。
  - **「部屋を増やす」アクション該当性（BGA 開発者修正）**：BGA バグ報告 `#77890`（開発者 titanxxh、2023-12-21 修正済）により、建築士による無料部屋追加は「部屋を増やす（Build Rooms）」アクションの実行には該当せず、同アクションをトリガーとする他カード（Family Friendly Home 等）を発動させない。
- **残ブロッカー（fail-closed 理由）**：(1) V10 `anytime` フリーアクション受付窓・`once_per_game` 状態管理・リプレイハッシュがエンジン未実装、(2) V02 部屋数下限比較述語（`room_count >= 5`）、(3) V05 `build_room` の無料・非アクション扱い（`counts_as_build_rooms_action: false`）対応。
- **出典**：
  - BGA Bug `#77890`（開発者 titanxxh 修正）: `https://sv.boardgamearena.com/bug?id=77890`
  - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
  - BGA wiki (`?p=2834`): `https://agricola.cloudfree.jp/?p=2834`

### 5. `D101` 菓子職人（Sugar Baker）— 意味論確定・`needs_resolution` 維持（語彙/基盤ブロッカー: V03）

- **確定した意味論**：`D101` が既に自分の場に出ている状態で、自分がアクションスペース「穀物活用（`grain_utilization`）」を使用するたび、その解決後に任意で食料1を支払ってボーナス1点を購入できる（`D101` 自身が「穀物活用」の解決中に場に出た場合〔例: `A097` 新入生経由〕はその回には発動しない。Compendium v4.1）。支払った食料1は一般供給へ戻さず「穀物活用」スペース上に置き、**次に「穀物活用」を使用したプレイヤー**がその食料を受け取る。BGA では弱カード BAN リスト対象（`ban_status: "weak"`）。
- **残ブロッカー（fail-closed 理由）**：V03 `add_good_to_accumulation` のうち、本来は累積スペースではない「穀物活用（`grain_utilization`）」上へ食料を配置し次回の使用者へ渡す仕組みがエンジン未実装。
- **出典**：
  - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
  - BGA Help (`Gamehelpagricola`): `https://en.doc.boardgamearena.com/Gamehelpagricola`
  - BGA wiki (`?p=2820`): `https://agricola.cloudfree.jp/?p=2820`

## 2026-12-14 Lane-C Batch C3-3：`D145` / `D151` / `D156` / `D158` / `D160` 仕様・出典照合

対象5枚（すべて未実装の職業カード）について、2016年改訂版 Lookout 公式付録（Appendix PDF）、Agricola Revised Edition Unofficial Compendium v4.1、BGA wiki（`agricola.cloudfree.jp`）、BGA フォーラム／バグ報告を照合し、フェイルクローズ原則に従って仕様JSON・テスト契約を更新した（Rust コードおよび `docs/card-catalog-ae-audit.csv` は未変更）。

### 1. `bga_checked` へ昇格（1枚）

- **D145 屋根点検者（Roof Examiner）**：
  - **確定仕様**：プレイ時に自分の場にある大きい進歩（交換で市場へ返却済みは除く）が 1/2/3/4 枚以上であれば、即座に単一最高段階の葦 2/3/4/5 を得る（0枚なら0、5枚以上でも5。段階報酬の重複加算はしない）。
  - **語彙適合**：`docs/bga-card-effect-vocabulary.md` 既存の `trigger: "on_play"`、`gain_resource`、`custom("threshold_table", "major_improvement", ...)`（`A057` と同型）および既登録カウント源 `major_improvement` で近似なく表現できるため、`review.status` を `bga_checked`（`unresolved_fields: []`）へ昇格し、5枚上限の境界テスト `D145-5-mi-5-reed` を追加した。
  - **典拠**：Lookout 公式付録 §5（スラッシュ表記は「以上」かつ単一最高段階）、Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2776`）。

### 2. `needs_resolution` 維持（4枚：意味論確定＋語彙/基盤不足、または細部未確定）

- **D151 スピンドクター（Spin Doctor）**：
  - **確定した基本仕様**：4人戦累積スペース「小劇場（公式 Traveling Players）」を使用した直後、任意で手元の未配置人物1人を好きなアクションスペース（占有済み可）へ即座に追加配置し、そのアクションを実行できる（配置した人物はそのラウンドで消費される。テスト契約の未配置人物数 2→0 / 2→1 を整合化）。トリガー・頻度・操作種別を標準語彙（`after_worker_space` / `every_use` / `place_unplaced_person`）へ正規化した。
  - **未確定のルール細部（選択肢と証拠強度）**：
    1. **占有済み「集会所（Meeting Place）」への配置可否**：
       - **案A（配置不可、または配置できてもスタートプレイヤー不移動）**：Compendium v4.1（p.3 Meeting Place 欄）は「どの効果も2人目のプレイヤーに Meeting Place を使用させない（仮にできても SP にはならない）」と明記（中〜強）。
       - **案B（BGA 上で errata 未適用なら占有済み Meeting Place へ配置可能）**：BGA フォーラム（2024-11-10、`flying_halflings`「Suggestion: Add Meeting Place errata to cards like Lazy Sowman and Spin Doctor」）で errata 追加要望が投稿されている（弱〜中、開発者回答未確認）。
    2. **小劇場自身への連続再配置時の再帰発火可否**：公式・BGA 開発者裁定の一次証拠が未取得のため未確定。なお BGA バグ報告 `#119051`（`https://en.boardgamearena.com/bug?id=119051`）は開発者返信なしで自動クローズされており、弱い傍証に留める。
  - **語彙・基盤ブロッカー**：`G-06`（`small_theater` / `traveling_players` のエンジン `Space` ID 未登録）および `V05`（手番内連続配置・占有済みスペース実行の基盤未実装）。
  - **典拠**：Lookout 公式付録 §6、Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2770`）、BGA `#119051`。

- **D156 小売業者（Retail Dealer）**：
  - **確定したルール意味論**：プレイ時に共通ストックから小麦3・食料3をカード上へ置く。所有者が4人戦スペース「資材市場（Resource Market）」を使用するたび、カード上から小麦1・食料1を強制的に個人ストックへ移す（最大3回で枯渇。カード上に残った小麦は個人ストック扱いにならず終了時得点に含めない）。
  - **残ブロッカー**：`V07` カード上複数品物保管・枯渇取得基盤（`add_to_card_storage` / `take_from_card_storage`）が語彙・エンジン未確定のため `effects: null`・`needs_resolution` を維持。テスト契約を具体ケース4件へ拡充した。
  - **典拠**：Lookout 公式付録 §5・§6、Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2765`）。

- **D158 マメな会計士（Bean Counter）**：
  - **確定したルール意味論**：ラウンドスペース1〜8に配置されたアクションスペースカード（ステージ1〜2の全7枚＋ステージ3の1枚目）を所有者が使用するたび、**現在のラウンド番号に関係なく**（例：ラウンド12にスロット6を使っても発火）共通ストックから食料1をカード上へ置く（基本ボード上のスペースおよびラウンドスペース9〜14は対象外）。カード上の食料が3個に達するたび、即座に3食料すべてを個人ストックへ移す（ゲーム中何度でも繰返し可。3個未満の残余は個人ストックに入らず使用不可）。
  - **残ブロッカー**：`V03`（`round_slot_range(1..8)`）および `V07`（カード上食料カウンタ＋3到達時自動移動 `trigger_when_reaches: 3`）が語彙・エンジン未確定のため `effects: null`・`needs_resolution` を維持。テスト契約を具体ケース4件へ拡充した。
  - **実装との差分（要追従・別 Issue）**：`main` の Rust 実装（`src/cards/counter_cards.rs` の `AfterAnyWorkerPlaceOnCard { until_round: Some(8) }` + `CardThresholdTrigger`）は**現在ラウンド 1〜8** で判定しており、本仕様の「ラウンドスロット1〜8のアクションスペースカード（現在ラウンド非依存）」と一致しない。Rust 変更は本 PR の対象外（非 Rust 差分のみ移植）のため実装を本仕様に適合済みとは扱わず、`review.unresolved_fields` にも実装差分として記録し、Rust 側の追従は別 Issue で扱う。
  - **典拠**：Lookout 公式付録 §5・§6、Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2763`）。

- **D160 助産師（Midwife）**：
  - **確定したルール意味論**：他のプレイヤーがそのラウンドで**自分の1人目**に配置した人物で「家族を増やす」アクション（`Basic Wish for Children` の家族成長、`Urgent Wish for Children`、および1人目配置で実行するカード付与の家族成長を含む。`Basic Wish` で小進歩のみ行い家族成長を行わない場合は不発）を実行するたび、所有者は共通ストックから小麦1を強制獲得する。所有者の家族成長や他プレイヤーの2人目以降の人物では不発。
  - **残ブロッカー**：`V01` / `V02`（`after_family_growth` + `other_player_only` + 行動者のラウンド内配置順 `ordinal=1` を運ぶイベントペイロード・述語）が語彙・エンジン未確定のため `effects: null`・`needs_resolution` を維持。テスト契約を具体ケース4件へ拡充した。
  - **典拠**：Lookout 公式付録 §6、Compendium v4.1、BGA wiki（`https://agricola.cloudfree.jp/?p=2761`）。

## 2026-12-14 Lane-C Batch C2-7：`E055`・`E056`・`E057`・`E059`・`E062` の出典調査・仕様確定記録

E帯 `needs_resolution` 5件（`E055` 石の堰、`E056` ローマ土器、`E057` チーズフォンデュ、`E059` 刃付き櫛、`E062` 発酵生地）について、2016年改訂版 Lookout 公式ルールブック／付録の基本用語定義、Unofficial Compendium v4.1、BGA wiki（`data/bga-card-base-ledger.csv` 記載URL）、および BGA バグ報告を照合した。カード原文の逐語転記は行わず、自分の言葉で仕様と根拠を記録する（`AGENTS.md` §3・§6）。

- **判定サマリー**：
  - **`bga_checked` 昇格（1件）**：`E057` チーズフォンデュ（意味論・既存中核語彙ともに近似なしで確定）
  - **`needs_resolution` 維持（4件・フェイルクローズ）**：`E055`・`E056`・`E059`・`E062`（いずれもルール意味論自体は一次・二次出典間で一致し確定したが、`docs/bga-card-effect-vocabulary.md` の中核語彙／エンジン基盤が V01/V02/V03/V05/V07 案のまま未整備のため、仕様JSONとテスト契約を整理したうえで `needs_resolution` を維持）

### 1. `E057` チーズフォンデュ（Cheese Fondue）— `bga_checked` へ昇格

- **確定した仕様**：
  - コストは粘土1（`clay: 1`、BGA wiki の「1 レンガ」は Issue #423 の訳語統一により `clay: 1` と同一で食い違いなし）、前提なし、印刷得点1、プレイ後は `played_area`。
  - パンを焼くアクションで小麦を1以上パンに変換するたびに、羊を1頭以上飼っていれば食料+1、牛を1頭以上飼っていればさらに食料+1（両方飼っていれば1回のパン焼きアクションにつき最大食料+2）。変換した小麦の粒数ごとではなく、**パン焼きアクション1回につき1度**発動する。
  - 小麦を0粒しか変換しない操作はパン焼きアクションとみなされず発動しない。
- **語彙適合と昇格理由**：
  - BGA バグ報告 `#76854`（開発者 Tisaac 裁定）で「パン焼きアクションを行うことは少なくとも1粒の小麦をパンに焼くことを意味し、0粒はパン焼きアクションではない」と明言されており、既存の `A030`・`C061` と同じく中核語彙 `after_bake_bread` ＋ `animal_count_at_least`（`sheep: 1`, `cattle: 1`）＋ `gain_resource`（`food: 1`）＋ `frequency: "every_use"` で近似なく表現できる。
- **出典**：
  - Official Lookout Rules/Appendix (2016 Revised Edition): Bake Bread アクション定義（Rules p.10 / Appendix p.2）
  - Unofficial Compendium v4.1（二次資料）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA Bug `#76854`（BGA開発者裁定）: `https://en.boardgamearena.com/bug?id=76854`
  - BGA wiki（二次資料）: `https://agricola.cloudfree.jp/?p=2696`

### 2. `E055` 石の堰（Stone Weir）— 意味論確定・`needs_resolution` 維持（V03語彙ブロッカー）

- **確定した意味論**：
  - コスト石1（`stone: 1`）、前提は職業2（`occupation_count(n=2)`、Compendium v4.1 と BGA wiki が一致）、印刷得点1。
  - 対象は累積スペース **「漁（`fishing`）」のみ**（「葦原」は対象外。旧仕様の仮トリガー名 `on_use_fishing_or_reed_accumulation` は誤りであり `after_worker_space` + `worker_space_used(space="fishing")` に修正）。
  - 参照時点は **`snapshot: "before_event"`**（取得前の「漁」上の食料数を判定。取得後の空マスを参照する旧仕様の `after_event` は誤り）。取得前に食料が 0/1/2/3 個あった場合、一般供給から追加で 4/3/2/1 食料を得る（4個以上の場合は追加なし）。
- **残存ブロッカー（`needs_resolution` 維持理由）**：
  - V03 語彙案 `accumulation_resource_count` に相当する「指定累積スペースの取得前在庫数を参照して表引きする式」が `schemas/bga-card-spec.schema.json` の中核 `expression.op` に未登録（現状は `custom: "fishing_accumulation_food_bonus"` を保持）。
- **出典**：
  - Unofficial Compendium v4.1（二次資料）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki（二次資料）: `https://agricola.cloudfree.jp/?p=2698`

### 3. `E056` ローマ土器（Roman Pot）— 意味論確定・`needs_resolution` 維持（V07・V02語彙ブロッカー）

- **確定した意味論**：
  - コスト粘土1（`clay: 1`、BGA wiki の「1 レンガ」は Issue #423 により `clay: 1` と一致）、前提なし、印刷得点1。
  - プレイ時に一般供給から食料4を**このカードの上**に置く（所有者のストックへ直接加算する旧仕様の `gain_resource(target: "owner")` は誤り）。
  - 発動タイミングは **`work_phase_start`**（各労働フェイズのはじめ。旧仕様の `round_start` ではなく、Compendium v4.1・BGA wiki 双方の「各労働フェイズのはじめ」に一致）。そのラウンドの手番順が最後のプレイヤーであれば、このカードから食料1を自分のストックへ移す（カード上の食料が0なら移動なし）。
- **残存ブロッカー（`needs_resolution` 維持理由）**：
  - V07（カード上への品物保管・残数0での枯渇処理：`add_to_card_storage` / `take_from_card_storage`）が中核語彙・エンジンに未整備。
  - V02（労働フェイズ開始時点のラウンド手番順が最後であることを判定する述語 `turn_order_position`）が中核語彙に未登録（旧仕様の `own_placement_index_this_round` は自分の何人目の人物配置かを指す別概念）。
- **出典**：
  - Unofficial Compendium v4.1（二次資料）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki（二次資料）: `https://agricola.cloudfree.jp/?p=2697`

### 4. `E059` 刃付き櫛（Comb and Cutter）— 意味論確定・`needs_resolution` 維持（V03語彙ブロッカー）

- **確定した意味論**：
  - コスト木1（`wood: 1`）、**前提なし**（台帳の「日雇い」はシナジータグ列であり前提条件ではないことを Compendium v4.1 と台帳列構成で確認）、印刷得点0。
  - 「日雇い労働者（`day_laborer`）」を使用するたびに（`after_worker_space` + `worker_space_used(space="day_laborer")`）、累積スペース「羊市場（`sheep_market`）」上にある羊1頭につき追加で食料1、最大食料4を得る。自分の農場にいる羊は数えない。羊市場が未公開または0頭なら追加0。
- **残存ブロッカー（`needs_resolution` 維持理由）**：
  - V03 語彙案 `accumulation_resource_count`（指定累積スペース上の品物・家畜数の参照）が中核 `expression.op` に未登録（中核の `resource_count` は所有者ストック専用）。
- **出典**：
  - Unofficial Compendium v4.1（二次資料）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki（二次資料）: `https://agricola.cloudfree.jp/?p=2694`

### 5. `E062` 発酵生地（Sour Dough）— 意味論確定・`needs_resolution` 維持（V01・V02・V05語彙ブロッカー）

- **確定した意味論**：
  - コストなし（`[]`）、前提は **職業3枚かつパン焼き進歩1枚以上**（Compendium v4.1 と BGA wiki が一致）、印刷得点1。
  - 各ラウンド1回まで、労働フェイズの自分の手番で人物を配置する直前に、**全プレイヤー**（自分および他プレイヤー全員）が未配置の人物を1人以上残しているなら、人物の配置をスキップして（未配置人物は消費せず同ラウンドの後の手番に残したまま）代わりに「パンを焼く」アクションを行い、手番を次のプレイヤーへ進めることができる。
- **残存ブロッカー（`needs_resolution` 維持理由）**：
  - V01 トリガー `before_worker_placement` が中核語彙・エンジンに未整備。
  - V02 述語 `has_unplaced_person(scope="all_players", min=1)` および前提用 `improvement_matches(kind="baking")` が中核語彙に未登録。
  - V05 手番構造変更（人物を消費せずに配置手番をスキップして別アクションを実行する `replace_action`）がエンジンに未対応。
- **出典**：
  - Unofficial Compendium v4.1（二次資料）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki（二次資料）: `https://agricola.cloudfree.jp/?p=2691`

## 2026-12-08 C154 双子の研究者（Twin Researcher）境界条件の人間決定

- **対象**：`data/bga-card-specs/C154.json`（印刷本文："Each time you use one of the two accumulation spaces for the same type of good containing exactly the same number of goods, you can also buy 1 bonus point for 1 food."）
- **決定1（3スペース同数）**：同数のスペースが **1組以上** あれば発動する（4人戦の木材累積スペース3か所すべてが同数でも、`match_mode: "at_least_one_other_space"` として発動可）。
- **決定2（比較対象）**：スペース本来の種別ではなく、使用前時点（`snapshot: "before_event"`）で各累積スペースに **実際に置かれている品物の種類と数** を参照して一致を判定する（`compare_actual_placed_goods: true`）。

## 2026-12-14 Lane-C Batch C4-5：`needs_resolution` 4枚（E124 / E154 / E155 / E168）の出典照合・論点整理

E帯（Dulcinaria デッキ）の未解決カード 4 枚（`E124`・`E154`・`E155`・`E168`）について、Lookout 2016年改訂版公式ルール／付録、Agricola Revised Edition Unofficial Compendium v4.1、第三者 BGA wiki、および BGA バグ報告を照合した。**全4枚とも現行の登録済み語彙・Rustエンジン基盤が不足しているため、フェイルクローズ原則に従い `review.status: "needs_resolution"` を維持**し、確定済み仕様と残論点・基盤ブロッカーを分離記録した（Rust コードおよび `docs/card-catalog-ae-audit.csv` は未変更。また E 帯の人数別適格性 `eligibility` は A〜D の Consul Dirigens 規則対象外のため `unknown` を維持）。

### 1. `E124` 市長候補者（Mayor Candidate）

- **実装状況**: 木材2・石材2の獲得、終了時の減点、通常の任意破棄の禁止は実装済み。`needs_resolution` を維持するのは、他カード効果による破棄の扱いが未裁定のため。
- **確定済み仕様（自分の言葉による要約）**:
  - プレイ時に即時で木材2・石材2を得る。
  - ゲーム終了時まで、個人ストックの木材および石材を任意に破棄できない（建物・柵・進歩・交換等の正当なコスト支払いは引き続き可能）。
  - 得点計算時、個人ストックに残っている木材1個・石材1個につきそれぞれ -1 ボーナス点を受ける。
  - BGA 開発者回答（`#101927`）により、`C133 兵士` のように得点計算時にストック上の木・石を参照するが消費しない効果と併用した場合でも、木・石が個人ストックに残っているため `E124` の減点が適用される。
- **通常操作の実装範囲**: E124をプレイした本人の木・石を、通常Webの「資源を返す」が使う `FreeAction::DiscardGood` で返すことはできない。合法な支払い・交換、他席や他の資材は対象外。
- **残論点と候補**:
  - **他カード効果による木・石の破棄（例: `D129 材木の名手` の「木材5になるまで捨てる」等）の扱い**:
    - 候補 A（強め・通常ルール整合）: 禁止されるのは自由行動としての任意破棄（`discard_goods`）および任意選択の破棄であり、コスト支払いや交換は許可される。
    - 候補 B（広め）: カード効果テキストが明示的に「捨てる（discard）」と記述する効果自体も選択・実行不可にする。
    - 現状根拠: BGA `#121892` は任意破棄の禁止を確認するが、他カードの明示的破棄効果との交差は一次裁定未取得。
- **典拠**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2629`
  - Unofficial Compendium v4.1 (p.43): `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA bug `#101927` (Developer `Huang-Yuxiao`, 2023-10-21): `https://en.boardgamearena.com/bug?id=101927`
  - BGA bug `#121892` (2024-04-22): `https://en.boardgamearena.com/bug?id=121892`

### 2. `E154` 辺境伯（Margrave）

- **ステータス**: `needs_resolution` 維持（語彙・基盤不足＋所有者自身の石家改築時の発火タイミング論点）
- **確定済み仕様（自分の言葉による要約）**:
  - 所有者が石の家に住んでいる状態になった後（非遡及）、いずれかのプレイヤーが改築するたびに食料2を得る。所有者が石の家に達する前の改築では食料を得ない。
  - 得点計算時、所有者が石の家に住んでいるなら、木の家またはレンガの家に住んでいるプレイヤー1人につきボーナス1点を得る（仕様JSON `effects[1].conditions` に不足していた `house_is: stone` を補完、`effects[0].frequency` を正規語彙 `every_use` に修正）。
- **残論点と候補**:
  - **所有者自身がレンガ（または木）の家から石の家へ改築した「その改築自体」で食料2を得るか**:
    - 候補 A（`after_event` 判定・BGA日本語文面と強く整合）: 改築完了時点で所有者は石の家に住んでいるため、その改築自体でも食料2を得る。通常ルールでは石の家からさらに改築できないため、BGA日本語の「あなたを含むプレイヤーが改築するたび」が意味を持つ自然な解釈。
    - 候補 B（`before_event` 判定）: 改築開始前から石の家に住んでいる必要があるため、石の家への改築自体は不発。
    - 現状根拠: Compendium v4.1・BGA wiki ともに文面上は候補 A を強く示唆するが、BGA 実機ログまたは開発者回答による直接確認は未取得。
- **残る語彙・基盤ブロッカー**:
  - `V01` 提案の `after_renovation` + `any_player` スコープ併用がエンジン未実装。
  - `V02`/`B6` 提案のプレイヤー横断カウント源 `players_with_house_type`（`["wood", "clay"]`）がエンジン未実装。
- **典拠**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2599`
  - Unofficial Compendium v4.1 (p.43): `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`

### 3. `E155` 空想家（Visionary）

- **ステータス**: `needs_resolution` 維持（ルール意味論は確定、語彙・基盤不足のみ）
- **確定済み仕様（自分の言葉による要約）**:
  - ラウンド4以前にプレイした場合、即座に石材1・野菜1・猪2を得る（ラウンド5以降にプレイした場合は即時獲得なし）。
  - このカードが出ている間、所有者はラウンド11になるまで（ラウンド1〜10の間）家族を増やすことができない。ただし、他の全プレイヤーがすでに家族を増やしている場合は制限が解除され、ラウンド11より前でも家族を増やせる。
  - ラウンド11以降は他プレイヤーの増員状況にかかわらず家族を増やせる（BGA バグ `#168788` でラウンド8の誤増員が修正済み）。
- **残論点（実装時の確認事項）**:
  - アクションスペース経由の家族増員だけでなく、カード効果による家族増員も同様に禁止される解釈が文言上自然（BGA 実機でのカード付与増員との交差は未確認）。
- **残る語彙・基盤ブロッカー**:
  - `V05` 提案の `forbid_action`（`action: "family_growth"`, `until_round: 11`, `escape_condition`）および `V02`/`B6` 提案の他プレイヤー比較述語（`compare_with_other_players`）がエンジン未実装。
- **典拠**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2598`
  - Unofficial Compendium v4.1 (p.43): `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA bug `#168788` (Developer `Acerbic` Fixed, 2025-10-07): `https://en.boardgamearena.com/bug?id=168788`

### 4. `E168` 見習い調教師（Animal Tamer's Apprentice）

- **ステータス**: `needs_resolution` 維持（語彙・基盤不足＋カード由来仮想部屋の細部論点）
- **確定済み仕様（自分の言葉による要約）**:
  - 各ラウンドの開始時、自分の家にある家族の住んでいない空き部屋（`max(0, 部屋数 - 家族数)`）1つにつき、部屋の材質に応じて木の部屋なら羊1・レンガの部屋なら猪1・石の部屋なら牛1を得る。
  - 獲得した家畜は通常の家畜収容・調理・破棄規則に従う。テスト契約 `E168.json` の木・レンガ混在ケースを通常ルールに沿った材質別ケース（`E168-wood` / `E168-clay` / `E168-stone` / `E168-none`）へ整理した。
- **残論点と候補**:
  - **カード由来の仮想部屋（例: `E052 小部屋` 等）の扱い**:
    - 候補 A（標準・Compendium の "in your house" 準拠）: 農場ボード上の家の部屋（および「家の木/レンガ/石の部屋として数える」と明記されたカード部屋）のみを数える。
    - 候補 B: 材質を持たない仮想居住枠も含めて家の材質で数える。
    - 現状根拠: Compendium v4.1 は "unoccupied wood/clay/stone room in your house" と明記するため候補 A が有力だが、仮想部屋カードとの BGA 実機交差は未取得。
- **残る語彙・基盤ブロッカー**:
  - `V02` 提案の材質別空き部屋カウント源（`empty_wood_rooms` / `empty_clay_rooms` / `empty_stone_rooms`）がエンジン未実装。
  - `GameState::start_round` における `PendingDecision` チャネル（ラウンド開始時に獲得した家畜の収容・調理・破棄決定）が未実装（`docs/bga-card-effect-vocabulary.md` 2026-11-22 追補参照）。
- **典拠**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2585`
  - Unofficial Compendium v4.1 (pp.44–45): `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA bug `#190729` (2025-10-31, 存在確認): `https://de.boardgamearena.com/bug?id=190729`

## 2026-12-14 Lane-C Batch C2-8（E065 / E067 / E103 / E105 / E114）一次出典照合・仕様整理

対象5件（`E065`・`E067`・`E103`・`E105`・`E114`）について、Lookout 2016年改訂版公式ルール／付録、Agricola Revised Edition Unofficial Compendium v4.1、および BGA wiki（台帳記載URL）を照合し、確定済みルール意味論と未登録語彙／エンジン基盤ブロッカーを分離整理した。**5件いずれも現行の有効語彙（`docs/bga-card-effect-vocabulary.md` 登録済み語彙）だけでは近似なしに表現できないため、フェイルクローズ原則に従い `review.status: "needs_resolution"` を維持する。**

### 1. E065 お布施袋（Almsbag）— ルール確定・既存仕様のオフバイワン修正／語彙ブロッカーにより `needs_resolution` 維持

- **確定したルール意味論**：小進歩、コストなし、前提条件「職業なし」（`occupation_count: n=0`、有効語彙で表現可能）、印刷0点。プレイ時即座に「**完了したラウンド2つごとに小麦1**」を得る。
- **既存仕様・テストの誤り修正**：従来の `data/bga-card-specs/E065.json` は `floor(current_round / 2)`（未登録式 `round_number`）、`data/bga-card-tests/E065.json` の `E065-round-4` は期待値 `grain_delta: 2` としていたが、ラウンド `r` の労働フェイズ時点で完了しているラウンドは `r - 1` ラウンド（R4 時点では R1〜R3 の **3ラウンド完了** → `floor(3 / 2) = 1`）。よって正しくは `floor((current_round - 1) / 2)`（R1–2: 0、R3–4: 1、R5–6: 2、…、R13–14: 6）である。仕様JSON・テスト契約を修正し境界ケース（R1/R3/R4/R5/R7/R14）を整備した。
- **残ブロッカー（V02）**：カウント源 `completed_rounds`（`= current_round - 1`）は `docs/bga-card-effect-vocabulary.md` の 2026-12-04 追補 V02（提案段階）にとどまり、有効語彙およびエンジン実装が未整備。
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2688`）、Compendium v4.1（`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`）、Lookout 2016 Rules（14ラウンド構造）。

### 2. E067 穀物袋（Grain Bag）— ルール確定・トリガー／述語正規化／語彙ブロッカーにより `needs_resolution` 維持

- **確定したルール意味論**：小進歩、コスト葦1、前提なし、印刷1点。「小麦の種（`grain_seeds`）」アクションスペースを使用するたびに、所有している**パン焼き進歩（大進歩・小進歩を問わずパン焼き能力／シンボルを持つ進歩：かまど・調理場・レンガ窯・石窯および E063 鉄窯・E064 簡易窯などの小進歩）**1つにつき追加で小麦1を得る。
- **既存仕様の修正**：従来の非標準トリガー `on_use_grain_utilization` と述語 `space_is` を、有効語彙の `after_worker_space` + `worker_space_used(space="grain_seeds")` へ正規化し、`snapshot` を `before_effect`、数量式のカスタム識別子を V02 案の `baking_improvements` に揃えた。
- **残ブロッカー（V02）**：カウント源 `baking_improvements`（大小双方のパン焼き進歩を数える集計）が V02 提案段階であり、有効語彙登録・エンジン実装が未整備。
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2686`）、Compendium v4.1、Lookout 2016 Appendix p.2（`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`：baking improvement の定義）。

### 3. E103 狼（Wolf）— コア意味論確認・未確定エッジケースと V01/V07 ブロッカーにより `needs_resolution` 維持

- **確定したコア意味論**：職業、コストなし、前提なし、印刷0点。プレイ時にカード上へ下から順にレンガ1・木1・小麦1を積む（`stack_goods_on_card`）。一番上の品物と同じ品物を得るたび、任意で（`optional: true`, `decision_owner: "owner"`）その最上段品物を自分のストックへ移し猪1を得られる。カード上から移した品物自身で再帰発火してはならず、3個すべて移動後は発火しない。
- **残るルール上の未確定エッジケース（一次出典・BGA実機挙動の確認待ち）**:
  1. **「品物を得る」の適用範囲**：アクションスペース・ラウンドスペース配送・他カード効果に加えて、収穫の畑フェイズでの小麦収穫が対象に含まれるか（案A：すべての品物獲得で発火／案B：畑フェイズの収穫は除外）。
  2. **単一イベントでの複数品物同時獲得時の連鎖**：最上段が小麦の状態で、単一アクション／効果により小麦と木を同時に得た場合（例：C105 との相互作用が報告された BGA Bug `#120697` 等）、小麦解決後に露出した木へ同一イベント内で連続発火できるか（案A：連鎖可／案B：1イベント1回まで）。
- **残ブロッカー（V01 / V07）**：汎用獲得トリガー `after_good_gain`（V01 提案）およびカード上スタック最上段との一致判定述語 `gained_good_matches_top_of_card`（V07 未登録）が有効語彙・エンジンともに未整備。
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2650`）、Compendium v4.1、BGA Bug `#120697`（`https://sl.boardgamearena.com/bug?id=120697`）。

### 4. E105 開拓者（Pioneer）— ルール確定／V03 語彙ブロッカーにより `needs_resolution` 維持

- **確定したルール意味論**：職業、コストなし、前提なし、印刷0点。プレイ時および**最も新しく公開されたアクションスペースカードを使用する直前（`before_worker_space`）**に、好きな建築資材1つと食料1を得る（使用直前発火のため、得た建築資材・食料をそのアクションスペースの支払いにも使える）。
- **補足エッジケース（B023 最終章との相互作用）**：通常はラウンド `r` に公開されたラウンド `r` カードが対象だが、`B023` 等でラウンド14カードが早期公開された場合、文字どおり「最も新しく公開されたカード」を追うか現在ラウンドのカードを指すかは V03 `most_recently_revealed_round_space` 実装時に共通定義する。
- **残ブロッカー（V03）**：述語 `is_most_recently_revealed_action_space`（V03 `SpaceSelector` 案 `most_recently_revealed_round_space`）が `docs/bga-card-effect-vocabulary.md` の有効語彙に未登録かつエンジン未実装（`B112` に先行例があるが、E帯方針に従いフェイルクローズ維持）。
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2648`）、Compendium v4.1。

### 5. E114 物置小屋作り（Shed Builder）— コア意味論確認・期間/頻度修正／V02 語彙ブロッカーと返却再建エッジケースにより `needs_resolution` 維持

- **確定したコア意味論**：職業、コストなし、前提なし、印刷0点。1番目・2番目の厩建設時に小麦1、3番目・4番目の厩建設時に野菜1を得る。すでに建設済みの厩には遡及適用されず、既設厩も通算序数に含まれる（例：既設2棟の状態でプレイし3棟目を建てたら野菜1を得る）。同一手番で複数棟（例：2棟目＋3棟目）を建てた場合は各序数がそれぞれ発火する。
- **既存仕様の修正**：`duration` を `instant` → `permanent`、`frequency` を `once_per_play` → `once_per_game` に修正し、すでに Issue #423 で正規化済みだった `after_stable_construction` の古い未解決注記を削除して述語を V02 案の `stable_ordinal_built` に揃えた。
- **残るルール上の未確定エッジケース**：`E076`（材木の山）や `C054`（露店）等で厩をストックへ返却した後に再度厩を建設した場合の扱い（案A：各序数につきゲーム中1回限り `once_per_game`／案B：農場上の現在厩数が1〜4に達するたびに再発火）。一次出典に明記がないため実装前に確認要。
- **残ブロッカー（V02）**：述語 `stable_ordinal_built`（厩の序数追跡）が V02 提案段階であり、有効語彙登録・エンジン実装が未整備。
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2639`）、Compendium v4.1.
- **典拠**：BGA wiki（`https://agricola.cloudfree.jp/?p=2639`）、Compendium v4.1。

## 2026-12-14 Lane-C バッチ C3-7（E152 / E162 / E164 / E166）一次出典照合と語彙・基盤ブロッカー整理

E帯の職業4枚（`E152` / `E162` / `E164` / `E166`）について、Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 収録URL）・BGA バグ報告を照合し、確定済みルール意味論と残存する語彙・エンジン基盤ブロッカーを分離記録した。`E162` 起業家は `src/cards/counter_cards.rs` の `StartRoundCardChoice` 効果と `src/card_events/counter_card_tests.rs` のテストにより実装・検証済みのため `review.status: "bga_checked"` へ昇格（1枚）。`E152` / `E164` / `E166` は語彙・エンジン基盤が未実装のためフェイルクローズ原則で `review.status: "needs_resolution"` を維持（`bga_checked` 昇格は 1枚、未昇格 3枚）。

### 確定済み出典
- Agricola (Revised Edition) Unofficial Compendium v4.1（p.44 ほか）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA 向け日本語 Wiki（台帳 URL）:
  - `E152` バーゲンハンター: `https://agricola.cloudfree.jp/?p=2601`
  - `E162` 起業家: `https://agricola.cloudfree.jp/?p=2591`
  - `E164` 山の耕作者: `https://agricola.cloudfree.jp/?p=2589`
  - `E166` 肉焼き名人: `https://agricola.cloudfree.jp/?p=2587`
- BGA バグ報告（`E152` 傍証）: `https://et.boardgamearena.com/bug?id=177741`（2025-07-27）

### カード別整理

1. **E152 バーゲンハンター（Bargain Hunter）— `needs_resolution` 維持**
   - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、所有者の個人ストックから食料1を4人戦累積スペース「小劇場（Traveling Players）」上へ置くことで、手札の小進歩1枚を通常コスト（および前提条件）を支払ってプレイできる。BGA バグ報告 `#177741` により、本効果は文字通りの `"Minor Improvement"` アクション付与ではなく直接プレイであり、小進歩アクション置換系カード（例：`C140` Packaging Artist）とは連動しない。
   - **残存ブロッカーと選択肢**:
     - (A) `V03 add_good_to_accumulation`（`source: "owner"` で累積スペースへ食料1を移す操作）と `G-06`（`small_theater` / `traveling_players` の `src/model.rs` 登録統一）が未実装。
     - (B) 文字通りの小進歩アクション（`grant_action: minor_improvement`）と直接プレイ（`play_minor_improvement_direct`）を区別する語彙が未定義。
     - (C) `round_start` で任意支払いと手札選択を受ける `PendingDecision` チャネルが未実装。
   - **契約更新**: `E152.json` は `effects: null` を維持しつつ `bga.references` に BGA `#177741` を追加、`data/bga-card-tests/E152.json` に使用・食料不足・非アクション置換の3ケースを追加。

2. **E162 起業家（Entrepreneur）— `bga_checked` へ昇格（実装・テスト済み）**
  - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、個人ストックから食料1をこのカード上へ移動するか、このカード上の食料1を一般ストックへ破棄できる。どちらかを行った場合、現在所持数が0の建築資材（`wood` / `clay` / `reed` / `stone`）から1種を選んで1個得る。4種すべてを1個以上所持している場合でも、将来の破棄に備えた移動・破棄自体は実行可能で建築資材の獲得は0。カード上の食料は個人ストック外であり給餌等に流用できない。
  - **実装**: `src/cards/counter_cards.rs` の `StartRoundCardChoice { food_move_amount: 1, food_discard_amount: 1 }` により `round_start` の選択、カード上食料の移動/破棄、および所持していない建築資材1種の獲得を表現。`src/card_events/counter_card_tests.rs` に `e162_moves_food_then_grants_a_missing_building_resource` 等のテストがあり、`review.status: "bga_checked"`、`implementation_status: "tested"`、`unresolved_fields: []` と一致。従来の `V07`/`V02`/`round_start` の語彙・基盤はこのカウンターカード機構で実現済み。
  - **契約更新**: `data/bga-card-tests/E162.json` に `E162-no-food-anywhere` を追加・`E162-all-types` の食料差分を明記。

3. **E164 山の耕作者（Mountain Plowman）— `needs_resolution` 維持**
   - **確定したルール意味論**: 畑タイルを1枚以上「耕す（plow）」たびに（農地・耕作スペースや鋤系カード等を含む）、そのとき耕した畑タイル1枚につき羊1を強制獲得する（収容・調理・逃がしは通常ルール準拠）。耕作以外の手段での畑獲得（畑扱いカード等）では発動しない。
   - **残存ブロッカーと選択肢**:
     - `V01` 提案トリガー `after_field_plowed`（非耕作の畑獲得を除外）が語彙提案段階・エンジン未実装。既存の `after_field_gained` で昇格すると非耕作の畑獲得を誤って拾う近似となるため `needs_resolution` を維持。
   - **契約更新**: `E164.json` の `unresolved_fields` を V01 `after_field_plowed` に統一し、`data/bga-card-tests/E164.json` に `E164-non-plow-field-excluded` を追加。

4. **E166 肉焼き名人（Roastmaster）— `needs_resolution` 維持**
   - **確定したルール意味論**: 対象は4人戦累積スペース「小劇場（Traveling Players）」と「漁（Fishing）」。`E152`・`E166` の日英本文対照および BGA `#177741` により、日本語 BGA wiki の「小劇場」が英語 `"Traveling Players"` と同一スペースであることを確認した。使用前の当該スペース上に食料が1以上あるとき、任意でちょうど1食料をもう一方のスペースへ移し（所有者が受け取る通常食料は `N` から `N-1` へ減少）、牛1を得る（使用前0個では不可）。
   - **残存ブロッカーと選択肢**:
     - (A) `V03` 累積スペース間移動（`move_good_between_accumulations` / `other_of_pair`）および使用前累積数判定（`before_event` の `accumulation_at_least: 1` と `N -> N-1` 獲得差し引き）が提案段階・未実装。
     - (B) `G-06` 4人戦スペースID（`small_theater` vs `traveling_players`）の `src/model.rs` 登録統一が未完（仕様JSON側は `docs/bga-card-effect-vocabulary.md` 方針どおり `small_theater` を保持）。
   - **契約更新**: `E166.json` の `effects[0].snapshot` を `after_event` → `before_event` に修正し、`data/bga-card-tests/E166.json` に `N -> N-1` 差分と `E166-declined` を追加。



## 2026-12-14 Lane-C Batch C3-1 一次出典調査・仕様精査（C056 / D013 / D023 / D074 / D082）

未解決（`needs_resolution`）5枚の一次出典（Lookout 2016年改訂版公式ルール・付録、Agricola Revised Edition Unofficial Compendium v4.1、BGA Wiki、BGA 公式ヘルプ・バグ報告・フォーラム）を照合し、既存仕様JSON・テスト契約の誤記修正と、解決済み意味論／残語彙・基盤ブロッカーの分離を実施した。全5枚とも語彙・エンジン基盤不足が残るため、フェイルクローズ原則に従い `review.status: "needs_resolution"` を維持する。

### 1. C056 給餌柵（Feed Fence）— `needs_resolution` 維持（誤記修正＋エッジケース整理）
- **確定した意味論**：
  - コスト：木材1、印刷点：0、前提条件なし、プレイ後は自分の場（`played_area`）。
  - 効果1：新たに厩を1棟建設するたび食料1を得る。それが最後の厩であれば、代わりに食料3を得る（+1に上乗せではなく置換）。
  - 効果2：厩を建設するたび、1回の建設アクションにつきちょうど1棟まで、**木材2の代わりにレンガ1**で建設できる（2016年改訂版公式ルール p.8 の通常厩コストは木材2。旧仕様 `effects[1].notes` の `"instead of 1 wood"` および `C056-clay-limited` の `wood_delta: -1` は誤記だったため `2 wood` / `wood_delta: -2` へ修正）。
- **未解決論点・ブロッカー**：
  - **語彙・基盤不足（V02）**：`stable_ordinal_built` / `is_last_stable` 述語が現行語彙・エンジンに未実装（`effects[0]` は暫定の +1 食料表現のまま）。
  - **語彙・基盤不足（V04）**：`build_stable_alternate_cost` のエンジン支払選択配線が未実装。
  - **ルール境界エッジケース（C054 露店との併用）**：C054 で手元の厩1棟をサプライへ返却し建設上限が3棟になった場合、「最後の厩」が **(案A) 4棟目の厩建設時のみ（`stables_on_farmyard == 4`）** か **(案B) 建設後に個人サプライの残厩が0になった時点（`stables_in_supply == 0`）** か。BGA フォーラム `t=50603`（2026-08-02、ユーザー報告・開発者未回答）では BGA 実機は案A（4棟目のみ3食料）と報告されているが、開発者確認がないため確定扱いせず論点として保持する（C054 非併用時は案A・案Bとも4棟目で一致）。
- **典拠**：Compendium v4.1 (`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`)、BGA Wiki (`https://agricola.cloudfree.jp/?p=3033`)、BGA フォーラム `t=27818` (`https://ms.boardgamearena.com/forum/viewtopic.php?t=27818`)、`t=50603` (`https://forum.boardgamearena.com/viewtopic.php?t=50603`)。

### 2. D013 こて（Trowel）— `needs_resolution` 維持（意味論確定・V10/改築コスト語彙待ち）
- **確定した意味論**：
  - コスト：木材1、印刷点：0、前提条件なし、`played_area`。
  - いつでも（`anytime` フリーアクション、改築スペース不要）石の家へ改築できる。
  - **木の家から直接石の家へ改築**：各部屋につき **石材1＋葦1＋食料1**（葦は全体1個ではなく**部屋数分**必要。BGA バグ報告 `#92281` で開発者 Tisaac が4部屋なら葦4が必要と確認済み）。
  - **レンガの家から石の家へ改築**：各部屋につき **石材1**（葦0）。
  - 通常の改築として扱われ、改築前トリガー（D014 ハンマー破砕機等）とも連動する（BGA バグ報告 `#142468`、開発者 alexwjb 修正済み）。
- **残ブロッカー**：
  - **V10（`anytime` フリーアクション受付窓）** の手番境界・取消境界・再演ハッシュ仕様およびエンジン基盤が未実装。
  - 材質別・部屋あたりのカスタム改築コスト上書き（`wood -> stone` の `1S+1R+1F/室`、`clay -> stone` の `1S/室・葦0`）が現行 `renovate` 語彙で表現不可のため `effects: null` を維持。
- **典拠**：Compendium v4.1、BGA Wiki (`https://agricola.cloudfree.jp/?p=2908`)、BGA バグ報告 `#92281` (`https://br.boardgamearena.com/bug?id=92281`)、`#142468` (`https://br.boardgamearena.com/bug?id=142468`)。

### 3. D023 開拓者の魂（Pioneering Spirit）— `needs_resolution` 維持（意味論確定・V13待ち）
- **確定した意味論**：
  - コスト：なし（`[]`）、印刷点：0、前提条件なし、`played_area`。
  - 所有者専用の永続アクションスペースを追加する（通常スペース同様に各ラウンド1人物まで配置でき、毎ラウンド再利用可能・使い切りではない）。
  - ラウンド3〜5：通常の「改築」アクションのみ（追加入手進歩なし）。
  - ラウンド6〜8：野菜・猪・牛から1つ選んで獲得（家畜は通常の収容・調理・廃棄規則に従う）。
  - ラウンド1〜2および9〜14：効果なし（使用不可）。
- **残ブロッカー**：
  - **V13（`grant_card_action_space`）** の所有者専用動的アクションスペース生成およびラウンド帯別効果切替が語彙・エンジンに未実装のため `effects: null` を維持。
- **実装記録（2026-12-25、PR #3215）**：エンジンでは**専用経路で実装済み**（`Space::PioneeringSpirit` 変種 + `src/d023_pioneering_spirit_ops.rs`）。所有者＋ラウンド帯ゲート（R3〜5 改築委譲は `renovate_for_action` の共有経路、葦→木材の明示支払い `WithConstructionPayment` ラッパも許可、R6〜8 は `place_animals` 共有経路での選択獲得）。共有・記録ゲート（A025 乳母車の「最初の非累積スペース」記録と共有、B151 小百姓、占有無視）は `Space::is_virtual_action_space()` による仮想スペース除外でこの専用スペースを共有対象から外す（`docs/vocab-design/virtual-action-spaces.md` §8.2-4）。**残課題**：V13 語彙（`grant_virtual_action_space`・`CardEffect::VirtualSpace` 相当）とラウンド帯ペイロードの正本登録は未整備で残る。`review.status` は `needs_resolution` を維持し、`implementation_status` は仕様JSON・台帳とも `tested` に揃えた。
- **典拠**：Compendium v4.1、BGA Wiki (`https://agricola.cloudfree.jp/?p=2898`)、BGA フォーラム (`https://hu.boardgamearena.com/forum/viewtopic.php?p=228268`)。

### 4. D074 王家の木材（Royal Wood）— `needs_resolution` 維持（誤モデル撤去・V01/V02待ち）
- **確定した意味論**：
  - コスト：食料1、印刷点：0、前提条件なし、`played_area`、BGA 強カードBAN対象（`Gamehelpagricola` 確認済み）。
  - アクションスペース「農場拡充（Farm Expansion）」を使用するか、進歩（大進歩・小進歩）を建設した自分の手番の終わりに、それらのアクションで実際に支払った木材2につき木材1（切り捨て）を払い戻す。
  - **重要訂正**：旧仕様 `D074.json` は `passive` の `discount_cost` としてモデル化していたが、**事前割引ではなく手番終了時の事後払い戻し**である（例：木材4では5木部屋を建てられない）。語彙運用ルール5に従い誤った `discount_cost` を撤去し `effects: null` でフェイルクローズ化した。
  - **補足（複合アクション時の合算）**：同一手番内で「農場拡充」の部屋＋厩や、コンボによる複数該当アクションで木材を支払った場合、原文「paid during those actions」から当該手番の対象アクション合計支払木材で `floor(total / 2)` を算出する解釈が自然（単一農場拡充内の部屋＋厩合算は確実）。
- **残ブロッカー**：
  - **V01（`on_turn_end` トリガー）** および **V02（当該手番の対象アクションで支払った木材総数カウント式）** が現行語彙・エンジンに未実装。
- **典拠**：Compendium v4.1、BGA Wiki (`https://agricola.cloudfree.jp/?p=2847`)、BGA 公式ヘルプ (`https://en.doc.boardgamearena.com/Gamehelpagricola`)、BGA バグ報告 `#122782` (`https://lv.boardgamearena.com/bug?id=122782`)。

## 2026-12-13 C帯 `needs_resolution` バッチ C1-5 出典調査の移植（C087/C093/C100/C104/C110）

**移植時の注記**：以下の出典照合・確認日・解釈は元 PR #1167 の調査記録を引き継いだもの。この移植環境では外部出典にアクセスできず独立再確認していない。公式ルール・付録は一般ルールの一次出典であり、Compendium・wiki・フォーラムは二次資料、BGAバグ報告は BGA 上の裁定であって印刷カードの一次出典ではない。カード固有の印刷原文の一次照合は別途必要。

Lane-C Batch C1-5 として、未着手の `needs_resolution` 5枚（`C087`・`C093`・`C100`・`C104`・`C110`）について、Lookout 公式ルールブック・公式付録、Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki、BGA フォーラム／バグ報告を照合した。`AGENTS.md` §6 に従い、カード原文や公式PDFの逐語抜粋は収録しない。5枚とも既存語彙・エンジン基盤の不足（および `C104` の5回目以降使用の未確定）があるため、フェイルクローズ方針に従い全5枚 `needs_resolution` を維持した。

### 1. C087 左官屋（Mason、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ時に石の部屋1つをこのカード上に置く。所有者が**石の家かつ4部屋以上**になった後、いつでも（ゲーム中1回限り・任意）建築資材を支払わずにその石の部屋を農場へ追加できる。配置先は公式ルールブック pp.7–8 の通常の部屋建設規則（既存部屋と辺で直交隣接する未使用の農場マス）に従う。
- **残るブロッカー（語彙・基盤のみ）**：
  - V07：カード上に石の部屋タイルを保管・消費する操作（`add_to_card_storage` / `item_kind: "stone_room"`）が現行語彙・エンジン未登録。
  - V10：`anytime` フリーアクション受付窓（手番境界・取消境界・決定論的再演）が未整備（`A071`/`C018`/`C057` と同一のフェイルクローズ条件）。
- **出典**：
  - Lookout 公式ルールブック pp.7–8（部屋建設規則）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C087 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C087）: https://agricola.cloudfree.jp/?p=3002
  - BGA バグ報告 #111642（開発者 `not a bug` 判定：石の家＋4部屋以上の双方が必要）: https://br.boardgamearena.com/bug?id=111642

### 2. C093 内地管理者（Inner Districts Director、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者が基本累積スペース「森林」または「粘土坑」を使うたび、任意で一般ストックから石材1をもう片方のスペースへ置くことができる。石材を置いた場合に限り、すぐに未配置の人物1人を通常の合法スペースへ追加配置できる（石材を置かない場合は追加配置不可）。Compendium v4.1 の明示裁定により、**同一手番内で2回連鎖使用**できる（例：森林使用→粘土坑へ石1→即座に粘土坑へ2人目を配置して粘土＋石1を取得→森林へ石1→即座に3人目を配置）。
- **残るブロッカー（語彙・基盤のみ）**：
  - V03：対となる累積スペースへ異種品物（石材）を置く操作（`add_good_to_accumulation` + `other_of_pair(["forest","clay_pit"])`）および累積スペースの異種品物保持が未実装。
  - V02/V05：未配置人物の即時追加配置窓（`has_unplaced_person` + `place_unplaced_person`、同一手番内連鎖を含む）が未実装（`C003`/`C130` と同一）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C093 項・同一手番2回使用可の注釈）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C093）: https://agricola.cloudfree.jp/?p=2996

### 3. C100 使用人頭（Butler、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ前提条件はなく、ラウンド12〜14でも職業としてプレイ可能（ただし得点ボーナスは得られない）。ラウンド11以前にプレイしており、かつ最終得点計算時に**家の部屋数が家族人数を厳密に上回っている**（`rooms > people`、同数は不可）場合にボーナス4点を得る。石の家ボーナス重複制限の対象外。
- **残るブロッカー（語彙・基盤のみ）**：
  - V02：最終得点計算時（`end_scoring`）に「当該カードをラウンド11以前にプレイしたか（`played_round <= 11`）」を評価する述語およびカードごとのプレイラウンド追跡が現行語彙・エンジン未登録（現行の `round_number` は `n`/`min` のみ、`round_in` は現在ラウンド判定）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C100 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C100）: https://agricola.cloudfree.jp/?p=2989

### 4. C104 コレクター（Collector、職業）— 10種品物確定・5回目以降使用の未確定および語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者専用のアクションスペースとなる。1/2/3/4回目の使用時に物乞いカード1枚（-3点）と、任意の異なる種類の品物6/7/8/9個を得る。選択可能な「品物（Goods）」は2016年改訂版公式付録 p.3 および BGA フォーラム（`t=24008`）により、**木材・レンガ・葦・石材・小麦・野菜・食料・羊・猪・牛の全10種**と確定（2011年旧版プレイテスト文言と異なり食料を含む）。
- **未確定事項（5回目以降の使用可否・挙動）**：公式ルール・付録・Compendium v4.1・BGA wiki・BGA バグ報告のいずれにも5回目以降の使用時の挙動が明記されていないため、推測せず保留とする。
  1. **選択肢1（4回上限・5回目以降は使用不可）**：根拠【中】。カード文面が「1/2/3/4回目」のみを規定し、「4回目以降（`4th+`）」やフォールバックを記していない。
  2. **選択肢2（5回目以降も使用可能だが物乞い1枚のみ・品物0個、MQ-13 暫定既定）**：根拠【弱】。分類作業時の暫定既定であり、公式・BGA の裏付けがない。
  3. **選択肢3（5回目以降も物乞い1枚＋異種品物9個で上限固定）**：根拠【弱】。他カードで上限固定を示す `4+` 表記がない。
- **残るブロッカー（語彙・基盤）**：
  - V13：所有者専用のカードアクションスペース（`grant_card_action_space`, `visibility: "owner_only"`、`D023`/`E161` と同一）。
  - V11：物乞いカードの直接獲得（`gain_begging_marker`）。
  - V02：ゲーム内スペース使用回数カウンタ（`space_use_count_this_game`）および10種品物からの異種N個選択。
- **出典**：
  - Lookout 公式付録 p.3（Goods 定義：10種）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C104 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C104）: https://agricola.cloudfree.jp/?p=2985
  - BGA フォーラム（`t=24008`、食料を含む全10種の選択可否）: https://tr.boardgamearena.com/forum/viewtopic.php?t=24008

### 5. C110 自家醸造師（Home Brewer、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：各収穫の**畑フェイズ終了後**（給餌フェイズ開始前）に、任意で各収穫1回限り、個人ストックの小麦ちょうど1つを**食料3**または**ボーナス1点**のいずれかに変換できる。畑フェイズ直後のため、その収穫で畑から得た小麦を消費でき、得た食料3を直後の給餌フェイズに使用できる。
- **残るブロッカー（語彙・基盤のみ）**：
  - V01：畑フェイズ後・給餌フェイズ前のトリガー `after_field_phase` が現行語彙・エンジン未登録（`C054` と同一ブロッカー。仕様JSONでは `C054` の先例に従い暫定的に `harvest_feeding` で近似しているため、`after_field_phase` 登録・実装まで `needs_resolution` を維持）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C110 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C110）: https://agricola.cloudfree.jp/?p=2979

### 5. D082 狩りの記念品（Hunting Trophy）— `needs_resolution` 維持（大幅誤記修正・V08構造化＋V04待ち）
- **確定した意味論**：
  - プレイコスト：猪1頭をサプライへ返す、または調理する（調理を選ぶ場合は調理進歩が必要で通常の食料を得る）。印刷点：1、前提条件なし、`played_area`。
  - 効果1：アクションスペース「家の建て直し（House Redevelopment）」で建設する**大小進歩**のコストを、**任意の建築資材合計1つ**軽減する（Compendium v4.1 裁定：大進歩・小進歩とも対象、ただし `C096` 商人でプレイした進歩は対象外；BGA バグ報告 `#129004` 開発者回答：改築自体のコストは軽減しない）。
  - 効果2：アクションスペース「農場の再開発（Farm Redevelopment）」で建設する柵のコストを**合計木材3**軽減する（下限0）。
  - **重要訂正**：旧仕様 `D082.json` および `D082-renovation-discount` テストは、効果1を `substitute_cost`（各建築資材1をレンガへ代替）と誤記し、効果2も `substitute_cost`（木→木）としていた。正しくはどちらもコスト**軽減（`discount_cost`）**であり、レンガ代替ではない。誤記を撤去し `effects: null` でフェイルクローズ化、テスト契約も修正した。
- **構造化と残ブロッカー**：
  - `play.cost_expr` に既存 V08 閉鎖語彙 `return_or_cook_animal(boar, 1)` を記録（台帳 `cost=unknown` のため `play.cost: null` は V08 規則どおり維持）。なお調理コスト支払い時の調理ボーナス系カード連動（BGA フォーラム `t=44908`）はエンジン実装時に検証が必要。
  - **V04（`discount_cost` 拡張）** の「家の建て直し」経由の進歩限定・所有者選択の任意建築資材1軽減、および「農場の再開発」経由の柵限定・木材3軽減が現行語彙・エンジンに未実装。
- **典拠**：Compendium v4.1、BGA Wiki (`https://agricola.cloudfree.jp/?p=2839`)、BGA バグ報告 `#129004` (`https://br.boardgamearena.com/bug?id=129004`)、BGA フォーラム `t=44908` (`https://forum.boardgamearena.com/viewtopic.php?t=44908`)。

## 2026-12-13 C帯 `needs_resolution` バッチ C1-5 出典調査の移植（C087/C093/C100/C104/C110）

**移植時の注記**：以下の出典照合・確認日・解釈は PR #1669（調査の原点は PR #1167、経由は PR #1223 → PR #1231）の記録を引き継いだもの。この移植環境では外部出典にアクセスできず独立再確認していない。公式ルール・付録は一般ルールの一次出典であり、Compendium・wiki・フォーラムは二次資料、BGAバグ報告は BGA 上の裁定であって印刷カードの一次出典ではない。カード固有の印刷原文の一次照合は別途必要。

Lane-C Batch C1-5 として、未着手の `needs_resolution` 5枚（`C087`・`C093`・`C100`・`C104`・`C110`）について、Lookout 公式ルールブック・公式付録、Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki、BGA フォーラム／バグ報告を照合した。`AGENTS.md` §6 に従い、カード原文や公式PDFの逐語抜粋は収録しない。5枚とも既存語彙・エンジン基盤の不足（および `C104` の5回目以降使用の未確定）があるため、フェイルクローズ方針に従い全5枚 `needs_resolution` を維持した。

### 1. C087 左官屋（Mason、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ時に石の部屋1つをこのカード上に置く。所有者が**石の家かつ4部屋以上**になった後、いつでも（ゲーム中1回限り・任意）建築資材を支払わずにその石の部屋を農場へ追加できる。配置先は公式ルールブック pp.7–8 の通常の部屋建設規則（既存部屋と辺で直交隣接する未使用の農場マス）に従う。
- **残るブロッカー（語彙・基盤のみ）**：
  - V07：カード上に石の部屋タイルを保管・消費する操作（`add_to_card_storage` / `item_kind: "stone_room"`）が現行語彙・エンジン未登録。
  - V10：`anytime` フリーアクション受付窓（手番境界・取消境界・決定論的再演）が未整備（`A071`/`C018`/`C057` と同一のフェイルクローズ条件）。
- **出典**：
  - Lookout 公式ルールブック pp.7–8（部屋建設規則）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C087 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C087）: https://agricola.cloudfree.jp/?p=3002
  - BGA バグ報告 #111642（開発者 `not a bug` 判定：石の家＋4部屋以上の双方が必要）: https://br.boardgamearena.com/bug?id=111642

### 2. C093 内地管理者（Inner Districts Director、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者が基本累積スペース「森林」または「粘土坑」を使うたび、任意で一般ストックから石材1をもう片方のスペースへ置くことができる。石材を置いた場合に限り、すぐに未配置の人物1人を通常の合法スペースへ追加配置できる（石材を置かない場合は追加配置不可）。Compendium v4.1 の明示裁定により、**同一手番内で2回連鎖使用**できる（例：森林使用→粘土坑へ石1→即座に粘土坑へ2人目を配置して粘土＋石1を取得→森林へ石1→即座に3人目を配置）。
- **残るブロッカー（語彙・基盤のみ）**：
  - V03：対となる累積スペースへ異種品物（石材）を置く操作（`add_good_to_accumulation` + `other_of_pair(["forest","clay_pit"])`）および累積スペースの異種品物保持が未実装。
  - V02/V05：未配置人物の即時追加配置窓（`has_unplaced_person` + `place_unplaced_person`、同一手番内連鎖を含む）が未実装（`C003`/`C130` と同一）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C093 項・同一手番2回使用可の注釈）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C093）: https://agricola.cloudfree.jp/?p=2996

### 3. C100 使用人頭（Butler、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ前提条件はなく、ラウンド12〜14でも職業としてプレイ可能（ただし得点ボーナスは得られない）。ラウンド11以前にプレイしており、かつ最終得点計算時に**家の部屋数が家族人数を厳密に上回っている**（`rooms > people`、同数は不可）場合にボーナス4点を得る。石の家ボーナス重複制限の対象外。
- **残るブロッカー（語彙・基盤のみ）**：
  - V02：最終得点計算時（`end_scoring`）に「当該カードをラウンド11以前にプレイしたか（`played_round <= 11`）」を評価する述語およびカードごとのプレイラウンド追跡が現行語彙・エンジン未登録（現行の `round_number` は `n`/`min` のみ、`round_in` は現在ラウンド判定）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C100 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C100）: https://agricola.cloudfree.jp/?p=2989

### 4. C104 コレクター（Collector、職業）— 10種品物確定・5回目以降使用の未確定および語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者専用のアクションスペースとなる。1/2/3/4回目の使用時に物乞いカード1枚（-3点）と、任意の異なる種類の品物6/7/8/9個を得る。選択可能な「品物（Goods）」は2016年改訂版公式付録 p.3 および BGA フォーラム（`t=24008`）により、**木材・レンガ・葦・石材・小麦・野菜・食料・羊・猪・牛の全10種**と確定（2011年旧版プレイテスト文言と異なり食料を含む）。
- **未確定事項（5回目以降の使用可否・挙動）**：公式ルール・付録・Compendium v4.1・BGA wiki・BGA バグ報告のいずれにも5回目以降の使用時の挙動が明記されていないため、推測せず保留とする。
  1. **選択肢1（4回上限・5回目以降は使用不可）**：根拠【中】。カード文面が「1/2/3/4回目」のみを規定し、「4回目以降（`4th+`）」やフォールバックを記していない。
  2. **選択肢2（5回目以降も使用可能だが物乞い1枚のみ・品物0個、MQ-13 暫定既定）**：根拠【弱】。分類作業時の暫定既定であり、公式・BGA の裏付けがない。
  3. **選択肢3（5回目以降も物乞い1枚＋異種品物9個で上限固定）**：根拠【弱】。他カードで上限固定を示す `4+` 表記がない。
- **残るブロッカー（語彙・基盤）**：
  - V13：所有者専用のカードアクションスペース（`grant_card_action_space`, `visibility: "owner_only"`、`D023`/`E161` と同一）。
  - V11：物乞いカードの直接獲得（`gain_begging_marker`）。
  - V02：ゲーム内スペース使用回数カウンタ（`space_use_count_this_game`）および10種品物からの異種N個選択。
- **出典**：
  - Lookout 公式付録 p.3（Goods 定義：10種）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C104 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C104）: https://agricola.cloudfree.jp/?p=2985
  - BGA フォーラム（`t=24008`、食料を含む全10種の選択可否）: https://tr.boardgamearena.com/forum/viewtopic.php?t=24008

### 5. C110 自家醸造師（Home Brewer、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：各収穫の**畑フェイズ終了後**（給餌フェイズ開始前）に、任意で各収穫1回限り、個人ストックの小麦ちょうど1つを**食料3**または**ボーナス1点**のいずれかに変換できる。畑フェイズ直後のため、その収穫で畑から得た小麦を消費でき、得た食料3を直後の給餌フェイズに使用できる。
- **残るブロッカー（語彙・基盤のみ）**：
  - V01：畑フェイズ後・給餌フェイズ前のトリガー `after_field_phase` が現行語彙・エンジン未登録（`C054` と同一ブロッカー。仕様JSONでは `C054` の先例に従い暫定的に `harvest_feeding` で近似しているため、`after_field_phase` 登録・実装まで `needs_resolution` を維持）。
- **出典**：
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C110 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1
  - BGA アグリコラカード情報 wiki（C110）: https://agricola.cloudfree.jp/?p=2979

## 2026-12-14 Lane-C Batch C3-4：`D162`〜`D166` 一次出典照合・仕様整理

対象5枚（`D162` レンガ焼き・`D163` 旅する壁職人・`D164` ペット育成人・`D165` 猪追い・`D166` 厩の乳搾り、いずれも 4人戦専用職業 `2: no, 3: no, 4: yes`、コストなし、前提なし、印刷0点）について、2016年改訂版 Lookout 公式付録・Unofficial Compendium v4.1・BGA wiki・BGA ヘルプ/バグ報告を照合した。出典間の食い違いは0件。フェイルクローズ方針に従い、既存語彙で近似なく表現できる `D164` のみ `bga_checked` へ昇格し、残り4枚は `needs_resolution` を維持して確定済みルール解釈と未整備の語彙・エンジン基盤／細部論点を分離記録した。

| ID | カード名 | 判定 | 確定したルール解釈（要点） | 残ブロッカー / 未確定論点 |
|---|---|---|---|---|
| `D162` | レンガ焼き（Clay Firer） | `needs_resolution` 維持 | プレイ時即時レンガ2。以後いつでもレンガ2→石1またはレンガ3→石2に変換可（回数制限なし・連続適用可）。 | **V10**（`anytime` フリーアクション受付窓・取消境界・再演ハッシュ）＋ **V04**（`multi_rate_exchange`）未実装。 |
| `D163` | 旅する壁職人（Journeyman Bricklayer） | `needs_resolution` 維持 | プレイ時即時石2。他プレイヤーが石の家に改築するか石の部屋を建設するたび石1（自分の改築・建設やレンガ改築では不発）。 | **V01/V02**（他プレイヤーの `after_renovation`＋`renovation_target_is: stone` / `after_room_construction`＋`house_is: stone`）未実装。**細部論点**: 他者が1アクションで石の部屋を2部屋以上建設した場合の付与単位（案A: 部屋ごと＝改訂版標準文言 "builds a stone room" 準拠・有力 / 案B: アクションごと＝1回のみ、BGA実機挙動未確認）。 |
| `D164` | ペット育成人（Pet Grower） | **`bga_checked` 昇格** | 家畜累積スペース（`sheep_market` / `pig_market` / `cattle_market`）使用・収容解決後（`after_event`）に自宅内家畜が0頭（`no_animals_in_home`）なら羊1を得る（空の累積スペース使用も有効）。 | なし（語彙 `after_worker_space` + `worker_space_used` + `no_animals_in_home` + `gain_resource` で完全表現可能。なお `src/cards/band_d.rs` に実装ありだが、`data/bga-card-base-ledger.csv` の `implementation_status` 同期は別PRで実施）。参考：BGA Bug `#122453`（Animal Tamer 併用時の挙動報告）は開発者回答なしの自動クローズにつき弱い傍証とし、公式文言どおり自宅内（全室含む）に家畜がいれば不発とする。 |
| `D165` | 猪追い（Pig Stalker） | `needs_resolution` 維持 | 家畜累積スペース使用時、その直上または直下のアクションスペースの少なくとも一方を自分の人物が占有していれば猪1（`boar`）を追加獲得（上下両方占有でも最大1頭・他者占有は無効）。BGA 4+ weak banlist 掲載を確認。 | **V03**（`adjacent_vertical_spaces`）および2次元アクションボード隣接トポロジ未実装。**盤面配置論点**: 物理2016ボードとBGA盤面でラウンドスペースの上下隣接関係が異なる可能性（`B120` 掃除屋と同構造）があり、2026-12-04 の BGA 優先方針に基づき BGA 4人戦盤面の上下隣接テーブルを正式定義する必要がある。 |
| `D166` | 厩の乳搾り（Stable Milker） | `needs_resolution` 維持 | 同一自分の手番中に厩を2棟以上建設するたび牛1（`cattle`）を追加獲得（3〜4棟建てても1頭のみ、別手番に1棟ずつは不発、通常アクション＋カード効果の合算を含む）。 | **V01**（`on_turn_end` / 1手番1回上限）＋ **V02**（`stables_built_this_turn` 手番累積カウンタ）未実装。既存の `after_stable_built` + `stables_built_on_own_turn` のみでは同一手番内の複数イベント合算と2棟目・3棟目の二重発火防止を近似なしに表現できないため `needs_resolution` 維持。 |

### 参照出典（`D162`〜`D166`）

- Lookout Games 2016年改訂版 公式ルールブック／付録：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf` / `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
- Consul Dirigens デッキ人数適格規則：`https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf`
- Agricola Revised Edition Unofficial Compendium v4.1：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
- BGA アグリコラカード情報 wiki：`https://agricola.cloudfree.jp/?p=2759`（D162）、`?p=2758`（D163）、`?p=2757`（D164）、`?p=2756`（D165）、`?p=2755`（D166）
- BGA ヘルプ（4+ weak banlist）：`https://en.doc.boardgamearena.com/Gamehelpagricola`
- BGA バグ報告（補助参考）：`https://en.boardgamearena.com/bug?id=115259`（D162）、`https://es.boardgamearena.com/bug?id=122453`（D164・自動クローズ）

## 2026-12-14 Lane-C バッチ C3-7（E152 / E162 / E164 / E166）一次出典照合と語彙・基盤ブロッカー整理

E帯の職業4枚（`E152` / `E162` / `E164` / `E166`）について、Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 収録URL）・BGA バグ報告を照合し、確定済みルール意味論と残存する語彙・エンジン基盤ブロッカーを分離記録した。`E162` 起業家は `src/cards/counter_cards.rs` の `StartRoundCardChoice` 効果と `src/card_events/counter_card_tests.rs` のテストにより実装・検証済みのため `review.status: "bga_checked"` へ昇格（1枚）。`E152` / `E164` / `E166` は語彙・エンジン基盤が未実装のためフェイルクローズ原則で `review.status: "needs_resolution"` を維持（`bga_checked` 昇格は 1枚、未昇格 3枚）。

### 確定済み出典
- Agricola (Revised Edition) Unofficial Compendium v4.1（p.44 ほか）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA 向け日本語 Wiki（台帳 URL）:
  - `E152` バーゲンハンター: `https://agricola.cloudfree.jp/?p=2601`
  - `E162` 起業家: `https://agricola.cloudfree.jp/?p=2591`
  - `E164` 山の耕作者: `https://agricola.cloudfree.jp/?p=2589`
  - `E166` 肉焼き名人: `https://agricola.cloudfree.jp/?p=2587`
- BGA バグ報告（`E152` 傍証）: `https://et.boardgamearena.com/bug?id=177741`（2025-07-27）

### カード別整理

1. **E152 バーゲンハンター（Bargain Hunter）— `needs_resolution` 維持**
   - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、所有者の個人ストックから食料1を4人戦累積スペース「小劇場（Traveling Players）」上へ置くことで、手札の小進歩1枚を通常コスト（および前提条件）を支払ってプレイできる。BGA バグ報告 `#177741` により、本効果は文字通りの `"Minor Improvement"` アクション付与ではなく直接プレイであり、小進歩アクション置換系カード（例：`C140` Packaging Artist）とは連動しない。
   - **残存ブロッカーと選択肢**:
     - (A) `V03 add_good_to_accumulation`（`source: "owner"` で累積スペースへ食料1を移す操作）と `G-06`（`small_theater` / `traveling_players` の `src/model.rs` 登録統一）が未実装。
     - (B) 文字通りの小進歩アクション（`grant_action: minor_improvement`）と直接プレイ（`play_minor_improvement_direct`）を区別する語彙が未定義。
     - (C) `round_start` で任意支払いと手札選択を受ける `PendingDecision` チャネルが未実装。
   - **契約更新**: `E152.json` は `effects: null` を維持しつつ `bga.references` に BGA `#177741` を追加、`data/bga-card-tests/E152.json` に使用・食料不足・非アクション置換の3ケースを追加。

2. **E162 起業家（Entrepreneur）— `bga_checked` へ昇格（実装・テスト済み）**
  - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、個人ストックから食料1をこのカード上へ移動するか、このカード上の食料1を一般ストックへ破棄できる。どちらかを行った場合、現在所持数が0の建築資材（`wood` / `clay` / `reed` / `stone`）から1種を選んで1個得る。4種すべてを1個以上所持している場合でも、将来の破棄に備えた移動・破棄自体は実行可能で建築資材の獲得は0。カード上の食料は個人ストック外であり給餌等に流用できない。
  - **実装**: `src/cards/counter_cards.rs` の `StartRoundCardChoice { food_move_amount: 1, food_discard_amount: 1 }` により `round_start` の選択、カード上食料の移動/破棄、および所持していない建築資材1種の獲得を表現。`src/card_events/counter_card_tests.rs` に `e162_moves_food_then_grants_a_missing_building_resource` 等のテストがあり、`review.status: "bga_checked"`、`implementation_status: "tested"`、`unresolved_fields: []` と一致。従来の `V07`/`V02`/`round_start` の語彙・基盤はこのカウンターカード機構で実現済み。
  - **契約更新**: `data/bga-card-tests/E162.json` に `E162-no-food-anywhere` を追加・`E162-all-types` の食料差分を明記。

3. **E164 山の耕作者（Mountain Plowman）— `needs_resolution` 維持**
   - **確定したルール意味論**: 畑タイルを1枚以上「耕す（plow）」たびに（農地・耕作スペースや鋤系カード等を含む）、そのとき耕した畑タイル1枚につき羊1を強制獲得する（収容・調理・逃がしは通常ルール準拠）。耕作以外の手段での畑獲得（畑扱いカード等）では発動しない。
   - **残存ブロッカーと選択肢**:
     - `V01` 提案トリガー `after_field_plowed`（非耕作の畑獲得を除外）が語彙提案段階・エンジン未実装。既存の `after_field_gained` で昇格すると非耕作の畑獲得を誤って拾う近似となるため `needs_resolution` を維持。
   - **契約更新**: `E164.json` の `unresolved_fields` を V01 `after_field_plowed` に統一し、`data/bga-card-tests/E164.json` に `E164-non-plow-field-excluded` を追加。

4. **E166 肉焼き名人（Roastmaster）— `needs_resolution` 維持**
   - **確定したルール意味論**: 対象は4人戦累積スペース「小劇場（Traveling Players）」と「漁（Fishing）」。`E152`・`E166` の日英本文対照および BGA `#177741` により、日本語 BGA wiki の「小劇場」が英語 `"Traveling Players"` と同一スペースであることを確認した。使用前の当該スペース上に食料が1以上あるとき、任意でちょうど1食料をもう一方のスペースへ移し（所有者が受け取る通常食料は `N` から `N-1` へ減少）、牛1を得る（使用前0個では不可）。
   - **残存ブロッカーと選択肢**:
     - (A) `V03` 累積スペース間移動（`move_good_between_accumulations` / `other_of_pair`）および使用前累積数判定（`before_event` の `accumulation_at_least: 1` と `N -> N-1` 獲得差し引き）が提案段階・未実装。
     - (B) `G-06` 4人戦スペースID（`small_theater` vs `traveling_players`）の `src/model.rs` 登録統一が未完（仕様JSON側は `docs/bga-card-effect-vocabulary.md` 方針どおり `small_theater` を保持）。
   - **契約更新**: `E166.json` の `effects[0].snapshot` を `after_event` → `before_event` に修正し、`data/bga-card-tests/E166.json` に `N -> N-1` 差分と `E166-declined` を追加。

## 2026-12-14 Lane-C Batch C4-2：`D018` / `D088` / `D089` / `D122` / `D147` の一次出典照合・仕様確定記録（Issue #1238）

対象5枚（`D018` 蒸気鋤、`D088` 石臼職人、`D089` 厩番、`D122` 粘土運搬人、`D147` 罠づくり）について、2016年改訂版 Lookout 公式ルールブック／付録、Agricola Revised Edition Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki（台帳記載 URL）、および BGA バグ報告・フォーラム裁定を照合した。旧 PR #1205 の内容を現在の main へ移植し、判断確定済み項目から仕様 JSON・テスト契約・ルール判断記録を再作成した。`D089` はルール意味論・語彙ともに確定し `bga_checked` へ昇格、残り4枚は意味確定のうえ語彙・基盤待ち（V01/V05・V04・V10・V09）で `needs_resolution` を維持する。

### 1. `D018` 蒸気鋤 — `needs_resolution` 維持（意味確定・V01/V05 語彙ブロッカー）

- **確定した仕様**:
  - 種別: 小進歩、コスト: 木1・食1、前提: なし、印刷点: 1点。
  - 効果: **各帰宅フェイズの直後**、任意で木材2・食料1を支払い、人物を配置せずに農地1を耕せる（`plow_field` 操作相当）。**各ラウンド1回まで**。
- **語彙・基盤ブロッカー（V01/V05）**:
  - 帰宅フェイズ直後トリガー（`after_return_home`）が `docs/bga-card-effect-vocabulary.md` およびエンジンに未定義。
  - コスト付き・人物なし耕作操作（`plow_field` + `cost` + `without_person`）が中核語彙・エンジンに未整備。
- **出典**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2903`
  - Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki 英語一覧: `https://agricola.cloudfree.jp/cardlist_en/`

### 2. `D088` 石臼職人 — `needs_resolution` 維持（意味確定・V04 語彙ブロッカー）

- **確定した仕様**:
  - 種別: 職業、コスト: なし、前提: なし、印刷点: 0点。
  - 効果1（プレイ時）: 即座に小麦1を得る。
  - 効果2（常時・任意）: 柵・厩・部屋の建設、または改築を行うたび、**その建設種別ごとに**最大2つまで、建築資材（木・粘土・葦・石）を小麦1で代用できる。混合支払いも可能（例: 部屋建設で木2を小麦2に置換、または木1・粘土1を小麦2に置換等）。
- **語彙・基盤ブロッカー（V04）**:
  - 動的な代用選択（建設資材の種類・個数を所有者が明示し、選択プラン全体をアクション解決まで担保する）を表現する `substitute_cost` 操作の `per_build_type`、`max_substitutions`、混合支払い検証が中核語彙・エンジンに未整備。
- **出典**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2833`
  - Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki 英語一覧: `https://agricola.cloudfree.jp/cardlist_en/`

### 3. `D089` 厩番 — `bga_checked` 昇格（意味確定・語彙充足）

- **確定した仕様**:
  - 種別: 職業、コスト: なし、前提: なし、印刷点: 0点。
  - 効果: **柵を1本以上建設するアクション（イベント）ごとに1回**、任意で木材コスト0で厩1を建設できる（柵1本ごとではない）。Compendium v4.1 および BGA wiki で一致確認済み。
- **語彙充足**: 既存の `after_fence_build` + `build_stable(wood_cost=0)` + `optional: true` + `frequency: every_fence_build_action` で近似なく表現可能。
- **出典**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2832`
  - Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki 英語一覧: `https://agricola.cloudfree.jp/cardlist_en/`

### 4. `D122` 粘土運搬人 — `needs_resolution` 維持（意味確定・V10 語彙ブロッカー）

- **確定した仕様**:
  - 種別: 職業、コスト: なし、前提: なし、印刷点: 0点。
  - 効果1（プレイ時）: 即座にレンガ2を得る。
  - 効果2（常時・任意・各ラウンド1回）: **いつでも**（任意のフェイズ・手番中・手番外を問わず）、食料2を支払ってレンガ2を得る。
- **語彙・基盤ブロッカー（V10）**:
  - `anytime`（フリーアクション窓）トリガーが中核語彙・エンジンに未定義（`docs/bga-card-effect-vocabulary.md` の V10 提案段階）。
  - 繰り返し可能な交換アクション（`exchange`、`once_per_round`）の正式化・検証が未整備。
- **出典**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2799`
  - Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4.1`
  - BGA wiki 英語一覧: `https://agricola.cloudfree.jp/cardlist_en/`
- **2026-12-14 追記（語彙正規化）**: `#1355` の D122 再作成後も**テスト契約側**に残っていた退役エイリアス `brick`（正: `clay`、Issue #423）を `clay` へ正規化した。対象は `data/bga-card-tests/D122.json` の `setup` キー `brick` → `clay`、`brick_delta` → `clay_delta`、`action.gain.good` → `clay`、`notes` の表記。`data/bga-card-specs/D122.json` は `#1355` の `give` / `receive`（`{"food": 2}` / `{"clay": 2}`）形式をそのまま採用し、本ブランチ独自の `pay` / `gain` 形式は採らない。意味論・`review.status`（`needs_resolution`）・`unresolved_fields`・テストケースID（`D122-on-play-gain-brick` 等）は変更していない（ID は台帳・参照側との互換のため据え置き）。これにより `python3 scripts/run_script_tests.py` の `tests/test_bga_card_vocabulary.py` 2 件の失敗（`main` 由来）が解消する。Rust 側（`src/`）は本カード未実装のため変更なし。

  - **同時に正規化した main 由来の残存違反（3件）**: `origin/main` の時点で同テストが既に失敗していた以下も、Issue #423 の正本表記へ揃えた（いずれも表記のみの変更で、意味論・`review.status`・`unresolved_fields`・テストケースID は不変）。
    - `data/bga-card-specs/C157.json`: `effects[0].duration` の `persistent` → `permanent`
    - `data/bga-card-specs/D048.json`: `effects[0].duration` の `persistent` → `permanent`
    - `data/bga-card-specs/E168.json`: `effects[0].steps[1].params.good` の `wild_boar` → `boar`
    - 結果: `python3 scripts/run_script_tests.py` は 410 件すべて成功（`main` では 2 failures）。

### 5. `D147` 罠づくり — `needs_resolution` 維持（意味確定・V09 語彙ブロッカー）

- **確定した仕様**:
  - 種別: 職業、コスト: なし、前提: なし、印刷点: 0点、3-4人用適格（2人不可）。
  - 効果: **日雇い労働者を使用するたび**、次の3ラウンドのラウンドスペース上に順に食料1・食料1・猪1を置き、各ラウンド開始時にその資源を獲得する。ラウンド14を超える分（R15以上）は捨てられる（`overflow: discard`）。同一ラウンドで複数回日雇いを使った場合は**重ね置き可**（スタックする）。
- **語彙・基盤ブロッカー（V09）**:
  - 未来ラウンドのスペースへ資源を予約配置し、ラウンド開始時に自動獲得する操作（`schedule_future_round_resources` 相当、`overflow: discard`、`stackable: true`）が中核語彙・エンジンに未整備。
- **出典**:
  - BGA wiki: `https://agricola.cloudfree.jp/?p=2774`
  - Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
  - BGA wiki 英語一覧: `https://agricola.cloudfree.jp/cardlist_en/`

## 2026-12-14 Lane-C Batch C3-4：`D162`〜`D166` 一次出典照合・仕様整理

対象5枚（`D162` レンガ焼き・`D163` 旅する壁職人・`D164` ペット育成人・`D165` 猪追い・`D166` 厩の乳搾り、いずれも 4人戦専用職業 `2: no, 3: no, 4: yes`、コストなし、前提なし、印刷0点）について、2016年改訂版 Lookout 公式付録・Unofficial Compendium v4.1・BGA wiki・BGA ヘルプ/バグ報告を照合した。出典間の食い違いは0件。フェイルクローズ方針に従い、既存語彙で近似なく表現できる `D164` のみ `bga_checked` へ昇格し、残り4枚は `needs_resolution` を維持して確定済みルール解釈と未整備の語彙・エンジン基盤／細部論点を分離記録した。

| ID | カード名 | 判定 | 確定したルール解釈（要点） | 残ブロッカー / 未確定論点 |
|---|---|---|---|---|
| `D162` | レンガ焼き（Clay Firer） | `needs_resolution` 維持 | プレイ時即時レンガ2。以後いつでもレンガ2→石1またはレンガ3→石2に変換可（回数制限なし・連続適用可）。 | **V10**（`anytime` フリーアクション受付窓・取消境界・再演ハッシュ）＋ **V04**（`multi_rate_exchange`）未実装。 |
| `D163` | 旅する壁職人（Journeyman Bricklayer） | `needs_resolution` 維持 | プレイ時即時石2。他プレイヤーが石の家に改築するか石の部屋を建設するたび石1（自分の改築・建設やレンガ改築では不発）。 | **V01/V02**（他プレイヤーの `after_renovation`＋`renovation_target_is: stone` / `after_room_construction`＋`house_is: stone`）未実装。**細部論点**: 他者が1アクションで石の部屋を2部屋以上建設した場合の付与単位（案A: 部屋ごと＝改訂版標準文言 "builds a stone room" 準拠・有力 / 案B: アクションごと＝1回のみ、BGA実機挙動未確認）。 |
| `D164` | ペット育成人（Pet Grower） | **`bga_checked` 昇格** | 家畜累積スペース（`sheep_market` / `pig_market` / `cattle_market`）使用・収容解決後（`after_event`）に自宅内家畜が0頭（`no_animals_in_home`）なら羊1を得る（空の累積スペース使用も有効）。 | なし（語彙 `after_worker_space` + `worker_space_used` + `no_animals_in_home` + `gain_resource` で完全表現可能。なお `src/cards/band_d.rs` に実装ありだが、`data/bga-card-base-ledger.csv` の `implementation_status` 同期は別PRで実施）。参考：BGA Bug `#122453`（Animal Tamer 併用時の挙動報告）は開発者回答なしの自動クローズにつき弱い傍証とし、公式文言どおり自宅内（全室含む）に家畜がいれば不発とする。 |
| `D165` | 猪追い（Pig Stalker） | `needs_resolution` 維持 | 家畜累積スペース使用時、その直上または直下のアクションスペースの少なくとも一方を自分の人物が占有していれば猪1（`boar`）を追加獲得（上下両方占有でも最大1頭・他者占有は無効）。BGA 4+ weak banlist 掲載を確認。 | **V03**（`adjacent_vertical_spaces`）および2次元アクションボード隣接トポロジ未実装。**盤面配置論点**: 物理2016ボードとBGA盤面でラウンドスペースの上下隣接関係が異なる可能性（`B120` 掃除屋と同構造）があり、2026-12-04 の BGA 優先方針に基づき BGA 4人戦盤面の上下隣接テーブルを正式定義する必要がある。 |
| `D166` | 厩の乳搾り（Stable Milker） | `needs_resolution` 維持 | 同一自分の手番中に厩を2棟以上建設するたび牛1（`cattle`）を追加獲得（3〜4棟建てても1頭のみ、別手番に1棟ずつは不発、通常アクション＋カード効果の合算を含む）。 | **V01**（`on_turn_end` / 1手番1回上限）＋ **V02**（`stables_built_this_turn` 手番累積カウンタ）未実装。既存の `after_stable_built` + `stables_built_on_own_turn` のみでは同一手番内の複数イベント合算と2棟目・3棟目の二重発火防止を近似なしに表現できないため `needs_resolution` 維持。 |

### 参照出典（`D162`〜`D166`）

- Lookout Games 2016年改訂版 公式ルールブック／付録：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf` / `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
- Consul Dirigens デッキ人数適格規則：`https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf`
- Agricola Revised Edition Unofficial Compendium v4.1：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA アグリコラカード情報 wiki：`https://agricola.cloudfree.jp/?p=2759`（D162）、`?p=2758`（D163）、`?p=2757`（D164）、`?p=2756`（D165）、`?p=2755`（D166）
- BGA ヘルプ（4+ weak banlist）：`https://en.doc.boardgamearena.com/Gamehelpagricola`
- BGA バグ報告（補助参考）：`https://en.boardgamearena.com/bug?id=115259`（D162）、`https://es.boardgamearena.com/bug?id=122453`（D164・自動クローズ）
## 2026-12-14 Lane-C バッチ C3-7（E152 / E162 / E164 / E166）一次出典照合と語彙・基盤ブロッカー整理

E帯の職業4枚（`E152` / `E162` / `E164` / `E166`）について、Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 収録URL）・BGA バグ報告を照合し、確定済みルール意味論と残存する語彙・エンジン基盤ブロッカーを分離記録した。`E162` 起業家は `src/cards/counter_cards.rs` の `StartRoundCardChoice` 効果と `src/card_events/counter_card_tests.rs` のテストにより実装・検証済みのため `review.status: "bga_checked"` へ昇格（1枚）。`E152` / `E164` / `E166` は語彙・エンジン基盤が未実装のためフェイルクローズ原則で `review.status: "needs_resolution"` を維持（`bga_checked` 昇格は 1枚、未昇格 3枚）。

### 確定済み出典
- Agricola (Revised Edition) Unofficial Compendium v4.1（p.44 ほか）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA 向け日本語 Wiki（台帳 URL）:
  - `E152` バーゲンハンター: `https://agricola.cloudfree.jp/?p=2601`
  - `E162` 起業家: `https://agricola.cloudfree.jp/?p=2591`
  - `E164` 山の耕作者: `https://agricola.cloudfree.jp/?p=2589`
  - `E166` 肉焼き名人: `https://agricola.cloudfree.jp/?p=2587`
- BGA バグ報告（`E152` 傍証）: `https://et.boardgamearena.com/bug?id=177741`（2025-07-27）

### カード別整理

1. **E152 バーゲンハンター（Bargain Hunter）— `needs_resolution` 維持**
   - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、所有者の個人ストックから食料1を4人戦累積スペース「小劇場（Traveling Players）」上へ置くことで、手札の小進歩1枚を通常コスト（および前提条件）を支払ってプレイできる。BGA バグ報告 `#177741` により、本効果は文字通りの `"Minor Improvement"` アクション付与ではなく直接プレイであり、小進歩アクション置換系カード（例：`C140` Packaging Artist）とは連動しない。
   - **残存ブロッカーと選択肢**:
     - (A) `V03 add_good_to_accumulation`（`source: "owner"` で累積スペースへ食料1を移す操作）と `G-06`（`small_theater` / `traveling_players` の `src/model.rs` 登録統一）が未実装。
     - (B) 文字通りの小進歩アクション（`grant_action: minor_improvement`）と直接プレイ（`play_minor_improvement_direct`）を区別する語彙が未定義。
     - (C) `round_start` で任意支払いと手札選択を受ける `PendingDecision` チャネルが未実装。
   - **契約更新**: `E152.json` は `effects: null` を維持しつつ `bga.references` に BGA `#177741` を追加、`data/bga-card-tests/E152.json` に使用・食料不足・非アクション置換の3ケースを追加。

2. **E162 起業家（Entrepreneur）— `bga_checked` へ昇格（実装・テスト済み）**
  - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、個人ストックから食料1をこのカード上へ移動するか、このカード上の食料1を一般ストックへ破棄できる。どちらかを行った場合、現在所持数が0の建築資材（`wood` / `clay` / `reed` / `stone`）から1種を選んで1個得る。4種すべてを1個以上所持している場合でも、将来の破棄に備えた移動・破棄自体は実行可能で建築資材の獲得は0。カード上の食料は個人ストック外であり給餌等に流用できない。
  - **実装**: `src/cards/counter_cards.rs` の `StartRoundCardChoice { food_move_amount: 1, food_discard_amount: 1 }` により `round_start` の選択、カード上食料の移動/破棄、および所持していない建築資材1種の獲得を表現。`src/card_events/counter_card_tests.rs` に `e162_moves_food_then_grants_a_missing_building_resource` 等のテストがあり、`review.status: "bga_checked"`、`implementation_status: "tested"`、`unresolved_fields: []` と一致。従来の `V07`/`V02`/`round_start` の語彙・基盤はこのカウンターカード機構で実現済み。
  - **契約更新**: `data/bga-card-tests/E162.json` に `E162-no-food-anywhere` を追加・`E162-all-types` の食料差分を明記。

3. **E164 山の耕作者（Mountain Plowman）— `needs_resolution` 維持**
   - **確定したルール意味論**: 畑タイルを1枚以上「耕す（plow）」たびに（農地・耕作スペースや鋤系カード等を含む）、そのとき耕した畑タイル1枚につき羊1を強制獲得する（収容・調理・逃がしは通常ルール準拠）。耕作以外の手段での畑獲得（畑扱いカード等）では発動しない。
   - **残存ブロッカーと選択肢**:
     - `V01` 提案トリガー `after_field_plowed`（非耕作の畑獲得を除外）が語彙提案段階・エンジン未実装。既存の `after_field_gained` で昇格すると非耕作の畑獲得を誤って拾う近似となるため `needs_resolution` を維持。
   - **契約更新**: `E164.json` の `unresolved_fields` を V01 `after_field_plowed` に統一し、`data/bga-card-tests/E164.json` に `E164-non-plow-field-excluded` を追加。

4. **E166 肉焼き名人（Roastmaster）— `needs_resolution` 維持**
   - **確定したルール意味論**: 対象は4人戦累積スペース「小劇場（Traveling Players）」と「漁（Fishing）」。`E152`・`E166` の日英本文対照および BGA `#177741` により、日本語 BGA wiki の「小劇場」が英語 `"Traveling Players"` と同一スペースであることを確認した。使用前の当該スペース上に食料が1以上あるとき、任意でちょうど1食料をもう一方のスペースへ移し（所有者が受け取る通常食料は `N` から `N-1` へ減少）、牛1を得る（使用前0個では不可）。
   - **残存ブロッカーと選択肢**:
     - (A) `V03` 累積スペース間移動（`move_good_between_accumulations` / `other_of_pair`）および使用前累積数判定（`before_event` の `accumulation_at_least: 1` と `N -> N-1` 獲得差し引き）が提案段階・未実装。
     - (B) `G-06` 4人戦スペースID（`small_theater` vs `traveling_players`）の `src/model.rs` 登録統一が未完（仕様JSON側は `docs/bga-card-effect-vocabulary.md` 方針どおり `small_theater` を保持）。
   - **契約更新**: `E166.json` の `effects[0].snapshot` を `after_event` → `before_event` に修正し、`data/bga-card-tests/E166.json` に `N -> N-1` 差分と `E166-declined` を追加。

## Lane-C Batch C2-4（D110 / D114 / D115 / D121 / D124）仕様調査・裁定記録（2026-12-14）

対象5枚（いずれも D デッキ職業・コストなし・前提なし・0点・2/3/4人適格）について、2016年改訂版 Lookout 公式ルール、Unofficial Compendium v4.1、BGA カード情報 Wiki、および BGA バグ報告を照合し、確定したルール意味論と未解決の語彙・エンジン制約／ルール論点を分離した。

### サマリー

| ID | カード名 | `review.status` | ルール意味論 | 残存ブロッカー |
|---|---|---|---|---|
| `D110` | 養魚家 / Fish Farmer | **`bga_checked`** | **確定**（漁の累積食料 `==1` → 葦原、`==2` → 粘土坑、`>=3` → 森林の排他3分岐。印刷版「Grove」は「Forest」の誤植） | なし（既登録語彙 `after_worker_space` / `worker_space_used` / `accumulation_at_least` / `accumulation_at_most` / `gain_resource` の3要素分割で正確に表現可能） |
| `D114` | 種商人 / Seed Trader | `needs_resolution` | **確定**（プレイ時に小麦2＋野菜2をカード上へ配置。いつでも小麦1＝食料2、野菜1＝食料3で購入可。未購入品は最終得点に含めない） | V10（`anytime` フリーアクション受付窓・最終収穫後の得点前窓含む）＋ V07（カード上在庫の非スタック購入） |
| `D115` | 飼い葉の栽培人 / Fodder Planter | `needs_resolution` | **確定**（各収穫の繁殖フェイズで、収容して実際に得た家畜の子1頭につき任意で空畑1に通常種まき。収容不可で廃棄された子は対象外） | V01（`harvest_breeding_phase` トリガー）＋ V02（`baby_animals_gained` 収容済み新生児数）＋ 畑数上限付き `grant_action(sow)` |
| `D121` | 左官 / Clay Plasterer | `needs_resolution` | **確定**（レンガ家改築の基本コストを部屋数によらずレンガ1＋葦1に固定上書き、レンガ部屋建設を1部屋レンガ3＋葦2に固定上書き。他の基本コスト上書きとは併用不可、相対割引・置換とは併用可） | V04（`discount_cost` の `cost_override`・基本コスト上書き間の `non_stacking_with`・相対割引／置換との適用順序） |
| `D124` | 密使 / Emissary | `needs_resolution` | **一部未確定**（いつでも品物1をカード上へ返却不可で置き石材1を得る。同種品物の重複配置は不可。食料は品物に含む。**家畜・石材の可否は未確定**） | ルール未確定（対象品物集合：案A vs 案B）＋ V10（`anytime` 受付窓）＋ V07（`add_to_card_storage` の `unique_types: true` / `irretrievable: true`） |

### カード別の根拠・論点

1. **`D110` 養魚家 / Fish Farmer（`bga_checked` へ昇格）**
   - **誤植修正（Errata）**：Compendium v4.1 は英語印刷版の `"Grove"` を `"Forest"` の誤植として明記しており、BGA 実装および日本語 Wiki（`森林`）と一致する。
   - **排他分岐の確定**：従来の仕様JSONは「葦原1+ / 粘土坑2+ / 森林3+」と累積解釈していたが、BGA バグ報告 `#91989`（開発者 Tisaac が `Not a bug` 判定）・`#133717` および BGA Wiki（`?p=2811`）により、**漁がちょうど1飯のときのみ葦原、ちょうど2飯のときのみ粘土坑、3飯以上のときのみ森林**が `+2食料` となる排他分岐と確定した（漁が先に取られて0飯の場合はいずれも不発）。
   - **語彙適合**：`effects[]` を `order: 0, 1, 2` の3要素に分け、既登録の `accumulation_at_least` と `accumulation_at_most`（`snapshot: "before_event"`）で `== 1` / `== 2` / `>= 3` を近似なしで記述できるため `bga_checked` とした。

2. **`D114` 種商人 / Seed Trader（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2807`）により、プレイ時に一般ストックから小麦2・野菜2をカード上に置き、いつでも小麦1を食料2・野菜1を食料3で自分のストックへ購入できる。公式ルール（2016）の一般原則どおり、畑カードではないカード上に残った農作物は最終得点に含めない。
   - **残存ブロッカー**：V10 `anytime` フリーアクション受付窓（BGA `#55375` で指摘された最終収穫後の得点前タイミングを含む）および V07 非スタック型カード上在庫の購入語彙が未確定のため `effects: null`・`needs_resolution` を維持する。

3. **`D115` 飼い葉の栽培人 / Fodder Planter（`needs_resolution` 維持）**
   - **確定事項**：公式ルール（2016 Rules p.9 繁殖フェイズ）・Compendium v4.1・BGA バグ報告 `#56462`（Tisaac 確認・Acerbic 2023-09-26 修正済み）により、**収容できず廃棄された家畜の子は「得た」に含まれず、種まき回数を増やさない**。また旧仕様JSONの `harvest_start` / `once_per_game` / `must_pay_cost: false` は誤りであり、正しくは**各収穫の繁殖フェイズ（`once_per_harvest`）**に、収容できた新生児1頭につき任意で空畑1に通常ルール（手元ストックから種1消費）で種まきできる。
   - **残存ブロッカー**：V01 `harvest_breeding_phase`・V02 `baby_animals_gained`・上限畑数付き `grant_action(sow)` が未確定のため `effects: null`・`needs_resolution` を維持する。

4. **`D121` 左官 / Clay Plasterer（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2800`）により、レンガ家への改築コストは部屋数によらず固定で `レンガ1＋葦1`、レンガ部屋の建設コストは1部屋あたり `レンガ3＋葦2` に上書きされる。
   - **他カードとの併用規則**：
     - **基本コスト上書き同士は併用不可**：`D015` レンガの柱（`Clay Supports`：レンガ2＋木1＋葦1）等の基本コスト置換カードとは同じ部屋に対して併用できず、複数部屋建設時は部屋ごとにいずれかを選ぶ（Play-Agricola / Compendium 裁定）。
     - **相対割引・置換とは併用可**：BGA バグ報告 `#51354`（Tisaac / vincentt 修正済み）で `C122` レンガ貼り（`Bricklayer`：改築-1レンガ、部屋-2レンガ）との併用（改築 `葦1`、部屋 `レンガ1＋葦2`）、BGA `#53451`（Tisaac 修正済み）で `B145` 柴集め（`Brushwood Collector`：必要葦1〜2を木1で代用）との併用（部屋 `レンガ3＋木1`）が確定している。
   - **残存ブロッカー**：V04 `discount_cost` の `cost_override` / `non_stacking_with` / 相対割引・置換との適用順がコア語彙・エンジン未確定のため `effects: null`・`needs_resolution` を維持する（旧JSONの `brick` 表記は Issue #423 に従い `clay` へ正規化）。

5. **`D124` 密使 / Emissary（`needs_resolution` 維持）**
   - **確定事項**：Compendium v4.1・BGA Wiki（`?p=2797`）・BGA バグ報告 `#165015`（alexwjb 2026-03-04 修正済み）により、いつでもストックから品物1をこのカード上へ置き石材1を得られる。カード上の品物は回収不可かつ得点外で、**同種品物の重複配置は不可**、**食料も品物として扱う**。
   - **未確定論点（対象品物集合）**：
     - **案A（公式付録の「ストック（personal supply）」厳密解釈）**：個人ストックに置かれる7種（`wood` / `clay` / `reed` / `stone` / `grain` / `vegetable` / `food`）のみを対象とし、農場上の家畜（`sheep` / `boar` / `cattle`）は除外する（根拠：Compendium の `"a good from your supply"` および 2016 公式ルールにおける personal supply vs farmyard の区別）。
     - **案B（家畜含む10種解釈）**：BGA Wiki（`?p=2797`）解説欄の「羊や小麦も大量に手に入れやすくGood」との記述どおり、BGA 実機が家畜も対象に含めている可能性。BGA 実機画面または開発者言及の直接一次確認が未取得のため、案A・案Bの両案を保持し fail-closed とする。
   - **残存ブロッカー**：上記ルール未確定に加え、V10 `anytime` 受付窓および V07 `add_to_card_storage(unique_types: true, irretrievable: true)` が未確定のため `effects: null`・`needs_resolution` を維持する。

### 参照出典（Lane-C Batch C2-4）

- **Lookout Games 公式ルールブック（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（p.9 繁殖フェイズの収容条件、得点計算におけるカード上農作物の扱い）
- **Agricola Revised Edition Unofficial Compendium v4.1**：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`（`D110` / `D114` / `D115` / `D121` / `D124`）
- **BGA アグリコラカード情報 Wiki**：`https://agricola.cloudfree.jp/?p=2811`（D110）、`https://agricola.cloudfree.jp/?p=2807`（D114）、`https://agricola.cloudfree.jp/?p=2806`（D115）、`https://agricola.cloudfree.jp/?p=2800`（D121）、`https://agricola.cloudfree.jp/?p=2797`（D124）
- **BGA バグ報告**：
  - `#91989`（D110・Not a bug・Tisaac）：`https://en.boardgamearena.com/bug?id=91989`
  - `#133717`（D110・排他分岐）：`https://et.boardgamearena.com/bug?id=133717`
  - `#55375`（D114・最終収穫後 `anytime` 窓）：`https://br.boardgamearena.com/bug?id=55375`
  - `#56462`（D115・未収容新生児除外・Fixed・Acerbic）：`https://en.boardgamearena.com/bug?id=56462`
  - `#51354`（D121 + C122 併用・Fixed・Tisaac/vincentt）：`https://fr.boardgamearena.com/bug?id=51354`
  - `#53451`（D121 + B145 併用・Fixed・Tisaac）：`https://en.boardgamearena.com/bug?id=53451`
  - `#165015`（D124 重複品物禁止・Fixed・alexwjb）：`https://zh.boardgamearena.com/bug?id=165015`

## 2026-12-14 Lane-C バッチ C3-7（E152 / E162 / E164 / E166）一次出典照合と語彙・基盤ブロッカー整理

E帯の職業4枚（`E152` / `E162` / `E164` / `E166`）について、Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 収録URL）・BGA バグ報告を照合し、確定済みルール意味論と残存する語彙・エンジン基盤ブロッカーを分離記録した。`E162` 起業家は `src/cards/counter_cards.rs` の `StartRoundCardChoice` 効果と `src/card_events/counter_card_tests.rs` のテストにより実装・検証済みのため `review.status: "bga_checked"` へ昇格（1枚）。`E152` / `E164` / `E166` は語彙・エンジン基盤が未実装のためフェイルクローズ原則で `review.status: "needs_resolution"` を維持（`bga_checked` 昇格は 1枚、未昇格 3枚）。

### 確定済み出典
- Agricola (Revised Edition) Unofficial Compendium v4.1（p.44 ほか）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA 向け日本語 Wiki（台帳 URL）:
  - `E152` バーゲンハンター: `https://agricola.cloudfree.jp/?p=2601`
  - `E162` 起業家: `https://agricola.cloudfree.jp/?p=2591`
  - `E164` 山の耕作者: `https://agricola.cloudfree.jp/?p=2589`
  - `E166` 肉焼き名人: `https://agricola.cloudfree.jp/?p=2587`
- BGA バグ報告（`E152` 傍証）: `https://et.boardgamearena.com/bug?id=177741`（2025-07-27）

### カード別整理

1. **E152 バーゲンハンター（Bargain Hunter）— `needs_resolution` 維持**
   - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、所有者の個人ストックから食料1を4人戦累積スペース「小劇場（Traveling Players）」上へ置くことで、手札の小進歩1枚を通常コスト（および前提条件）を支払ってプレイできる。BGA バグ報告 `#177741` により、本効果は文字通りの `"Minor Improvement"` アクション付与ではなく直接プレイであり、小進歩アクション置換系カード（例：`C140` Packaging Artist）とは連動しない。
   - **残存ブロッカーと選択肢**:
     - (A) `V03 add_good_to_accumulation`（`source: "owner"` で累積スペースへ食料1を移す操作）と `G-06`（`small_theater` / `traveling_players` の `src/model.rs` 登録統一）が未実装。
     - (B) 文字通りの小進歩アクション（`grant_action: minor_improvement`）と直接プレイ（`play_minor_improvement_direct`）を区別する語彙が未定義。
     - (C) `round_start` で任意支払いと手札選択を受ける `PendingDecision` チャネルが未実装。
   - **契約更新**: `E152.json` は `effects: null` を維持しつつ `bga.references` に BGA `#177741` を追加、`data/bga-card-tests/E152.json` に使用・食料不足・非アクション置換の3ケースを追加。

2. **E162 起業家（Entrepreneur）— `bga_checked` へ昇格（実装・テスト済み）**
  - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、個人ストックから食料1をこのカード上へ移動するか、このカード上の食料1を一般ストックへ破棄できる。どちらかを行った場合、現在所持数が0の建築資材（`wood` / `clay` / `reed` / `stone`）から1種を選んで1個得る。4種すべてを1個以上所持している場合でも、将来の破棄に備えた移動・破棄自体は実行可能で建築資材の獲得は0。カード上の食料は個人ストック外であり給餌等に流用できない。
  - **実装**: `src/cards/counter_cards.rs` の `StartRoundCardChoice { food_move_amount: 1, food_discard_amount: 1 }` により `round_start` の選択、カード上食料の移動/破棄、および所持していない建築資材1種の獲得を表現。`src/card_events/counter_card_tests.rs` に `e162_moves_food_then_grants_a_missing_building_resource` 等のテストがあり、`review.status: "bga_checked"`、`implementation_status: "tested"`、`unresolved_fields: []` と一致。従来の `V07`/`V02`/`round_start` の語彙・基盤はこのカウンターカード機構で実現済み。
  - **契約更新**: `data/bga-card-tests/E162.json` に `E162-no-food-anywhere` を追加・`E162-all-types` の食料差分を明記。

3. **E164 山の耕作者（Mountain Plowman）— `needs_resolution` 維持**
   - **確定したルール意味論**: 畑タイルを1枚以上「耕す（plow）」たびに（農地・耕作スペースや鋤系カード等を含む）、そのとき耕した畑タイル1枚につき羊1を強制獲得する（収容・調理・逃がしは通常ルール準拠）。耕作以外の手段での畑獲得（畑扱いカード等）では発動しない。
   - **残存ブロッカーと選択肢**:
     - `V01` 提案トリガー `after_field_plowed`（非耕作の畑獲得を除外）が語彙提案段階・エンジン未実装。既存の `after_field_gained` で昇格すると非耕作の畑獲得を誤って拾う近似となるため `needs_resolution` を維持。
   - **契約更新**: `E164.json` の `unresolved_fields` を V01 `after_field_plowed` に統一し、`data/bga-card-tests/E164.json` に `E164-non-plow-field-excluded` を追加。

4. **E166 肉焼き名人（Roastmaster）— `needs_resolution` 維持**
   - **確定したルール意味論**: 対象は4人戦累積スペース「小劇場（Traveling Players）」と「漁（Fishing）」。`E152`・`E166` の日英本文対照および BGA `#177741` により、日本語 BGA wiki の「小劇場」が英語 `"Traveling Players"` と同一スペースであることを確認した。使用前の当該スペース上に食料が1以上あるとき、任意でちょうど1食料をもう一方のスペースへ移し（所有者が受け取る通常食料は `N` から `N-1` へ減少）、牛1を得る（使用前0個では不可）。
   - **残存ブロッカーと選択肢**:
     - (A) `V03` 累積スペース間移動（`move_good_between_accumulations` / `other_of_pair`）および使用前累積数判定（`before_event` の `accumulation_at_least: 1` と `N -> N-1` 獲得差し引き）が提案段階・未実装。
     - (B) `G-06` 4人戦スペースID（`small_theater` vs `traveling_players`）の `src/model.rs` 登録統一が未完（仕様JSON側は `docs/bga-card-effect-vocabulary.md` 方針どおり `small_theater` を保持）。
   - **契約更新**: `E166.json` の `effects[0].snapshot` を `after_event` → `before_event` に修正し、`data/bga-card-tests/E166.json` に `N -> N-1` 差分と `E166-declined` を追加。

## Issue #715: 番号 010 以降の小進歩の `post_play: left_neighbor_hand` 一掃（2026-12-13）

### 決定

各デッキで使用後に左隣の手札へ渡る（traveling / 矢印アイコン）小進歩は **`001`–`009` のみ**である。
番号 `010` 以降の小進歩は、効果の解決後に**所有者の前へ表向きで残る**（`post_play.destination = "played_area"`）。
したがって `010` 以降の `left_neighbor_hand` は仕様データの誤りであり、本 Issue で一括して `played_area` へ修正した。

- 根拠: Lookout Games 公式付録（改訂版 / 15th Anniversary Appendix）の traveling cards の記述。
  矢印アイコンを持つ移動カードは各デッキの `001`–`009` に限られ、それ以外の小進歩は所有者の前に残る。
  `B024` の仕様 JSON が同じ結論の参照（AgricolaDB・公式付録）を既に記録している。
- 本 Issue の対象 42 枚のうち、`B024` は PR #716、`B069`・`D075` は先行修正で既に `played_area` だった。
  残る **39 枚**を本 PR で修正した。

### 修正した 39 枚（B帯10枚・D帯27枚・E帯2枚）

- B帯（10枚）: `B022` `B036` `B068` `B070` `B072` `B074` `B076` `B078` `B083` `B084`
- D帯（27枚）: `D022` `D039` `D040` `D041` `D042` `D044` `D045` `D046` `D048` `D049` `D050` `D051` `D053`
  `D055` `D056` `D058` `D064` `D067` `D068` `D069` `D070` `D071` `D072` `D073` `D076` `D077` `D080`
- E帯（2枚）: `E076` `E078`

各カードの `post_play.notes` に「traveling ではない」旨を残した。
`B022` のテスト契約（`data/bga-card-tests/B022.json`）が `post_play: left_neighbor_hand` を期待していたため、あわせて `played_area` に直した。

### 過去記録との食い違い（本節で解消）

- 本稿の「D帯 `needs_resolution` 解釈確定記録（2026-12-03）」は `D073` を「プレイ後は左隣の手札へ渡る」と確定していたが、
  これは誤り。同節に訂正注記を追加済み。
- [`docs/dband-spec-check.md`](dband-spec-check.md) の Q-1（D070–D073, D076, D077, D080 の移動先）は、
  本 Issue の決定により「7枚とも `played_area`」で決着した（同稿に追記済み）。7枚の `review.notes` に残っていた
  「Passes to left neighbor」も削除し、仕様の移動先と一致させた。
- [`docs/same-shape-remainder-ledger.md`](same-shape-remainder-ledger.md) の B068/B070/D039/D040 の「未修正」記載は
  本 PR で解消済み（同稿は調査時点のスナップショットであり、書き換えない）。

### 未反映の実装差分（本 Issue は非 Rust。`src/` は変更しない）

- `B070` 新規購入 (New Purchase) は `src/cards/presets.rs` で `PostPlayDestination::LeftNeighborHand` のまま実装されている。
  仕様 JSON を正とすると、Rust 側を `PlayedArea` に直す必要がある（Rust 側の別 Issue で扱う）。
- 他の 38 枚は `src/` にカード定義が無い（`data/bga-card-base-ledger.csv` の `implementation_status` も `not_started`）ため、
  コード側の追随は不要。`B068` など帯テスト内の固定定義は `PlayedArea` で一致している。

### 再発防止（`scripts/validate_bga_card_specs.py`）

1. 番号 `010` 以降の仕様に `post_play.destination = "left_neighbor_hand"` があればエラーにする
   （`TRAVELING_MAX_NUMBER = 9`）。例外が必要な場合は、公式資料で特定カードが traveling と確認できた場合に限り、
   本節と検査を同時に更新する。
2. テスト契約の `expected.post_play` が仕様の `post_play.destination` と食い違えばエラーにする
   （`B022` と同じ取り違えを再発させない）。

## 2026-12-14 Lane-C バッチ C3-7（E152 / E162 / E164 / E166）二次資料・BGA報告の照合と語彙・基盤ブロッカー整理

E帯の職業4枚（`E152` / `E162` / `E164` / `E166`）について、Unofficial Compendium v4.1・BGA wiki（`data/bga-card-base-ledger.csv` 収録URL）・BGA バグ報告を照合し、確定済みルール意味論と残存する語彙・エンジン基盤ブロッカーを分離記録した。`E162` 起業家は `src/cards/counter_cards.rs` の `StartRoundCardChoice` 効果と `src/card_events/counter_card_tests.rs` のテストにより実装・検証済みのため `review.status: "bga_checked"` へ昇格（1枚）。`E152` / `E164` / `E166` は語彙・エンジン基盤が未実装のためフェイルクローズ原則で `review.status: "needs_resolution"` を維持（`bga_checked` 昇格は 1枚、未昇格 3枚）。

### 確定済み出典
- Agricola (Revised Edition) Unofficial Compendium v4.1（p.44 ほか）: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
- BGA 向け日本語 Wiki（台帳 URL）:
  - `E152` バーゲンハンター: `https://agricola.cloudfree.jp/?p=2601`
  - `E162` 起業家: `https://agricola.cloudfree.jp/?p=2591`
  - `E164` 山の耕作者: `https://agricola.cloudfree.jp/?p=2589`
  - `E166` 肉焼き名人: `https://agricola.cloudfree.jp/?p=2587`
- BGA バグ報告（`E152` 傍証）: `https://et.boardgamearena.com/bug?id=177741`（2025-07-27）

### カード別整理

1. **E152 バーゲンハンター（Bargain Hunter）— `needs_resolution` 維持**
   - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、所有者の個人ストックから食料1を4人戦累積スペース「小劇場（Traveling Players）」上へ置くことで、手札の小進歩1枚を通常コスト（および前提条件）を支払ってプレイできる。BGA バグ報告 `#177741` により、本効果は文字通りの `"Minor Improvement"` アクション付与ではなく直接プレイであり、小進歩アクション置換系カード（例：`C140` Packaging Artist）とは連動しない。
   - **残存ブロッカーと選択肢**:
     - (A) `V03 add_good_to_accumulation`（`source: "owner"` で累積スペースへ食料1を移す操作）と `G-06`（`small_theater` / `traveling_players` の `src/model.rs` 登録統一）が未実装。
     - (B) 文字通りの小進歩アクション（`grant_action: minor_improvement`）と直接プレイ（`play_minor_improvement_direct`）を区別する語彙が未定義。
     - (C) `round_start` で任意支払いと手札選択を受ける `PendingDecision` チャネルが未実装。
   - **契約更新**: `E152.json` は `effects: null` を維持しつつ `bga.references` に BGA `#177741` を追加、`data/bga-card-tests/E152.json` に使用・食料不足・非アクション置換の3ケースを追加。

2. **E162 起業家（Entrepreneur）— `bga_checked` へ昇格（実装・テスト済み）**
  - **確定したルール意味論**: 各ラウンド開始時（`round_start`・任意・1回）、個人ストックから食料1をこのカード上へ移動するか、このカード上の食料1を一般ストックへ破棄できる。どちらかを行った場合、現在所持数が0の建築資材（`wood` / `clay` / `reed` / `stone`）から1種を選んで1個得る。4種すべてを1個以上所持している場合でも、将来の破棄に備えた移動・破棄自体は実行可能で建築資材の獲得は0。カード上の食料は個人ストック外であり給餌等に流用できない。
  - **実装**: `src/cards/counter_cards.rs` の `StartRoundCardChoice { food_move_amount: 1, food_discard_amount: 1 }` により `round_start` の選択、カード上食料の移動/破棄、および所持していない建築資材1種の獲得を表現。`src/card_events/counter_card_tests.rs` に `e162_moves_food_then_grants_a_missing_building_resource` 等のテストがあり、`review.status: "bga_checked"`、`implementation_status: "tested"`、`unresolved_fields: []` と一致。従来の `V07`/`V02`/`round_start` の語彙・基盤はこのカウンターカード機構で実現済み。
  - **契約更新**: `data/bga-card-tests/E162.json` に `E162-no-food-anywhere` を追加・`E162-all-types` の食料差分を明記。

3. **E164 山の耕作者（Mountain Plowman）— `needs_resolution` 維持**
   - **確定したルール意味論**: 畑タイルを1枚以上「耕す（plow）」たびに（農地・耕作スペースや鋤系カード等を含む）、そのとき耕した畑タイル1枚につき羊1を強制獲得する（収容・調理・逃がしは通常ルール準拠）。耕作以外の手段での畑獲得（畑扱いカード等）では発動しない。
   - **残存ブロッカーと選択肢**:
     - `V01` 提案トリガー `after_field_plowed`（非耕作の畑獲得を除外）が語彙提案段階・エンジン未実装。既存の `after_field_gained` で昇格すると非耕作の畑獲得を誤って拾う近似となるため `needs_resolution` を維持。
   - **契約更新**: `E164.json` の `unresolved_fields` を V01 `after_field_plowed` に統一し、`data/bga-card-tests/E164.json` に `E164-non-plow-field-excluded` を追加。

4. **E166 肉焼き名人（Roastmaster）— `needs_resolution` 維持**
   - **確定したルール意味論**: 対象は4人戦累積スペース「小劇場（Traveling Players）」と「漁（Fishing）」。`E152`・`E166` の日英本文対照および BGA `#177741` により、日本語 BGA wiki の「小劇場」が英語 `"Traveling Players"` と同一スペースであることを確認した。使用前の当該スペース上に食料が1以上あるとき、任意でちょうど1食料をもう一方のスペースへ移し（所有者が受け取る通常食料は `N` から `N-1` へ減少）、牛1を得る（使用前0個では不可）。
   - **残存ブロッカーと選択肢**:
     - (A) `V03` 累積スペース間移動（`move_good_between_accumulations` / `other_of_pair`）および使用前累積数判定（`before_event` の `accumulation_at_least: 1` と `N -> N-1` 獲得差し引き）が提案段階・未実装。
     - (B) `G-06` 4人戦スペースID（`small_theater` vs `traveling_players`）の `src/model.rs` 登録統一が未完（仕様JSON側は `docs/bga-card-effect-vocabulary.md` 方針どおり `small_theater` を保持）。
   - **契約更新**: `E166.json` の `effects[0].snapshot` を `after_event` → `before_event` に修正し、`data/bga-card-tests/E166.json` に `N -> N-1` 差分と `E166-declined` を追加。
## 2026-12-14 Lane-C Batch C0：高リスクブロッカー6枚（A005・D159・A060・D025・D059・D060）および未解決ルール論点3件の一次出典調査

`docs/card-verification-blockers.json` に登録された高リスク6枚および関連する未解決ルール論点3件について、2016年改訂版 Lookout 公式PDF（Appendix EN / Farmers of the Moor RE Rules EN）、Unofficial Compendium v4.1、PlayAgricola カードDB、Lookout 開発者 BGG 裁定、BGA フォーラム／バグ報告、および BGA wiki を照合した。**本記録は仕様JSON・テスト契約の確定と残課題の分離を目的とし、`docs/card-catalog-ae-audit.csv`（公式印刷カード実物照合台帳）・`docs/card-verification-blockers.json`（fail-closed 不変条件）・Rust ソース（`*.rs`）は変更しない。**

### 1. カード別の調査結果（6枚）

1. **A005 粘土積み場（Clay Embankment、小進歩・2016基本セット）**
   - **確定した仕様**：コストは **食料1（`food: 1`）**、前提条件なし、印刷得点 **0**、2/3/4人戦適格（`001–084`）。プレイ時に即座に手元ストックのレンガ2個につきレンガ1個（切り捨て、効果適用前の個数で算出）を得る。
   - **移動系カード（Traveling card）規則**：Lookout 公式付録 EN p.3（"traveling card"）により、イラスト横に矢印のある移動系小進歩はプレイ後に自分の場へ置かず**左隣のプレイヤーの手札へ移す**（同一労働フェイズ内に別プレイヤーが再度プレイ可能）。Compendium v4.1 でも全デッキの `001–009` が移動系小進歩であることが確認できる。
   - **仕様JSON反映**：`data/bga-card-specs/A005.json` を `partial` → `bga_checked`（`unresolved_fields: []`）へ更新し、`data/bga-card-tests/A005.json` を3ケースへ拡充した。
   - **検出した Rust 実装との不一致（本PR対象外・後続修正が必要）**：現行 `src/cards/presets.rs:705` は `post_play: PostPlayDestination::PlayedArea` となっており、移動系カードの仕様（`LeftNeighborHand`）と食い違っている。
   - **残る公式照合ギャップ**：2016改訂版基本セットの実物印刷カード（A005）の目視照合が未完のため、`docs/card-catalog-ae-audit.csv` の `unverified` および `docs/card-verification-blockers.json` の登録は維持する。
   - **出典**：
     - Lookout Appendix EN (p.3, traveling card): `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - PlayAgricola (`id=7383`): `http://playagricola.com/Agricola/Cards/index.php?id=7383`
     - BGA wiki (`?p=3420`): `https://agricola.cloudfree.jp/?p=3420`

2. **D159 葦売り（公式英名：Reed Seller、台帳英名：Reed Gourd Merchant、職業・Dulcinaria デッキ 4人用）**
   - **確定した仕様**：Dulcinaria デッキ（2020年拡張、2016基本セット外）の4人用職業（`148–168`、`eligible_2: no, eligible_3: no, eligible_4: yes`）、コストなし、前提なし、印刷得点0。BGA では実装枠に存在しつつ**永久無効化（playable=no）**されている（BGA フォーラム `t=43330`）。
   - **効果の意味論**：いつでも自分の葦1を食料3に変換できる。ただし他のプレイヤーは所有者へ食料2を支払ってその葦1を買い取ることで変換を阻止できる（複数人が希望した場合は所有者が買い手を1人選ぶ）。
   - **残課題**：(a) `anytime` フリーアクション受付窓＋他プレイヤーの同期割り込み購入プロトコル（V10+V12）の語彙・エンジン未定義（`review.status: "needs_resolution"`・`effects: null` を維持）、(b) 実物印刷カード（D159）の目視照合未完（`docs/card-catalog-ae-audit.csv` は `unverified` 維持）。
   - **出典**：
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - BGA Forum (`t=43330`, permanently disabled list): `https://lv.boardgamearena.com/forum/viewtopic.php?t=43330`
     - BGA wiki (`/unimplemented/`): `https://agricola.cloudfree.jp/unimplemented/`

3. **A060 東洋かまど（Oriental Fireplace、複合カード：小進歩＋大進歩・Artifex デッキ）**
   - **確定した仕様**：Lookout 公式『泥沼からの出発』改訂版ルール PDF が Artifex デッキの `Oriental Fireplace, A060` を名指しし、「**小進歩かつ大進歩（both minor and major improvements）**であり、小進歩アクションまたは大進歩アクションのいずれでもプレイでき、指定の大進歩を供給ボードの定位置へ返却してアップグレードする」と明記している。コストはかまどまたは調理場1枚の返却（追加資源なし、`play.cost_expr` に V08 `return_improvement` で構造化）、前提なし、印刷得点1。いつでも野菜1→食料4・羊1→食料3・牛1→食料5（猪は変換不可）、パンを焼くアクションで小麦1→食料2。場では小進歩1枚または大進歩1枚の有利な方として数えるが、同時に2枚の進歩としては数えない（Compendium v4.1 / Lookout ルール責任者 Grzegorz Kobiela 裁定 BGG `#1993849`）。
   - **残課題**：`multi_type` のエンジン表現、V08 `return_improvement` の実行処理、V04/V10 変換施設フックの基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - PlayAgricola (`id=8237`, citing BGG `#1993849`): `http://playagricola.com/Agricola/Cards/index.php?id=8237`
     - BGA wiki (`?p=3365`): `https://agricola.cloudfree.jp/?p=3365`

4. **D025 魔女の踊り場（公式英名：Witches' Dance Floor、台帳英名：Witch's Dance Floor、複合カード：畑＋職業＋効果なし大進歩かまど・Dulcinaria デッキ）**
   - **存在確認**：欠番ではなく Dulcinaria デッキ（2020年拡張）に実在するカードである。BGA 未実装のため BGA wiki の通常一覧から外れ `/unimplemented/` にのみ掲載されており、Compendium v4.1 では「Banned Card Considerations」にも挙げられている。
   - **確定した仕様と公式エラッタ**：コストなし、印刷得点0、**「小さい進歩」アクションでのみプレイ可能**（職業アクションではプレイ不可）。場では「種をまける畑（畑タイルではない）」「職業」「大進歩の『かまど』」の3役を持つ。英語版初版には「かまどの全効果を持つ」旨の誤植があったが、Lookout 開発チームが BGG（`#2592254`）で「**誤植であり、かまどの変換・パン焼き効果は持たない（ただし調理場等への交換返却は可能）**」と公式訂正している（日本語版は訂正済み）。また、単一の条件判定で同時に複数役を兼ねることはできない（例：畑2＋職業1の前提を、別の畑1枚＋D025 だけで満たすことは不可。BGG `#2555413`）。
   - **残課題**：3役複合ロール・仮想畑・条件判定時の単一役制約の語彙・エンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - BGG Lookout 開発者エラッタ (`#2592254`): `https://boardgamegeek.com/thread/2592254/article/37202260#37202260`
     - BGG Dデッキ裁定 (`#2555413`): `https://boardgamegeek.com/thread/2555413/many-cards-questions-about-d-deck`
     - BGA wiki (`/unimplemented/`): `https://agricola.cloudfree.jp/unimplemented/`

5. **D059 掘り土窯（Earth Oven、複合カード：小進歩＋大進歩・Dulcinaria デッキ）**
   - **確定した仕様**：A060 と同じく小進歩＋大進歩の複合アップグレードカード。コストは**かまど（Fireplace）1枚の返却のみ**（追加資源なし、調理場の返却は不可；`play.cost_expr` に `return_improvement: ["fireplace_2", "fireplace_3"]` を構造化）、前提なし、印刷得点 **3**。いつでも野菜1→食料3・羊1→食料2・猪1→食料3・牛1→食料3、パンを焼くアクションで小麦1→食料2。場では小進歩1枚または大進歩1枚の有利な方として数え、同時に2枚には数えない（Compendium v4.1）。
   - **残課題**：`multi_type`・V08 返却・V04/V10 変換施設のエンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - BGA wiki (`?p=2862`): `https://agricola.cloudfree.jp/?p=2862`

6. **D060 大製陶所（Large Pottery、複合カード：小進歩＋大進歩・Dulcinaria デッキ）**
   - **確定した仕様**：小進歩＋大進歩の複合アップグレードカード。コストは**製陶所（Pottery）1枚の返却＋レンガ1・石材1**（`play.cost_expr` に `all_of` で構造化）、前提なし、印刷得点 **3**。いつでも回数制限なくレンガ1→食料2に変換できる。最終得点計算時にストックからレンガ3/5/6/7個を**支払う**ことで1/2/3/4ボーナス点を得る（BGA Bug `#126647` の開発者回答および Compendium v4.1 より、支払ったレンガは消費されるため通常製陶所のボーナスやタイブレーカーには重複使用できない）。
   - **残課題**：`multi_type`・V08 返却・V10 無制限変換・採点時資源支払いボーナスのエンジン基盤不足（`needs_resolution` 維持）、および実物印刷カード照合未完。
   - **出典**：
     - Lookout Farmers of the Moor RE Rules EN: `https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`
     - Unofficial Compendium v4.1: `https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`
     - BGA Bug `#126647`: `https://br.boardgamearena.com/bug?id=126647`
     - BGA wiki (`?p=2861`): `https://agricola.cloudfree.jp/?p=2861`

### 2. 未解決ルール論点3件（`related_open_rule_questions`）の整理

1. **Issue #91：A055 物置（Junk Room）の支払い資源と効果適用範囲**
   - **文献上の結論**：支払い資源は **木材1かつレンガ1（`1W 1C`、選択ではなく両方支払い）**、前提なし、印刷得点0。効果は「**（大進歩・小進歩を問わず）進歩を建てるたびに食料1を得る（A055 自身のプレイ時も含む）**」。Compendium v4.1（`Junk Room (Cost 1W 1C.) A055` / `Each time after you build an improvement, including this one, you get 1 food.`）と BGA wiki（`?p=3370`）で完全に一致する。
   - **残る公式照合ギャップ**：2016基本セット実物印刷カード（A055）の目視照合が未完のため、`docs/card-catalog-ae-audit.csv` は `unverified` のまま維持する。

2. **`multi_type_counting`：複合カード（A060・D059・D060 等）の配布枚数カウント規則**
   - **文献上の結論（配布枠 vs プレイ後カウントの分離）**：
     - **配布・ドラフト時のデッキ枠**：Artifex / Dulcinaria 等の120枚拡張は小進歩60枚＋職業60枚で構成され、A060・D059・D060（および D025）はいずれも `001–084` 帯の**小進歩カード裏面**を持つため、初期配布・10-7ドラフトでは**小進歩1枚**として配布・カウントする（職業枠には数えず、大進歩供給ボードにも置かない。PlayAgricola `id=8237`・拡張デッキ構成仕様）。
     - **プレイ経路と場でのカウント**：Lookout 公式『泥沼からの出発』改訂版ルール PDF および Compendium v4.1 により、A060・D059・D060 は小進歩アクション・大進歩アクションのいずれでもプレイ可能であり、場に出た後は他カードの効果判定において**小進歩1枚または大進歩1枚の有利な方1つ**として数える（同時に2枚の進歩としては数えない）。
     - **40+40 公式検証ゲートとの整合**：`scripts/card_verification_blockers.py` の `summary()` は `multi_type` を40+40ゲートに加算しない fail-closed 設計を維持しており、公式実物照合および `multi_type` エンジン対応が完了するまでこの保守的扱いを継続する。

3. **`D025_existence`：D025 の存在確認（BGA Wiki で欠番）**
   - **文献上の結論**：**実在確定**。D025 は Dulcinaria デッキの `Witches' Dance Floor`（魔女の踊り場）であり欠番ではない。BGA 未実装のため BGA wiki の通常一覧（D001–D084）から欠落しているだけで、`/unimplemented/`・Compendium v4.1・BGG 公式開発者エラッタ（`#2592254`）で確認済み。公式印刷カードの実物目視確認のみが `docs/card-catalog-ae-audit.csv` 昇格の残条件となる。

## 2026-12-13 Lane-C Batch C1-4：`C051`・`C053`・`C058`・`C071`・`C075` の一次出典・BGA 照合記録

未解決（`needs_resolution`）の C 帯小進歩 5 枚について、Lookout 2016 年改訂版公式ルール／付録、Unofficial Compendium v4.1、BGA カード情報 wiki、および BGA バグ報告（開発者回答を含む）を照合した。**全 5 枚ともルール意味論の主要部分は整理・確定したが、確立済み語彙／エンジン基盤（V01・V02・V03・V07・V12）または未確認の BGA 挙動エッジケースが残るため、フェイルクローズ原則に従い全 5 枚を `needs_resolution` 維持**とした。

### 1. C051 漁網（Fishing Net）— 意味論確定・語彙/基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト葦 1、印刷得点 1、前提条件なし、プレイエリアに残る。
  1. 他プレイヤーが累積スペース「漁（`fishing`）」を使用する直前（`before_worker_space`）、所有者に食料 1 を支払わなければならない。支払えない場合は「漁」を使用不可（`if_cannot_pay: "illegal"`）。所有者自身の「漁」使用では課税も補充も起きない。
  2. 他プレイヤーが「漁」を使用して食料 1 を支払ったラウンドの帰宅フェイズ（`returning_home_phase`）に、**一般サプライから**食料 2 を「漁」へ置く（BGA Bug `#55062` で開発者 Tisaac が、明示がない限りプレイヤーではなく一般サプライから取る旨を回答済み）。
- **仕様JSON修正**：旧仕様では課税と帰宅フェイズ補充が単一の `after_worker_space` 効果に混在していたため、`before_worker_space`（課税）と `returning_home_phase`（一般サプライから食料 2 補充）の 2 効果へ分離した。
- **残るブロッカー**：V12 `tax_space_use`、V03 `add_good_to_accumulation`、および「当該ラウンドで他者が課税を支払った」ことを帰宅フェイズへ引き継ぐラウンド内状態フラグ述語が未実装。
- **出典**：
  - BGA wiki (`?p=3038`): https://agricola.cloudfree.jp/?p=3038
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#55062`（開発者 Tisaac 回答）: https://br.boardgamearena.com/bug?id=55062

### 2. C053 三つ足やかん（Gypsy's Crock）— 主要意味論確定・語彙/エッジケース待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト粘土 2、印刷得点 1、前提条件なし、プレイエリアに残る。調理アイコン（鍋マーク）を持つ進歩（かまど・調理場・東洋かまど A060 等の調理小進歩）を使って品物 2 つを同時に食料へ変換するたび、追加で食料 1 を得る。Compendium v4.1（Fireplace / Cooking Hearth / Oriental Fireplace A060 の各注記）により、パン焼きアクション時の小麦変換と他の品物の調理変換を同時に行って C053 を発動させることも認められる。
- **残る未確認エッジケース（候補整理）**：
  - **候補 A**：単一の調理進歩上で同時バッチ変換された 2 品単位（`floor(n/2)`）のみを対象とする。
  - **候補 B**：複数の調理進歩にまたがる同時変換、またはアクションスペースから直獲した家畜とストック品物の同時変換（BGA Bug `#168989` で報告）も 1 バッチとして合算する。
  - 現状は BGA 開発者の確定回答が未取得のため、仕様JSONの `unresolved_fields` に残す。
- **残るブロッカー**：V01 `after_cooking_conversion` および同時複数品変換バッチ（パン焼き＋調理の同時バッチ含む）を表す `cooking_conversion_goods` 述語・エンジンイベントが未実装。
- **出典**：
  - BGA wiki (`?p=3036`): https://agricola.cloudfree.jp/?p=3036
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#168989`（傍証）: https://lv.boardgamearena.com/bug?id=168989

### 3. C058 木彫（Woodcraft）— 意味論確定・語彙/順序基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コストなし、前提「職業 1」、印刷得点 0、プレイエリアに残る。**すべての木材累積スペース**（`forest`・`copse`・`grove`、C076 木材荷車と同一集合）を使用するたび、木材を取得した直後（`snapshot: "after_event"`）に自分のストックの木材が 5 以下であれば食料 1 を得る。Compendium v4.1 により、「その後すぐ（immediately afterward）」の判定は「〜の後（after）」で発動する他カード（例：C102 森林保護者）より先に評価する。
- **仕様JSON修正**：旧仕様は対象スペースを `forest` のみに限定していたため、`spaces: ["forest", "copse", "grove"]` に修正し、条件を V02 `resource_at_most(wood, 5)`＋`gain_resource(food, 1)` で整理した。
- **残るブロッカー**：V02 `resource_at_most` は語彙案段階でありコア語彙／エンジン未実装。また「直後（immediately afterward）」を他の `after_worker_space` カード（C102 等）より先に評価するトリガー優先順位契約も未整備。
- **出典**：
  - BGA wiki (`?p=3031`): https://agricola.cloudfree.jp/?p=3031
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1

### 4. C071 液体肥料（Slurry）— 意味論確定・語彙/基盤待ち（`needs_resolution` 維持）
- **確定した意味論**：コストなし、印刷得点 0、前提条件なし、プレイエリアに残る。各収穫の繁殖フェイズに、**2 種類以上の家畜**（羊・猪・牛のうち 2 種以上）の新生家畜を獲得できた場合、**その繁殖フェイズ中に即座に**任意の「種をまく」アクションを得る。
  - Compendium v4.1 および公式ルールブック（繁殖フェイズ中は家畜の調理・変換不可）に従い、新生家畜は農場に収容できた場合のみ「獲得」と数える（2 種が 2 頭以上いても 1 種しか収容できなければ不発）。
  - 旧仕様JSONの注記にあった「(usable in the following harvest)」は誤解を招く表現だったため、繁殖フェイズ中に即時実行する任意アクションである旨に訂正した（ラウンド 14 の最終収穫でも合法に種まき可能で、畑上の作物は最終得点計算に含まれる：公式付録 p.11）。
- **残るブロッカー**：V01 `harvest_breeding_phase`、V02 `animal_types_bred_at_least`（収容済み新生家畜の種類数判定）、および繁殖フェイズ内での対話的 `Sow` アクション実行窓が未実装（運用ルール 5 に従い `effects: null` を維持）。
- **出典**：
  - BGA wiki (`?p=3018`): https://agricola.cloudfree.jp/?p=3018
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - Lookout Official Appendix EN (p.11 Scoring): https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

### 5. C075 薪（Firewood）— 主要意味論確定・語彙/BGAエッジケース待ち（`needs_resolution` 維持）
- **確定した意味論**：コスト食料 2、印刷得点 0、前提条件なし、プレイエリアに残る。
  1. 各ラウンドの帰宅フェイズに、一般サプライからこのカード上へ木材 1 を置く。
  2. かまど・調理場・窯を建設する**直前**（`before_improvement`）に、このカード上から自分のストックへ木材を最大 4 個まで移す。
  3. **窯（oven）の範囲確定**：BGA Bug `#122767`（開発者 `titanxxh` 確認・`Acerbic` 修正済み）により、大進歩のレンガ窯・石窯だけでなく、名前に「Oven」を含むパン焼き小進歩（例：掘り土窯 `D059`）も対象に含まれる。
- **残る未確認エッジケース（候補整理）**：
  - **小進歩のかまど（例：東洋かまど `A060`）の対象可否**：BGA Bug `#190929`（2025-11-02）で `Oriental Fireplace` 建設時に C075 が発動しなかった報告があるが、開発者回答が未確認。
    - **候補 A（名称一致・広義）**：`Oven` と同様に名前に `Fireplace` / `Cooking Hearth` を含む小進歩も対象とする。
    - **候補 B（BGA 現行挙動優先）**：大進歩のかまど・調理場＋名前に `Oven` を含む進歩のみを対象とする（BGA 優先方針だが、BGA 側のバグか意図仕様か未確定のため保留）。
  - なお BGA Bug `#102573`（C096 販売人併用時のタイミング報告）は開発者回答なしの自動クローズのため弱い傍証にとどめる。
- **残るブロッカー**：V07 `add_to_card_storage`／`take_from_card_storage`（上限 4 の部分移動）、V01 `before_improvement`、V02 `improvement_matches` が未実装（運用ルール 5 に従い `effects: null` を維持）。
- **出典**：
  - BGA wiki (`?p=3014`): https://agricola.cloudfree.jp/?p=3014
  - Unofficial Compendium v4.1: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA Bug `#122767`（開発者確認・修正済み）: https://br.boardgamearena.com/bug?id=122767
  - BGA Bug `#190929`（未確認報告）: https://en.boardgamearena.com/bug?id=190929
  - BGA Bug `#102573`（自動クローズ・弱傍証）: https://br.boardgamearena.com/bug?id=102573

## 2026-12-13 Lane-C Batch C1-3 `needs_resolution` 精査記録（B140 / C003 / C020 / C025 / C039）

未解決カード5枚（`B140`・`C003`・`C020`・`C025`・`C039`）について、2016年改訂版 Lookout 公式ルール／付録、Unofficial Compendium v4.1、PlayAgricola カードDB、BGA wiki、BGA バグ報告を照合した。`AGENTS.md` §6 に従いカード原文の転載は行わず、確定した意味論・残存ブロッカー・典拠URLを記録する。

> **置換PR（現行 `main` 基準）の注記**：以下の記述は元 PR #1168 の調査時点の記録として履歴保持する。現行 `main`（`1157fe8`）では `C020` は既に `bga_checked`（`unresolved_fields: []`）であり、本差分は `decision_owner` の誤記修正・出典追記・テストケース追加による `bga_checked` の維持であって、新規の昇格ではない。

### `bga_checked` へ昇格（1枚）

- **C020 もぐら鋤（Mole Plow、小進歩）**：
  - **確定した解釈**：コストは木材3・食料1、印刷点0、前提は「ラウンド9以降にプレイ可能」。アクションスペース「農地（`farmland`）」または「耕作（`cultivation`）」を使用するたびに、任意（`optional: true`, `decision_owner: "owner"`）で畑1を追加で耕せる。
  - **仕様JSONの扱い**：前提条件は `docs/bga-card-effect-vocabulary.md` に登録済みの `round_in`（`values: [9, 10, 11, 12, 13, 14]`、共通基盤 `CardRequirement::RoundIn`）で近似なく表現でき、効果側も `after_worker_space` + `worker_space_used` + `plow_field` で完結するため、`decision_owner` の誤記（`"none"` → `"owner"`）を修正したうえで `bga_checked`（`unresolved_fields: []`）へ昇格した。`data/bga-card-tests/C020.json` に R8 拒否・R9 許可・任意辞退のテストケースを追加。
  - **出典**：Compendium v4.1（C020 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1 / BGA wiki（`?p=3069`）: https://agricola.cloudfree.jp/?p=3069

### 解釈整理済み・語彙／基盤不足またはBGA実機未確認のため `needs_resolution` 維持（4枚）

- **B140 農場労働者（Farmyard Worker、職業、3〜4人用）**：
  - **確定した解釈**：各労働フェイズ終了時（`after_work_phase`）、その労働フェイズ中に自分の農場スペース15マスのいずれかへ、個人ストックまたは農場外から新たな「品物（資源・作物・家畜・食料）」を1つ以上配置していれば食料2を得る。公式付録・Compendium v4.1 の用語定義および PlayAgricola `id=8093` の文言改定履歴（対象を農場全体から農場スペース15マスへ限定）により、既存家畜の移動・タイル／厩／柵の設置・カード上ゾーンへの配置はいずれも対象外と確定。
  - **残存ブロッカー（`needs_resolution` 維持）**：労働フェイズ中の農場15マスへの新規品物配置を追跡する述語 `farmyard_goods_placed_this_phase` は V02 提案段階であり、確定語彙およびエンジン基盤（B1）に未登録。
  - **出典**：Lookout 公式付録: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf / Compendium v4.1（B140 項・Goods 定義）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1 / PlayAgricola (`id=8093`): http://playagricola.com/Agricola/Cards/index.php?id=8093 / BGA wiki（`?p=3117`）: https://agricola.cloudfree.jp/?p=3117

- **C003 馬車旅行（Carriage Trip、小進歩、BGA強BAN）**：
  - **確定した解釈**：コスト無料、印刷点0、前提は「未配置の人物が1人以上いること」。労働フェイズ中にプレイした場合に限り、即座に未配置の他の人物1人を配置する（Compendium v4.1 の手番定義どおり連続する別手番となる）。労働フェイズ外にプレイした場合は追加配置は起きない。使用後は左隣の手札へ移る（`left_neighbor_hand`）。
  - **残存ブロッカー（`needs_resolution` 維持）**：
    1. 語彙・基盤不足：前提の `has_unplaced_person`（V02 提案）、労働フェイズ限定条件、連続手番の人物配置フック（B5）が確定語彙・エンジンに未整備。
    2. 未確認の任意／強制差：改訂版英語テキスト（PlayAgricola `id=1182`・Compendium）は任意表現（配置できる）、日本語 BGA wiki（`?p=3086`）は強制表現（配置する）となっている。BGA 優先方針（2026-12-04）の下、BGA 実機で配置辞退が可能かどうかの一次ログが未取得のため、任意／強制の確定も保留（選択肢1：BGA実機が任意なら `optional: true`、選択肢2：強制なら現行 `optional: false`）。
  - **出典**：Compendium v4.1（C003 項・Person's action 定義）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1 / PlayAgricola (`id=1182`): http://playagricola.com/Agricola/Cards/index.php?id=1182 / BGA wiki（`?p=3086`）: https://agricola.cloudfree.jp/?p=3086

- **C025 蒸気機械（Steam Machine、小進歩）**：
  - **確定した解釈**：コスト木材2、印刷点1、前提なし。各労働フェイズで自分が最後に使用したアクションスペースが累積スペースであれば、その直後に任意（`optional: true`, `decision_owner: "owner"`, `frequency: "once_per_round"`）で「パンを焼く」アクションを実行できる。Compendium v4.1 の任意表現および BGA バグ報告 `#87102`（開発者 Tisaac 回答：通常のパン焼きアクションと同様にパン焼き設備が必要）により、従来の任意／強制の揺れは解消。
  - **残存ブロッカー（`needs_resolution` 維持）**：当該労働フェイズにおける自分の最終配置を判定する V02 述語 `worker_placement_ordinal(n="last", scope="owner")` および V03 セレクタ `any_accumulation_space` が確定語彙・エンジンに未登録。
  - **出典**：Compendium v4.1（C025 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1 / BGA Bug `#87102`（開発者回答）: https://br.boardgamearena.com/bug?id=87102 / BGA wiki（`?p=3064`）: https://agricola.cloudfree.jp/?p=3064

- **C039 アトリエボート（Studio Boat、小進歩）**：
  - **確定した解釈**：コスト木材1、印刷点0、前提は職業1（仕様JSONの非標準 `occupations_played_count` を `occupation_count(n=1)` へ正規化）。所有者が累積スペース「小劇場（`small_theater`）」を使用するたびにボーナス1点を得る（トリガーも `after_worker_space` + `worker_space_used` + `every_use` へ正規化）。1〜3人戦では、PlayAgricola `id=9380` の Lookout 確認および Compendium v4.1 注釈（fn. 23）により、このカード自体が**全プレイヤーが使用できる公開の「小劇場」（毎ラウンド食料+1累積、漁と同効果）アクションスペース**となることが確定。
  - **残存ブロッカー（`needs_resolution` 維持）**：(1) エンジン `Space` 列挙型への `small_theater` 未登録（G-06）、(2) 1〜3人戦限定でカード自体を公開の累積アクションスペースとする V13/B3 語彙および人数条件述語の未整備。
  - **出典**：Compendium v4.1（C039 項・fn. 23）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1 / PlayAgricola (`id=9380`, Lookout 確認引用): http://playagricola.com/Agricola/Cards/index.php?id=9380 / BGA wiki（`?p=3050`）: https://agricola.cloudfree.jp/?p=3050

## D099 土器作り：最終収穫終了後の任意支払い（#345）

- [印刷カードの画像](https://agricola.cloudfree.jp/wp-content/uploads/D099.jpg)に従い、ラウンド4までにこの職業を出した本人だけが対象。最後の繁殖の後、対戦を終了する前にレンガ1につきボーナス1点を買える。上限はその時点の人物数と手持ちレンガの少ない方で、0は辞退。印刷点には加えない。
- 実際に出したラウンドと選択を既存の履歴から再現する。給餌・繁殖や既存の先行効果を繰り返さず、変更範囲は実験用2〜4人プールだけ。BGAの人数別実配布、C099・A100の処理は対象外。

## #1015：種まき・畑系6枚の対応範囲

- **D141 種屋**：[印刷カード](https://agricola.cloudfree.jp/wp-content/uploads/D141.jpg)の人数表記は3人以上。小麦を得るのは職業を出した直後と、本人が「小麦の種」を使った時で、種まき一般ではない。新しい2人の実験プールからだけ除外し、既存の3・4人での効果や、当時のカード定義を保存している2人対戦は変えない。
- **A020／C020**：指定ラウンドと支払額はプレイ可否・実支払いで共有する（#1735、#1482／#1736）。A020 の固定費用欄は空のまま、ラウンド別の実費用を仕様の `cost_expr` に保持する。
- **E018／A105／A017**：それぞれ小進歩確定後の任意支払い（#1733）、実タイルを得た時の本人への支給（#1739）、累積家畜の収容完了後の一度限りの耕作（#1737）。汎用の予約Web画面や同時効果の全組合せを追加するものではない。

## A016 踏み粘土：柵の支払いを所有者が選ぶ（#550）

[印刷カードの画像](https://agricola.cloudfree.jp/wp-content/uploads/A016.jpg)は木材の代わりにレンガを使ってよいとし、[Lookout 2016年改訂版付録 p.7](https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=7)では新しい柵を1本ずつ木材1で数える。したがって無料分・割引を先に反映し、残った柵の支払いを木だけ、レンガだけ、または混合から選べる。両方を合わせても足りなければ支払いも配置も行わない。既存の支払未指定の棋譜は従来どおり再演する。農場の再開発では追加の柵だけが対象で、改築本体は含めない（#1647と既存の実盤・評価回帰）。BGA実配布や対局の個別挙動は未確認。

## 2026-12-06 90件一覧バッチ（B051/B068/B072/B074/B076/B078/B083/B084/B104/B156/B163/D015/E015）

90件一覧のうち #424 が塞いでいた13枚について、#739 マージ後の `main` を再点検し、残存項目のみを反映した。以下は仕様JSONだけでは決まらない解釈の記録。`origin/main` の取り込み（2026-12-17）では、既に現在の `main` が取り込んだ同内容（B068/B072/B074/B076/B078/B083/B084 の `played_area` 化など）は現在の `main` を正とし、B084/B104 の動物名は現行語彙の `boar`（Issue #423 統一）に合わせて旧 `wild_boar` 表記は採用しない。

1. **E015 釘入れかご — 木材累積スペースのカテゴリセレクタ**
   - 台帳 `card_text`「木材の累積スペースを使うたびに」はスペース名を列挙しない。カテゴリセレクタ `any_wood_accumulation` を採用した。
   - 根拠：`docs/bga-card-effect-vocabulary.md` のカテゴリセレクタ表（`any_wood_accumulation`）に加え、B017（森林鋤）が同一効果形を `spaces: [forest, copse, grove]` と列挙していること。ゲーム内に木材累積スペースはこの3つだけなので両表記は同値。
   - 影響：E015 は未実装（`implementation_status: not_started`）なので Rust 変更なし。

2. **B163 牧師 — プレイ後に条件を満たした時点での1度だけの発動**
   - 台帳 `card_text`「部屋2つだけの家に住んでいるのが自分だけなら、木材3、レンガ2、葦1、石材1を得る（ただし一度だけ）。」にはプレイ時という発動条件がない。`on_play` + `once_per_play` は原文より狭い。
   - 対応：`trigger: passive`、`frequency: once_per_game`、`snapshot: live_state` とし、「プレイ時すでに条件を満たしていれば即座に、そうでなければゲーム中に初めて満たした時点で1度だけ」解決する形にした。同型の前例は D087（`once_per_game` の継続効果）。
   - 未対応部分：`only_owner_with_two_room_house` 述語（「部屋ちょうど2の家に住むのが自分だけ」）に対応するエンジン述語はまだない。B163 は `implementation_status: not_started` のままで、実装時に述語を追加する必要がある（本PRでは設計変更として実装しない）。

3. **D015 レンガの柱 — 任意のコスト置換**
   - 台帳 `card_text`「レンガの部屋を建設するたび、レンガ5葦2の代わりにレンガ2木材1葦1を支払ってもよい。」
   - 対応：`trigger: when_buying`（支払い時の置換）、`optional: true`（「〜してもよい」）、`decision_owner: owner`。コスト式は語彙ドキュメントの `discount_cost` 拡張にある `scope: clay_room` + `cost_override`（V04提案表の `brick_room` は Issue #423 の統一で `clay_room` とする） で表現し、`standard_cost`（レンガ5+葦2）と置換後コスト（レンガ2+木材1+葦1）を併記した。従来の `good/amount` テーブル形は「レンガ5→2の割引」しか表せず、葦1→木材1の入れ替えを表現できなかった。
   - 併用不可：語彙ドキュメントの `discount_cost` 拡張が D121 左官の `non_stacking_with` として本カードを名指ししているため `non_stacking_with: ["D121"]` を記録した。
   - 影響：D015 は `main` に未実装（`implementation_status: not_started`）なので本PRでは Rust を触らない。

### C116 調度品職人：職業コストとカード固有の追加費用（#1970）

[改訂版公式ルール p.11](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=11)
は授業・追加授業で払う食料を職業コストとし、カード自体に書かれた追加費用を区別する。
C116が木材へ換算するのは、C116を出した後に本人が払った職業コストだけ。
例：追加授業の食料2とC120固有の食料1を払っても、得る木材は2。
この区別は旧監査 [Q-1](impl-source-check.md#q-1-c116-調度品職人-職業コストに手数料を含むか解消)
の「印刷された費用のみ」という解釈に優先する。

## 2026-12-13 C帯 `needs_resolution` バッチ C1-5 一次出典照合（C087/C093/C100/C104/C110）

Lane-C Batch C1-5 として、未着手の `needs_resolution` 5枚（`C087`・`C093`・`C100`・`C104`・`C110`）について、Lookout 公式ルールブック・公式付録、Unofficial Compendium v4.1、BGA アグリコラカード情報 wiki、BGA フォーラム／バグ報告を照合した。`AGENTS.md` §6 に従い、カード原文や公式PDFの逐語抜粋は収録しない。5枚とも既存語彙・エンジン基盤の不足（および `C104` の5回目以降使用の未確定）があるため、フェイルクローズ方針に従い全5枚 `needs_resolution` を維持した。

### 1. C087 左官屋（Mason、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ時に石の部屋1つをこのカード上に置く。所有者が**石の家かつ4部屋以上**になった後、いつでも（ゲーム中1回限り・任意）建築資材を支払わずにその石の部屋を農場へ追加できる。配置先は公式ルールブック pp.7–8 の通常の部屋建設規則（既存部屋と辺で直交隣接する未使用の農場マス）に従う。
- **残るブロッカー（語彙・基盤のみ）**:
  - V07：カード上に石の部屋タイルを保管・消費する操作（`add_to_card_storage` / `item_kind: "stone_room"`）が現行語彙・エンジン未登録。
  - V10：`anytime` フリーアクション受付窓（手番境界・取消境界・決定論的再演）が未整備（`A071`/`C018`/`C057` と同一のフェイルクローズ条件）。
- **出典**:
  - Lookout 公式ルールブック pp.7–8（部屋建設規則）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C087 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C087）: https://agricola.cloudfree.jp/?p=3002
  - BGA バグ報告 #111642（開発者 `not a bug` 判定：石の家＋4部屋以上の双方が必要）: https://br.boardgamearena.com/bug?id=111642

### 2. C093 内地管理者（Inner Districts Director、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者が基本累積スペース「森林」または「粘土坑」を使うたび、任意で一般ストックから石材1をもう片方のスペースへ置くことができる。石材を置いた場合に限り、すぐに未配置の人物1人を通常の合法スペースへ追加配置できる（石材を置かない場合は追加配置不可）。Compendium v4.1 の明示裁定により、**同一手番内で2回連鎖使用**できる（例：森林使用→粘土坑へ石1→即座に粘土坑へ2人目を配置して粘土＋石1を取得→森林へ石1→即座に3人目を配置）。
- **残るブロッカー（語彙・基盤のみ）**:
  - V03：対となる累積スペースへ異種品物（石材）を置く操作（`add_good_to_accumulation` + `other_of_pair(["forest","clay_pit"])`）および累積スペースの異種品物保持が未実装。
  - V02/V05：未配置人物の即時追加配置窓（`has_unplaced_person` + `place_unplaced_person`、同一手番内連鎖を含む）が未実装（`C003`/`C130` と同一）。
- **出典**:
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C093 項・同一手番2回使用可の注釈）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C093）: https://agricola.cloudfree.jp/?p=2996

### 3. C100 使用人頭（Butler、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：プレイ前提条件はなく、ラウンド12〜14でも職業としてプレイ可能（ただし得点ボーナスは得られない）。ラウンド11以前にプレイしており、かつ最終得点計算時に**家の部屋数が家族人数を厳密に上回っている**（`rooms > people`、同数は不可）場合にボーナス4点を得る。石の家ボーナス重複制限の対象外。
- **残るブロッカー（語彙・基盤のみ）**:
  - V02：最終得点計算時（`end_scoring`）に「当該カードをラウンド11以前にプレイしたか（`played_round <= 11`）」を評価する述語およびカードごとのプレイラウンド追跡が現行語彙・エンジン未登録（現行の `round_number` は `n`/`min` のみ、`round_in` は現在ラウンド判定）。
- **出典**:
  - Agricola Revised Edition Unofficial Compendium v4.1（p.33, C100 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C100）: https://agricola.cloudfree.jp/?p=2989

### 4. C104 コレクター（Collector、職業）— 10種品物確定・5回目以降使用の未確定および語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：所有者専用のアクションスペースとなる。1/2/3/4回目の使用時に物乞いカード1枚（-3点）と、任意の異なる種類の品物6/7/8/9個を得る。選択可能な「品物（Goods）」は2016年改訂版公式付録 p.3 および BGA フォーラム（`t=24008`）により、**木材・レンガ・葦・石材・小麦・野菜・食料・羊・猪・牛の全10種**と確定（2011年旧版プレイテスト文言と異なり食料を含む）。
- **未確定事項（5回目以降の使用可否・挙動）**：公式ルール・付録・Compendium v4.1・BGA wiki・BGA バグ報告のいずれにも5回目以降の使用時の挙動が明記されていないため、推測せず保留とする。
  1. **選択肢1（4回上限・5回目以降は使用不可）**：根拠【中】。カード文面が「1/2/3/4回目」のみを規定し、「4回目以降（`4th+`）」やフォールバックを記していない。
  2. **選択肢2（5回目以降も使用可能だが物乞い1枚のみ・品物0個、MQ-13 暫定既定）**：根拠【弱】。分類作業時の暫定既定であり、公式・BGA の裏付けがない。
  3. **選択肢3（5回目以降も物乞い1枚＋異種品物9個で上限固定）**：根拠【弱】。他カードで上限固定を示す `4+` 表記がない。
- **残るブロッカー（語彙・基盤）**:
  - V13：所有者専用のカードアクションスペース（`grant_card_action_space`, `visibility: "owner_only"`、`D023`/`E161` と同一）。
  - V11：物乞いカードの直接獲得（`gain_begging_marker`）。
  - V02：ゲーム内スペース使用回数カウンタ（`space_use_count_this_game`）および10種品物からの異種N個選択。
- **出典**:
  - Lookout 公式付録 p.3（Goods 定義：10種）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C104 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C104）: https://agricola.cloudfree.jp/?p=2985
  - BGA フォーラム（`t=24008`、食料を含む全10種の選択可否）: https://tr.boardgamearena.com/forum/viewtopic.php?t=24008

### 5. C110 自家醸造師（Home Brewer、職業）— ルール解釈確定・語彙/基盤不足により `needs_resolution` 維持
- **確定した解釈**：各収穫の**畑フェイズ終了後**（給餌フェイズ開始前）に、任意で各収穫1回限り、個人ストックの小麦ちょうど1つを**食料3**または**ボーナス1点**のいずれかに変換できる。畑フェイズ直後のため、その収穫で畑から得た小麦を消費でき、得た食料3を直後の給餌フェイズに使用できる。
- **残るブロッカー（語彙・基盤のみ）**:
  - V01：畑フェイズ後・給餌フェイズ前のトリガー `after_field_phase` が現行語彙・エンジン未登録（`C054` と同一ブロッカー。仕様JSONでは `C054` の先例に従い暫定的に `harvest_feeding` で近似しているため、`after_field_phase` 登録・実装まで `needs_resolution` を維持）。
- **出典**:
  - Agricola Revised Edition Unofficial Compendium v4.1（p.34, C110 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
  - BGA アグリコラカード情報 wiki（C110）: https://agricola.cloudfree.jp/?p=2979

## 2026-12-18 Issue #155：ドラフト慣行の決定とDraftRuleset既定値への反映（#2063）

Issue #155 の未決定4点が2026-12-18に本人決定された。パス方向（職業・小進歩とも右回り）と初回スタートプレイヤー（ドラフト開始前のランダム抽選）は2026-11-09の人間決定で確定済み。出典は #155 の決定記録コメント（本人決定）であり、公式ルール・付録は変則ルールの紹介例を示すのみで、採用判断はプロジェクト決定である。

| 項目 | 確定値 | 根拠 |
|---|---|---|
| 7-7のフェーズ順 | **職業→小進歩の順次** | 2026-12-18 人間決定（#155 決定記録コメント） |
| 10-7同時 | **全員同時コミット。時間切れは未選択のプレイヤーをランダムな合法ピックで補う** | 同上 |
| 2人戦・3人戦 | **同じ循環ルールで採用し、人数別の例外は作らない** | 同上 |
| `ruleset_id` | **`draft-10-7-clockwise`（採用ルールが読める名前）。旧ID `issue-155-4p-10-7-v1` は読み取り互換を保つ** | 同上 |

実装上の対応（PR #2176 でコード導入、#2063分割1/2 で既定値化と記録、#2063分割2/2・Issue #2173 でドラフト開始配線）:

- `DraftRuleset::default()` / `DraftRuleset::project_default()` が確定値（右回り・右回り・職業先行・`draft-10-7-clockwise`）を返す。方向・フェーズ順の明示入力がなくてもドラフトを開始でき、#104残件の「明示入力がない場合の開始拒否」をエンジン層で解消した。カスタム慣行は `DraftRuleset::explicit` で明示する。
- 時間切れ補完は canonical ruleset ではドラフトseed由来の乱数で各席の提示束から1枚ずつ選び、記録アクションだけで完全再演できる。旧ID・独自 `ruleset_id` は従来の辞書順フォールバックを維持し、過去の再演結果を変えない（保存形式の互換は変更しない）。
- ブラウザUIは確定値を既定表示（職業先行チェックボックス既定ON、受渡方向は右回りのみ）。`/api/draft/new` が `draft_7_7` の `occupation_phase_first` 明示を要求する契約は#104の「設定として明示」仕様に基づく現行のままとした。詳細は `docs/draft-protocol-m11.md` §13。
- ドラフト開始の適用配線（#2063分割2/2、Issue #2173）: `draft_game::draft_setup_from_card_set` がカードセットから `DraftRuleset::default()` を用いた開始準備済み `DraftSetup` を構築し、方向・フェーズ順の明示入力がなくても検証込みでドラフトを開始できる。供給不足・人数範囲外・空ラベルは構築時に拒否する。7-7の既定値での開始から実ゲーム移行と再演の統合テストを `tests/m11_draft_game.rs`・`tests/m11_draft_observation.rs` に追加した。`/api/draft/new` の契約は従来どおり。

## 2026-12-19 B039 機織り機（Loom）— コスト2 woodの確定と実装（#778 切り分け移植）

- **確定した解釈（印刷本文どおり）**: コストは**木2**。前提は**職業2**、1勝利点。各収穫の畑フェイズに、羊が1/4/7頭以上いれば食料1/2/3（最高段のみ1回）。得点計算で**羊3頭につきボーナス1点**（端数切り捨て）。発動条件・対象範囲・コストは PR #778 の B039 定義を移植し、正は印刷本文（`data/bga-card-specs/B039.json`・台帳カード本文）とする。
- **コストの根拠**: BGA バグ [#42953](https://boardgamearena.com/bug?id=42953)「B039 Loom has wrong cost — Cost should be 2 wood, it displays and executes as 1 wood」（2021-06-15 Fixed、Tisaac 報告）。main 台帳・旧 spec の `wood:1` と [agricola.cloudfree.jp のコスト表「1 木」](https://agricola.cloudfree.jp/?p=3218)はいずれも修正前の値であり、現行印刷コストの根拠に使わない。PR #778 の review 記録では Lookout Rules/Appendix PDFs と Compendium v4.1 でも 2 wood を確認と記録されている（当該 PDF は本移植では直接参照せず、上記バグページを2026-12-19に直接確認して裏付けた）。
- **実装**: `HarvestFieldRule::SheepThresholds`（羊1/4/7頭→食料1/2/3）と `ScoreBonusRule::SheepPerThree`（羊/3）を enum tail に追加し、D038 搾乳台（`CattleThresholds`/`CattlePerTwo`）と同型で解決4箇所（ディスパッチャ、legacy ヘルパ2種、`end_game_bonus_for_definitions`）を配線。新 CardEffect variant・EventKind・保存フィールドは追加しない。定義は `src/cards/band_b.rs` の `verified_band_b_cards()`（2-4人プール、2人プリセット・M6 digest 不影響）。
- **出典**:
  - BGA バグ #42953（コスト2 wood、Fixed 2021-06-15）: https://boardgamearena.com/bug?id=42953
  - BGA アグリコラカード情報 wiki（B039 機織り機）: https://agricola.cloudfree.jp/?p=3218 （コスト表記「1 木」は修正前レフ）
  - PR #778（B039 切り分け元、review.notes に Lookout 付録PDF・Compendium v4.1 の照合記録）
## E159 老いた守銭奴（Old Miser）：4人戦限定・食料軽減と家族2点化の実装裁定（2026-12-19、PR #778 からの切り分け）

- **出典**: `data/bga-card-specs/E159.json` の印刷本文（「各収穫の食糧供給フェイズで、家族1人あたりに必要となる食料が1つ減る。得点計算時、家族はそれぞれ3点ではなく2点として扱われる。」、BGA wiki `?p=2594`、第三者的照合）と PR #778 の仕様確定ブロック。
- **食料軽減（Passive）**: 収穫食料フェイズで各家族の必要食料を1軽減（大人2→1、新生児1→0）。プレイ時に `PassiveRule::FeedingDiscountPerPerson(1)` が `Player::feeding_discount_per_person` へ加算され、`harvest::feed` の `owed` 計算（大人 `2u32.saturating_sub(d)`、新生児 `1u32.saturating_sub(d)`、`owed = 大人数*大人料 + 新生児数*新生児料`）が優先順位ループ前に一度だけ参照する。
- **終了時得点（EndGameBonus）**: 家族1人あたり2点。通常の家族カテゴリ（3点/人）はそのままに、差分 `-family` を `end_game_bonus_for_definitions` の `ScoreBonusRule::FamilyWorthTwoInsteadOfThree` として `card_bonus` に計上する。負の得点カテゴリにしないので `C135` 村長の「減点なし」判定には影響しない。
- **4人戦限定の実装方式**: 台帳の `eligible_2/3/4` は一次資料に人数記載がなく（BGA wiki・カードリストに人数欄なし）`unknown` のまま維持する。プール除外は `verified_band_e_cards()` 冒頭の `Prerequisite { MinimumPlayers(4) }` が `registry::merge_card_variants` の既定導出で eligibility `{4}` を作り、2/3人戦の `CardPool` から外す方式（`A155`/`B153` と同じ）に依拠する。
- **C3a 遵守**: 新規 `Player` フィールド `feeding_discount_per_person` は `data/player-model-allowlist.json` に登録した。既存の型付き拡張スロット（`cost_waivers` 等）に食料要求の修正を表現する場所がないためで、理由は当該 PR 本文に記録する。フィールドは `u32_is_zero` でゼロ時スキップ、`PlayerHashMaterialV5` には含めない（`LOG_VERSION=5` のまま）。

## 2026-12-23 A158 台所の芸術家（Culinary Artist）— 小劇場交換への定義修正（tier-2）

- **A158 台所の芸術家（Culinary Artist）**：誤転記されていた「他者の森使用時に食料4→木材1」を、印刷本文どおり「他のプレイヤーが累積スペース小劇場（`traveling_players`）を使うたび、小麦/羊/野菜1つを食料4/5/7に交換できる」へ修正。ヘルパ `a158_exchange_on_other_traveling_players`（`src/other_player_interrupt_t3_ops.rs`、選択肢 enum `A158ExchangeChoice`）、仕様 `data/bga-card-specs/A158.json`・テスト契約 `data/bga-card-tests/A158.json`（`scripts/build_bga_card_specs.py` の CARDS 表も同期）・シナリオテスト `src/card_events/a158_culinary_artist_scenario_tests.rs` も同期。小麦・野菜は所有者の供給から、羊は牧場・厩・カード家畜保有小屋・ペットのいずれかの有効な場所から1頭支払う（既存の `remove_animals_from_any_location` を再利用）。レート 4/5/7 は小麦/羊/野菜の記載順に対応する。出典：BGA wiki (`?p=3267`, 2026-12-23 再確認、印刷本文＝台帳 `card_text` と一致) / 英語カードリスト (`cardlist_en`, A158 = Culinary Artist)。4人戦限定の資格は台帳の `eligibility_basis: consul_dirigens_rule`（小劇場は4人戦のみの累積スペース）に依拠。先行例：A149 の小劇場修正（2026-12-04）。旧解釈（森・食料4→木材1）には印刷上の根拠がなく却下。エンジン配線は A154 と同じヘルパ専用定義（未配線・配布プール外）を維持する。
## 2026-12-20 A150 舞台の裏方（Stagehand）— 仕様の農地/耕作誤転記を小劇場＋柵/厩/部屋へ修正（シナリオテスト追加PR）

- **確定した解釈（印刷本文どおり）**: 他のプレイヤーが累積スペース「小劇場」（`traveling_players`、4人盤面のみ）を使うたびに、所有者は任意で「柵の建設」「厩の建設」「部屋の建設」から1つを選んで実行できる。発動は他者のみ（`other_player_only`）、頻度は使うたび（`every_use`）、任意（`optional: true`、`decision_owner: owner`）。
- **修正内容**: 仕様 `data/bga-card-specs/A150.json` のトリガー `worker_space_used: farmland` → `traveling_players`、選択肢 `cultivation`/`fencing`/`build_stables` → `fencing`/`build_stables`/`build_rooms`（`build_rooms` の欠落と `cultivation` の誤混入を是正）。実装 `src/other_player_interrupt_t3_ops.rs` のハンドラ `a150_on_other_farmland` → `a150_on_other_traveling_players`（`Space::TravelingPlayers` のみ受理）、`A150ActionChoice::Sow` → `BuildRoom`。契約 `data/bga-card-tests/A150.json` と `scripts/build_bga_card_specs.py` の A150 エントリも同期。
- **出典**: 台帳 `data/bga-card-base-ledger.csv` の A150 行 `card_text`（AGENTS §6 の台帳例外による収録）。`card_text` 側が正しいことは `docs/a-band-a085-a168-selection-2026-12-08.md` §6.1 が BGA カードページ（`?p=3275`）を再取得して確認した（2026-12-08）。是正方針は `docs/open-pr-triage-2026-12-04.md` の A150 行に記録済み。同型の農地/耕作誤転記は A149（本ファイル 2026-12-04 A帯節）で既に修正済み。
- **整合の傍証**: 小劇場は4人盤面にのみ存在し（`src/rule_invariants.rs` の盤面在否アサーション）、台帳・仕様の `eligible_4=yes / 3=no / 2=no` と一致する。農地トリガーのままではこの4人限定条件と整合しない。
- **実装の残件（本PRの範囲外）**: `OtherPlayerInterruptCard` は未配線ヘルパのため A150 は `CardPool` に入らず、柵・部屋のサブアクション即時解決を含む実動配線は決定キュー等の新機構が必要（新Issue対象）。共有プリミティブ `StagehandAction::Cultivation` の列挙名とテスト名は保護 `tests/other_player_interrupt_ops.rs` がピン留めしているため据え置き。監査記録: `docs/audit/A150-scenario-coverage-2026-12-20.md`。

## 2026-12-21 Issue #1971: 複合種別カードの配布枚数の数え方（D025 ほか `multi_type` 4枚）

台帳 `data/bga-card-base-ledger.csv` で `kind=multi_type` なのは A060 東洋かまど（A帯 L61）・D025 魔女の踊り場（D帯 L530）・D059 掘り土窯（D帯 L564）・D060 大製陶所（D帯 L565）の4枚のみ。本節は、これら複合種別カードを配布・ドラフト・検証ゲートでどう数えるかを決定記録として残すものである（2026-12-14 C0 記録の `multi_type_counting` 結論を正式化・明文化したもので、内容の変更ではない）。カード実装・台帳CSVは変更しない。

### 決定

1. **配布・ドラフト時のデッキ枠：複合種別カードはすべて「小進歩1枚」として数える。** 職業枠には数えず、大進歩供給ボードにも置かない。根拠は、これらがいずれも小進歩帯（001–084）のカード裏面を持ち、Artifex / Dulcinaria 等の拡張デッキは小進歩60枚＋職業60枚で構成されるため（PlayAgricola `id=8237`・拡張デッキ構成仕様、Lookout Farmers of the Moor RE Rules EN、Compendium v4.1）。
2. **場に出た後の効果判定・条件充足では同時に複数役を数えない。** A060 / D059 / D060 は「小進歩1枚または大進歩1枚の有利な方」いずれか一方として数える（Compendium v4.1、A060 に関する Lookout 裁定 BGG `#1993849`）。D025 は「種をまける畑（畑タイルではない）・職業・効果を持たない大進歩かまど」の3役を持つが、単一の条件判定では1役のみを申告する（BGG `#2555413`）。
3. **大進歩としての側面は「プレイ後の場での数え方」と「かまど等の返却交換コスト」にのみ関わる。** 配布枚数・ドラフトプール構成・デッキ構築・40+40 検証ゲートのカウントには影響しない。
4. **40+40 検証ゲート：** `multi_type` は公式実物照合およびエンジン対応が完了するまで加算しない（`scripts/card_verification_blockers.py` の fail-closed 扱いを維持）。
5. **D025 固有：** BGA では未実装で、BGA wiki の未実装一覧（`/unimplemented/`）にのみ掲載される（2026-12-21 再確認）。印刷本文は「小さい進歩」アクションでのみ出せること、かまどの変換・パン焼き効果は持たないこと（Lookout 開発チームエラッタ BGG `#2592254`、調理場等への返却交換は可）を確認済み。配布は小進歩1枚として数える。

### 適用範囲

- **適用する**：初期配布・10-7 ドラフトを含むデッキ構築時の枚数カウント、ドラフトプール構成、デッキ枚数の内訳、40+40 検証ゲートのカウント。
- **適用しない**：プレイ後の場での役判定・条件充足判定（決定2を適用）、コストとしての返却交換処理、印刷カードの実物照合（`docs/card-catalog-ae-audit.csv` は `unverified` 維持）。
- 本決定はカード実装・エンジン語彙・台帳CSVを変更しない。複合ロールの語彙・基盤（`multi_type` のエンジン表現等）は別途の基盤課題として扱う。

### 根拠（台帳とBGA）

- 台帳（`data/bga-card-base-ledger.csv`）：4枚とも `kind=multi_type`・`action=special`・`source_url` は BGA wiki（D025 のみ未実装一覧）。A060 `?p=3365`・D059 `?p=2862`・D060 `?p=2861` は BGA wiki の基本情報で区分が「小進歩|大進歩」と表示されることを 2026-12-21 に再確認した。D025 は `/unimplemented/` 掲載のみ（2026-12-21 再確認）。
- BGA 印刷本文（台帳 `card_text` および BGA wiki）：A060「いつでも: 野菜1→食料4 … パンを焼く: 小麦1→食料2」、D059「いつでも: 野菜1→食料3 …」、D060「いつでも: レンガ1→食料2 …」、D025「このカードは種をまける畑であり、職業であり、また、効果を持たない大きい進歩の『かまど』である。このカードは『小さい進歩』アクションでのみ出せる。」
- 一次出典・裁定：Lookout Farmers of the Moor RE Rules EN、Unofficial Compendium v4.1、BGG `#2592254`（D025 エラッタ）・`#2555413`（D025 単一役制約）・`#1993849`（A060 有利な方1つ）。詳細な照合経緯は 2026-12-14 C0 記録（本ファイル）を参照。

## 2026-12-22 Issue #2189: D080 レンガハンマー（Brick Hammer）— 印刷コスト判定での実装

- **印刷本文**: 「レンガ2以上をコストとする進歩を建設するたび、その後石材1を得る。」（台帳 `card_text`、BGA wiki `?p=2841`）。コストは「1 木/1 飯」の選択コストで、別個の基本コストは存在しない（台帳 `cost=unknown` は wiki の選択表記によるもの。E030 子供のおもちゃと同じ整理で `play.cost: null` + `play.cost_expr: one_of(wood:1, food:1)`、`alternative_cost_notes: null`）。前提なし、印刷得点0。
- **判定対象（印刷コストか支払額か）**: 発動判定は進歩の**印刷コスト**（カード定義の `cost`／大進歩の `Improvement::cost()`）で行い、割引・代替支払い・実際に払った枚数では判定しない。これは Issue #2583（「何をしたとき」の確定）と Issue #2584（印刷コストと支払額が食い違う事例の切り分け）の結論に沿う。大進歩はかまど返却による調理場への改良も「建設」として数える（E128 馬具屋の裁定と同じ扱い）。他プレイヤーの建設は対象外、任意ではなく必須（`optional: false`, `frequency: every_improvement`, 所有者のみ）。
- **選択コストの小進歩の扱い**: 印刷コストが選択式の小進歩（例: A064「木材1とレンガ4、または石材2」、B043、C044）は、レンガ側の枝が2以上であれば対象と数える。OSS 実装（`titanxxh/open-agricola` の `D080_BrickHammer.ts` は `getPrintedImprovementResourceCost` で基本コストと `altCosts` の最大値を取る）と一致する。
- **実装**: 新 `CardEffect::AfterImprovementGainIfPrintedCost { good, amount, cost_good, cost_min_amount }` を enum tail に追加（D080 = stone 1 / clay 2）。小進歩プレイは `src/card_events/dispatch.rs` の After 走査で `cards::printed_minor_improvement_cost`（カード定義コスト＋`PlayCost` 各枝の最大値）を渡し、大進歩は `engine::grant_after_improvement_printed_cost_gain` を `buy_improvement` 経路（`buy_improvement_on_space`）と、それを迂回する付与/無料建設の3経路（`engine/anytime.rs` の E027 カウンター建設、`card_events/counters.rs` の E027、`card_events/on_play.rs` の A027 固定コスト建設）に配線した。汎用フェーズ走査（`card_events/conditions.rs` / `resolve.rs`）は二重付与を避けるため明示的に無効化している。
- **範囲外（本 PR では扱わない既知の制約）**:
  - D027 再教育の大進歩交換は「建設」ではなく交換のため対象外。
  - `PlayCost` のプレイ検証経路は、B075 型の「進歩コスト支払い前の木材獲得」(`payer_before_improvement_cost`) と `substitution_plan` を通らない（`PlayCost` 利用カード共通の既存ギャップ。D080 固有ではなく、基盤変更は Issue の範囲外）。
  - かまど返却による調理場建設の印刷レンガ（4/5）での発動可否は E054 密輸品で未確定の論点（案A/案B）と同型だが、D080 は印刷コスト判定のため案A（発動する）で実装している。BGA 実機ログによる一次裏付けは未取得。
- **出典**: BGA カード情報 wiki (`https://agricola.cloudfree.jp/?p=2841`)、Issue #2583 / #2584 の確定コメント、`docs/bga-card-effect-vocabulary.md` の `improvement_matches` 行（D080 を明示）、OSS 実装 `titanxxh/open-agricola`（`shared/cards/D/D080_BrickHammer.ts`, 印刷コスト判定の補助 `improvement-helpers.ts`）と `dennishorte/battlestar`（`minorD/index.js` に BrickHammer、支払額判定側の実装）。

## 2026-12-22 Issue #2266: E166 実装完了記録

2026-12-14 の E166 ルール解釈（本書の Lane-C C3-7 記録）を維持し、そこで未実装として残した通常ゲーム経路を実装した。新たなルール解釈・印刷カード原文の転載は行っていない。

- **参照・根拠**: Agricola (Revised Edition) Unofficial Compendium v4.1 p.44 と BGA wiki `?p=2587`（いずれも二次資料）に基づく既存の意味論を踏襲し、小劇場のエンジンIDは既存の `Space::TravelingPlayers` に対応付ける。人数適格は Lookout 公式2016改訂ルールの番号148–168の4人用規則を適用し、E166は4人戦のみに登録する。公式印刷カード画像の直接確認を主張しない。
- **実装結果**: `verified_band_e_cards` に無料・0点の職業として登録。Fishing / Traveling Players の通常 worker dispatch で使用前累積食料を確認し、使用前に1個以上ある時だけ所有者へ任意選択を提示する。受諾時は通常獲得食料1の支払い、対スペースへの食料1加算、牛1の配置・家畜獲得フックをpending再開時に一括処理し、辞退は状態を変えない。
- **検証契約**: `data/bga-card-tests/E166.json` を integration ケースにし、Rust のE166固有シナリオテストは Fishing の受諾、Traveling Players の辞退、使用前0個で選択肢を出さない境界を確認する。
- **状態**: `data/bga-card-specs/E166.json` の `unresolved_fields` を空にし `bga_checked` / `tested`、`data/bga-card-base-ledger.csv` も `bga_checked` / `tested` とした。公式印刷物の監査状態（`docs/card-catalog-ae-audit.csv`）は変更していない。

## 2026-12-23 C059 シュナップス蒸留所：5つ目・6つ目の野菜の数え方（PR #919 切り分け）

- **決定**: 終了時の「5つ目と6つ目の野菜」は、通常の野菜の得点カテゴリと同じ合計で数える。対象は供給、農場の畑、カード畑の野菜と、B133 が得点計算のはじめに与える野菜。5個で1点、6個以上で2点の上限は変えない。
- **変更前**: `ScoreBonusRule::VegetablesFifthSixth` は供給の野菜だけを数えていた（PR #546）。同 PR は畑の野菜を対象外としたが、典拠は記していない。
- **公式の根拠**: 採点時の野菜は、供給と畑にある物の合計で数え、畑と名乗るカードの上の野菜も含む。[公式付録 p.11「The Scoring in Detail」](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=11)、[公式ルールブック p.12「Details on Scoring」](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=12)。同じ付録は、工房3種のボーナスについては供給にある建築資材だけが対象だと明記している。C059 の本文（台帳 `card_text`）に、供給に限る語は無い。
- **既存の判断との整合**: 本書「畑タイル・カード畑・作物の数え方（#728）」は、終了時の作物点に畑に残る所有作物を含める。D031・D100・E135 も `Player::total_crop` を使い、D100 は B133 の野菜も加える。
- **曖昧な点**: C059 を名指しした公式裁定は見つかっていない。上の決定は一般の採点規定の適用である。非公式の OSS 実装は割れており、`titanxxh/open-agricola`（`C059_SchnappsDistillery.ts`、`e0e69a3`）は供給と畑の合計、`dennishorte/battlestar`（`SchnappsDistillery.js`、`ca86146`）は供給だけを数える。BGA の実機ログでの確認は未取得。
- **影響**: C059 を出したプレイヤーで、供給の野菜が6個未満、かつ畑・カード畑・B133 の野菜を足した合計が5個以上になる場合に、終了時得点が1〜2点増えることがある。点が減る場合は無い。給餌フェイズの交換は供給の野菜だけを払い、変更しない。
- **残る制約**: Web の給餌画面には C059 の交換を選ぶ項目が無い（エンジンと給餌の入力 `c059_cook` は対応済み）。このため仕様・台帳の `implementation_status` は `in_progress` のままにする。

## 2026-12-23 C010 二段ベッド（Bunk Beds）— 「ちょうど4部屋」裁定（Issue #2014、住居語彙 U-1）

- **印刷本文（台帳転記）**: 「部屋が4つあれば、あなたの家は5人まで住むことができる。」コスト木1、前提は大きい進歩2、得点0。台帳（`data/bga-card-base-ledger.csv` C010行）と BGA カード情報 wiki（`https://agricola.cloudfree.jp/?p=3079`、2026-12-23 確認）で同一文を確認した。英訳集 Agricola Revised Edition Unofficial Compendium v4.1 は「Once you have 4 rooms, your house can hold 5 people.」と転記する（いずれも二次資料。公式印刷カード画像の直接確認は主張しない）。
- **裁定（U-1）**: 効果は「部屋ちょうど4で定員5」。本文は定員+1ではなく結果の定員値5を述べており、部屋5では家自体が既に5人を収めるため6人目を与えない。仕様述語 `room_count {n: 4}` はプロジェクト内の exact-count 表記（A013「木の家ちょうど2部屋」・C123「ちょうど2部屋」と同形）であり、「4以上」は `{min}` 表記（D087）で別に書く。家族数上限5（通常ルール）のため増員合法性への実戦差は生じないが、定員値自体は本文どおり5とする。
- **実装状況**: 本番経路は PR #2879 でこの裁定どおり実装済み（`Player::housing_capacity` の派生判定と `PassiveRule::BunkBeds`。部屋3→3・部屋4→5・部屋5→5 は `src/cards/per_card/c010.rs` が固定）。本追随変更では、基盤プリセット `ConditionalHousingRule::c010_bunk_beds()` の `MinRooms(4)`（部屋5で定員6になる矛盾形）を `ExactRooms(4)` へ寄せ、部屋5の契約ケース `C010-five-rooms` を仕様・テスト契約に追加した。
- **状態**: 仕様 `data/bga-card-specs/C010.json` は `bga_checked` / `tested` を維持（未解決項目なし）。台帳側の `review=inventory_only` は全カード共通の棚卸し表記（生成器の仕様）であり、本裁定では変更しない。

## 2026-12-24 E093 牽引役（Motivator）：ストックから置いた人物の帰宅とテスト契約の訂正

- **決定**: E093 でストックから置いた人物は、そのラウンドだけ使い、帰宅フェイズで個人ストックへ戻る。家族は増えない。条件を満たせば次のラウンドもまた1人置ける。
- **根拠**: 台帳 `card_text` と BGA wiki `?p=2660`（2026-12-24 に一致を確認）の文面は「ストックにある人物1人を配置できる」で、家族を増やすとは書いていない。Unofficial Compendium v4.1 は、ストックから人物を置く同型のカードについて帰宅フェイズでストックへ戻ると説明しており、本書の E022・E125 の記録もこの共通規則に従う。wiki の寸評も、給餌の要らない実質的な増員と説明する。いずれも二次資料で、E093 を名指しした公式裁定は見つかっていない。
- **訂正した誤記**: `data/bga-card-tests/E093.json` の `E093-multiple-rounds` は、`action` に同じキー `place_person` が2つあり、JSON の読込時に片方が消えていた。また、人物が戻らない前提で2ラウンド後のストックを1としていた。キーをラウンド別に分け、2ラウンド目の配置直後のストックを2（3 → 2 → 帰宅で3 → 2）に改めた。
- **影響**: カードは未実装（`not_started`）で、エンジンの動作は変わらない。`src/worker_placement_t3_ops.rs` の補助関数はすでに `ReturnToSupply` で、この決定と一致する。
- **残る論点**: 選択を提示する時点（`docs/vocab-design/worker-placement-flow-exceptions.md` の U2）は、この決定では扱わない。

## 2026-12-24 D087 建築士（Master Builder）— 既存語彙での実装（Issue #3122・#3124）

2026-12-14 の Lane-C C2-3 記録（本書）で意味論を確定し、V10・V02・V05 の語彙不足を理由に `needs_resolution` として残した D087 を、既存語彙のみで実装した。新しいルール解釈は行わず、印刷カード原文の転載もしない。実装そのものは重複発行された2つの Issue のうち先に main へ入った PR #3192（Issue #3124）が運んでおり、同内容の PR #3172（Issue #3122）は重複として取り込みを中断した。本項は両者に共通する実装判断の記録である。

- **確定済み意味論の再確認**: 自分の家の部屋数が5部屋以上（`>= 5`）になった後、ゲーム中1回だけ「いつでも」、コスト無料で現在の家と同材質の部屋を1部屋、既存の部屋に直交隣接する未使用マスへ追加できる。この部屋追加は「部屋を増やす（Build Rooms）」アクションの実行には該当しない（BGA バグ `#77890`、開発者 titanxxh 修正、既存記録のまま）。台帳 `card_text` を正とする。
- **実装**: `src/cards/per_card/d087.rs` の `CardEffect::Anytime(AnytimeSpec { frequency: OncePerGame, commit_boundary: HardCommitImmediate, action: AnytimeActionKind::BuildRoomWithoutPerson { minimum_rooms: 5, stone_only: false } })`。V10 の anytime フリーアクション（`allowed_windows`・`card_uses_game`・ハードコミット境界）、部屋数下限の判定、無料・人物を置かない部屋追加は、いずれも C087 左官屋（`src/cards/per_card/c087.rs`）で実装済みの共通基盤を再利用しており、`CardEffect` の新バリアント追加は不要だった。
- **「Build Rooms アクションではない」こと**: 実行経路（`src/engine/anytime.rs` の `BuildRoomWithoutPerson`）は人物を置かずアクションスペースを使用済みにせず、`workers_placed` も増えないため、部屋増築アクションを契機とする他カードのトリガーは発動しない。部屋の建設自体に反応するカード（部屋建設時の報酬）は共通の `dispatch_room_build_rewards` が担当し、本カード固有の扱いはない。
- **窓の範囲（既知の制約）**: 印刷の「いつでも」のうち、実装が宣言するのは所有者の手番前後の自ターン窓（`OwnTurnBeforeWork` / `OwnTurnAfterWork`）で、C087・D013 と同じ扱い。他プレイヤーの手番中と収穫サブ窓は共通 V10 境界の配線（Issue #2636）に残る。このため `data/bga-card-specs/D087.json` の `review.status` は `needs_resolution` のまま維持し、`unresolved_fields` も書き換えない（実装の存在は `implementation_status` の機械同期と `docs/card-implementation-diff.*` が示す）。
- **部屋数の上限**: 5部屋以上で使うため6・7部屋になり得るが、既存の不変条件 `ROOM_COUNT_BOUNDS` は 2..=15 で、テスト契約 `data/bga-card-tests/D087.json` も 5→6・6→7 を期待する。上限5部屋の制約はエンジンに存在せず、この点の変更も不要。
- **出典**: 台帳 `card_text`（正）、`data/bga-card-specs/D087.json` と `data/bga-card-tests/D087.json`、Agricola (Revised Edition) Unofficial Compendium v4.1、BGA wiki `?p=2834`、BGA バグ `#77890`（いずれも二次資料・既存記録の再確認であり、公式印刷カード画像の直接確認は主張しない）。

## 2026-12-25 E093 牽引役（Motivator）— ラウンド開始時の割当付与としての実装（Issue #3445）

2026-12-24 の本項（ストックから置いた人物はそのラウンドだけ使い、帰宅フェイズでストックへ戻る。家族は増えない）を、既存の状態のみで実装した。新しい `CardEffect` / `PassiveRule` バリアントは追加していない。

- **実装**: `Game::grant_e093_extra_person`（`src/engine/work.rs`）が `Game::start_round`（`src/model.rs`）から全席について呼ばれ、印刷条件（`worker_placement_t3_ops::e093_has_no_unused_farm_spaces`）と「ストックに人物が残っている」（`family < MAX_FAMILY_MEMBERS`）を満たす席へ、そのラウンドの `work_quota` を1増やして `PublicState::temporary_workers` に `ReturnToSupply` を記録する。ラウンド境界は `work_quota` を `Player::family` から作り直し、この台帳を clear するため、これがそのまま印刷の「ストックへ戻る」になる。`Player::family`・給餌・家族点は変わらない。
- **不変条件**: `validate_player_state_with_granted_persons`（`src/model/validation_state.rs`）と `PublicState::granted_persons` を追加し、`work_quota <= family + 付与人数` だけを緩めた。`worker_placed <= work_quota` ほかの農場不変条件は厳密なまま。増分検証（`src/validation.rs`）・`rule_invariants` も同じ値を使う。`temporary_workers` は v5 ハッシュ材から除外済みなので、E093 を持たない対局の状態ハッシュは変わらない。
- **タイミング（近似）**: 評価はラウンド開始時に全席まとめて行う。開始プレイヤーにとっては印刷の「最初の手番」そのもの、他の席にとっては自分の最初の手番より前であり、自分の手番前に自分の農場を書き換える経路は無いため、実戦上の差は生じない。手番入口フック（`docs/vocab-design/worker-placement-flow-exceptions.md` の提案 `turn_entry`）は未整備のままとし、その論点（U2）は引き続き未確定である。
- **任意性の扱い**: 印刷は「配置できる」だが、エンジンは付与を自動で行う。付与された配置は置き先を選べるため放棄する利益が無く、ラウンドは全員の割当が尽きるまで進まない。提示を選ばせる決定型は U2 と合わせて別課題とする。
- **影響**: E093 を出す席のラウンドの手番数が1増える。E093 が場に出ていなければ従来と完全に同一（`grant_e093_extra_person` は即 return する）。
- **状態**: 台帳 CSV の `implementation_status` は本 PR では変更しない（`not_started` のまま。同期は台帳同期 PR が行う）。仕様 `data/bga-card-specs/E093.json` も未変更。

## 2026-12-25 E125 遅れてきた旅人（Delayed Wayfarer）— 既存語彙での実装（Issue #3596）

2026-12-14 の Lane-C Batch C3-6 記録（本書）で印刷文の解釈を確定し、語彙・エンジン基盤不足（プレイしたラウンド限定の労働フェイズ末尾に一時的なストック人物を配置する操作と同時発火順）を理由に `needs_resolution` として残した E125 を、E093 と同じ割当付与の型で実装した。新しい `CardEffect` / `PassiveRule` バリアントは追加していない。印刷カード原文の転載はしない。

- **確定済み意味論**: 台帳 `card_text` を正とする。コストなし・印刷点0・前提なし。プレイ時に好きな建築資材1（木・レンガ・葦・石）を即時獲得する。さらにこのカードを出したラウンド限り、全プレイヤーの全人物配置完了後（労働フェイズ終了時・帰宅フェイズ前）に任意で個人ストックの人物1人を配置できる。ストックに人物が残っていない（5人家族）場合は配置できない。次のラウンドには発火しない。
- **実装**: 資源は `src/cards/per_card/E125.rs` の `CardEffect::OnPlayChoiceGain`（4種×1）で、B113/B141 と同じく職業プレイの選択肢を `Detail::PlayOccupationChoice` のアクションとして渡す。印刷の獲得は任意ではないため、素の `Detail::PlayOccupation` ではプレイを拒否する（fail-closed）。付与は `Game::grant_e125_extra_person`（`src/engine/work.rs`）が `play_occupation_with_fee_impl` 内のプレイ完了時に呼ばれ、そのラウンドの `work_quota` を1増やして `PublicState::temporary_workers` に `ReturnToSupply` を記録する。ラウンド境界は `work_quota` を `Player::family` から作り直し、この台帳を clear するため、次のラウンドに再び発火することはなく、人物は帰宅フェイズでストックへ戻る（2026-12-24 の E093 項の共通規則どおり）。`Player::family`・給餌・家族点は変わらない。増分検証器（`src/validation.rs`）には、プレイした役者の割当が E125 台帳エントリと一緒にちょうど1増える場合だけを許す例外を入れた（E093 はラウンド開始時付与のためこの例外は不要だった）。
- **タイミング（近似）**: 印刷の配置は「全プレイヤーの人物配置完了後」だが、エンジンの割当モデルには労働フェイズ末尾トリガーが無いため、付与はプレイ時に行い、所有者はそのラウンドの次の手番から追加の配置を使える。これは帰宅前であり、次のラウンドには持ち越されない。厳密なフェイズ末尾発火と複数プレイヤー同時発火時の解決順は、今後の語彙整備（`docs/vocab-design/worker-placement-flow-exceptions.md` の論点）として残す。
- **任意性の扱い**: 印刷は「配置できる」だが、付与は自動で行う（E093 と同じ）。付与された配置は置き先を選べるため放棄する利益は無く、ラウンドは全員の割当が尽きるまで進まない。
- **出典**: 台帳 `card_text`（正本）、および `data/bga-card-specs/E125.json` の references（BGA アグリコラカード情報 wiki `?p=2628`（非公式、2026-12-14 確認）、English list page（非公式）、Unofficial Compendium v4.1（非公式）、Lookout 公式 2016 改訂版ルール・付録（公式 PDF））。E125 を名指しした公式裁定は見つかっておらず、解釈は台帳正本と非公式資料の一致、および公式ルールの一般規則（個人ストックの人物・労働フェイズ・帰宅フェイズ）に基づく。
- **状態**: 台帳 CSV の `implementation_status` は本 PR では変更しない（`not_started` のまま。同期は台帳同期 PR が行う）。仕様 `data/bga-card-specs/E125.json` の `review` は語彙不足の解消に合わせ `bga_checked` とした。

## 2026-12-25 D059 掘り土窯（Earth Oven）— 既存語彙での実装（Issue #3443）

2026-12-14 の Lane-C Batch C0 記録（本書）で意味論を確定し、`multi_type`・V08 返却・V04 変換施設の語彙不足を理由に `needs_resolution` として残した D059 を、既存語彙のみで実装した。新しいルール解釈は行わず、印刷カード原文の転載もしない。

- **実装**: `src/cards/per_card/d059.rs`。前提「かまどを返す」は D060 大製陶所の「製陶所を返す」と同じ形で `CardRequirement::HasImprovementAnyOf { improvements: [Fireplace2, Fireplace3] }` として所有を要求する（調理場は候補外。`PlayCostAtom` は資源・家畜・厩しか運べないため返却コストは `CardDefinition::cost` に表現できない）。いつでも変換は V10 `Anytime`（`OwnTurnBeforeWork` / `OwnTurnAfterWork`・`Unlimited`・`ReversibleUntilBarrier`）で、野菜1→食料3 は `AnytimeActionKind::Exchange`、羊1→食料2・猪1→食料3・牛1→食料3 は `AnytimeActionKind::ExchangeFarmAnimal`。印刷得点3は `CardDefinition::points` と `multi_type_hearth_ops::EARTH_OVEN_VP` で一致させた。猪は A060 と違い変換できるため、両カードで家畜リストを共有しない。
- **保留（`needs_resolution` 維持）**: (a) V08 `return_improvement` の実行そのもの（前提は所有だけを判定し、かまどを手元から供給ボードへ戻す経路は未実装。A060・D060 と同じ保留）、(b) `multi_type` の数え上げ（小進歩または大進歩アクションでのプレイ、場で1枚のみ数える）。レジストリは `MultiType` を配布プールから除外し、返却コストを支払えない配布を防いでいる、(c) 「パンを焼く」小麦1→食料2 の施設フック（V04）。`engine::baking::can_bake` / `bake_allocated` は供給ボードの10枚の `Improvement` だけを読み、`BeforeBakeBreadOptionalExchange` 等は1回のパン焼きにつき1単位しか解決しないため、単位数を黙って上限化する近似は行わない。返却が未実行である結果として、実装済みの対局経路では所有者がかまどを保持したままで同じ率（かまど＝小麦1→食料2）のパン焼きが可能だが、これは D059 の実装ではなく返却未実装の副作用である。
- **出典**: 台帳 `card_text`（正）と `data/bga-card-specs/D059.json`・`data/bga-card-tests/D059.json`、Lookout 公式 Farmers of the Moor RE ルール PDF（公式、`https://www.lookout-spiele.de/upload/en_agricolare_farmers_re.html_Rules_Agricola-RE-Farmers_EN.pdf`、2026-12-14 に台帳 source として確認済み）、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式）、BGA アグリコラカード情報 wiki `?p=2862`（非公式、`https://agricola.cloudfree.jp/?p=2862`）。追加確認（2026-12-25）: AgricolaDB `https://db.agricolajp.dev/AG2/card/D059/`（非公式、2024-08-05 更新）は前提「かまどを返す」・3点・同じ変換文を掲載。BGA アグリコラカード情報 wiki（ゲームウィキ.jp）`?p=2862`（非公式、2024-10-10 更新）は区分を「小進歩|大進歩」とする。BGA Bug `#115026`（非公式、2024-02-18 起票・2025-06-12 自動クローズ）は D059 のカード隅の調理/パン焼き記号が表示されない不具合報告で、D059 がパン焼き可能な施設として扱われる前提を示す。`titanxxh/open-agricola` Issue `#2291`（非公式、2026-12-16 起票）は D059 を「名前に Oven を含み烘焙アイコンを持つカード」とし、汎用オーブンとしての扱いを未裁定としている。
- **判定**: 変換率・前提（かまどのみ）・得点・複合分類はいずれも複数の非公式資料と台帳が一致し、公式 Farmers of the Moor RE ルール PDF の複合進歩・返却の一般規則に反しない。D059 を名指しした公式裁定は見つかっていないため、個別の裁定があるとは主張しない。汎用オーブン身份と返却の実行時タイミングは上記のとおり未解決のまま記録する。

## 2026-12-25 D060 大製陶所（Large Pottery）— main 実装の再照合とエンジン経由プレイの固定（Issue #3547）

2026-12-14 の Lane-C Batch C0 記録（本書）で意味論を確定した D060 は、その後 PR #3167（実装）・PR #3429（台帳照合テスト）で main に入った。本項は Issue #3547 での再照合の記録であり、新しいルール解釈は行わない。印刷カード原文の転載もしない。

- **再確認した実装**: `src/cards/per_card/d060.rs` の定義は台帳 `card_text`（正）と一致する。コストはレンガ1・石材1、印刷得点3、前提「製陶所を返す」は `HasImprovement(Pottery)` として所有を要求し、返却の実行はプレイディスパッチ（`src/card_events/dispatch/play.rs` の D060 分岐）が製陶所を供給ボードへ戻す。いつでも変換は V10 `Anytime`（自分の手番の作業前／作業後・無制限・レンガ1→食料2・一括数量可）。得点計算時のレンガ3/5/6/7支払い→1/2/3/4点は `d060::allocate` が通常製陶所とレンガを二重計上せずに配分する。
- **本 PR で追加した検証**: 従来のテストは `can_play` 前提と変換・採点を通していたが、実際のプレイ経路（配布プールから配られた手札に対する MeetingPlace の小進歩プレイ）でコスト支払い・製陶所返却・印刷3点が着地すること、および製陶所なしでは拒否され状態が変わらないことを固定した。また、返却後に製陶所を買い戻して両製陶所を所有する場合のレンガ分割採点（10レンガ→大製陶所4点＋通常製陶所1点、7レンガ→大製陶所4点）を `score` 経由で固定した。初回の CI で、このエンジン経由テストがディスパッチの製陶所返却を検証器が差し戻す実バグを露出した: 増分検証器（`src/validation.rs` の作業手番・フリーアクション両検証器）は市場に新たに戻ってよい進歩をかまどの交換返却のみに限定しており、製陶所の返却が `improvement appeared in market from nowhere` でプレイ全体をロールバックしていた。両検証器の許可集合に製陶所（D060 の返却）を加え、多重集合の不変条件は従来どおり維持したことで、ディスパッチ側の既存実装が実プレイで通るようになった（定義・効果ロジックの変更はなし）。
- **訂正**: 直上の D059 の項は「返却実行は未実装（A060・D060 と同じ保留）」とするが、これは D059（および A060）についての記録であり、D060 の返却は上記のとおりプレイディスパッチで実行される。D059 側の保留はそのままである。
- **保留（`needs_resolution` 維持）**: `multi_type` 基盤の残り。大進歩アクションからのプレイと、場で大進歩1枚として有利に数える汎用カウントは未実装であり、レジストリは D060 を小進歩裏面として小進歩チャネルで配布・プレイ可とする（`registry::deal_kind`）。D060 だけを小進歩として扱うことで印刷の数え方と食い違う局面があることは、仕様 `data/bga-card-specs/D060.json` の `review.unresolved_fields` に残した。台帳・仕様の `implementation_status` は据え置き（同期は台帳同期工程の保有。D059 / E030 の前例）。
- **出典**: 台帳 `card_text`（正）と `data/bga-card-specs/D060.json`・`data/bga-card-tests/D060.json`、Lookout 公式 Farmers of the Moor RE ルール PDF（公式、2026-12-14 に台帳 source として確認済み）、Agricola Revised Edition Unofficial Compendium v4.1（非公式）、BGA アグリコラカード情報 wiki `?p=2861`（非公式）、BGA Bug `#126647`（非公式。BGA 開発者回答 2024-06-07: 終了時に大製陶所へ支払ったレンガは他の得点に使えない）。追加確認（2026-12-25）: AgricolaDB `https://db.agricolajp.dev/AG2/card/D060/`（非公式、2024-08-05 更新）は前提「製陶所を返す」・レンガ1石材1・3点・同じ本文を掲載するが、区分を「小さい進歩」のみとしており、BGA wiki の「小進歩|大進歩」区分とは食い違う。区分については公式 Farmers of the Moor RE ルール PDF と Compendium の複合進歩の読みを優先し、AgricolaDB は数値・本文の傍証としてのみ使った。D060 を名指しした公式裁定は見つかっていないため、個別の裁定があるとは主張しない。

## 2026-12-25 C053 三つ足やかん（Gypsy's Crock）— エンジン配線による実装（Issue #3508、PR #3521 の置換修正）

2026-12-13 の Lane-C Batch C1-4 記録で主要意味論を確定し、`after_cooking_conversion` と同時複数品バッチ述語の未実装を理由に `needs_resolution` として残した C053 を、D056 屠畜場・B029 料理教室と同じ「定義は空効果、付与はエンジン側ヘルパー」という型で実装した。新しい `CardEffect` バリアントは追加していない。印刷カード原文の転載はしない。

- **確定済み意味論**: 台帳 `card_text` を正とする。コスト粘土 2、印刷得点 1、前提条件なし、プレイエリアに残る。調理アイコン（鍋マーク）を持つ進歩を使って品物 2 つを同時に食料へ変換するたび追加で食料 1 を得る。品物には家畜が含まれ、パン焼き（小麦の食料化）も変換として数える。後者の同時焼き＋調理の読みは Compendium v4.1 の記録（2026-12-13 記録）のとおり。
- **実装**: `src/cards/per_card/C053.rs` の定義は `effects: vec![]` とし、付与は `src/d_round_and_cooking_ops.rs` の `gypsy_crock_bonus_food` / `apply_gypsy_crock_bonus`（所有者のみ、1回の調理進歩の使用につき `floor(変換品数 / 2)` の食料）が担う。配線箇所は、いつでも調理（`FreeAction::CookAnimal`）と、いつでもかまど率の野菜変換（`FreeAction::ConvertCrop`、率 1 超のみ＝生変換は数えない）、市場獣の収容時調理（`place_animals` の `plan.cook`）、家畜プレイコストの調理（`pay_animal_play_cost`）、パン焼き（`bake_allocated`。かまど・調理場上の小麦のみ数え、窯（レンガ窯・石窯）は鍋アイコンを持たないため対象外）、収穫の給餌（`feed`。かまど率の野菜と屠殺家畜を1バッチとして合算し、ボーナスは D056 と同じく給餌の収量に加わり、残りの食事を賄える）。
- **保留（`needs_resolution` 維持）**: (a) 候補 B＝2つの調理進歩にまたがる変換、または同ターン内の別アクションに分かれた変換（かまどで小麦1を焼き、別途野菜1を調理する等）を1バッチとして合算するか。一次裁定は未確認のため、単一の調理進歩の使用単位（候補 A）にフェイルクローズした。(b) 4品以上のバッチでペアごと（`floor(n/2)`）に与える読み。印刷文言「2つを同時に…変えるたび」と非公式 Compendium はこの読みを支持するが、一次裁定は未確認。(c) 給餌フェイズ全体を1バッチとする解釈。いずれも `data/bga-card-specs/C053.json` の `unresolved_fields` に保持し、`implementation_status` は `in_progress` とした（台帳 `data/bga-card-base-ledger.csv` と同期）。
- **出典**: 台帳 `card_text`（正本。`eligibility_basis` は公式 Consul Dirigens ルール PDF）、`data/bga-card-specs/C053.json`・`data/bga-card-tests/C053.json`（2026-12-13 照合）、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式、spec に記録済み）、Unofficial Compendium v7.1（非公式、2026-12-25 確認、http://play-agricola.com/Agricola/HowTo/agricola-comp-v7.1.pdf。4品同時で2、6品同時で3、品物に家畜を含む、パン焼きも数える、2進歩の同時使用でも発動する旨の記載を傍証として確認）、BGA wiki `?p=3036`（非公式）、BGA Bug `#168989`（傍証、非公式）。候補 B・4品以上・給餌バッチを直接確認する公式裁定（Lookout または BGA 開発者）は見つからなかったため、非公式情報のみで断定せず上記のとおり保留した。

## 2026-12-28 C053 三つ足やかん（Gypsy's Crock）— 2026-12-27 バッチ裁定の仕様同期

2026-12-27 のユーザー承認（AGRI-28 の推奨どおりで進める）で確定した C053 のバッチ境界裁定を、仕様 JSON と契約へ同期した。印刷カード原文の転載はしない。

- **確定した解釈**: 調理改善による一括変換は「同一ターン」を1バッチ、「給餌フェイズ中」を1バッチと数える。4品以上のバッチはペアごと（`floor(n/2)`）に追加食料1を与える（4品→2、5品→2）。根拠は 2026-12-27 の承認テーブル、Unofficial Compendium v4.1 の同時使用記述、Unofficial Compendium v7.1 の4品・6品の記載。
- **仕様同期**: `data/bga-card-specs/C053.json` を `review.status=bga_checked`・`unresolved_fields=[]` に更新し、`implementation_status` は `in_progress` のまま維持した。`data/bga-card-tests/C053.json` の `C053-timing-pending` も契約上のレビュー状態を同期した。
- **実装ギャップ**: エンジンは現行の単一調理進歩使用単位（候補 A）で付与しており、2つの調理進歩や同ターン内の別アクションにまたがる変換の合算（候補 B）は未実装である。この差は `implementation_status=in_progress` と `src/cards/per_card/C053.rs` のコメント・テストで追跡する。給餌フェイズは既存実装が1バッチで合算している。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-25 E130 やり手（Overachiever）— 配置直後の任意「大小進歩」割引アクション（Issue #3593）

2026-12-14 に `data/bga-card-specs/E130.json` で意味論を確定し、複合割引アクションの語彙・エンジン不足を理由に `needs_resolution` として残していた E130 を実装した。新しいカード解釈は行わず、印刷本文の範囲だけを実装する。印刷カード原文の転載はしない（台帳 `data/bga-card-base-ledger.csv` の E130 行 `card_text` が正）。

- **確定済み意味論（台帳 `card_text` を正とする）**: コスト無し・前提無し・印刷点0・プレイエリアに残る職業カード。「子供がほしい」のアクションスペースを使うたびに、追加で進歩1つを建設するか出すことができ、その進歩のコストは選んだ資材において1つ少なくなる。任意（「〜できる」）で、使用のたびに発動する。
- **タイミング裁定**: 発動は人物を置いた直後で、そのスペース自身の家族増員より前、かつ「基本の子供がほしい」が持つ小進歩アクションよりも前。根拠は BGA Bug `#188362`（`https://br.boardgamearena.com/bug?id=188362`、開発者 alexwjb、2026-07-31 の裁定。BGA の開発者裁定であり、出版社の公式文書ではない）と Unofficial Compendium v4.1（非公式）。このため実装は配置前ディスパッチ（`card_events::dispatch_before_work_step`、C112 と同じ経路）で提示を作り、解決後にスペース本体の処理を続ける。決定論のため、ヘッドレス実行と Web の既定は「辞退」を選ぶ（B016/B028/E115 と同じ扱い。辞退も `pending_resolution` イベントとして記録し、再生ハッシュを保つ）。
- **スペース対応**: spec の `basic_wish_for_children` / `urgent_wish_for_children` を、エンジンの `Space::FamilyGrowthWithRoom` / `Space::FamilyGrowthNoRoom` に対応させた。2人用の追加スペース `Space::ModestFamilyGrowth`「ささやかな子供がほしい」は印刷スペースが別であり対象外とする（A026 寝床の隅が同じ2スペースだけを扱う記録と一致）。この読みは非公式資料（BGA wiki `?p=2623`、Compendium v4.1）と台帳の `card_text` に基づき、E130 を名指しした公式裁定は見つかっていない。
- **実装**: `src/cards/per_card/E130.rs` の定義は `CardEffect::Passive { rule: PassiveRule::ActionTiming(ActionTimingRule::e130_overachiever()) }`（`ActionTimingPhase::BeforeWorkerSpace`、`ActionSpaceCondition::SpaceIn([FamilyGrowthWithRoom, FamilyGrowthNoRoom])`、`ActionTimingEffect::GrantDiscountedImprovement { discount: 1 }`、`optional: true`）。提示は `PendingKind::DiscountedImprovementAction`（候補＝改善市場の大進歩＋所有者の手札の小進歩で、軽減後コストを今すぐ払えるもの。1候補＝1資材の組）。軽減算術は `src/improvement_discount_ops.rs` の純粋関数（コストに含まれる資材1つを1減らし、0未満にしない）。解決時は選ばれた候補を再検証し（提示コストが現行正規コストの1資材1減と一致しなければ拒否）、選ばれた資材を支払いの間だけ `Supply::set_uncounted` で戻してから通常の購入／プレイ経路で正規コストを支払う。差額が印刷の「選んだ資材において1つ少なく」になる。`set_uncounted` を使うのは A053 の作業フェイズ建築資材の数え上げを増やさないため。
- **軽減対象の確定（2026-12-27）**: 公式 Appendix §5 の resources は建築資材（木材・レンガ・葦・石材）と農作物（小麦・野菜）を指し、食料・家畜は含まない。`improvement_discount_ops::discounted_cost_options` はこの6種だけを軽減候補にし、対象資材が無い改善は割引なしの通常コストで提示する。`data/bga-card-specs/E130.json` は `review.status=bga_checked`、`unresolved_fields=[]`、`implementation_status=tested` に同期した。
- **既知の制約**: Web UI にはこの提示専用の画面が無く、Web／ヘッドレスはいずれも既定で辞退する（A095 の「大小進歩アクション」付与と C112 の before-work 提示も同じ状態で、人間の操作画面は未整備）。
- **検証**: `src/cards/per_card/E130.rs` の `#[cfg(test)]` が、定義・仕様・契約ケースIDの一致、重複定義の無さ、配布、共有タイミング適用器が本効果を解決しないこと、契約ケース `E130-normal` / `E130-timing-before-grow`（配置直後は家族がまだ増えておらず、2粘土の大進歩が1粘土で買え、その後に家族増員が走る）、`E130-urgent-wish`、辞退、候補ゼロ、カード無しの各ケースを固定する。
- **出典**: 台帳 `card_text`（正）、`data/bga-card-specs/E130.json`・`data/bga-card-tests/E130.json`（2026-12-14 作成、2026-12-25 更新）、Lookout 公式 Appendix PDF（公式、`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`、§5 resources・§6 Wish for Children。2026-12-14 に台帳 source として確認済み）、BGA アグリコラカード情報 wiki `?p=2623`（非公式）、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式）、BGA Bug `#188362`（非公式の開発者裁定、2026-07-31、2026-12-14 確認）。

## 2026-12-26 C051 漁網（Fishing Net）— 実装記録（Issue #3718）

- **実装方針**: `src/cards/per_card/c051.rs` に B138 と同じ形で、カード専用の live rule を置く（新しい `CardEffect` バリアントは追加しない）。課税は `player_targeting::SpaceUseTax`（`if_cannot_pay: Illegal`）を使う。
  1. 他プレイヤーは「漁」を使う前に所有者へ食料 1 を払う。払えない場合は「漁」を使用不可。所有者本人の使用は無課税。
  2. 課税が成立したラウンドは、ラウンド内台帳 `PublicState::card_uses` のキー `C051:fishing_toll_paid` を立てる（ラウンド開始で消える既存台帳。シリアライズ項目は追加しない）。
  3. 帰宅フェイズ（`run_returning_home_stages` の先頭）で、フラグがあれば一般サプライから食料 2 を「漁」へ置き、フラグを消費する（1 ラウンド 1 回、再入しても二重にならない）。
- **出典と裁定**:
  - 課税の順序（使用前に 1 食料、払えなければ使用不可）: 台帳 `card_text`（正）、Unofficial Compendium v4.1（非公式）、BGA wiki `https://agricola.cloudfree.jp/?p=3038`（非公式・第三者カードページ）。
  - 補充の供給元（一般サプライから）: BGA Bug `#55062` の開発者 Tisaac の回答（非公式フォーラム回答）`https://br.boardgamearena.com/bug?id=55062`（2026-12-26 確認）。
  - **未確定の解釈**: 同じラウンドで複数の他プレイヤーが課税を払った場合も補充は 1 回とした（「そうした場合」の単数表現と仕様の `once_per_round` に従う）。この場合の一次出典は確認できていないため、仕様JSONの解決待ち扱いのまま残す。
- **既知の未配線経路**: 他カード経由で「漁」を取得する経路（例: C042 の累積スペース選択、E166 の漁・小劇場の選択）は B138 と同様に課税を通していない。対象は本実装の範囲外。
- **仕様・台帳**: `data/bga-card-specs/C051.json`（`needs_resolution`）・台帳 CSV・仕様生成スクリプトは本 PR では変更しない（生成物の同期は台帳同期 PR が行う）。
- **検証**: `src/cards/per_card/c051.rs` の `#[cfg(test)]` が定義・仕様 JSON 照合、課税の対象（他者・所有者・他スペース・支払不能）、実際の `apply` での課税と記録、所有者の無課税・補充なし、支払不能の拒否、帰宅フェイズ補充の 1 回性を固定する。

## 2026-12-26 C028 教師机（Teacher's Desk）— 既存の after-worker 職業提示で実装（Issue #3715）

Lane-C のアクションスペース使用時トリガー束（Issue #580）で意味論だけ用意され、カード定義・配線が無かった C028 を、既存語彙だけで実装した。新しい効果バリアントは追加していない。印刷カード原文の転載はしない（台帳 `data/bga-card-base-ledger.csv` の C028 行 `card_text` が正）。

- **確定済み意味論（台帳 `card_text` を正とする）**: 小進歩・コスト木材1・前提「職業1」・印刷0点・プレイエリアに残る。所有者がアクションスペース「大きい進歩」または「家の建て直し」を使うたび、任意（「〜できる」）で食料1を支払って手札の職業1枚を出せる。発動スペースは2つだけで、「農場の再開発」（`Space::FarmRedevelopment`）は同じく改築を行う別スペースであり対象外（spec の `spaces` も `major_improvement` / `renovation` のみ）。共有ヘルパ `space_use_extra_action_ops::is_major_or_renovation_space` が `FarmRedevelopment` を含めていた既存の食い違いを本Issueで修正した。
- **実装**: `src/cards/per_card/c028.rs`（`CardEffect::Prerequisite { MinimumOccupations(1) }` ＋ `CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces: [MajorImprovement, HouseRedevelopment] }`）。提示と解決は B028 林学教育・D028 書き机・E131 市場長と同じ `PendingKind::AfterWorkerPlaceWoodPlayOccupation` を `source_card` で分岐する（`card_events/worker.rs` の `handle_c028_teachers_desk_after_worker`、`model/pending_resume.rs` の C028 アーム）。職業プレイは `play_occupation_with_fee(..., 食料1, ...)` で行い、入れ子の決定はスナップショット復元で拒否する（B028/D028/A131 と同型）。
- **食料1の性質（加算か置換か）**: 台帳の日本語は「食料1のコストで職業1を出すことができる」で、D028 の「職業コストとして食料2」とは語彙が異なる。英語印刷本文（BGG スレッドで引用された "play 1 occupation at an occupation cost of 1 Food"、非公式）は職業コストであることを明示する。エンジンは同一文言を持つ E131 市場長（食料1）と同じ**加算方式**（選択した職業の印刷/特殊コスト＋食料1）に揃えた。加算と置換（D028 方式）で結果が変わるのは食料以外の印刷コストを持つ職業だけで、その差を裁定する一次資料は見つかっていない。
- **タイミング**: 「使うたび」トリガーの一般規則は「人物を置いた直後・スペース本体の処理より前」とされる（Unofficial Compendium v4.1、E130 の BGA Bug `#188362` 開発者裁定）。本実装は既存の after-worker チャネル（B028/D028/E131 と同型）で解決するため、スペース本体の処理後に提示する**近似**である。職業プレイ提示を配置前に出す語彙は現行の before-work チャネルに無く、基盤追加は本Issueの範囲外として分離する。
- **出典**: 台帳 `card_text`（正）、`data/bga-card-specs/C028.json`・`data/bga-card-tests/C028.json`（2026-11-13 作成）、BGG スレッド "Knapper and Teacher's desk"（非公式、2023-07-17、https://boardgamegeek.com/thread/3119109/knapper-and-teachers-desk 、印刷英文と「Each time 窓はスペース本体より前」というコミュニティ見解）、BGA アグリコラ攻略wiki「仕様の解説・カード効果の処理順」（非公式、2023-05-23、https://bgagricola.gamewiki.jp/cardshori/ 、教師机→受注生産職人→大きい進歩の処理順例）、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式、`occupation cost` を食料と定義し「Each time you use」の一般規則を掲載）。公式 Lookout ルール・付録に C028 を名指しした裁定は見つからなかった。
- **判定**: スペース範囲・食料1・前提職業1・0点はいずれも併記した資料と台帳が一致する。タイミングの近似と加算/置換の非対称は確定済みと扱わず、上記のとおり記録する。

## 2026-12-26 E022 ゲストルーム（Guest Room）— 既存語彙＋V10 末尾バリアントでの実装（Issue #3603）

`needs_resolution` のまま残っていた E帯小進歩 E022 を、カード固有ファイルと V10 anytime の末尾バリアントだけで実装した。印刷カード原文の転載はせず、台帳 `data/bga-card-base-ledger.csv` の E022 行 `card_text` を正とする。

- **確定済み意味論（台帳 `card_text` が正）**: 小進歩・コスト木材4＋葦1・前提なし・印刷0点・プレイエリアに残る。(1) プレイ直後にストックの食料を好きな数だけ（0 を含む任意量）このカードの上に置く。(2) 各ラウンドに1度、このカード上の食料1を捨てることで、ストックの人物1人をそのラウンドに配置できる。プレイしたラウンドにも使える（BGAフォーラム `p=256451`、platform-official）。
- **実装（半ば1: プレイ時の食料置き場）**: カードは `CardEffect::Anytime`（`SpendCardCounterForTemporaryWorker`）を1つだけ持つ定義なので、プレイ時の任意量配置はカード定義の効果ではなく、`engine::card_hooks::apply_post_work_card_effects` の AfterCardPlay 走査が `card_id == "E022"` で `card_events::e022_food_on_card_decision` を呼んで `PendingKind::ChooseGain`（`0..=ストック食料` の各量）を提示する形にした。プレイ実行者は pause を作れない（Issue #268）ため、E138/E148 と同じく post-work 走査に載せる。回答は `model::pending_resume` の E022 アームが食料を**獲得せず** `PublicState::card_accumulations` へ移す（0 は何も書かない＝ゼロ台帳を作らない）。中断した決定の再提示は `model::pending_resume::post_work` の AfterCardPlay 走査が同じビルダから再導出する（`after` のチェーン位置で解決済みの再提示は抑止）。headless 一手適用の既定解は「0 個置く」（E115/B016 の「判断なしに消費しない」前例）。
- **実装（半ば2: 食料1→人物1）**: `src/cards/types.rs` の `AnytimeActionKind` 末尾に `SpendCardCounterForTemporaryWorker { good, cost }` を追加（`AnytimePayload::Simple`、`valid_exchange` は `cost > 0`）。`src/engine/anytime.rs` は提示側（カード上の食料が `cost` 以上・`family < 5`）と実行側（食料を台帳から減算し、`work_quota += 1` と `PublicState::temporary_workers` の `ReturnToSupply` 記録）を持ち、付与は E093/E125 の共通規則（`docs/rule-decisions.md` 2026-12-24/25）に従う。したがって `Player::family`・収穫の給餌・家族点は変わらず、ラウンド境界が `work_quota` を `family` から作り直して台帳を clear するため、人物はそのラウンド限りでストックに戻る。
- **タイミングの近似（残課題 V10）**: 印刷の「各ラウンドに1度」は窓を明示しない。エンジンは V10 anytime の `OwnTurnBeforeWork` / `OwnTurnAfterWork` で自分の手番中のみ提示する（他者手番・作業フェイズ終了後は不可）。プレイしたラウンドに使えることは満たすが、手番外使用の可否は一次出典が無く未確定のまま `review.unresolved_fields` に残す。
- **給餌の扱い（残課題 V05）**: ゲストは E093/E125 と同じ「そのラウンドだけの人物」で、収穫の給餌対象外・家族点なし。BGA 公式ヘルプは追加労働者の給餌について別の記述を持つため、この食い違いは裁定せず記録にとどめる。
- **出典**: 台帳 `card_text`（正）、`data/bga-card-specs/E022.json`・`data/bga-card-tests/E022.json`（`scripts/build_bga_card_specs.py` の E022 表から再生成、2026-12-26 更新）、BGA アグリコラカード情報 wiki `https://agricola.cloudfree.jp/?p=2731`（非公式・第三者カードページ、2024-10-10 更新、コスト・前提・点数・効果文と「プレイしたラウンドに使える」「ゲストは家族ではない」旨の寸評）、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式、同文の英訳）、BGA フォーラム `https://sl.boardgamearena.com/forum/viewtopic.php?p=256451`（platform-official、2026-06 時点のバンリスト議論で「プレイしたラウンドに使える」ことを確認）、BGA 公式ゲームヘルプ `https://en.boardgamearena.com/doc/Gamehelpagricola`（公式、E22 Guest Room は 1-2人戦・3-4人戦の両方でランキング戦バンリスト入り）。カードを名指しした Lookout 公式裁定は見つかっていない。
- **判定**: コスト・前提・点数・2つの効果の文面は台帳と併記資料が一致し、`implementation_status` は仕様JSON・台帳とも `tested` に揃えた。`review.status` は上記の V10/V05/V07 近似が残るため `needs_resolution` を維持する。BGA ランキング戦バン（`ban: strong`）は既存の `ban: strong` カードと同じくプール除外条件ではないため、E022 も通常どおり配布プールに入る（この扱いの是非はカード個別ではなく配布ポリシーの課題）。Web UI にはこの anytime アクション専用のボタンが無く（E134 の交換も同様）、既存の `free_action` 経路（`src/web.rs`）からのみ実行できる。
- **検証**: `src/cards/per_card/e022.rs` の `#[cfg(test)]` が (a) 定義・仕様JSON・テスト契約の一致、(b) ちょうど1回の登録と 2/3/4人プール収載、(c) プレイ時の任意量配置（4個／0個）、(d) 食料1→人物1（quota+1・台帳・家族不変・ラウンド1回）、(e) 食料なし／人物なしの拒否、(f) ラウンド境界での返却と1回制限のリセット、(g) 決定ビルダの選択肢と空ストックの扱いを固定する。Python 側は `scripts/validate_bga_card_specs.py`・`card_verification_blockers.py`・`validate_card_catalog.py`・`check_bga_card_status_consistency.py --self-test`・`audit_card_reachability.py --check`・`scripts/run_script_tests.py` が緑。Rust の検証は GitHub Actions の `CI required`（rustfmt/clippy/nextest）で行う。

## 2026-12-24 E163 女パトロン（Patroness）— 職業プレイ後の建築資材選択（Issue #3361）

- **印刷本文（台帳転記）**: 「このカードを出した後で職業を出すたびに、好きな建築資材1つを得る。」台帳 `card_text`、BGA カード情報 wiki `?p=2590`（2026-12-24 に一致を確認）、Agricola (Revised Edition) Unofficial Compendium v4.1 が同旨。建築資材が木・レンガ・葦・石の4種であることは Lookout 公式ルールブック p.2 の定義による。
- **決定**: 所有者本人が、E163 を出した**後**に職業を出すたび、木・レンガ・葦・石から1つを選んで1個得る。これは強制（`optional: false`）で、ゲーム中何度でも（`frequency: every_use` / `duration: permanent`）。E163 自身のプレイ、E163 より前に出した職業、他プレイヤーの職業では発動しない。発動時点の資材選択は所有者が行う（`decision_owner: owner`）。
- **実装**: 語彙 `CardEffect::AfterOccupationChooseGain { options }` を列挙の末尾に追加した（既存バリアントの serde 表現・`CardSet::content_hash` は不変）。発動は `dispatch_play` の職業プレイ後スキャン（C068 書棚・C116 調度品職人・B025 パン焼き棒と同じ箇所）で、新カードより前に出したカードのみを歩く。共有の強制 `PendingKind::ChooseGain` を開き、通常の保留解決経路が選んだ資源1個を付与する。1回限りのヘッドレス経路は E144 転売人と同じく先頭候補（木）を取る。
- **card-worker の語彙規則との関係**: `docs/agents/card-worker.md` は新規 `CardEffect` の追加を禁じているが、`AfterOccupationGain`（固定量）と `AfterImprovementChooseGain`（改善プレイ後）はどちらも「職業プレイ後の選択」を表せないため、この記録をもって例外とする。既存バリアントの意味は変更せず、追加と配線（`card_effect_meta` / `conditions` / `resolve` / `legacy` / `card_set` / `builder` / `policy::card_choice`）に限定した。
- **出典**: 台帳 `card_text`（正）、`data/bga-card-specs/E163.json`、`data/bga-card-tests/E163.json`、BGA wiki `?p=2590`、Unofficial Compendium v4.1、Lookout 公式ルールブック p.2、BGA バグ `#158035`（E097 併用時の2職業プレイに関する報告。開発者の返信は無く状況証拠のみ）。いずれも二次資料で、E163 を名指しした公式裁定は見つかっていない。
- **状態**: 仕様 `data/bga-card-specs/E163.json` は `bga_checked` / `tested`、台帳は `implementation_status=tested`。2/3/4人適格はどの出典にも記載が無いため spec の `bga.eligibility` は `unknown` のまま維持する。既定レジストリは人数非依存のカードを2〜4人適格として登録し、`CardPool::new` は `Rejected` 以外・配線済み・適格なカードを配るため、E163 は実験デッキ（`card_set_for_game(2..=4, true)`）に入る。`permits_use_at`（`Verified` かつ適格 Yes）は公式照合済みプール用の別ゲートで、E163 はそこには入らない。

## 2026-12-27 裁定待ち代表10枚のカード解釈（AGRI-28 推奨案をユーザー承認済み）

2026-12-27 のユーザー承認（AGRI-28 の推奨どおりで進める）を受け、裁定待ちの代表10枚について以下を確定として記録する。各カードの台帳 `card_text` は正本のまま変更せず、仕様 JSON の `review.unresolved_fields` 解消とエンジン・語彙の実装は別作業で行う。印刷カード原文の転載はしない。

| カードID | 確定した解釈 | 補足 |
|---|---|---|
| C003 | 効果の人物配置は任意 | 英語 Revised の "can" を採る（日本語 BGA の必須読みとは相違） |
| C053 | 調理改善による一括変換は「同一ターン・給餌中」をそれぞれ1バッチと数える | Compendium v4.1 の同時使用記述に整合。実装は現行の単一調理進歩単位のまま、4品以上のペア加算などは仕様側に残す |
| C094 | anytime の厩建設は任意タイミング（他プレイヤーの手番・収穫・保留決定中も可） | 印刷どおり anytime。anytime 窓基盤と整合 |
| C104 | カードスペースの5回目以降の使用は物乞い1枚のみ・品物0個で可（MQ-13 暫定） | 一次出典なし。現行暫定の維持を明示的に選択 |
| D093 | `return_placed_person_home` の対象は任意の配置済み人物1人。同一人物の再使用可。支払不能なら不発 | 最小の一般則でフェイルクローズ |
| D124 | カード上に置けるのは供給の品物のみ（石材は品物として可）。農場の家畜は置けない | 公式ルール優先（家畜は農場ボード） |
| D129 | 発火は `harvest_start`、木の部屋建設には木の家条件が必要 | Compendium の「収穫に入る時点」表現と通常の Wood Rooms 規則に整合 |
| D134 | そのラウンドに配置できる人物が残っていない場合も Fishing 使用のボーナス点を得る | 現行実装を維持。次配置スキップ債務は別途エンジン接続 |
| D150 | Family Growth がアクションスペース以外（カード効果等）で発生した場合も反応する | カード文の条件を優先し発生源不問 |
| E154 | 所有者自身の石の家への改築そのものでも食料2を得る（after_event） | 日本語 BGA の「あなたを含む」表現に整合 |

- **根拠**: 上表の各論点は `docs/rule-decisions.md` の既存記録および各 `data/bga-card-specs/{ID}.json` の `review`（`checked_by` / `checked_on` / `notes`）に併記した資料（台帳 `card_text` を正本、公式ルールブック・付録、Unofficial Compendium v4.1、BGA wiki・フォーラム、BGA 実行時挙動）を照合した AGRI-28 の整理に基づく。一次出典で断定できない論点を含むため、上表は推奨案の確定として記録する。
- **影響範囲**: 上記10枚の仕様 JSON の `unresolved_fields` は別 PR で解消し、C104（V02/V11/V13）・D129（V01/V05）・D134（DeferredSkip）などは実装側の基盤不足を加味して対応する。本節はルール解釈の記録であり、実装完了を意味しない。

## 2026-12-28 裁定待ち21枚のカード解釈と実装待ち Issue 紐付け

裁定待ち31枚のうち、2026-12-27 に代表10枚（C003, C053, C094, C104, D093, D124, D129, D134, D150, E154）を確定済みとして記録した残り21枚について、公式ルールブック・公式 Appendix、Agricola (Revised Edition) Unofficial Compendium v4.1（非公式）、BGA 開発者裁定・カード情報 wiki 等を照合し、確定した解釈を記録する。各カードの台帳 `card_text` は正本のまま変更しない。印刷カード原文の転載はしない。仕様 JSON の `unresolved_fields` 解消とエンジン・語彙の実装は別作業で行う。

| カードID | 確定した解釈 | 根拠・関連 Issue |
|---|---|---|
| A060 | 小進歩として配布し、小進歩または大進歩のどちらかでプレイ可。場では1つの条件判定につき有利な1役のみを数え、2役同時計上は不可。いつでも変換とパン焼き変換は印刷どおり | Farmers of the Moor RE 公式ルール / Compendium v4.1 / BGG #1993849。実装待ち（V04/V08/multi_type 基盤）。該当 open Issue なし（#3981〜#3984 に含まれず、未起票） |
| B042 | 全員が使用できるアクションスペース。非所有者は使用前に所有者へ食料1を支払う（払えない場合は使用不可）。木材5/7/9→木材8+食料2/4/7の3択はプレイヤー数に依存しない | Compendium v4.1。既存の3択解釈を維持。実装待ち（共有アクションスペース・利用前税の語彙）。該当 open Issue なし |
| B065 | 支払った資材が木材なら次の2ラウンド、レンガなら3ラウンド、石材なら4ラウンドのスペースに小麦1を置き、各ラウンド開始時に得る | Compendium v4.1。実装待ち（OR コストと支払素材依存効果の語彙）。該当 open Issue なし |
| B131 | 木材累積スペース使用直後の小進歩プレイは通常コスト・前提を払うが、「小進歩アクション」として扱わない（小進歩アクションを参照する効果は発動しない） | Compendium v4.1 / 公式 Appendix p.4 / BGA #73640。実装待ち（非アクションの play_minor 語彙）。該当 open Issue なし |
| B138 | 他プレイヤーが木材5以上を取る前に所有者へ食料1を支払う。払えない場合は木材累積スペースを使用不可。所有者自身は課税されない | Compendium v4.1。実装待ち（他者間の利用前税語彙）。該当 open Issue なし |
| B140 | 各労働フェイズ中に、15の農場スペースのいずれかへ新しい品物（自分のストックまたは農場外から取得したもの）を置いた場合、フェイズ終了時に食料2を得る。動物の移動、タイル・厩・柵の設置、カード上の置き場は対象外 | Compendium v4.1 / PlayAgricola id=8093 / BGA wiki ?p=3117。実装待ち（農場品配置トラッカー）。open #3713「B140「農場労働者」の実装（職業）」 |
| C046 | 各ラウンドに1度、いつでも野菜1を払ってボーナス1点を得られる。その場合、以降の2ラウンドのスペースに食料1を置き、各ラウンド開始時に得る。ラウンド開始時に限定しない | 台帳 `card_text` にフェイズ限定なし。印刷文の「各ラウンドに1度」を anytime の1回として解釈。実装待ち（anytime 自由アクション窓）。該当 open Issue なし |
| C060 | 「パンを焼く」アクションの直前に発動し、レンガ窯または石窯を通常コストで建設できる。建設した窯でそのままパン焼きできる。窯の即時パン焼きだけから C060 は再発動しない。窯や種まき能力がない状態でも Grain Utilization の選択と C060 の発動は合法 | Ponton（BGG #2431670・RulesPal）。カードはオーブンとして扱うがアップグレードではなく、パン焼き能力を持たない（Ponton / BGG #2332529）。実装待ち（V08 返却・before_bake_build・oven タグ）。該当 open Issue なし |
| C087 | プレイ時にカード上へ石の部屋1を置く。石の家で4部屋以上になった後、1ゲームに1回、任意タイミングでその部屋を隣接する空き農場スペースへ資材なしで配置できる | Compendium v4.1 / Lookout 公式ルール pp.7-8 / BGA wiki ?p=3002 / BGA #111642。実装待ち（V07 カード上ストック、V10 anytime 窓）。該当 open Issue なし |
| C134 | 得点計算時に、牛が1頭以上いる農場スペース1つにつきボーナス1点（部屋を含む15スペース。1スペースにつき最大1点） | Compendium v4.1。実装待ち（農場スペースの家畜カウント語彙）。該当 open Issue なし |
| D018 | 毎ラウンド1回、帰宅フェイズ直後に木材2と食料1を払い、人物を配置せずに農地アクションを使用できる | 既存 C4-2 裁定 / Compendium v4.1 pp.28-29 / BGA #198495。実装待ち（V01 after_returning_home、V05 without_person 付与）。open #685「Home-phase foundation」が関連 |
| D025 | 「小さい進歩」アクションでのみプレイ可。場では種をまける畑（畑タイルではない）・職業・効果を持たない大進歩「かまど」の3役だが、1つの条件判定では1役のみを数え、複数役の同時充足は不可。かまどの変換・パン焼き効果は持たない（公式エラッタ）が、調理場等への返却交換は可。小進歩1枚として配布し、印刷得点は0 | 公式エラッタ BGG #2592254 / BGG #2555413 / Compendium v4.1。文献上 base_2016=no。実装待ち（multi_type の条件別役選択・仮想畑・返却）。open #728 が関連 |
| D051 | アーチ道は全員が使えるアクションスペースで、使用時に食料1を得る。帰宅フェイズ直前に、このカード上の人物で未占有のアクションスペースを使用できる。アーチ道の移動先の実行は作業フェイズ終了後なので、移動先で D130 を出てもそのラウンドの D130 は発火しない | Compendium v4.1 / BGA #196177 開発者裁定。実装待ち（帰宅直前のアクション使用）。open #3911（Web 未配線: ReturningHomeOp::RelocateArchwayWorker）が関連 |
| D107 | 毎ラウンドの帰宅フェイズ時、レンガを1以上持っていれば、自分のレンガをすべて破棄して食料3またはボーナス1点を得る（任意）。「自分のレンガ」には自分のカード上に置かれているレンガも含む | 公式 Appendix の所持品原則（手元・自分のカード上を含む）。D107 を名指しした一次裁定なし。実装待ち（帰宅フェイズ選択）。open #685 が関連 |
| D130 | 集会所を使用しなかった労働フェイズの終了時に、任意で人物を配置せず通常コストの部屋建設アクションを行う。アーチ道経由で D130 をプレイした場合、そのラウンドは発火しない | 印刷文 / Compendium v4.1 / BGA #196177 開発者裁定。実装待ち（V02 ラウンド履歴否定述語、V05 作業フェイズ終了時付与）。該当 open Issue なし |
| D151 | 小劇場（Traveling Players）使用直後、未配置の人物1人を任意のアクションスペースへ配置して実行できる（占有済み可）。ただし占有済みの集会所は公式エラッタにより対象外。小劇場自身を対象にする再帰は明文裁定がなく、再帰防止のため対象外を維持する | Compendium v4.1 / 公式エラッタ（集会所の占有スペース使用禁止、RulesPal 経由 Ponton 裁定）。実装待ち（V05 割込み配置）。該当 open Issue なし |
| D159 | いつでも葦1を食料3に変換できる。他プレイヤーは所有者に食料2を支払うことでその葦を買い取り、変換を阻止できる。複数名が希望した場合は所有者が1人を選ぶ | Compendium v4.1 / BGA forum t=43330。実装待ち（V10 anytime、V12 割込み購入）。該当 open Issue なし |
| D160 | 他プレイヤーがそのラウンドの1人目の人物で「家族を増やす」アクション（カード付与による家族成長を含む）を行った場合、所有者は共通ストックから小麦1を強制獲得する。家族を増やさない場合は不発。所有者自身の家族成長や2人目以降の人物では不発 | 公式 Appendix §6 / Compendium v4.1 / BGA wiki ?p=2761。実装待ち（after_family_growth の他者・ordinal=1 述語）。該当 open Issue なし |
| E054 | E054 の後に小進歩または大進歩を出す／建てるたび、そのカードの印刷コストに含まれる建築資材1種類を1つ追加で支払うことで食料3を得られる。返却を利用して調理場を建てた場合も印刷コストにレンガが含まれるため対象（支払った代替資材ではなく印刷コストで判定） | 印刷文「新しく出したカードに記載されたコスト」/ BGA wiki ?p=2699 / Compendium v4.1。D080 の印刷コスト判定と整合。`AfterImprovementPayPrintedCostBuildingResourceForFood` で実装し、返却による調理場建設も `tests/card_scenarios/e054_contraband.rs` の回帰テストで固定。 |
| E097 | これが3枚目の職業であるとき、食料1を追加コストとして職業1枚を出すか、通常コストを払って小進歩1枚を出すか、その両方を行える。2つの半分は独立した任意効果 | 公式 Appendix「Playing an Occupation」/ 印刷文。人数制限表記がないため2〜4人で扱う。Web は `e097_beneficiary_play` の提示・回答経路が実装済み（`src/web.rs`、`web/index.html`、`src/web/tests.rs`）。実装済み。 |
| E106 | プレイ時、任意で建築資材を家族の人数まで（木・レンガ・葦・石の種類合計を上限として）食料に変換できる。木・レンガは1個につき食料2、葦・石は1個につき食料3 | 台帳 `card_text`（正）と BGA wiki。人数制限表記なしで2〜4人。実装待ち（共有キャップと選択プランのエンジン契約）。該当 open Issue なし |

### 残る不確実性と扱い

- D107 の「自分のレンガ」にカード上のレンガを含む点、D151 の小劇場自身への再帰を除外する点は、カードを名指しした一次裁定が見つかっていない。前者は公式 Appendix の所持品原則、後者は再帰防止の fail-closed として採用する。
- C046 の受付タイミングは印刷文にフェイズ限定がないことを根拠とする解釈であり、名指しの公式裁定は確認していない。
- 上記の各解釈はルール解釈の記録であり、カードの実装完了や仕様 JSON の `unresolved_fields` 解消を意味しない。実装待ちの紐付けは本節作成時点の open Issue を確認した結果であり、対応する Issue がないカードは未起票として残る。


## 2026-12-28 C094 anytime 割込み範囲の確認

2026-12-27 の C094 記録の「他プレイヤーの手番・収穫・保留決定中も可」を、anytime の範囲について確認した。

- 公式 Appendix: 人物を置かずに行う行動は「person's action」でも「turn」でもない。したがって anytime 効果は自分の手番に限定されない。
- RulesPal FAQ（二次資料、2026-11-03 更新）: at-any-time 効果は harvest 中を含む任意の時点で使えるが、解決中のアクション（resource grab 等）を中断することはできない。
- RulesPal による設計者裁定の要約 D9（2022-10-24、Ponton / Uwe）: ラウンド間にも anytime 効果を使える一時期間がある。
- 確定: anytime は自分の手番外（他プレイヤーの手番中）・収穫中・ラウンド間でも使える。ただし解決中のアクションや、そのための pending decision は中断できない。2026-12-27 の「保留決定中も可」は解決中でない保留に限る。
- エンジン現状: ActionWindow は C094 を所有者の OwnTurnBeforeWork / OwnTurnAfterWork でのみ提示し、他者手番・収穫・ラウンド間の窓は未配線。仕様の unresolved_fields に記録し、実装完了とはしない。

## 2026-12-28 C104 コレクター（Collector）— 5回目以降使用裁定の仕様同期

2026-12-27 のユーザー承認（AGRI-28 の推奨どおりで進める）で確定した C104 の5回目以降使用の暫定裁定を、仕様 JSON と契約へ同期した。印刷カード原文の転載はしない。

- **確定した解釈**: C104 の専用アクションスペースは5回目以降も使用でき、その場合は物乞い1枚のみを得て品物は0個とする（MQ-13 暫定）。一次出典はなく、現行暫定の維持を明示的に選択したもの。
- **仕様同期**: `data/bga-card-specs/C104.json` を `review.status=bga_checked`・`unresolved_fields=[]` に更新し、`implementation_status` は `in_progress` のまま維持した。契約の第5使用ケースを `C104-fifth-use-begging-only` に更新した。
- **実装ギャップ**: 現行エンジンはカード専用アクションスペース、物乞い付与、使用回数、10種品物からの別種選択を実装済みだが、5回目の使用を `UsesExhausted` で拒否する。5回目以降を物乞い1枚・品物0個で許可する変更は未実装であり、`implementation_status=in_progress` と `src/cards/per_card/c104.rs` のコメントで追跡する。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 D134 牡蠣食べ（Oyster Eater）— 人物残なし裁定の仕様同期と回帰テスト

2026-12-27 のユーザー承認（AGRI-28 の推奨どおりで進める）で確定した「そのラウンドに配置できる人物が残っていない場合も Fishing 使用のボーナス点を得る」裁定を、仕様 JSON・契約・回帰テストへ同期した。印刷カード原文の転載はしない。

- **確定した解釈**: 累積スペース「漁」が使用されるたび、所有者はボーナス1点を得る（他プレイヤーの使用を含む）。そのラウンドに所有者が配置できる人物を残していない場合も得点は支払われる。現行実装は Fishing 使用ごとに無条件で得点しており、この裁定と一致する。
- **仕様同期**: `data/bga-card-specs/D134.json` を `review.status=bga_checked`・`unresolved_fields=[]` に更新し、`implementation_status` は `in_progress` のまま維持した。契約に `D134-no-person-left-gain-point` を追加した。
- **実装ギャップ**: 印刷された「そのラウンドの次の人物配置をスキップする」義務は、現行 work phase が `DeferredSkip` を参照しないため未配線である（D053 と同じギャップ）。得点半分は実装済みのため、`implementation_status=in_progress` と `src/cards/per_card/d134.rs` のコメントで追跡する。
- **検証**: 追加した回帰テストが、所有者の配置枠を使い切った後に他プレイヤーが Fishing を使用しても所有者にボーナス1点が入ることを実エンジンで固定する。Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 C053 三つ足やかん（Gypsy's Crock）— 同一ターンの変換バッチ実装

2026-12-27 のユーザー承認済み裁定（同一ターンの調理変換を1バッチ、給餌フェイズを1バッチ、4品以上は `floor(n/2)`）に従い、残っていた同一ターンの実装ギャップを解消した。

- **実装**: `Player.special_ops.c053_cooking_goods_this_turn` に同一ターンの調理変換品数を累積し、`apply_gypsy_crock_bonus` は累積前後の `floor(total/2)` の差分だけを付与する。これにより、2つの調理進歩や別アクションに分かれた変換も同じターンなら1バッチとして合算される。
- **リセット**: ターン境界（`next_worker_or_round` の各分岐、`pending_resume/post_work` の継続ターン）とラウンド開始・収穫前（`prepare_pre_harvest`）で累積をclearする。給餌フェイズは従来どおり `gypsy_crock_feeding_bonus` が1バッチとして処理する。
- **テスト**: `tests/c053_gypsy_crock.rs` に、1品ずつ2回別アクションで調理した場合も同一ターンなら合計2品として1食料のボーナスが付くことを追加した。
- **同期**: 台帳と `data/bga-card-specs/C053.json` を `implementation_status=tested` にし、契約へ `C053-same-turn-batch` を追加した。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 C104 コレクター（Collector）— 5回目以降使用の実装

2026-12-27 のユーザー承認済み暫定裁定（5回目以降は物乞い1枚・品物0個で使用可）に従い、C104 の実装ギャップを解消した。

- **実装**: `c104::selection` は使用回数 4 以降で空マスク（品物0個）を返し、`CardActionSpaceRegistry::check_access` から `UsesExhausted` の拒否を削除した。`collect` は従来どおり物乞いを1枚加算するため、5回目以降も使用可能で品物は得ない。
- **テスト**: 第5・第6使用が成功し、品物が増えず、物乞いだけが増えることを `src/cards/per_card/c104.rs` の実エンジンテストで固定した。選択関数は使用回数 4 以上でインデックス 0 のみ有効とする。
- **同期**: `data/bga-card-specs/C104.json` は `review.status=bga_checked`・`unresolved_fields=[]`・`implementation_status=tested`、台帳 `data/bga-card-base-ledger.csv` の `implementation_status` も `tested` にし、契約の第5使用ケースを実装済みへ更新した。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 C042 激しい空腹（Ravenous Hunger）— 現行実装を受入同期

C042 の spec と現行実装を確認した。追加配置・累積品の取得・印刷の追加品物1（家畜市場では動物1）・Web の対象スペース選択（Issue #3984）が実装・テスト済みであり、裁定上の未解決はない。

- **受入**: `data/bga-card-specs/C042.json` を `review.status=bga_checked`・`unresolved_fields=[]`・`implementation_status=tested` に、台帳 `data/bga-card-base-ledger.csv` の `implementation_status` も `tested` に同期した。
- **既知の fidelity 境界**: 追加配置は pending resume 内で直接解決するため、他カードの after-worker トリガーは発火しない（C125 と同じ level-1 境界）。これは印刷テキストの曖昧さではなく既知の実装境界として spec notes に明記し、将来の共通パイプライン化の課題として残す。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 C094 厩掃除人（Stable Cleaner）— 他者手番の anytime 窓を実装

C094 の anytime 裁定のうち、他者手番での使用を実装した。収穫中・ラウンド間は pending decision 状態のため、共通の free-action 基盤を拡張するまで残す。

- **実装**: `AnytimeWindowKind::OtherPlayerTurn` と `ActionWindow::OtherPlayerTurn { player }` を追加し、C094 の `allowed_windows` に加えた。`Game::anytime_window_for` は非アクティブな所有者が pending なしで C094 を宣言する場合だけ他者手番窓を返す。`legal_anytime_actions` と `CardAnytime` 実行はこのヘルパを使う。
- **安全策**: `current_action_window` の既存の非アクティブ Closed 規則は変えず、特殊 anytime 宣言（D159 など）は他者手番で解放されない。同じカード定義では C094 のみが新窓を持つ。
- **テスト**: 非アクティブな所有者が他者手番に厩1を建設でき、アクティブプレイヤーは対象外であることを `band_c_tests` に追加した。
- **残課題**: 収穫中・ラウンド間の窓は pending decision 中に free action を拒否する現行 `apply_free` ガードのため未配線。`data/bga-card-specs/C094.json` の `unresolved_fields` に残す。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行う。ローカル Cargo は実行しない。

## 2026-12-28 カード受入の裁定：`implemented→tested` と Web 本人選択の正準経路

2026-12-28 の受入同期 PR（cueikusuta/agricola-re-ai#4164）で、`implemented` から `tested` へ status だけを上げる提案に対し、独立レビューが P1 を出し、所有者が PR を撤回した。専用テストの存在やテスト本数だけでは受入を保証できず、通常の Web 本人対局で本人の選択が提示・回答されない、preview と実決済が一致しない、自動効果が印刷条件より広い、といった差分が実際に確認されたため、判断を次のとおり一本化する。

- **裁定**: `tested` の受入条件に、Web 本人選択の正準経路の検証を含める。所有者の任意選択・配置などを伴う効果は、通常の Web 対局で `src/web.rs` のビューと `web/index.html` の描画・回答分岐を通じて本人が選択でき、正準のエンジン経路で決済されることを要する。回帰テストは、提示される view、本人の受諾と辞退、誤所有者の回答拒否、preview と実決済の一致、保存→再読込→再演の一致、headless／CPU の既定解決が本人の選択を代行しないことを固定する。
- **未配線の扱い**: Web 未配線のまま、または意図的に Web 対応を保留する場合は、`data/bga-card-specs/{ID}.json` の `review.unresolved_fields` に追跡先を記録し、`tested` にはせず `implemented` 以下に留める。テスト専用の直接呼び出しや専用フックだけで駆動する実装も `tested` にしない。
- **自動効果**: 本人選択を伴わない効果も、発動条件の成立・不成立の両方と、印刷条件を広げる近似がないことを、正準経路の実テストで確認する。
- **機械的整合との区別**: `scripts/check_bga_card_status_consistency.py` と `scripts/sync_card_ledger.py` の `tested` 判定は専用テストの存在だけを見る機械的整合であり、受入の証明ではない。自動同期は最大 `in_progress` までとする既存方針を維持する。
- **正本**: 条件と確認手順は [`docs/card-acceptance-policy.md`](card-acceptance-policy.md) に定める。既存の `tested` を一括で降格せず、カード実装再開後の新規昇格と受入同期 PR から適用する。
- **注記**: 本節はカードの挙動を受け入れるかどうかのプロジェクト決定であり、ゲームルール自体の解釈を変更するものではない。

## 2026-12-28 E088 柵作りの達人：印刷価格・所有者の配置選択・ラウンド開始レシート（Issue #3447）

- **一次出典**: `data/bga-card-base-ledger.csv` の E088 `card_text`（転記）。「石の家に住み次第、各ラウンドのはじめに木2か3を支払うことで、それぞれ柵を3本か4本建設することができる。」`data/bga-card-specs/E088.json` の段（木2→柵3 / 木3→柵4）と、契約 `data/bga-card-tests/E088.json` の `E088-normal` / `E088-not-stone-house` / `E088-both-options` も同じ段を指定する。
- **非公式ソース**: [BGA Wiki カードページ](https://agricola.cloudfree.jp/?p=2665)（第三者 Wiki、確認 2026-11-20、公式裁定ではない）。段・前提（石の家）・任意性は一次出典と一致する。
- **確定した解釈**:
  - 発動は各ラウンド開始時（ラウンド開始トリガー）。所有者が石の家に住んでいるときだけ提示し、任意（辞退可、1ラウンド1回）。樽・納屋などの他カードの開始時効果と同じ `After` 段で、ラウンド開始オファーの列に載せる。
  - 支払いは印刷された定額（木2または木3）。柵1本あたりの通常コスト計算、無料枠、代用材の置換は行わない（`build_pastures_at_printed_fence_price`）。柵の本数・15本上限・動物の保存則・家畜の移動配分は正規の柵設置と同じ検査を通す。
  - 建てる柵の位置は所有者が選ぶ。既存牧場の拡張（隣接1マス追加＝柵3本）、新規牧場、区画分割のいずれも通常の柵設置と同じ幾何で扱い、分割時は家畜の割り当てを明示させる。選んだ区画はラウンド開始計画レシート（`RoundStartPlanChoice::Select` の JSON）に保存し、保存・再読込・再演で同一の柵になる。旧形式の段だけのレシート（`"2:3"` / `"3:4"`）は決定順で先頭の合法配置に解決する。
- **未確認・残課題**: 他の柵コスト軽減カード（C088 柵の割引、B030 棒杭柵の外周2木代替、E016 茨の垣根の外周無料、C016 畑の柵の無料枠）と重ねられるかを明示する一次出典は見つかっていない。印刷文が価格全体を定めているため、実装は印刷価格を優先し、軽減・無料・代替・置換を適用しない（`src/round_boundary/fence_master.rs` の単体テストで固定）。公式裁定が見つかった場合は本節を更新する。
- **検証**: Rust の検証は GitHub Actions の `CI required` で行い、ローカル Cargo は実行しない。
