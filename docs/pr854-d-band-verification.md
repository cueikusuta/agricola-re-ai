# PR #854（D帯9枚）の独立検証記録

現在の状態（2026-12-18時点）:

- 検証対象のPR #854 はマージされずにクローズ済みです。
- 実装4枚（D042教育手当、D055新しい市場、D089厩番、D123改築準備）は main に入っています。
- D089厩番は、PR #854 時点では任意→強制への反転（2007年旧版テキストの混入）があったが、main では `after_fence_build` + `build_stable(amount=1, wood_cost=0)`・`optional: true`・`decision_owner: "owner"` の任意建設（`PendingKind::BuildStable` による辞退・配置マス選択つき）として実装済みです（`data/bga-card-specs/D089.json`、`src/card_events/worker.rs::handle_after_fence_build_stable`）。本記録の D089 節は、当時の誤りとその経緯を残す歴史的記録です。
- 保留5枚（D020折り返し鋤、D023開拓者の魂、D027再教育、D051アーチ道、D127稼ぎ頭）は未着手で、保留の結論は現在の状態と一致しています。
- この記録は、D089厩番の任意と強制を取り違えた誤り（2007年旧版テキストの混入）と、D027再教育の未裏付けの注記を、将来の実装で同じ誤りを繰り返さないために残すものです。

