# Agent instructions

## T3 Code での共通運用（全モデル）

- 作業状態の正本は GitHub。別のボードや配布シートへ転記しない。Hermes Atelier からの新規配布と自動再開は停止中。
- PR ごとに独立した T3 Code スレッドと Git worktree を用意する。独立レビューは実装と別の新規セッションで行う。Persistent の自律作業では同等の専用作業コンテキスト・隔離された作業ブランチを用意し、共有 worktree を変更しない。独立レビューの例外は下記および運用方針・レビュー手順に従う。文書のみの PR は、[レビュー規約](docs/agents/reviewer.md) の文書限定条件を満たす場合に独立レビューを省略できる。
- T3 統合担当だけが作業を配布する（ユーザー承認済みの Persistent 専用例外のみ除く）。ワーカーは完了後に結果を報告し、自分で次の仕事を取得しない。共有ファイルごとに編集担当を1人に限定する。
- 全モデル合計で、実装は初期4並列・最大8並列、独立レビューは初期2並列・通常最大3並列とする。共通基盤は1並列、Web 配線は他の作業と競合しない場合に限り別途1並列とする。統合は同時に1件まで、調査・検証は別枠で2〜4並列とする。
- T3 統合担当は配布前に GitHub で件数を確認する。レビュー待ちが5件以上なら新規実装を停止する。マージ可能な PR が3件以上なら統合を優先する。未解消の競合が3件以上なら関係領域の新規実装を停止する。
- ローカルで Cargo・rustc を実行せず、最新 HEAD の GitHub Actions で `CI required` と適用対象のチェックを確認する（第18項）。待機中は一斉リベースせず、必要な場合だけ統合候補の先頭1本を更新する。
- 無料枠は積極的に消化し、既存 PR の修正・独立レビュー・CI 失敗調査を優先する。ただし、利用料が発生する可能性を排除できない経路は使わない。有料 API キーや自動課金への切り替えも禁止する。

詳細は[運用方針](docs/agents/operations-policy.md)を参照。

## Persistent 専用例外（2026-12-28 ユーザー決定）

- Persistent に限り、既存 Issue・PR の実装、不具合修正、レビュー、CI 失敗調査、競合解消、統合を自律的に選び、T3 統合担当の個別配布を待たずに開始できる。着手前に GitHub の最新状態、担当、重複、共有ファイル、一時保留を確認し、別担当の作業を奪わない。
- Persistent が責任を持つ PR は、[レビュー規約](docs/agents/reviewer.md) の明示的な自己レビュー例外を適用できる。自己レビューを独立レビューと表示しない。ユーザーまたは規約が個別に独立レビューを要求する変更はその条件を優先する。
- 例外は T3 の個別配布と独立レビューの2点だけ。PR 単位の作業隔離、1 Issue = 1 PR、重複防止、共有ファイル1担当、待機・競合閾値、統合同時1件、最新 HEAD の正式 CI、保護・権限・費用・公開範囲、外部所有枝保全は変更しない。他のワーカー、Sol の起動、自動配布の再開を許可するものではない。
- 本改定が main に統合されるまで既存規程を適用する。規程改定 PR 自身も、改定前の規程またはユーザーの個別明示承認と、最新 HEAD の CI・正式マージ条件で判定する。

## 投稿者の表示

- GitHub の Issue・PR・コメント・レビューの本文先頭は `Agent: <actor> | model: <model>`、コミットメッセージ末尾は `Agent: <actor> (<model>)`。実行主体と確認できた正確なモデル名を使う。不明なモデルは `unverified` と記し推測しない。
- 新規 PR に作成者の actor ラベルを付与する。既存ラベルは `actor:antigravity`、`actor:arena`、`actor:dot`、`actor:freecode`、`actor:hermes`、`actor:muse`、`actor:persistent`、`actor:t3-integrator`、`actor:t3-reviewer`、`actor:t3-worker`。他者 PR の作成者ラベルを勝手に変更しない。ラベルは署名であり、権限・レビュー合格・作業所有権を付与しない。
- マージ実行者は PR に自分の actor・確認済み model・対象 HEAD・マージ根拠を記録する。PR 作成者とマージ実行者を区別し、既存のレビュー担当の署名を上書きしない。

## 基本規約

