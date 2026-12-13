# ルール解釈記録

実装中に公式ルールと設計の不一致・曖昧さを発見したら、ここに典拠・候補・影響範囲・人間の決定を記録。

- 現状：基本ルールおよび主要カード解釈の未判断事項は 2026-12-06 節で出典照合済み。出典で確定できない2件（AI 計測ドラフト制限時間超過時の扱い、`B138` 他カード追加木材の合算可否）を未判断として残存管理。

## 2026-11-04 公式付録に基づく確認済み修正

- **畑の得点**：0〜1枚は-1点、2/3/4/5枚以上は1/2/3/4点（Appendix p.11、"Field Tiles"）。初期ドラフトの誤った計算を修正。
- **パン窯**：Clay Ovenは1回のパン焼きにつき穀物ちょうど1→食料5、Stone Ovenは最大2→各4（Appendix p.2、"Major Improvements"）。上限を修正。
- **調理による野菜の食料化**：暖炉は野菜1→食料2、調理場は野菜1→食料3（Appendix p.2）。フリー変換を更新。
- **追加タイル**：4択の1つを選ぶとラウンド中ほか3つも使用不可。林の木材は選ばれなくても保持（Appendix p.8）。

### 追加で公式照合が必要

- パン焼きに複数の改善を同時利用する場合の細部指定を、現在の`bake: u32`から改善ごとの割当へ拡張すること。
- 柵の内部仕切り・牧場の拡張と分割の一般形を実装すること。
- [確認済み] 動物・資源・作物の一般供給は、物理トークンが不足したら代用品を使える。ルール上の有限上限にはしない。

## 2026-11-04 M1追加検証：柵とパン焼き

- **牧場内の分割**：既存牧場を内部柵で分けることは認められる。2016年リバイズド版公式付録 p.7（Fencing）・ルールブック p.8（Animal Husbandry）。完成済みの外周柵を取り壊すことは認められない。`FenceDetailed` は分割後の牧場領域と家畜の配置を明示する。
- **パン焼き時の設備選択**：公式ルールブック p.10・付録 p.2。交換はいつでも自由な「パン焼き」アクションがある時だけ。各Clay Ovenは1粒を食料5、Stone Ovenは最大2粒を各食料4にする。複数設備の選択は新しい `BakeAllocation` で外部ポリシーから明示できるようにする。
- **追加したモデル**：`SowDetailed`・`BuyDetailed`。旧来の整数 `bake` はテスト互換のため残し、決定的な割当を実行する。
- **未解決**：入手した動物をどの牧場に割り当てるかと繁殖後の移動のルール細部（※2026-12-06 の出典照合で公式ルールを確定。末尾の「2026-12-06 未判断・未確定事項の出典照合による確定記録」参照）、カードフックと収穫ポリシーのログ完全再現性は引き続き受け入れ前の検証対象。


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

### 未判断（公式資料の確認待ち。推測で仕様を変更しない）

> **2026-12-06 追記**：以下の3件はいずれも Lookout 2016年改訂版公式ルールブック・公式付録および BGA 実機仕様との照合により確定済み。確定内容と出典 URL は末尾の「2026-12-06 未判断・未確定事項の出典照合による確定記録」節を参照。

1. **同一アクションでの非隣接な複数牧場**：現在 `build_pastures` は「新規牧場は既存牧場（または同じアクションの他の新規牧場）と辺で隣接すること」を要求する（`src/engine.rs` の "new pastures must be adjacent" / "new pasture is not adjacent to existing pasture"）。1アクションで離れた2つの牧場を作る操作は受理されない。`docs/design.md` の柵テスト項目に「隣接」とあるため、意図的な制約か実装上の都合かを公式ルール本文で確認する必要がある。影響：離れた牧場を作る人間操作がUIで拒否される。確認先：2016年改訂版ルールブック柵の項、付録 Fencing。
2. **部屋数の上限**：`build_room` と `Game::validate` は部屋数の上限を持たず、得点も部屋数に比例する。公式コンポーネントの部屋コマ数が上限なら不変条件の追加が必要。確認先：ルールブック柵・部屋の項、Number of Components。
3. **調理設備なしの野菜→食料**：`FreeAction::ConvertCrop` は調理設備がない場合も野菜1→食料1を許可する。暖炉・調理場の変換率（野菜1→2／3）は確認済みだが、設備なしの可否は未確認。確認先：付録 p.2。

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
- **現在の仕様JSON記録（`data/bga-card-specs/A152.json`）**：`trigger: "round_start"`、条件 `lessons_used_by_fewer_players(n: 1)`。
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

