# 語彙設計：進歩アクション種別の読み替え（小進歩アクションでの大進歩建設）

## 0. 対象範囲・基準・実測方法

- **対象テーマ**：「小さい進歩」アクションで、特定の大きい進歩（家具製作所系3種＝Joinery / Pottery / Basketry など）、またはサプライボード下段の大きい進歩を建設可能にする効果の語彙・合法手判定・UI/API 表現。
- **基準コミット**：`origin/main` = `2cd95f770532cf68e980952d6d011074650e87f3`（2026-12-11 時点で取得・確認）。作業ブランチ `docs/vocab-design-improvement-remapping`。
- **変更範囲（本書）**：本ファイルの新規追加のみ。既存ソースコード・`data/` は変更しない（§6 の次アクションは後続 PR の提案）。
- **対象外**：対戦 AI の探索・評価関数の設計（`src/policy.rs` の詳細生成は「既存の合法詳細生成が新語彙を拾えるか」という接続面のみ触れる）。
- **実測方法（再現手順）**：
  1. `data/bga-card-specs/*.json` 全840件を走査し、`allow_major_via_minor` / `buy_major_via_minor_action` / `as_minor_improvement` / `Minor Improvement action` / `via_major_or_minor` / major と minor の共起、の各パターンで候補を列挙した。
  2. 実装有無は `data/bga-card-base-ledger.csv` の `implementation_status` では判定しない（同列は巻き戻っており、後述のとおり本番実装済みのカードも `not_started` と表示される）。代わりに `src/cards/*.rs` の本番コード（`#[cfg(test)]` モジュール外）にカード ID と効果定義があるかを検索し、`src/engine.rs` / `src/policy.rs` / `src/registry.rs` の配線を照合した。
  3. UI/API は `src/engine.rs` の `DetailHints` と `web/index.html` の作業エディタ生成を照合した。
  4. 検証ゲートは §7 に記録した。
- **典拠の限界**：リポジトリ内に Lookout 公式原文はなく、仕様 JSON の `bga.references` は第三者 BGA wiki（日本語・英語）であり、確認日はカードごとに異なる。本書はカード原文・カード画像を転載せず、自作の要約・構造化・ファイル:行番号参照で述べる。公式確認が済んでいない論点は §5 に「未確定」として残す。

## 1. 全体サマリー

### 1.1 核心対象（読み替え効果を持つカード）7件

「小進歩アクションで市場から大進歩を買える」効果を持つのは **7件**。その内訳は次のとおりである。

| 分類軸 | 内訳 |
|---|---|
| 仕様 JSON の語彙形 | `allow_major_via_minor` 4件（D026・E024・E109・E161）／`buy_major_via_minor_action` 別名形 1件（C027）／別トリガー形 1件（E091）／自由文形 1件（D131） |
| 効果源カードの種類 | 小進歩カード 3件（C027・D026・E024）／職業カード 4件（E109・E161・E091・D131） |
| 対象スコープの形 | 明示リスト 5件（C027・D026・E109・E161・E091）／`any` 1件（E024）／盤面領域（下段）1件（D131） |
| 本番コード実装 | 実装済み 2件（D026・E024）／仕様のみ 5件（C027・E109・E161・E091・D131） |
| 仕様レビュー状態 | `bga_checked` 4件（C027・D026・E024・E091）／`needs_resolution` 3件（E109・E161・D131） |

### 1.2 隣接対象（読み替え自体ではないが、設計が衝突し得るもの）

| ID | 論点 | 本番実装 |
|---|---|---|
| B007・D030 | サプライボード下段の大進歩の**数え方**（D131 のスコープ定義に流用され得る集合） | 実装済み（ただし集合の確証に留保あり、U1） |
| C140 | `substitute_action`（小進歩スペースでパン焼きを行う）という汎用置換の先行語彙 | 仕様のみ |
| E165 | 「大進歩を建設した後」の述語に `via_major_or_minor_action` を付ける形（イベント分類の論点 U6） | 仕様のみ |
| A109・C137・D117・D118 | `improvement_played_from_hand` + `via_major_or_minor_action` 述語（手札から出した進歩の数え方） | A109 のみ本番定義あり（小進歩プレイ経路で発火）。C137・D117・D118 は仕様のみ |
| A023・A095・A096・B096・B131・C072・C096・D021・D102 | 小進歩アクションの**付与**・再実行・辞退など。読み替えではない（混同防止のため列挙） | 個別に異なる |

上記隣接10件（A023, A096, A109, B096, B131, C072, C096, C140, D021, D102）は、`Minor Improvement action` という語を仕様が含む全件（16件）から核心6件を除いた残りであり、いずれも「小進歩アクションで大進歩を買う」効果ではないことを各仕様の `effects` で確認した。さらに major と minor が共起する全22件を点検し、核心7件以外の追加候補はないことを確認した。

### 1.3 結論要旨

