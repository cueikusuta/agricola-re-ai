# 語彙設計：仮想アクションスペース（カード上アクションスペース）

カード自体が「所有者だけが使えるアクションスペース」「全員が使えるアクションスペース」
「条件を満たしたときだけ現れる中間スペース」「人数条件で既存スペースの分身になるカード」
になる効果を、カード仕様 JSON（`data/bga-card-specs/<ID>.json`）、効果語彙
（`docs/bga-card-effect-vocabulary.md`）、Rust エンジン（`src/model.rs` / `src/validation.rs` /
`src/engine.rs` / `src/cards/`）で一貫して表現するための設計書。本書は調査と設計のみで、
ソースコード・`data/`・語彙正本の変更は含まない（語彙正本への反映は別 PR）。

## 1. 対象範囲・基準コミット・実測方法

- 基準コミット: `main` = `2cd95f770532cf68e980952d6d011074650e87f3`
  （2026-12-10、Merge pull request #636）。本書の数値・行番号はすべてこのコミットで実測。
- 対象テーマ: カード起因の仮想アクションスペース（所有者専用／全員用／条件付き中間スペース）と、
  これに隣接する「占有例外・配置例外」効果。対戦 AI の設計・改善は対象外。
- 実測方法（再現手順は付録 A）:
  1. 全 840 件の `data/bga-card-specs/*.json` を走査し、`operation: grant_action`、
     `operation: other` の `kind` に `space` を含むもの、`space` / `spaces` パラメータ値、
     `action space` / `counts as` 等の語を含む備考を抽出した。
  2. `data/bga-card-base-ledger.csv` は ID・名前・要約欄の照合にのみ使い、
     `implementation_status` 列は使わない（巻き戻っているため AGENTS.md / 依頼文の指示どおり）。
  3. 「実装済み」判定は Rust 本番コードのみで行った。`src/cards/*.rs` / `src/registry.rs` /
     `src/engine.rs` / `src/model.rs` で対象 ID の文字列検索をし、ヒットが
     `#[cfg(test)]` モジュール外で、かつ既定レジストリ（`src/registry.rs` の
     `build_default_registry` :1128 の収集列）経由で登録されるものだけを「本番実装」とした。
  4. 一次資料はリポジトリ内の仕様 JSON の `review.notes` と台帳要約欄までとし、
     公式 PDF・カード画像・原文データは取り込まない。効果の記述はすべて自分の言葉による要約。

## 2. サマリー

| 分類 | 内容 | 件数 | Rust 本番実装 | 仕様 JSON 状態 |
|---|---|---:|---:|---|
| P 所有者専用カードスペース | カード自体が所有者だけの労働配置先 | 4 | 0 | 全件 `needs_resolution`（うち `effects: null` 1 件） |
| S 全員用カードスペース | 他プレイヤーも所有者のカードを労働配置先にできる | 3 | 0 | `needs_resolution` 2 件、`bga_checked` だが付与ステップなし 1 件 |
| I 条件付き中間スペース | 既存スペースの占有状態で解放される追加スペース | 1 | 0 | `bga_checked` だが台帳要約と矛盾する別機構で符号化されている（要修正） |
| C 人数条件の分身スペース | 人数により既存スペースとして振る舞うカード | 1 | 0 | `bga_checked`、ただし自己言及トリガーの扱いが未定義 |
| **コア計** | | **9** | **0** | |
| O 占有例外（隣接） | 占有済み既存スペースへの条件付き相乗り | 5 | 3（A025 / A026 / B151） | 残り 2 件は未実装 |
| T 複数スペース／再配置（隣接） | 1 人で複数スペース、他人のスペース再利用、配置時点の例外 | 12 | 0 | 混合 |
| **全対象計** | | **26** | **3** | |

除外した隣接母数（本書の対象外。付録 B）: 配置を伴わない追加アクション付与
（`grant_action` を steps に持つ仕様 60 件）、ラウンドスペースへの配送予約
（`place_on_round_spaces` 45 件）、カード上蓄積（労働配置なし）、カード自体を畑と数える効果。

結論を先に言うと、現行エンジンは「閉じた `Space` 列挙型（32 変種）」を前提にすべての
合法性判定を組んでおり、カード起因のスペースは ID 空間そのものが存在しない。コア 9 件は
仕様側でも符号化が 4 通りに割れ（付与 kind 2 種、`this_card` 言及のみ、効果なし、
人数条件の備考のみ）、2 件は `effects: null` のままである。実装済みは占有例外 3 件のみで、
それらは `PassiveRule` 列挙型への変種追加＋エンジン側ゲートという別様式で入っている。
本書はコア 9 件を「`Space` への単体変種追加＋定義駆動のアクセス判定」で統一する案を推奨し、
語彙側は `grant_virtual_action_space` への一本化を提案する（第 7・8 節）。

## 3. 分類の定義

- **コア（スペース生成・変形）**: 効果が「そのラウンドの労働フェイズにおける配置先の集合・
  身分・帰属」を変えるもの。配置は通常の労働者配置（ターン消費＋占有記録）を経る。
- **隣接 O（占有例外）**: スペース自体は既存のまま、占有済みでも入れる例外。
  実質「既存スペース上の第二の仮想スロット」。
- **隣接 T（配置経済の例外）**: 1 人の人物で複数スペースを使う、他人の使ったスペースを
  再利用する、配置時点・配置回数を例外扱いにする。スペース集合は変えない。
- **対象外**: 配置なしの追加アクション付与（`grant_action`）、ラウンド開始時の配送・予約
  アクション（`place_on_round_spaces` / `RoundSpaceAction`）、カード上への資源蓄積、
  占有状態を読むだけの条件付きゲイン（配置可否を変えないもの）。

## 4. 現行エンジンの表現力（実測）

### 4.1 スペースの型と合法性チェーン