### A089 厩設計士（Stable Planner、職業）

- **確定した解釈**：現在ラウンドに +3/+6/+9 を足した値が 14 を超える場合、対応するラウンドスペースが存在しないためマーカーは置かない（14以下のみ配置する）。また、ラウンド開始時に建てる厩は自分の手番の行動ではないため、手番中の厩建設トリガー（A074 等）を発火しない。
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

### 解釈確定（語彙・基盤不足のため `needs_resolution` 維持、36枚）
- **E027 / E086 / E109 / E153 / E155 / E162 / E164 / E166 / E168**:
  - E027は労働フェイズ終了時に個人ストックからカード上へ食料を不可逆移動（6食料破棄で無料大進歩、傍証: https://en.boardgamearena.com/bug?id=150643 ）。
  - E086は木材を破棄せずカード上へ不可逆配置し、配置木材×2頭の任意種混在家畜を収容（傍証: https://en.boardgamearena.com/bug?id=102014 ）。
  - E109は各収穫1回限り1葦→2食料＋小進歩アクションで1葦1石のカゴ製作所。
  - E153は各収穫1回限りちょうど1石→1食料＋1点（傍証: https://br.boardgamearena.com/bug?id=101727 ）。
  - E155はラウンド11以降解禁（R10まで家族成長不可、他全員が成長済みなら解除、傍証: https://br.boardgamearena.com/bug?id=168788 ）。
  - E162は個人ストックからカード上へ食料移動。E164は耕作（plow）による畑獲得限定。E166は小劇場と漁（使用前に食料1以上必要）。E168は空き部屋の材質に応じて木=羊1／レンガ=猪1／石=牛1。
- **E123–E125 / E127–E136**: E123は下から石・レンガ・石・葦・木・レンガのスタック最上位使用。E124は木・石の任意破棄不可（支払いは可）、終了時個人ストックの木・石1個につき-1点。E125は全プレイヤーの配置終了後にストックから1人配置。E127は柵内厩を独立カテゴリ扱いとして最大4点カテゴリ3つ以上で無料部屋。E128は大進歩建設ごとに任意食料1→畑1耕作。E129は日雇い配置中にR1–9の既占有非累積スペース使用可。E130は家族を増やす使用時に任意資材1軽減で大小進歩。E131は自分の最後の人物で小劇場（3人戦推奨エラッタは資材市場）使用時に食料1で職業。E132は収穫時1小麦+1野菜→6食料＋終了時非累積1/2/3組→2/4/6点（傍証: https://en.boardgamearena.com/bug?id=98497 ）。E133は繁殖フェイズで農場に配置された新生家畜2頭→1点・3頭以上→2点（分数や種類数ではない）。E134は各収穫で作物または新生家畜1個を保管しゲーム中1回限り異種2/3/4/5種で3/5/7/9点。E135/E136は単一段階木材＋終了時最多タイ全員2点（Official Rules p.11）。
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

## 2026-12-06 未確定（`needs_resolution`）カードの効果解釈確定（`B131`・`D107`）と対象外棚卸し

`main`（`cb95acf` 時点）で台帳（`data/bga-card-base-ledger.csv`）が未着手（`not_started`）かつ仕様JSONが `review.status == "needs_resolution"` の母集団 **308枚**（全 `needs_resolution` 323枚から台帳 `implemented` の15枚を除いた母集団）を精査し、進行中PR（基盤PR `#660`/`#661`/`#662`/`#681`/`#682`/`#726`・Hermes束・台帳同期PR `#704` 等）との重複およびエンジン基盤・語彙不足（`V01`〜`V14`）を除いた結果、「効果の解釈が確定していない」ことのみで停止していた **2枚（`B131`・`D107`）** を一次出典とBGA実機挙動で確定し、仕様JSONを `bga_checked` へ更新した。

- エンジン基盤・語彙不足により対象外とした **306枚** の基盤種類別・理由つき一覧は [`docs/needs-resolution-exclusion-list-2026-12-06.md`](needs-resolution-exclusion-list-2026-12-06.md) に記録した。
- なお `B043`（料理店）・`B048`（森の石）は効果解釈自体は確定済みだが、OR プレイコストを含むため `docs/bga-card-effect-vocabulary.md` §V08-3（PR #723）の fail-closed 規定（Rust エンジン実装 PR #662 と回帰テストのマージまで `bga_checked` へ上げない）に従い `V08_PLAY_COST` 対象外として据え置いた。

### 確定したカード（2枚）