1. 本番エンジンには既に読み替えの**実行経路が1本**ある：`PassiveRule::AllowMajorViaMinor { joinery_and_well_only: bool }` を持つプレイ済みカードがある場合に、`Space::MeetingPlace` で `Detail::Buy`（市場から大進歩を買う）を受け付ける（`src/cards/mod.rs:1441-1444`, `src/engine.rs:2871-2900`）。対象は D026（Joinery と Well のみ）と E024（任意）の2件で、回帰テスト `tests/d026_e024_major_via_minor.rs` が存在する。
2. 現行の `bool` スコープでは、残り5件のうち1件も表現できない（任意リスト・コスト上書き・下段領域・割引併記・E091 形）。汎用化が §4 の設計案である。
3. 実行経路は存在しても、**ヒントと UI が追随していない**：`detail_hints(MeetingPlace)` は小進歩カードしか列挙せず（`src/engine.rs:1509-1511`）、ブラウザ UI は MeetingPlace で `Buy` 詳細を生成しない（`web/index.html:907,928`）。人間は合法な読み替え手を画面から選べない。
4. 残り5件のうち仕様化を止めている論点はカードごとに異なり、「語彙が無い」もの（D131）と「語彙はあるがコスト意味が未定義」もの（E109）、「別効果に引っ張られている」もの（E161）、「符号化自体が疑わしい」もの（E091）が混在する。§5 の U1〜U12 を人間判断に付す。

## 2. 全対象の詳細一覧

列の意味：対象 = 読み替えで買える大進歩（エンジン側 `Improvement` への読み替え名を併記）。費用 = 市場価格に対する上書き・割引の有無。本番 = `src/cards/*.rs` 本番コードでの定義有無（台帳列は使わない）。

| ID（源カード） | 対象 | 費用 | 発動形（仕様） | レビュー | 本番 |
|---|---|---|---|---|---|
| C027 Blueprint（小進歩） | Joinery, Pottery, Basketry（仕様名: `joinery`, `pottery`, `basketmakers_workshop`） | 石1割引（別効果） | `passive` + `when_buying` 割引 | `bga_checked` | 未実装 |
| D026 Carpenter's Yard（小進歩） | Joinery, Well | 通常価格 | `passive` | `bga_checked` | **実装済み** |
| E024 Ambition（小進歩） | 任意の大進歩（`any`） | 通常価格 | `passive` | `bga_checked` | **実装済み** |
| E109 Braid Maker（職業） | Basketry（仕様名: `basketry`） | 上書き 1葦+1石（未定義） | `passive` + `cost` | `needs_resolution` | 未実装 |
| E161 Elder Baker（職業） | Stone Oven（仕様名: `stone_oven`） | 通常価格 | `passive` | `needs_resolution`（別効果が理由） | 未実装 |
| E091 Plow Builder（職業） | Joinery のみ（条件形） | 未記載 | `play_minor_improvement` トリガー形 | `bga_checked` | 未実装 |
| D131 Craftsmanship Promoter（職業） | 下段の大進歩（自由文） | 未記載 | `ongoing` 自由文 + 出し時獲得の混在 | `needs_resolution` | 未実装 |

参照先（各行共通）：仕様 `data/bga-card-specs/<ID>.json`・テスト契約 `data/bga-card-tests/<ID>.json`。以下、カードごとの要点と証拠である。

### 2.1 C027（小進歩・未実装）— 別名形＋スコープ付き割引の併記

- 効果1は `kind: buy_major_via_minor_action`、`majors: [joinery, pottery, basketmakers_workshop]`（`data/bga-card-specs/C027.json` の `effects[0]`）。正本語彙（`docs/bga-card-effect-vocabulary.md:80`）の `allow_major_via_minor` とは別名であり、同じ意味に二つの綴りが存在する。
- 効果2は `when_buying` トリガーで、対象3種の石コストを1減らす `discount_cost`（同 `effects[1]`、条件なし）。読み替え経路限定ではなく「買うとき」の割引として書かれている点が重要である（U4）。
- テスト契約 `C027-normal` は石1所持・小進歩アクション中で Joinery を買い、石残高の増減 −1 を期待する（割引後の価格で買えること）。`C027-cost` は C027 自体のプレイ費用（食料1）。
- 本番コードに C027 の定義は無い（`src/cards/*.rs` に ID・名前とも無し）。現行エンジンの石割引は全大進歩共用の全域割引として実装されており（`src/engine.rs:769-790` の `major_cost`、`src/cards/mod.rs:2843` の投影）、「対象3種のみ」の割引をそのまま流用すると過大適用になる（F4）。

### 2.2 D026 / E024（小進歩・実装済み）— 現行経路の基準

