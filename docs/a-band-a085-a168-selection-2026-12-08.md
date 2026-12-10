# A帯 A085–A168 未実装カード選定（2026-12-08）

対象: A帯 A085〜A168。基準 main: `3ac6e649c9d399798af3353dfc5cbbef186d65d1`
（作業ブランチ `arena/7650b834-agricola-re-ai`）。依頼は「範囲内の未実装カードを番号の小さい順に
最大9枚、1依頼=1PR（マージ禁止）」である。

## 結論

**A085〜A168 の範囲で、依頼の4条件をすべて満たし、かつ既存語彙だけで印刷本文を正確に表現できる
カードは 0 枚だった。** そのため本PRはカード実装を追加せず、全数調査の結果と、実装を妨げている
不足語彙・基盤、および仕様JSONと印刷本文の食い違いを記録する。推測・近似実装は行っていない
（`docs/agents/card-worker.md` §4）。

- 範囲内 84 枚を全数調査。
- 「`review.status == "bga_checked"`」かつ「main の実コードに未実装」かつ「オープンPR・Hermes
  status.json のいずれにも無い」カードは **10 枚**。
- その 10 枚すべて、既存 `CardEffect` / `PassiveRule` の組み合わせでは印刷本文を表現できない。
- うち 4 枚（A150・A156・A158・A159）は仕様JSONの効果が印刷本文（BGA Wiki）と食い違う。
  仕様の正本は印刷本文・BGA優先なので、仕様JSONの確定が先行する必要がある。

## 1. 調査手順

1. `data/bga-card-specs/A085..A168.json` の `review.status` を全数走査。
2. 実装判定は台帳ではなく**実コード**で行う（依頼どおり。台帳 `implementation_status` は
   2026-12-07 の PR #548 以降も陳腐化が指摘されている）。判定材料:
   `python3 scripts/analyze_card_unlocks.py --json` の `implemented_ids`、
   `src/cards/*.rs` / `src/registry.rs` の `id: "A###"` リテラル、
   `src/cards/presets.rs` の `activate("A###")` / `score_card("A###")` 登録。
3. オープンPR全件の `gh pr diff` を取得し、`src/` 配下の追加行から `id: "A###"` と
   PR タイトルのカードIDを抽出して除外。
4. Hermes `status.json`（gist）と `report.md` を取得し、カード別テスト契約
   （`data/bga-card-tests/A###.json`）に現れるIDを除外。
5. 残ったカードを BGA Wiki の各カードページ（spec の `bga.references[0].url`）で印刷本文と照合。

## 2. 範囲内の状況

- `review.status != "bga_checked"`（`needs_resolution`）: A089・A092・A094・A097・A103。
- 実コードで実装済み（`implemented_ids`）: 30 枚。
- 未着手かつ未割当の 10 枚は次のとおり。