1. **B131 装備品揃え（Equipper）— 確定：「小さい進歩」アクションではなく手札からの小進歩プレイ（`counts_as_action: false`）**
   - **未確定だった論点**：Unofficial Compendium v4.1 に「この効果は『小さい進歩』アクションではない（This effect is not a 'Minor Improvement' action.）」との裁定がある一方、仕様JSONは `grant_action(minor_improvement)` としてモデル化されており、引用符付きの「小さい進歩」アクション扱いか・他カードと連鎖するかが未確定だった。
   - **確定内容**：木材の累積スペース（森林・雑木林・林）を使用するたびに、その直後に任意で手札から小進歩1枚を通常コストでプレイできる。ただしこれは引用符付きの「小さい進歩」アクションではない（`counts_as_action: false`）ため、「小さい進歩アクション」に連動・置換する他カード（例：`C027` 建築設計図による大進歩建設）は発火しない。
   - **根拠**：
     - BGA アグリコラカード情報 wiki（`B131`）：`https://agricola.cloudfree.jp/?p=3126`（「木材の累積スペースを使うたびに、その直後に小さい進歩を1枚出せる。」）
     - Agricola Revised Edition Unofficial Compendium v4.1（`B131`）：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`（`"Immediately after each time you use a wood accumulation space, you can play a minor improvement. ○ 《This effect is not a 'Minor Improvement' action.》"`）
     - BGA フォーラム実機挙動報告（`Equipper` + `Blueprint`）：`https://hu.boardgamearena.com/forum/viewtopic.php?t=30446`、`https://hu.boardgamearena.com/forum/viewtopic.php?t=26857`（BGA 実機上で「林」使用後に `C027` 建築設計図の大進歩は選べず手札の小進歩のみプレイ可能であることを確認）
   - **仕様JSON反映**：`data/bga-card-specs/B131.json` の `effects[0].steps[0].params` に `"counts_as_action": false` を追加し、`bga.references` に BGA フォーラムURLを追記、`review.status` を `bga_checked`、`review.unresolved_fields` を `[]` に更新。

2. **D107 釣鐘鋳造師（Bellfounder）— 確定：カード上保管（STACK）なし・個人ストックのレンガすべてを破棄**
   - **未確定だった論点**：仕様JSONに「破棄対象の『レンガすべて』にこのカード上のレンガ（STACK）が含まれるか未解決」との注記が残っていた。
   - **確定内容**：`D107` 自身はカード上にレンガを保管する効果を一切持たない。毎ラウンドの帰宅フェイズに、個人ストックにレンガ（`clay` / 仕様・テストJSON上のトークン `brick`）が1個以上ある場合、任意で個人ストックのレンガすべてを一般ストックへ破棄し、食料3またはボーナス1点のいずれかを得られる。他カード上に保管されているレンガは公式付録 p.3 の「Supply（個人ストック）」定義により個人ストック外であり破棄対象に含まれない。
   - **根拠**：
     - BGA アグリコラカード情報 wiki（`D107`）：`https://agricola.cloudfree.jp/?p=2814`（「毎ラウンドの帰宅フェイズで、レンガ1以上を持っているなら、レンガ全てを破棄して食料3かボーナス1点を得てもよい。」）
     - PlayAgricola カードデータベース（`id=6713`）：`http://play-agricola.com/Agricola/Cards/index.php?id=6713`（`"In the returning home phase of each round, if you have at least 1 clay, you can use this card to discard all of your clay and get your choice of 3 food or 1 bonus point."`）
     - Agricola Revised Edition Unofficial Compendium v4.1（`D107`）：`https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1`（同文面）
     - Lookout Games 公式付録（2016年改訂版・p.3「Supply」）：`https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`（カード上の品物は個人ストックに含まれない）
     - BGA フォーラム実機運用報告：`https://hu.boardgamearena.com/forum/viewtopic.php?p=123389`（毎ラウンド帰宅フェイズに個人ストックのレンガを破棄して食料3または1点を得る実機挙動）
   - **仕様JSON反映**：`data/bga-card-specs/D107.json` の `bga.references` に PlayAgricola DB・Compendium v4.1・公式付録・BGA フォーラムURLを追記、`review.status` を `bga_checked`、`review.unresolved_fields` を `[]` に更新。

## 2026-12-06 未判断・未確定事項の出典照合による確定記録

本ファイルおよび関連する判断記録（`docs/impl-source-check.md`、Issue #623 §C）に「未判断」「未確定」「未解決」として残っていた事項を、Lookout Games 2016年改訂版公式ルールブック・公式付録、Unofficial Compendium v4.1、PlayAgricola カードデータベース、BGA アグリコラカード情報 wiki、BGA フォーラム・バグ報告と1件ずつ照合した結果を記録する（出典間が食い違う場合は 2026-12-04 人間決定に従い BGA を優先）。`AGENTS.md` §6 に従い、カード原文や公式 PDF 本文の転記は行わず、確定内容と出典 URL のみを記す。