- 仕様はいずれも `kind: allow_major_via_minor`（D026 は `improvements: [joinery, well]`、E024 は `improvements: "any"`、`docs/bga-card-effect-vocabulary.md:80` の定義どおり）。
- 本番定義：`src/cards/presets.rs:2789-2821`（関数 `verified_extra_simple_cards`、`src/cards/presets.rs:2767`）。`PassiveRule::AllowMajorViaMinor { joinery_and_well_only }` を持ち、`src/registry.rs:1182` と `verified_basic_card_set`（`src/cards/mod.rs:3762`）から既定プールに登録される。
- ゲート：`src/engine.rs:3906-3932` の `major_improvement_allowed_via_minor` がプレイ済みカード定義をライブ参照し、MeetingPlace の `Buy` 詳細でのみ許可する（`src/engine.rs:2871-2900`）。`src/card_events.rs:3407,7771` では同ルールは無効化（`{}`）され、状態への投影も無い（`src/cards/mod.rs:2844`）＝**権限は派生情報であり、Player に新しい永続状態を作らない**。この性質は汎用化後も維持すべきである（§4.6）。
- 台帳の `implementation_status` は D026・E024 とも `not_started` であり、巻き戻しの実証になっている（本書では台帳を実装判定に使わない）。

### 2.3 E109（職業・未実装）— コスト上書きの意味が未定義

- 効果1は `allow_major_via_minor` + `improvements: [basketry]` + `cost: [reed 1, stone 1]`（`effects[1]`）。しかし正本語彙の `allow_major_via_minor` には `cost` パラメータの定義が無い（`docs/bga-card-effect-vocabulary.md:80`）。仕様自身の `unresolved_fields` が「先行例が無く、1葦1石の建設費はエンジン側の決定が必要」と明記している。
- 参考：Basketry の通常価格は葦2・石2（`src/model.rs:758`）であるため、この指定は「1葦1石安い」とも「その価格に置換」とも読める。どちらかで他割引との重畳結果が変わる（U3）。
- テスト契約 `E109-basketry-via-minor-action` は葦1・石1の増減を期待しており、置換解釈と割引解釈の両方を満たす（通常価格からの差分 −1/−1 に一致するため区別できない）。
- 別効果（収穫時の交換）の位相・反復可否も未確定で、`needs_resolution` の理由の一部であるが、読み替えとは独立した論点である。

### 2.4 E161（職業・未実装）— 読み替え自体は書けているが別効果で停止

- `allow_major_via_minor` + `improvements: [stone_oven]`（`effects[2]`）。`unresolved_fields` は排他的に「本人のプライベートアクションスペース」（`effects[0]`）の未定義を指しており、読み替え効果そのものは先行形（D026形）で書けている。
- したがって E161 の読み替え部分は §4 の汎用化が済めば単独で実装可能であり、全体の `needs_resolution` は別部品（プライベートスペース）が解消するまでカード単体では外れない、という切り分けが要る。
- テスト契約は石3・粘土1（Stone Oven の通常価格どおり）での建設可否と、Clay Oven の不可を検証する。

### 2.5 E091（職業・未実装）— 符号化形が他6件と異なる（要確認）

- 仕様は読み替えを `passive` 権限としてではなく、`trigger: play_minor_improvement` + 条件 `improvement_is: joinery` + 手順 `action: may_build_joinery_as_minor_improvement` で書く（`effects[0]`）。正本語彙にこのトリガー・手順名はない。
- 内部の整合性にも疑問がある：小進歩を手札から出す場面で条件 `improvement_is joinery` が何を指すのか（買おうとしている対象か、出そうとしていた小進歩か）が仕様からは一意に決まらない。
- テスト契約 `E091-build-joinery` の期待値には `built_as_minor: true` があり、他カードの「小進歩アクションで（大進歩を）買った」という形ではなく「小進歩として建設された」という分類を示唆する。分類が変わると、小進歩の数を数える効果（例：E111 の「小進歩が無い間」条件）や得点分類に影響する（U2）。**安易に `allow_major_via_minor` へ機械変換してはいけない。**

### 2.6 D131（職業・未実装）— 自由文と下段集合の二重の未確定

- 効果は単一の `ongoing` 効果に、出し時の石1獲得と読み替え許可が自由文の `action` 文字列として混ざっている（`effects[0]`、備考に「formalization pending」）。`unresolved_fields` は「アクション種別の読み替えの形式化が必要」「下段の正確な範囲が必要」の2点である。
- 下段集合の候補は、同じリポジトリ内で B007・D030 のために既に固定されている Joinery / Pottery / Basketry の3種（`src/cards/mod.rs:2428-2450` 付近の `major_improvements_bottom_row`）。ただし同コードのコメントは「リポジトリ内仕様からは導出できず、公式盤面での確認が必要」と留保している（U1）。
- テスト契約2件はいずれも「プレイ可能か」のみで、読み替えの可否・対象・費用を検証していない（`data/bga-card-tests/D131.json`。両ケースの備考文も同一）。仕様の形式化と同時にテスト契約の作り直しが必要である。
- 仕様上のプレイヤー数適格は 2人 `no` / 3・4人 `yes`（`bga.eligibility`）で、他6件と異なる。プール登録時に尊重すべき情報である（U10）。

### 2.7 隣接対象の要点

