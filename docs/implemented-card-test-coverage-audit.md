# 実装済みカード テストケース網羅性点検レポート（2026-12-04）

`data/bga-card-specs/` で `review.implementation_status` が `implemented` または `tested` の全61枚を対象に、仕様JSONの効果と `data/bga-card-tests/` のテストケースを1枚ずつ突き合わせた結果レポートです。

## 集計サマリー

| 項目 | 件数 | 内訳・備考 |
|---|---:|---|
| 実装済み仕様（`implemented` / `tested`）総数 | 61枚 | `implemented` 45枚、`tested` 16枚 |
| 対象外（`review.status: needs_resolution`） | 2枚 | `D100`（君主）、`D105`（彫刻家） |
| **点検対象カード数** | **59枚** | A帯 27枚 / B帯 24枚 / C帯 5枚 / D帯 3枚 / E帯 0枚（うち `partial` 3枚：`B007`, `B037`, `C005`） |
| テストケースJSONを修正・追加したカード数 | 30枚 | A帯 14枚 / B帯 14枚 / C帯 1枚 / D帯 1枚 |
| **修正したテストケース数** | **3件** | `A012-normal`, `A012-not-triggered`, `A088-boundary` |
| **追加したテストケース数** | **53件** | A帯 30件 / B帯 20件 / C帯 2件 / D帯 1件 |
| ビルダー制約により未更新（要後続PR） | 11枚 | `scripts/build_bga_card_specs.py` 管理対象（後述） |
| 現行テストで網羅済み（変更不要） | 18枚 | 非ビルダー11枚 + ビルダー管理7枚 |

---

## 1. 修正したテストケース（3件・2枚）

仕様JSON（およびリバイズド版ルール）と期待値が食い違っていたケースを修正しました。

| カードID | カード名 | テストケースID | 修正内容 |
|---|---|---|---|
| `A012` | 水飲み場 (Drinking Trough) | `A012-normal` | 4マス牧場の基本収容数8 + 水飲み場+2 = `pasture_capacity: 10` に修正（旧値 `8`） |
| `A012` | 水飲み場 (Drinking Trough) | `A012-not-triggered` | 未プレイ時の4マス牧場基本収容数を `pasture_capacity: 8` に修正（旧値 `4`） |
| `A088` | 生け垣管理人 (Hedge Keeper) | `A088-boundary` | 柵4本建築時の木材支払い符号を `owner_wood_delta: -1` に修正（旧値 `1`） |

---

## 2. 追加したテストケース（53件・30枚）

### A帯（14枚・30件）

- **`A012` 水飲み場**（+1件）: `A012-with-stable`（`ignore_stables: true` により厩あり4マス牧場が 4×2×2+2=18 になること）
- **`A032` かいば桶**（+4件）: `A032-boundary-6`（1点）, `A032-boundary-7`（2点）, `A032-boundary-8`（3点）, `A032-boundary-9`（10未満で3点維持）
- **`A038` 羊の毛布**（+2件）: `A038-normal-clay`（レンガの家2点）, `A038-normal-stone`（石の家0点）
- **`A075` 木挽水車**（+3件）: `A075-prereq-fail`（職業4枚で前提違反）, `A075-minimum-zero`（木材コスト0の下限）, `A075-non-improvement`（部屋建設には割引非適用）
- **`A078` カヌー**（+1件）: `A078-prereq-fail`（職業0枚で前提違反）
- **`A080` 石ばさみ**（+1件）: `A080-eastern-quarry`（東の石切り場）
- **`A085` 家政婦**（+2件）: `A085-normal-stone`（石の部屋単体での適用）, `A085-pasture-only`（牧場のみ隣接では不発）
- **`A088` 生け垣管理人**（+1件）: `A088-not-triggered`（未プレイ時は木材-3）
- **`A110` 仕立屋**（+1件）: `A110-renovate-wood-to-clay`（木→レンガ改築では不発）
- **`A116` 木こり**（+2件）: `A116-forest`, `A116-grove`（未検証だった残り2スペース）
- **`A119` 薪集め**（+3件）: `A119-grain-seeds`, `A119-grain-utilization`, `A119-cultivation`（未検証だった残り3スペース）
- **`A125` 聖職者**（+1件）: `A125-wrong-house`（2部屋でも木の家なら不発）
- **`A133` ほら吹き**（+5件）: `A133-boundary-5`（2点）, `A133-boundary-6`（3点）, `A133-boundary-7`（4点）, `A133-boundary-8`（5点）, `A133-boundary-10`（9点）
- **`A143` 石切り**（+3件）: `A143-room`（石の部屋建設）, `A143-renovation`（石への改築）, `A143-not-triggered`（未プレイ時）

