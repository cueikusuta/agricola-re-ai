# フェイズ境界トリガー5枚（B135/E088/E020/E023/E026）の実装可否調査

- 対象リポジトリ: `cueikusuta/agricola-re-ai`
- ブランチ: `arena/3fc304cd-agricola-re-ai`（基点 `main` = `3142d04`）
- 調査日: 2026-12-07
- 結論: **5枚のうち、このブランチで新規に実装したカードは 0 枚**。
  - E020 / E023 / E026 … オープン PR #679 が同一3枚を実装中のため対象外（第2章）。
  - B135 … `CardDefinition` と `CardEffect` は main に存在するが、効果は**休眠 no-op**。正しく実装するには「ラウンド境界の任意選択チャネル」が必要で、当該設計は Issue #712 で人間の決定待ち（第4章）。
  - E088 … 既存語彙に柵建設＋固定コストの表現が無く、同じくラウンド境界の決定チャネルが必要（第4章）。
- ただし、**印刷カード本文との照合（5枚）を実施し、不一致は 0 件**だった（第3章）。実装に進むための具体的な手順を第5章に残す。

## 0. 依頼との対応

| 依頼項目 | 対応 |
| --- | --- |
| 5枚を main の構成に合わせて新規実装 | 2枚は**設計変更が必要なため未実施**（AGENTS.md 第3項・`docs/agents/card-worker.md` 第4項）。理由と手順を本書に記載。3枚は他担当が実装中のため対象外 |
| 既存のラウンド開始／労働フェイズ終了トリガーの仕組みを実コードで確認し、同じ仕組みに載せる | `EventKind::RoundStart` / `dispatch_start_round`、`EventKind::WorkPhaseEnd` / `dispatch_work_phase_end` を実コードで確認（第4.1章）。**新規の仕組みは作っていない** |
| 重なる実装を作らない | 差分は本書と `src/cards/mod.rs` のドキュメントコメントのみ。トリガー機構・エンジン本体の変更は行っていない |
| 仕様 JSON の `review.status` を事前確認 | 5枚とも `bga_checked` かつ `unresolved_fields: []`。`needs_resolution` は無し（第1章） |
| 印刷本文との照合、BGA を正として仕様修正 | 5枚の BGA wiki カードページ（JA）の効果欄と台帳 `card_text` を全文比較。**完全一致**、仕様 JSON との食い違いも 0 件（第3章） |
| カードごとの Rust シナリオテスト | 実装したカードが 0 枚のため追加なし。`data/bga-card-tests/` は追加・変更していない |
| Hermes キュー・オープン PR の重複確認 | 実施（第2章）。E020/E023/E026 を対象外にした |
| ビルド・テスト実行と PR 本文への記録 | 第7章。ローカルゲート（fmt / clippy / 対象テスト / Python 3本）を実行し、全件の扱いは Actions に委ねる（AGENTS.md 第18項） |
| `target/` をコミットしない | 変更なし（`.gitignore` 済み） |

## 1. 対象5枚の状態（着手前）

| ID | 名称 | 仕様 `review.status` | `unresolved_fields` | 台帳 `implementation_status` | main のコード状態 |
| --- | --- | --- | --- | --- | --- |
| B135 | 栄養士 | `bga_checked` | `[]` | `not_started` | 定義あり・効果は休眠 no-op |
| E088 | 柵作りの達人 | `bga_checked` | `[]` | `not_started` | 定義なし（語彙なし） |
| E020 | 鉄のくわ | `bga_checked` | `[]` | `not_started` | 定義なし（PR #679 が実装中） |
| E023 | 養蜂場 | `bga_checked` | `[]` | `not_started` | 定義なし（PR #679 が実装中） |
| E026 | 日時計 | `bga_checked` | `[]` | `not_started` | 定義なし（PR #679 が実装中） |

`needs_resolution` のカードは 5枚に含まれない。したがって「`needs_resolution` のため対象外」という理由の除外は無い。

## 2. 着手前の重複確認（他担当の進行範囲）

### 2.1 方法