### 対象外とした項目（既確定・他担当進行中との重複回避）

- **既に確定済みの項目**：`A109` 小商人の発火条件、`A034` 剪定ばさみの「ストックの柵」、`A016` 踏み粘土の柵支払い、`A060` 東洋かまど・`D059` 掘り土窯の大進歩としての扱い、`A100` 後見人の「累積スペース」と1ラウンド1回、`B139` 森林科学者の数える範囲、`C155` 食料供給人の数え方、`D110` 釣り農家の閾値、`A131` 工芸指南の発動条件、BGA 優先で確定した5件（`A036`・`B005`・`B168`・`C083`・`D057`）。
- **仕様JSON `needs_resolution` 解消（別担当・PR #731）および進行中 PR との重複**：`B131`（PR #731 で確定済み）、`C025` / `C039` / `C046`（PR #731 除外一覧および PR #599 重複）、`B138` / `D159`（B6 基盤 PR #726 重複）、`D075` / `E080`（Hermes 進行中の特殊畑束 PR #683 / #729 重複）、`C116`（PR #613 重複・すでに `bga_checked`）、`E034`（PR #614 重複・すでに `bga_checked`、`docs/impl-source-check.md` は PR #560 重複）、台帳実装状況同期（PR #704）。このため本記録では仕様JSON（`data/bga-card-specs/`）および台帳 CSV は編集せず、解釈の確定内容と根拠 URL のみを記録する。

### 1. 出典照合により確定できた項目（7件）

1. **同一アクションでの非隣接な複数牧場（M8-2 未判断 #1）— 確定：不可（すべての牧場は辺で直交隣接が必須）**
   - **確定内容**：1回の「柵を建てる（Build Fences）」アクションで複数の牧場を作ることはできるが、最初の牧場以降に建てる牧場はすべて既存の牧場と**辺で直交隣接**していなければならない（農場内の全牧場が1つの連結成分を成す。部屋・畑・牧場はそれぞれ同種同士が隣接必須であり、厩のみ例外）。したがって、1アクションで離れた2つの牧場を同時に作る操作はルール上不可であり、現行 `build_pastures` の隣接制約は公式ルールおよび BGA の双方と一致する。
   - **出典**：
     - Lookout 公式ルールブック（2016年改訂版）p.4, p.8（Animal Breeding / Details on Fencing）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
     - Lookout 公式付録（2016年改訂版）p.5（Adjacent farmyard spaces）・p.7（Fencing）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
     - BGA フォーラム（牧場隣接ルールの確認）: https://forum.boardgamearena.com/viewtopic.php?p=253836

2. **部屋数の上限（M8-2 未判断 #2）— 確定：コンポーネント上限なし（農場ボードの15マスのみが物理上限）**
   - **確定内容**：公式ルールブック p.12「Number of Components」で意図的な個数上限と定められているのは各プレイヤーの**人5・厩4・柵15のみ**であり、それ以外の共有コンポーネント（部屋タイル含む）が不足した場合は代用品を用いてよい。部屋建設の上限は「農場ボード上に合法な空きマスがあること（最大15マス、既存部屋と隣接）」のみであり、BGA でも6部屋〜最大15部屋までの建設が認められている。現行 `build_room` / `Game::validate` に部屋タイル数上限を設けない仕様は公式ルール・BGA 双方と一致する。
   - **出典**：
     - Lookout 公式ルールブック（2016年改訂版）p.7（Details on Building a Room）・p.12（Number of Components）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
     - BGA バグ報告 `#104554`（6部屋・15部屋建設可能の回答）: https://br.boardgamearena.com/bug?id=104554

3. **調理設備なしの野菜→食料変換（M8-2 未判断 #3）— 確定：いつでも可能（野菜1→食料1）**
   - **確定内容**：暖炉・調理場などの調理設備（ボウルアイコン付き進歩）を持たない状態でも、個人ストックにある小麦および野菜は**いつでも1個＝食料1**として変換できる（調理設備は野菜の食料変換効率を2または3へ引き上げるための進歩であり、設備なしの生食1食料を禁止するものではない）。現行 `FreeAction::ConvertCrop` の仕様は公式ルールと一致する。
   - **出典**：
     - Lookout 公式ルールブック（2016年改訂版）p.9（Feeding Phase）・p.10（Major Improvements）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
     - Lookout 公式付録（2016年改訂版）p.2（Major Improvements）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

