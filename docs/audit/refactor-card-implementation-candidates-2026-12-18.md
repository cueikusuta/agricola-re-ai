# カード実装リファクタリング候補の調査と決定

- 実施日: 2026-12-18
- 基点: `main` = `7ca59c2475753b65ca9f91bfd9d90734de6d5382`（A034 剪定ばさみ 統合後）
- 対象: `src/cards/`、`src/card_events*`、`src/*_ops.rs`、`CardEffect` を扱う `src/**`
- 本書の性格: 調査・評価・意思決定の記録。コード・テスト・カード台帳は変更しない。
- 実装 Issue: #2116（C4）/ #2117（C1）/ #2118（C3a）/ #2119（C5）。実装結果は各 Issue と PR を参照。
- **制約（重要）**: 本調査環境には Rust ツールチェーンが無い（`cargo` / `rustc` 不在）。数値は静的解析と、既存の性能ベースライン `docs/perf/*.json` の引用である。ビルド・テスト・性能再測は未実行。実装時の可否は CI（rustfmt / clippy / nextest / M1・M2・M7）をゲートにする。

### 更新（main 取り込み後、2026-12-18）

本書の数値は基点 `7ca59c2` の静的実測である。実装ブランチでは `main` を `de057f8`（C113 / C124 / E139 / D125 / B166 / B111 追加、`#2122` の死コード削除）まで取り込んだため、以下を再測定した。

- 到達性（`scripts/audit_card_reachability.py`）: `ids=840 defined=361 orphan=1 reference_only=478 integration_tested=338 conflicts=5`。§4 の 360 / 479 / 337 は main のカード追加でそれぞれ **361 / 478 / 338** に動いた（分類ロジックは不変）。
- `Player` フィールド数は **86 のまま**（allowlist と一致）。
- main 側で `docs/card-implementation-diff.{json,md}` が 1 枚分（`code_cards` 487 対 488）古く、Python テスト `tests/test_card_impl_diff.py` が main 取り込み後の CI で失敗していた。本ブランチで同ファイルを再生成して解消した（カード定義そのものは変更していない）。
- 並行セッションの調査 `result-card-refactor-selection-2026-12-18.md`（dispatch ラッパ爆発・死コード）は main に統合済みで、その PR-1（死コード削除、約 149 行）は `#2122` として実装済みである。本書の C7（死コード）はこの時点で完了しており、C2（dispatch 入口の整理）は先方の PR-2 系列と重なるため、実装は先方の計画に委ねる。

---

## 0. 結論

カード実装の残作業は **511 枚**（台帳 `not_started`）あり、**1 枚あたりの変更面の広さ**が最大のコストである。効果の全面データ駆動化は保存・ハッシュ・再演の制約から今は着手しない。代わりに次の 3 つのリファクタリングと 1 つの測定を先に実施する。

1. **実装状態と配線到達性を機械で数えられるようにする**（C4）
2. **効果メタデータの重複を 1 箇所に寄せる**（C1）
3. **`Player` をこれ以上太らせない**（C3a）
4. **カードあり探索の固定費を測って原因を特定する**（C5、測定のみ）

いずれも「保存形式を変えない」「カード供給を止めない」「並行セッションを壊しにくい」という制約を満たす。C5 の実装（`Arc` 化・索引化）は測定結果に条件付け、今は決めない。

| 優先 | 候補 | 種別 | 判断 |
|---:|---|---|---|
| 1 | C4 カード実装到達性の単一ソース化 | ツール＋明示メタデータ | **採用（PR-1）** |
| 2 | C1 効果メタデータ（phase/tag）の一元化 | コード | **採用（PR-2）** |
| 3 | C3a `Player` 新規カード専用フィールドの凍結 | 規約＋ゲート | **採用（PR-4）** |
| 4 | C5 カードあり探索の固定費の測定（sample_game / observation） | 測定 | **採用（測定のみ、PR-5）** |
| 5 | C2 dispatch エントリのコンテキスト化 | コード | **条件付き採用（PR-3、1 入口ずつ）** |
| 6 | C6 テストバイナリ統合 | テスト構成 | 保留（小規模パイロット） |
| 7 | C8 テスト専用オラクルの `cfg(test)` 化 | 小さな整理 | 随時 |
| 8 | C3b 既存 `Player` フィールドの移行 | 状態モデル | 保留（長期） |
| 9 | C7 `*_ops.rs` の一括再編 | 構成 | 保留（漸進） |
| 10 | C9 `CardEffect` の全面データ駆動化 | アーキテクチャ | **却下（現時点）** |
| 11 | C10 AI ポリシーの enum 依存除去 | レイヤ分離 | **却下（評価基盤の後）** |

決定ルールは §4 の優先度式（採用 ≥ 4.0 / 条件付き 3.5–4.0 / 保留 2.5–3.5 / 却下 < 2.5。C9 は戦略判断で却下）。

---

## 1. 調査方法

コードを読み、次の指標を静的解析で求めた（再現コマンドは §10）。

1. 規模: ファイル数・行数、カード関連領域の占有率
2. 1 枚あたりの編集面: カード ID が本番コード・テストの何ファイルに現れるか
3. 効果分類の重複: `CardEffect` を走査する大きな `match` の本数・腕数・網羅性（`_ =>` の有無）
4. 配線到達性: `*_ops.rs` の公開関数・モジュールが、テスト以外の本番コードから参照されているか
5. 状態モデル: `Player` のフィールド数と、カード固有フィールド・`serde(default)` の数
6. テスト構成: `#[test]` 数、統合テストバイナリ数、`Game::apply` を通すファイル数
7. 記録の整合: 台帳・仕様 JSON の `implementation_status` と、既存ゲートの `defined_cards`
8. 既存の性能実測: `docs/perf/baseline-*.json`（2 本）の `observation` / `sample_game` / `clone` / `definition_lookup`

静的解析の限界は §9 にまとめた。特に「到達性」はモジュール名の参照有無による近似であり、テスト専用ヘルパーを「未配線」と数える（意図的にそう定義している）。

---

## 2. 現状スナップショット

### 2.1 規模 — Rust の約半分がカード関連