1. Hermes キューのカード一覧を取得（`status.json` の `cards`、116件）し、題名と `state` を全件走査して対象5枚の ID・日本語名（栄養士／柵作りの達人／鉄のくわ／養蜂場／日時計）と、境界系の語（労働フェイズ・ラウンド開始・準備フェイズ・帰宅・ラウンド終了・トリガー）で検索。
2. `gh pr list --state open`（129件）で各 PR の変更ファイルを取得し、`data/bga-card-specs/<ID>.json` の一致、および題名の ID 一致で対象5枚を検索。
3. `gh search prs` で各 ID の open/closed/merged 履歴を確認。

### 2.2 結果

| ID | 他担当 | 根拠 | 判断 |
| --- | --- | --- | --- |
| E020 鉄のくわ | **PR #679「Implement work phase end trigger cards」** | 差分に `id: "E020"` の `CardDefinition`（`src/cards/band_e.rs`）、`data/bga-card-specs/E020.json`、`data/bga-card-tests/E020.json`、`tests/ch07_work_phase_end_trigger_impl.rs` を含む | **対象外**（同一カードを二重実装しない） |
| E023 養蜂場 | 同上 PR #679 | 同上（`id: "E023"`） | **対象外** |
| E026 日時計 | 同上 PR #679 | 同上（`id: "E026"`） | **対象外** |
| B135 栄養士 | 実装中の担当は無し。ただし PR #619（open）が**実装ステータスのみ**変更予定（B135 を `in_progress` へ） | #619 の B135 に関する差分は、仕様 JSON の `review.implementation_status` 1行と台帳の `implementation_status` 1行のみ。`src/` のコード変更は含まない（PR 本文「第2章（反映）: 完了。8枚を更新（… B114/B135 = `in_progress`）」） | 除外しない（第4章の設計ブロッカーで未実装） |
| E088 柵作りの達人 | 無し | 全 open PR の変更ファイルに対象ファイルなし。Hermes キューにも記載なし | 除外しない（第4章の設計ブロッカーで未実装） |

### 2.3 重ならないことの確認（依頼文で指定された範囲）

- **PR #600 / #776 のラウンド開始時トリガー8枚（A076・A096・B070・B089・B110・B116・C103・E102）**: #776 の変更ファイルは上記8枚の仕様 JSON と `src/{card_events,cards/mod,cards/presets,engine,model,policy,registry}.rs`、`tests/card_scenarios/*`。対象5枚の ID は含まれない。イベント種別も、#776 は `EventKind::RoundStart` と新設の `EventKind::WorkPhaseStart`、#600 は round-start 系で、**E020/E023/E026 が使う `EventKind::WorkPhaseEnd`（#679）とは別地点**。
- **Hermes キュー「帰宅フェイズ・特定ラウンド終了時トリガー14枚」**（`t_9b3bbbd8`、`未実装`・`held`）: 帰宅／ラウンド終了境界であり、ラウンド開始・労働フェイズ終了とは別地点。
- **Hermes キュー「非収穫ラウンド終了時トリガー（交換・パン焼き・繁殖）5枚」**（`t_e19fcf17`、`未実装`）: 同上。対象5枚の ID はキュー本文に現れない。

以上から、**今回の対象のうち他担当と重なるのは E020・E023・E026 の3枚のみ**。

## 3. 印刷カード本文との照合（BGA を正とする）

### 3.1 方法

- 台帳 `data/bga-card-base-ledger.csv` の `card_text` 列（`source_url` 付き転記）と、その `source_url` が指す BGA アグリコラカード情報 wiki のカードページ（JA）の「効果」欄を**全文一致で比較**（5枚）。
- 同じ本文を `data/bga-card-specs/<ID>.json` の `effects` と突き合わせ、条件・回数・対象・数値（木材2/3→柵3/4、家畜1＋小麦1＋野菜1→食料5＋2点、労働フェイズ終了、ラウンド7/9）を1項目ずつ照合。

### 3.2 結果: 不一致 0 件（仕様 JSON の修正なし）