| ID | カード | 人数 | 実装を妨げている理由（既存語彙で表現できない点） |
|---|---|---|---|
| A107 | 待ち構え (Catcher) | 2+ | ①「そのラウンドの自分の1/2/3番目の人物」を判定する値が `DispatchContext` に無い（`PublicState.workers_placed` は存在するがカード定義から参照できない）。②累積個数を**使用前**に評価する必要があり、dispatch が見る `accumulations` は使用後（`engine::execute_work` が `remove` 済み）。 |
| A124 | 石材研磨師 (Knapper) | 2+ | 発動点が `before_worker_space`（アクション解決の**前**）。既存 `EventKind` に前段トリガーが無く、`before_worker` ディスパッチ経路も存在しない。加えて before-worker 基盤はオープンPR #630 / Hermes `t_3a93d479`（実装中）が担当しており、他担当の進行範囲。 |
| A127 | 間借り人 (Lodger) | 3+ | ラウンド9帰宅フェイズに「住む場所が無ければ人物を除去」。`PassiveRule::HousingSpace(u8)` は恒久の住居枠のみで、**期限付き住居枠**と**人物除去**を表せない。 |
| A128 | 岸辺の建築士 (Riparian Builder) | 3+ | 「他プレイヤーが葦原を使うたび、任意で1部屋建設（レンガ/石なら1レンガ/2石安く）」。部屋建設を任意アクションとして差し込む語彙が無い（`AfterWorkerSpaceBuildStable` は厩のみ）。 |
| A139 | 窪地のみはり (Hollow Warden) | 3+ | 前半「かまど**限定**の大進歩アクションを得る」を表す語彙が無い（購入可能品をかまどに限定できない）。後半（窪地使用ごとに食料1）だけなら `AfterWorkerGain{Hollow, food, 1}` で表現できるが、片側だけの実装は近似になるため見送り。 |
| A146 | 倉庫管理係 (Storehouse Steward) | 3+ | 「食料の累積スペースから取った**実数**が2/3/4/5」を判定する述語が無い。`engine::execute_work` は取得後に `accumulations` から当該キーを削除するため、dispatch 時点で取得数を復元できない。 |
| A150 | 舞台の裏方 (Stagehand) | 4 | 仕様JSONは「農地(farmland)使用時」だが、印刷本文は「累積スペース**小劇場**を使うたび、柵/厩/部屋の建設から1つ」。他者行動への割り込み＋任意アクション付与の語彙が無い（基盤 `t_78df2ede` 進行中）。 |
| A156 | 買い付け人 (Buyer) | 4 | 仕様JSONは「森/粘土坑/葦原/東西石切場」だが、印刷本文は「**葦・石材・羊・猪**の累積スペース」。いずれにせよ「他者に食料1を渡して同じ品物1を得る」授受の語彙が無い。 |
| A158 | 台所の芸術家 (Culinary Artist) | 4 | 仕様JSONは「森を使うたび食料4→木材1」だが、印刷本文は「**小劇場**を使うたび、小麦/羊/野菜1を食料4/5/7に交換」。品物別の交換レート3種を表す語彙が無い。 |
| A159 | 海の指物師 (Joiner of the Sea) | 4 | 仕様JSONは「漁/粘土坑」だが、印刷本文は「**漁/葦原**を使うたび、木材1を渡して食料2/3を得る」。他者への資源授受と品物別レートの語彙が無い。 |

補足: A150・A156・A158・A159 の仕様JSONと印刷本文の食い違いは、BGA優先の原則（依頼）に従えば
**仕様JSONの修正が先行**すべき事項。仕様の正本を独断で書き換えるのは本依頼の範囲外なので、
`review.status` は変更せず本表に記録するに留めた。

## 3. 除外したカード

- 実装済み（コード確認済み）: A085 A087 A088 A090 A091 A098 A099 A101 A104 A106 A109 A110
  A112 A116 A117 A118 A119 A121 A122 A125 A133 A135 A140 A143 A145 A151 A152 A153 A155 A157。
- オープンPRが対象: A086(780) A093(539) A095(803,868) A096(600,776) A111(539) A115(803,868)
  A123(539) A129/A130(707,865) A132(804) A136(778,863) A138/A142/A147/A160(812)
  A144(827,867) A148(780) A149(868) A154(804) A164(866) A165(502)。
- Hermes のカード一覧にあり: A008 A011 A012 A022 A025 A026 A028 A032 A034 A036 A038 A045
  A056 A058 A063 A067 A068 A070 A075 A078 A080 A082 A084 A102 A105 A108 A113 A114 A120 A126
  A131 A134 A137 A161 A162 A163 A166 A167 A168。
- `needs_resolution`: A089 A092 A094 A097 A103。

## 4. 実装に必要な基盤（本依頼では変更しない）

| 不足語彙・基盤 | 解けるカード |
|---|---|
| `before_worker_space` トリガー（解決前の発火点） | A124（PR #630 が進行中） |
| 使用前スナップショット＋`own_placement_index_this_round` | A107 |
| 累積スペースからの実取得数（`food_taken_in`） | A146 |
| 期限付き住居枠＋人物除去 | A127 |
| 他者行動トリガーでの任意アクション付与（部屋建設） | A128 A150 |
| 他者との資源授受・物々交換 | A156 A159 |
| 品物別交換レート（食料4/5/7） | A158 |
| かまど限定の大進歩アクション付与 | A139 |

## 5. 検証

- `python3 scripts/validate_bga_card_specs.py` → `errors: []`
- `python3 scripts/card_verification_blockers.py` → `problems: []`
- `python3 scripts/validate_card_catalog.py` → `errors: []`
- Rust 差分なし（本PRは文書のみ）のため `cargo fmt` / `clippy` / `test` の対象変更は無い。