| 区分 | ファイル | 行数 | src 占有率 |
|---|---:|---:|---:|
| `src/cards/`（定義・`CardEffect`・`CardSet`） | 10 | 38,096 | 19.4% |
| `src/card_events*`（フェーズ走査・解決・条件） | 14 | 24,105 | 12.3% |
| `src/*_ops.rs`（章別ヘルパー） | 91 | 35,178 | 17.9% |
| `src/card_*.rs`（ゾーン・保持・山札など） | 12 | 4,596 | 2.3% |
| **カード関連 合計（重複なし）** | **127** | **101,975** | **52.0%** |
| `src/` 全体 | — | 196,205 | 100% |

効果の実行正本は Rust の型付き効果であり（`docs/card-engine-v2-design.md`）、仕様 JSON は実行正本ではない。この方針は維持されている。

### 2.2 1 枚あたりの編集面

- `band_*.rs` に定義されたカード: **273 枚**（A 80 / B 68 / C 28 / D 43 / E 54）
- カード ID が現れる**本番**ファイル数: 平均 **4.67**、中央値 **4**（120 枚が 5 ファイル以上）
- カード ID が現れる `tests/` ファイル数: 平均 1.44、中央値 1（**59 枚は `tests/` に一切現れない**）
- 1 枚の定義（`CardDefinition` リテラル）は 20〜30 行で、定義自体は小さい。コストは「定義以外の配線・分類・テスト」にある。

### 2.3 効果分類の重複 — 280 変種に対して約 280 腕の `match` が 4 本

`CardEffect` は **280 変種**、enum 本体は **2,372 行**。`band_*.rs` の定義で使われる 197 変種のうち **131 変種は 1 回しか使われない**（カード固有の語彙）。

`CardEffect` を走査する大きな `match`（10 腕以上）は 9 本。うち **`_ =>` を持たない（=変種追加時に必ず編集が要る）もの**は次の 4 本:

| 関数 | 腕数（`CardEffect::` 参照） | 行数 | 役割 |
|---|---:|---:|---|
| `cards/mod.rs::public_tag` | 281 | 536 | 公開タグ（ドラフト AI カタログ） |
| `card_events.rs::effect_phase` | 282 | 405 | 発動フェーズ（Replace/Before/After/Interrupt…） |
| `card_events/conditions.rs::effect_condition_holds` | 284 | 1,017 | 発動条件 |
| `registry.rs::add_card` | 282 | 約 570 | 静的イベント索引（`EventKind`） |

さらに `_ =>` 付きだが全変種を列挙しているものが 4 本:

| 関数 | 腕数 | 備考 |
|---|---:|---|
| `card_events/resolve.rs::resolve_effect` | 286 | 未処理は `Resolved` で無言の no-op |
| `policy.rs::card_priority` | 281 | AI 方針が全効果型を直接知る |
| `registry.rs::validate_structure` | 281 | 値域・整合性検査 |
| `cards/mod.rs::validate` | 281 | 値域・整合性検査 |

`CardEffect` を走査する `match` は全体で **63 本**。変種を 1 つ足すと、少なくとも 4 本の網羅 `match` と複数の wildcard `match` を同時に直す。**コンパイルは網羅漏れを防ぐが、分類の誤り（間違ったフェーズ・間違ったイベント種別）は防がない。**

この構造の実害は監査記録に現れている:

- A157 ボヘミアン: 本番 `Game::start_round` が `public.used` を消してから dispatch するため**本番では常時不発**。単体テストは集合を直接渡すため通る（`docs/audit/deepai-test-audit-deck-a.md` §5.2）。
- A037: 効果が空のままプールに入り「買っても何も起きないカード」が配られる。
- 人数制限の表現が「定義内の前提」「プール生成条件」「プリセット除外」の 3 方式に分裂（同 §4）。

### 2.4 状態モデル — `Player` が 86 フィールド、うち 54 がカード由来

| 指標 | 値 |
|---|---:|
| `Player` のフィールド数 | **86** |
| ドキュメントコメントにカード ID を含むフィールド | **54** |
| `#[serde(default...)]` 属性 | **73** |
| `model.rs` の外から書き込まれるフィールド | **52** |

各フィールドは `skip_serializing_if` で「未使用時は JSON に出さない」ことで LOG_VERSION=5 の `state_hash` を保ってきた（PR #327/#371 パターン）。互換性を守る一方で、**カード 1 枚ごとに `Player`・保存形式・ハッシュ・検証の設計判断が発生する**。

`PassiveRule` の適用は 3 箇所に重複する（`card_events.rs` 60 参照 / `card_events/legacy.rs` 59 参照 / `cards/mod.rs` 74 参照）。`legacy.rs` は現在テスト専用で、本番経路ではない。

### 2.5 テスト — 3,569 テスト、279 統合テストバイナリ、82% がカード言及

| 指標 | 値 |
|---|---:|
| `#[test]`（`src/` 内） | 1,615 |
| `#[test]`（`tests/`） | 1,954 |
| `tests/*.rs`（直下） | 279（サブディレクトリ込み 289） |
| 統合テスト行数 | 90,303（うちカード ID を含む 74,468 = 82%） |
| `src/` 内のテストモジュール行数 | 39,687 |
| 1 カードあたりのテスト層 | 単体（band ファイル内）＋統合（`tests/<id>_*.rs`）＋シナリオ（`tests/card_scenarios/`）の 3 層が典型 |

- `Game::apply` を通すテストファイルは 171 / 289。一方、`dispatch_*` を直接呼ぶファイルも 55 あり、**本番経路を通らない配線確認テスト**が残る（A157 型を検出できない）。
- Cargo プロファイルのコメントにもある通り、**100 個超のテストバイナリ**のコンパイル・リンクが CI テストジョブ（43〜53 秒）の主要コストである。現在の統合テストは 279 バイナリ。

### 2.6 実装状況の記録 — 「定義」の数え方が実態と一致していない