| ID | 台帳 `card_text` と BGA ページ | 仕様 JSON | 備考 |
| --- | --- | --- | --- |
| B135 | 一致（要約: 毎ラウンドの開始時に、家畜1頭・小麦1・野菜1をまとめて食料5と2点に替えられる） | 一致（`round_start` / `exchange` / `give`: `animal_of_owned_type` 1・`grain` 1・`vegetable` 1、`receive`: `food` 5・`points` 2 / `optional: true` / `every_round`） | `bga.eligibility` 3人=yes・4人=yes は台帳の `eligible_3/4=yes` と一致 |
| E088 | 一致（要約: 石の家住まいが条件で、毎ラウンドの開始時に木材2で柵3本、木材3で柵4本を建てられる） | 一致（`round_start` / 条件 `house_is: stone` / 効果は `other: may_pay_2_wood_for_3_fences_or_3_wood_for_4_fences`） | 効果 `operation` が語彙外の疑似値（第6章 P3-2） |
| E020 | 一致（要約: 労働フェイズ終了時、小麦の種と野菜の種の両スペースに自分の人物がいれば畑1を耕せる） | 一致（`after_work_phase` / `worker_on_space: grain_seeds`＋`vegetable_seeds` / `plow_field` 1 / `optional: true`） | 仕様は #679 が更新中（本ブランチでは未変更） |
| E023 | 一致（要約: 労働フェイズ終了時、ちょうど1つの農作物を畑1にまける） | 一致（`after_work_phase` / `grant_action: sow`・`fields: 1`・`exactly_one_crop: true` / 前提 `occupation_count: 4`） | 前提の職業4は BGA ページの条件欄と一致 |
| E026 | 一致（要約: ラウンド7と9の労働フェイズ終了時、人物を置かずに種まきアクションを行える） | 一致（`after_work_phase` / `round_in: [7, 9]` / `grant_action: sow` / `optional: true`） | 仕様は #679 が更新中 |

原文は台帳 `card_text` 列（`source_url` 付き・台帳層の例外）を参照とし、本書には転記せず要約のみを置く（AGENTS.md 第6項）。

**反例を探した範囲**: 上記5ページの「効果」欄全文（転記ではなくページ表示そのもの）／台帳 `card_text`（5行）／仕様 JSON の `effects` 全ステップ／`data/bga-card-tests/<ID>.json` の期待値。数値・タイミング・任意性・前提条件のいずれにも差分は無かった。E088 のみ、リポジトリ内の既存調査 `FREEBBUFF_RESEARCH.md`（第422〜431行）が「英語原文は *up to 3 or 4* で、ちょうどか最大かが割れる」と記録しており、BGA(A) の日本語本文（3本か4本）とは**読みの粒度が違う**。BGA を正とすれば「3 or 4 本」で確定だが、仕様 JSON には「ちょうど／最大」を表す語彙が無いため、実装時にどちらを採るかは語彙設計側の論点として残る。

## 4. 実装できない理由（設計変更が必要なため未実施）

### 4.1 既存のトリガー機構を実コードで確認した結果

- ラウンド開始: `Game::start_round`（`src/model.rs:1947`〜）が `crate::card_events::dispatch_start_round`（`src/card_events.rs:8575`〜）を呼ぶ。After フェーズの後、Interrupt フェーズの `Transition::Paused` だけを返し、**After フェーズの戻り値は破棄**している（`src/card_events.rs:8637-8658`）。`Game::start_round` 側も戻り値を `unwrap_or_else` で握りつぶす（`src/model.rs:2025-2034`）。
- ラウンド境界の決定は持てない: `Game::start_round` 冒頭で `self.pending.is_some()` を拒否（`src/model.rs:1939-1943`）。`DispatchContext` は `pause_permitted: false`（`src/card_events.rs:8616`）。`Continuation` は `None` / `PostWork` / `RoundSpace` のみ（`src/pending.rs:110-125`）。
- 労働フェイズ終了: `Engine::next_worker_or_round`（`src/engine.rs:2924`〜）が `dispatch_work_phase_end` を呼び、収穫→`dispatch_round_end`→`start_round` と進む。この地点は **PR #679 が決定つき（offer / decline 再開）に拡張中**であり、既存の `EventKind::WorkPhaseEnd` の索引は `src/registry.rs:181` 以降にある。

