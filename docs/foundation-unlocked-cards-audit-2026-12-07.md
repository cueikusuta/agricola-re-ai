# 畑獲得・種まき・職業コスト代用基盤の `main` 着地検証および残存カード照合監査

- 起点: `main` @ `1f9f5514c61b02e685b372d64d93fd354a0a181e`（ブランチ `arena/7de00dda-agricola-re-ai`）
- 関連基盤PR / Issue: PR #745（畑獲得イベント基盤・マージ済み）、Issue #757（種まき発火点）、Issue #758（代替アクション・大進歩アクセス・職業コスト代用）、Issue #772、Issue #787（本監査で新規登録した未配線箇所一覧）

---

## 1. 前提の検証結果（`main` コードベース実測）

依頼文の前提を正として扱わず、`src/engine.rs`・`src/cards/mod.rs`・`src/card_events.rs`・`src/registry.rs` を実測照合した結果は以下の通り。

1. **畑獲得イベント基盤（PR #745）**: **`main` 着地済み**
   - `EventKind::FieldGained` / `EventKind::FieldPlowed`（`src/registry.rs:217-225`）、`dispatch_field_gained` および `DispatchContext::fields_gained_this_event`（`src/card_events.rs:318, 7549`）、`field_placement_cost` フック（`src/engine.rs:3979`）が `main` に存在する。
   - ただし実際に `after_field_gained` / `field_placed` を使う未着手カード5枚（`A105`, `C037`, `C080`, `D104`, `E164`）はすべて Hermes 担当スコープであり、それ以外の未着手カードには `FieldGained` 単体で完結するカードが存在しない（類縁の `B159` は他プレイヤーの既存畑隣接配置判定が未配線）。
2. **種まき発火点（`before_sow` / `after_sow`）**: **語彙正本のみ定義、`main` エンジン未配線**
   - `src/engine.rs:3440-3491`（`GrainUtilization` / `Cultivation`）・`src/engine.rs:3885-3897`（`FreeAction::Sow`）・`src/engine.rs:4117-4148`（`sow()`）に `before_sow` ディスパッチは存在しない。
   - `dispatch_after_sow`（`src/engine.rs:1456`）は `B054`（`AfterSowGainPerStable`）専用であり、種まき個数の増減フック（`E017` の `-1` 等）も `sow()` に存在しない（Issue #757）。
3. **職業コスト代用・支払い直前フック（`occupation_cost` / `before_pay_occupation_cost` / `substitute_cost`）**: **語彙正本のみ定義、`main` エンジン未配線**
   - `src/engine.rs:1197-1220`（`Lessons` / `ExtraLessons` 合法判定）および `src/engine.rs:3240-3294`（実行経路）は職業コストを `u32` の食料数として `crate::cards::play_validate_pay`（`src/cards/mod.rs:2993-3012`）へ渡し、`player.supply.pay(Good::Food, extra_food)` を直接実行する。
   - 支払い直前トリガー（`D049`, `D152`）、代替資源支払い（`A028`, `E060`）、盤面累積スペース食料からの支払い（`B155`）、建設・進歩コスト代用（`B145`, `D088`, `D095`, `D117`）、非資源プレイコスト `return_or_cook_animal`＋スペース限定軽減（`D082`）はいずれも `main` に未配線（Issue #758 / #787）。

---

## 2. 全カード抽出・フィルタ・除外・判定一覧

### Step 1〜2: 対象語彙を含む `data/bga-card-specs/*.json` 抽出（全30枚：厳密一致27枚＋類縁表記3枚）

- **既に `implemented` / `tested` のため Step 2 で除外（4枚）**:
  - `A016`（踏み粘土: `implemented`）、`A065`（ペレット種子: `implemented`）、`B054`（肥料運搬車: `tested`）、`C116`（調度品職人: `implemented`）、`E050`（野草: `implemented`）※計5枚（厳密一致27枚中5枚が実装済み、`not_started` は22枚＋類縁3枚＝25枚）。

### Step 3: Hermes 担当スコープとして除外（10枚）

