# モード別シミュレーター検証（Issue #108 / #110）

`--batch` は最終得点の集計しか出さないため、**試合が再演できたか・各行動後に不変条件が成立したか・保存復帰したか・観測が秘匿されたか・同一seedで再現するか**を判定できない。本書は、カードなしの全サポートモード（2・3・4人 × 追加アクションスペースON/OFF）でそれを1試合ごとに検証する仕組みを説明する。

実装：

- `src/verification.rs`：1試合分の検証ロジックと機械可読な結果型
- `src/bin/mode_verify.rs`：seed範囲を回して `games.jsonl` と `summary.json` を出力するCLI
- `tests/mode_verification.rs`：必須CIに残す小さなスイープ（各モード2 seed）
- `.github/workflows/mode-verification.yml`：mainへの関連変更で自動実行し、1,000試合目標の手動実行も可能（通常PR CIとは分離）。カードなし検証なので、カード定義・カード効果ハンドラだけの変更（`src/cards/**`、`src/card_events/**`、`src/card_events.rs`）では起動しない
- `scripts/mode_verify_summary.py`：集約のfail-closed検証（後述）
- `tests/test_mode_verify_summary.py`：集約規則の回帰テスト（正常・欠落・0件・重複・不一致）

## 1. 検証項目と、その限界

| チェック名 | 何を証明するか | 何を証明しないか |
|---|---|---|
| `completed_fourteen_rounds` | エンジンがラウンド14で終局し、行動ログが空でない | ルール解釈が公式に正しいこと |
| `final_state_invariants` | 終局状態が `Game::validate` を通る | 途中状態の不変条件（次項が担当） |
| `replay_matches_log` | `Game::replay` が全イベントを再適用し、前後ハッシュが一致する。`apply_recorded` は各行動後に `Game::validate` を呼ぶため、**行動ごとの不変条件**もここで検査される | ログに記録されない外部要因 |
| `save_restore_round_trip` | `save_json` → `load_json` が同じ状態ハッシュを返す。`load_json` 自身がイベント連鎖・版・初期手札を再検証する | ブラウザUIの永続保存（未実装） |
| `observation_structural_privacy` | 各視点の `Observation` の手札が本人の手札と完全一致し、シリアライズ結果に `hidden_round_deck` / `undealt` / `rng` / `hands` が現れない | **カードなしモードでは全員の手札が空**なので、このチェック単独では「非空の秘密手札の誤露出」を実証しない。`tests` 内のカードありフィクスチャ（`verified_basic_card_set(2)`、非空手札）で、他者カード混入と手札枚数の不一致を検出できることを別途証明している。非空秘匿の受入は #108/#110 のカードあり検証が担う |
| `seed_reproducible` | 同一設定・同一ポリシーで同じ最終ハッシュになる | ポリシー内部の壁時計依存（eval/greedy/randomは持たない） |

**1,000試合完走は安定性の試験であり、ルール正確性の証明ではない**（`docs/roadmap-m7-onward.md` 4.1）。本ツールは「完走した」だけでなく「再演・保存復帰・秘匿・再現が成立した」ことを要求するが、公式ルールとの照合は #108 の期待結果テストが担う。

検証は**カードなしのみ**を対象とする。カードありはM10の公式照合済みプール成立が前提であり、本ツールで任意のカードセットを「検証済み」と扱わない。

## 2. ローカル実行

```bash
cargo build --release --locked --bin mode_verify
./target/release/mode_verify \
  --players 4 --seeds 1000 --seed-start 700000 \
  --policy eval --out results/mode-4p-extra-false
# 追加アクションスペースONは --additional-action-space を付ける
# 分割実行は --shard 0 --shards 4（seedを index % shards で分割）
```

- 出力：`<out>/games.jsonl`（1試合1行の証拠）と `<out>/summary.json`（チェック別の合計・失敗一覧・平均時間・`seed_start`/`seed_end`・`GITHUB_SHA`）。
- 1試合でもチェックに失敗した場合、CLIは終了コード1を返す。
- 失敗は seed とチェック名で再現できる。同じ `--seed-start` と seed を指定すれば同じ試合になる。
- **seed範囲の契約**：開始前に `seed_start + seeds - 1` を検査し、`u64` を超える指定は終了コード2で拒否する（releaseビルドでのwrapによるseed再使用を防ぐ）。
- **シャード契約**：`--shards <= --seeds` を必須とし、seedが1つも割り当てられないシャードを許さない。

## 3. GitHub Actions（大量実行）

`Mode-wide Simulator Verification` は**関連する`main`へのpush時に自動実行**する。従来どおり**手動実行（`workflow_dispatch`）も可能**。