- `Space` は単位変種だけの閉じた列挙型 32 件（`src/model.rs:836`）。
  基本 9（`BASE`、`src/model.rs:891`）＋ラウンドカード 14＋追加スペース 4 択
  （`Copse` / `ResourceMarket` / `AnimalMarket` / `ModestFamilyGrowth`）＋3〜4 人用
  （`Grove` / `Hollow` / `TravelingPlayers`）＋`Lessons` / `ExtraLessons`。
  占有・累積はすべて `Space` キー（`used` `src/model.rs:989`、`space_occupants` :996、
  `space_occupant_owner` :1013、`accumulations` / `animal_accumulations`）。
- 配置アクションは `Action { space: Space, detail: Detail }`（`src/engine.rs:481`）。
  `Detail`（:391）と自由アクション `FreeAction`（:506）は閉じた列挙型で、
  カードスペース用の変種はない。
- 利用可能スペースは人数・公開ラウンド・追加スペース設定・カードセット有効性だけで決まる:
  `PublicState::available_spaces`（`src/model.rs:1176`）、エンジン側 `space_pool`
  （`src/engine.rs:944`）と `available_spaces_for_resume`（:977）。「出したカード」を
  読む経路は存在しない。
- 同じ判定が最低 6 箇所に複製されている: 列挙（`legal_spaces` `src/engine.rs:992`）、
  apply ゲート（:1645）、`preview_harvest`（:1976）、resume 再検査
  （`src/model.rs:2289` / :2382 付近）、完全検証（`src/model.rs:2057` / :3568）、
  増分検証（`src/validation.rs:258`）。占有例外はこの全箇所に
  `passive_shared_space_allowed`（`src/engine.rs:1268`）の分岐を差し込む様式で実装済み。
- 実行本体は `match space` の網羅マッチ（`src/engine.rs:2696`）。
  `Space::` 参照は全 `.rs` で 853 件。新しい `Space` 変種を足すとコンパイラが網羅漏れを
  検出できる反面、実行分岐はスペースごとに書く必要がある。
- ラウンド開始時の累積種まき（`src/model.rs:1879` 付近）と占有リセット（:1855〜1866）は
  スペース集合を再構成する。累積を持つ仮想スペースを作る場合はここも対象になる。
- 状態ハッシュは v5 固定のミラー型（`PublicStateHashMaterialV5`、`src/model.rs:1096` 付近）
  で、既存変種のシリアライズを変えない限り旧セーブ・旧フィクスチャのハッシュは不変。
  新変種名は snake_case で追加され、使わないゲームのバイト列には現れない。

### 4.2 既存の先例（再利用できる部品）

| 部品 | 場所 | 仮想スペースへの転用の可否 |
|---|---|---|
| 占有例外ゲート `passive_shared_space_allowed` + `PassiveRule` 3 変種 | `src/engine.rs:1268`、`src/cards/mod.rs:1428`（全 16 変種） | 占有例外の様式としては完成形。ただしカードスペース生成には不向き（第 8.3 節） |
| ラウンドスペース予約 `RoundSpaceAction` / `RoundSpaceGrantedAction` | `src/model.rs:362` / :377、予約 API :506 | 「カードが出した未来アクションの型付きペイロード」の先例。ペイロード語彙（建設・選択等）は流用可能 |
| カード上蓄積 `card_accumulations` | `src/model.rs:1045`（検証 :2105） | 所有者×カード ID のキー付き状態の先例。ただし本番の書き手は無くテストのみが構築する（検証パターン自体は流用可能） |
| 使用回数台帳 `card_uses` / `card_uses_game` | `src/model.rs:1032` / :1037 | C104 の「N 回目の使用」テーブルや頻度制限にそのまま使える |
| 選択決定 `PendingKind::ChooseGain` | `src/pending.rs:128` | D023 の後半「1 つ選んで得る」等の選択解決に使える |
| `commit_worker_placement` | `src/engine.rs:1245` | `Space` 汎用なので占有記録はそのまま転用可能 |
| 観測へのスペース列挙 | `src/web.rs:173` / :226、`src/api.rs:97` | `Vec<Space>` 汎用。新変種はラベル付けだけ追加すれば UI/API も追随する |

### 4.3 語彙側の現状

- `docs/bga-card-effect-vocabulary.md` に仮想スペース用の語彙は無い。
  `ignore_occupation`（:66）と `use_two_spaces_one_person`（:90）、`grant_action`（:56）と
  `count_as_field`（:76、`operation: other` の kind）だけが既存の隣接語彙である。
- スキーマ（`schemas/bga-card-spec.schema.json`）は `operation` を enum で固定するが、
  `other.kind` と predicate / trigger は自由文字列。したがって新 kind はスキーマ変更なしで
  書けるが、正本は語彙文書側にあるため、ここに追記しない限り綴りが割れる。
- 仕様 JSON 側の実使用は次節の一覧のとおり 4 通りに割れている。

## 5. 全対象詳細一覧

凡例: Rust 列 = 本番コード実測（実装 / 未実装）。
仕様列 = `review.status` は参考情報であり実装判定には使わない。

### 5.1 コア P（所有者専用カードスペース）4 件

| ID | カード | 仕様の符号化 | Rust | 問題点 |
|---|---|---|---|---|
| D023 | 開拓者の魂 (Pioneering Spirit) | `effects: null`、`needs_resolution`。備考のみ: 所有者だけのスペース、ラウンドで内容が変わる | 未実装（`src/` に ID なし） | ペイロードの型・期間外の扱い・持続性が未定義（U1） |
| C104 | コレクター (Collector) | `grant_private_action_space`（暫定 kind、`space: collector`）。使用回数で内容が変わる表 | 未実装 | kind 自体が暫定。5 回目以降が未定義（U2） |
| E161 | パン職人の長老 (Elder Baker) | `grant_private_action_space`（暫定 kind、`space: elder_baker`） | 未実装 | 最も単純な形だが eligibility が仕様上 `unknown`（U3） |
| D127 | 稼ぎ頭 (Hardworking Man) | `trigger: ongoing` の自由文 params（kind なし） | 未実装 | 条件（部屋数の比較）と複合ペイロードの両方が未定義（U4） |

