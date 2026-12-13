# 終了時採点コンテキスト設計（C035 ランタンの家 / Issue #622）

## 0. 位置付け・基準・範囲

- **基準コミット**: `origin/main` = `f7c5676c47b6af2f8afe0c1302843c713dc638c3`（2026-12-13 確認）。本文中の行番号と呼び出し数はこのコミットの静的調査値である（Rust・カード JSON は `8968c4e94fb2a4ebfca12a8a97d94078038ef5f3` から変更なし）。
- **正本の順序**: ルールは 2016 年改訂版 Lookout 公式ルール、基本設計は [`docs/design.md`](../design.md)、カード基盤の目標設計は [`docs/card-engine-v2-design.md`](../card-engine-v2-design.md)、M7 以降の工程・受け入れ基準は [`docs/roadmap-m7-onward.md`](../roadmap-m7-onward.md) とする。
- **本書の成果物**: Issue #622 の設計判断、現行実装との差異、移行手順、検証契約である。**Rust・JSON・テストの実装や完了宣言ではない。** 実装済みかどうかは統合後のコードと Actions の証拠で判定する。
- **Issue 本文の食い違い**: #622 は前半で「コードは変更せず、理由・選択肢・手順だけを残す」と指定する一方、完了条件には Rust 実装・プール登録・`cargo test` 合格が書かれている。本書は設計 Issue としての前者を解決し、後者は §9〜§10 の**後続実装ゲート**へ分離する。設計 PR の CI 合格をこれらの Rust ゲート合格と混同しない。
- **資料の限界**: C035 の仕様 JSON が参照する BGA wiki は第三者資料であり、Lookout 公式照合の代替ではない。台帳には Consul Dirigens ルールへの公式 URL もあるが、本設計では新たな公式 PDF 照合やカード原文の収録を行っていない。公式照合が未完了の論点を推測で確定しない。

## 1. 設計決定

Issue #622 の選択肢のうち、**A「読み取り専用の採点コンテキストを導入する」**を採用対象とする。ただし、Issue 作成後に PR #671 が導入した B 類似の `Player.hand_size` からの移行を必須とし、AI 評価と将来のプレイヤー横断採点まで含めて入力契約を定める。

| ID | 決定 | 理由 |
|---|---|---|
| D1 | 席ごとの `ScoringInput<'a>` に `&Player` と `hand_len: usize` を対で持たせる | `players[i]` と別スライス `hand_counts[j]` の取り違えを型の入口で防ぐ |
| D2 | 手札の正本は `Game.cards.hands`、AI 側の枚数の正本は `Observation.hand_counts` とする | `Player` に派生ミラーを置かず、更新漏れを構造的に排除する |
| D3 | 採点入力には手札 ID・`&[String]`・`&Game` を持たせない | 枚数は公開情報だが手札 ID は非公開情報。必要最小入力を型で制限する |
| D4 | `CardSet` / `[CardDefinition]` は `ScoringInput` とは別に借用する | `Observation.card_definitions` を使う評価ホットパスで `CardSet` を clone しないため |
| D5 | C035 の変動点は既存の `card_bonus` カテゴリに入れる | 印刷点 7 は `cards`（`card_points`）に残し、`validate_card_points` の不変条件を維持するため |
| D6 | `&Player` だけを受け取り、手札枚数を暗黙 0 扱いする互換 wrapper は残さない | 手札依存カードを黙って 0 枚で採点する経路を残すと、今回の不具合を型で発見できない |
| D7 | 既存の serde 名 `ScoreBonusRule::MinusPerHandCard` を再利用する | PR #671 以降の保存データとカード定義の `content_hash` を不必要に変更しないため |
| D8 | B133 等の「採点前に状態を変える効果」は #699 の別ゲートとし、純粋な採点の直前に**全席共通の準備段階**を挟める形にする | C035 の読み取り専用入力と、資源付与・任意選択を混ぜないため |

`score_with_cards` 系は、API・Web 表示・エピソード検証・MCTS の終局で繰り返し呼ばれる。したがって採点そのものは**状態を変更しない純粋計算**とし、同じ入力から常に同じ `Score` / `Standings` を返す。

