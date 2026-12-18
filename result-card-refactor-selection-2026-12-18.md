# カード実装のリファクタリング候補調査と決定（2026-12-18）

- 起点: branch `arena/ab1492c7-agricola-re-ai`（base `7ca59c2` = feat(cards): A034 剪定ばさみ 再実装）
- 目的: カード実装（`src/cards/**`, `src/card_events/**`, `src/card_events.rs`）のリファクタリング候補を静的に調査し、**重要性・緊急性・効率性（便益）・経済性（コスト）**で評価して、何をリファクタリングするかを決定する。
- 手法: grep / python による静的実測（行数、関数、match アーム、呼び出しサイト、死コード走査）。本サンドボックスに Rust toolchain（cargo/rustc/rustfmt）が存在しないため、**`cargo fmt` / `clippy` / `test` は未実測**。数値はすべてこのレポート内のコマンドで再現可能。
- 前提となる正本: `AGENTS.md`、`docs/card-engine-v2-design.md`（目標設計と移行ゲート）、`docs/agents/card-worker.md`（レーンB変更許可範囲）、`docs/ci-performance.md`（60秒CI目標）。

---

## 1. カード実装の現状（規模の実測）

| 対象 | 行数 | 備考 |
|---|---:|---|
| `src/**/*.rs` 合計 | 196,205 | |
| `src/cards/**`（カード定義＝データ） | 38,096 | `mod.rs` 9,422（本番約7,650 / テスト約1,770）、`band_a` 6,222、`band_d` 5,060、`band_b` 4,766、`band_c` 4,079、`presets` 3,640、`band_e` 3,739 |
| `src/card_events/**`（効果実行エンジン） | 21,095 | `tests.rs` 7,025、`dispatch.rs` 3,027、`worker.rs` 2,603、`resolve.rs` 1,998、`conditions.rs` 1,187、`legacy.rs` 518 |
| `src/card_events.rs`（モジュール本体） | 3,010 | `DispatchContext` 24フィールド、`PhaseTriggerData` 12フィールド |
| `tests/**`（統合テスト） | 90,303 / 279ファイル | |
| `#[test]` 合計 | 3,569（src 1,615 + tests 1,954） | |

### 1.1 効果語彙 `CardEffect`

- **281バリアント**、enum 本体 2,371行（ドキュメント行 1,195 / コード行 1,169）。
- うち `Gain` を含むもの 139、`If` を含むもの 61、`Per` を含むもの 26 —— 条件付き同一形状のバリエーションが多数。
- 参照数（`CardEffect::` 出現）: `cards/mod.rs` 723、`policy.rs` 297、`card_events.rs` 290、`resolve.rs` 285、`conditions.rs` 279、`legacy.rs` 15。

### 1.2 シリアライズ互換が最大の制約

enum のほぼ全バリアントに次のような doc が付いている:

> "Appended at the enum tail so existing serde variants and saved-game bytes and `CardSet::content_hash` stay byte-identical."

加えて v5 `state_hash` / `integrity_hash` の安定性テストが多数存在する。**つまり `CardEffect` の分割・再命名・並べ替え・削除は、保存データとコンテンツハッシュを壊す高リスク操作**である。リファクタリング候補の評価はこの制約を前提に行う。

---

## 2. リファクタリング候補の調査結果

### 候補A: dispatch 層の「ラッパ爆発」（引数スレッディングの重複）★本命

**実測データ**

- `src/card_events/dispatch.rs`: 37関数 / 2,892行。うち **16関数 / 672行（23%）が純粋な引数転送ラッパ**（本文が「空の `BTreeMap` を作って兄弟関数に渡す」だけ）。
- 引数の数: 平均 **20.8**、最大 **44**。`DispatchContext` は24フィールド。
- `#[allow(clippy::too_many_arguments)]` はリポジトリ全体で **64件 / 21ファイル**（大半が dispatch 家族）。
- イベントサイトごとにラッパが2〜3段の連鎖になっている。例:
  - `dispatch_after_worker` → `_with_previous` → `_with_board_context` → `_with_board_context_and_accumulations`（5種）
  - `dispatch_play` → `_with_accumulations` → `_with_accumulations_and_space`（3種）
  - `dispatch_after_sow` → `_with_accumulations` → `_with_payload`（3種）