つまり「ラウンド開始」と「労働フェイズ終了」は実在するが、**ラウンド開始側には任意効果の解決窓が無い**。この不足は Issue #712「ch07 ラウンド境界の任意選択・アクション付与チャネル」として起票済みで、決定順・複数所有者の pending 共存・round 境界外への持ち越し禁止・保存再演ハッシュ・AI 観測の非公開情報排除の5点が未決定のままである。

### 4.2 B135 が「固定ポリシー自動適用」で実装できない理由

- 宣言済みテスト契約 `data/bga-card-tests/B135.json` は `B135-exchange`（accept して羊1・小麦1・野菜1→食料5・2点）と **`B135-declined`（decline して差分ゼロ）** を要求する。accept/decline の選択が表現できない以上、固定ポリシー（実行可能なら自動適用）では `B135-declined` を満たせない。#776 が採った「実行可能なら適用」方式（Issue #712 の P2 記録対象）をそのまま持ち込むと、この契約に違反する。
- 家畜1の「種類」も選択である（`Player::animal_count` は種類別で、羊／猪／牛のどれを渡すかで結果が変わる）。
- 現状のコードは、定義（`src/cards/presets.rs:2917-2940`、`CardRequirement::MinimumPlayers(3)` つき）と `CardEffect::StartRoundExchangeForFoodAndPoints`（`src/cards/mod.rs`）を持つが、`effect_condition_holds` が **`false`** を返し（`src/card_events.rs:2331`）、ハンドラ `handle_start_round_exchange_for_food_and_points` は `EffectResult::Resolved` を返すだけの**休眠 no-op**（`src/card_events.rs:7556-7571`）。`tests/ch06_round_start_gains.rs:205` の `b135_nutrition_expert_handler_integration` は**定義の形だけ**を検証しており、効果は検証していない。

### 4.3 E088 が実装できない理由

1. 既存語彙に「決まった木材コストで決まった本数の柵を建てる」効果が無い（柵関連は `AfterWorkerGainIfFencesAtLeastRound`・`PassiveRule::FenceWoodDiscount`・`FenceMaterialSubstitution` のみ）。
2. 柵は `Player::fences: BTreeSet<(u8,u8)>`（辺の集合）で、建設は「新しい辺の集合」を確定する必要がある（`fence_edges` / `fence_proposal` / `Detail`）。本数指定の建設は**配置の選択**を伴うため、決定チャネルが必須。
3. さらに `FREEBBUFF_RESEARCH.md:426-427` が「単独の3本で完全な牧場を作る必要があるか」「プレイしたラウンドから発動するか」を未確定としており、柵配置の合法性解釈に人間の判断が要る。推測で実装しない（AGENTS.md 第3項）。

### 4.4 対象外（実装しない）と決めた3枚

E020・E023・E026 は PR #679 が `EventKind::WorkPhaseEnd` 上に実装中（offer / decline の再開つき）であり、二重実装・競合を避けるため本ブランチでは**仕様 JSON も含めて一切触っていない**。

## 5. 実装手順（設計決定後に着手するための具体案）

`Continuation::RoundSpace`（`src/pending.rs:112`・`src/model.rs:2062-2091`・`src/model.rs:2525`）が「ラウンド開始後に決定を1件提示し、解決後に次の提示へ進む」既存の唯一の前例である。同じ形を流用するのが最小の追加で済む。