| 指標 | 値 |
|---|---:|
| 台帳・仕様 JSON の合計 | 840 |
| `not_started` / `in_progress` / `implemented` / `tested` | 511 / 37 / 130 / 162（implemented+tested = **292**、in_progress 込みで 329） |
| 既存ゲートの `defined_cards`（本番テキスト中の `"X###"` 文字列の種類数） | **537** |
| `CardDefinition` の `id:` 行で確認できる ID | **360**（band 273 / presets 57 / counter 21 / animal_holding 9。1 枚は重複定義） |
| 定義を含む本番ファイル | **9**（band 5 + presets / counter_cards / animal_holding / post_play_destination） |
| `verified_*` collector | **28** 本（うち `verified_exchange_cards` と `verified_b_onplay_simple_cards_extended` は未接続） |
| `*_ops.rs` のうち、テスト以外の本番コードから参照されないモジュール | **68 / 91**（19,087 行、うち本番部 14,102 行） |
| そうした未配線モジュールが参照するカード ID | **31**（うち band 外 29、band 内 2） |

3 つの数（537 / 360 / 329）は別のものを数えている。

- **537 → 360 の差（177）**は「文字列としては出るが `CardDefinition` の定義がない ID」。match 腕、定数表、プール除外リスト、`source_card_id` のような参照フィールドがここに入る（実際、`id:` を行頭一致で絞らないと `source_card_id:` を誤って定義と数える）。
- **360 の内訳**を台帳と突き合わせると、`not_started` **132** / `in_progress` 34 / `implemented` 80 / `tested` 114。つまり **166 枚（46%）はコードがあるのに台帳では未着手または進行中**である。
- 逆に、台帳が implemented/tested とする 292 枚のうち `id:` 行で確認できるのは **194 枚**で、残り **98 枚**は静的解析では定義を特定できない（`presets.rs` の `occupation("A001", …)` のような ID を引数で渡すヘルパー経由など）。定義数の下限である。

`docs/rust-effect-migration.md` §5.3 が `defined_cards` の過大評価を認めているが、実態は「過大評価」より**三者不一致**である。どれが正しいかは静的解析では決められない。レジストリが実際に返す ID 一覧を CI で出力すれば一意に決まる（PR-1b）。

二重定義も 5 枚ある。

- 未接続 collector の `verified_b_onplay_simple_cards_extended` が、`verified_band_b_cards` と **B054 / B117 / B151 / B160** を重複定義している。現状は未接続なので実害はないが、接続した瞬間に重複登録になる。
- **B001** は `band_b.rs`（`PostPlayPassLeft` を含む）と `post_play_destination.rs`（テスト専用ヘルパー、含まない）に**内容の異なる定義**がある。本番は前者を使うが、後者を使う単体テストは本番と別のカードを検証している。A157 と同じ「テストは通るが本番と違う」型のリスクである。

カード実装が主作業である以上、この不一致は経済性に直結する。実際に 2026-12-11 には台帳と仕様 JSON の 67 枚（追補で計 88 枚）の不一致を是正する作業が発生している。

### 2.7 カードあり性能の既存実測（引用）

`docs/perf/baseline-*.json` には **カード 30 枚**のシナリオ（`cards_2p_*`）が 6 本ある。2 本のベースラインは実行環境が異なるため、絶対値ではなく同一ベースライン内の比で読む。

`baseline-385fe26…`（2 人・後半、カードなし vs 30 枚）:

| 指標 | カードなし | カード 30 枚 | 倍率 |
|---|---:|---:|---:|
| `observation()` 中央値 | 0.21 µs / 11 alloc | 2.81 µs / 106 alloc | 13x |
| `sample_game()` 中央値 | 10.11 µs / 99 alloc | 48.94 µs / 465 alloc | 4.8x |
| `Game::clone` 中央値 | 42.71 µs / 1,121 alloc / 162 KB | 49.40 µs / 1,287 alloc / 168 KB | 1.2x |
| `apply_search` 中央値 | 47.80 µs | 60.39 µs | 1.3x |
| `definition()` 1 回 | — | 平均 0.045 µs / 最悪 0.084 µs | — |

- **`sample_game` がカードありで約 5 倍**（+38 µs、+366 alloc）になるのが、測定済みのカード由来コストとして最大。ただし内訳（定義クローン・手札分配・`search_from_parts`・公開状態検証のどれが支配的か）は未特定である。
- **`observation()` は約 13 倍**。`Observation` が `card_definitions: Vec<CardDefinition>` を丸ごと clone するため（`model.rs:2612`）、カード数に比例して増える。
- **`definition()` の単発コストは 0.084 µs で、支配的ではない**。したがって「`CardSet` を索引化すれば速くなる」という仮説は、単発測定では支持されない。dispatch 内の反復回数は別途測る必要がある。
- 4 人後半では `Game::clone` が 84 µs / 2,173 alloc / 313 KB。`Player` 86 フィールドのクローンコストは無視できない（ISMCTS は `world.game.clone()` をシミュレーションごとに行う）。

いずれもカード 30 枚時点の値であり、カードが 280 枚に増えたときのスケーリングは未測定である。

---

## 3. 候補

以下、C1〜C10。根拠の数値は §2 のとおり。

### C1. 効果メタデータ（phase / public tag）の一元化

- **内容**: `CardEffect` の 1 変種につき 1 行のメタデータ（発動フェーズ、公開タグ）を 1 箇所に集約し、`effect_phase()` と `public_tag()` をそこから導出する。網羅 `match` が 2 本から 1 本になる。イベント索引（`EventKind`）は 1 効果が 0 個・2 個の種別を持つ例や payload 依存（`PlowFieldTrigger`）があるため、無理に 1:1 化しない。
- **効果**: 変種追加時の必須編集が 4 本 → 3 本。重複行 約 500〜600 行削減。フェーズとタグの食い違いを構造的に防ぐ。
- **制約**: enum の形・serde 名・`content_hash` は変えない（保存・再演互換）。
- **工数**: 0.5〜1 日。リスクは低いが、`cards/mod.rs`・`card_events.rs`・新規 1 ファイルを同時に触るため並行セッションとのコンフリクトに注意。
- **実装済み（#2117）**: `src/card_effect_meta.rs` に `EffectMeta { phase, tag }` と 285 行の表（main の B165 追加後）を置き、`effect_phase()` と `public_tag()` は `meta()` への委譲にした（`TriggerPhase` は同モジュールへ移設し `card_events` から再エクスポート、serde 名は不変）。payload 依存の 2 件（`Passive` / `PlowField`）だけ `passive_phase` / `plow_phase` に残す。`data/card-effect-meta.json` に 285 行（うち payload 依存 2 行）を凍結し、`scripts/audit_card_effect_meta.py` が網羅性・タグ命名・凍結内容を検査する。ネット行数は −498 行（`card_events.rs` −423、`cards/mod.rs` −535、新規 +460、整形後 +1093）。

