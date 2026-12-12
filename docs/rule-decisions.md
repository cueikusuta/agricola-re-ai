# ルール解釈記録

実装中に公式ルールと設計の不一致・曖昧さを発見したら、ここに典拠・候補・影響範囲・人間の決定を記録。

- 現状：未判断事項なし（公式ルールの照合は未完了）。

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

### 未判断（公式資料の確認待ち。推測で仕様を変更しない）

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

基準コミット `dfa59e7`（2026-12-12）。A109 の判定は `dispatch_play` の `is_improvement_action`（`src/card_events/dispatch.rs:275`、Phase 4b は同 460 行）で行う。

| 呼び出し箇所 | 現在のフラグ | 決定との差 |
|---|---|---|
| `Space::MajorImprovement` + `PlayMinor`（`src/engine.rs:2821-2837`） | true | 一致 |
| `Space::MajorImprovement` + `PlayMinorChoice`（`src/engine.rs:2898-2914`） | false | **不一致**（発火すべき） |
| `Space::MeetingPlace` + `PlayMinor`（`src/engine.rs:2375-2391`） | true | **不一致**（不発とすべき） |
| `Space::MeetingPlace` + `PlayMinorChoice`（`src/engine.rs:2448-2464`） | false | 一致 |
| `GrowWithMinor`（`src/engine.rs:2679-2695`） | false | 一致 |
| `Lessons` / `ExtraLessons` の `PlayOccupation`（`src/engine.rs:2570-2586`） | false | 一致 |
| カード付与の **Minor のみ**のアクション（`RoundSpaceAction::ChooseAction` → `Space::MajorImprovement` 経由、`src/engine.rs:2063-2088` と 2775 以降） | true | **不一致**（不発とすべき）。ただし現時点でこの形を出す実装済みカードは無い（`RoundSpaceGrantedAction::MinorImprovement` を本番コードで使うカードが 0 件、B093/B096 は仕様のみ） |
| 改築併用（`Space::HouseRedevelopment` の `bonus_improvement`、`src/engine.rs:2999-3059`） | 経路なし | **未実装**。`bonus_improvement` は `Option<Improvement>`（市場の大進歩10種）で、手札の小進歩を出す道が無い。決定どおり発火させるには詳細形の拡張が必要 |
| 大進歩購入（`Detail::Buy` 系、`src/engine.rs:3452` の `buy_improvement`） | `dispatch_play` を通らない | 一致（不発） |
| 農場再開発（`src/engine.rs:3060-3092`） | 進歩アクションなし | 一致（不発） |

**B049 天秤との結合（重要）**: B049 の `AfterPlacementGainIfImprovementsEqualOccupations` は A109 と同じ Phase 4b スキャン内（`src/card_events/dispatch.rs:487-505`）で同じ `is_improvement_action` に従う。B049 の文面は「進歩か職業をあなたの前に置くたびに」であり、**アクション種別に依存しない**。したがって集会所のフラグを false にすると B049 が集会所経路で発火しなくなる（退行）。実装時は A109 用の「アクション種別」ゲートと B049 用の「配置された」ゲートを分離する必要がある。

### 後続の作業（本 PR の範囲外）

1. `src/engine.rs` の 2 箇所（`MajorImprovement` + `PlayMinorChoice` を true、`MeetingPlace` + `PlayMinor` を false）を直し、B049 のゲートを分離する。
2. カード付与の Minor Improvement アクションが A109 を発火しないよう、付与経路のフラグを false にする（B049 は別ゲートで維持）。
3. 改築併用で手札の小進歩を出せる詳細形を追加し、その経路だけ true にする（`docs/vocab-design/improvement-action-remapping.md` の設計と接続）。
4. `tests/ch04_after_improvement_played.rs` に、集会所・付与アクションの不発、`PlayMinorChoice` の発火、改築併用の発火を追加する。