### 5.2 コア S（全員用カードスペース）3 件

| ID | カード | 仕様の符号化 | Rust | 問題点 |
|---|---|---|---|---|
| A039 | 礼拝所 (Chapel) | 付与ステップなし。トリガ条件 `worker_space_used {space: "this_card"}` + `other_player_only` のみ | 未実装 | 「スペースを作る」宣言が無く、S 帯の他 2 件と符号化様式が違う（U5） |
| B042 | 森の宿屋 (Forest Inn) | `grant_public_action_space`（暫定 kind）+ `space_is {space: "forest_inn"}`。使用者が所有者に食料 1 を払う交換 | 未実装 | 交換量の解釈（人数表 vs 3 択）も暫定と明記（U6） |
| D051 | アーチ道 (Archway) | `effects: null`、`needs_resolution`。備考は途中で切れている | 未実装 | `post_play.destination` が `left_neighbor_hand` で備考と矛盾。持続性も未確定（U7） |

### 5.3 コア I / C（条件付き中間・人数分身）2 件

| ID | カード | 仕様の符号化 | Rust | 問題点 |
|---|---|---|---|---|
| A162 | 森の監督者 (Forest Tallyman) | `combine_reed_bank_and_clay_pit`（2 スペース融合）+ `combined_reed_clay` | 未実装 | **台帳要約（`data/bga-card-base-ledger.csv:163`）と矛盾**: 台帳側は「森林と粘土坑の両方が占有されていれば中間が使える」とあり、融合ではない。仕様の符号化が誤っている可能性が高い（U8） |
| C039 | アトリエボート (Studio Boat) | 備考のみ: 1〜3 人戦では「小劇場」として数える。トリガは `accumulation_space_used {name: "小劇場"}` | 未実装 | 身分の同一性（`TravelingPlayers` と同一か別個か）、自己ボーナスの再帰、1 人戦の扱いが未定義（U9）。エンジン側は 2〜4 人以外を弾くため実質 2〜3 人問題 |

### 5.4 隣接 O（占有例外）5 件

| ID | カード | 仕様の符号化 | Rust | 備考 |
|---|---|---|---|---|
| A025 | Bassinet | `use_first_space_of_work_phase`（語彙未登録の kind） | **実装済み**（`PassiveRule::BassinetFirstOccupied`、`src/cards/presets.rs:2291`、既定レジストリ登録） | 対象は「最初に使われた累積でないスペース・占有者 1 人・他プレイヤー」 |
| A026 | Sleeping Corner | `ignore_occupation {space: "wish_for_children"}` | **実装済み**（`PassiveRule::SleepingCornerWishForChildren`、`src/cards/presets.rs:2299`） | 対象は `FamilyGrowthWithRoom`（基本）と `FamilyGrowthNoRoom`（急ぎ、ラウンド12–13）の2スペース。`ModestFamilyGrowth`（追加スペース）は仕様備考のとおり除外 |
| B151 | Little Peasant | `ignore_occupation {except_space: "meeting_place"}` | **実装済み**（`PassiveRule::IgnoreOccupationExceptMeetingPlace`、`src/cards/band_b.rs:435` の定義がレジストリ登録側） | 4 人戦のみ。注意: 同ファイル :745 に「未実装フォローアップ」扱いの重複定義があるが、そちらの関数は登録経路が無い休眠コード（U10） |
| A028 | Forest School | `ignore_occupation {space: "lessons"}` | 未実装 | `bga_checked` だが Rust に ID が無い。Lessons を常に空き扱い |
| C129 | Second Spouse | `use_action_space_even_if_occupied {space: "urgent_child_wish", rounds: [12,13]}` | 未実装 | `urgent_child_wish` に相当する `Space` 変種がエンジンに無い。スペース同定から未確定（U11） |

### 5.5 隣接 T（複数スペース／再配置）12 件

| ID | カード | 仕様の符号化 | Rust | 備考 |
|---|---|---|---|---|
| C023 | Job Contract | `use_two_spaces_one_person`（語彙登録済み :90） | 未実装 | 両方未占有が条件。語彙はあるがエンジン未実装 |
| A129 | Swagman | `use_other_space_with_same_person {even_occupied: true}` | 未実装 | Farm Expansion / Grain Seeds の対 |
| B130 | Full Peasant | 同 kind、`even_occupied: false` + 食料コスト | 未実装 | Grain Utilization / Fencing の対 |
| A130 | Mummy's Boy | `reuse_second_person_space` | 未実装 | 2 人目の人物のスペースを後の人物が再使用 |
| C150 | Parrot Breeder | `reuse_neighbor_used_space` | 未実装 | 右隣が直前に使ったスペースを再利用（前置きとして穀物 1 の支払いあり） |
| E129 | Imitator | `use_action_space {ignore_occupancy: true}` | 未実装 | 1〜9 ラウンドの非累積スペース全般が対象（範囲未確定） |
| D151 | Spin Doctor | kind なし `other`（自由文） | 未実装 | 小劇場使用後に任意スペースへ即時追加配置できる |
| C125 | Nightworker | `place_worker_on_accumulation_space` | 未実装 | 労働フェイズ開始前の例外配置 |
| E003 | Tea Time | `return_person_from_space` | 未実装 | Grain Utilization の人物を戻して同ラウンド再配置可 |
| E010 | Straw Hat | `move_person_to_unoccupied_space_and_act` | 未実装 | 労働フェイズ終了後に人物を移して行動 |
| C003 | Carriage Trip | `place_unplaced_person` | 未実装 | 未配置人物の即時配置窓 |
| C093 | Inner Districts Director | `place_unplaced_person` ほか | 未実装 | 森林／粘土坑使用後の即時配置窓 |

## 6. コア 9 件の個別分析