### C2. dispatch エントリのコンテキスト化（ラッパー爆発の解消）

- **事実**: `src/card_events/dispatch.rs` に 76 個の `*_with_*` 関数。最大引数は **31 個**（`dispatch_after_worker_with_board_context_and_accumulations`）、`#[allow(clippy::too_many_arguments)]` はリポジトリ全体で 64 箇所（うち 31 が dispatch.rs）。`DispatchContext<'a>` は既に存在し（`card_events.rs:498`、222 参照）、resolve 層は既にこれを使う。エントリ層だけが生引数のまま。
- **効果**: 文脈追加のたびに新しいラッパーと全呼び出し元の修正が要る構造を止める。可読性・テスト容易性・レビューコストの改善。
- **制約**: 47 箇所の外部呼び出し（6 主要ラッパー）を機械的に移行。借用チェッカとの格闘が起こり得る。
- **工数**: 2〜3 日。リスク中。**1 入口（after_worker 系）ずつ**行う。

### C3a. `Player` 新規カード専用フィールドの凍結

- **内容**: 今後、カード固有の永続状態を `Player` の新フィールドとして追加しない。既存の `persistent_effects` / `card_fields` / `card_animal_holdings` のような**型付き拡張スロット**に寄せる。加えて `model.rs` の `Player` フィールド一覧を Python ゲートで検査し、許可リスト外の追加を CI で落とす（`scripts/check_bga_card_status_consistency.py` と同じ方式）。
- **効果**: 保存形式・ハッシュ・`Player` クローンコストの増加を止める。カード 1 枚ごとの設計判断を「拡張スロットに何を入れるか」に縮小。4 人後半の clone が 84 µs / 2,173 alloc という実測は、状態の肥大が探索の固定費に効くことを示す。
- **工数**: 0.5 日（ゲートと文書）。リスク低。既存 86 フィールドの移行は含めない（C3b）。

### C3b. 既存 `Player` フィールドの派生化・移行（保留）

- **内容**: `has_homekeeper` / `has_sleeping_corner` / `has_conservator` のような「プレイ済みカードから再導出できる」フラグを読み取り時に導出する。
- **なぜ保留か**: 保存 JSON のバイト一致（`state_hash`）が要求され、フィールド削除は移行アダプタと二重読みを伴う。効果に対して工数が大きく、リスクも高い。C3a で「増やさない」を先に固定する。

### C4. カード実装到達性の単一ソース化（ツール＋明示メタデータ）

- **内容**: カード ID ごとに次の 4 状態を機械判定して 1 つのレポート（JSON/Markdown）にする。
  1. `defined`: `build_default_registry` から到達する collector で定義されている
  2. `wired`: `CardEffect` が `resolve_effect` / `effect_condition_holds` のいずれかで処理される
  3. `integration_tested`: `tests/` で `Game::apply` / `Game::start_round` / 実収穫を通すテストがある
  4. `helper_only`: 未配線モジュールにのみ現れる（実装ではない）
- 既存の文字列スキャンは残し、**第 2 の軸**として追加する。最初は情報提供（fail しない）、安定後にゲート化する。
- **効果**: 537 / 360 / 329 の三者不一致を、ID ごとに 1 つの状態へ落として説明可能にする。未配線 68 モジュール（31 ID 参照）と二重定義（現状 5 枚）を可視化し、偽の完了と重複実装を防ぐ。**本体は Rust を触らないので安全**（任意の 1b のみ数行の Rust 変更）。
- **工数**: 1〜2 日（スクリプト＋単体テスト＋CI 接続＋文書）。リスク低。

### C5. カードあり探索の固定費の特定（採用、測定のみ）

- **事実**: `sample_game` がカードありで約 5 倍（+38 µs / +366 alloc）。`observation()` は約 13 倍。`definition()` 単発は 0.084 µs。カードなし 4 人後半の `Game::clone` は 84 µs。
- **なぜリファクタリングしないか**: 現時点で**原因が特定できていない**。「定義クローンが原因」と仮説を立てることはできるが、`observation()` の定義 clone は 2.8 µs であり、`sample_game` の +38 µs を説明しない。原因を特定せずに `Arc` 化や索引化へ進むのは、このリポジトリの「測定なしに速度を主張しない」方針に反する。
- **次の一手（測定）**:
  1. カード 30 / 120 / 280 枚のシナリオを `perf_baseline` に追加し、`observation` / `sample_game` / `clone` のスケーリングを測る
  2. `mcts_profile --hotpath` のコンポーネント計測に、`sample_game` 内部の内訳（定義 clone / 手札分配 / `search_from_parts` / 検証）を一時的に足して切り分ける
  3. dispatch 1 回あたりの `definition()` 呼び出し回数を計測する
- **実測結果（2026-12-18、#2119 / PR-5、`docs/perf/card-scaling-2026-12-18.md`）**: 定義数 59 / 60 / 120 / 280 の初期局面で、`sample_game` は 21.7 / 21.2 / 52.7 / **161.9 µs**、`observation` は 5.8 / 5.6 / 12.3 / **32.7 µs**、`definition()` 単発は 0.056 / 0.057 / 0.104 / **0.230 µs**。カード由来コストは固定費ではなく **定義数におおむね比例**して伸びる（`definition()` の伸び 4.1 倍 ≈ 定義数比 4.7 倍）。一方 `clone` は 59 枚でも後半局面で 47.4 µs と、局面の複雑さの寄与が支配的である。
- **実装に進む条件**: `sample_game` または `observation` のカード由来コストが探索 1 手の **10% 以上**を占め、かつ原因がカード定義の共有で解消できると確認できた場合（実測はこれを「満たす見込み」にしたが、探索 1 手の内訳と呼び出し回数は未計測）。`Observation` を `Arc<CardSet>` 化しても JSON 形（`card_definitions` 配列）は custom serde で維持できるため、実装自体は可能。

