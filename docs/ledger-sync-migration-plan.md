# Ledger Sync pre-merge 化の観測・段階2設計・長期案

> 2027-01-02: 必須化（`vars.LEDGER_PRE_MERGE_REQUIRED=true`）以降、`card-audits.yml` の report-only 2 ステップ（`Resolve PR card scope` / `Report sync_card_ledger status`）は削除しました。観測手順は歴史的記録として残します。台帳 drift の検査は PR の `Ledger pre-merge gate` が単一所有者です。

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
| 2026-12-28 部分（02:16–04:30Z） | 44 | 0 | 44 | 0 | 0 | 0 | 44 | 0 | scope 1.9 / check 2.9 | 未集計 | 59（00:00–04:30Z、push 38 / workflow_run 21） | #4189 01:58Z・#4203 03:07Z マージ後。44 unique head |
|  |  |  |  |  |  |  |  |  |  |  |  |  |

2026-12-28 部分観測の内訳（取得 2026-12-28T04:35Z、`card-audits.yml` の run 100件のログを `gh run view --log` で取得し `LEDGER_SYNC_SCOPE` / `LEDGER_SYNC_SCOPE_RESULT` の確定値だけを計数）:

- マーカーのある run は 44、すべて `LEDGER_SYNC_SCOPE kind=shared` かつ `LEDGER_SYNC_SCOPE_RESULT rc=1`。clean 0 / drift 44 / checker error 0。scope `cards` は 0 で、CI 上では scoped check が一度も実行されていない（単体テストのみ）。
- 全件が `shared` になる原因は `ledger_pr_scope.py` の分類が「カード固有パス以外の `src/`・`tests/`・`scripts/`・`data/bga-card-base-ledger.csv` が1つでもあれば `shared` に畳む」ため。カード実装PRは `src/engine.rs`・`src/model.rs`・`src/lib.rs`・台帳CSV のいずれかを必ず触る (例: head `15ea7fa6` の A144 PR は `data/bga-card-base-ledger.csv`, `src/engine.rs`, `src/lib.rs`, `src/model.rs`, `src/model/pending_resume/room_event.rs`)。scope マーカーのある 43 run 中 32 run で `cards` が非空なのに `shared` 扱いになっている。
- 44/44 drift の直接原因は main 側の既存乖離。`main` の `sync_card_ledger.py --report` は A081 のみ `not_started -> in_progress` を検出する（ローカル 2026-12-28、約4.6秒）。`shared` 判定で全体 `--check` を走らせるため、PR と無関係な A081 の未同期だけで全 PR が rc=1 になる。
- step 実行時間はログの step 開始–マーカー出力の差（31 run で計測）: scope 解決の中央値 1.9 秒（最大 3.8 秒）、scoped/full check の中央値 2.9 秒（最大 5.1 秒）。ローカル単体実行の約18秒より短いのは CI の checkout が浅く、コマンドが同じ job 内で直前に走った処理の影響を受けるためで、設計上の見積もりにはローカル値と CI 中央値の両方を併記する。
- この時点で現行の `shared` 全件チェックを必須化すると、観測対象 44 run の 100%（44/44）が落ちる。main の A081 を同期しても、PR が触ったカード以外の未同期が生じるたびに同じことが起きるため、必須化の前提として下記 2.3 の「base との差分」判定が必要。
- 同日 00:00–04:30Z の `Ledger Sync` は 59 run（success 54 / cancelled 5、push 38 / workflow_run 21）。参考として report-only 44 run × 約4.8秒 = 約3.5ランナー分/2h14m の追加コストに対し、Ledger Sync は 59 run × 平均（未計測）で推移している。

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

## 2.1 段階2実装の確定仕様（案A: pre-merge 必須チェック）

段階2は「PR が持ち込んだ状態についてだけ」台帳の一致を必須化する。既存の post-merge `Ledger Sync` は必須チェックが安定するまで保険として残し、最後に自動PR作成だけを止める。

### 2.1.1 対象カード限定の fail-closed API（実装済みの確認）