## 2. C035 の採点契約

リポジトリ内の `data/bga-card-specs/C035.json`、`data/bga-card-base-ledger.csv`、Issue #622 が一致させているルールを、実装用に次のとおり分解する。

1. 小進歩、コストは木材 1、印刷勝利点は 7、プレイ条件は職業 0 枚である。
2. 終了時採点では、**C035 の所有者本人の手札枚数 1 枚ごとに `card_bonus` を -1**する。職業・小進歩の種別で除外せず、初期 14 枚を超えた手札も切り捨てない。
3. 手札のカード ID、未配布カード、他者の手札 ID は参照しない。他者の公開 `hand_counts` も本人の C035 には加算しない。
4. 手札の破棄禁止と「過去に手札を破棄していたらプレイ不可」はプレイ時・手札移動時の制約である。採点コンテキストで代替せず、#1127 / PR #1128 の所在・破棄基盤と接続する。
5. 手札は建築資源ではないため、同点時の `tiebreak_resources` には影響しない。

C035 だけを持つ場合のカード由来の得点関係は次のとおり（基本盤面のカテゴリとは独立した差分として示す）。

| 最終手札枚数 | `cards` に含まれる印刷点 | `card_bonus` | C035 の正味の寄与 |
|---:|---:|---:|---:|
| 0 | 7 | 0 | +7 |
| 3 | 7 | -3 | +4 |
| 7 | 7 | -7 | 0 |
| 14 | 7 | -14 | -7 |
| 15（獲得効果等） | 7 | -15 | -8 |

なお、#622 が同種候補として挙げた B100 は「後に出した累積スペース文言を持つカード」の計数、C133 は木材・石材ペアと他カード採点の排他制御であり、いずれも手札枚数入力を要しない。2026-12-13 時点の `data/bga-card-specs/*.json` で `count("hand_cards")` を使うのは C035 のみである。本設計は C035 専用の特例を残さず、将来の公開集計値にも同じ入口を使えるようにするが、B100 / C133 を手札カードとして扱わない。

## 3. 現行 `main` の監査結果

### 3.1 Issue 作成時から変わった点

| 項目 | #622 作成時の前提 | 基準コミットでの実態 |
|---|---|---|
| C035 の実装有無 | 未実装 | PR #671（2026-12-11 統合）が `new_mechanism_card_definitions()` に追加済み |
| 手札枚数の供給 | 採点 API から見えない | `ScoreBonusRule::MinusPerHandCard` が `Player.hand_size` を読む B 類似方式 |
| `ScoreBonusRule` | 新規 variant `HandCardPenalty` を末尾追加する想定 | `MinusPerHandCard` が既存（`src/cards/mod.rs:2290`）。新規追加ではなく入力元の置換が必要 |
| C035 の定義場所 | `verified_band_c_cards()` へ新規追加する想定 | `new_mechanism_card_definitions()`（`src/cards/mod.rs:4882-4887`）にのみ存在 |
| テスト契約 | PR #621 で 5 ケースに更新済み | PR #621 は 2026-12-10 に**未マージで closed**。`main` の `data/bga-card-tests/C035.json` は旧 4 ケースのままで、空手札ケースと実得点期待値がない |

### 3.2 `Player.hand_size` を正本にできない具体的経路

`Player.hand_size` は `src/model.rs:376-379` で定義され、`card_zones::move_card` の手札追加・除去（`src/card_zones.rs:203,226`）でのみ更新される。以下は静的なコード経路から確認できる同期欠落である。