### C6. テストバイナリ統合（保留）

- **内容**: 279 個の統合テストバイナリをデッキ単位（A/B/C/D/E など 10〜20 個）に統合し、コンパイル・リンクの固定費を下げる。
- **効果**: CI テストジョブ（43〜53 秒）の短縮可能性。ただし nextest はバイナリ単位で並列化するため、統合しすぎると並列度が落ちる。**測ってから**。
- **なぜ保留か**: `tests/` は保護パスで並行セッションとの衝突が大きく、`scripts/run_spec_tests.py` がテストファイル名で対象を絞る前提にも影響する。まず C 帯 41 ファイルだけのパイロットで時間を測る。

### C7. `*_ops.rs` の一括再編（保留）

- **事実**: 91 ファイルが `field_crop_batch2/3/4`、`hard_cluster_5/7`、`pass_left_*`、`space_transfer_group_a/bc1/c2/d/de` など**タスク・章番号由来の名前**で並ぶ。発見性が低く、同じ領域（畑・左隣・後手番の反応）が複数ファイルに分散。
- **なぜ保留か**: モジュールパスは公開 API でテスト・文書が参照する。一括改名は差分が巨大で並行作業を壊す。**触ったファイルだけ領域名へ寄せる**漸進方式にする。

### C8. テスト専用オラクルの `cfg(test)` 化（随時）

- **事実**: `src/card_events/legacy.rs`（518 行）は本番コードから呼ばれず、差分テストのオラクルとしてテストから使われる。テスト専用の第 2 実装が常時コンパイルされている。
- **効果**: 本番バイナリとコンパイル時間の削減、誤用防止。差分テストという意図は `#[cfg(test)]` でも保てる。
- **工数**: 1 時間。リスク低。

### C9. `CardEffect` の全面データ駆動化（却下）

- **内容**: `docs/card-engine-v2-design.md` の目標（`Condition` / `Ability` / `EffectOp` / `Modifier`）へ全面移行し、280 変種の enum を解体する。
- **却下理由**:
  - `CardEffect` は serde で保存・`content_hash` に直接入る。enum の形と名前の変更は、LOG_VERSION=5 のハッシュ・既存セーブ・再演・プール digest に波及する。
  - 280 変種の意味を移し替える大規模変更は、**カード供給（残り 511 枚）を数週間止める**。
  - 効果の意味は既に Rust の型で表されており、問題は「分類の重複」であって「表現力の不足」ではない。C1/C2 で大半の痛みは取れる。
- **再検討条件**: C1/C2/C3a 完了後も変種追加コストが高い場合、かつカードあり評価基盤が整った場合に、章単位で段階移行する。

### C10. AI ポリシーの enum 依存除去（却下）

- **事実**: `policy.rs::card_priority` は 281 腕で全効果型を直接知る。AGENTS 第 7 項「ルールエンジンから AI を独立させる」に反する結合。
- **却下理由**: 挙動変更であり、カードありの強さ評価（首位率・95% CI）が現状できない。C4 のメタデータ整備後に、公開タグ＋汎用評価へ置き換える別タスクとする。

---

## 4. 評価

### 4.1 評価軸と式

- **重要性 I**（1–5）: 正しさ・拡張性・保守性への影響。5 = 構造的欠陥の温床。
- **緊急性 U**（1–5）: 残り 511 枚の作業に対する時間的影響。5 = 今進めるほど複利で効く。
- **効率性 E**（1–5）: 工数に対する削減効果。5 = 数時間で恒久的に効く。
- **経済性 $**（1–5）: CI・レビュー・エージェント工数・実行性能への波及。5 = 広く効く。
- **リスク R**（1–5、5 = 安全）: 保存互換・並行セッション・挙動変更の危険度の逆数。

優先度 = `0.30·I + 0.25·U + 0.20·E + 0.15·$ + 0.10·R`
採用 ≥ 4.0 / 条件付き 3.5–4.0 / 保留 2.5–3.5 / 却下 < 2.5（C9 は戦略判断で却下）

### 4.2 スコア

| 候補 | I | U | E | $ | R | 優先度 | 判定 |
|---|---:|---:|---:|---:|---:|---:|---|
| C4 実装到達性の単一ソース | 4 | 5 | 4 | 5 | 5 | **4.50** | 採用 |
| C1 効果メタデータ一元化 | 5 | 5 | 3 | 4 | 4 | **4.35** | 採用 |
| C3a `Player` 凍結 | 5 | 4 | 4 | 4 | 4 | **4.30** | 採用 |
| C5 カードあり固定費の測定 | 3 | 4 | 5 | 5 | 5 | **4.15** | 採用（測定のみ） |
| C2 dispatch コンテキスト化 | 4 | 4 | 3 | 4 | 3 | **3.70** | 条件付き採用 |
| C6 テストバイナリ統合 | 3 | 3 | 2 | 5 | 4 | 3.20 | 保留 |
| C8 legacy の `cfg(test)` 化 | 2 | 2 | 5 | 3 | 5 | 3.05 | 随時 |
| C3b 既存フィールド移行 | 4 | 2 | 1 | 3 | 2 | 2.55 | 保留 |
| C7 ops 一括再編 | 3 | 2 | 2 | 3 | 3 | 2.55 | 保留 |
| C9 全面データ駆動化 | 5 | 1 | 1 | 3 | 1 | 2.50 | 却下 |
| C10 ポリシー分離 | 3 | 1 | 1 | 3 | 2 | 2.00 | 却下 |

C5 は「測定」としては 4.15（既存ハーネスを使うだけ・コード変更なし）だが、実装（`Arc` 化・索引化）の可否は測定結果に条件付けする。C5 を実装込みで採点すると E=2 / R=3 となり 3.3 程度に下がるため、**測定だけ先に実施**する。

### 4.3 なぜこの順か

