# Ledger Sync pre-merge 化の観測・段階2設計・長期案

`#4189` で report-only の drift 計測を開始した。この文書は実装ではなく、数日観測の手順と記録先、段階2（必須化）の設計比較、台帳の `implementation_status` を生成物として持たない長期案の実現可能性をまとめる。

## 1. report-only drift の数日観測

### 対象

`.github/workflows/card-audits.yml` の `Resolve PR card scope` と `Report sync_card_ledger status` の2 step。

- 抽出処理: `scripts/ledger_pr_scope.py`（Card: 行 + 変更パス中の `[A-E][0-9]{3}`）
- PR 本文と changed files の取得には `pull-requests: read` 権限を使用。イベント head と API 応答の head を前後で照合し、files API の件数が PR の `changed_files` と一致しない場合もエラーにする
- `scope_kind` は次の4つに分類する:
  - `cards`: 抽出したカードIDがある（カード単位の `--check --cards` を実行）
  - `shared`: カードIDのない `src/`, `tests/`, `scripts/` または台帳CSVへの変更がある（unknown/shared として全体の `--check` を実行し、T3 集約対象にする）
  - `none`: カードにも shared path にも該当しない（対象外。check を実行しない）
  - `error`: API 失敗・head 不一致・ファイル件数不足など（計測せずエラーとして記録）
- 結果は rc に応じて `clean` / `Ledger sync drift` / `Ledger sync check error` に分類し、非ブロッキング annotation と summary に出す。いずれも `exit 0` のため必須チェックは落とさない。

### 観測期間と記録先

- 期間: 最低3日（可能なら5営業日）。各日 UTC の 00:00–24:00 を1行として集計する。基準開始は `2026-12-28`。
- **記録先はこの文書の「観測記録」表**。生の run 一覧は `~/.capy/work/agri33/ledger-report-only/<YYYY-MM-DD>.json` など作業ツリー外に保存し、集計値だけを表へ転記する。PR/Issue に添付するときは取得時刻（UTC）とコマンドを併記する。

### 日次取得手順

```bash
# 全体の CI 指標（Card and player audits の平均時間・run 数と Ledger Sync の run 数を確認）
python scripts/ci_metrics.py --hours 24 --json > work/ci-metrics.json

# card-audits の run 一覧を取得
gh run list --repo cueikusuta/agricola-re-ai --workflow card-audits.yml \
  --limit 200 --json databaseId,headSha,createdAt,conclusion > work/card-audits-runs.json

# 各 run のログから機械markerだけを数える（ANSI除去後、値形式を厳密に一致させる）
gh run view <RUN_ID> --repo cueikusuta/agricola-re-ai --log \
  | sed -E 's/\x1b\[[0-9;]*m//g' \
  | grep -E 'LEDGER_SYNC_SCOPE kind=(cards|shared|none|error) cards=(-|[A-E][0-9]{3}(,[A-E][0-9]{3})*) head=[0-9a-f]{40} run=[0-9]+ attempt=[0-9]+$|LEDGER_SYNC_SCOPE_RESULT kind=(cards|shared) cards=(-|[A-E][0-9]{3}(,[A-E][0-9]{3})*) rc=[0-9]+ run=[0-9]+ attempt=[0-9]+ head=[0-9a-f]{40}$'
```

- `Card and player audits` の step が実行された run を分母にする（パス条件で workflow 自体が起動しない PR は含めない）。
- `LEDGER_SYNC_SCOPE` は PR scope 解決の結果（cards / shared / none / error を1 run 1回）、`LEDGER_SYNC_SCOPE_RESULT` は実際に走ったチェックの結果（cards / shared だけ、rc=0/1/2...）を表す。両者を混ぜて数えない。
- `echo` やコマンド文字列は変数展開前の形でログに残ることがあるため、上の grep は kind/cards/rc/head/run/attempt の**値が確定した末尾形式**だけを拾う。
- `ci_metrics.py` の `workflows[name="Card and player audits"]` から `runs` / `avg_minutes` / `total_minutes` を、`Ledger Sync` 行と `events` から参考として run 数を記録する。
- step の実測時間は run の job log の step 表示、または `card-audits` の平均時間の前後差で見る。ローカル実測は約18.1秒/回（2026-12-28）。

### 観測記録

| 日 (UTC) | 観測 run | scope cards | scope shared | scope none | scope error | clean | drift | checker error | step 時間中央値 (秒) | card-audits 平均分 | Ledger Sync run/日 | 備考 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 2026-12-28（例） |  |  |  |  |  |  |  |  |  |  |  | 開始日 |
|  |  |  |  |  |  |  |  |  |  |  |  |  |
|  |  |  |  |  |  |  |  |  |  |  |  |  |

### 段階2へ進む判断材料

- 観測期間の `checker error` が 0 に近く、失敗が drift ではなく環境・スクリプト不具合なら先に修正する。
- drift 率が下がり、対象PRで check が安定して動いていること。
- 対象カードだけを安全に判定する手段（下記の scoped API または T3 集約）が用意されていること。これが無いまま必須化しない。
- report-only の追加コスト（1 run あたり約18秒）と、段階3で削減できる Ledger Sync 405 run/日 + branch CI 227 run/日の比較を記録する。

## 2. 段階2（必須化）の設計比較

### 案A: 対象カード限定の fail-closed API（推奨）

`scripts/sync_card_ledger.py` に `--cards` などのスコープ指定を追加し、PR が変更したカードだけを drift 判定対象にする。