- **基底ラッパの本番利用はほぼゼロ**（本番は「最も豊かな変体」を直接呼ぶ）:

| 関数 | 本番呼び出し | テスト呼び出し |
|---|---:|---:|
| `dispatch_after_worker` | 0 | 75 |
| `dispatch_start_round` | 0 | 34 |
| `dispatch_harvest_field` | 0 | 36 |
| `dispatch_after_clay_construction` | 0 | 18 |
| `dispatch_after_harvest_bake` | 0 | 13 |
| `dispatch_after_harvest_complete` | 0 | 8 |
| `dispatch_after_sow` | 0 | 8 |
| `dispatch_work_phase_start` | **0** | **0（死コード）** |
| `dispatch_play` | **1**（`model.rs:6354`） | 48 |
| `dispatch_round_end` / `dispatch_work_phase_end` | 0（`self.dispatch_*()` は engine 自前のメソッド） | 13 / 1 |

- 新しいイベントサイトを追加するたびに、ラッパ2〜3本 × 15〜20引数を書く必要がある。運用方針（`docs/agents/operations-policy.md`）は「仕組み単位のバッチ」を既定とするため、このコストは今後も継続的に発生する。

**重要性: 中〜高 / 緊急性: 中 / コスト: 低〜中 / リスク: 低〜中（段階化で低）**

- 便益: dispatch.rs から約400〜600行削減、clippy 抑制の削減、新規イベントサイトの追加コスト削減、「どれを呼べばいいか」の判断コスト削減。
- 経済性: 段階1は「本番の正本を1サイト1関数に集約し、残りをテスト用サポートへ移す」だけで呼び出し側の変更が限定的。段階2で引数バンドル（`DispatchStorages` 等）に進めばさらに短縮。

---

### 候補B: 二重の効果エンジン（dispatcher ↔ legacy 投影経路）

**実測データ**

- レガシー経路は**本番コードでも使用されている**:
  - `src/policy.rs:854` → `cards::play_in_context`（カード選好の即時価値計算）
  - `src/evaluation.rs:448` → `cards::play_in_context`、`evaluation.rs:731/734` → `cards::after_worker` / `after_worker_if_used`（アクション投影）
- カバレッジが非対称:

| 経路 | 処理するバリアント数 | キャッチオール |
|---|---:|---|
| dispatcher（`resolve.rs` + `conditions.rs` + `card_events.rs`） | **281 / 281** | なし（exhaustive match） |
| legacy on-play（`cards::apply_on_play_effects_at_round`、623行） | 45 | **あり（無視）** |
| legacy after-worker / start-round / harvest / clay | 3 / 2 / 3 / 1 | あり |
| `card_events/legacy.rs`（15参照） | 16 | あり |

- 同一効果の二重実装が構造的に強い: `card_events/on_play.rs` は28ハンドラで、`cards/mod.rs` のレガシー実装と「Mirrors the legacy …」「so both dispatch paths agree」と**33件のクロスリファレンスコメント**で対応付けられている。
- 安全網: 等価（differential）テストが約16件（`equivalence_*`、`*_match_the_dispatcher`）＋統合テスト38ファイルが両経路を参照。
- 差異は設計上文書化されている（`evaluation.rs:726` 付近）: event budget・use limit を強制しないため「AIの選好のみに影響し、ルール結果には影響しない」。

**重要性: 高 / 緊急性: 中 / コスト: 完全統一は高・ガードは低 / リスク: 完全統一是中〜高**

- 便益: 保守の2本道解消（将来の全カード実装で二重実装・二重確認のコストが消える）、レガシー側の取りこぼし（C116等「dispatcherでのみ発火」効果）がAI投影に反映される。
- 経済性: 完全統一は `PendingDecision`（中断）の扱いと **AI強度の再測定**（AGENTS.md 第10項: 計測なしに強さの向上を主張しない）を伴うため高コスト。先行できる低コスト手段がある（後述 PR-3）。

---

### 候補C: `CardEffect` に対する4本の巨大 match

**実測データ**

