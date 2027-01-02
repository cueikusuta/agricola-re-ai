# 現行ワークフローと進捗監視（2026-12-28 更新、数値は 2026-12-26 スナップショット）

本書は `cueikusuta/agricola-re-ai` の**現在の作業の流れ**と、進捗管理で見る指標を1ページにまとめた現状記述である。実装ルール・運用手順を新たに定めるものではなく、規約の正本は各節からリンクする文書にある。数値はすべて取得時点のスナップショットで、その後変わりうる。

## 0. 現在の姿勢（2026-12-28 ユーザー指示）

- **カード実装・受入タスクは停止中。** 以後は CI 効率化とワークフロー最適化のみを進める（計測→仮説→1レバー変更→再計測）。
- **ワークフロー変更は承認制。** `.github/workflows/` など CI・ワークフローの実行設定を変える PR は、ユーザー（Captain 経由）の承認後にマージする。
- **報告は日本語。** 進捗管理の crew は4本常時稼働を続ける。
- 経緯と決定の一覧は [意思決定記録](decision-record.md)。

以下の記述は停止直前（2026-12-26 時点）のスナップショットである。カード実装を再開する場合、`implemented`→`tested` の受入条件は [カード受入ポリシー](card-acceptance-policy.md) に従う。

## 1. 全体の流れ

```mermaid
flowchart LR
    A["Issue 起票\nai_tasks.py issue"] --> B["担当・作業ツリー\n1 Issue = 1 ブランチ = 1 PR"]
    B --> C["実装 / 文書修正\nPR 作成（テンプレート・理由・典拠・CI 記録）"]
    C --> D["独立レビュー\nreviewer.md 定型を review object へ"]
    C --> E["GitHub Actions\nCI required（lint 先行 → テスト / 性能）"]
    D --> F{"マージ判断\nCaptain / 人"}
    E --> F
    F -->|"最新 HEAD の CI required 成功 + レビュー"| G["main へマージ"]
    G --> H["事後整合\n台帳・仕様 JSON・カードレポート"]
```

## 2. 段階ごとの現行運用

