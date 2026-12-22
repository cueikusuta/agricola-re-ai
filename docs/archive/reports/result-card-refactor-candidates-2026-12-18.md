# カード実装のリファクタリング候補：調査・評価・決定（2026-12-18）

## 結論（先に）

| 順 | 候補 | 決定 |
|---|---|---|
| 1 | **#2111 カード定義 B054/B117/B151/B160 の重複解消** | **今すぐリファクタリングする**（本決定の実施対象） |
| 2 | **#2112 カードイベント配送の構築重複の整理** | 次に着手する（#2111 マージ後、小分割で） |
| 3 | **#2113 src/cards/mod.rs の責務分割** | 継続的に、最小スライスのみ先行（一括移動はしない） |
| 4 | **#2114 旧カードフックの利用調査** | リファクタリングせず、**調査フェーズのみ先行**（削除は調査結果を待つ） |

評価軸は「重要性（誤り・保守性への影響）」「緊急性（放置時の増分コスト）」「効率性・経済性（費用対効果・検証可能性）」の3つ。数値・行番号はすべて本チェックアウト（基点 `7ca59c2`）の実測。

---

## 1. 調査範囲と方法

- **対象**: リポジトリのカード実装まわり — `src/cards/`（`mod.rs` + band_* + presets 等）、`src/card_events/`（dispatch/resolve/conditions/legacy 等）、`src/registry.rs`、およびこれらを呼ぶ `src/engine.rs` / `src/policy.rs` / `src/evaluation.rs`。
- **候補の出所**: オープン Issue #2111〜#2114（2026-12-18 作成）がリファクタリング候補として明示されている。本調査は各候補をコードで検証し、候補外の欠陥も同一基準で拾った。
- **定量データの取得**: ファイル行数・出現回数の実測、`python3 scripts/card_impl_diff.py --stdout`（自動突合レポート）、`python3 scripts/check_bga_card_status_consistency.py`（台帳・仕様突合）、`gh` によるオープン PR 数の確認。
- **制約**: 本環境には `cargo` がなく、`fmt`/`clippy`/`test` は実行できない。Rust を変更する候補の検証経路は GitHub Actions のフル CI（Rust 変更で fmt + clippy + nextest 全件）になる（AGENTS.md 第18項）。この制約は効率性・経済性の評価に直接効く。

## 2. 候補の調査結果

### 候補1：カード定義の重複 B054/B117/B151/B160（Issue #2111）

**事実（実測）**

- 同じカード ID が異なるビルダ関数に**別々の内容で**2回定義されている。
  - 完全定義（本番）: `src/cards/band_b.rs:587`（B054）/ `:643`（B117）/ `:672`（B151）/ `:719`（B160）— `verified_band_b_cards()` 内。after_sow / work_phase / passive 等の後半効果まで含む。
  - 部分定義（旧い）: `src/cards/band_b.rs:1347` / `:1365` / `:1385` / `:1409` — `verified_b_onplay_simple_cards_extended()` 内。オンプレイの定数獲得のみで、コメントは「implementation_status = in_progress」のまま（**現在の台帳・仕様JSONはいずれも `bga_checked` / `tested` で in_progress ではない**）。
- `verified_b_onplay_simple_cards_extended()` は **レジストリに登録されていない**（`build_default_registry` が集めるのは `verified_b_onplay_simple_cards()` の方）。利用者は `tests/ch02_b_onplay_gain.rs`（オンプレイ半分を古い部分定義に対して検証）のみ。残りの半分は `tests/b_ch01_remaining_effects.rs` が本番定義に対して検証しており、**同じカードのテストが2種類の定義を見ている**。
- 監査ツール `scripts/card_impl_diff.py` はこれを `duplicate-id-across-builders`（**重い差分**）として4件報告。重い差分を持つカードは19枚なので、**hard finding の約21% がこの重複**。`docs/card-ledger-schema-and-impl-diff.md:107` にも既知として記録済み。
- 台帳・仕様の突合ゲート（`check_bga_card_status_consistency.py`）は現状 `errors: []`。重複はこのゲートでは検出されない。

**リスク**: テストが本番と異なる定義を検証している（偽の安心）。`extended` を将来レジストリに登録しようとした瞬間に重複問題が本番化する。監査レポートの hard finding が塞がらない。

### 候補2：カードイベント配送の構築重複（Issue #2112）

**事実（実測）**