1. **C4 が最初**。安い・安全・効く。Rust を触らず、カード供給の意思決定（次に何を実装するか、何が本当に未実装か）を直接改善する。残り 511 枚の優先順位付けは、誤った実装状況の上では最適化できない。
2. **C1 が 2 番目**。変種追加の固定費を下げ、フェーズとタグの食い違いを防ぐ。挙動は変えず、保存・ハッシュにも触れない。
3. **C3a が 3 番目**。「新しいことをしない」規約なので独立に安く入れられる。`Player` の肥大は保存・性能・検証のすべてに複利で効く。
4. **C5 は測定だけを先に行う**。既存ベースラインでカードありの固定費（`sample_game` 4.8 倍、`observation` 13 倍）は確認できたが、原因が未特定。測定は安く、結果が次の性能投資の可否を決める。測定なしの最適化は方針に反する。
5. **C2 は条件付き**。効果は高いが借用チェッカとの調整が必要で、1 回の変更が大きい。C1 の後、`after_worker` 系 1 入口だけで実施し、CI とレビュー負荷を見て継続を判断する。
6. **C9 を今やらない**。最大の効果を持つが、保存互換とカード供給を止める。C1/C2 で痛みの 8 割は取れる見込み。

---

## 5. 実行計画（1 候補 = 1 Issue = 1 ブランチ = 1 PR）

### PR-1: カード実装到達性レポート（C4）

- **追加**: `scripts/audit_card_reachability.py`、`tests/test_audit_card_reachability.py`、`docs/rust-effect-migration.md` への節追加、`docs/audit/card-reachability-<date>.json`
- **判定**:
  - `defined`: `build_default_registry` が呼ぶ `verified_*` 群（推移的に）に ID 定義がある
  - `helper_only`: ID が未配線モジュールにのみある
  - `wired`: 定義された `CardEffect` が `resolve_effect` / `effect_condition_holds` の腕に現れる
  - `integration_tested`: `tests/` で ID と `Game::apply` / `Game::start_round` / 収穫呼び出しが同一ファイルにある
- **精度の担保（任意の 1b）**: 既存の `card_pool_report` は CI でビルド・実行されている。ここに `defined_card_ids`（`default_registry()` の全 external ID）を追加出力し、Python の静的判定と突合する。Rust 変更は数行で、真の定義集合を CI で得られる。
- **受入条件**:
  - 840 ID すべてが 1 つの状態に分類され、合計が 840 と一致する
  - `defined` と `helper_only` の重複、および同一 ID の複数定義（現状 5 枚）を `conflict` として列挙する
  - `--self-test` が通り、判定規則のフィクスチャを含む
  - 実行時間 3 秒以内、ネットワーク不要
  - 既存 `validate_bga_card_specs.py` の結果を変えない（情報提供のみ）
- **工数**: 1〜2 日 / **リスク**: 低
- **ロールバック**: スクリプト削除のみで完結

### PR-2: 効果メタデータの一元化（C1 ＋ C8）

- **変更**:
  - 中立モジュール `src/card_effect_meta.rs` を新設し、`CardEffect::meta()`（`phase`, `tag: &'static str`）を 1 変種 1 行の網羅 `match` で置く。
  - 依存方向を逆転させないため、`TriggerPhase` はこの中立モジュールへ移設し、`card_events` から `pub use` で再エクスポートする（既存のパスを保つ）。`cards` が `card_events` に依存する形にはしない。
  - `effect_phase()` と `public_tag()` を `meta()` の委譲に置換（`card_events.rs` / `cards/mod.rs`）。
  - タグの snake_case 一意性と全変種分類を検証する単体テストを追加。
  - `legacy.rs` を `#[cfg(test)]` 化（任意）。
- **変えないもの**: enum の形、serde 名、`content_hash`、`state_hash`、`EventKind` 索引のロジック。
- **受入条件**:
  - `cargo fmt --all -- --check` / `clippy -D warnings` / 対象テスト成功
  - 固定 seed の `state_hash` と `content_hash` が変更前後で一致（既存の回帰テストで確認）
  - 差分が新規 `src/card_effect_meta.rs`＋`lib.rs` の 1 行＋`cards/mod.rs`＋`card_events.rs` に限定され、テストの期待値変更が無い
  - `public_tag()` の戻り値が全変種で変更前と同一（変更前の表を fixture として固定）
- **工数**: 0.5〜1 日 / **リスク**: 低（ただし並行 PR とのコンフリクト）
- **ロールバック**: 2 関数を元の実装に戻すだけ
- **実装結果（#2117）**: 上記のうち C8（`legacy.rs` の `#[cfg(test)]` 化）は先に `#2122` で不要になり（4 関数が削除済み）、本 PR では扱っていない。それ以外は計画どおり。`meta()` は free function（`CardEffect::meta()` ではなく）にして `cards` → `card_effect_meta` の依存だけを追加し、`card_effect_meta` は `cards` の型だけを参照する（`card_events` へは依存しない）。受入条件のうち `state_hash` / `content_hash` の一致は既存の回帰テスト（`state_hash` 安定性テスト・`content_hash` テスト）で CI が確認する。

### PR-3: dispatch エントリのコンテキスト化（C2、段階）

- **第 1 弾**: `dispatch_after_worker` 系 4 関数（22〜31 引数、29 呼び出し）を `DispatchContext` ＋ 追加メタデータの構造体に置換し、`_with_*` ラッパーを削除。
- **受入条件**:
  - 既存テストが全件成功（テストコードの期待値変更なし）
  - `#[allow(clippy::too_many_arguments)]` が dispatch.rs から消える
  - 固定 seed の対局再演が一致
- **工数**: 2〜3 日 / **リスク**: 中（借用）
- **継続判断**: 第 1 弾の CI 時間・レビュー指摘数を見て、他エントリへ進むか決める

### PR-4: `Player` 凍結ゲート（C3a）

- **追加**: `scripts/check_player_model_growth.py`（`model.rs` の `pub struct Player` フィールド一覧を許可リストと比較）、CI 接続、`docs/design.md` または `docs/vocab-design/` に「カード固有状態は拡張スロットへ」を明記。
- **受入条件**:
  - 既存 86 フィールドを許可リストとして固定（現状で green）
  - 新フィールド追加時に、許可リスト更新を伴わない PR が失敗する
  - カード固有の `has_*` / `*_used` 命名を検出して警告する（fail ではなく warning から開始）