4. **入手した動物の牧場割当と繁殖時の配置・再配置ルール細部（M1 未解決のルール部分）— 確定**
   - **確定内容**：
     - **入手時（繁殖フェイズを除く）**：累積スペースやカード効果で得た動物は、牧場・厩・家（ペット1頭）・動物収容カードへ収容するか、ボウルアイコン付き調理設備があれば**農場へ収容せずに直接食料へ変換できる**（カードに明示の例外がある場合を除く）。収容も調理もできない動物は一般ストックへ返却（破棄）する。
     - **再配置（いつでもアクション）**：農場の動物は牧場・厩・家・収容カード間で**いつでも自由に再配置・破棄できる**（部屋・畑・柵・厩は移動不可）。新規入手や繁殖時の収容先を確保するために既存動物を動かすことも常に合法。
     - **繁殖フェイズ**：給餌フェイズ後に同種の動物を2頭以上所有していれば（親動物が同じ牧場にいる必要はない）、種別ごとに最大1頭の新生児を**収容できる場合のみ**一般ストックから得る。**繁殖フェイズ中は、親動物も新生児も食料へ変換することが明示的に禁止**されている。
     - （なお、M1 節に併記されていた「カードフックと収穫ポリシーのログ完全再現性」はルール解釈ではなく実装・受け入れ検証の対象として引き続き管理する。）
   - **出典**：
     - Lookout 公式ルールブック（2016年改訂版）p.8（Animal Breeding / Anytime actions）・p.9（Breeding Phase）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
     - Lookout 公式付録（2016年改訂版）p.4（Harvest）・p.7（Sheep Market）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf

5. **`C025` 蒸気機械（Steam Machine）の日英間の任意/強制表現揺れ — 確定：任意（`optional: true`）**
   - **確定内容**：英語原文（Compendium v4.1）は `"you can immediately afterward take a 'Bake Bread' action"` であり、労働フェイズで最後に使ったアクションスペースが累積スペースだった直後の「パンを焼く」アクションは**任意（`optional: true`, `decision_owner: "owner"`）**で確定。パン焼き設備や小麦を所持していなくても累積スペースを最後の行動として選ぶことができ、所持していてもパン焼きは強制されない。
   - **仕様JSONの扱い**：`data/bga-card-specs/C025.json` は「労働フェイズの最後に使ったアクションスペース」判定語彙の未整備により `needs_resolution` 維持対象（PR #731 の除外一覧および進行中 PR #599 とも重複）のため本 PR では編集しない。語彙整備・重複解消後に `optional: true`, `decision_owner: "owner"` を反映する。
   - **出典**：
     - Unofficial Compendium v4.1（C025 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA バグ報告 `#87102`（Steam Machine のパン焼きアクション挙動）: https://br.boardgamearena.com/bug?id=87102
     - BGA アグリコラカード情報 wiki（C025）: https://agricola.cloudfree.jp/?p=3064

6. **`C116` 調度品職人（Furniture Maker）の「職業コスト」の範囲（Issue #623 §C・PR #624・`docs/archive/PROGRESS.md` 関連）— 確定：職業コストのみ（印刷個別コストは除外）・自分自身は対象外・小進歩では不発**
   - **確定内容**：
     - **倍率に数える食料**：**「職業コスト（occupation cost）」として支払った食料のみ**。公式ルールブック p.11 および公式付録 p.2 により、職業プレイ時の支払いは「職業コスト（授業アクションスペースに記載の食料0/1/2、またはカード効果で授業スペースを使わずに職業を出す際にそのカード効果が指定する職業コスト食料）」と「職業カード自身に印刷された個別コスト（individual cost）」の2種に明確に区別されている。よって、職業カード自身の印刷個別コストとして支払う食料は倍率に含めない（現行 `main` の解釈が正）。
     - **自分自身とカード種別**：英語原文（`"Each time you play an occupation after this one"`）のとおり、自分自身のプレイは数えず、小進歩のプレイでも発火しない。
   - **仕様JSONの扱い**：`data/bga-card-specs/C116.json` はすでに `bga_checked`（かつ進行中 PR #613 と重複）のため本 PR では編集しない。
   - **出典**：
     - Lookout 公式ルールブック（2016年改訂版）p.11（Occupations）: https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
     - Lookout 公式付録（2016年改訂版）p.2（Occupation Cost）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
     - PlayAgricola カードDB（`id=7495`）: http://playagricola.com/Agricola/Cards/index.php?id=7495
     - Unofficial Compendium v4.1（C116 項）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA アグリコラカード情報 wiki（C116）: https://agricola.cloudfree.jp/?p=2973