`scripts/sync_card_ledger.py` の `--cards` は `#4203` で実装済みで、次の契約を満たす（`tests/test_sync_card_ledger_scope.py` で担保）:

- `--check --cards <IDS>`: 指定カードの台帳CSVまたは仕様JSONに差分があれば rc=1、なければ rc=0。指定カード以外は判定しない。
- `--report --cards <IDS>`: 読み取り専用で常に rc=0。内訳と変更カードだけを表示する。
- 書き込みモード `--cards <IDS>`: 指定カードの行と `data/bga-card-specs/<ID>.json` だけを更新する。スコープ外ファイルは読み書きしない。
- fail closed: `--cards` が空文字列、カンマ区切りに空要素がある、ID が重複、または台帳に存在しない ID を含む場合は何も書かず **rc=2**。`--report`/`--check`/書き込み以外のモードとの併用も argparse エラー（exit 2）。`--check` は入力不備や例外でも 2 を返す。
- 入力値は `A-E + 3桁` の ID として台帳集合と照合する。大文字小文字の正規化はしない（現行実装どおり小文字は unknown として rc=2）。

CI からは `--check --cards <PRのカード集合>` を呼ぶ。検査対象のカード集合は `Card:` 行と changed files のカードIDの和集合とし、**カード ID が1つも抽出できないのにカード固有パスを変更している場合は scope error として失敗させる**。ただし docs だけの PR 等、カードに無関係な変更は `none` として pass 扱い（skip ではなく「チェック対象なし」の成功を明示記録する）。

### 2.1.2 scope 分類の変更（必須化前に必要な修正）

現行 `scripts/ledger_pr_scope.py` は `cards` と `shared` を排他的に分類するため、カード実装PRのほぼ全件が `shared` に落ち、全体 `--check` が走って無関係な既存 drift で落ちる（観測 44 run の全件）。段階2では次のように変更する。

- 出力を独立した2軸に分ける: `cards`（PRが変更・参照するカードIDの集合）と `shared_paths`（カード固有ファイル以外の変更パス）。`kind` は後方観測用に残すが、判定には `cards` と `shared_paths` を併用する。
- `shared_paths` の扱いを細分化する:
  - 台帳変更 `data/bga-card-base-ledger.csv` と `data/bga-card-specs/<ID>.json` は、変更行の `card_id` / ファイル名の ID が `cards` に含まれていれば「スコープ内の台帳更新」として扱い、`shared` に数えない。含まれない ID の台帳・仕様を変更している場合は fail closed（`scope error`）。
  - `src/cards/per_card/<id>.rs` や `src/cards/...` のカード固有ファイルは cards のみ。
  - `src/`・`tests/`・`scripts/`・`web/` の共有ファイルは `shared_paths`。
- 抽出検証は現行どおり: PR 本文スナップショットファイル必須、files API 前後での head/base 一致、`changed_files` 件数と取得ファイル数の一致、非 `pull_request` イベントは `scope error`。いずれも fail closed。
- `scope_kind` の意味は観測用に `cards`（cards 非空・shared 空）、`shared`（shared 非空）、`none`、`error` のまま維持し、判定ロジックは `cards` と `shared_paths` を直接参照する。

### 2.1.3 必須チェックの判定手順（gate スクリプト）

新規 `scripts/ledger_premerge_gate.py` が scope 出力を受け取り、次を順に判定する。終了値は 0（pass）、1（drift）、2（checker/scope error）、3（override 適用で pass を明示記録）とし、1・2 は必須チェックを落とす。

1. scope 抽出結果が `error` の場合は rc=2。`cards` が空で `shared_paths` も空（docs のみ等）なら pass（summary に `no ledger scope` を記録）。
2. `cards` が非空なら `python3 scripts/sync_card_ledger.py --check --cards <CSV>` を実行する。
   - rc=0: ここまで pass。
   - rc=1: drift。summary にカードIDと `--report --cards` の差分を出す。
   - rc>=2: checker error として即 fail。