| 段階 | 現行の実態 | 正本 |
| --- | --- | --- |
| Issue 起票 | `python scripts/ai_tasks.py queue --summary` で重複確認後、`ai_tasks.py issue` で必要事項（完了条件・触る範囲・検証・難易度）を指定して起票。1 Issue = 1 目的 = 1 ブランチ = 1 PR。カード実装は1枚単位でも起票でき、共通の仕組み・語彙を複数カードで要する場合のみバッチにまとめる（2026-12-26 改訂）。`.github/ISSUE_TEMPLATE/atelier-task.yml` は残存するが、Atelier はすでに使用しておらず新規配布しない。`atelier:*` ラベルは機械的に残る名称で、リネームは提案に留める。 | `AGENTS.md` 第2・19項、[operations-policy.md](agents/operations-policy.md) §1.3・§2、[ai-tasks.md](agents/ai-tasks.md) §2 |
| 配布・実行 | 作業状態の正本は GitHub。PR ごとに独立した T3 Code スレッドと Git worktree を用意し、独立レビューは実装と別セッションで行う（Persistent は専用作業コンテキストで自律着手可）。Hermes Atelier はすでに使用しておらず、`atelier:*` ラベルは機械的に残る名称である（リネームは提案に留め、勝手に変更しない）。ワーカー・レビュー担当はローカルで Cargo/rustc を実行せず、GitHub Actions の結果で検証する。レーンBは許可ファイル限定・既存語彙のみ。 | [operations-policy.md](agents/operations-policy.md)、[card-worker.md](agents/card-worker.md) §5、`AGENTS.md` 第18項 |
| PR | `.github/pull_request_template.md` の節（関連 Issue・実装内容・検証/Actions ゲート・曖昧なルールと公式典拠・独立レビュー・引き継ぎ）を埋める。置換 PR は `Supersedes #旧PR` を行頭に書く。PR 本文にレビュー対象 HEAD の Actions チェック名・結論・run URL を記録する。force push は禁止。 | `AGENTS.md` 第2・18項、[ai-tasks.md](agents/ai-tasks.md) §3 |
| 独立レビュー | ルール・状態遷移・カード効果・非公開情報・保存復元・AI評価・基盤設計などの重要 PR は、実装担当とは別セッションの初回独立レビューが原則必須。低リスクな文書修正などの対象外は根拠を PR に残す。判定（合格 / 不合格 / 対象外）・対象 HEAD・根拠・証拠・残余リスクを `gh pr review <番号> --comment --body-file <file>` で review object に残し（作れない場合のみ PR コメント）、PR 本文にも併記する。P0/P1 の重大指摘修正・設計/広域ロジック・ルール・非公開情報・保存データ・状態整合性・再演ハッシュに影響する修正は修正差分の独立再レビュー必須。局所的な低リスク P2/P3 修正は自己レビューと対応記録・CI で完了できる。 | [reviewer.md](agents/reviewer.md) 第14〜16項・「GitHub 上の記録」 |
| CI | `ci.yml` の集約チェック `CI required` がゲート。変更パスで Rust ジョブを省略・限定し（ドキュメントのみは Rust スキップ）、`lint`（`rustfmt & clippy`）が失敗した場合は重いジョブを起動せず早期終了する。main push は `changes` → `lint` → `cargo test (unit)` の軽量経路（2026-12-28）で、PR と `workflow_dispatch` は統合テストとベンチマークも実行する。テストは混雑状況で `single` / `split` / `split3` を自動選択（`scripts/ci_adaptive_shards.py`）。`script-tests.yml` はカード系パスのみの PR で `scripts/run_script_tests.py --profile card` を使う。目標 60 秒は**達成目標であり現状未達**（2026-12-26 計測: `split` 約240秒、`split3` 約208秒、`single` 432〜508秒）。 | [ci-performance.md](ci-performance.md)、`.github/workflows/ci.yml` |
| 大量評価・証拠ジョブ | 2026-12-28 の階層化で、`g0-gate.yml`（G0ゲート）と`mode-verification.yml`（モード検証）は main の nightly schedule と `workflow_dispatch` に移動（03:00/03:30 JST）。`web-e2e.yml` は nightly・dispatch（main への merge push では実行しない。2026-12-31）、PRは`ci:heavy`ラベルで E2E スモークと Full Game の両方をオプトインできる。大量学習・直接対戦は明示起動のみ。 | [ai-experiments.md](agents/ai-experiments.md) 第13項、[ci-performance.md](ci-performance.md) |
| マージ | 最新 HEAD の `CI required` と適用対象チェックの成功、独立レビュー（必要な場合）と重大指摘への対応が揃ったらマージ。未実行・待機・中断・旧 SHA の結果では代替しない。crew 運用ではマージは Captain/人の都度確認。2026-12-25 時点で `main` にブランチ保護ルールは未設定で、`CI required` の成功は運用上のゲート。 | `AGENTS.md` 第18項、[reviewer.md](agents/reviewer.md) 第16項 |
| 事後整合 | カード実装 PR は `python3 scripts/card_impl_diff.py --check` 等で台帳・仕様 JSON・コードの整合を確認。`main` への push で `Card implementation report` が差分レポートを生成。台帳は `data/bga-card-base-ledger.csv` と `data/bga-card-specs/*.json`。 | [ci-performance.md](ci-performance.md)、[operations-policy.md](agents/operations-policy.md) |

一時的な計測・プローブ用ワークフロー（ファイル名や `name` に `temp` / `probe` / `diag` / `scratch` / `measure` などを含むもの）は main にコミットしない。使い捨てブランチ上で実行し、計測が終わったらブランチごと削除する。main への混入は `tests/test_workflow_hygiene_contract.py` が検出する（`Script test suites` が実行）。