1. **初期配布で初期化されない**: `Player::new` は `hand_size: 0` を設定する（`src/model.rs:560`）。`CardState::deal` / `CardState::from_hands` は `hands` を直接構築し、`deal_initial_hands` は本番配布から呼ばれていない。最初の `move_card` 前には実手札 14 枚と `hand_size == 0` が乖離する。
2. **共通 `cards::play` で更新されない**: `cards::play` は `card_zones::hand_to_played` を呼ぶ（`src/cards/mod.rs:3473-3490`）が、この helper は `hand.remove` と `played_cards.push` だけを行い、`hand_size` を更新しない（`src/card_zones.rs:308-330`）。評価・ポリシー・単体テストが使う公開 API と、エンジンの `move_card` 経路で結果が変わりうる。
3. **手札間移動でも更新されない**: `card_zones::hand_to_hand`（`src/card_zones.rs:335-359`）は送り側・受け側のどちらの `hand_size` も更新しない。
4. **AI の行動投影が枚数変化を捨てる**: `evaluation::project_play_card`（`src/evaluation.rs:417-429`）は `obs.hand.clone()` を `cards::play` に渡した後、その長さを返さず破棄する。`project_action` の返す `Player` には行動前の `hand_size` が残るため、カードを出して手札が 1 枚減る評価差分も表せない。
5. **公開状態の二重正本になる**: `Observation.hand_counts` は `self.cards.hands.iter().map(Vec::len)` から毎回作る（`src/model.rs:1671-1680`）一方、`Observation.public.players[*].hand_size` は別の更新経路を持つ。両者が矛盾しても `validate_in_game` は検出しない。

`#[serde(skip_serializing_if)]` とハッシュ除外は保存互換のための属性であり、**可変状態の同期を証明するものではない**。このため、これ以上の更新箇所を追加して B 方式を補強するのではなく、派生フィールドを撤去する。

### 3.3 C035 の到達可能性・既存テストの限界

採点コンテキストだけでは次の既存差分も解消されないため、後続作業のゲートとして明示する。

- `new_mechanism_card_definitions()` の C035 は `EndGameBonus` だけを持ち、`MaximumOccupations(0)`、`NoHandDiscard`、`PassiveRule::ProhibitHandDiscard` が定義へ接続されていない（これらの語彙本体と判定分岐は存在する）。
- `verified_basic_card_set(2)` は A/B 以外を意図的に除外するため C035 を含まない。これ自体は正しい。一方、`build_default_registry()` の `independent_cards` にも `new_mechanism_card_definitions()` がなく、`verified_band_c_cards()` にも C035 がないため、通常の Registry / CardPool 経路からは C035 を構成できない。
- 既存の `c035_scores_minus_one_per_hand_card`（`src/cards/presets.rs:2516-2524`）は `p.hand_size = 4` を直接代入して `end_game_bonus == -4` を見るだけで、配布・プレイ・手札移動・最終採点を通さない。
- 台帳と仕様 JSON の `implemented` は現行の状態同期スクリプト上の分類であり、上記の E2E の到達可能性・全印刷効果の完了を本設計で追認するものではない。

### 3.4 実際の変更波及面

基準コミットで `src/**/*.rs` と `tests/**/*.rs` を検索した呼び出し行数（関数定義と行頭コメントを除く）は次のとおりである。「6〜8 箇所」は現行では過小評価である。

| 対象 | 本番経路 | テスト・純粋関数経路 |
|---|---|---|
| `standings_with_cards` | **9 箇所**: `api.rs:216`, `benchmark.rs:118`, `bin/eval_harness.rs:1177`, `bin/paired_eval.rs:741`, `episode_data.rs:151,270`, `mcts.rs:668`, `mcts_puct.rs:166`, `web.rs:255` | `tests/m8_eval_reproducibility.rs:66` の 1 箇所 |
| `score_with_cards` | `score.rs` 内部の 1 箇所 | `tests/b153_dormitory_manager.rs`, `tests/card_scenarios/harness.rs`, `tests/m6_endgame_score_replay.rs` の計 7 箇所 |
| `end_game_bonus_for_definitions` | `evaluation.rs:691,721,1212` の 3 箇所 | `cards/mod.rs` 内部 1 箇所、`cards/presets.rs` 2 箇所 |
| `end_game_bonus` | `score.rs:153` の 1 箇所 | `src/cards/{band_a,band_b,band_c,band_d,band_e,presets}.rs` と 5 統合テストファイルを含め計 111 箇所 |

特に `end_game_bonus(&set, &player)` を暗黙の空手札として残すと 111 箇所の改修は減るが、手札を渡し忘れてもコンパイルが通る。本設計は安全性を優先し、既存テストにも `ScoringInput::new(&player, 0)` のような**明示的な枚数**を渡す機械的な追随を求める。