7. **`E034` 登記簿（Land Register）の「使用済み」の定義（`docs/impl-source-check.md` で「文献で未確定」となっていた項目）— 確定：タイル・厩・柵囲いのいずれかがあるマス（部屋含む15マス全体が対象）**
   - **確定内容**：公式付録 p.5「Used and unused farmyard spaces」により、農場マスは**タイル（部屋タイル・畑タイル）または厩が置かれているか、柵で（直接または間接的に）囲われているとき「使用済み（used）」**と定義され、空きマスや品物だけが置かれたマスは「未使用（unused）」とされる（初期状態は木の部屋2マスが使用済み・残り13マスが未使用）。したがって `E034` の条件は「15マスすべてが使用済み（＝未使用農場スペースが0マス）」で確定。
   - **仕様JSON・他文書の扱い**：`data/bga-card-specs/E034.json` はすでに `bga_checked`（`farmyard_all_used`、PR #614 重複）、`docs/impl-source-check.md` は進行中 PR #560 と重複するため、本 PR では本ファイルへの記録のみを行う。
   - **出典**：
     - Lookout 公式付録（2016年改訂版）p.5（Used and unused farmyard spaces）・p.11（Unused farmyard spaces）: https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
     - Unofficial Compendium v4.1（用語集 Used farmyard spaces）: https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
     - BGA アグリコラカード情報 wiki（E034）: https://agricola.cloudfree.jp/?p=2719

### 2. 出典でも確定できず未判断のまま残す項目（2件）

1. **AI 計測でドラフトの制限時間を超えたときの扱い（Issue #155 §3・仮の扱い／未確定）**
   - **残っている論点**：①制限時間超過時に合法手フォールバックで続行するか／待機続行するか／失格・集計除外とするか、②フォールバック時の選定基準（既定ヒューリスティック・先頭合法手・ランダム等）、③タイムアウト発生対局の正式計測集計への算入可否。
   - **確定に必要な材料**：Lookout 公式ルール・BGA ルール文書には AI 計測向けのタイムアウト規定が存在しないため、AI 実装・評価ハーネス設計段階での人間決定が必要。

2. **`B138` 森の守護者（Forest Guardian）の「木材5以上」に他カード由来の追加木材を含めるか（B帯節の未確認注記）**
   - **残っている論点**：累積スペース自体に置かれていた木材が4以下でも、他カード効果で追加木材を得て合計5以上となる場合に食料1課税が発火するか（文理上は累積スペース上の木材5以上を指すが、他カード追加木材の合算可否について一次出典での明言が確認できない）。
   - **確定に必要な材料**：Lookout 公式 FAQ 回答、または BGA 実機テーブルで木材4の累積スペース＋追加木材カード併用時の発火有無を確認した再現ログ（`data/bga-card-specs/B138.json` は B6 基盤 PR #726 と重複するため本 PR では未変更）。
## 2026-12-06 10-7 ドラフト実装（main・PR #678）の出典照合・差分分類記録

現行 `main` の 10-7 ドラフト実装（`src/draft.rs`・`src/draft_game.rs`・`src/eval_harness.rs`・`src/web.rs`・`docs/draft-protocol-m11.md`）および進行中 PR #678（期限強制の仮置き）を対象に、進行・除外の扱い・制限時間超過時の扱い・記録の残し方、ならびに Issue #155 の仮置き3点（①職業と小進歩は同時進行で7巡、②除外する残りは非公開、③制限時間を超えた場合は合法手で続行して記録）を、2016年改訂版 Lookout 公式ルールブック・公式付録・BGA 実機仕様／フォーラム／バグ報告と突き合わせて検証した。

### 1. 出典で確定できる差分

1. **`main` 完了時不変条件における未除外パケットの検証漏れ（本PRで修正・テスト追加済み）**
   - **現状**：`src/draft.rs::DraftState::validate_invariants()` は `DraftPhase::Complete` 時に各席の `7 + 7` 手札枚数と総数保存則を検査していたが、`packets` がすべて空になり余剰カード（4人10-7なら各束3枚×2種×4席＝24枚）がすべて `discarded` へ移されていることを直接検証していなかった。
   - **出典根拠**：2016 Lookout 公式付録 p.8（8-7 ドラフトの余剰カード除外原則："The last remaining card of each type is removed from play, so that each player ends up with a hand of 7+7 cards as required."）および BGA `Draft 7 out of 10 cards`（7巡目終了後に残り3枚ずつをゲームから除外）。
   - **対応**：`validate_invariants()` の `DraftPhase::Complete` 分岐に `packets` 全空チェックと `discarded.len() == (dealt - 7) * 2 * player_count` チェックを追加し、`tests/m11_draft_observation.rs` に 4人 10-7 進行・周回・非公開除外・破損復元拒否テストを追加した。