### D023 開拓者の魂（P1）

- 現状: `effects: null` + `needs_resolution` 3 件。備考によれば所有者専用スペースで、
  前半ラウンド帯では改築系アクション、後半ラウンド帯では 3 択からの獲得、という
  ラウンド依存ペイロード。テスト ID `D023-rounds3to5` / `D023-rounds6to8` は用意済み。
- 設計上の要点: 「スペースは 1 つだがペイロードがラウンドで切替わる」タイプ。
  `RoundSpaceAction` の「予約時に型付きペイロード固定」様式とは逆で、実行時ラウンドで
  分岐する。改築の委譲は既存の改築実行分岐（`Space::HouseRedevelopment` 等、
  `src/engine.rs:2696` の match）と詳細型 `Detail::Renovate*` を再利用できる。
  3 択獲得は `PendingKind::ChooseGain` で解決可能。
- 未確定: 帯域外ラウンド（1〜2、9〜14）での可不可、スペースの持続（永続か帯域限定か）、
  改築委譲時に通常の改築スペースの公開状態に依存するか（U1）。

### C104 コレクター（P2）

- 現状: 暫定 kind `grant_private_action_space` に `owner_only: true` と
  `space: "collector"` を持たせた符号化。使用のたびに所有者へ不利益マーカー 1 と、
  使用回数表（1〜4 回目で 6/7/8/9 個、互いに異なる種類）を与える。
- 要点: kind に `owner_only` フラグを持たせた唯一の仕様で、第 7 節の統一語彙の雛形になる。
  回数表は `card_uses_game` 台帳（`src/model.rs:1037`）で表現可能。「異なる種類であること」
  は品物の種類集合の選択であり、選択決定チャネルが要る。
- 未確定: 5 回目以降、マーカー獲得の符号化先例の不在（U2）。

### E161 パン職人の長老（P3）・D127 稼ぎ頭（P4）

- E161 は「所有者専用、使用で穀物 3」という最小形で、実装の足場確認に最適。
  ただし eligibility が 2/3/4 人すべて `unknown`（U3）。
- D127 は「条件を満たすときだけ使える所有者専用スペース」＋ペイロードが
  日雇い相当所作・部屋建設・大進歩購入の 3 複合。仕様は `ongoing` トリガの自由文で、
  kind すら無い。条件側（全員より部屋が多い）の述語と、複合ペイロード時の
  トリガ連鎖の抑止（日雇い連鎖を起こさない旨が備考にある）が共に未定義（U4）。

### A039 礼拝所（S1）・B042 森の宿屋（S2）・D051 アーチ道（S3）

- 公開スペースの符号化は 3 件 3 様式: A039 は付与宣言なしのトリガのみ、B042 は
  `grant_public_action_space` + `space_is`、D051 は効果なし。統一が最優先の対象。
- 共通の構造:「使用者は利益を得るが、所有者でない場合は所有者へ手数料を払う」型が
  A039（穀物 1）・B042（食料 1）で共通し、使えるのは全員。D051 は手数料の記載なし。
  → 語彙に `fee_to_owner` パラメータを置く根拠（第 7 節）。
- D051 は `post_play.destination: left_neighbor_hand` という他カードと同型の指定があり、
  備考の「全員用スペース」と両立する読みが取れない。備考自体も文の途中で切れているため、
  一次資料での再確認が前提（U7）。

### A162 森の監督者（I1）— 仕様と台帳の矛盾

- 仕様 JSON は「森林と粘土坑が 1 つの結合スペースになり 2 材＋3 材が得られる」と
  符号化する（`combine_reed_bank_and_clay_pit` / `combined_reed_clay`）。
- 一方、台帳要約（`data/bga-card-base-ledger.csv:163`）と本テーマの依頼文の例示は
  「両スペースが共に占有されたときに限り、その中間を（いつでも）使える」という
  条件付き中間スペースであり、機構がまったく別物である。獲得量（粘土 2・木材 3）は
  両者で一致するが、これは結合後の累積合算と読むこともでき、量だけでは決められない。
- 影響: 結合読みならエンジンは 2 スペースの同一視（占有・累積の統合）が必要で、
  中間読みなら新スペース 1 件＋占有条件ゲートで済む。依頼文の例示の言い回しと
  台帳の「スペースとして使える」「中間」という語は中間読みを支持するが、
  公式ルール／BGA Wiki 一次確認なしに仕様を書き換えてはならない。第 10 節 U8 に、
  確認が済むまで実装禁止であることを明記する。

### C039 アトリエボート（C1）

- 仕様備考: 人数条件で「小劇場」とみなす（漁と同じ効果）。ボーナスは
  小劇場使用のたびに 1 点。
- エンジン側の実態: `Space::TravelingPlayers` は 4 人戦の通常スペースで
  （`src/model.rs:910` の `regular_for`）、累積は食料 1（`accumulation` :947）で
  `Fishing` と量は同じ。つまり「効果が同じ」は量の一致を指すと読めるが、
  身分としては別スペースである。
- 問題は 3 つ: (1) 2〜3 人戦でこのカードが作るのは「全員用の小劇場」か
  「所有者だけの分身」か。 (2) 分身として使ったときに自身のボーナス条件
  （小劇場の使用）に自己一致で発火するか。 (3) 別スペース名の揺れ:
  仕様群では `traveling_players`（A155 等）、`small_theater`（B155 / E166 / D151）、
  日本語名直書き（C039）が混在し、E166 の備考自身が同一性を未確認としている（U9）。

## 7. 語彙設計案（仕様 JSON 側の提案）

第 8 節の Rust 案と対になる語彙を提案する。`docs/bga-card-effect-vocabulary.md` への
追記は別 PR とし、本書では案の提示に留める。

### 7.1 統一方針: `grant_virtual_action_space` 1 kind

既存の暫定 kind 2 種（`grant_private_action_space` / `grant_public_action_space`）と
A039 の「宣言なし」様式を 1 kind に統合する。