### B帯（14枚・20件）

- **`B010` 移動住宅**（+1件）: `B010-not-triggered`（未プレイ時 `extra_housing: 0`）
- **`B013` 家具職人小屋**（+1件）: `B013-not-triggered`（未プレイ時 `wooden_room_cost: 5`）
- **`B049` 天秤**（+1件）: `B049-unbalanced-imp`（進歩プレイ後に同数にならない場合）
- **`B050` 撹乳器**（+3件）: `B050-prereq-fail`（職業4枚で前提違反）, `B050-sheep-only`（羊6頭のみ）, `B050-cattle-only`（牛4頭のみ）
- **`B061` 三圃式農業**（+3件）: `B061-prereq-fail`（職業2枚で前提違反）, `B061-no-grain-field`（小麦畑0）, `B061-no-vegetable-field`（野菜畑0）
- **`B062` フォーク型くわ**（+1件）: `B062-wrong-space`（農地使用済みでも穀物種以外のスペースでは不発）
- **`B077` 粘土層の窪地**（+1件）: `B077-prereq-fail`（職業2枚で前提違反）
- **`B095` レンガ積み職人**（+1件）: `B095-not-triggered`（未プレイ時）
- **`B098` 有機農業者**（+1件）: `B098-spare-below-3`（空き容量2の牧場は0点）
- **`B099` 家庭教師**（+1件）: `B099-zero`（後続職業0枚で0点）
- **`B121` 地質学者**（+2件）: `B121-clay-pit-2p`（2人戦の粘土採掘場は不発）, `B121-not-triggered`（対象外スペース）
- **`B126` 大工**（+1件）: `B126-not-triggered`（未プレイ時 `room_material_cost: 5`）
- **`B142` 八百屋**（+2件）: `B142-not-triggered`（対象外スペース）, `B142-two-players`（2人戦は不発）
- **`B160` 飲み屋の亭主**（+1件）: `B160-work-phase-triggered`（森林・粘土採掘場・葦原の3スペース全占有で小麦+1）

### C帯（1枚・2件）

- **`C066` 永遠のライ麦畑**（+2件）: `C066-three-decline-grain`（小麦3以上でも任意効果を使わず食料+1を選ぶケース）, `C066-prereq-fail`（小麦畑0で前提違反）

### D帯（1枚・1件）

- **`D009` 獲物の交換**（+1件）: `D009-one-sheep`（境界値：羊1頭では2頭コストを払えず却下）

---

## 3. 対象外とした未解決カード（`needs_resolution`・2枚）

- **`D100` 君主 (Lord of the Manor)** — `effects[0].steps[0].params.kind=other: gain_points_per_max_category` の得点カテゴリ定義・4点到達判定が未解決。
- **`D105` 彫刻家 (Sculptor)** — `worker_space_used` におけるレンガ累積・石材累積スペースの語彙特定が未解決。

---

## 4. ビルダー制約により今回のPRで未変更としたカード（11枚）

以下の11枚は `scripts/build_bga_card_specs.py` の `CARDS` 辞書で管理されており、CI（`.github/workflows/bga-card-contract.yml` の `tests/test_bga_card_specs_builder.py`）が `data/bga-card-specs/{ID}.json` と `data/bga-card-tests/{ID}.json` の両方がビルダー出力と完全一致することを検証しています。本作業では仕様JSONとスクリプトに触れない制限のためJSONは未変更とし、不足項目を記録します（後続PRで `build_bga_card_specs.py`・仕様JSON・テストJSONを同時更新してください）。