- **工数**: 0.5 日 / **リスク**: 低

### PR-5: カードあり固定費の測定（C5）

- **追加**: カード 30 / 120 / 280 枚の `perf_baseline` シナリオと、`mcts_profile --hotpath`（`sample_game` / `observation` / `clone` / `apply` と割当数を既に計測する）によるカード数スケーリングの測定。加えて dispatch 1 回あたりの `definition()` 呼び出し回数を計測する。
- **成果物**: `src/bin/perf_baseline.rs` の `cards_scale_*` シナリオ、`tests/card_scaling_cardset.rs`、`docs/perf/card-scaling-2026-12-18.md`（59 / 60 / 120 / 280 の実測表と結論）。
- **判断**:
  - `sample_game` / `observation` のカード由来コストが探索 1 手の 10% 以上 → PR-6 へ
  - `definition()` の集計コストが `apply` の 10% 以上 → 索引化を PR-6 へ
  - どちらも下回る → 実装せず、測定結果を記録して終了
- **工数**: 1〜2 日 / **リスク**: 低（測定のみ）

### PR-6（条件付き）: カード定義の共有 / 索引化

- PR-5 の結果に応じて 1 つだけ実施。`Observation` の `Vec<CardDefinition>` を `Arc<CardSet>` 化する場合、JSON 形（`card_definitions` 配列）は custom serde で維持し、dataset/web API の互換テストを通す。
- **受入条件**: 同一 seed の `state_hash` と API JSON が一致し、対象シナリオで 10% 以上の改善。

### PR-7（条件付き）: テストバイナリ統合パイロット

- C 帯 41 ファイルを 1 バイナリへ統合し、テスト数不変・CI テストジョブ時間の前後を記録。改善が確認できた場合のみ他帯へ展開。

---

## 6. 効果測定（KPI）

| KPI | 現状 | 目標 | 測り方 |
|---|---:|---:|---|
| 新規 `CardEffect` 変種追加時の網羅 `match` 編集本数 | 4 | 3 以下 | `grep` で網羅 `match` を数える |
| カード 1 枚あたりの本番参照ファイル数（中央値） | 4 | 3 以下 | §10 のスクリプト |
| 537 / 360 / 329 の不一致 | 177 枚（文字列のみ）＋98 枚（記録のみ）＋166 枚（コードのみ） | 全件を 1 状態に分類し、説明できない差 0 | PR-1 レポート |
| 未配線 `*_ops.rs` モジュール | 68 / 91 | 新規追加 0（既存は分類のみ） | PR-1 レポート |
| `Player` フィールド数 | 86 | 増加 0 | PR-4 ゲート |
| `sample_game` のカード由来コスト | +38 µs（30 枚） | 内訳を特定し 10% 未満へ | PR-5 |
| CI テストジョブ時間 | 43〜53 秒 | 60 秒予算内で維持 or 短縮 | Actions ログ |

---

## 7. やらないこと（明示）

- カード原文・公式 PDF・カード画像の取り込み（AGENTS 第 6 項）
- 仕様 JSON を実行正本にすること（`docs/rust-effect-migration.md`）
- `CardEffect` の serde 名・enum 形の変更（保存・再演互換）
- `main` への直接コミット、force push、他セッションのブランチ変更
- 測定なしの性能改善主張

---

## 8. 再評価トリガー

次のいずれかが起きたら、本決定を見直す。

1. PR-1 のレポートで、コードはあるが台帳 `not_started` のカード（静的近似 132 枚）が想定より多く、台帳の運用が実装に追いついていないことが判明した
2. PR-2 後も変種追加時の編集箇所が 3 本未満にならない（`EventKind` 索引の一元化が必要になる）
3. PR-5 で `sample_game` / `observation` のカード由来コストが探索 1 手の 10% 以上と判明した
4. CI テストジョブが 60 秒予算を常時超える
5. 残りカードが 300 枚を切り、`Player` 拡張スロットの設計が固まった（C3b の再検討）

---

## 9. 静的解析の限界

- **到達性**はモジュール名の参照有無による近似。`use crate::x_ops::*` のような glob でも名前参照は検出できるが、関数ポインタ・マクロ生成・外部クレート経由の呼び出しは取りこぼす可能性がある。
- **「本番」**は `#[cfg(test)] mod` 以降を除いたテキストで近似。`#[cfg(test)]` が付いた単一アイテムは除去しきれない。
- **`defined_cards` 537** は既存ゲートの値をそのまま引用。`CARD_ID_LITERAL` を本番テキストから抽出する方式で、定義以外の参照も含む。
- **`CardDefinition` の 360 ID** は行頭 `id: "X###"` の走査による下限。`presets.rs` の `occupation("A001", …)` のように ID を引数で渡す定義、マクロ生成、`#[cfg(test)] mod name;` で取り込まれるテスト専用ファイルは取りこぼす。
- **性能値**は `docs/perf/*.json`（2 本、カード 30 枚、異なる実行環境）の引用。絶対値の比較はできず、同一ファイル内の比のみを使った。本環境では再測していない。
- ビルド・テスト・ベンチマークは未実行（`cargo` 不在）。

---

## 10. 付録: 再現手順

`#[cfg(test)]` が付いた mod/fn は本番テキストから除く必要がある（band ファイルはテスト mod と定義が交互に並ぶ）。まず `/tmp/prod.json` を作り、以降の集計はこれを使う。