3. `shared_paths` が非空なら、共有ファイル変更が他カードの導出状態を変えうるため full 判定を行う。ただし既存 drift と区別するため **base との差分**で判定する:
   - merge-base（PR の base SHA）と PR head の2つの checkout で `python3 scripts/sync_card_ledger.py --report --json` を実行し、正規化した差分エントリ集合を得る。`--report --json` は新設し、`{"ledger": [{"card_id","before","after"}], "spec": [{"card_id","before","after"}], "review_queue": int}` を stdout に1 JSON 返す。JSON が壊れている、カードID重複、キー欠落、rc>=2 の場合は fail closed（rc=2）。
   - `--report --json` が出力するのは `implementation_status` の遷移であり、台帳CSV行と仕様JSONの status を `kind=ledger/spec` として区別する。非 status フィールドの変化はこの差分の対象外。
   - 差分はカードID集合ではなく、`(kind, card_id, before, after)` の正規化タプル集合で比較する。`new_drift = head_entries - base_entries` が空なら pass（main の既存 drift は落とさない）。同じカードIDでも before/after が変わった場合は新しいエントリとして扱うため、既存 drift カードの悪化（例: base A081 `not_started -> in_progress`、head A081 `not_started -> implemented`）や台帳と仕様JSONの別項目 drift を見逃さない。`new_drift` の全カードが `cards` の部分集合なら step 2 の scoped 結果に委ね、スコープ外カードを含む場合は rc=1 で対象カードID・kind・before/after の一覧と「PR に台帳同期を含めるか T3 集約へ回す」旨を出す。
   - base が取得できない・merge-base が解決できない・base 側の `--report --json` が失敗する場合は fail closed（rc=2）。古い base の結果を使い回さず、判定ごとに exact base SHA と head SHA を marker に固定する。
4. すべての判定結果を summary と `LEDGER_PR_GATE_RESULT kind=... cards=... rc=... base_sha=... head_sha=...` の機械マーカーで出す。ゲートは report モード（`--mode report`、常に rc=0）と required モード（`--mode required`）を持ち、CI の必須チェック化は required モードでだけ行う。

dry-run 検証手段: `python3 scripts/ledger_premerge_gate.py --mode report --changed-files-file work/changed.txt --body-file work/pr-body.txt --base-sha <sha>` をローカルで実行し、CI と同じ判定 JSON を得られるようにする。

### 2.1.4 誤検知時の逃げ道（常設スキップを作らない担保）

1. まず `python3 scripts/sync_card_ledger.py --report --cards <IDS>` と gate の summary を確認し、自分のスコープ外の drift なら required check を外すのではなく、そのカードの owner / T3 統合担当へ移管する。スコープ内 drift は PR 内で `--cards <IDS>` の同期結果（台帳・仕様JSON）を同梱して直す。
2. 保護された受入契約（既存 hold / `protected_status_contract` / `historical_acceptance_disputed`）は逃がさず、規約どおり個別レビューで扱う。台帳の `implementation_status` を手作業で書き換えて drift を消さない。
3. T3 統合担当だけが使える明示的な上書きラベル `ledger-sync:override` を用意する。ゲートはラベルの存在やコメント本文の文字列だけで pass にはしない:
   - コメントの**発行者権限**を GitHub API で検証する。PR コメントの author login が、リポジトリ設定で指定した承認済み T3 統合担当リスト（`vars.LEDGER_OVERRIDE_ACTORS` の actor 名または T3 担当チームの write 権限メンバー）に含まれ、かつコメント先頭が `Agent: t3-integrator | model: <確認できたモデル名>` であることを要求する。第三者が同じ文字列を書いたコメントは無効（fail closed、rc=2）。
   - コメントは**現在の head/base に束縛**する。`Head: <PR head の40桁SHA>`、`Base: <PR base の40桁SHA>`、`Ledger override: <理由>`、`Tracking: #<Issue番号>` の4項目がすべて現在の PR の値と一致しなければならない。head が1回でも進んだ時点で旧コメントの override は無効になり、再レビュー・再発行が必要（古い head の理由を再利用できない）。追跡 Issue にはユーザー本人の承認記録を含める。
   - ゲートは override 適用時も判定結果（rc・対象カード・差分）を副作用として記録し、pass ではなく rc=3 として「override 適用」を明示する。override は PR + exact head + exact base の単位で有効で、PR が閉じるか head が変われば自動的に失効する。
   - ラベルは**マージ前に削除しない**。最終ゲートの表示と承認記録が食い違わないよう、ラベルを付けたままマージし、マージ実行者が PR 本文・マージ記録に理由・追跡 Issue・担当・対象 SHA を残す。マージ後の日次監査で、マージ済み PR の override 使用を一覧化し追跡 Issue のクローズ状況を確認する。open PR で override が24時間を超えたものは T3 へ再確認を差し戻す。
   - リポジトリ設定で恒久的にスキップできる変数・パス除外リストは作らない。`vars.LEDGER_PRE_MERGE_REQUIRED` はゲート全体の有効化フラグで、true のときに required モードを有効にするだけ（skip 用途には使わない）。緊急停止は変数を false に戻し、必須チェック設定を外す手順として記録する。