## 4. 選択肢の評価

| 案 | 判定 | 評価 |
|---|---|---|
| **A. 読み取り専用採点コンテキスト** | **採用** | 手札の単一正本から呼び出し時に枚数を借りる。AI の `Observation` にも同じ公開枚数がある。署名変更は広いが、コンパイラが未移行箇所を列挙できる |
| **B. `Player` に採点用ミラーを持たせる** | **不採用・撤去対象** | §3.2 のとおり初期化・helper・投影の同期が既に欠けている。新しい手札移動が増えるたびに全経路の更新証明が必要になり、保存 JSON と `PublicState` の比較にも派生差分が入る |
| **C. 採点前解決フェイズを先に作る** | **#699 で別決定** | B133 の野菜付与や C099 等の任意決定には必要になりうるが、C035 の読み取り専用採点には過大。保存・再演・観測・二重実行防止を先に確定する必要がある |
| **D. 旧 API を残し、欠損枚数を 0 とみなす** | **不採用** | 既存テスト互換のための暗黙既定値が、本番での誤採点を隠す。手札を持たない fixture でも 0 を明示させる |

A と C は排他ではない。C035 は完成済みの終局状態を読むだけなので A を先に適用し、将来 C の準備段階を採用する場合も、その出力を同じ採点入力へ渡す。

## 5. 目標 API とデータフロー

### 5.1 席ごとの入力

概念的な Rust 型を次に示す。名前は実装時の既存命名規約に合わせてよいが、所有・秘匿・エラーの契約は維持する。

```rust
#[derive(Clone, Copy, Debug)]
pub struct ScoringInput<'a> {
    player: &'a Player,
    hand_len: usize,
}

impl<'a> ScoringInput<'a> {
    /// Pure fixtures must state the hand size explicitly, including zero.
    pub fn new(player: &'a Player, hand_len: usize) -> Self {
        Self { player, hand_len }
    }

    pub fn player(self) -> &'a Player {
        self.player
    }

    pub fn hand_len(self) -> usize {
        self.hand_len
    }
}
```

関連関数の目標シグネチャは次のとおりである。

```text
pub fn score_with_cards(input: ScoringInput<'_>, cards: &CardSet) -> Score;

pub fn standings_with_cards(
    inputs: &[ScoringInput<'_>],
    cards: &CardSet,
) -> Result<Standings, ScoringInputError>;

pub fn end_game_bonus(set: &CardSet, input: ScoringInput<'_>) -> i32;

pub fn end_game_bonus_for_definitions(
    definitions: &[CardDefinition],
    input: ScoringInput<'_>,
) -> i32;
```

- フィールドは private とし、`cards` モジュールにも `player()` と `hand_len()` だけを公開する。`hand()` や `hand_ids()` は作らない。
- `ScoringInput` は借用のみの小さな `Copy` 値で、serde 対象・保存対象・`PublicState` の一部にしない。
- `CardSet` を構造体へ入れないため、`end_game_bonus_for_definitions` は `&obs.card_definitions` をそのまま借用できる。定義 clone を新たに導入しない。
- `MinusPerHandCard` は `player.hand_size` ではなく `input.hand_len()` から負点を計算する。エンジン経路ではカード所在の一意性により枚数はカード定義総数以下なので、i32 への変換も検証済み境界で checked に行い、キャストによる wrap を避ける。

### 5.2 `Game` / `Observation` からの構築

各呼び出し元が個別に `zip` するのではなく、`score.rs` に共通構築口を置く。

```text
Game (players + private CardState)
  └─ 座席数・seat id を検査し、hands[seat].len() だけを読む
       └─ Vec<ScoringInput> ──> standings_with_cards ──> Standings

Observation (public players + own hand + public hand_counts)
  └─ 座席数と、本人だけは hand.len() == hand_counts[player_id] を検査
       └─ ScoringInput / Vec<ScoringInput> ──> evaluation / table scoring
```