- 例: `python3 scripts/sync_card_ledger.py --check --cards A001,B002`
- `--cards` のIDが空・重複・台帳/仕様に存在しない場合は **rc=2** で fail closed。スコープ外カードの drift は判定しない。
- `--report --cards` は読み取り専用。`--check` は指定カードの drift がある場合だけ rc=1。書き込みモードも指定カード以外を変更しない。
- CI は PR の `Card:` 行を主なスコープとし、必要なら changed files からカードIDを補完する。`Card:` のない基盤PR等は対象外とし、カードを変更しているのに ID が無い場合はスクリプトの対象欠落として fail closed にする。
- 未解決・所有外の drift は自分の PR に巻き込まず、そのカードの owner / T3 統合担当へ回す。

長所: post-merge の Ledger Sync を廃止でき、PR 内で即時に直せる。短所: スコープ抽出と `--cards` API の実装が必要。誤ったスコープでは見逃しが起きるため、ID検証と変更ファイルのクロスチェックが必要。

### 案B: T3 集約

台帳変更の owner を T3 統合担当に集約し、複数 PR の drift を一括で処理する専用同期 PR（またはバッチ）を作る。

長所: 既存の「共有ファイル1担当」と整合し、実装担当は台帳を触らない。無関係な drift の混入を防ぎやすい。短所: 同期 PR の作成・CI・待機が残り、run 削減効果は小さい。T3 の可用性に依存する。

### 推奨と逃げ道

**案Aを主、案Bを全体同期・例外処理の補助**とする。案Aだけが post-merge 自動 PR の廃止につながる。T3 集約は、複数カードにまたがる一括同期や、スコープ抽出できない基盤変更の受け皿にする。

誤検知・例外時の逃げ道:

1. まず `--report --cards` で差分を確認し、自分のスコープ外なら required check を外すのではなく、T3 / owner へ移管する。
2. 保護された受入契約（既存 hold）は逃がさず、規約どおり個別レビューで扱う。
3. T3 統合担当が発行する明示的な上書きラベル（例: `ledger-sync:override`）と理由・追跡Issueの記録を用意する。上書きはマージ時に削除し、常設の無条件スキップにはしない。
4. スクリプトのバグが原因なら、ラベルで逃がす前に回帰テストを追加して修正する。

## 3. 長期案: 台帳を生成物にしない（読み出し時に導出）

### 現状

- `data/bga-card-specs/*.json` は 840 ファイル、`data/bga-card-base-ledger.csv` は 841 行（ヘッダ含む）。
- `implementation_status` は `sync_card_ledger.py` がコードから計算して台帳と仕様JSONへ書き戻し、Ledger Sync が同期PRを出す。
- `implementation_status` を参照する Python スクリプトは約10本（`validate_bga_card_specs.py`, `run_spec_tests.py`, `check_bga_card_status_consistency.py`, `card_status_drift.py`, `card_spec_diff.py`, `sync_card_ledger.py`, `audit_card_reachability.py`, `build_bga_card_specs.py`, `collect_bga_card_data.py`, `progress_report.py`）。
- Rust 実行コードが台帳から読むのは主に `eligible_2/3/4` 等の裁定データで、`implementation_status` は主にコメント・テスト・レポート用。台帳そのものは `src/registry.rs` の `include_str!` で実行時に使われるため、CSV ファイル全体は残す必要がある。

### 提案

1. **裁定データと派生状態を分離する**。台帳・仕様JSONには人間が確定した情報（`review.status`、`unresolved_fields`、eligibility 等）だけを残し、`implementation_status` は読み出し時にコードから導出する。
2. **読み取り専用の導出 API を用意する**。既存の `collect_sources` / `index_cards` / `SourceIndex` を使い、`card_id -> {derived_status, reason}` を返す。既存の受入保留・明示的合意（`_STATUS_CONTRACT_HOLDS` 等）は別の裁定データとして入力に残す。
3. レポート・検証・テストは導出 API を呼ぶ。導出結果はキャッシュ可能な一時ファイルに出力し、リポジトリへ書き戻さない。

### 実現可能性の評価

- **技術的には可能**。導出ロジックと証拠収集は既に `sync_card_ledger.py` / `card_impl_diff.py` / `SourceIndex` に存在し、新規の解析器は不要。
- **変更範囲は中〜大**。約10本の Python スクリプトと関連テスト、仕様生成スクリプト・840件の仕様JSON・台帳CSVの列仕様に影響する。`implementation_status` を前提にしたテスト期待値やレポート出力を移行する必要がある。
- **性能面**。全件導出はローカルで約18秒（`--check` 実測）。CI の毎ジョブで呼ぶには一度だけ導出して JSON を共有する、またはテスト対象カードだけ導出する等の工夫が要る。
- **意味論の注意**。静的な証拠だけでは `tested`/`implemented` を証明できないという現行の保守的受入ポリシーは維持する。派生状態と、人間が承認した受入状態を混同しない。既存の明示的な受入手続きは残す。受入条件の正本は [`docs/card-acceptance-policy.md`](card-acceptance-policy.md)。
- **段階案**: ①既存フィールドを残したまま導出APIと比較レポートを追加 → ②参照スクリプトを導出へ移行 → ③台帳・仕様JSONへの `implementation_status` 書き戻しを停止 → ④不要になった列・フィールドを削除。②以降で `sync_card_ledger.py` の役割はレガシー互換・検証用に縮小する。

### 結論

長期案は有力だが、`implementation_status` の書き戻しはカード受入・検証・レポートの広い範囲に組み込まれており、直ちに置き換えるものではない。まず段階1の観測と段階2のスコープ付き必須化で自動PRのコストを抑え、並行して導出APIのプロトタイプを別PRで検証するのが現実的。標本検証の結果は [ledger-sync-derivation-prototype.md](ledger-sync-derivation-prototype.md) を参照。