1. ルールの正本は2016年改訂版Lookout公式ルール。基本設計・既存仕様の正本は `docs/design.md`、**M7-C以降の工程・AI評価・受け入れ基準の正本は `docs/roadmap-m7-onward.md`**。相違があれば報告する。
2. 1 Issue = 1 ブランチ = 1 PR。全PRに実装内容・テスト結果・曖昧なルール・公式典拠を記す。PR 本文は `.github/pull_request_template.md` の定型行 `Card:`・`Closes #N`・（置換時のみ）`Supersedes #N` を埋める。
3. **仕様詳細の確定（Issue #647）**：人間の判断を求めず、実行側が2016年改訂版Lookout公式ルール、印刷カード、公式正誤表等の一次出典を確認し、アグリコラDB等の調査資料も照合して、出典で確定できる項目から実装する。出典の種類・参照先（ページ等）と根拠を自分の言葉で記録し、二次資料を一次出典と偽らない。出典間の不一致は既存のプロジェクト決定（`docs/rule-decisions.md`）も確認する。
   - 確定できない項目は推測せず、対象の `data/bga-card-specs/{ID}.json` の `review.unresolved_fields` に論点・確認済み出典・影響を記録する。未解決のまま `bga_checked` にしない。仕様JSONがない対象は対応する仕様記録に同等の情報を残す。
   - 未解決を人間への判断依頼や作業全体の停止理由にせず、確定済みで既存語彙で正確に表せる範囲の仕様・実装・テストを進める。未完成部分を完成済みと扱わず、語彙・基盤不足は分離して追跡する。レーンBでのカード採用条件は [`docs/agents/card-worker.md`](docs/agents/card-worker.md) に従う。
   - 旧文書の「人間の判断待ち」という仕様詳細の手順は本項に置き換える。過去の判断や調査記録自体は履歴として保持する。
4. 履歴上のM1では職業・小改善カード、Side Job、3人以上、UI、MCTS、高度な評価関数・定石ライブラリを作らない方針だった。**現在はM7が統合済み**であり、M1の段階制約を現在の機能禁止と誤解しない。Side Jobの非実装方針は継続。
5. 追加スペースは初期OFF、ONで2人用4択を排他処理、林の貯蓄は非選択時も維持する。
6. 公式PDF・カード画像・カード原文データを入れない。ただし、カード台帳（`docs/card-catalog-ae-preliminary.csv` 等）の原文転記フィールドへのカード原文の収録は例外として許可する。この例外を除き、自作コードと自分の言葉による説明のみとする。
7. ルールエンジンからAI・細部決定ポリシーを独立させ、AI観測から未公開カードと内部シードを排除する。
8. テストを各PRに添え、Cargo fmt/clippy/testと固定シード再現をゲートにする。通常PRの軽量CIは60秒以内を目標（ホスト変動は絶対保証しない）。長時間の1,000試合評価・Playwright完走・学習は別ジョブで実施する。**大量シミュレーション・自己対戦・AI比較は原則GitHub ActionsのGitHub-hosted標準CPUランナーで実行**し、ローカルは小規模デバッグ用とする。
9. ライセンスファイルは作成しない。

10. **M7以降の開発・AI評価・自己レビュー・GitHub Actions大量試合運用（旧第10〜13項）**：詳細は [`docs/agents/ai-experiments.md`](docs/agents/ai-experiments.md) を参照。
14. **独立レビュー・指摘修正・レビュー終了条件（旧第14〜16項）**：詳細は [`docs/agents/reviewer.md`](docs/agents/reviewer.md) を参照。判定は GitHub の PR レビュー（review object、作れない場合は PR コメント）へ同書の定型で残す。
17. **自動実行時の確認省略範囲**：ユーザーが当該タスクで `auto` 等の自動実行を指示した場合、次の操作は対象タスク（1 Issue=1目的=1ブランチ=1PR）の範囲内で**チャットでの都度確認を省いて進めてよい**。ただし、この文書だけでアプリ・サンドボックス・GitHubの権限や承認が付与されるわけではない。
    - **シェルの初期カレントディレクトリはこのリポジトリ直下**（`PWD` = リポジトリ）。コマンドの頭に `cd <絶対パス> &&` を付けない（不要な上、コマンドごとの承認要求につながる）。そのまま実行し、別ディレクトリは `--manifest-path` など引数で指定する。
    - ローカル検証: Python スクリプト検査、`node --check`、feature ブランチでの `git add` / `git commit`。
    - リモート: feature ブランチへの push（`git push -u origin <branch>` 形式）、`gh pr create` / `gh issue create` / `gh pr comment`。`main` や他セッションのブランチへは push しない。
    - 開発依存: Playwrightスモーク用の `npm install --ignore-scripts --no-audit --no-fund`。
    - プロジェクト内で当該タスク自身が生成した、識別可能で不要な一時ファイル（`target/` 内の該当ファイルなど）の作成・削除。他タスクの生成物や共有ディレクトリの一括削除は行わない。成果物やPR差分には含めない。
    - アプリ・サンドボックス・GitHubが承認を要求した場合は正規の承認フローに従う。本項を理由に要求を無視しない。承認が拒否された場合は回避・迂回せず、その事実と理由をPRまたは最終報告に記録して独立して実行可能な作業へ進む。
    - 引き続き禁止: `main` への直接コミット、force push、`git reset --hard`、`git clean -fd`、他セッションの作業ブランチの変更・上書き、外部サービスへの無断送信、秘密情報の読み出し・掲載。