- `src/card_events/dispatch.rs`（3,027行）に `pub` 系 dispatch 関数が **32本**。うち **12本が45行以下の薄いラッパー**（空の accumulations マップを作って次に委譲するだけ）。
- 引数の肥大化: **32本中27本が引数14個以上、最大31個**。`#[allow(clippy::too_many_arguments)]` は `src/cards/` + `src/card_events/` だけで **45件**（リポジトリ全体64件）。
- 呼出側の例: `src/engine.rs:1859` の `dispatch_after_worker_with_board_context_and_accumulations` 呼出しは約25個の位置引数を毎回並べている。`card_events::dispatch_*` の参照は `src/` 内で**53か所**（engine.rs 15、presets.rs 8、band_a/d/b/e/c.rs 計29、model.rs 4、harvest.rs 2 ほか）。
- 進化の軌跡がラッパー名に残っている: `_with_accumulations` → `_with_payload` → `_with_previous` → `_with_board_context` → `_with_board_context_and_accumulations`。引数を追加するたびに新しい組み合わせが増える構造。
- 内側には既に `DispatchContext` 構造体がある（`src/card_events.rs:498`、card_events 内で169か所参照）が、**公開 dispatch API は位置引数のまま**で、構造体化が入口まで届いていない。
- 参照の広がり: `CardEffect::` 参照はリポジトリで **3,621か所 / 45ファイル**。効果バリアント（`CardEffect` は約280 variant）を扱う match が `resolve.rs`（1本の match で約1,900行・246アーム）、`conditions.rs`、`card_events.rs`（`effect_phase`）、`registry.rs`（EventKind 対応表）、`policy.rs`、`legacy.rs` に分散。

**リスク**: 新しいイベントサイトや文脈フィールドを足すたびに、シグネチャ・ラッパー・全呼出し点を同時に触るショットガンサージャリ。カード量産（オープンPR 131件、実装バッチが継続中）の間ずっと増分コストを払い続ける。一方、**現在の挙動は動いており、今日のバグではない**。

### 候補3：src/cards/mod.rs の巨大化（Issue #2113）

**事実（実測）**

- `src/cards/mod.rs` は **9,422行**。単一ファイルの内訳（目安）:
  - 語彙型（`CardKind` / `CardEffect` 約280 variant / `PassiveRule` :3436 / `CardRequirement` :3882 / `ScoreBonusRule` :4009 / ほか計22本の enum）: **約4,200行**
  - `CardDefinition` :4200 / `CardSet` :4223 / `CardState` :5103 とその実装（deal・validate・content_hash 等）: **約1,900行**
  - 実行系公開関数（`can_play` :6025, `play` :6240, `apply_on_play_effects` :6401, `after_worker` :7052, `start_round_rewards` :7893, `harvest_field_rewards` :8065 …）: **約1,560行**
  - `#[cfg(test)]` モジュール（`card_prerequisite_tests` :7655, `a063_baking_tests` :8707, `card_set_content_hash_tests` :8751, `p1_2_repro_tests` :8885 …）: **約1,770行**
- カード定義ビルダは `src/cards/*.rs` に **30本の `verified_*_cards()`** として分散し、`build_default_registry`（`src/registry.rs:1908`）が27参照してマージする。定義の所在はファイル名（band_a〜e、presets、counter_cards、after_worker_space…）と章・バッチ名が混在。
- オープンPRは131件。レーンBワーカーは `band_*.rs` のみ変更可（`docs/agents/card-worker.md` §2）だが、語彙拡張系 Issue（例: #2074 `AnytimeActionKind` 追加）は `src/cards/mod.rs` を直接触るため、**mod.rs は語彙追加PRとの競合面**になっている。

**リスク**: レビュー範囲の肥大、コンパイル依存面、衝突面の集中。ただし**今日の障害ではなく**、Issue の方針どおり一括移動は逆に大競合を起こす。

### 候補4：旧カードフック（legacy 経路）（Issue #2114）

**事実（実測）**

- 二重の実行系が存在する:
  1. 新: `card_events::dispatch_*` → `resolve_effect`（`resolve.rs:62`、公式タイミング順のフェーズスキャン）
  2. 旧: `cards::play` / `apply_on_play_effects` / `after_worker` / `start_round_rewards` / `harvest_field_rewards`（`src/cards/mod.rs`）+ `card_events/legacy.rs` の6関数