4. スクリプトのバグが原因なら、ラベルで逃がす前に回帰テストを追加して修正する。gate の rc=2 が続く場合は `ledger_pr_scope` / `sync_card_ledger` の self-test とログの marker を確認する。

### 2.1.5 有効化・ロールバック手順（ユーザー承認後）

1. 本設計の実装PR（gate スクリプト、scope v2、`--report --json`、テスト、workflow への report モード追加）をマージする。実装PRでは required モードを有効にしない。
2. report モードで最低3日（可能なら5営業日）観測し、checker/scope error が 0、override が 0、scoped チェックの clean 率が十分であることを確認する。観測表へ追記する。
3. ユーザー承認を得て、リポジトリ変数 `LEDGER_PRE_MERGE_REQUIRED=true` を設定し、branch protection の必須チェックに `Ledger pre-merge gate` を追加する。同時に「Require branches to be up to date before merging」を有効にし、base が進んだ PR は最新 base を取り込んで再実行させる。設定後の PR で required モードが drift を正しく落とし、override 付き PR が記録付きで通ることを1件ずつ試験する。
4. 必須化後、main の `Ledger Sync` が一定期間 no-op（生成差分なし）であることを確認し、`ledger-sync.yml` の `sync` ジョブの自動PR作成を停止する。保険として日次の `--check --report` は残す。
5. ロールバック: 変数を false に戻し、branch protection の必須チェックから `Ledger pre-merge gate` を外す（または「up to date」条件を解除する）。workflow 自体は report モードで残るため観測は継続できる。自動PR停止は `ledger-sync.yml` の切り戻しPRで復旧する。

### 2.1.6 テスト・受入条件