| match | 場所 | 行数 | アーム数 |
|---|---|---:|---:|
| `resolve_effect`（実行） | `resolve.rs:62-1998` | 1,936 | 281 |
| `effect_condition_holds`（条件判定） | `conditions.rs:164-1188` | 1,025 | 281 |
| `card_priority`（AI価値 heuristic） | `policy.rs` | 1,113 | 281 + **`_ => 0` キャッチオール** |
| `effect_phase`（発火フェーズ分類） | `card_events.rs:90-495` | 405 | 281 |
| 合計 | | **約4,479** | |

- 3本は exhaustive match であり、**新バリアント追加時にコンパイルエラーで更新漏れを検出する良い安全網**になっている。
- 問題は `policy.rs::card_priority` のみで、**キャッチオールにより新バリアントが無言で0評価**となる（AI投影の静的劣化）。

**重要性: 中 / 緊急性: 低〜中 / コスト: 高 / リスク: 高 → 見送り**

- 見送り理由: enum の分割・再構成は §1.2 のとおり serde バイト列・`content_hash`・v5 `state_hash` を壊す。4本の match は「実行・条件・フェーズ・価値」という本来別の関心であり、1本への統合は関心を混ぜる。
- `policy.rs` のキャッチオール是正は**挙動変更（AI評価の変化）を伴う**ため、再測定を前提に別Issueとして分離する。

---

### 候補D: 死コード

**実測データ（全呼び出しゼロを grep で確認済み）**

| 対象 | 行数 | 根拠 |
|---|---:|---|
| `card_events/legacy.rs::after_worker_legacy`（304-331） | 28 | `src/` `tests/` とも呼び出し0 |
| `card_events/legacy.rs::after_worker_if_used_legacy`（333-362） | 30 | 同上 |
| `card_events/legacy.rs::start_round_rewards_legacy`（364-390） | 27 | 同上 |
| `card_events/legacy.rs::after_clay_construction_legacy`（392-419） | 28 | 同上 |
| `dispatch.rs::dispatch_work_phase_start`（271-306） | 36 | 再エクスポートのみ。実際の呼び出しは `_with_accumulations`（`model.rs:3552`） |
| 合計 | **約149行** | |

- `legacy.rs` の残り2関数（`apply_on_play_effects_legacy`、`harvest_field_rewards_legacy`）は等価テストで使用中なので**残す**。
- `pub` 関数は `pub mod` 配下なので `dead_code` 警告が出ない（＝放置され続ける）。`legacy.rs` の4関数は、テストが `crate::cards::*` 側を Path1（レガシー制御）として選んだ結果の重複。
- 既知の抑制: `engine.rs:759 can_buy_simple` / `engine.rs:856 payable_major_cost_with_plan` は `#[allow(dead_code)]` 明示（今回は対象外）。

**重要性: 低〜中 / 緊急性: 低 / コスト: 極低 / リスク: 極低 → 実施（先行PR）**

---

### 候補E: 巨大ファイルの分割

- 対象: `cards/mod.rs` 9,422、`card_events/tests.rs` 7,025、`cards/band_a.rs` 6,222、`card_events/dispatch.rs` 3,027、`card_events/worker.rs` 2,603。
- 便益はレビュー・ナビゲーションに限られ、コンパイル時間への影響はクレート単位のため小さい。`pub use ...::*` の追跡と**並行セッションのPRとのコンフリクト増加**というコストが上回る。

**重要性: 低〜中 / 緊急性: 低 / コスト: 中 → 保留（候補Aの完了後に再検討）**

---

### 候補F: その他（いずれも見送り）

| 候補 | 見送り理由 |
|---|---|
| `CardDefinition` 構築ビルダー化（band/presets の `vec![CardDefinition{...}]`） | 明示的なデータ記述が利点（差分レビューが容易）。ビルダーは読み手を減らさず、変更行数は増える |
| クレート分割によるインクリメンタルビルド改善 | CI は sccache で自作 lib の release ビルドが 17.6秒まで改善済み（`docs/ci-performance.md`）。60秒目標に対して追加投資の限界便益が小さい |
| テストファイル分割（`card_events/tests.rs` 等） | nextest で並列化済み。実行時間に寄与せず、 churn のみ |

---