- 入力：`seeds`（各モードの試合数、既定1,000）、`seed_start`、`policy`。
- 自動起動時の固定値：`seeds=1000`、`seed_start=700000`、`policy=eval`。手動実行時は指定値を使用し、不正な値を黙って既定値に置換しない。イベントの`GITHUB_SHA`に全証拠を束縛する。
- 自動起動は`main`における`src/**`の主要ゲームコード・`mode_verify`・集約スクリプト・該当workflow・Cargo変更に限定。Web UI／ドラフト専用の差分、無関係な文書、PRでは6,000試合を実行しない。2026-12-26 の CI 負荷削減により、`src/cards/**`・`src/card_events/**`・`src/card_events.rs` だけの変更（カード定義・カード効果ハンドラのみ）はpathsの否定パターンで自動起動から除外される（[CIの実行条件](ci-performance.md)）。
- `concurrency`は実行中を中断しない。連続pushで保留が統合され得るため、すべてのコミットで証拠が残るとは限らない。完全な合格は各runの6モード/集約成功とArtifactで確認する。
- 6ジョブ（2/3/4人 × 追加タイルOFF/ON）が並列に走り、各モード同じseed範囲を使う。
- 各ジョブは `games.jsonl` / `summary.json` をArtifactへ保存する。
- `aggregator` ジョブが集約規則の単体テスト（`tests/test_mode_verify_summary.py`）を先に実行する。
- `aggregate` ジョブは `scripts/mode_verify_summary.py` で**fail closed**に検査する。検査内容：
  - 6モード（2/3/4 × OFF/ON）が過不足なく存在し、同一モードの `summary.json` が重複せず、想定外モードが無い
  - 各 `summary.json` がディスパッチ入力と一致（`seeds_requested` / `seeds_run` / `seed_start` / `policy` / `commit_sha`）、`shard==0` / `shards==1`、`passed+failed==seeds_run`、`failed==0`、チェック別合計が `seeds_run` と一致
  - 各 `games.jsonl` の行数が `seeds_run` と一致し、seedが**ディスパッチ範囲と完全一致**（重複・欠落・範囲外なし）、全試合が `finished` / ラウンド14 / 6チェック合格・最終 `state_hash` あり
  - `seeds_run=0` の空証拠、破損JSON、モード不一致はすべて失敗
- 通常PRの必須CIには**大量実行を含めない**。必須CI側は `tests/mode_verification.rs` の小スイープ（12試合）だけを実行する。

## 4. 実行記録

### 4.1 ローカル予備（実装確認）

2026-11-08、Windows 11 / `cargo build --release`。4人・60 seed・eval・追加タイルOFFで60試合すべて6チェック合格、平均約102 ms/試合（再演・保存復帰・再試行を含む）。

### 4.2 ローカルで6モード × 1,000試合

同じ2026-11-08、Windows 11 / release、`--policy eval`、seed 730000〜730999（各モード同一範囲）。

| モード | 追加タイル | 試合数 | 合格 | 失敗 | 平均 ms/試合 |
|---|---|---:|---:|---:|---:|
| 2人 | OFF | 1,000 | 1,000 | 0 | 39.9 |
| 2人 | ON | 1,000 | 1,000 | 0 | 44.7 |
| 3人 | OFF | 1,000 | 1,000 | 0 | 62.7 |
| 3人 | ON | 1,000 | 1,000 | 0 | 79.9 |
| 4人 | OFF | 1,000 | 1,000 | 0 | 149.2 |
| 4人 | ON | 1,000 | 1,000 | 0 | 132.9 |

合計**6,000試合、チェック失敗0**。全試合で6チェック（完走・終局不変条件・再演/行動毎不変条件・保存復帰・観測秘匿・seed再現）が合格した。

この実行は**ローカルWindows機**であり、ロードマップが原則とするGitHub-hostedランナーでの実行ではない。ハードウェア・負荷が異なるため、ms/試合は性能保証ではない。

### 4.3 GitHub Actions 実行（2026-11-08）

PR #181 の統合後、`main` 上で初回の手動実行を行った。

- Run: https://github.com/cueikusuta/agricola-re-ai/actions/runs/42497743020
- 実行SHA: `12f24d3079b33033db9bbaa7bbda5b87bcad74e3`（`main`）
- 設定: `seeds=1000` / `seed_start=700000` / `policy=eval` / 6モード

| モード | 追加タイル | 試合数 | 合格 | 失敗 | 平均 ms/試合 |
|---|---|---:|---:|---:|---:|
| 2人 | OFF | 1,000 | 1,000 | 0 | 18.9 |
| 2人 | ON | 1,000 | 1,000 | 0 | 35.8 |
| 3人 | OFF | 1,000 | 1,000 | 0 | 59.9 |
| 3人 | ON | 1,000 | 1,000 | 0 | 65.1 |
| 4人 | OFF | 1,000 | 1,000 | 0 | 95.3 |
| 4人 | ON | 1,000 | 1,000 | 0 | 97.9 |

合計 **6,000試合、チェック失敗0**。`aggregate` は fail-closed 検証（モード集合・ディスパッチ入力・summary・JSONLの件数/seed集合/6チェック）を通過し、`total games: 6000` を出力した。

#### この実行で見つかったワークフローの不具合（修正済み）

1. **`tee` が出力先ディレクトリより先に開かれる**：`2P OFF` ジョブだけが `tee: results/mode-2p-extra-false.stdout.json: No such file or directory` で失敗した。検証自体は1,000試合すべて合格しており、`results/` が無い状態で `tee` が起動する競合が原因。`mkdir -p results "$OUT"` を先に行い、stdoutを `$OUT/stdout.json` に置くよう修正した。
2. **集約がジョブ成否を見ていなかった**：上記の失敗ジョブがあっても `aggregate` は成功した（成果物自体は完全だったため）。`needs.verify.result == 'success'` を要求するステップを集約の先頭に追加した。