- `tests/test_ledger_premerge_gate.py`: scope error / cards clean / cards drift / rc>=2 / shared 変更で `new_drift` が空・スコープ内・スコープ外 / 同一カードIDで before/after が悪化・変化した場合 / 台帳と仕様JSONのfield drift / base 取得失敗 / base 側 JSON 異常 / override の検証（発行者権限、Head/Base/理由/Tracking の一致、旧 head コメントの拒否、文字列だけの偽コメント拒否、ラベルなし）/ override なし / `--mode report` は常に 0、を単体テストで固定する。
- `tests/test_ledger_pr_scope.py` に scope v2 の2軸出力と台帳行 ID 照合のテストを追加する。
- `tests/test_sync_card_ledger_scope.py` に `--report --json` の出力契約と異常時の rc=2 を追加する。
- CI: 専用の `Ledger pre-merge gate` workflow を `paths` フィルタなしで全 PR に起動し、report モードの判定結果を marker と summary に出す。`Card and player audits` は paths フィルタ付きなので必須チェックの器には使わない。required モードは `vars.LEDGER_PRE_MERGE_REQUIRED` が true のときだけ有効化する。workflow は event の固定 commit（`github.sha`）を checkout して検査スクリプトだけを取り出し、gate が immutable な base/head SHA から head 用の一時 worktree を作って scoped check と `--report --json` を実行する（`--evaluate-head-worktree`）。base はさらに別の一時 worktree で評価する。`--require-up-to-date` は PR API の head 一致と `base.ref` の現在 SHA を確認し、既定の `--base-advanced-policy fail` では event の base SHA が古い場合に fail closed とする。required workflow は `--base-advanced-policy retry` を使い、base 進行時または head が behind のときは最新 base と PR head の非破壊な合成マージツリー（`git merge-tree --write-tree`）で再評価する。再取得中に base がさらに進んだ場合は最大3回 retryし、確定不能・merge conflict は rc=2 で fail closed とする。PR ブランチは書き換えない。retry ごとに最新 base/head で scope を再生成し、合成マージツリー評価と組み合わせる。git 履歴は workflow checkout を fetch-depth: 1 とし、PR の base/head と、base 進行時に GitHub compare API が返す merge-base だけを `--depth=1` で追加取得する。合成マージは、base/head のツリーと merge-base を親に持つ一時ラッパー commit に `git merge-tree --write-tree` を実行するため、全履歴なしでも同一の 3-way マージツリーが得られる。合成 commit はローカルオブジェクトのみで PR ブランチ・ref は変更しない。override workflow も `fetch-depth: 1` で checkout し、identity step が解決した PR の base/head SHA だけを `git fetch --no-tags --depth=1` で追加取得する。また override workflow は publish の identity 期待値と評価 base がずれないよう retry を使わず `fail` 方針とする。マージ直前にも同じ base/head SHA の再照合を行う。required gate workflow の起動は `opened` / `synchronize` / `reopened` のみに限定する。PR 本文の `Card:` 行に依存していた評価は本文編集で verdict が変わり得たため、gate の scope は変更ファイルと台帳差分だけを使い、本文は空として扱う。これにより `edited` 起動を外しても scope が古くならない。override 経路は別 workflow `ledger-gate-override.yml`（`labeled`/`unlabeled` と override ラベル付き PR の `issue_comment`）に分離し、通常ラベル操作では required workflow を起動しない。別 workflow は override イベント時に通常ゲートと同じ scope/gate 評価を実行し、`scripts/ledger_override_check.py` が Checks API で required 名 `Ledger pre-merge gate` の check run を head SHA に書く。success になるのは実ゲートが required 評価で rc=0（clean）または rc=3（rc=1 drift に対する有効な override）のときだけで、rc=1（override なし drift）・rc=2（checker/scope 異常、古い base、未実行）は failure になる。publish 前に評価済みの head/base SHA と現在の PR head/base・base ref の一致を再確認し、評価後に head が進んだ場合や base が動いた場合、API 不明時は別 SHA へ success を転写せず中断する。override 撤回時や PR の base branch 変更（`pull_request` edited の base 変更）も実ゲートを再評価するため、通常ゲート由来の override success も含めて同じ権威ある評価で更新される。本文編集だけの edited イベントは job-level 条件で除外し、concurrency も job-level に置くことで対象外イベントが正準評価をキャンセルしない。publish は gate の単一 marker の mode/rc/base/head/override と process exit 0 を照合し、欠落・複数・矛盾時は failure として扱う。identity 照合失敗時は評価済み head に failure を書くが、check-run API 自体が失敗した場合は旧 required 成功が残り得るため、その場合は workflow を失敗させ、merge 前に required check run の SHA と時刻を確認する。両 workflow は同じ concurrency group を共有して同時実行の競合を直列化し、report モード時は override workflow 自体を起動しない。base branch が評価中に進んだ場合は、最新 base を取得して合成マージツリー（head と最新 base の非破壊 git merge-tree）で評価をやり直す（`--base-advanced-policy retry`）。再取得中に base が再び進んだ場合は最大3回まで再試行し、確定できない場合やマージ不能時は fail closed（rc=2）とする。評価した head/base の一致確認は publish 側でも維持する。ローカルで Cargo/rustc は実行せず、最新 HEAD の GitHub Actions で確認する。
- override が有効な場合は marker を `rc=3 override=valid` とし、required モードの step 終了値は 0（記録付きの通過）にする。scope/checker error の rc=2 は override の対象外で fail のまま。
- 受入条件: (a) 既存 drift（A081 など）と完全一致するエントリだけの PR が落ちない、(b) スコープ内 drift と同一カードIDの悪化/変更の PR は必ず落ちる、(c) checker error と scope error は必ず落ちる、(d) 権限のない発行者・旧 head のコメント・文字列だけの override は効かず、exact head/base に束縛された権限確認済み override のみ rc=3 で通る、(e) 常設スキップの設定が存在せず、ラベルはマージまで保持される。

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