- **B007・D030（下段の数え方）**：`major_improvement_bottom_row` は正本語彙のカウント源として定義済み（`docs/bga-card-effect-vocabulary.md:109`）。本番は B007（`src/cards/band_b.rs:126-146`）・D030（`src/cards/band_d.rs:134-152`）で同じ集合を使う。D131 のスコープ表現はこの語を再利用するのが自然だが、集合の確証は U1。
- **C140（汎用置換の先行例）**：`substitute_action: {original: minor_improvement, replacement: bake_bread}`（`data/bga-card-specs/C140.json`）。アクション種別を差し替える語彙の形として唯一の先例であり、§4.1 のパラメータ形の参考になる。ただし C140 自体は本番未実装で、置換先が「別アクション」である点で本テーマ（置換先が同アクション内の大進歩購入）とは異なる。
- **E165・A109 ほか（イベント分類）**：`improvement_played_from_hand` に `via_major_or_minor_action: true` を付ける形が5件にある（A109, C137, D117, D118, E165）。**2026-12-12 決定**（`docs/rule-decisions.md` の Issue #390 節）で、この述語は「Major or Minor Improvement アクションで手札から小進歩を出す」に限ると確定した。改築併用（House Redevelopment の後段）は発火、集会所・家族成長・カード付与の Minor のみのアクションと市場購入（`Buy`）・職業は不発。A109 の実装は未追随で、`src/engine.rs` の `is_improvement_action` が集会所で true、`PlayMinorChoice` で false のままである（下記 §6 の次アクション）。「小進歩アクションで買った大進歩」がどの述語に数えられるかは引き続き未確定（U6 の Building a major 側）。

## 3. 現行エンジン語彙の棚卸しと指摘

### 3.1 空間と詳細

| 概念 | 現行表現 | 参照 |
|---|---|---|
| 小進歩アクションの盤面スペース | `Space::MeetingPlace`（カード有効時は小進歩プレイの場であり、兼ねてスタートプレイヤー獲得） | `src/model.rs:845`、`src/engine.rs:2714-2910` |
| 大進歩アクションの盤面スペース | `Space::MajorImprovement`（小進歩プレイも受け付ける逆方向の共用あり） | `src/model.rs:855`、`src/engine.rs:3157` 以降 |
| 市場から大進歩を買う詳細 | `Detail::Buy { improvement, instant_bake }` / `BuyDetailed` / `BuyWithMode` | `src/engine.rs:450-465` |
| 読み替え権限 | `PassiveRule::AllowMajorViaMinor { joinery_and_well_only: bool }` | `src/cards/mod.rs:1437-1444` |
| 大進歩の価格 | `Improvement::cost()` 固定表 + 全域割引（木割引・石割引・部屋数割引） | `src/model.rs:747-760`、`src/engine.rs:769-795` |
| 購入の共通処理 | `buy_improvement`（市場在庫・支払い・かまど交換・井戸予約・即時パン焼き検証） | `src/engine.rs:3934-4010` |

「小さい進歩アクション」は本エンジンでは **アクション種別** であり、盤面では `MeetingPlace`（および小進歩プレイを受け付ける `MajorImprovement`）で実現される。読み替えの本番経路は MeetingPlace + `Buy` の一本道であり、新しい `Space` 変種は加えられていない。この形自体は妥当であり、拡張は権限の表現と購入詳細の統一で足りる（§4）。

### 3.2 指摘（F1〜F8）

- **F1 ヒントが読み替え手を挙げない**：`detail_hints` の MeetingPlace 対応は `hints.minors`（プレイ可能な小進歩カード）のみで、`hints.improvements` は空のまま（`src/engine.rs:1509-1511`）。契約上ヒントは合法性の正本ではない（`docs/legal-detail-api.md` §1）が、ヒントしか持たない UI では合法手に気付けない。
- **F2 UI が Buy 詳細を作れない**：MeetingPlace の作業エディタは小進歩選択のみで、戻り値は `PlayMinor` または `None`（`web/index.html:907`, `web/index.html:928`）。F1 と合わせて、人間プレイヤーは D026/E024 の読み替えを画面操作で実行できない（API 直接投入でのみ可能）。
- **F3 購入詳細の形がスペース間で不揃い**：MeetingPlace は `Detail::Buy` のみ受け付け（`src/engine.rs:2871-2900`）、`BuyDetailed`（配分付き即時焼き）と `BuyWithMode`（明示支払い・交換指定）は拒否される。MajorImprovement スペースは3形すべてを受け付ける（`src/engine.rs:3315-3345`）。Stone Oven のような即時焼き付きの大進歩を小進歩アクションで買う場合に詳細表現が貧弱になる。
- **F4 スコープ付き割引が無い**：`major_cost` の石割引はプレイヤー全域の蓄積値のみ（`src/engine.rs:769-790`）。C027 の「対象3種のみ石−1」を `StoneDiscount(1)` で代用すると全大進歩に割引が漏れる。
- **F5 コスト上書きが無い**：購入処理は常に `major_cost`（印刷価格＋全域割引）で計算する（`src/engine.rs:3978-3982` 付近の支払い）。E109 の `cost` 指定を運ぶ器が Rust 側に無い。
- **F6 詳細生成ポリシーが旧スコープに硬質化**：`src/policy.rs:1166-1226` の `MajorViaMinorScope` は `Any` / `JoineryAndWell` の2値固定で、新しいスコープの権限がエンジンに追加されても既定詳細生成はそれを拾えない。また `affordable` 判定は通常価格前提のため、割引・上書きで安くなる手（E109・C027）を見逃す/誤判定する。なお本指摘は探索・評価の改善ではなく、合法詳細を生成できるかの接続面である。
- **F7 大進歩購入後のイベント発火が未定義**：`Buy` 経路（両スペースとも）は購入処理のみで、購入後トリガー（E165 の「大進歩を建設した後」相当）の発火点が無い。手札プレイ経路の Phase 4b（`src/card_events.rs:6724-6755`）は小進歩カードのプレイ専用である。読み替え購入の分類（U6）を決めれば発火点も決まる。
- **F8 `legal_spaces` は MeetingPlace を常時列挙する**：スペース判定の既定節が `true` のため（`src/engine.rs:1143` 付近）、権限の有無はスペース列挙に反映されない。`Detail::None`（何もせずスタートプレイヤー獲得）が常時合法であるため一覧としては誤りではないが、「買える大進歩があるか」はヒント側（F1）で示す必要がある。