| params | 型 | 意味 |
|---|---|---|
| `space_id` | string | 仮想スペースの安定 ID（7.3 の命名規則）。`this_card` のような相対表現は禁止 |
| `access` | `"owner_only"` \| `"all_players"` | 配置できる主体。所有者は常時含むかは `access` の値で決める |
| `fee_to_owner` | `{good, amount}`（任意） | 所有者以外が使うときの手数料（A039 / B042 型） |
| `payload` | object（任意） | 使用時の基本所作。`gain_resource` 等の既存 operation の steps としてではなく、スペース定義側に「委譲先アクション」または「固定報酬」を書く（7.2） |
| `rounds` | `{min, max}`（任意） | スペースが有効なラウンド帯。D023 型の切替は payload 側の表で持つ |
| `activation` | predicate 配列（任意） | 有効化条件。A162 型の中間スペースや D127 型の条件付き使用 |

- 使用時の報酬・支払いは現行様式どおり `after_worker_space` + `worker_space_used
  {space: <space_id>}` で書く（ペイロード表を持つ D023 / C104 の使用回数連動だけは
  7.2 の拡張で表す）。これにより実行側の発火様式が既存の後処理スキャンと揃う。
- `frequency` / `duration` は既存の `every_use` / `permanent` をそのまま使う。
- `snapshot` は占有条件判定（A162）のため `live_state` を基本とする。

### 7.2 ペイロードと数量の拡張

| 対象 | 提案 |
|---|---|
| D023 のラウンド帯切替 | payload を `round_table`: ラウンド帯 → 委譲アクション（`renovate`）/ 選択獲得（`choice` + `options`）の表で持つ |
| D127 の複合ペイロード | `grant_action` の `action` に複数所作の列挙と `suppress_triggers`（日雇い連鎖の抑止）を追加する案。ただし所作の同時解決順序は U4 の決定後 |
| C104 の使用回数表 | 数量式に `custom ["card_use_count", card_id, scope]` を追加（`card_uses_game` 台帳に対応）。「異なる種類」選択は既存 `choice` kind + `distinct_types: true` |
| 全員用スペースの手数料 | `fee_to_owner`（7.1）。支払い不能時の扱い（使用不可か、代替か）はスペースごとに明記する |

### 7.3 スペース ID の命名規則と別名表

- 規則: 英小文字 snake_case。出典はカード ID ではなく機能名（既存の `forest` /
  `traveling_players` 等の盤面名と同列）。カード由来であることは定義側の
  `source_card` で表し、ID に焼き込まない。
- 別名の正規化（仕様群の実使用から）:

| 現行表記 | 正 | 出典 |
|---|---|---|
| `small_theater` / 日本語名直書き | `traveling_players` | B155 / E166 / D151 / C039。ただし同一性は E166 備考で未確認（U9） |
| `this_card` | 当該カードの `space_id` | A039 |
| `combined_reed_clay` | （A162 の中間読みが確定すれば）新 ID。融合読みなら廃止 | A162（U8） |
| `urgent_child_wish` / `wish_for_children` | 対象スペースの同定が先（U11） | C129 / A026 系 |

### 7.4 新述語案

| predicate | params | 用途 |
|---|---|---|
| `both_spaces_occupied` | `spaces: [forest, clay_pit]` | A162 中間スペースの解放条件（占有＝そのラウンドに人物が置かれたこと） |
| `all_other_players_more_rooms` | なし | D127 の使用条件（所有者より他全員が多い） |
| `player_count_in` | `values` | C039 型の人数条件（既存の人数表と併せて） |

## 8. Rust 実装設計案

### 8.1 選択肢

| 案 | 概要 | 長所 | 短所 |
|---|---|---|---|
| **A（推奨）`Space` 単体変種の追加** | 仮想スペースごとに `Space` 変種を 1 つ足す（例: `Chapel`、`ForestInn`、中間スペース等）。カードは既に全ゲームで 1 枚しか存在せず、所有者は `played_cards` から引けるため、インスタンスを区別する追加情報は不要 | 現行の型・占有台帳・検証・ハッシュ・列挙のすべてがそのまま転用できる。新変種は「使わないゲームのバイト列に現れない」ため v5 ハッシュ互換が維持される。網羅マッチがコンパイラに漏れを出させる | 仮想スペースのたびにenum と実行分岐が増える（盤面スペース 32 件と同型の運用） |
| B `SpaceRef`（盤面／カードの二層キー） | `Action.space` と台帳キーを `Board(Space)` / `Card{owner, card_id}` の和型にする | 将来のカード増設に強い | `Space` の `Copy` 性を失う案は 853 箇所の `Space::` 参照とシリアライズ互換（v5 バイト列の維持）に広く波及する。規模に対して過剰 |
| C 既存スペース＋`Detail::OnCard` | 委譲先スペースの上にカード所有の詳細を載せる | 変更が最小 | 委譲先が既に占有済みの場合の二重身分（占有台帳の競合）を解消できない。公開スペース・中間スペース・ラウンド帯限定ペイロードを表現できない。D023 の改築委譲ですら「改築スペースが公開されていないラウンドでも使えるか」が本質的なのに潰れてしまう |

推奨は A。とくに「ペイロード付き変種」は不採用と明記する: `Space` は
 `BTreeMap<Space, _>` のキーであり（`space_occupants` 等）、ペイロード変種の既定
 シリアライズはオブジェクト形になるため JSON マップキーとして保存できなくなる
 （`String` ペイロードは `Copy` も壊す）。単体変種を列挙末尾（`TravelingPlayers` の後）
 に追加する様式なら、既存変種の文字列と順序が不変で v5 ハッシュも保たれる。
対象の仮想スペースは印刷された有限集合（コア 8 身分。C039 は
`TravelingPlayers` への別名化で新変種が要らない可能性があるが、身分の決定は U9 後）であり、
盤面スペースと同じ「単体変種」様式が一貫している。