## 4. 段階3: Ledger Sync 自動PR停止の提案（承認待ち）

段階2の required gate（`Ledger pre-merge gate`）が有効になったため、main へ入る変更は PR 時点で対象カードの台帳・仕様JSON差分を検査される。次の段階として、post-merge の `Ledger Sync` 自動PR生成を停止し、日次 schedule の read-only チェックだけを保険として残す。

### 4.1 停止前の前提

- main の現在の台帳 drift を解消する。2026-12-28 06:22Z 時点の main は A081 が `not_started -> in_progress` の drift を1枚持ち、既存の `ledger-sync/auto` PR #4155 が更新中。停止前に #4155 をマージするか、同等の最終同期を1回通して `python3 scripts/sync_card_ledger.py --check` が rc=0 になることを確認する。
- override 適用（marker rc=3）は「承認された drift 例外」であり台帳 clean の根拠にしない。`ledger-sync:override` でマージされた PR の Tracking Issue を棚卸しし、残っている台帳負債を停止前に通常PRで解消する。未解消の負債がある間は停止しない。
- gate の required *mode*（workflow が `vars.LEDGER_PRE_MERGE_REQUIRED=true` で rc=1/2 を job fail にする）と、GitHub の実必須チェック設定は別物として確認する。2026-12-28 06:32Z に当環境から読み戻した値: branch protection の required checks は `["CI required", "Ledger pre-merge gate"]`、`strict=true`、`enforce_admins=false`。ruleset 一覧にも `main: CI required` (active) がある。停止前に正規担当が同じ値を読み戻し、管理者バイパス・merge queue 等の合流経路も含めて「main に入る変更が gate を通る」ことを確認する。
- required gate が直近の実 PR で正常に動作していることを確認する（2026-12-28 06:05–06:21Z の required 実行 14件: rc=0 4件、rc=2 8件（すべて `base branch main advanced` の fail closed）、テスト PR の rc=1 override なし1件・override 有効 rc=3 1件。通常カードPRの drift 検出はまだ0件）。

### 4.2 変更案（`ledger-sync.yml`）

自動PR生成を止めるため、`push` と `workflow_run` トリガーおよび `sync` ジョブ（App トークン、同期PRの作成・更新）を削除し、日次の read-only check ジョブだけを残す。

```yaml
name: Ledger Sync

on:
  schedule:
    - cron: '0 15 * * *'  # 日次保険チェック（UTC 15:00 = JST 0:00）
  workflow_dispatch:

permissions:
  contents: read

jobs:
  ledger-check:
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@v6
        with:
          fetch-depth: 1
      - name: Self checks
        run: |
          python3 scripts/sync_card_ledger.py --self-test
          python3 scripts/ledger_sync_ci_gate.py --self-test
      - name: Report ledger drift (read-only)
        run: |
          set +e
          python3 scripts/sync_card_ledger.py --check > "$RUNNER_TEMP/ledger-check.txt" 2>&1
          status=$?
          set -e
          echo "LEDGER_SYNC_DAILY_CHECK rc=$status"
          if [ "$status" -eq 1 ]; then
            echo "### Ledger sync drift detected (read-only; no auto PR)" >> "$GITHUB_STEP_SUMMARY"
            head -n 80 "$RUNNER_TEMP/ledger-check.txt" >> "$GITHUB_STEP_SUMMARY" || true
            exit 1
          elif [ "$status" -ne 0 ]; then
            echo "### Ledger sync check error (read-only)" >> "$GITHUB_STEP_SUMMARY"
            head -n 80 "$RUNNER_TEMP/ledger-check.txt" >> "$GITHUB_STEP_SUMMARY" || true
            exit 1
          fi
          echo "ledger sync check clean (rc=0)" >> "$GITHUB_STEP_SUMMARY"
```