その他の常設ワークフロー（`.github/workflows/`）: `pipeline-gates.yml`（仕様・カタログ・ブロッカー）、`script-tests.yml`（Python unittest）、`card-audits.yml`（Player fields and card reachability audits、report-only の台帳 drift を含む）、`bga-card-contract.yml`、`card-ui-serde.yml`（Card Japanese Effect Labels）、`rustfmt-autofix.yml`（Rust CI 失敗後の整形）、`ledger-daily-check.yml`（旧 `ledger-sync.yml` の自動同期は停止）、`card-implementation-report.yml`、`perf-baseline.yml`、`web-e2e.yml`（Browser UI E2E + Full Game）、`g0-gate.yml`、`mode-verification.yml`、`paired-eval.yml`、`m8-evidence.yml`、`episode-data.yml`、`mass-batch-smoke.yml`、`m13-direct-puct-mcts.yml`。

## 3. 現行運用で既知の未解決課題

以下は現時点の観測であり、方針変更は含まない。数値は調査レポートの取得時点（主に 2026-12-26 未明〜朝 JST）。Atelier 関連の行は Atelier 停止前の観測記録であり、現行の T3 運用を示すものではない。

| 課題 | 観測 | 参照 |
| --- | --- | --- |
| 独立レビューの証跡が形骸化している | 2026-12-25 時点で直近マージ40件中の GitHub review object は1件、オープンPRも40件中6件。`reviewer.md` の定型記録を追加したのは 2026-12-26 で、その後の適用例はカード実装PR 5件（合格3・不合格2）。ブランチ保護は未設定のため機械的な強制はない。 | AGRI-3, AGRI-14, AGRI-18 |
| 滞留 PR（hold / rebuild / replacement_found）の積み上がり | open PR 115件のうち `atelier:hold`/`atelier:rebuild` が54件（41件 DIRTY）、後継あり（replacement_found）11件。2026-12-26 の棚卸しで滞留13件をクローズし open は約104件へ。期限切れ hold の自動クローズはなく、最古の hold は 2027-01-01 以降に TTL 到達見込み。 | AGRI-3, AGRI-9 |
| レビュー回転の止まり（Atelier 側） | `ready_for_review` 22件のうち外注8件を除く14件が retry_backoff / claim_without_running / planned_not_started などでレビュー未実行。実行枠は実効24に対し実行5・実装0だった。 | AGRI-3 |
| CI の所要時間・失敗率 | Rust CI の直近1,000実行（12-24〜25）で success 548 / failure 235 / cancelled 188 / action_required 26、尺は p50 275秒・p90 648秒。60秒以内は6.7%。失敗の主因に `rustfmt & clippy`。2026-12-26 の lint 先行ゲートで lint 失敗時の早期終了は入ったが、成功時の壁時計は lint 分（60〜85秒）伸びる。 | AGRI-3, AGRI-5, AGRI-11, AGRI-15 |
| 同時実行20ジョブ枠の奪い合い | 2026-12-28 の階層化で G0 gate・mode-verification を main push から nightly に移動し、Browser UI E2E/Full Game もPR既定から外した。削減後の実測は未集計。single フォールバック条件は緩和済み（#3652）。 | AGRI-5, AGRI-7, AGRI-11 |
| 台帳とコード証拠の乖離 | カード840枚のうち台帳がコード証拠より遅れている行が 152→156枚に増加（2026-12-26 08:08 時点: 証拠 tested 722 / implemented 28 / not_started 90、台帳 tested 580 / implemented 16 / in_progress 37 / not_started 207）。CI の `check_bga_card_status_consistency.py` は台帳・仕様 JSON・ビルダーの相互一致のみを見て、コード証拠との差は検出しない。 | AGRI-4, AGRI-12 |
| 公式照合 0/840 と M10 ゲート | 4人戦向けテスト済みは職288/小304枚あるが、公式照合済みプールは 0。M10 G1 ゲート（4人 職40・小40 の公式照合済み）は実装数ではなく公式照合が壁。 | AGRI-4, `docs/roadmap-m7-onward.md` |
| 語彙不足で止まるカード | 残る実装対象 97枚のうち仕様未確定・語彙不足が多く、上位は `grant_action`（12枚、単独解消6）、`after_work_phase` 5、`choice` 3 など。 | AGRI-4 |
| 誰も処理しない Issue の滞留 | `atelier:failed` 13・`atelier:needs-spec` 13・`atelier:needs-decision` 6・`atelier:hold` 29・未ラベル約18〜23件が7〜8日以上放置（2026-12-26 に needs-decision 等33件を棚卸しクローズ、未ラベル18件へラベル付与）。 | AGRI-3, AGRI-13 |
| ラベル語彙の Issue/PR 共用と供給元の不統一 | 同じ `atelier:*` 語彙を Issue と PR で共有し、PR 側の `in-progress` 等が残骸化しやすい。ブランチ接頭辞も `arena/`・`atelier/`・`feat/`・`astra/` 等に分散し、PR から供給元を一意に取れない。 | AGRI-3 |
| Atelier フォームの既定 `atelier:ready` | 手動起票しただけで配布対象になる。親 Issue・依存待ち・ルール未確定は `atelier:ready` を外す運用。 | [ai-tasks.md](agents/ai-tasks.md) §2, AGRI-3 |
| 旧 Hermes 資料・ラベルの残存 | 旧記述の多くは #3637・#3677・#3646 で整理済み。旧 Hermes の doc-only スモーク3文書は「編集しない」注記があり扱い保留。旧 `hermes`/`hermes-alert` ラベルは残存。 | AGRI-8, AGRI-14, AGRI-16 |
| AI 評価（G1 以降）の停止 | G0 は PASS 継続、M8 証拠あり、M13-A 既定採用。G1 の入口 #221/#222 は 2026-12-10 の方針で `atelier:hold`。 | AGRI-5, `docs/roadmap-m7-onward.md` |
| Hermes 本体設定がリポジトリ外 | 実効スロット・プロバイダ割当・キュー規則は gist の `status.json`/`report.md` のみで、リポジトリ内から変更履歴を追えない。 | AGRI-3 |