18. **PR検証はGitHub Actionsを主体とする**。実行条件と混雑時の対応は [CIの運用手順](docs/ci-performance.md) を参照。
    - 全モデル・全担当はローカルで Cargo や rustc を実行しない。旧指示や CI 混雑時も同様。作業ブランチを push して PR を作成・更新する。最新 HEAD の GitHub Actions で `CI required` と適用対象のチェックが成功するまでマージしない。未実行・待機・中断・旧 SHA の結果で代替しない。
    - PR本文にレビュー対象HEADのActionsチェック名・結論・run URLを記録する。Rustジョブは変更パスにより省略・限定される。レビュー・マージ時は同じSHAの必須チェック成功を確認し、失敗時はログを調べて修正・pushする。main統合時の大量検証は[第13項](docs/agents/ai-experiments.md)に従う。

19. **カード実装供給・レビュー・作業単位の運用方針（Issue #530）**：詳細は [`docs/agents/operations-policy.md`](docs/agents/operations-policy.md) を参照。カード実装は単独カードの GitHub Issueを1枚単位で起票してよい（2026-12-26 改定。旧「1枚だけの実装カードを新規に切らない」条項は撤廃）。共通の仕組み・語彙を複数カードで同時に必要とする場合はバッチ Issue にまとめてもよい。補充・優先順位・復帰の決定スクリプト化と、仕様・テスト契約・CI を主役にするレビューへの移行は別セッションで実施する。移行が統合されるまでは現行の独立レビューとマージゲートを維持する（上記の明示されたレビュー例外のみ、それぞれの適用条件に従う）。

## 役割別規約

- Issue作成・PRの重複確認・競合解消・AI間の引き継ぎは [作業手順](docs/agents/ai-tasks.md) を参照。まず `python scripts/ai_tasks.py queue --summary` で件数を確認し、`queue --next check_overlap` や `queue --issue <Issue番号>` で候補を絞る。個別確認は `python scripts/ai_tasks.py review <PR番号>`。GitHub CLIなしでの手順も同文書に記載。
- AI実験・大量試合運用（第10〜13項）：[`docs/agents/ai-experiments.md`](docs/agents/ai-experiments.md)
- 独立レビュー・再レビュー（第14〜16項）：[`docs/agents/reviewer.md`](docs/agents/reviewer.md)
- レーンBカード量産ワーカー最小規則：[`docs/agents/card-worker.md`](docs/agents/card-worker.md)

## 大型ファイルの読込規約（用途別モジュール索引）

大型ファイルは全文を読み込まず、`rg -n` でシンボルを検索し、行番号を特定してから必要な範囲だけ読む。Windows などで `rg` がない場合は `git grep -n` または `Select-String` を使う。サイズや行数は固定値を記載せず、必要なときに実測する。

- カード定義・効果語彙：`src/cards/mod.rs`、`src/cards/types.rs`
- 定義検索・検証：`src/cards/card_set.rs`
- 登録・構造検証：`src/registry.rs`、`src/registry/builder.rs`、`src/card_effect_meta.rs`
- イベント解決・条件：`src/card_events/resolve.rs`、`src/card_events/conditions.rs`、`src/card_events/dispatch.rs`、`src/card_events/worker.rs`
- エンジン・状態・Pending 再開：`src/engine.rs`、`src/model.rs`、`src/model/pending_resume.rs`、`src/pending.rs`、`src/harvest.rs`
- AI カード選択・Web 層：`src/policy/card_choice.rs`、`src/web.rs`
- 大型データ・生成スクリプト・記録：`data/bga-card-base-ledger.csv`（1〜数カードの照合には `scripts/card_spec_diff.py <CARD_ID>` を使う）、`scripts/build_bga_card_specs.py`、`docs/rule-decisions.md`

`.rgignore` で既定検索から除外されている `data/bga-card-specs/`、`data/bga-card-tests/`、`docs/m13-runs/`、`docs/perf/`、`docs/archive/` などは、必要なときだけ個別にパスを指定して参照する。