## 4. 設計案（提案）

### 4.1 仕様 JSON の正規語彙

正本 `docs/bga-card-effect-vocabulary.md:80` の `allow_major_via_minor` に一本化し、次のパラメータ形を提案する（意味の未確定部は §5 のとおりであり、本提案は形の統一案である）。

```text
operation: other
params.kind: allow_major_via_minor
params.improvements: ["joinery", "well"]            # 明示リスト
                   | "any"                          # 任意の大進歩
                   | {"region": "supply_board_bottom_row"}   # 盤面領域（D131）
params.cost_mode: "normal"                          # 既定。印刷価格＋通常の割引計算
                | {"mode": "override", "cost": [{"good": "reed", "amount": 1}, {"good": "stone", "amount": 1}]}
                | {"mode": "discount_from_printed", "cost": [...]}  # U3 で決める場合の代替形
```

- C027 の `buy_major_via_minor_action` は別名として廃止し `allow_major_via_minor` に寄せる。C027 の石割引は読み替えとは独立した `when_buying` 効果として残す（混ぜない。U4）。
- D131 は自由文を分割し、「出し時に石1獲得」を `on_play` の通常形に、「読み替え」を `improvements: {"region": "supply_board_bottom_row"}` に分離する。領域名は既存カウント源 `major_improvement_bottom_row`（`docs/bga-card-effect-vocabulary.md:109`）と語根を揃える。
- E109 は現行の裸の `cost` を `cost_mode` で包み、意味（置換か差引か）をパラメータ名で明示できる形にする（U3 の決定待ち）。
- 改善名の対応表を固定する：仕様名 `joinery/pottery/well/stone_oven/clay_oven/fireplace2...` → `Improvement` 変種。**`basketmakers_workshop`（既存4ファイルで使用）と `basketry`（E109 のみ）の二表記**が存在するため、どちらを正規綴りにするかは仕様側で決め、少なくとも実装側の写像表に別名を明示する（U11）。文字列の同値比較で運用しない。

### 4.2 Rust 語彙の拡張案

現行 `AllowMajorViaMinor { joinery_and_well_only: bool }`（`src/cards/mod.rs:1441-1444`）は2値しか表せず、5件の残課題を運べない。選択肢と推奨は次のとおり。

| 案 | 内容 | 長所 | 短所 |
|---|---|---|---|
| A 既存変種の置換 | `bool` を `scope: MajorViaMinorScope` 等へ変形 | 型が1つに収まる | 既存保存データ（serde）の互換を壊す。移行措置が要る |
| **B 新変種の追加（推奨）** | 既存変種は据置き、末尾に新変種（リスト＋領域＋コスト指定）を追加。許可判定は単一の解決関数に集約 | 既存保存形式を壊さない（同ファイルの他列挙型が「末尾追加で互換維持」の慣行を踏む：例 `src/cards/mod.rs:1625-1632`）。影響範囲が局所化 | 変種が2つある間は解決関数で吸収する必要 |

解決関数の形（案B）：

```rust
enum MajorViaMinorScope {
    Any,
    Only(Vec<Improvement>),                    // 旧 bool=true は [Joinery, Well] として解決
    SupplyBoardBottomRow,                      // B007/D030 と同じ単一の定数集合を共有（U1 確認後）
}
struct MajorViaMinorPermission {
    scope: MajorViaMinorScope,
    cost_override: Option<Vec<(Good, u32)>>,   // E109 形のみ。意味は U3
}

fn major_via_minor_permission(card: &CardDefinition) -> Option<MajorViaMinorPermission>;
fn major_via_minor_allowed(card_set, played_cards, improvement) -> bool;  // 権限の和集合
```