## 4. 監視指標（進捗ダッシュボード）

`scripts/progress_report.py`（read-only、`gh` と Python 標準ライブラリのみ）で取得する。GitHub への書き込みはしない。

```sh
python scripts/progress_report.py                                # 直近7日
python scripts/progress_report.py --days 14
python scripts/progress_report.py --since 2026-12-20 --until 2026-12-26
python scripts/progress_report.py --json
python scripts/progress_report.py --save-input raw.json
python scripts/progress_report.py --input raw.json               # オフライン再実行
```

出力と見る指標:

| 区分 | 指標 | 2026-12-26 08:08 JST の例（12-20〜26） |
| --- | --- | --- |
| PR（open） | active（レビュー待ち・着手可）/ CI修正 / changes_requested / draft / hold / replacement_found / needs_decision の分類、DIRTY（競合）件数、atelier:rebuild 数、後継 PR 参照 | open 95（active 24・CI修正1・draft 21・hold 38・replacement 5・needs_decision 6）、DIRTY 58 |
| 流量 | 日別マージ件数、作成→マージの中央値・p90 | 558件（79.7/日）、中央値 1.1h、p90 7.9h |
| CI（`ci.yml`） | 結論内訳、所要時間の中央値・p90、直近失敗 run の失敗ジョブ名 | 中央値 290秒・p90 665秒、失敗ジョブ上位は `CI required`・`rustfmt & clippy`・`cargo test (unit)` |
| Issue（open） | has_open_pr / ready / in-progress / needs-spec / needs-decision / failed / hold / external / 未ラベル（優先順で1分類）と Closes 参照数 | open 175（has_open_pr 32・ready 23・external 47・hold 29・未ラベル18） |
| カード | 台帳 `implementation_status` × コード証拠（#202 判定）のクロス集計、乖離枚数 | 乖離 156枚、証拠 tested 722 / implemented 28 / not_started 90 |
| AI / 評価ゲート | G0 gate・M8 mode-wide verification の直近成功 run、G1 Issue #221/#222 の状態 | G0 success、mode-verification success、#221/#222 は open（hold） |