- `sync` ジョブと `wake` ジョブ、GitHub App トークン設定、`ledger-sync/auto` ブランチの自動更新を削除する。
- 日次チェックが drift を検出した場合は job を失敗させて通知し、自動では PR を作らない。修正は通常の PR で `python3 scripts/sync_card_ledger.py --cards <ID>` を実行して行う。検出時の修復担当は T3 統合担当（またはその時点の台帳 owner）とし、Tracking Issue を起票して通常PRで解消する。
- このリポジトリでは `schedule` が発火しないため、`nightly-gates-fallback.yml`（main の **成功した** Rust CI 完了を workflow_run で受ける）の `ci_nightly_fallback.py` の対象に `ledger-daily-check.yml` を追加し、24時間ガードで `workflow_dispatch` する。これは厳密な壁時計の日次ではなく「main の Rust CI が成功完了したときの24時間間隔チェック」であり、Rust CI が失敗・キャンセル、または main の push が24時間以上なければ実行されない。停止後は T3 統合担当（または Captain）が定期的に workflow_dispatch で発火と rc を確認し、失敗・未発火時は手動 dispatch で read-only 監視を継続する（確認期限は切替後24時間以内の初回実 run）。24時間判定は新 `ledger-daily-check.yml` の `workflow_dispatch` と `schedule` run を対象にし、旧 push run は含めない。
- 既存の `ledger-sync/auto` ブランチ・PR は削除しない。停止後も誰も更新しなくなるため、open のままなら監査対象として扱う。

### 4.3 影響の見積もり

- 2026-12-28 00:00–06:21Z の `Ledger Sync` は 76 run（push 55 / workflow_run 21、success 71 / cancelled 5）。直近の run 52238445861 は毎回 A081 の同期コミットを生成して既存 PR #4155 を更新しており、台帳が main で clean になれば大半は no-op になる見込み。従来ベースライン（移行設計時点）は 405 run/日 + 同期ブランチ CI 227 run/日で、停止によりこの範囲を削減できる。
- required gate の負荷・失敗: 上記 14件中、通常 PR の drift 失敗は0件。rc=2 の8件はすべて main 先着による更新待ちで、strict branch protection の想定動作。停止後も同じ strict 動作が残るため、PR が古い場合は `main` 取り込みで再実行が必要。
- 保険チェックのコスト: 1 run/日（約4.6秒/回のローカル実測、CI では数十秒）で、自動PR生成・同期ブランチ CI を不要にできる。

### 4.4 実行手順とロールバック

1. #4155（または最終同期PR）をマージし、main で `python3 scripts/sync_card_ledger.py --check` が rc=0 であることを確認する。
2. 本節の `ledger-sync.yml` 変更を適用する PR を作成・マージする（設定変更や自動PR停止を含むため `atelier:hold` を付け、承認後にマージする）。
3. 日次 schedule を `workflow_dispatch` で1回実行して `LEDGER_SYNC_DAILY_CHECK rc=0` を確認したうえで、少なくとも1回の実際の schedule 発火（cron 由来の run）が走り rc=0 であることを観測する。単発の workflow_dispatch 成功だけでは日次実証としない。
4. ロールバック: `ledger-sync.yml` の変更を git revert して push/workflow_run トリガーと `sync` ジョブを復元する。GitHub App のシークレット・変数は削除しないため、復元後は元の自動同期が再開できる。`ledger-sync/auto` ブランチと既存PRは削除せず保持する。