- 下段集合は `BOTTOM_ROW_MAJORS: [Joinery, Pottery, Basketry]` のような単一定数にし、`major_improvements_bottom_row` の数え方と共有する（二重定義を防ぐ。現行の数え方コードは `src/cards/mod.rs:2436` 付近）。
- 旧 `bool` 変種は解決関数内でのみ `Any` / `Only([Joinery, Well])` へ翻訳し、呼び出し側（エンジン・詳細生成）には新形だけを見せる。

### 4.3 価格計算の合成順序（提案）

`buy_improvement` の支払い計算を、経路によらず単一の純関数に寄せることを提案する。

```text
印刷価格 (Improvement::cost)
  → cost_override があれば印刷価格を置換（U3: 置換解釈の場合）
  → スコープ付き割引（when_buying 相当。プレイ済みカードからライブ導出。C027 は対象3種・石−1）
  → 全域割引（既存 major_cost：木割引、石割引＋部屋数割引）
  → 各品目で0未満にしない（saturating）
```

- スコープ付き割引は Player フィールドに蓄積せず、購入時にプレイ済み定義から導出する（§3.2 で述べた「権限は派生情報」と同じ原則。蓄積式にするとカードの移動・除去に追随しにくい）。
- 代替案（固定価格解釈）：上書き価格に一切の割引を適用しない形。E109 は Basketry の通常価格（葦2石2）から1ずつ下げた価格と一致するため、現行情報では置換＋割引適用と固定価格で区別できない（U3）。重畳順序はその決定に直結するため、本書では順序を「提案」として留め確定しない。

### 4.4 アクション意味の不変条件（提案）

1. 権限源は**行動開始時に既にプレイ済み**の、行動プレイヤー本人のカードでなければならない（手札にあるだけでは不可。現行テスト `d026_without_card_played_rejects_major_on_meeting_place` が固定している形を一般化する）。同一行動でプレイした直後の自己有効化は、`Detail` の排他性（1配置＝1詳細）により構造上できない（U7）。
2. 読み替え購入は **MeetingPlace の人物とスペースを消費**し、MajorImprovement スペースは消費しない。市場の在庫・重複購入不可・支払い不足の拒否は `buy_improvement` の既存規則をそのまま使う（権限判定を変更しても購入規則は変えない。現行のコメント `src/engine.rs:2875-2880` の方針を継承）。
3. 権限を持っていても小進歩カードのプレイ（`PlayMinor` / `PlayMinorChoice`）や辞退（`Detail::None`）は合法のままである（許可 ≠ 義務。`effects[].optional` の解釈はカードごとに仕様で明示し、権限形は既定で任意購入を許す形）。
4. 複数の権限カードが同時にある場合は**対象の和集合**で許可を決め、価格の上書きが複数ある場合は §5 U12 の決定に従う（未決定の間は、矛盾する上書きを黙って選ばず、実装時に fail-closed に倒す選択肢を比較する）。
5. 大進歩側の前提条件は、現行エンジンには存在しない（購入判定は市場在庫と価格のみ。`src/model.rs:747-760`、`src/engine.rs:3934` 以降）。将来前提条件が導入されれば `buy_improvement` 共通経路に置くことで全経路に一様に効く形とし、読み替え側で免除する語彙は持たない（免除の要否は U8）。
6. イベント分類は、発火箇所を作る前に次を分離して記録する形を提案する：`space`（MeetingPlace）／有効なアクション種別（minor_improvement）／建設物の種類（major）／取得源（市場購入）。トリガー述語（A109 形・E165 形）はこれらの軸のどれを見るかを明示してから接続する（U6）。

### 4.5 ヒント・UI/API

- `detail_hints(MeetingPlace).improvements` に「権限スコープ ∩ 市場在庫 ∩ 解決後価格で支払い可能」な大進歩を挙げる（かまど交換の例外は既存ヒントの MajorImprovement 側の扱いに合わせる）。ヒントは合法性の正本ではない（`docs/legal-detail-api.md` §1）ため、最終判定はエンジンに残る。
- MeetingPlace の購入詳細を受付形で統一する：`Buy` / `BuyDetailed` / `BuyWithMode` を MeetingPlace でも受け付け、スペースごとの購入コード重複を共通化する（F3 の解消）。
- ブラウザ UI は MeetingPlace エディタに MajorImprovement スペースと同じ「買う／小進歩／なし」の三択を持たせ、ヒントの `improvements` を選択肢にする（F1・F2 の解消）。
- `legal_spaces` の MeetingPlace 列挙は現状のまま（F8）。権限の有無はヒントで示す。

### 4.6 保管・再演・観測