`standings_for_game(game: &Game) -> Result<Standings, ScoringInputError>` を用意し、§3.4 の `Game` を持つ 9 本番呼び出しはこれへ集約する。外部バイナリから `CardState.hands` を直接見せる必要はない。

構築時の fail-closed 条件:

1. `Game` では `players.len() == cards.hands.len()`、`Observation` では `players.len() == hand_counts.len()` を必須とする。`zip` が短い方へ黙って切り詰めることを許さない。
2. 席 `i` の `player.id == i` を確認し、別席の枚数を結び付けない。
3. `Observation` の本人席では `hand.len() == hand_counts[player_id]` を確認する。他者については枚数だけを使い、ID を要求・推測しない。
4. エラー時にカードなし `standings(players)` へフォールバックしない。カード点を抜いた順位を正常結果として返さない。

`standings_for_game` での小さな `Vec` 確保は終局ごとの処理であり、候補手ごとの評価ホットパスでは `ScoringInput` の値渡しだけを行う。性能差は既存の Actions 性能ゲートで実測し、未計測の高速化を主張しない。

### 5.3 プレイヤー横断採点との統一

未統合の PR #726 / #778 は `score_with_cards_in_players(players, player_id, cards)` / `*_in_state(public, ...)` を追加している。これらをそのまま併存させると、テーブル採点だけが再び手札枚数を失う。

将来のプレイヤー横断採点も `&[ScoringInput]`（またはそれを包む借用ビュー）を唯一のテーブル入力とし、`&[Player]` / `&PublicState` だけを受け取る平行 API を増やさない。単一席計算とテーブル計算のどちらも、同じ席の同じ `hand_len` を参照させる。

## 6. AI 評価・探索と非公開情報の境界

### 6.1 行動前後の評価

`evaluation.rs` の `project_action` が返す値を、概念的に次の投影へ変更する。

```rust
struct ActionProjection {
    player: Player,
    hand_len: usize,
}
```

- 行動前は `obs.hand_counts[obs.player_id]` を使い、本人の `obs.hand.len()` と一致を確認する。
- `project_play_card` は clone した自分の手札を `cards::play` へ渡した後、`hand.len()` を `ActionProjection.hand_len` へ返す。C035 自身を出す場合も、**出した後の枚数**でペナルティを計算する。
- 手札を変えない行動は枚数をそのまま引き継ぐ。手札を増減させる別の投影を追加するときは同じ戻り値を更新し、不明な投影は黙って行動前枚数へ戻さず `None` とする。
- `card_bonus_before` / `card_bonus_after` の双方が同じ `ScoringInput` 契約を通る。`WeightedEvaluationPolicy` が事前計算する `card_bonus_before` も同じ helper から作る。

これにより、C035 保有者が他の終了時ボーナスを持たない別カード 1 枚を出す行動では `card_bonus` が +1 改善し、C035 を出す行動でもプレイ後の残枚数に対する減点として一貫して評価される。

### 6.2 MCTS / PUCT

- `sample_private_cards` は既に `Observation.hand_counts` を公開情報の正本として秘匿配置を再構成し、生成した各手札の長さが `hand_counts` と一致するか検査している（`src/mcts.rs:106-114,229-232`）。この規約を維持する。
- 探索終局の `standings_for_game` はサンプル済み手札 ID ではなく `hands[seat].len()` だけを C035 に渡す。サンプル前の観測者が知りえない実手札 ID を読む経路を新設しない。
- `Observation` の構造的秘匿テストに加え、「他者の手札 ID と未配布 ID を入れ替えても各席の枚数が同じなら、C035 を含む `Standings` と観測者の行動評価が変わらない」ことを確認する。`state_hash` は秘匿 ID を含むので変わってよいが、公開採点結果は変わらない。

## 7. 保存・ハッシュ・プール互換の移行ゲート