### 8.2 案 A の設計骨子

1. `Space` に変種を追加し、`accumulation()` は既定で `None`、将来の累積型が
   出現したら時だけ値を返す。
2. スペースの存在条件は定義からライブに読む（状態フィールドを増やさない）。
   `CardEffect` に `VirtualSpace { space, access, fee_to_owner }` 様式の変種を置き、
   `space_pool` 相当の列挙が「このカードを出しているプレイヤーがいるか」を
   `played_cards` + 定義から判定する。B151 の「定義をライブに読む」先例と同型。
3. アクセス判定は 1 箇所に集約する。新設の
   `virtual_space_accessible(state, player, space)` を、列挙（`legal_spaces`）・
   apply ゲート・`preview_harvest`・resume 再検査・完全検証・増分検証の全箇所から呼ぶ。
   占有例外の `passive_shared_space_allowed`（`src/engine.rs:1268`）と同型の
   「単一ゲートを全経路で共有する」様式を踏襲する。
4. 占有記録は既存の `commit_worker_placement`（`src/engine.rs:1245`）をそのまま使う。ただし同関数は非累積スペースを無条件に A025 の「最初に使われたスペース」記録へ残すため、仮想スペースがその記録を汚染しないよう除外要否を決めること。同じく B151 の共有ゲート分岐は「会議場所以外すべて」を許可するため、仮想スペースを共有対象から外す明示判定が要る。
   なお `Space` 変種の追加は `policy.rs` / `evaluation.rs` の網羅マッチもコンパイル時に強制する（AI の扱い自体は本書の範囲外だが、少なくとも「実行可能だが候補から外れる」等の扱いを明示すること）。
   公開スペースでは「使用したラウンドの占有」は盤面スペースと同列に 1 回までとする
   （手数料を払う側も 1 人まで。複数人の同時使用可否は各カードの決定事項として仕様に残す）。
5. 実行は `match space`（`src/engine.rs:2696`）への変種別分岐の追加。委譲型
   （D023 の改築）は既存分岐の詳細処理を内部関数として切り出して再利用する。
6. 使用回数・帯域判定は既存台帳（`card_uses` / `card_uses_game`）で読み、
   新規の状態フィールドは原則として追加しない。追加する場合も
   `serde(default) + skip_serializing_if` 様式（PR #327 先例）で旧セーブ互換を保つ。

### 8.3 占有例外（O 帯）との役割分担

- O 帯の 3 実装（A025 / A026 / B151）は「既存スペースへの相乗り」であり、案 A の
  新スペースとは機構が別物として存続させる。`PassiveRule` は占有例外専用とし、
  新規カードスペースをここに足さない（変種が「報酬付きスペース」まで飲込むと
  ゲートの意味が崩れる）。
- A028 / C129 の未実装 2 件も同じ O 様式で入れられるが、C129 は対象スペースの
  同定（U11）が先であり、A028 は理由なく未実装のままであることの確認が先。

### 8.4 変更箇所チェックリスト（案 A）

| 箇所 | 内容 |
|---|---|
| `src/model.rs` `Space` enum / `accumulation` | 変種追加、累積の有無 |
| `src/model.rs` `available_spaces`（:1176）/ 完全検証（:2057） / `validate_search_public`（:3554 付近、可用性集合を複製している） | 定義駆動の存在条件を引数に取る形へ。`available_spaces` は現行シグネチャがプレイヤー非依存のため、所有者判定をどこに置くかの決定が要る（検証側だけの三箇所すべてに同じ判定を入れる） |
| `src/model.rs` `start_round`（:1844） | 累積型を持つ場合のみ種まき対象に追加。通常型は無変更 |
| `src/engine.rs` `space_pool`（:944）/ `legal_spaces`（:992） | 定義駆動の追加とアクセス判定 |
| `src/engine.rs` apply ゲート（:1645）/ `preview_harvest`（:1976） | `virtual_space_accessible` の共有 |
| `src/model.rs` resume 再検査（:2289 / :2382） | 同上。共有ゲートの例外として仮想スペースも通す |
| `src/validation.rs` 増分検証（:213〜260） | 追加スペース検証（6b 相当）に仮想スペースの分岐を追加。所有者以外からの使用を `Fail` にできる形にする |
| `src/engine.rs` `match space`（:2696） | 変種別の実行分岐（委譲・交換・手数料の原子処理） |
| `src/cards/mod.rs` `CardEffect` / 定義 | `VirtualSpace` 様式の変種と、各カード定義 |
| `src/registry.rs` | 定義の登録（既存収集列への追加のみ） |
| `src/web.rs` / `src/api.rs` | スペース表示ラベル（機能名・所有者表示）の追加のみ。列挙経路は流用 |
| ハッシュ | v5 ミラー型は無変更。新変種名は snake_case で追加し、旧ゲームのバイト列に影響しないこと |

### 8.5 カード別マッピング案

| ID | `Space` 変種案 | アクセス判定 | 実行分岐の要点 |
|---|---|---|---|
| E161 | `ElderBaker` | 所有者 | 穀物 3 獲得のみ。足場確認の最小実装 |
| D023 | `PioneeringSpirit` | 所有者＋ラウンド帯 | 帯域で改築委譲／選択獲得（`ChooseGain`）に分岐 |
| C104 | `Collector` | 所有者 | 使用回数表＋異なる種類の選択＋マーカー獲得 |
| D127 | `HardworkingMan` | 所有者＋部屋数条件 | 複合委譲（順序・連鎖抑止は U4 後） |
| A039 | `Chapel` | 全員 | 使用者は点数／資源、非所有者は手数料を所有者へ原子的に払う |
| B042 | `ForestInn` | 全員（プレイ可能ラウンド帯の確認込み） | 手数料＋交換。交換量の解釈（U6）が前提 |
| D051 | `Archway` | 全員（U7 解決後） | 使用時獲得。持続性が前提 |
| A162 | 中間スペース変種（名称は U8 後） | 条件付き解放 | 両スペース占有の判定は `used` 集合で可能。受益者は U8 後 |
| C039 | `TravelingPlayers` への別名化、または専用変種（U9 後） | U9 後 | 別名化なら列挙だけの変更で済むが、自身ボーナスの再帰判定が要る |