## 3. 候補A と直結する「要検証の潜在不具合」

ラッパAPI の危険性を示す具体例を1件発見した。**リファクタリング以前に検証・修正の要否を判断すべき事項**として記録する（本環境でテスト未実施のため「疑わしい」まで）。

- `src/model.rs:6354`（`PendingKind::MajorOrMinor` の Minor 選択 resumes 経路）は、基底の `crate::card_events::dispatch_play(...)` を呼ぶ。
- 基底 `dispatch_play` は内部で **空の `card_accumulations` を作り捨て**て `_with_accumulations` に渡す（`dispatch.rs:548`）。
- 対して本番の他経路（`engine.rs:5030`, `5037`, `5544` 等）は `&mut self.public.card_accumulations` を正しく通す。
- `card_accumulations` は `card_events/counters.rs` の約25箇所で読み書きされ（カウンターカードの貯蔵・閾値判定）、「カードプレイ後カウンターから獲得」「貯蔵して閾値で獲得」系の効果の正本状態である。
- **帰結（仮説）**: Major-or-Minor 選択から Minor improvement をプレイした場合、そのディスパッチ中のカウンター読み取りが0を見、書き込みが捨てられる。
- 検証方法: この経路でカウンターカードをプレイ／トリガーする固定シードテストを1本追加して確認する。壊れているなら `dispatch_play_with_accumulations` + 実マップへの変更は数行の修正。

この一件は、**「状態を落とす基底ラッパが残っていること自体がリスク」**という候補Aの評価を裏付ける。

---

## 4. 決定: 何をリファクタリングするか

### 4.1 評価マトリクス（1〜5、5が最良）

| 候補 | 重要性 | 緊急性 | 便益 | 経済性（コストの低さ） | リスクの低さ | 総合 |
|---|---:|---:|---:|---:|---:|---:|
| **A: dispatch ラッパ解消** | 4 | 3 | 4 | 4 | 3 | **★採用（本命）** |
| **D: 死コード削除** | 2 | 2 | 2 | 5 | 5 | **★採用（先行）** |
| **B-1: legacy カバレッジ・ガード** | 4 | 3 | 3 | 5 | 5 | **★採用（並行・小）** |
| B-2: 二重エンジンの完全統一 | 5 | 3 | 5 | 1 | 2 | 保留（別Issue・計測前提） |
| C: 巨大 match / enum 再構成 | 3 | 2 | 3 | 2 | 1 | 見送り |
| E: ファイル分割 | 2 | 1 | 2 | 3 | 4 | 保留 |
| F: ビルダー / クレート分割 | 1 | 1 | 1 | 2 | 3 | 見送り |

### 4.2 決定事項

**リファクタリングする対象は「dispatch 層のラッパ解消（候補A）」である。** 便益（毎回の新規イベントサイト・新規カード仕組みバッチの摩擦解消）に対して、段階化によりコストとリスクを抑えられる最も費用対効果の高い対象と判断した。

これに先立って、および並行して次の3点を行う。

1. **PR-1（先行・即日）: 死コード削除（候補D）** — `legacy.rs` の4関数と `dispatch_work_phase_start`、約149行。呼び出しゼロを確認済みで、リスクが最小。PRとして分けることで候補Aの差分を純化する。
2. **PR-0（検証先行）: §3 の `model.rs:6354` 経路の検証** — テスト1本で真偽を確定し、壊れていれば数行のバグ修正として先にマージする。候補Aの設計判断（正本シグネチャ）にも影響するため最優先。
3. **PR-3（並行・小）: legacy 投影経路のカバレッジ・ガード（候補B-1）** — 全281バリアント × レガシー実装の差分を「既知の非対象 allowlist」付きテストとして固定する。挙動不変で、今後の新バリアントがレガシー投影（AI評価）で無言に落ちることを検出する。完全統一（B-2）より先に、腐敗を止める仕組みを置く。

### 4.3 見送りの明示