| 対象 | 現状 | 採点コンテキスト移行での契約 |
|---|---|---|
| `state_hash`（LOG_VERSION=5） | `PlayerHashMaterialV5` は `hand_size` を含まず、`CardState.hands` を含む | `Player.hand_size` と更新代入を除去してもハッシュ material は不変。v5 fixture と固定 seed 再演で同一値を確認する |
| `integrity_hash` | `state_hash` と別台帳から計算し、`hand_size` は含まない | 同一入力で不変であることを保存・読込テストで確認する |
| PR #671 以降の保存 JSON | 非ゼロの `hand_size` が `public.players` / 記録済み `Observation` に出ることがある | フィールド除去後も serde の未知フィールド無視で旧保存・旧エピソードを読めることを確認する。再保存時に冗長キーが消えるのは意図的差分として記録し、旧バイナリへのダウングレード互換は約束しない |
| `ScoreBonusRule` | `MinusPerHandCard` が serde `snake_case` の文字列名で保存・ハッシュ化される | variant を改名・複製・並べ替えしない。入力元だけを変えるので、カード定義が同じなら `CardSet::content_hash` は不変 |
| `card_points` | プレイ済みカードの印刷点合計である不変条件 | C035 の -1/枚を `card_points`・`bonus_points` に書き戻さず、読み取り時の `card_bonus` にだけ加える |
| 2 人用 verified preset | 59 定義、content hash `6aedb36b…d43dd`。C035 は含まない | **採点 API 移行だけでは定義・枚数・ハッシュを変えない**。期待値を変更して合格させない |
| MCTS sample digest | `d0863f6c…f5f72`（2 人用 verified preset 由来） | 同上。採点入力の移行でサンプル分布は変わらない。変わった場合は意図しない差分として調査する |

`load_json` は `ENGINE_VERSION`（`CARGO_PKG_VERSION`）も照合するため、旧保存の読込互換を維持する移行 PR ではパッケージ版を不用意に変更しない。版を上げる場合は、旧版の明示的な移行アダプタと検証を別ゲートとして用意する。

C035 を `verified_band_c_cards()` / Registry へ正式登録する後続カードバッチでは、実際に変わる Registry・対象プールの digest をその PR で再導出し、2 人用 A/B preset の不変とは分けて記録する。

## 8. B133・採点前効果との境界（Issue #699 / PR #1145）

B133 のように基本カテゴリ計算より前へ資源を足す効果を `score_with_cards` の整数ボーナスへ混ぜてはいけない。一方、採点表示のたびに資源を付与すると二重付与になる。したがって処理順を次の境界に固定する。

```text
最終収穫・ラウンド終了・保留効果の完了
  → [#699: 採点前準備を全席について一度だけ解決]
  → 全席が共有する確定済み採点用状態（players + hand_counts）
  → 各席の基本カテゴリ → 本人・横断カードボーナス → 順位・タイブレーク
```

2026-12-13 に作成された未統合 PR #1145 は、#699 の設計案として **`Game::next_worker_or_round` の終局遷移で `resolve_pre_scoring` を全席へ 1 回実行し、野菜を `supply` へ永続化してから `finished = true` にする方式**を記録している。この方式は本書の A 案と次のとおり接続できる。

1. `resolve_pre_scoring` は `public.players` を確定させ、手札所在は変えない。完了後の `standings_for_game` は、その確定済み `players` と `hands[*].len()` から `ScoringInput` を作るだけなので、採点の純粋性・反復呼び出しのべき等性を保てる。
2. 全席の付与を終えてから採点を始めるため、D100 のカテゴリ上限や C135 のような全席条件が、準備済みの席と未準備の席を混ぜて読むことを防げる。
3. PR #1145 が「#622 の範囲を変えないため現行の `score_with_cards` / `standings_with_cards` 署名を維持する」としているのは、#699 側の作業分界である。#622 の目標 API を実装・統合するときは、#1145 の後続実装も `standings_for_game` / `ScoringInput` へ機械的に追随し、D6 で禁止した `&Player` だけの互換経路を復活させない。両 PR の変更ファイルは重ならないが、統合順にかかわらず最終的には本節のデータフローへ揃える。
4. #699 のレビューで永続化方式が変更され、所有型の採点スナップショットが選ばれた場合も、所有する準備済み `players` / `hand_counts` を先に作り、そこから借用する `Vec<ScoringInput>` を別に構築すれば同じ境界を満たす（自己参照構造体を作らない）。公式根拠・任意決定の再開・永続化の最終確認は #699 のゲートへ残し、本書が推測で上書きしない。