解釈上の注意:

- 分類はラベル・reviewDecision・check 結論・本文の `Supersedes`/`Replaces` 参照からの機械判定の近似。旧 Hermes 分類とは境界が異なる。
- open PR 数は「要対応（active + CI修正 + changes_requested）」と「draft / hold / replacement_found / needs_decision」を分けて見る。
- `gh run list --limit 1000` は7日で上限に達するため CI 統計は直近サンプルとして扱う。
- 補助コマンド: `python scripts/ai_tasks.py queue --summary`（open PR の関係候補の内訳）、`gh pr checks <番号> --required`、`python scripts/card_impl_diff.py --check`。
- 毎朝 07:00 JST の進捗モニタと毎時 00 分の稼働チェックは Capy の自動化として別途稼働している（リポジトリ外）。

### open PR 健全性レポート（`scripts/open_pr_health.py`）

open PR の Draft/非Draft、CI 状態、独立レビュー判定、MERGEABLE/mergeStateStatus、作成からの経過日数、変更規模（ファイル数・追加/削除行数）を読み取り専用で集計する。`gh` CLI と Python 標準ライブラリのみを使い、GitHub へは書き込まない。

```sh
python scripts/open_pr_health.py                 # Markdown サマリ
python scripts/open_pr_health.py --json          # 全 PR の構造化データ
python scripts/open_pr_health.py --limit 200 --workers 8 --repo cueikusuta/agricola-re-ai
python scripts/open_pr_health.py --now 2026-12-27T03:17:00Z  # 経過日数の基準時刻を固定
```

出力は `total`、Draft/非Draft、`CI`（`green` / `failing` / `pending` / `no_checks` など）、レビュー判定（`pass` / `fail` / `none`）、mergeable・mergeStateStatus の件数と、次の一覧:

- `pass + CI green + clean (non-draft)`: 独立レビュー合格・CI緑・コンフリクトなしの未マージ PR
- `pass + CI green + clean (draft)`: 上記条件を満たす Draft
- `pass + CI green but not clean`: 合格・CI緑だがコンフリクト等あり
- `CI green, review verdict not recorded`: CI緑でレビュー判定コメントなし
- `CI failing`: CI required 失敗

レビュー判定は GitHub の `reviewDecision` に加え、PR のレビュー/コメントにある `判定: 合格` / `判定: 不合格`、PR コメント内の旧 `atelier:review` マーカー（ラベルではなくコメント marker）の `verdict` 記録を時系列で読み、最新の明示判定を採用する。CI の必須判定は `CI required` チェックの成功を基準にし、失敗・キャンセル・待機を区別する。レポートは読み取り専用であり、ラベル変更・クローズ・マージは行わない。

## 5. 関与するラベル・状態

### GitHub ラベル（現存）