- **候補C（enum 分割・4本の巨大 match 統合）**: serde バイト列 / `content_hash` / v5 `state_hash` の安定性という正本制約に対し、コストが上回る。3本の exhaustive match は安全網として機能している。
- **候補B-2（dispatcher への完全統一）と `policy.rs` キャッチオール是正**: 挙動変更を伴い、AI強度の再測定（GitHub-hosted での大量試合）が必要。AGENTS.md 第10項に従い、計測計画のある別 Issue として扱う。
- **候補E / F**: 便益が小さく、並行PRのコンフリクトと変更リスクが上回る。

### 4.4 候補Aの実装方針（決定内容）

- **方針: 「1イベントサイト = 1 正本シグネチャ」へ集約する。**
  - 段階1: 本番が呼んでいる「最も豊かな変体」を各サイトの正本とし、基底・中間ラッパを廃止またはテスト用サポートへ移す（本番利用が0のものを優先: `dispatch_after_worker`, `dispatch_start_round`, `dispatch_harvest_field`, `dispatch_after_clay_construction`, `dispatch_after_harvest_bake`, `dispatch_after_harvest_complete`, `dispatch_after_sow`, `dispatch_round_end`, `dispatch_work_phase_end`）。
  - 段階2: 共通ストレージ（`cards`, `players`, `improvement_market`, `delayed_well`, `event_budget`, `card_uses`, `card_uses_game`, `card_use_limits`, `pending`, `card_accumulations` …）を1つの構造体にバンドルし、引数20〜44個を10個以下に。`#[allow(clippy::too_many_arguments)]` 64件を削減。
  - 状態を捨てず通す「豊かな変体だけを残す」ことで、§3 のような使い分けミスを**構造的に表現不能**にする。
- **保存形式への影響: なし**（`DispatchContext` / `PhaseTriggerData` のうちシリアライズされるのは `PhaseTriggerData` のみで、フィールド追加・削除を伴う変更は行わない。ランタイム専用の `DispatchContext` は serde 対象外とコメントで明記済み）。
- **検証ゲート**: `cargo fmt --all -- --check`、`cargo clippy --locked --all-targets --all-features -- -D warnings`、変更対象の `cargo test --locked --lib/--test`、既存の等価テスト（`equivalence_*`, `*_match_the_dispatcher`）と `audit_p2_1_exhaustive_tests::all_registry_cards_driven_through_production_paths` を必ず通す。PR 本体に GitHub Actions のチェック名・結論・run URL を記録する（AGENTS.md 第18項）。

---

## 5. 実施順序と範囲

| PR | 内容 | 想定差分 | 前提ゲート |
|---|---|---|---|
| PR-0 | `model.rs:6354` 経路の再現テスト追加（＋必要なら数行修正） | テスト1本 ± 数行 | 該当テスト + 等価テスト |
| PR-1 | 死コード削除（候補D、約149行） | −149行 | fmt / clippy / 全libテスト |
| PR-2 | **dispatch ラッパ解消 段階1**（本番正本への集約、テストサポート化） | −400〜600行、呼び出し側 約150箇所 | fmt / clippy / 統合・等価・監査テスト |
| PR-2b | dispatch ラッパ解消 段階2（引数バンドル構造体） | −200〜400行 | 同上 + クレート全体テスト |
| PR-3 | legacy 投影カバレッジ・ガードテスト（候補B-1） | +50〜80行 | 挙動不変であることの確認 |

各 PR は `1 Issue = 1 ブランチ = 1 PR` に従い、レーンBの変更許可範囲（`docs/agents/card-worker.md` §2）を超えるため、通常のエンジン改修フローで扱う。

---

## 6. 未検証事項・制約（正直な記録）

1. **本サンドボックスに Rust toolchain が無いため、`cargo fmt` / `clippy` / `test` を一度も実行していない。** 本レポートの行数・呼び出し数・死コード判定は grep/python の静的実測であり、実ビルドでの `dead_code` 警告・未使用 import・借用エラーは未確認。
2. §3 の `model.rs:6354` は**未検証の仮説**。実際にカウンター効果がその経路で発火するかは固定シードテストでの確認が必要。
3. 候補A の呼び出しサイト数は静的解析（`#[cfg(test)]` リージョンの行追跡）による分類であり、テストハーネス経由の動的呼び出しは含まない。
4. CI 所要時間（50〜132秒）は `docs/ci-performance.md` の既存実測値であり、本調査での再計測ではない。

---