同じく未統合の PR #778 は席ごとの `effective` コピーを作る方式を含むため、統合時には全席共通の準備済み状態と本書の `ScoringInput` へ合わせる必要がある。PR #726 はテーブル入力を、PR #1128 は手札破棄の所在・枚数を、それぞれ最新 `main` 上で調整する。これら open PR の差分を本設計で実装済みとは扱わない。

## 9. 実装手順（後続 Rust PR への引き継ぎ）

### 9.1 第 1 段階: 採点コンテキスト移行（定義・プール不変）

1. `src/score.rs` に `ScoringInput`、検査付きの Game / Observation 構築 helper、`standings_for_game` を追加する。旧関数へ暗黙 `hand_len = 0` を残さない。
2. `src/cards/mod.rs` の `end_game_bonus` / `end_game_bonus_for_definitions` を `ScoringInput` 受領へ変え、`MinusPerHandCard` を `input.hand_len()` から計算する。既存 serde variant は維持する。
3. §3.4 の 9 本番呼び出しを `standings_for_game` へ集約し、API / Web はエラーを内部エラーとして扱う。カードなし順位への黙った fallback は禁止する。
4. `src/evaluation.rs` に `ActionProjection { player, hand_len }` を導入し、`project_play_card`、`action_value_with_details_variant`、`action_value_with_baseline`、`WeightedEvaluationPolicy` を接続する。
5. `Player.hand_size`、初期化、`card_zones.rs` の 2 代入、`c035_scores_minus_one_per_hand_card` での直接代入を除去する。`has_discarded_from_hand` と `prohibit_hand_discard` は採点用派生値ではないため、この段階では残す。
6. `score_with_cards` / `standings_with_cards` / `end_game_bonus*` の全テスト呼び出しへ明示的な枚数を渡す。C035 と無関係の fixture は `0` を明示し、実手札を使う回帰テストは `Game` / `Observation` 構築口を通す。
7. §10 の回帰・秘匿・保存・digest テストを実行し、同じ HEAD の Actions 全必須チェックを確認する。

### 9.2 第 2 段階: C035 の E2E 完成（複数カードバッチ）

採点基盤とカード登録を 1 つの広域 PR に混ぜず、Issue #530 の運用方針に従い、手札移動または終了時採点の共通仕組みを持つ複数カードバッチで扱う。

1. #1127 / PR #1128 の破棄所在・公開枚数・秘匿再構成の契約を先に確定し、C035 の破棄禁止と破棄履歴条件を本番 dispatcher / zone 移動へ接続する。
2. C035 の定義に `MaximumOccupations(0)`、`NoHandDiscard`、`ProhibitHandDiscard` を接続する。定義の重複を避けながら `verified_band_c_cards()` と `build_default_registry()` の通常経路から到達可能にする。2 人用 A/B preset には入れない。
3. 未マージ closed の PR #621 が意図した 5 契約（手札 3 → -3、手札 0 → 0、職業 1 → 不可、破棄済み → 不可、職業 0 + 木 1 → 可）を最新スキーマで再適用し、仕様 JSON の `test_case_ids` を同期する。さらに本書の実 Game / 4 人順位 / AI 投影ケースを Rust シナリオへ追加する。
4. 公式典拠の照合状態、配布プール適格性、E2E テストがそろうまで `implemented` / `tested` の完了昇格や verified 配布への追加を行わない。

## 10. 検証契約

### 10.1 採点・座席・順位