2. **公式付録 p.8「左隣渡し（pass to the left）」と本プロジェクト「時計回り（`1P→2P→3P→4P→1P`）」の対比誤記（本PRで文書修正済み）**
   - **現状**：`docs/draft-protocol-m11.md`（冒頭・§3）で、公式付録 p.8 の「左パス」が本プロジェクトの時計回り（`Direction::Right` = `(seat + 1) % players`）と逆方向であるかのように記述していた。また `src/draft.rs` 冒頭コメントも公式付録 §7 Variants の記述を反映していなかった。
   - **出典根拠**：2016 Lookout 公式ルールブック（手番順は時計回り＝左隣へ進行）、公式付録 p.8（"passes the remaining 6 to the left"＝物理卓上では左隣＝時計回り＝次の手番のプレイヤー）、BGA フォーラム `t=46623`（"They are passed to the player going after you."）。`src/draft.rs` の実装挙動（`(seat + 1) % players`）自体は出典と整合しているため、文書・コメントの対比誤記のみを修正した。

3. **【進行中 PR #678 への検証指摘・本PRでは範囲重複回避のため未修正】タイムアウト代理選択カード ID の他席公開（非公開手札の漏洩）**
   - **現状（PR #678 `feat/freebuff-draft-harness`）**：`DraftTimeout { seat, round, occupation, minor }` を `DraftObservation.timeouts` として全席へ公開しており（コメントに `the fallback card is public`）、タイムアウト時に代理選択されたカード ID が他プレイヤーの観測へ露出する。
   - **出典根拠**：2016 Lookout 公式ルールブック p.3（手札の職業・小進歩はプレイされるまで非公開）、BGA ドラフト仕様（ピックしたカードは手札に入り他席非公開）、および `AGENTS.md` #7（AI観測から未公開カードと内部シードを排除する）。
   - **必要な対応（PR #678 マージ前または後続PRで実施）**：公開観測（`DraftObservation.timeouts`）にはタイムアウト発生事実（`seat`・`round` 等）のみを残し、代理選択されたカード ID（`occupation`・`minor`）は他席へ公開せず、当該席の `own_picked` / `own_observation_history` とサーバ権威ログ（`DraftAction::TimeoutPick`）のみに留める。

4. **仮置き③「超過時は合法手で続行して記録」と BGA 実機タイムアウト挙動の相違（出典上の位置づけの明確化）**
   - **出典根拠**：2016 Lookout 公式ルールブック・付録にはドラフト制限時間規定がない。一方、BGA の対人戦仕様では時間切れプレイヤーに自動で合法手を1巡だけ代理選択して続行するのではなく、他プレイヤーが "Skip turn of players out of time" を行使すると**時間切れプレイヤーはゲームから追放（棄権・最下位扱い、他席は共同1位／試合無効化）**となる（BGA フォーラム `t=36863`・`p=248005`、バグ報告 `#107779`）。
   - **整理**：仮置き③を「BGA 仕様の再現」とみなすのは出典上誤りであり、あくまで AI 評価ハーネス向けのプロジェクト独自仮置きとして扱う必要がある（正式規定の採否は下記「出典では確定できない差分」を参照）。

### 2. 出典では確定できない差分（無理に決めず、論点と必要な材料を明記）

1. **仮置き①「職業と小進歩は同時進行で7巡」の唯一性（同時進行7巡 vs 職業先行14巡）**
   - **照合結果**：仮置き①自体は BGA アリーナ（Season 16〜）公式標準の `Draft 7 out of 10 cards, Occupations with Minors` と一致しており出典上の誤りはない。ただし BGA には `Occupations then Minors`（職業先行14巡、`OPTION_DRAFT_10_OCCUPATIONS`）も並存しており、公式ルールブック・付録には 10-7 パス式ドラフト自体の記載がないため、出典のみから唯一の方式としては確定できない（計測条件としては 2026-12-04 人間決定で同時進行7巡を採用済み）。
   - **必要な材料**：`Occupations then Minors`（14巡）も別モード／別 `ruleset_id` として実装対象に含めるかの人間判断。