## 9. 検証計画

- 各カードの既存テスト ID（仕様 JSON の `test_case_ids`）を実装 PR の受け入れに転用する:
  D023（ラウンド帯の両方）、C104（1〜5 回目の使用・所有者専用）、E161（使用・石造窯の別効果）、
  D127（条件充足／不充足・連鎖なし）、A039（通常／所有者自身）、B042（合法プレイ・遅すぎる／
  手数料）、C039（劇場ボーナス・人数条件・前提）、A162（通常。ただし機構確定後）。
- 不変条件テスト: 所有者以外は公開スペース以外に配置できないこと（列挙・apply・増分検証の
  3 経路すべて）、手数料の支払い原子性（払えない場合は使用自体が不成立）、
  1 ラウンド 1 回の占有、ラウンド境界での占有リセット、旧セーブのロードと v5 ハッシュ不変。
- 再演: 仮想スペース使用を含むログの保存・復元・再演ハッシュ一致（既存の replay ゲート流用）。
- AI 観測への露出: 存在条件は `played_cards`（公開）と定義（公開語彙）だけで決まるため、
  相手の手札や内部シードに依存しないことを観測テストで確認する。

## 10. 未確定事項・人間判断が必要な点

推測で確定させず、判断材料だけを置く。根拠の強さは「強 / 中 / 弱」で示す。
いずれも公式ルール（2016 年改訂版 Lookout）または BGA Wiki の一次確認を前提とする。

| ID | 論点 | 選択肢 | 根拠と強さ | 決まらない場合の影響 |
|---|---|---|---|---|
| U1 | D023 の有効ラウンド帯域外（1〜2 / 9〜14）の可否と持続性、改築委譲が通常スペースの公開に依存するか | (a) 帯域内のみ有効 (b) 常時有効で内容だけ切替 (c) 委譲は公開状態に依存 (d) 独立に実行 | 仕様備考は帯域の言及のみで弱い | ゲート条件と委譲可否が決まらず実装できない |
| U2 | C104 の 5 回目以降の使用と、マーカー獲得時の処理順序 | (a) マーカーのみ (b) 使用自体が不可 (c) 最大表の反復 | 仕様備考が「両出典に記載なし」と明記。分類記録の暫定既定は公式判定ではないため弱い | 使用上限の有無が決まらない |
| U3 | E161 の人数 eligibility | 2/3/4 人の可否を一次確認 | 仕様上すべて `unknown`。判断材料なし | 配布プールに入れられない |
| U4 | D127 の部屋数条件の正確な比較と、複合所作の解決順序・連鎖抑止の範囲 | (a) 全員厳密に多い場合のみ (b) 以上を含む (c) 連鎖抑止は日雇い所作のみ | 仕様備考の読みのみで弱い | ゲート述語と実行分岐の両方が決まらない |
| U5 | A039 の公開スペースは「全員が自分のターンに置ける」のか、所有者の占有 1 回のみか。手数料は必須か任意か | (a) 盤面スペースと同列に 1 ラウンド 1 回まで・手数料必須 (b) 複数人可 | 仕様は「shared action space」「他プレイヤーは払う」の要約のみで中 | 占有モデルと原子処理が変わる |
| U6 | B042 の交換量は人数表か 3 択の選択か | (a) 人数表 (b) 3 択 | 仕様自身が未解決と明記。弱い | 実行分岐が決まらない |
| U7 | D051 の `post_play` 指定（左隣への受け渡し）と備考「全員用スペース」の整合、効果文の欠落部分、永続性 | (a) 受け渡し後の所有者側に残る (b) 仕様の指定が誤り (c) 毎ラウンド再配置 | 備考が途中で切れており証拠として弱い | 存在条件そのものが決まらない |
| U8 | A162 は「融合スペース」か「条件付き中間スペース」か。中間読みの場合の受益者（使う人か所有者か）と「いつでも」の意味（自分の手番内か、配置順序の外か） | (a) 融合（現仕様） (b) 中間・使用者が得る (c) 中間・所有者が得る | 台帳要約と依頼文例示は (b)/(c) を支持し現仕様と矛盾する。量の一致はどちらでも説明できるため機構の証拠は中 | 仕様の全面書き換えの要否とゲート実装の形が決まる。決まるまで実装禁止を推奨 |
| U9 | C039 の分身の帰属（全員用か所有者専用か）、`TravelingPlayers` と同一身分か、自身ボーナスの自己発火の可否 | (a) 全員用の別名 (b) 所有者専用の分身 (c) 自己発火あり (d) なし | 仕様備考の「同じ効果」は累積量の一致と読め、身分の証拠としては弱い。別名表記 `small_theater` の同一性も E166 備考で未確認 | 列挙・ゲート・トリガ発火のすべてに影響 |
| U10 | B151 の重複定義（登録側 `:435` = 実装済み様式 / 休眠側 `:745` = 未実装扱いの注記）の整理 | 休眠側の削除か、注記の是正か | コード実測では登録経路は `:435` 側のみで強め | 誤読による二重実装・取り違えの防止（整理のみ） |
| U11 | C129 の対象スペース `urgent_child_wish` の同一性（盤面のどのスペースか、エンジンに変種が無い） | 一次資料で同定 | 仕様備考が「正確な名前は未確認」と明記。弱い | O 様式のゲート対象が決まらない |
| U12 | A028 が `bga_checked` にもかかわらず未実装のままの理由（方針か、順序か） | 実装の要否を記録 | コードに痕跡なし。判断材料なし | 優先順位付けができない |

## 11. 優先度別次アクション