- **Atelier 由来の残存ラベル（Issue と PR で共用。Atelier はすでに使用しておらず、リネームは未実施）**: `atelier:ready`（配布可）、`atelier:tier-1/2/3`（難易度）、`atelier:serial`（共通ホットファイルのため直列実行・Speculative CI 対象外）、`atelier:compose`（マルチモデル compose）、`atelier:external`（外部へ貸出中・TTL付き）、`atelier:in-progress`（内部ワーカー/レビュー担当が貸出中）、`atelier:hold`（手動保留・自動クローズ/配布から保護）、`atelier:rebuild`（現在の main から別ブランチで作り直し、元 PR は開いたまま）、`atelier:superseded`（置換済み表示）、`atelier:needs-spec`（必須4項目不足）、`atelier:needs-decision`（構造化された人間判断待ち）、`atelier:failed`（品質/poison-pill による隔離）。
- **CI・作業主体**: `ci:heavy`（PR で Browser UI E2E + Full Game をオプトイン実行）、`actor:*`（作成者・実行者ラベル: `actor:antigravity`・`actor:arena`・`actor:capy`・`actor:dot`・`actor:freecode`・`actor:gemini-web`・`actor:hermes`・`actor:muse`・`actor:persistent`・`actor:t3-integrator`・`actor:t3-reviewer`・`actor:t3-worker`）、`claim:*`（`claim:arena`・`claim:capy`・`claim:freecode`・`claim:gemini-web`・`claim:persistent`・`claim:t3` の着手中表示）。
- **補助・旧運用**: `needs-human`、`wip`、`impl`、`inbox:task`/`inbox:ops`/`inbox:policy`/`inbox:acked`、旧 `hermes`・`hermes-alert`。
- **ラベルではない記録マーカー**: `atelier:review`・`atelier:meta` は GitHub ラベルではなく、PR コメント内の旧 Atelier / レビュー記録のマーカー。現存ラベル一覧は `gh label list` で確認する。
- **標準ラベル**: `bug`、`documentation`、`enhancement`、`duplicate`、`good first issue`、`help wanted`、`invalid`、`question`、`wontfix`、`accessibility`。

### ダッシュボード上の状態（機械分類）

- **PR**: active / CI修正 / changes_requested / draft / hold / replacement_found / needs_decision、および競合（DIRTY）。hold は `atelier:hold`・`atelier:rebuild`。
- **Issue**: has_open_pr / external / in-progress / hold / needs_spec / needs_decision / failed / ready / 未ラベル / その他（優先順に1つへ分類）。
- **カード**: `not_started` / `in_progress` / `implemented` / `tested`（台帳とコード証拠の両方で同じ語彙）。
- **評価ゲート**: G0（PASS/FAIL等）と M8 mode-wide verification の直近結果。

## 6. 参照元

- 規約: `AGENTS.md`、`docs/agents/operations-policy.md`、`docs/agents/ai-tasks.md`、`docs/agents/reviewer.md`、`docs/agents/card-worker.md`、`docs/agents/ai-experiments.md`
- CI・検証: `docs/ci-performance.md`、`docs/ci-runbook.md`、`docs/ci-metrics.md`、`.github/workflows/*.yml`、`.github/pull_request_template.md`、`.github/ISSUE_TEMPLATE/atelier-task.yml`
- 計画・正本: `docs/roadmap-m7-onward.md`、`docs/design.md`、`docs/rule-decisions.md`、`docs/card-acceptance-policy.md`、`docs/decision-record.md`
- スクリプト: `scripts/progress_report.py`、`scripts/open_pr_health.py`、`scripts/ai_tasks.py`、`scripts/ci_adaptive_shards.py`、`scripts/ci_metrics.py`、`scripts/script_tests_profile.py`、`scripts/sync_card_ledger.py`、`scripts/check_bga_card_status_consistency.py`、`scripts/card_impl_diff.py`、`scripts/analyze_card_unlocks.py`
- 調査レポート（Captain 共有 artifacts `~/.capy/artifacts/captain-captain/reports/`）: AGRI-3（パイプライン棚卸し）、AGRI-4（カード台帳・供給）、AGRI-5（AI評価・CI負荷）、AGRI-8/16（規約・文書整理）、AGRI-12（ダッシュボード）、AGRI-14/18（独立レビュー記録）、AGRI-15（CI早期失敗）