```bash
# 0) 本番テキスト（#[cfg(test)] アイテムを除く）
python3 - <<'PY'
import json, pathlib

def strip(src):
    out, i, n = [], 0, len(src)
    while i < n:
        j = src.find('#[cfg(test)]', i)
        if j < 0:
            out.append(src[i:]); break
        out.append(src[i:j]); k = j + len('#[cfg(test)]')
        while True:  # 追加属性・空白・コメントを飛ばす
            while k < n and src[k] in ' \t\r\n': k += 1
            if src.startswith('//', k):
                e = src.find('\n', k); k = n if e < 0 else e; continue
            if src.startswith('/*', k):
                d = 1; k += 2
                while k < n and d:
                    if src.startswith('/*', k): d += 1; k += 2
                    elif src.startswith('*/', k): d -= 1; k += 2
                    else: k += 1
                continue
            if src.startswith('#[', k):
                d = 0
                while k < n:
                    if src[k] == '[': d += 1
                    elif src[k] == ']':
                        d -= 1
                        if d == 0: k += 1; break
                    k += 1
                continue
            break
        while k < n and src[k] not in '{;': k += 1
        if k >= n or src[k] == ';':
            i = k + 1; continue
        d, m = 0, k
        while m < n:  # 文字列・コメントを避けつつ波括弧を数える
            c = src[m]
            if c == '/' and src[m+1:m+2] == '/':
                e = src.find('\n', m); m = n if e < 0 else e; continue
            if c == '/' and src[m+1:m+2] == '*':
                dd = 1; m += 2
                while m < n and dd:
                    if src.startswith('/*', m): dd += 1; m += 2
                    elif src.startswith('*/', m): dd -= 1; m += 2
                    else: m += 1
                continue
            if c == '"':
                m += 1
                while m < n:
                    if src[m] == '\\': m += 2; continue
                    if src[m] == '"': m += 1; break
                    m += 1
                continue
            if c == '{': d += 1
            elif c == '}':
                d -= 1
                if d == 0: m += 1; break
            m += 1
        i = m
    return ''.join(out)

prod = {str(p): strip(p.read_text(errors='ignore')) for p in pathlib.Path('src').rglob('*.rs')}
json.dump(prod, open('/tmp/prod.json', 'w'))
print(len(prod), 'files')
PY

# 1) band の定義数（重複も検出）
python3 - <<'PY'
import json, re, collections
prod = json.load(open('/tmp/prod.json'))
loc = collections.defaultdict(list)
for f, t in prod.items():
    if '/cards/band_' not in f: continue
    for m in re.finditer(r'(?m)^\s+id:\s*"([A-Z]\d{3})"', t):
        loc[m.group(1)].append(f.split('/')[-1])
print('unique', len(loc), 'literals', sum(map(len, loc.values())))
print('dups', {k: v for k, v in loc.items() if len(v) > 1})
PY

# 2) 1 枚あたりの参照ファイル数
python3 - <<'PY'
import json, pathlib, statistics, re
prod = json.load(open('/tmp/prod.json'))
band = {m.group(1) for f, t in prod.items() if '/cards/band_' in f
        for m in re.finditer(r'(?m)^\s+id:\s*"([A-Z]\d{3})"', t)}
tests = [p.read_text(errors='ignore') for p in pathlib.Path('tests').rglob('*.rs')]
p_refs = [sum(1 for t in prod.values() if i in t) for i in band]
t_refs = [sum(1 for t in tests if i in t) for i in band]
print('prod mean %.2f median %s >=5 %d' % (statistics.mean(p_refs), statistics.median(p_refs), sum(r >= 5 for r in p_refs)))
print('tests mean %.2f median %s zero %d / %d files' % (statistics.mean(t_refs), statistics.median(t_refs), sum(r == 0 for r in t_refs), len(tests)))
PY

# 3) 未配線の *_ops.rs モジュールと、それが参照するカード ID
python3 - <<'PY'
import json, pathlib, re
prod = json.load(open('/tmp/prod.json'))
orph = [f for f, t in prod.items()
        if f.endswith('_ops.rs')
        and not [g for g, s in prod.items()
                 if g not in (f, 'src/lib.rs')
                 and re.search(rf'\b{pathlib.Path(f).stem}\b', s)]]
text = '\n'.join(prod[f] for f in orph)
print('orphans', len(orph), 'lines', sum(len(prod[f].splitlines()) for f in orph))
print('ids', len(set(re.findall(r'"([A-E]\d{3})"', text))),
      'card-fns', len(set(re.findall(r'\b([a-e]\d{3})_[a-z0-9_]+', text))))
PY

# 4) 定義 ID と台帳状態の突合
python3 - <<'PY'
import csv, json, re, collections
prod = json.load(open('/tmp/prod.json'))
defs = set()
for f, t in prod.items():
    if 'tests.rs' in f or '_tests.rs' in f: continue  # テスト専用ファイル
    defs |= {m.group(1) for m in re.finditer(r'(?m)^\s+id:\s*"([A-Z]\d{3})"', t)}
led = {}
with open('data/bga-card-base-ledger.csv', newline='', encoding='utf-8-sig') as fh:
    for row in csv.DictReader(fh):
        led[row['card_id'].strip()] = row['implementation_status'].strip()
print('defs', len(defs), collections.Counter(led.get(i, 'MISSING') for i in defs))
impl = {k for k, v in led.items() if v in ('implemented', 'tested')}
print('ledger implemented/tested', len(impl), 'with definition', len(impl & defs))
PY

# 5) 既存ゲート
python3 scripts/check_bga_card_status_consistency.py --json

# 6) 性能ベースライン（cardless と cards の 2p late を比べる）
python3 - <<'PY'
import json
f = 'docs/perf/baseline-385fe26ae73a4f285e6936902399f06b518ce5bf.json'
for s in json.load(open(f))['scenarios']:
    if '2p' in s['name']:
        print('%-24s cards=%-3s sample=%6.2f obs=%5.2f clone=%6.2f'
              % (s['name'], s['card_definitions'], s['sample_game']['median_us'],
                 s['observation']['median_us'], s['clone']['median_us']))
PY

# 7) 規模と CardEffect の変種数
wc -l src/cards/*.rs src/card_events/*.rs src/*_ops.rs src/card_*.rs | tail -1
python3 - <<'PY'
import re, pathlib
t = pathlib.Path('src/cards/mod.rs').read_text()
body = re.search(r'pub enum CardEffect \{(.*?)\n\}', t, re.S).group(1)
print(len(re.findall(r'^    ([A-Z]\w*)\s*(?:\{|,|$)', body, re.M)))
PY
```