- 権限とスコープ付き割引はプレイ済みカード定義からの派生情報とし、Player に新フィールドを足さない（現行の `AllowMajorViaMinor` の取扱いと同方針。保存・再演は定義とプレイ済み一覧から再導出できる）。
- 権限判定に使う情報（本人のプレイ済みカード・公開市場）は公開情報のみであり、観測（`Observation`）に非公開情報を混ぜない。相手の権限は行動者に効かない。
- 詳細生成ポリシー側は、解決関数（§4.2）を読んでスコープと解決後価格で候補を作る形に寄せ、2値固定の列挙（F6）を解消する。ここでは探索・評価の話はしない。

## 5. 未確定事項（人間判断が必要）

以下は本書で確定しない。根拠の強さは「仕様 JSON の記述」「本番コードの既存挙動」「リポジトリ外の公式典拠未確認」の3段階で相対評価する。

| ID | 論点 | 選択肢 | 根拠の強さ | 影響 |
|---|---|---|---|---|
| U1 | サプライボード下段の集合（D131 のスコープ） | (a) Joinery/Pottery/Basketry の3種（B007/D030 の現行固定） (b) 別の集合 | (a) は仕様・本番で一貫するが、コード自身が公式確認留保を明記。公式盤面未照合 | D131 の対象範囲。C027 の対象3種と同一集合になる点も含め、一致が偶然か設計かが未確認 |
| U2 | E091 の意味 | (a) Joinery を小進歩アクションで買う権限（D026 の単一種版） (b) Joinery を小進歩として建設（分類が変わる） (c) 小進歩プレイの代替 | 仕様の符号化とテスト期待値が (a)(b) 両方とも読み取れる。公式未確認 | 分類が変われば小進歩数を数える効果・得点分類に波及。決まるまで実装不可 |
| U3 | E109 の `cost` の意味 | (a) 印刷価格への置換（後に通常割引適用） (b) 印刷価格からの差引 (c) 割引を受けない固定価格 | 仕様が未例・未定義と明記。テストは3解釈を区別できない | E109 の支払い額。他割引保持時の価格が変わる |
| U4 | C027 の石割引の適用範囲 | (a) 対象3種を買うとき常に（仕様の `when_buying` 無条件形） (b) 小進歩経路で買うときのみ | 仕様形は (a)。公式未確認 | 大進歩スペース経由の購入価格。スコープ判定の置き場所が変わる |
| U5 | 読み替え権限の発動源 | (a) 盤面 MeetingPlace のみ（現行本番） (b) カード付与の小進歩アクションも含む | 本番は (a)。E024 の仕様備考は「付与されたとき」と書き、テストは盤面スペース形で、内部で不整合 | 付与アクション（PendingDecision 経路）の実装要否に直結 |
| U6 | イベント分類 | 読み替え購入を「大進歩を建設」「進歩アクション使用」「手札から出した進歩」のどれに数えるか | **2026-12-12 部分確定**（`docs/rule-decisions.md` の Issue #390 節）: 手札から出した進歩は「Major or Minor Improvement アクション」でのみ数え、読み替え購入（小進歩アクションでの大進歩建設）は含めない。Building a major improvement 自体を数える効果（E165 形）は未確定のまま | A109 の発火可否は確定（B075・C137・D117・D118・E165 は各カードの残論点） |
| U7 | 同一行動での自己有効化 | 小進歩カード自身（C027/D026/E024）を出したその配置で大進歩も買えるか | 構造上は不可（1配置1詳細）。規則としての可否は未確認 | 不可なら現行設計のまま。可能なら詳細の新形が要る |
| U8 | 大進歩の前提条件・かまど交換 | 前提条件の有無（現行エンジンには無い）。Fireplace→Hearth 交換が読み替え `any`（E024）で許されるか（現行本番は自動交換で可） | 前提条件はリポジトリ内証拠なし。交換は本番挙動のみ | `buy_improvement` 共通化の範囲。免除語彙を置くか否か |
| U9 | 即時パン焼きの詳細形 | 読み替え購入でも配分付き詳細（`BuyDetailed`）を受け付けるか | 本番は MeetingPlace で不可（F3）。Stone Oven 等で意味を持つ | UI/API の詳細形の統一範囲 |
| U10 | D131 のプレイヤー数適格 | 仕様の 2人 `no` をプール登録規則に反映するか | 仕様 `bga.eligibility` のみ。公式未確認 | 登録関数の人数別出し分け |
| U11 | 改善名の正規綴り | `basketry` と `basketmakers_workshop` のどちらを正規とするか | 既存は後者が4件・前者が1件（E109）。エンジン変種名は Basketry | 仕様の表記統一作業の範囲。写像表で吸収する範囲 |
| U12 | 複数権限の価格重畳 | 割引の累積、上書きの競合時の扱い | 先行例なし（C027割引＋E109上書きの同居など） | 価格合成の定義（§4.3）の確定 |

## 6. 優先度別次アクション（後続 PR の提案）

### P0 — 人間判断・公式照合（実装の前提）