| カードID | カード名 | 該当語彙 | 除外理由（Hermes 担当分） |
|---|---|---|---|
| `A105` | 猫車押し | `after_field_gained` | 畑タイル章（3枚） |
| `C037` | 人工丘の集落 | `field_placed`（類縁） | 畑タイル章（3枚） |
| `C080` | 岩石地帯 | `after_field_gained` | 畑タイル章（3枚） |
| `D104` | 耕作者 | `after_field_gained` | 仕様確認後即着手章（3枚） |
| `E164` | 山の耕作者 | `after_field_gained` | 仕様確認後即着手章（3枚） |
| `A079` | 園芸用くわ | `after_sow` | 種まき章（5枚、Issue #762） |
| `C073` | 海藻肥料 | `after_sow` | 種まき章（5枚、Issue #762） |
| `D017` | ドリル鍬 | `before_sow` | 種まき章（5枚、Issue #762） |
| `E071` | 牛糞 | `after_sow` | 種まき章（5枚、Issue #762） |
| `E079` | 土起こしシャベル | `after_sow` | 種まき章（5枚、Issue #762） |
| `C097` | 種子研究者 | `occupation_cost` | 帰宅フェイズ／特定ラウンド終了時トリガー（14枚、Issue #685） |

（※確認後即着手章の `D058` 種子散布機は現行 spec JSON で `after_worker_space` 表記だが同様に Hermes 担当除外。）

### Step 4〜5: 残存カード（14枚＋台帳横断確認で見つかった畑類縁1枚）の照合・判定結果

**現行 `main` の既存基盤のみで新規 Rust 実装可能なカード: 0枚**（全件が未配線エンジン基盤に依存するため、ルールに従いエンジン変更や不完全な部分カード登録を行わず、Issue #787 に未配線箇所を記録）。

| カードID | カード名 | 該当語彙 | 進行中PR / 既存Issue | `main` 実装可否と未配線基盤 / 仕様照合結果 |
|---|---|---|---|---|
| `A028` | 森の学校 | `occupation_cost`, `substitute_cost` | Issue #592, #758（`CARDS` 管理） | **不可（Issue #787）**: `Lessons` 被占有無視（`src/engine.rs:1197`）＋職業コスト木材代用（`play_validate_pay`）が未実装。 |
| `A132` | 居酒屋の店主 | `before_sow` | Issue #594, #757（`CARDS` 管理） | **不可（Issue #787）**: 他プレイヤー種まき直前割り込み＋プレイヤー間小麦譲渡が未実装。 |
| `A154` | 主計官 | `before_sow`（誤記） | Issue #594, #694（`CARDS` 管理） | **不可（Issue #787）・仕様破損発見（P1）**: 台帳原文は「他プレイヤーが食料累積スペースを使うたび小麦1を渡せば1点」であり種まき無関係。`scripts/build_bga_card_specs.py` 競合（Issue #694）のため本PRではファイル非変更で Issue #787 に記録。 |
| `B115` | 板金工の親方 | `trigger: sow`（類縁） | **Open PR #780 / #599** | **他担当進行中で除外**: PR #780 が家畜保持＋種まき追加作物を実装中。 |
| `B145` | 柴結び | `substitute_reed_with_wood`（類縁） | Issue #579, #758 | **不可（Issue #787）・本PRで仕様JSON修正（P2）**: 部屋建設/改築での葦1〜2→木1代用が `build_room`/`renovate` に未実装。spec の `after_event`/`instant`/"wood 1 each" 誤記を修正。 |
| `B155` | 美術教師 | `occupation_cost` | Open PR #502, Issue #701, #772 | **不可（Issue #787）**: 小劇場（`traveling_players`）上の食料で職業コストを払う経路が `play_validate_pay` に未実装（PR #502 とファイル重複のため spec 非変更）。 |
| `D049` | 本棚 | `before_pay_occupation_cost` | Issue #715, #787 | **不可（Issue #787）・本PRで仕様/テストJSON修正（P1/P2）**: 職業コスト支払い直前フックが `play_validate_pay` 前に未配線。誤った `left_neighbor_hand`・`effects: null`・`custom` 前提を正規化。 |
| `D082` | 狩りの記念品 | `substitute_cost`（誤記） | Issue #579, #787 | **不可（Issue #787）・本PRで仕様/テストJSON修正（P1）**: 非資源コスト `return_or_cook_animal` と `HouseRedevelopment`/`FarmRedevelopment` 限定コスト軽減が未実装。spec/test の「各資材をレンガ代用」誤記を台帳原文通りに修正。 |
| `D088` | 石臼職人 | `substitute_cost` | **Open PR #662**, Issue #579, #711 | **他担当進行中で除外**: PR #662 が仕様・実装を変更中。 |
| `D095` | 現場監督 | `substitute_cost` | Issue #573, #787 | **不可（Issue #787）・本PRでテストJSON修正（P2）**: プレイ時大進歩建設＋各種資材1つまで食料代用が未実装。`D095.json` テストの誤った大進歩コスト前提を公式コスト（井戸・木工所・石窯）へ修正。 |
| `D117` | 木の専門家 | `substitute_cost` | **Open PR #773 / #502**, Issue #772 | **他担当進行中で除外**: PR #773 が仕様修正済み、進歩木材コスト食料代用は未実装。 |
| `D152` | パトロン | `before_pay_occupation_cost` | Issue #787 | **不可（Issue #787）・本PRで仕様JSON修正（P2）**: 職業コスト支払い直前フックが未配線。spec の `trigger: "after_occupation"` 矛盾を `before_pay_occupation_cost` に正規化。 |
| `E017` | 地ならし鋤 | `before_sow` | Issue #757, #787 | **不可（Issue #787）・本PRでテストJSON修正（P2）**: 2マス耕作選択（`Detail`）および `sow()` の各畑 `-1` 作物フックが未実装。`E017-sow-reduced` テストの小麦個数計算誤り（`1`→`2`）を修正。 |
| `E060` | 軍手 | `occupation_cost` | **Open PR #661 / #662**, Issue #758 | **他担当進行中で除外**: PR #661 / #662 が変更中。 |
| `B159` | 農家の大将 | 畑タイル隣接配置（台帳横断確認） | Issue #787 | **不可（Issue #787）**: 他プレイヤーが既存畑の隣に畑を置いた時のみ発火する経路が `dispatch_field_gained` に未配線。 |