1. **設計決定（Issue #712 の完了条件 (a)〜(e)）** を人間が確定する。
2. `PendingKind` に提示用の1 variant（提示カード・選択肢列）を、`PendingResolution` に対応する1 variant（選択 index または decline）を、**enum 末尾に追加**する（serde 安定。`src/pending.rs:132`〜）。
3. `Continuation` に `RoundStartOffers { remaining: Vec<..>, then_reservations: bool }` を末尾追加し、`resolve_pending_and_resume` の `match continuation`（`src/model.rs:2519`〜）に腕を1本足す。解決後は残りの提示 → `queue_due_round_space()` の順に進める。
4. `Game::start_round` の `queue_due_round_space()` の直前に「提示の queue」を1回呼ぶ（`src/model.rs:2062` 付近）。`dispatch_start_round` 側は変更しない（既存機構をそのまま使う）。
5. ハンドラは `dispatch_start_round` の After フェーズから `EffectResult::Pending` を返せるようにし、`dispatch_start_round` の After フェーズ戻り値破棄（第6章 P3-1）を「Paused を返す」に直す。ここが #712 の決定に依存する唯一の点。
6. `PendingKind::default_resolution` に **decline** を追加し、headless の `apply` が従来どおり収束することを保証する（`src/pending.rs:296`〜、PR #392 の契約）。
7. B135: `data/bga-card-tests/B135.json` の3ケース（accept / decline / 家畜なし）と `E088` の3ケース（2木→3本／石の家でない／3木→4本）に対応する Rust シナリオテストを `tests/card_scenarios/` に置く。柵の配置は `fence_edges` で候補を列挙し、提示の選択肢として渡す。
8. 語彙表 `docs/bga-card-effect-vocabulary.md` に新 variant と `StartRoundExchangeForFoodAndPoints` の休眠解除を追記し、台帳・仕様 JSON の `implementation_status` を更新する。

## 6. 指摘一覧（重要度別）

- **P0: 無し。** 本ブランチはカード効果のコードを追加しておらず、既存挙動を変えていない。
- **P1-1: ラウンド境界の任意効果に決定チャネルが無く、B135・E088 を正しく実装できない。** 根拠は第4.1章（`src/model.rs:1939-1943`, `src/card_events.rs:8637-8658`, `DispatchContext.pause_permitted: false`）。設計は Issue #712 で未決。→ 本ブランチでは未実装とし、手順を第5章に残した。
- **P1-2: B135 の宣言済み契約 `B135-declined` は、固定ポリシー自動適用では満たせない。** 根拠は `data/bga-card-tests/B135.json` の `choose: decline` 手順と、#776 が採った自動適用方式。仮に自動適用で「実装済み」を名乗ると、契約と実装が矛盾する。
- **P2-1: B135 の `CardEffect` ドキュメントコメントが実装と食い違っていた**（「handler が付与資源を検証し、ポイントを即時加算する」と記述）。実際は `effect_condition_holds == false` かつ no-op。→ 本 PR でコメントを実態（休眠・Issue #712・契約未達）に修正。
- **P2-2: C064 の `CardEffect::StartRoundPlaceFoodOnNextRoundSpaces` のコメントも同様に実装と食い違っていた**（「handler が小麦の有無を確認し将来ラウンドの累積を更新する」）。実際は no-op。→ 本 PR でコメントを修正。B135 と同じ理由（ラウンド開始トリガーの決定チャネル不足）であり、同種の陳腐化が他にも残りうる。
- **P2-3: 台帳・仕様の状態と #619 の宣言が食い違う。** main の B135 は「定義はあるが効果は no-op」で、台帳 `not_started` は妥当。一方 open の PR #619 は B135 を `in_progress` に変更する。`in_progress` の定義（定義のみ／効果あり）を運用側で揃える必要がある。本ブランチでは台帳・仕様を変更していない（#619 との競合回避）。
- **P3-1: `dispatch_start_round` の After フェーズが `Transition::Paused` を破棄する潜在バグ。** 現状の round-start ハンドラは全て `Resolved` を返すため表面化していないが、将来 After フェーズで `EffectResult::Pending` を返すハンドラを足すと、`ctx.pending` に決定が残ったまま `start_round` が進み、`queue_due_round_space` が `"cannot queue a reservation while a decision is pending"` で失敗する（`src/model.rs:2063-2065`）。第5章の手順5で同時に直す。
- **P3-2: E088 の仕様 JSON の効果が語彙外の疑似値**（`operation: "other"`, `params: {action: "may_pay_2_wood_for_3_fences_or_3_wood_for_4_fences"}`）。BGA 本文との不一致ではないが、実装時に語彙追加が必要なことが読み取りにくい。実装 PR で語彙表と同時に整備する。
- **P3-3: E088 の人数適格が未確定**（台帳 `eligible_2/3/4 = unknown`、仕様 `bga.eligibility` も `unknown`）。`unresolved_fields` は空だが、プール投入条件として `unknown` のまま扱う必要がある。BGA 側の人数表記は今回のページ（効果欄）には無く、確定には cardlist 側の確認が要る。
- **P3-4: `tests/ch06_round_start_gains.rs` の `b135_nutrition_expert_handler_integration` は名前と内容が不一致**（handler を呼ばず、定義の形だけを検証）。休眠であることの回帰テストが無いため、誤って「実装済み」と読まれやすい。