2. **BGA 同時進行（`Occupations with Minors`）で職業と小進歩のパス方向が同方向か逆方向か**
   - **論点**：BGA フォーラム `t=46623`（次手番へ渡す）および公式付録 p.8 の app 同時ピック例（両種とも左隣渡し）は同方向を示唆するが、BGA の `Occupations with Minors` 実装コード・公式ヘルプで「職業と小進歩が同方向か逆方向か」を明言した一次記述が未取得（プロジェクト方針としては 2026-11-09 人間決定で同方向時計回りに確定済み）。
   - **必要な材料**：BGA 実機（4人戦 `Draft 7 out of 10 cards, Occupations with Minors`）における1〜2巡目の束移動ログ／画面確認、または BGA 開発者による明言。

3. **仮置き②「除外する残り（各束3枚×2種×人数＝4人戦24枚）は非公開」の BGA 実機挙動**
   - **論点**：公式付録 p.8 は余剰カードをゲームから除外すること（removed from play）を明記するが、公開か非公開かは明記していない。BGA 公式ヘルプ・フォーラム・バグ報告でも、7巡目終了後に除外される残り3枚ずつが裏向き非公開か、ログ／画面で公開されるかの一次記述が未取得（仮置き②に出典上の誤りは確認されていない。2026-12-04 人間決定で非公開 `discarded_private` を採用済み）。
   - **必要な材料**：BGA 実機（`Draft 7 out of 10 cards`）の7巡目終了直後の画面およびゲームログの直接確認。

4. **仮置き③「制限時間超過時の扱い」の正式規定（合法手続行＋記録 vs 失格／棄権 vs 集計除外）**
   - **論点**：公式ルール・付録に制限時間規定はなく、BGA 実機の時間切れ挙動は「スキップによる追放・棄権（試合無効化）」である。AI ベンチマーク評価の1ピック制限時間（10秒）超過時に、①合法手フォールバックで続行して記録（PR #678 の仮置き）、②フォールバック時の選定基準（先頭固定／乱数／最下位評価等）、③当該試合の失格・敗北・集計除外、④`choose_10_7` 非ドラフト選択への適用有無、のいずれを正式規定とするかは出典から確定できない。
   - **必要な材料**：AI 評価規約としての人間判断（PR #678 の仮置き方式を正式採用するか、失格・集計除外とするか）。なお合法手続行を採る場合でも、上記のとおり代理選択カード ID は他席へ公開しないことが前提となる。

5. **2人戦・3人戦での 10-7 ドラフト適用範囲と BGA 競技バンリスト（強カード／弱カード除外）の採否**
   - **論点**：現行 `src/draft.rs` は 2〜4人戦で一律に `Draft10_7Simultaneous` を許可している。BGA トーナメントでは 2人戦でも `Draft 7 out of 10 cards` が使われる一方、`Competitive (strong cards banned)` や `Ban weak cards`（`Gamehelpagricola#Banlist`）等のカードプール除外オプションがある。2〜3人戦での採用方針およびバンリスト適用の有無は出典から一意には定まらない。
   - **必要な材料**：Issue #155 残件としての 2〜3人戦採用範囲・バンリスト採否の人間判断。

### 3. 追加参照出典（2026-12-06 確認）

- **BGA フォーラム（時間切れスキップ・棄権時の試合処理）**：`https://hu.boardgamearena.com/forum/viewtopic.php?t=36863` / `https://es.boardgamearena.com/forum/viewtopic.php?p=248005`
- **BGA バグ報告（ドラフト中の時間切れスキップ挙動）**：`https://br.boardgamearena.com/bug?id=107779`
- **BGA ヘルプ（Agricola バンリスト・人数適格）**：`https://en.doc.boardgamearena.com/Gamehelpagricola`
- **BGA フォーラム（ドラフトのパス方向：`They are passed to the player going after you.`）**：`https://forum.boardgamearena.com/viewtopic.php?t=46623`
- **Lookout Games 公式ルールブック / 付録（2016年改訂版・英語）**：`https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf` / `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`

### 台帳との突合（2026-12-12 追記）

`main` の #1122 で `scripts/check_bga_card_status_consistency.py` が入り、`data/bga-card-base-ledger.csv` の `implementation_status` と仕様JSONの `review.implementation_status` の一致が `validate_bga_card_specs.py` のゲートになった。A109 は台帳が `not_started` のままだったため、本 PR で台帳側も `implemented` に揃えた（台帳の変更は A109 の当該セル1つだけ）。ゲートの `target` 判定も `implemented`（Rust 定義あり・所有テスト10件ありだが、`implemented` を保持する扱い）。

以後 A109 の `implementation_status` を変えるときは、仕様JSONと台帳の両方を同時に更新すること。