### P0: 人間判断（実装の前提。設計として先に閉じる）

1. U8（A162 の機構確定と仕様是正の要否）。矛盾する仕様が `bga_checked` で残っているため最優先。
2. U9（C039 の身分と自己発火）および別名表（`small_theater` = `traveling_players`）の確定。
3. U1（D023 の帯域・持続・委譲依存）、U6（B042 の交換解釈）、U7（D051 の再確認）。
4. U4（D127 の条件と連鎖抑止）、U2（C104 の上限）、U3 / U11 / U12 の同定・方針確認。

### P1: 語彙と仕様の統一（コードを触らない段階）

1. `docs/bga-card-effect-vocabulary.md` へ第 7 節の語彙（`grant_virtual_action_space`、
   新述語 3 件、数量式 `card_use_count`、別名表）を追記する。
2. コア 9 件の仕様 JSON を統一語彙で再符号化する。U8 / U9 が決まるまで A162 / C039 は
   `needs_resolution` に落としてから再符号化する。
3. B151 の休眠重複定義の整理（U10）は語彙作業と一緒に小さな修正 PR に分ける。

### P2: エンジン実装（P0 / P1 の後、カード単位の PR として）

推奨順序は「単純な所有者専用から公開・条件付きへ」:

1. E161（最小形。ゲート共有と列挙の足場確認）
2. C104（使用回数台帳の転用）
3. D023（ラウンド帯ペイロード・選択決定の転用）
4. A039 → B042（公開スペース＋手数料の原子処理。U5 / U6 の決定後）
5. C039（別名化か専用変種かは U9 の決定次第）
6. A162（中間スペース・条件ゲート。U8 の決定後）
7. D051 / D127（一次確認と条件述語が要るため最後）

O 帯の残り（A028 / C129）は P2 の合間に単独 PR で。T 帯は本書の範囲では語彙の
想定（`use_two_spaces_one_person` 等は既存）の確認までとし、実装順序は別途決める。

## 12. 付録

### 付録 A: 再現手順

```sh
# 基準コミットの確認
git rev-parse HEAD   # 2cd95f770532cf68e980952d6d011074650e87f3

# 仕様 JSON の走査（kind / space パラメータ / 備考語の抽出）
python - <<'PY'
import json, glob
for p in sorted(glob.glob('data/bga-card-specs/*.json')):
    d = json.load(open(p, encoding='utf-8'))
    for e in d.get('effects') or []:
        for s in e.get('steps') or []:
            k = (s.get('params') or {}).get('kind', '')
            if s.get('operation') == 'grant_action' or 'space' in str(k):
                print(d['card_id'], e.get('trigger'), s.get('operation'), k)
PY

# Rust 本番側の ID 実在確認（対象 ID ごとに実行）
grep -rn '"D023"' src/cards/ src/registry.rs src/engine.rs src/model.rs
# 隣接確認: 既定レジストリの収集列
grep -n 'verified_passive_cards\|verified_band_b_cards' src/registry.rs
```

注: Windows 環境では `python3` が Store のスタブを指すため `python` を使う
（実行結果は同一）。第 1 節の母数はこの走査結果に基づく。

### 付録 B: 対象外とした隣接母数

| 区分 | 件数（測定方法） | 外す理由 |
|---|---:|---|
| `grant_action` を steps に持つ仕様 | 60 | 配置なしの追加アクションでありスペースを生まない。列挙は付録 A の走査で再現可能 |
| `place_on_round_spaces` を steps に持つ仕様 | 45 | ラウンドスペースへの配送予約。既存の `RoundSpaceDelivery` 機構の領域 |
| `effects: null` の仕様 | 81 | うち本テーマ該当は D023 / D051 の 2 件のみ（第 5 節）。残りは別テーマ |
| カード上蓄積のみ（例: D116 の所有者専用蓄積） | — | 労働配置を伴わない。「所有者専用の置き場」と本書の「所有者専用スペース」は別物であり混同しない |
| 占有状態を読むだけのゲイン（例: B160 / A141 系） | — | 配置可否を変えない条件分岐 |
| カード自体を畑と数える効果（`count_as_field` 系） | — | スペースではなく農場タイル側の身分変換。語彙は既存 |

### 付録 C: 参照した典拠・ファイル

- ルール運用の正本: `AGENTS.md`、`docs/design.md`（設計原則 1「合法なアクションスペースの
  列挙 → 選択 → 細部決定 → 検証 → 更新」、原則 2 内部／観測の分離）
- 語彙の正本: `docs/bga-card-effect-vocabulary.md`（特に `ignore_occupation` :66、
  `use_two_spaces_one_person` :90、運用ルール 5「表現できない効果は `effects: null` +
  `needs_resolution`」）
- 仕様: `data/bga-card-specs/` の対象 26 件（各ファイルの `review.unresolved_fields` を
  第 10 節の材料とした）
- 台帳: `data/bga-card-base-ledger.csv:163`（A162 の機構に関する矛盾の確認のみ。
  `implementation_status` 列は不使用）
- エンジン: `src/model.rs`（`Space` :836、`PublicState` :985、`available_spaces` :1176、
  `start_round` :1844）、`src/engine.rs`（`Action` :481、`space_pool` :944、
  `legal_spaces` :992、共有ゲート :1268、`match space` :2696）、
  `src/validation.rs`（増分検証 :213〜260）、`src/cards/mod.rs`
  （`CardEffect` :43、`PassiveRule` :1428）、`src/cards/presets.rs`（A025 :2291 / A026 :2299）、
  `src/cards/band_b.rs`（B151 :435 / :745）、`src/registry.rs`（既定レジストリ収集列）、
  `src/pending.rs`（`ChooseGain` :128）、`src/model.rs` の `RoundSpaceAction`（:362）
- 仕様内に照会先として記録された第三者解説ページは、本書では直接引用せず、
  仕様備考経由の要約までを用いた。公式確認は P0 の人間判断で行う。