| ケース | 操作・初期条件 | 期待結果 |
|---|---|---|
| 枚数境界 | C035 所有者の手札を 0 / 3 / 7 / 14 / 15 枚にする | `card_bonus` が 0 / -3 / -7 / -14 / -15、`cards` は常に 7 を含む。14 で cap しない |
| 非所有者 | 他者が C035 を持ち、本人だけ手札が多い | 本人の `card_bonus` は 0。所有者の枚数だけが所有者に適用される |
| 初期配布・全プレイ経路 | 同一の最終 `CardState` を、engine の `move_card`、公開 `cards::play`、`hand_to_hand`、save/load/replay を経て作る | 経路にかかわらず最終 `hands[*].len()` から同じ得点になる（旧 `hand_size` 依存の回帰） |
| 4 人戦の席対応 | 基本得点を seat 0=20, seat 1=17, seat 2=20, seat 3=10、建築資材タイブレークを同値に揃え、seat 2 が C035 を所有 | seat 2 の手札 3 枚なら seat 1 と 17 点同率で rank 2、7 枚なら 13 点で rank 3。seat 0/1/3 の手札を 0〜14 枚で変えても seat 2 の得点は不変 |
| 入力不正 | players と hands / hand_counts の長さ不一致、seat id 不一致、本人 `hand.len()` と `hand_counts` の不一致 | `Err`。席の切り詰め・0 枚扱い・カードなし採点への fallback をしない |
| 冪等性 | 同一終局で API / Web / episode verify と同じ採点を 2 回呼ぶ | `Game`、`state_hash`、保存 JSON、得点がすべて不変 |

### 10.2 AI・秘匿・互換

- C035 所有者の手札 3 枚から、他の終了時ボーナスを持たない別カードを 1 枚出す投影で `card_bonus` が -3 → -2 となり、従来の重みなら評価差分へ +3.0 反映される。C035 自身を出すケースでもプレイ後枚数を使う。
- 他者の手札 ID・未配布 ID を同枚数の別 ID へ入れ替えても、`Observation` の公開部・`hand_counts`・C035 を含む採点・観測者の候補手順序が一致する。`Observation` JSON に全手札 `hands` / `undealt` / 他者 hand ID が出ないことを既存 privacy テストで確認する。
- PR #671 以降の非ゼロ `hand_size` を含む保存 JSON と記録済み `Observation` を新コードで読み、再演・初期 snapshot・`integrity_hash`・採点が一致することを確認する。再保存後に `hand_size` がないことも確認する。
- `cargo test --locked --test m6_verified_pool`、`cargo test --lib mcts::tests::sample_game_distribution_digest_is_stable`、2 人用 preset content hash、v5 fixture は**期待値を変えずに**合格する。
- 実装 PR では `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、対象単体・統合テスト、PR HEAD の Actions 必須ゲートをすべて成功させる。0 件実行を合格に数えない。

### 10.3 この設計 PR の検証範囲

本書を追加する非 Rust PR では、Markdown の相対リンク・コード参照・呼び出し棚卸しの再現スクリプト、JSON 仕様の既存 Python ゲート、変更パス制限だけをローカルで確認する。`cargo` は実行せず、最終結果は PR HEAD の GitHub Actions に記録する。

## 11. 未確定事項・典拠

- **C035 の手札減点そのもの**: 新たな分岐解釈は導入しない。本人の最終手札の全種別を数え、動的減点を `card_bonus` に置く設計上の分類だけを確定する。
- **採点前準備の永続化・任意選択・カード間順序**: 未統合 PR #1145 が終局時の 1 回付与による永続化案を記録している。公式照合・独立レビュー・実装証拠は Issue #699 のゲートで確定し、本書は全席準備後に採点する整合性境界と `ScoringInput` への接続だけを要求する。
- **C035 の公式照合と配布昇格**: 現在の `bga_checked` は第三者資料の照合状態である。公式カード／Consul Dirigens ルールの直接照合とプール適格ゲートを別途完了する。

参照ポインタ（外部資料の本文・画像はリポジトリへ取り込まない）:

- Issue #622、#699、#1127
- PR #503（棚卸し）、#621（未マージの契約修正案）、#671（現行 C035 暫定実装）、#726 / #778 / #1128（2026-12-13 時点の未統合差分）
- `data/bga-card-specs/C035.json`、`data/bga-card-tests/C035.json`、`data/bga-card-base-ledger.csv` の C035 行
- BGA wiki C035: https://agricola.cloudfree.jp/?p=3054 （第三者資料）
- 台帳記載の Consul Dirigens 公式ルール URL: https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf （本設計での再取得・転載なし）