---

## 3. 重大度別（P0〜P3）の整理と反例探索範囲

- **P0（該当なし）**:
  - **反例探索範囲と方法**: 全840枚の `data/bga-card-base-ledger.csv`（`card_text` 全文走査）および `data/bga-card-specs/*.json` に対し、畑獲得・耕作・種まき・職業コスト・代用表現を持つ全カードを抽出し、`main` の実装済みカードに既存クラッシュや状態破壊がないか、また本PRの変更ファイルが `scripts/build_bga_card_specs.py` 管理対象（249枚）やオープンPR 129本の変更ファイルと衝突しないかをスクリプトで全件検査した。
- **P1（仕様データの重大な意味誤り — 非競合分を本PRで修正、競合分を Issue #787 記録）**:
  1. `D082`（狩りの記念品）: `effects[0]` が「改築進歩の各建築資材をレンガに置換」になっていた誤りを、台帳原文通り「家の建て直しでの進歩コスト資材1軽減＋農場の再開発での柵木材3軽減」＋V08 `cost_expr`（`return_or_cook_animal`）へ修正。
  2. `D049`（本棚）: 番号049の小進歩にもかかわらず `post_play.destination: "left_neighbor_hand"`（Issue #715 同型バグ）かつ `effects: null` だった点を、`played_area`＋`before_pay_occupation_cost`（食料3）＋`occupation_count: 3` へ修正。
  3. `A154`（主計官）: `before_sow` と記されているが実カードは食料累積スペース反応（`scripts/build_bga_card_specs.py` 競合のため Issue #694 / #787 に記録）。
- **P2（トリガー名・テスト期待値の不整合 — 本PRで修正）**:
  1. `D152`（パトロン）: コスト支払い前効果にもかかわらず `trigger: "after_occupation"` となっていた矛盾を `before_pay_occupation_cost` へ修正。
  2. `B145`（柴結び）: 常時コスト代用が `after_event` / `instant` / `"wood 1 each"` となっていた点を `passive` / `permanent` / `substitute_cost`（葦1または2を木材1で代用）へ修正。
  3. `D095`（現場監督）: `data/bga-card-tests/D095.json` が架空の大進歩コスト（かまど4資材等）を前提にしていたため、2016年改訂版公式コスト（井戸: 木1石3、木工所: 木2石2、石窯: レンガ1石3）に整合させた。
  4. `E017`（地ならし鋤）: `data/bga-card-tests/E017.json` の小麦播種時の畑上個数を `3 - 1 = 2` に修正（旧値 `1` は野菜側の値と混同）。
- **P3（補足事項 — Issue #787 に記録）**:
  - `PR #745` の `dispatch_field_gained` / `pay_field_placement_cost` が `RoundSpaceAction::Plow`（`src/engine.rs:2769`）および `auto_plow_up_to_fields`（`src/engine.rs:4044`）では未呼出である点を Issue #787 の補足として共有。