- 利用箇所の分布:
  - **テストのみ**: `card_events/legacy.rs` の関数群は `card_events/tests.rs` からのみ呼出され、等価性のコントロールとして使われている（例: `tests.rs:3767`「dispatch_play と legacy は同じ結果でなければならない」）。
  - **本番でも意図的に利用**: `src/policy.rs:854`（`cards::play_in_context` による価値投影）、`src/engine.rs:5283`（`play_validate_pay_with_plan`）、`src/evaluation.rs:731`（`cards::after_worker`。コメントに *"Projection only … deliberately reuses the deterministic legacy hooks. … a limited card may therefore be slightly over-valued here, which only affects AI preference"* と明記）。
- つまり旧経路は「削除可能な死んだコード」ではなく、**AI 投影・評価の基礎**であり、削除は評価関数の意味と固定シード再現性（AGENTS.md 第8項のゲート）に直結する。

**リスク**: 二重実行系は将来の効果追加時に両方の更新が必要（乖離リスク）。ただし現状は等価テストで保たれ、**今日のバグではない**。安易な削除は高リスク。

### 候補外で拾った事項（リファクタリングではないので別扱い）

`card_impl_diff.py` の hard finding 19枚のうち、重複4枚以外に **cost-differs-from-spec 9件・points-differ 5件・kind-differs 3件・effect-hook-unresolved 2件** が残る。これはリファクタリングではなく仕様・実装の不具合候補（過去レポート例: C117 の kind 不一致、D043 の点数欠落）で、**別 Issue として分離すべき**。本決定の対象に含めない。

## 3. 評価マトリクス

| 候補 | 重要性 | 緊急性 | 効率性・経済性 | 総合 |
|---|---|---|---|---|
| **#2111 定義重複** | **高** — hard finding の21%（4/19枚）。同じカードのテストが本番と異なる定義を見る偽の安心。in_progress 残骸コメントが台帳・仕様（bga_checked/tested）と矛盾 | **中** — 本番レジストリは完全定義のみ採用で今日の挙動は正しいが、監査ノイズと再登録事故の温床 | **最高** — 変更は `band_b.rs` の4定義と `tests/ch02_b_onplay_gain.rs`（+ 差分レポート再生成）に限定。検証は `card_impl_diff.py`（duplicate 4→0）と対象2テスト。リスク小さく効果が数字で確認できる | **第1位：実施** |
| **#2112 配送の構築重複** | **高** — 32関数中27本が14引数以上・最大31引数、薄いラッパー12本、外部参照53か所。文脈追加のたびのショットガンサージャリ | **中〜高** — 今日動くが、カード量産中に増分コストが線形増加。放置コストが積み上がる | **中** — 1回の構造化で将来の増分を消せる。ただし変更が `engine.rs` / `card_events/` に及び、foundation 系オープンPR（例: #2108）と衝突しうる。ローカル cargo 不在のため検証は CI 全件テスト依存で高め。Issue 方針どおり「小さく・一律統合しない」なら費用対効果は良好 | **第2位：次に着手** |
| **#2113 mod.rs 分割** | **中〜高** — 9,422行の単一ファイルが語彙追加PRの競合面。型4,200＋実体1,900＋実行1,560＋テスト1,770 が混在しレビュー単位が不自然 | **低〜中** — 今日の障害ではない。131オープンPR下で一括移動は大競合を招く（Issue も一括禁止） | **低（一括）／中（小スライス）** — テストモジュール約1,770行の切り出しは機械的で安全な最初の一枚。型定義の移動は `pub use` で互換維持可能だが、語彙拡張PRと正面衝突する。小さく刻むほど費用対効果が上がる | **第3位：小スライス継続** |
| **#2114 旧フック整理** | **中** — 二重実行系の乖離リスクは本物。ただし旧経路は AI 投影・評価が意図的に使用中で、削除は評価の意味とシード再現に影響 | **低** — 等価テストで保全済み。今日のバグではない | **調査は安く価値あり／削除は高コスト・高リスク** — 呼出し列挙と差分テスト価値の記録（Issue の受け入れ条件）は安い。削除は `policy.rs`・`evaluation.rs` の投影を dispatcher に載せ替えることになり、固定シード再現ゲートを回して初めて判断できる | **調査のみ先行、削除は保留** |

### 効率性・経済性を決めた共通要因

1. **検証コスト**: 本環境に cargo がなく、Rust 変更はすべて CI の fmt + clippy + nextest 全件に依存する。変更範囲が小さいほど CI 失敗の再実行コストが低い → #2111 が最も有利。
2. **競合コスト**: オープンPR 131件。`band_*.rs` はレーンB専用で語彙系PRは `mod.rs` / `card_events/` を触る。変更ファイルが競合面に当たる候補（#2112 #2113）は、マージ順序と小分割が経済性を決める。
3. **回収効果**: #2111 は監査 hard finding を即座に減らし、#2112 は「今後の毎PRかかる増分コスト」を減らす構造投資。#2113 は便益が分散し、#2114 の削除便益は調査後でないと見積もれない。