---
- **検証日**: 2026-12-08
- **検証対象**: PR [#854](https://github.com/cueikusuta/agricola-re-ai/pull/854)（ブランチ `arena/e383416a-agricola-re-ai` → `main`、2026-12-08 着手時点で **OPEN・未マージ**）
- **正本基準**: 『アグリコラ リバイズド（Agricola: Revised Edition, 2016）』Lookout Games 公式ルール／Appendix／Consul Dirigens ルール、および BGA カード情報 Wiki（`agricola.cloudfree.jp`）・Agricola Revised Edition Unofficial Compendium v4.1 の相互照合
- **作業範囲**: PR #854 の確定仕様・Rust 実装・テスト・保留理由の独立検証と記録のみ（コード修正・仕様JSON編集・9枚の再確定や再実装は行わない）

---

## 1. 検証サマリー

| 区分 | ID | カード名 | 総合判定 | 要点 |
|---|---|---|---|---|
| 実装（4枚） | **D042** | 教育手当 / Education Bonus | **概ね正当** | コスト・条件・1〜6番目の報酬（6番目は畑1）・非遡及・`played_area` 修正はいずれも出典と一致。軽微な注記あり（6番目畑の決定的配置の明記漏れ、`occupation_count` の完全一致運用） |
| 実装（4枚） | **D055** | 新しい市場 / New Market | **正当** | ラウンド8〜11の4スペース（第3・第4ステージ）への対応、コスト・1点・`played_area` 修正はいずれも公式ルールおよび出典と一致。実装・テストとも妥当 |
| 実装（4枚） | **D089** | 厩番 / Stablehand | **PR #854 時点では重大な誤り → main で修正済み** | PR #854 は **2007年旧版（E207）のテキストを混入**し、2016年改訂版では **任意** である無料厩建設を **強制（`optional: false`）** に反転させていた。現在の main では任意建設（`PendingKind::BuildStable`、`wood_cost: 0`、`optional: true`、`decision_owner: "owner"`）として実装済み。詳細は 3.3 節 |
| 実装（4枚） | **D123** | 改築準備 / Renovation Preparer | **正当** | 木の部屋1につきレンガ2・レンガの部屋1につき石材2・石の部屋対象外、および `dispatch_after_clay_construction` が全ワーカーアクション後に呼ばれる配線とも正当（コメント中のスペース名例示のみ軽微な不正確さあり） |
| 保留（5枚） | **D020** | 折り返し鋤 / Turnwrest Plow | **保留正当** | カード上の畑タイル2枚保持・消費と、農地/耕作後の追加耕作窓口が現行エンジンに未実装 |
| 保留（5枚） | **D023** | 開拓者の魂 / Pioneering Spirit | **保留正当** | `Space` が閉列挙体であり、所有者限定カード定義アクションスペース・人物配置動詞が未実装 |
| 保留（5枚） | **D027** | 再教育 / Retraining | **保留正当** | 改築後手番終了時の大進歩任意交換（家具製作所→製陶所、製陶所→カゴ製作所）の台帳操作・`PendingKind` が未実装（注：「建設時効果不発」は BGA ユーザー報告のみで公式未裏付け） |
| 保留（5枚） | **D051** | アーチ道 / Archway | **保留正当** | 全員使用可能なカード定義アクションスペースと帰宅フェイズ直前の追加アクション窓が未実装。`post_play` の `played_area` 修正も公式ルールと一致し正当 |
| 保留（5枚） | **D127** | 稼ぎ頭 / Hardworking Man | **保留正当** | 所有者限定カード定義アクションスペースおよび3アクション複合付与（日雇い＋増築＋大進歩のみ）が未実装 |

---

## 2. 公式出典の到達範囲に関する注記

本検証で直接参照した Lookout 公式 PDF は以下の3点である。

1. **Lookout Official Rules (2016)**: `https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf`（全12ページ）
2. **Lookout Official Appendix (2016)**: `https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf`（全12ページ）
3. **Lookout Consul Dirigens Deck Rules (2021)**: `https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf`（全6ページ）

上記3点の公式 PDF には、ゲーム基本規則（ステージ別ラウンドカード構成、部屋・柵・厩・畑の建設規則、帰宅フェイズ、アクションスペース使用とアクション実行の区別）および D デッキの構造規則（`001–009` が移動カード、`127–147` が3人以上用職業等）が明記されているが、**D デッキ個別カード（D020〜D127）のカード原文自体は公式 PDF に収録されていない**。そのため、各カードの個別効果テキストは **BGA カード情報 Wiki（`agricola.cloudfree.jp`）** と **Agricola Revised Edition Unofficial Compendium v4.1** の相互照合によって検証し、公式 PDF で裏が取れない点は各節で明記した。

---

## 3. 実装した4枚の個別検証

### 3.1 D042 教育手当（Education Bonus）— 概ね正当

#### 出典照合
- **BGA Wiki** (`https://agricola.cloudfree.jp/?p=2879`):
  - 区分: 小進歩 / 条件: 進歩2 / コスト: 1飯 / 勝利点: ー（0点）
  - 効果: 自分が出した職業の1〜6番目に応じて、順に小麦・レンガ・葦・石材・野菜・畑を即時1つずつ獲得。遡及適用なし。
  - （カード原文は著作権保護のため本記録には転記しない。詳細は上記URLを参照）
- **Agricola Revised Edition Unofficial Compendium v4.1**:
  - `Education Bonus (Req 2 Imps. Cost 1F.) D042` — 効果内容は BGA Wiki と同旨（1〜6番目の職業プレイ時に順に資源を獲得、遡及なし）。カード原文は転記しない。
- **公式 PDF 裏付け（周辺規則）**:
  - `Consul Dirigens Rules` p.4（「About Deck Structure」）：`cards 001-084 are minor improvements (of which 001-009 are always wandering cards)` → D042 は移動カードではなく `played_area` に残る。PR #854 による `post_play.destination` の `left_neighbor_hand` → `played_area` 修正は正当。
  - `Lookout Appendix (2016)` p.3（「4 Occupations and Minor Improvements — The Prerequisite」）：`If an improvement requires "x Occupations" or "x Improvements", having more than that is fine. The required cards must be in front of you (i.e. traveling cards you played do not count).` → `CardRequirement::MinimumImprovements(2)` が `improvement_count_in_front`（大進歩＋前の小進歩）で2枚以上を判定する実装と整合。
  - `Lookout Appendix (2016)` p.5（「5 Terms and Phrases — Cultivation — Plowing a field」）：`If you already have field tiles on your farmyard board, you must place the new ones adjacent to existing ones.` → 6番目報酬の `auto_plow_fields(player, 1, true, false)` の隣接制約（`adjacent = true`）と整合。
  - 個別カード原文そのものは公式 PDF 未掲載。

#### コード・テスト検証
- `src/cards/band_d.rs`: コスト `[(Good::Food, 1)]`、0点、`MinimumImprovements(2)`、`AfterOccupationOrdinalGain`（1=小麦1, 2=レンガ1, 3=葦1, 4=石材1, 5=野菜1）＋`AfterOccupationOrdinalPlowField { ordinal: 6 }`、`PostPlayDestination::PlayedArea`。仕様と一致。
- `src/card_events.rs::dispatch_play`: 職業プレイ直後に `ctx.player.played_cards` 中の全 `CardKind::Occupation` 枚数（新規プレイ済みカードを含む1始まり序数）を算出し、`&played[..owned]`（それ以前に場に出ていたカードのみ）を走査して一致段だけを発火させる。カード登場前の職業には遡及しない。
- `tests/d042_education_bonus.rs`: 2番目（レンガ1・1番目非遡及）、5番目（野菜1）、6番目（畑1・野菜ではない）、7番目（支給なし）、カード前職業の非遡及、コスト食料1＋進歩2条件、既定レジストリ到達性の7テストが実装どおりに検証している。

#### 軽微な注記（修正推奨）
1. **6番目（畑1）の配置選択**: `plow_one_field_if_possible` は `engine::auto_plow_fields` による農場順の決定的配置であり、プレイヤーが耕す空きマスを選ぶことはできない。既存の on-play 畑カードと同じ制約だが、PR #854 の自己点検 P2 には D089/D123 のみ記載され D042 が漏れている。
2. **語彙 `occupation_count` の意味の揺れ**: `docs/bga-card-effect-vocabulary.md` で前提条件としての `occupation_count` は通常「`n` 枚以上」を意味するが、D042 では `after_occupation` + `snapshot: after_event` との組合せで「ちょうど `n` 番目（完全一致）」として運用している。追補表に明記はされているが、将来的に機械処理する際は `occupation_ordinal` 等の専用述語に分離する方が安全。

---

### 3.2 D055 新しい市場（New Market）— 正当

#### 出典照合
- **BGA Wiki** (`https://agricola.cloudfree.jp/?p=2866`):
  - 区分: 小進歩 / 条件: ー / コスト: 1木, 1レンガ / 勝利点: 1
  - 効果: ラウンド8〜11のアクションスペースを使用するたび、追加で食料1を得る。発動場所は卸売業者と同じ（猪・野菜・牛・石）との寸評あり。
  - （カード原文は著作権保護のため本記録には転記しない。詳細は上記URLを参照）
- **Agricola Revised Edition Unofficial Compendium v4.1**:
  - `New Market (1VP. Cost 1W 1C.) D055` — 効果内容は BGA Wiki と同旨（ラウンド8〜11のスペース使用ごとに食料1追加）。カード原文は転記しない。
- **公式 PDF 裏付け（ラウンド8〜11のスペース集合・周辺規則）**:
  - `Lookout Rules (2016)` p.8: `The "Sheep Market" accumulation space comes into play between rounds 1 and 4, "Pig Market" in round 8 or 9, and "Cattle Market" in round 10 or 11.`
  - `Lookout Rules (2016)` p.9: `Vegetables become available in round 8 or 9 on the "Vegetable Seeds" action space.`
  - `Lookout Appendix (2016)` p.7（「6 Action Spaces」）: Stage 3（ラウンド8–9）は `Vegetable Seeds`, `Pig Market`、Stage 4（ラウンド10–11）は `Cattle Market`, `Eastern Quarry` の計4枚のみ。
  - `Consul Dirigens Rules` p.4: `001-009` のみが移動カードなので、`post_play.destination` の `left_neighbor_hand` → `played_area` 修正も正当。
  - 個別カード原文そのものは公式 PDF 未掲載。

#### コード・テスト検証
- `src/cards/band_d.rs`: コスト `[(Good::Wood, 1), (Good::Clay, 1)]`、1点、条件なし、`PostPlayDestination::PlayedArea`。`Space::VegetableSeeds` / `PigMarket` / `CattleMarket` / `EasternQuarry` の4本を既存の `AfterWorkerGain { good: Good::Food, amount: 1 }` として表現。
- `src/model.rs`: `RoundCard::ALL` の Stage 3・4 は上記4枚固定。ラウンド番号による制限を掛けていないため、ラウンド12〜14でこれら4スペースを使用した場合も正しく食料1を得る。
- `tests/d055_new_market.rs`: 対象4スペースすべてで食料1、非対象5スペースで0、非所有者に0、コスト・得点・種別、既定レジストリ到達性を検証。
- **軽微な注記**: テストは `round = 8` のみで呼び出しているため、ラウンド12以降（例: `round = 12`）でも発動する回帰テストを追加すると仕様の意図がさらに明確になる（現行コード自体はラウンド制限を持たないため動作に問題はない）。

---

### 3.3 D089 厩番（Stablehand）— PR #854 時点では重大な誤り → main で修正済み

> **現在の状態（main）**: 本節は PR #854 時点の誤りとその経緯を残す歴史的記録です。現在の main では、`data/bga-card-specs/D089.json` が `optional: true`・`decision_owner: "owner"`・`after_fence_build` + `build_stable(amount=1, wood_cost=0)` を持ち、`src/card_events/worker.rs::handle_after_fence_build_stable` が `PendingKind::BuildStable` による任意建設（辞退可・配置マス選択可・柵1本以上を建てたアクションごとに最大1厩・厩4棟上限）として実装しています。したがって「要修正」という表示は PR #854 時点のものであり、現在の main には当てはまりません。

#### 出典照合
- **BGA Wiki** (`https://agricola.cloudfree.jp/?p=2832`):
  - 区分: 職業 / 条件: ー / コスト: ー / 勝利点: ー
  - 効果: 柵を1本以上建設するたび、追加の木材コストなしで厩1を建設して**もよい**（任意効果）。
  - （カード原文は著作権保護のため本記録には転記しない。詳細は上記URLを参照）
- **Agricola Revised Edition Unofficial Compendium v4.1**:
  - `Stablehand D089` — 効果内容は BGA Wiki と同旨（柵1本以上の建設ごとに、木材を追加支払いせず厩1を任意で追加建設できる）。カード原文は転記しない。
- **【比較】2007年旧版（Original Edition）E207 Stablehand**（The Unofficial Agricola Compendium v9.0, 2010 / `play-agricola.com/Agricola/Cards/index.php?id=1606`）:
  - 旧版 E207 は「柵1本以上の建設時に厩を必ず即時建設しなければならない」旨の強制効果であり、ミニ牧場プレイ時に発動するとの注記がある。この旧版テキストが PR #854 に混入した。カード原文は転記しない。
- **公式 PDF 裏付け（周辺規則）**:
  - `Lookout Rules (2016)` p.2, p.8, p.12: 各プレイヤーの厩は最大4つ（`four stables` / `Each player has 4 stables in their supply`）、1農場スペースに最大1つ、タイル上のないスペースまたは牧場内に配置可能、隣接制約なし。
  - 個別カード原文そのものは公式 PDF 未掲載（BGA Wiki と Revised Compendium v4.1 の双方が任意建設で一致）。

#### PR #854 の誤り・問題点
1. **【重大】2007年旧版（E207）のテキスト混入により、任意効果を強制効果へ反転させている**
   - PR #854 は `src/card_events.rs`、`src/cards/band_d.rs`、`src/cards/mod.rs`、`tests/d089_stablehand.rs` のコメントに 2007年旧版 E207 の原文（強制建設を命じる文言）と旧版 Compendium v9.0 の `Mini Pasture` 注記を引用し、`data/bga-card-specs/D089.json` を `optional: true, decision_owner: "owner"` から `optional: false, decision_owner: "none"` へ変更、Rust 実装も無条件の強制建設（`handle_after_worker_fence_build_stable`）とした。
   - 2016年改訂版（D089）では BGA Wiki および Revised Compendium v4.1 のいずれも **任意（optional）** であり、強制建設は誤り。アグリコラでは厩上限が4つであるため、別の牧場のために厩を温存する選択や、将来の畑・部屋予定マスを塞がない選択が実戦上重要となる。
2. **【中〜重】既存の `PendingDecision` 任意無料厩基盤が未使用（「決定チャネルが無い」は不正確）**
   - PR #854 の自己点検 P2 では「配置は決定チャネルが無いため決定的選択」と説明しているが、`src/card_events.rs:4284–4321` には **B016 解体ハンマー（Mining Hammer）** 向けに、After フェイズで無料厩の建設有無（辞退可）と配置セルをプレイヤーに尋ねる `PendingKind::AfterRenovationBuildStable` が既に実装されている。D089 も同様の `PendingDecision` 基盤を用いて「辞退＋配置マス選択」を伴う任意建設として実装可能である。
3. **【中】`data/bga-card-specs/D089.json` と `data/bga-card-tests/D089.json` の矛盾**
   - PR #854 は `D089.json` の `review.status` を `bga_checked`、`implementation_status` を `tested` に昇格させつつ、`test_case_ids` に既存の3件（`D089-build-1-fence-get-stable`, `D089-build-3-fences-get-3-stables`, `D089-decline-stable`）をそのまま残している。
   - しかし `data/bga-card-tests/D089.json` では、`D089-build-3-fences-get-3-stables` が「柵3本で厩3つ（`stables_built: 3`）」を期待しており PR #854 の「1アクションにつき1厩」と矛盾し、`D089-decline-stable` が「辞退で厩0（`stables_built: 0`）」を期待しており PR #854 の `optional: false` と矛盾している。

#### PR #854 で正しかった点
- 発動回数：「柵1本ごと」ではなく「柵を1本以上建設したアクションごとに最大1厩」（BGA Wiki / Revised Compendium v4.1 と一致）。
- コスト木0、4厩上限、柵の内外を問わない配置（`StablePlacementScope::AnySite`）、および `Fencing` だけでなく `FarmRedevelopment` 等を含む全柵建設アクションを `player.fences.len() > prev.fences.len()` で捕捉する設計。

#### 修正状況（main で実施済み）
以下の修正は PR #854 後の main で既に実施済みであり、本記録は経緯の記録である。
1. `data/bga-card-specs/D089.json`: `effects[0].optional` は `true`、`decision_owner` は `"owner"` になっており、2007年旧版 E207 由来の記述は除去されている。
2. Rust 実装: `src/card_events/worker.rs::handle_after_fence_build_stable` が `PendingKind::BuildStable` による任意建設（辞退可・配置マス選択可・柵1本以上を建てたアクションごとに最大1厩）として実装されている。
3. `data/bga-card-tests/D089.json`: `D089-build-3-fences-get-3-stables`（柵3本で厩3棟を期待する旧契約）は仕様側の `test_case_ids` から除外され、「柵3本でも厩は1棟」という正しい解釈が `D089.json` の notes に明記されている。契約本体（`stables_built: 3` の期待値）自体は未修正のまま残っている点に留意。

---

### 3.4 D123 改築準備（Renovation Preparer）— 正当

#### 出典照合
- **BGA Wiki** (`https://agricola.cloudfree.jp/?p=2798`):
  - 区分: 職業 / 条件: ー / コスト: ー / 勝利点: ー
  - 効果: 木材またはレンガの部屋を建設するたび、1部屋につきレンガ2（木の部屋の場合）／石材2（レンガの部屋の場合）を得る。
  - （カード原文は著作権保護のため本記録には転記しない。詳細は上記URLを参照）
- **Agricola Revised Edition Unofficial Compendium v4.1**:
  - `Renovation Preparer D123` — 効果内容は BGA Wiki と同旨（木/レンガの部屋1つごとにレンガ2/石材2）。カード原文は転記しない。
- **公式 PDF 裏付け（周辺規則）**:
  - `Lookout Rules (2016)` p.7（「House Building and Family Planning — Adding Rooms / Renovation」）：
    - `Once you live in a clay house, you can only add clay rooms to your house: when you use the "Farm Expansion" action space, you must pay 5 clay and 2 reed for every new room—later 5 stone and 2 reed once you live in a stone house.`
    - `In a single action, you can build as many rooms as you can afford, one after another.`
  - 個別カード原文そのものは公式 PDF 未掲載。

#### コード・テスト検証
- `src/engine.rs:516`: `dispatch_after_clay_construction` は全ワーカーアクションの完了後に毎回 `previous`（アクション前スナップショット）を渡して呼ばれるため、`FarmExpansion` での木の部屋・レンガの部屋建設のいずれでも確実に到達する。
- `src/card_events.rs::handle_after_room_build_gain`: `built = ctx.player.rooms().saturating_sub(prev.rooms())` を算出し、アクション後の `ctx.player.house` に応じて `House::Wood => (Good::Clay, 2)`、`House::Clay => (Good::Stone, 2)`、`House::Stone => Ok(Resolved)` を支給。改築のみ（`built == 0`）や石の部屋建設では支給しない。
- `tests/d123_renovation_preparer.rs`: 木の部屋1（レンガ2）、木の部屋2（レンガ4）、レンガの部屋1（石材2）、改築のみ（0）、石の部屋1（0）、既定レジストリ到達性の6テストが仕様と一致。
- **軽微な注記**:
  - `src/card_events.rs`・`data/bga-card-specs/D123.json`・`tests/d123_renovation_preparer.rs` のコメントに `a Farm Redevelopment that renovates and then builds rooms` とあるが、基本ゲームの `FarmRedevelopment` は「改築＋柵建設」であり増築は行わない（`Lookout Appendix (2016)` p.7）。アクション後の材質を読む設計自体は将来の複合カードにも耐える妥当なものだが、スペース名の例示は不正確。

---

## 4. 保留した5枚の個別検証（不足機構の実在確認）

現行 `main` の `src/model.rs`・`src/engine.rs`・`src/cards/mod.rs`・`src/pending.rs` を直接照合し、PR #854 が挙げた「不足している仕組み」が実際に存在しないかを確認した。

### 4.1 D020 折り返し鋤（Turnwrest Plow）— 保留正当
- **出典**:
  - BGA Wiki (`https://agricola.cloudfree.jp/?p=2901`): 区分: 小進歩 / 条件: 職業2 / コスト: 3木 / 勝利点: ー。効果: このカード上に畑タイル2枚を置き、「農地」または「耕作」使用のたびにそのカード上の畑を最大2枚まで追加で耕せる（任意）。カード原文は転記しない。
  - Revised Compendium v4.1: `Turnwrest Plow (Req 2 Occs. Cost 3W.) D020` — 効果内容は BGA Wiki と同旨。カード原文は転記しない。
  - 公式 PDF: `Lookout Appendix (2016)` p.5（畑タイル定義・隣接耕作規則）。個別カード原文は公式 PDF 未掲載。
- **現行基盤の検証**:
  - `src/model.rs::Player`（lines 223–260）にはカード上に畑タイルを保持・残数管理する領域が存在せず、畑は `Player::farm: Vec<Cell>` の `Tile::Field` のみ。
  - `src/cards/mod.rs::CardEffect` にも、`Farmland` / `Cultivation` 使用後にカード上プールから0〜2枚を追加耕作する語彙・決定チャネルが存在しない。
- **結論**: PR #854 の保留理由・不足機構の特定は **正当**。

### 4.2 D023 開拓者の魂（Pioneering Spirit）— 保留正当
- **出典**:
  - BGA Wiki (`https://agricola.cloudfree.jp/?p=2898`): 区分: 小進歩 / 条件: ー / コスト: ー / 勝利点: ー。効果: 自分専用のアクションスペースとなり、ラウンド3〜5では「改築」、ラウンド6〜8では野菜・猪・牛から1つを選んで得る。カード原文は転記しない。
  - Revised Compendium v4.1: `Pioneering Spirit D023` — 効果内容は BGA Wiki と同旨。カード原文は転記しない。
  - 公式 PDF: `Lookout Rules (2016)` p.6 / `Lookout Appendix (2016)` p.3, p.5（アクションスペース・人物配置規則）。個別カード原文は公式 PDF 未掲載。
- **現行基盤の検証**:
  - `src/model.rs::Space`（lines 598–631）は固定32種の閉じた列挙体であり、`src/engine.rs::space_pool`（lines 571–585）および `Detail`（lines 60–138）にカード定義アクションスペース・所有者限定フィルタ・カード上人物配置の仕組みが存在しない。
- **結論**: PR #854 の保留理由・不足機構の特定は **正当**。

### 4.3 D027 再教育（Retraining）— 保留正当（出典精度に注記あり）
- **出典**:
  - BGA Wiki (`https://agricola.cloudfree.jp/?p=2894`): 区分: 小進歩 / 条件: 職業1 / コスト: 1飯 / 勝利点: 1。効果: 改築した手番の終わりに、家具製作所を製陶所に、または製陶所をカゴ製作所に交換できる（任意）。カード原文は転記しない。
  - Revised Compendium v4.1: `Retraining (1VP. Req 1 Occ. Cost 1F.) D027` — 効果内容は BGA Wiki と同旨。カード原文は転記しない。
  - 公式 PDF: `Lookout Appendix (2016)` p.2（`3 Major Improvements` — 家具製作所・製陶所・カゴ製作所の供給ボード管理）。個別カード原文は公式 PDF 未掲載。
- **現行基盤の検証**:
  - `src/cards/mod.rs::CardEffect`・`src/pending.rs::PendingKind`・`src/engine.rs` のいずれにも、改築後の手番終了時に `Player::improvements` と `PublicState::improvement_market` の間で大進歩（`Joinery → Pottery` / `Pottery → Basketry`）を任意交換する操作が存在しない（既存の `PurchaseMode` はかまど→調理場の購入時アップグレード専用）。
- **結論・注記**:
  - PR #854 の保留判断と不足機構の特定は **正当**。
  - ただし PR #854 が明記した「交換時に建設時効果（`ImprovementPlayed`）は発火しない」という挙動は、BGA Wiki の寸評・コメント欄のユーザー報告（2026-01-07「熟練猟師で発動しなかったので、馬具屋も発動しないと思われます」）に依拠しており、**Lookout 公式 PDF や Compendium v4.1 で直接裏が取れているわけではない**。将来実装する際は未裏付け論点として確認対象に残すのが妥当。

### 4.4 D051 アーチ道（Archway）— 保留正当
- **出典**:
  - BGA Wiki (`https://agricola.cloudfree.jp/?p=2870`): 区分: 小進歩 / 条件: 職業なし / コスト: 2レンガ / 勝利点: 4。効果: 全員が使えるアクションスペースであり、使用したプレイヤーは即座に食料1を得る。帰宅フェイズ直前に、このカード上の人物で未占有のアクションスペースを使用できる。カード原文は転記しない。
  - 公式 PDF:
    - `Lookout Rules (2016)` p.6（「2. Work Phase」「3. Returning Home Phase」）：労働フェイズ終了後に帰宅フェイズが続く基本構造。
    - `Consul Dirigens Rules` p.4: `001-009` のみが移動カードなので、PR #854 による `D051.json` の `post_play.destination` 修正（`left_neighbor_hand` → `played_area`）は正当。
    - 個別カード原文は公式 PDF 未掲載（BGA Wiki にて確認）。
- **現行基盤の検証**:
  - 全員が使えるカード定義アクションスペース（`Space` 閉列挙体）、カード上の人物保持、および帰宅フェイズ直前に未占有スペースを追加使用する実行窓はいずれも現行エンジンに存在しない。
- **結論**: PR #854 の保留理由・不足機構の特定および `post_play` 修正は **正当**。

### 4.5 D127 稼ぎ頭（Hardworking Man）— 保留正当
- **出典**:
  - BGA Wiki (`https://agricola.cloudfree.jp/?p=2794`): 区分: 職業 / 条件: ー / コスト: ー / 勝利点: ー（3人以上用）。効果: 自分専用のアクションスペースとなり、他の全プレイヤーが自分より多くの部屋を持つ場合、「日雇い労働者」「部屋の建設」「大きい進歩」の3アクションすべてを実行できる。カード原文は転記しない。
  - Revised Compendium v4.1: `Hardworking Man D127` — 効果内容は BGA Wiki と同旨。カード原文は転記しない。
  - 公式 PDF:
    - `Lookout Appendix (2016)` p.3（「Using an action space, taking an action」）：`Using an action space always entails placing a person on that action space. Using the effect of an action space or taking an action does not necessarily entail placing a person (but it can).` → 「日雇い労働者」スペースの使用ではなくアクション付与であるため日雇いスペース使用コンボが発火しない点と整合。
    - `Consul Dirigens Rules` p.4: `cards 127-147 are "3+" occupations` → D127 の 3人以上用区分（`eligibility["2"] = "no"`）と一致。
    - 個別カード原文は公式 PDF 未掲載。
- **現行基盤の検証**:
  - 所有者限定のカード定義アクションスペース（`Space` 閉列挙体）、他全員との部屋数比較による使用可否判定、および3アクション複合実行（日雇い労働者＋部屋の建設＋大進歩限定）はいずれも現行 `Space` / `Detail` / `CardEffect` に存在しない。
- **結論**: PR #854 の保留理由・不足機構の特定は **正当**。