1. U1（下段集合）を公式盤面で確認し、`src/cards/mod.rs` の留保コメントの扱いを決める。
2. U2（E091 の意味）を公式／BGA 実装の一次確認で確定する。符号化を `allow_major_via_minor` へ寄せてよいか、別分類が要るかを決める。
3. U4・U5・U6 をカード単位で確認する（C027 割引の範囲、付与アクションへの適用、イベント分類）。各判断は対象カードの仕様 `unresolved_fields` に転記する。

### P1 — 仕様の正規化（`data/` 側、別 PR）

4. C027：`buy_major_via_minor_action` を `allow_major_via_minor` に統一し、石割引は独立効果として残す（U4 の決定を条件付きで明記）。
5. E109：`cost` を `cost_mode` 形へ移し、U3 の決定をパラメータ名に表す。収穫交換側の未確定は切り離して残す。
6. D131：自由文を `on_play`（石獲得）と読み替え権限（領域スコープ）に分割し、テスト契約を「対象の可否・不可対象・2人適格」を検証する形に作り直す（U1・U10 の決定後）。
7. E091：U2 の決定後に符号化を書き直す（権限形か別形か）。現行の条件形のまま実装しない。
8. 改善名の正規綴りを U11 で決め、写像表を用意する。E161 は読み替え部分が既に正規形のため、プライベートスペース側の解決までカードは停止する旨を仕様側に明記する。

### P1 — エンジン汎用化（`src/` 側、別 PR）

9. §4.2 案B（新変種＋単一解決関数）、§4.3 の価格合成（U3・U12 の決定後）、下段集合の単一定数化（U1 後）。
10. MeetingPlace でも `BuyDetailed` / `BuyWithMode` を受け付けるよう購入詳細を統一する（F3、U9）。
11. `detail_hints(MeetingPlace)` が読み替え可能な大進歩を挙げる（F1）。ブラウザ UI の MeetingPlace エディタに購入選択を追加する（F2）。
12. テスト：対象リスト／`any`／領域の許可・拒否、権限なし（手札のみ・相手の権限・対象外大進歩）の拒否、割引・上書き価格（各解釈の固定）、支払い不足時の状態不変、権限ありでの小進歩プレイ継続可、市場に無い大進歩の拒否、保存復元・再演での権限再導出。既存 `tests/d026_e024_major_via_minor.rs` を土台に拡張する。

### P2 — 接続面と文書

13. 詳細生成ポリシーを解決関数駆動に寄せ、解決後価格で `affordable` を判定する（F6。探索・評価の変更はしない）。
14. U6 の Building-a-major 側（大進歩を建設したイベントの述語）の決定後、購入後イベントの発火点を設計する（E165 形）。A109 形の分類は 2026-12-12 に確定済みで、残るのは `src/engine.rs` のフラグ修正（`docs/rule-decisions.md` Issue #390 節の「後続の作業」）。
15. `docs/bga-card-effect-vocabulary.md` に `cost_mode`・領域スコープ・改善名写像を追記し、C027 の別名を廃止として記録する（本書では行わない）。

## 7. 本書 PR の検証

- 変更は本ファイルのみ（`git status` でコード・`data/` の変更なしを確認する）。
- Python ゲート3本（ローカルでは `python3` エイリアスが無効なホストのため同等コマンドを `python` 3.12.10 で実行）：

| ゲート | 結果 |
|---|---|
| `validate_bga_card_specs.py` | `errors: []`（エラー0件） |
| `card_verification_blockers.py` | `problems: []`（エラー0件） |
| `validate_card_catalog.py --report /tmp/catalog-report.json` | `errors: []` / `error_count: 0` |

- 数値の出典：仕様840件の走査、核心7件・隣接の分類は §0 の手順で再現可能。本番実装の有無は `src/cards/*.rs` 本番コードの実測による（台帳の `implementation_status` は不使用。§2.2 の巻き戻り実証を参照）。

## 8. 参照（リポジトリ内）

- `AGENTS.md`、`docs/design.md`（基本方針：合法性はエンジン、詳細はポリシー分離）
- `docs/bga-card-effect-vocabulary.md`（仕様語彙の正本。`allow_major_via_minor` は :80、`major_improvement_bottom_row` は :109）
- `docs/legal-detail-api.md`（ヒントと合法性の契約）
- 核心仕様：`data/bga-card-specs/{C027,D026,E024,E109,E161,E091,D131}.json`、テスト契約：`data/bga-card-tests/{同ID}.json`
- 本番配線：`src/cards/mod.rs`（:1437-1444, :2436付近, :2844, :3762）、`src/cards/presets.rs`（:2767-2821）、`src/registry.rs`（:1182）、`src/engine.rs`（:450-465, :769-795, :1509-1511, :2714-2910, :3315-3345, :3906-4010）、`src/policy.rs`（:1162-1226）、`src/card_events.rs`（:6724-6755）、`web/index.html`（:907, :928）、`tests/d026_e024_major_via_minor.rs`