## 4. 決定

### 4.1 今すぐリファクタリングする：#2111（定義重複の解消）

- **理由**: 4候補中で唯一、「変更が小さい・効果が数字で検証できる・監査指標（hard finding 19枚中4枚）を直接動かす・テストと本番の定義分裂を解消する」を同時に満たす。
- **実施方針**（Issue の受け入れ条件に沿う）:
  1. `tests/ch02_b_onplay_gain.rs` を本番と同じ完全定義（`verified_band_b_cards()` の該当4枚、またはレジストリ到達経路）に付け替え、古い部分定義への依存を外す。
  2. `verified_b_onplay_simple_cards_extended()` の4枚の再定義を削る（公開関数の互換性を考慮し、関数自体の要否は呼び出し元の整理と同一PRで判断）。「in_progress」コメントを現状（bga_checked/tested）に合わせる。
  3. 効果・採用条件・登録プールは変更しない（本番の完全定義は触らない）。
  4. `python3 scripts/card_impl_diff.py` で `duplicate-id-across-builders` が 0 になることを確認し、`docs/card-implementation-diff.{json,md}` を再生成して期待値を更新。
  5. テスト: `cargo test --test ch02_b_onplay_gain`、`cargo test --test b_ch01_remaining_effects`、`cargo test --lib cards`（CI 上で）。Python ゲート3本（`validate_bga_card_specs.py` / `card_verification_blockers.py` / `validate_card_catalog.py`）。
- **PR単位**: 1 Issue = 1 ブランチ = 1 PR（#2111 に対応）。Rust 検証は GitHub Actions を主体に（AGENTS.md 第18項）。

### 4.2 次に着手する：#2112（配送の構築重複）

- #2111 マージ後、**Issue の制約どおり小分割で**: まず「薄いラッパー12本の統合」か「呼出側の引数を既存 `DispatchContext` 相当の構造体に寄せる」のどちらか一方のみ。効果順序・スナップショット・中断/再開・エラーの差は維持し、複数イベントサイトの一律統合はしない。
- foundation 系オープンPR（#2108 等）のマージ状況を見て着手順を決める。

### 4.3 継続的に小スライスで：#2113（mod.rs 分割）

- 一括移動禁止。**最初の一枚は `#[cfg(test)]` モジュール群（約1,770行、ファイルの19%）の切り出し**とし、以降は型辞書 → 実行系関数の順に、衝突の小さい単位で進める。`pub use` で公開パス・serde・content_hash を維持。
- 語彙拡張PR（`AnytimeActionKind` 追加等）と同居できるよう、型の移動はそれらのマージ後ろに回す。

### 4.4 リファクタリングせず調査のみ：#2114（旧フック）

- 受け入れ条件どおり「本番・テスト・公開APIごとの呼出しの列挙」「効果順序・中断・状態変化の差と差分テストの価値の記録」まで。**削除はしない**。
- 調査結果で確認すべき核心: `policy.rs` / `evaluation.rs` の投影が legacy を意図的に使っている件（dispatcher へ載せ替えた場合の評価値変化と固定シード再現への影響）。ここが解消できない限り旧経路は資産として残す。

### 4.5 副次的な勧告（本決定の対象外）

- `card_impl_diff.py` の残る hard finding（cost 9 / points 5 / kind 3 / effect-hook-unresolved 2）は**リファクタリングではなく不具合・仕様確定の候補**。別 Issue（仕様調査・修正）として切り出すことを勧める。特に D043 の点数欠落と C117 の kind 不一致は、台帳・仕様との3対1不一致が既記録。

## 5. 実行記録

| 項目 | 結果 |
|---|---|
| `python3 scripts/card_impl_diff.py --stdout` | `cards_with_hard_findings: 19`（内訳: `duplicate-id-across-builders` 4 / `cost-differs-from-spec` 9 / `points-differ-from-spec` 5 / `kind-differs-*` 3 / `effect-hook-unresolved-in-code` 2。1カードが複数所持あり） |
| `python3 scripts/check_bga_card_status_consistency.py` | `errors: []`、台帳・仕様とも not_started 511 / in_progress 37 / implemented 130 / tested 162、`disagreements: 0` |
| オープン PR 数（gh search） | 131 件 |
| 本決定によるコード変更 | なし（調査と決定のみ。実施は #2111 の実装セッションで行う） |