## 7. 実施結果（2026-12-18、GitHub Actions で検証してマージ済み）

本サンドボックスに Rust toolchain が無いため、全ての検証は GitHub Actions（ubuntu-24.04 ホストランナー）で実施した。下表の run URL が各 PR の結論の証跡。

| PR | Issue | 内容 | 結果 |
|---|---|---|---|
| [#2125](https://github.com/cueikusuta/agricola-re-ai/pull/2125) | #2122 | 候補D: 死コード5関数の削除（`legacy.rs` 旧フック4＋`dispatch_work_phase_start`、−117行） | **マージ**（6/6 pass、[run 50269030149](https://github.com/cueikusuta/agricola-re-ai/actions/runs/50269030149)） |
| [#2126](https://github.com/cueikusuta/agricola-re-ai/pull/2126) | #2121 | §3 の仮説を**赤→緑**で確定・修正。`model.rs` の Minor 分岐が使い捨て `card_accumulations` に書いていた | **マージ**（[run 50276179177](https://github.com/cueikusuta/agricola-re-ai/actions/runs/50276179177)） |
| [#2141](https://github.com/cueikusuta/agricola-re-ai/pull/2141) | #2123 | 候補B-1: `tests/test_legacy_effect_coverage.py`（全284バリアント − legacy側46件 = allowlist 238件、双方向検証） | **マージ**（428 tests OK、[run 50278861723](https://github.com/cueikusuta/agricola-re-ai/actions/runs/50278861723)） |
| — | #2112 | 候補A 段階1（dispatch ラッパ解消） | **スキップ（重複回避）**、後述 |

### 7.1 §3 の仮説は「実在」だった（PR-0 の赤）

回帰テスト `a095_granted_action_minor_keeps_card_accumulations` だけを投げたコミット `85c1469` で `cargo test` が失敗（clippy は通過）。修正（`dispatch_play_with_accumulations_and_space` + `&mut public.card_accumulations` + `None`）で全チェック緑。**§6.2 の「未検証の仮説」は解消済み。**

- 修正コミットは並行する自動化（atelier）が同じブランチに `6d00e71` として投入しており内容は同等だった。force push はせずマージ（`34bdb57`）で統合した。
- ついでに main 側の破綻を解消: `de057f8`（#1702）が `docs/card-implementation-diff.{json,md}` の再生成漏れを起こし、`test_card_impl_diff` の2テストが **main ツリー上で常に失敗**していた（`code_cards` 487→488、`default_registry_cards` 475→476）。再生成して本 PR に含め、main を緑に戻した。

### 7.2 候補A（PR-2）は重複作業のためスキップ

`dispatch.rs` の実測（削除後）: 36関数のうち純転送ラッパは **15関数・約620行**。base 系の本番呼出しは `dispatch_play` の1件のみで、それは PR-0 で解消済み。

一方、**別セッションのブランチ `arena/40e4084e-agricola-re-ai`（HEAD `a494ae1`、09:30 UTC）に段階1と同等の作業が既に存在**する:

- `PhaseTriggerData` の共通構築を `boundary_trigger(...)` として抽出（`WorkPhaseStart` / `WorkPhaseEnd` / `RoundStart` の3サイト）
- ユニットテスト `boundary_trigger_keeps_the_site_and_owns_its_snapshot` を追加
- スナップショット・発火順・pause 処理は各サイトに残す（Issue の「複数サイトを一律に統合しない」に整合）
- Rust 全テスト成功・性能ジョブのみ #2124 で失敗と同セッションが報告。**PR は未開設**

二重実装は競合と重複 PR を生むため、ユーザー判断のもとスキップし、経緯を [#2112 のコメント](https://github.com/cueikusuta/agricola-re-ai/issues/2112#issuecomment-7838491186)に記録した。**段階2（引数バンドル構造体、§4.4）は当該ブランチの PR マージ後も本 Issue に残る。**

### 7.3 残る論点

- **#2114（旧フック調査）**: 調査結果は Issue に還元済み。クローズ可否は未判断。
- **#2113（カード分割）**: 調査時点で保留。変更しない。
- **候補C / B-2 / E / F**: §4.3 のとおり見送り・保留のまま。