| カードID | カード名 | 確認されたテスト不足 |
|---|---|---|
| `A008` | 食材かご | 前提条件の片側違反（`improvements_played: 1`）および `post_play: left_neighbor_hand` の検証 |
| `A025` | 乳母車 | 労働フェイズの2番目以降のスペース使用（不発）、累積スペースが最初のスペースだった場合（不発） |
| `A026` | 寝室 | 前提条件違反（`grain_fields < 2`）、自分の家族が占有している場合（`occupied_by_others: true` により不発） |
| `A036` | ファサード彫刻 | **任意効果を使わない場合**（`exchange: 0` → `food_delta: 0, points_delta: 0`）、完了収穫0回時の上限0 |
| `A118` | 樹木庭師 | **任意交換を使わない場合**（`buy: 0` → `wood_delta: 1, food_delta: 0`）、1回のみ交換（`buy: 1`） |
| `A145` | 綱作り | 未発動ケース（未プレイ時または非収穫ラウンドで `reed_delta: 0`） |
| `B006` | 採石場見学 | 前提条件違反（`occupations_played: 0`）および `post_play: left_neighbor_hand` の検証 |
| `B037` | 大農場の称号 | 2つ目の前提条件違反（`field_tiles: 6, animal_types: 2`）※`review.status: partial` |
| `B054` | 肥料運搬車 | 条件付き種まき（`sow_unconditional` 不成立時に食料0） |
| `B151` | 小百姓 | 例外スペース `meeting_place` 占有時（`action_allowed: false`）、レンガの家2部屋時（`house_is: wood` 不成立） |
| `C076` | 木材荷車 | 対象スペース `grove` の検証、前提条件違反（`occupations_played: 2`） |

※ なお、`D109`（種まきの達人）は仕様JSONの `effects[1].conditions` に `any_player` が含まれない一方、`effects[1].notes` には `"Each time any player uses..."` と記載されており軽微な注記不整合があります（仕様JSON変更禁止のため今回は非変更とし、記録のみ留めます）。

---

## 5. 現在のテストケース形式では書けない検証（形式の不足一覧）

`schemas/bga-card-test.schema.json` は `setup` / `action` / `expected` を自由形式オブジェクト（`type: "object"`）として定義しており、以下の検証を標準化・厳密に表現できません。

| 対象カード | 対象効果 | 現在の形式で書けない理由 |
|---|---|---|
| `A025`（乳母車） | 労働フェイズで最初に使われた非累積スペースのみ使用可 | 単一の `setup -> action -> expected` 構造であり、労働フェイズ内の複数手番の順序（1手目・2手目・次ラウンドでのリセット）を表現するシーケンス形式がない |
| `A085`（家政婦） | 畑と牧場の両方に**辺で隣接**するレンガ/石の部屋1つだけ定員+1 | 農場3×5グリッドの座標・直交隣接（斜め隣接を除外する判定）を表すスキーマがなく、文字列配列 `adjacent: ["field", "pasture"]` に簡略化されている |
| `A012`（水飲み場）・`A098`（厩建築士）・`A134`（満載畜産家）・`B098`（有機農業者） | 牧場収容数・柵内外の厩・満杯牧場・空き容量3以上の牧場 | 柵と牧場区画・厩配置・家畜種別配置のトポロジー表現がなく、個別の要約フィールド（`pasture_cells`, `unfenced_stables` 等）に依存している |
| `A008`・`B006`・`B007`・`C004`・`D005`・`D009` | `post_play.destination: left_neighbor_hand`（左隣の手札へ渡す） | 複数プレイヤーの座席順と各自の手札状態を表す標準フィールドがなく、`passes_to_left_neighbor: true` のようなアドホックな真偽値しか書けない |
| `A026`（寝室）・`D109`（種まきの達人） | 他プレイヤー占有・他プレイヤーのアクションスペース使用 | 行動主体（`owner` / `other_player`）を表す統一スキーマがなく、カードごとにキー名が揺れている |
| `A036`（ファサード彫刻）・`A118`（樹木庭師）・`C066`（永遠のライ麦畑） | `optional: true` の任意効果・収穫時の選択（`FeedingPlan` 経由） | 任意効果の「使う／使わない」や選択枝の指定を表す統一 `decision` / `choice` フィールドがスキーマに定義されていない |
| `B099`（家庭教師） | このカードより**後に出した**自分の職業1枚につき1点 | ターンをまたぐプレイ履歴・カード種別（職業 vs 小進歩）の区別を検証する時系列アクション形式がなく、`played_cards` 配列での静的擬似表現に留まる |
| `A063`（オランダ式風車） | 収穫直後のラウンドでのパン焼き（複数回・全収穫ラウンド） | ラウンド進行と収穫フェイズ履歴を保持する状態遷移形式がなく、`round` / `previous_round` の静的指定に留まる |
| 実装済み全カード共通 | テストケースJSONの自動実行検証 | `setup` / `action` / `expected` の語彙が未標準化（例：`owner_food_delta` と `food_delta` の混在）であり、`data/bga-card-tests/*.json` を Rust エンジンに対して直接実行するランナーが存在しない |