## 7. 実行したビルド・テスト

| ゲート | コマンド | 結果 |
| --- | --- | --- |
| フォーマット | `cargo fmt --all -- --check` | **実行不可**（下記） |
| 静的解析 | `cargo clippy --locked --all-targets --all-features -- -D warnings` | **実行不可**（下記） |
| 対象テスト | `cargo test --locked --test ch06_round_start_gains` | **実行不可**（下記） |
| 仕様検証 | `python3 scripts/validate_bga_card_specs.py` | pass（`errors: []`） |
| ブロッカー | `python3 scripts/card_verification_blockers.py` | pass（`problems: []`） |
| 台帳整合 | `python3 scripts/validate_card_catalog.py` | pass（`errors: []`） |

Rust 側 3 本は、この実行環境に Rust ツールチェーンが入っていないため**ローカルでは実行できていない**（`cargo` / `rustc` が PATH・`~/.cargo/bin`・`/usr/local/cargo/bin` の何れにも無く、`find / -maxdepth 4 -name cargo -type f` も空。外部からの導入はこの環境の外向き通信制限で不可）。差分はコメントのみで挙動・型・serde 形を変えていないため、fmt / clippy / test の結論は GitHub Actions の結果で代替する（AGENTS.md 第18項）。

GitHub Actions（PR #810、HEAD `b9626f5`、run `47763068388`）:

| チェック | 結論 | run / job |
| --- | --- | --- |
| `rustfmt` | pass（7s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068388/job/146441917374 |
| `clippy`（`-D warnings`） | pass（31s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068388/job/146441917462 |
| `cargo test`（nextest, release, all-targets） | pass（3m43s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068388/job/146441917362 |
| `M1/M2/M7 seeded performance` | pass（1m30s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068388/job/146441917376 |
| `Pipeline gates (spec/catalog/blockers)` | pass（8s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068475/job/146441855600 |
| `CI required`（集約） | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/47763068388/job/146443499787 |

全件テスト（`cargo nextest --release --locked --all-targets`）と pipeline ゲートは AGENTS.md 第18項に従い GitHub Actions（`CI required` / `Pipeline Gates`）で確認し、PR 本文にチェック名・結論・run URL を記録する。

## 8. 変更ファイル

- `src/cards/mod.rs` … `StartRoundExchangeForFoodAndPoints`（B135）と `StartRoundPlaceFoodOnNextRoundSpaces`（C064）のドキュメントコメントを実装実態に修正（挙動変更なし）。
- `result-ch07-round-boundary-5cards.md` … 本書。

触っていないもの: `src/engine.rs` / `src/model.rs` / `src/pending.rs` / `src/card_events.rs` / `src/registry.rs` / 台帳 / 仕様 JSON / `data/bga-card-tests/` / `target/`。

## 9. 人間の決定が必要な点

1. Issue #712 の (a)〜(e)（決定順・複数所有者の pending 共存・round 境界外への持ち越し禁止・保存再演ハッシュ・AI 観測の非公開情報排除）の確定。これが決まれば B135 と E088 は第5章の手順で実装できる。
2. E088 の柵建設における「3本／4本はちょうどか最大か」「単独で牧場を完成させる必要があるか」「プレイしたラウンドから発動するか」（BGA 本文は「3本か4本」、英語原文は *up to*）。
3. B135 の `implementation_status` の運用（定義のみ = `in_progress` か `not_started` か）。
