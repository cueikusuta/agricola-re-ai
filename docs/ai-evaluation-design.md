# 対戦AI評価基盤 設計書

初版: 2026-11-20。改訂: 2026-11-30（§5「計測の記録形式」を行スキーマ2の実装＝#418/#419/#420（章1〜3）に合わせ、実装で確定したフィールド名を反映。Issue #421 のワークオーダーに基づく。初版の正本は PR #400。本コピーは PR #400 が未マージのため、main へ直接持ち込んだ §5 整合版）。対象リポジトリ: `cueikusuta/agricola-re-ai`。
**本書は設計提案であり、実装・実測結果・強さの主張を含まない。** 既存コード・データ・他文書の変更は伴わない。

正本の優先順位: ルールは2016年改訂版Lookout公式資料、基本設計は `docs/design.md`、M7以降の工程・評価条件・受け入れ基準は `docs/roadmap-m7-onward.md`（以下「ロードマップ」）。本書はロードマップの評価原則を**最終形（4人戦・10-7ドラフト）向けに具体化**する位置付けであり、ロードマップの暫定基準（+5pp・1手10秒・初期1,000試合・95%区間）を変更しない。相違があれば本書より正本が優先し、相違点は報告する。

読み順: `AGENTS.md` → `docs/design.md` → `docs/roadmap-m7-onward.md` → 本書 → 対象Issue/PR。

## 1. 目的・範囲・前提

### 1.1 目的

対戦AIの版（バージョン）どうしを、あとから比較可能な形で評価するための基盤を設計する。対象は次の4点。

1. 自己対戦の回し方（対戦数・seed管理・席順偏りの除去・版間対戦の組み方）。
2. 評価指標の定義と集計（首位率・期待順位・得点差、信頼区間、版の優劣判定）。
3. 10-7ドラフトの評価（ドラフト単体の切り出し計測と、対戦結果への接続）。
4. 計測の記録形式（版どうしの比較が将来も成立するスキーマと保全）。

決められない点は決めずに §6「未決定の一覧」へ理由付きで残す。

### 1.2 前提（本タスクで指定された決定事項）

| # | 前提 | 本書での扱い |
|---|---|---|
| P1 | 目的関数は二層。物差しは辞書式「首位率 → 期待順位」 | §3 の判定規則。ロードマップ§3の意思決定順位「首位率 → 期待順位 → 得点差 → 計算コスト」の上位2層を判定物差しとして固定する。得点差・計算コストは補助記録であり、首位率の判定を覆す根拠にしない |
| P2 | 探索と学習は得点差（自分の得点 − 相手全員の平均得点）を使う | §1.3 で報酬として固定。ロードマップ§3.4の報酬候補 R-B に相当する |
| P3 | 自分の損になる妨害はしない | §1.4 の方策制約。ルールエンジンの合法性判定は変更しない（ルールエンジンは AI が提案しない合法手も受理する） |
| P4 | 最終形は4人戦のみ、10-7ドラフト | 最終評価モードを `players=4` × `draft_10_7_simultaneous` に固定（§1.5）。2人戦・カードなし等は足場・回帰用であり、最終形の成績と合算しない |
| P5 | PUCT は `prior_temperature=6` が標準採用 | 凍結構成 `puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0` を現行基準とする（§1.6） |

### 1.3 二層の目的関数と報酬の分離

- **評価の物差し（辞書式）**: まず首位率で版を比べる。首位率の差が統計的に判別できない場合に限り、期待順位（小さいほど良い）を第二層として参照する。得点差・計算コストはロードマップ§3に従い補助指標として必ず記録するが、採用判定の根拠にはしない。「有意差がない」ことを「同等」の証明と混同しない（ロードマップ§3.2）。
- **探索・学習の報酬**: `score_margin = 自分の最終得点 − 相手全員の最終得点の平均`（4人戦では相手3人の平均）。最終得点は公式準拠のタイブレーク・終了時カードボーナスを含む `standings_with_cards` 系の得点を使う。これはロードマップ§3.4の R-B であり、本タスクの前提P2により標準報酬として固定する。
- **分離の原則**: 報酬は連続値で教師信号を得やすい一方、4人戦では「得点差は大きいが2位」の手を過大評価し得る（ロードマップ§3.4）。**学習目標＝最終目的ではない。** 報酬・探索・学習のあらゆる変更は、最終的に首位率（物差し第一層）で検証する。首位率を改善できない代理報酬の改善は採用根拠にしない。
- 正本との整合注記: ロードマップ§3.4は報酬を「実験対象」とし R-A（首位クレジット）/ R-B（得点差）/ R-C（複合）の比較を求めている。本書は前提P2を新しい決定として R-B を標準に固定するが、R-A/R-C を対照として残すかどうかは §6 に未決定として残す。ロードマップの「首位率で最終検証する」原則は変更しない。

### 1.4 「自分の損になる妨害はしない」の設計上の扱い

これは**方策（候補生成・報酬）側の制約**であり、ルール変更ではない。

- 4人戦の得点差報酬は、自分だけが損をする妨害の多くを自然に罰する。自分が `c` 点失い相手1人が `h` 点失う場合、得点差の変化は `−c + h/3` であり、`h > 3c` のときのみ正になる。しかし**この条件を満たす自損妨害は得点差報酬では正当化されてしまう**ため、報酬だけでは前提P3を保証できない。
- したがって、候補生成フィルタ・報酬ペナルティ・辞書式報酬（自分の得点を先に置く）などの強制機構を別途設計する必要がある。どの機構を採るかは実験なしには決められないため §6 に残す。
- 現行の検証済みプールは「他人に影響する効果」を M10-ADVANCED として隔離しており（`docs/four-player-card-rollout-m10.md` §4.1）、短期の評価対象では自損妨害カードはほぼ構造的に不在。この制約が本格化するのはプール拡張時であり、それまでに機構を決定する。
- 評価側では、自損妨害の発生を監視する代理指標（例: 妨害系カードをプレイした試合での自己得点損失の分布）を記録項目として §5 に含める。操作的な検出定義は §6 の未決定。

### 1.5 最終評価モード

- `players=4`、カードあり（公式照合済み・4人適格・実装済みプール）、ドラフト方式 `draft_10_7_simultaneous`（職業10枚＋小進歩10枚から各7枚を7回の同時ピックで選択、各束3枚破棄）。
- 「10-7ドラフト」はパス式ドラフトを指す。`choose_10_7`（非ドラフト選択）はロードマップ§4.4・`docs/draft-protocol-m11.md` §2 で**別モード**として定義されており、本書の評価対象に含めない。
- 確定済みのプロジェクト仕様（#155、2026-11-09）: 受け渡しは両種別とも**右回り固定**、ドラフト開始前に初回スタートプレイヤーを**ドラフトseedと独立した乱数ストリーム**で抽選して公開し、ゲーム開始へ引き継ぐ。
- 前提条件: M10 G1（4人適格・公式照合済み・実装済みの職業40枚＋小進歩40枚）、M11の観測履歴・再演受け入れ、#155の残る慣行（同時ピックの順序・時間切れ方針等）。これらが未達のうちは、最終モードの正式評価は実施せず、フィクスチャによる機能検証のみを行う（§4）。
- 2人戦・カードなし・7-7 等の既存モードは、回帰・足場・アブレーション用として残す。**モード間の結果を無条件に合算しない**（ロードマップ§3.1）。

### 1.6 標準PUCT構成（凍結基準）

- 現行標準: `puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0`（simulations 32 / depth 2 / c=1.5 / **prior_temperature=6** / value_temperature=8 / leaf=terminal / root_limit=0 / final_prior=0）。
- 採択根拠: Issue #219 の事前登録比較。[Actions Run 42654611147](https://github.com/cueikusuta/agricola-re-ai/actions/runs/42654611147)（4人カードなし・固定32sim・未知seed 985000–985249・1,000試合/arm）で旧pt3構成比 **+8.05pp・95%CI [+5.2, +11.0]pp**、事前登録基準（点推定≥+5pp かつ CI下限>0）を満たして採用。詳細は `docs/m13-puct-ablation-219-2026-11-09.md` §6。#263 で `PuctConfig::default()` に反映済み（回帰テスト `shipped_default_is_the_adopted_pt6_configuration`）。
- 本書ではこの構成を「**凍結基準PUCT**」と呼び、版間比較の固定相手・鏡像対照に使う。構成の一部でも変えた候補は**別の config ID / policy version** として登録し、同名上書きを禁止する（`scripts/paired_eval_stats.py` は config ID と行内スカラーの一致を既に検証する）。
- 限界の再掲: pt6採択はカードなし4人・固定シミュレーション数での証拠であり、同一思考時間・カードあり・ドラフトでの強さは未証明。最終モードでは §2 の条件で再評価する。

### 1.7 既存基盤の再利用

本書は新規基盤を一から作らず、既存の実装・契約を最終モードへ拡張する。

| 既存 | 実体 | 本書での役割 |
|---|---|---|
| 座席ローテーション付きペア評価 | `src/bin/paired_eval.rs` | 試合生成・再演検証・行記録の入口（§2, §5） |
| ブロック集計・95%区間 | `scripts/paired_eval_stats.py` | 首位クレジット・期待順位・得点差・飽和・鏡像・config ID検証（§3, §5） |
| 分割ManifestとG0ゲート | `src/dataset_split.rs`、`docs/m12-dataset-split-and-g0.md` | train/validation/test のseed分離・漏洩拒否・証拠束縛（§2.3） |
| エピソードデータ | `src/episode_data.rs`、`docs/episode-dataset-pipeline.md` | 学習用自己対戦の記録・再演検証（§2.6） |
| ドラフト手順・観測 | `src/draft.rs`、`src/draft_ai.rs`、`docs/draft-protocol-m11.md` | ドラフト切り出し評価の土台（§4） |
| Actions大量実行 | `.github/workflows/paired-eval.yml` ほか、`docs/github-actions-mass-simulation-m8-3.md` | 実行場所・シャード・Artifact契約（§2.5） |

### 1.8 変更スコープ

本書（`docs/ai-evaluation-design.md`）のみ。ルールエンジン・探索コード・カードエンジン・UI・既存データは一切変更しない。進捗記録として `PROGRESS.md` をリポジトリ直下に置く（本タスク指示による作業ログであり、設計成果物ではない）。

## 2. 自己対戦の回し方

### 2.1 二つの用途を分離する

| 用途 | 目的 | seedプール | 思考予算 | 相手構成 | 記録 |
|---|---|---|---|---|---|
| **評価試合** | 版の強さの判定 | locked test（未知seed） | マニフェスト固定（§2.7） | 凍結基準で固定（§2.5） | 1試合1行JSONL＋集計レポート（§5） |
| **学習用自己対戦** | 教師データ・方策改善 | train のみ | オフライン予算（10秒制約の対象外） | 過去版混合可（§2.6） | `EpisodeRecord`（再演検証付き） |

両用途の試合・seed・結果を混同しない。学習データの生成量・相手混合は G0〜G3 ゲートに従う（ロードマップ§4.5、AGENTS.md 12）。

### 2.2 試合単位とarm構成（評価試合）

既存 `paired_eval` の契約を最終モードへ拡張する。

- **1ブロック = 1 seed**。4人戦の1ブロックは `4席 × 2 arm = 8試合`。1,000試合/arm は **250ブロック**で構成する（2人戦なら500ブロック×2席。最終形は4人戦のみ）。
- **candidate arm**: 焦点席に候補版を置き、残り3席は凍結基準版で固定する。焦点席はブロック内で全4席を1回ずつ巡回する（座席ローテーション）。
- **baseline arm**: 全4席を凍結基準版にする**鏡像対照（mirror control）**。candidate arm と同一 seed・同一席条件で実行する。
- 一意キーは `(condition_id, block_index, arm_id, candidate_seat)`。再試行も同じキー・同じseedで行い、二重計上を禁止する。集約時にキーの重複・欠落・条件違いを拒否する（fail closed）。
- `condition_id = SHA256(condition_parts)`。`condition_parts`（実装・章1 #418 確定）は `players` / `ruleset`（`agricola-revised-2016-draft-right-v1`）/ `deck_content_hash` / `card_condition` / `draft_mode` / `additional_action_space` / `opponent_profile` / `baseline_policy` / `compute_budget`（モード・予算・PUCT構成・ドラフトピック予算の記述を含む）/ `engine_version`（crate version）/ `code_sha`（コード同一性）。これは `docs/github-actions-mass-simulation-m8-3.md` §3 の定義（`players, ruleset, deck_version, opponent_profile, budget, engine_version`）を、ドラフト方式・カード条件・予算モード詳細・コード同一性で拡張したものである（m8-3 側の `deck_version`→`deck_content_hash`、`budget`→`compute_budget` への改名を含む）。
- 集計レポートの `comparison_design.head_to_head=true` かつ `mirror_baseline=true` を直接対戦の条件とする。共通相手ベンチマーク（両armが同じ固定場に別々に対戦）は `head_to_head=false` であり、直接対戦の結果として報告しない。
- **最終モードの版は「ドラフト方策 × ゲーム方策」の組**で識別する。arm = `(draft_policy_id, game_policy_id)`。ドラフトだけ・ゲームだけの寄与分離は §4 で扱う。

### 2.3 対戦数とseed管理

**対戦数**

- 初期評価バッチは **1,000試合/arm**（比較全体で2,000試合）。これは計測開始点であり、+5ppを確定させる固定試合数ではない（ロードマップ§3.2）。
- 本実行の前に **10〜20ブロックのパイロット**を回し、完走率（`finished=false` が0）・飽和（§3.4）・1シャード所要時間と本実行への外挿・Artifact整合を確認する。**パイロットの数値は強さの主張に使わない。**
- 初期1,000試合で区間が0を跨いだ場合、観測したブロック差の標準偏差 `s_d` から必要ブロック数を `ceil(((1.96+0.84)*s_d/0.05)^2)`（検出力80%・両側5%・差5pp）で再推定する。**追加上限（例: 1,000ブロック）と途中解析の予定（初期→事前宣言の1回追加→最終判定）を実行前にマニフェストへ固定**し、無制限な検定の繰り返しを禁止する。逐次検定に切り替える場合はα消費を別途設計する。

**seedの算術とシャード**

- `block_seed = seed_start + block_index`（算術オーバーフローは失敗）。`shard_id = block_index % shards`。**同一ブロックの arm×seat をシャード境界で分割しない。**
- 1実験は1オフセット（`seed − block_index` が全行で同一）。集約側はこれを検証する（`evaluation_seed_blocks`）。

**seedレジストリ（使用済み・予約済み範囲）**

新規評価のseed範囲は、実行前のマニフェスト登録時に下表と既往Runのマニフェスト照合で重複を拒否する。計画のみで未実行の範囲も予約扱いにする。

| 範囲 | 用途 | 出典 |
|---|---|---|
| 64000–64003 | #212 小規模pilot（4ブロック） | `docs/ai-experiments-m12-m14.md` §11 |
| 920000台 | G0 証拠用評価 | `docs/ai-experiments-m12-m14.md` §11（G0 seed 920000台） |
| 940000–940499 | 条件C計画（2人・直接対戦、未実行） | `docs/m13-head-to-head-plan.md` §3 |
| 950000–950249 | 条件D計画（4人・50ms、未実行） | `docs/m13-head-to-head-plan.md` §3 |
| 965000–965249 | #212 正式PUCT対MCTS（実行済み） | `docs/ai-experiments-m12-m14.md` §13 |
| 971000–971009 | #219 アブレーションpilot | `docs/m13-puct-ablation-219-2026-11-09.md` §3 |
| 980000–980249 | M8-3 held-out | `docs/m13-puct-ablation-219-2026-11-09.md` §5 |
| 985000–985249 | pt6 正式採択比較（実行済み） | `docs/m13-puct-ablation-219-2026-11-09.md` §6 |

ローカル小規模検証のseed（例: 911・700台・100:1600 の分割例）は正式レジストリ外だが、正式範囲と衝突させない。最終モード用の新規範囲の割当は §6 の未決定（プール版・初期状態との整合確認が必要なため）。

**分割とロック（train / validation / test）**

- `src/dataset_split.rs` の分割Manifestを使う。範囲非重複・seed帰属・seed一意性・再演一致・provenance一様性・**同一 `initial_state_hash` の分割跨ぎ禁止**・非公開情報非混入を fail closed で検査する。
- seed値だけでなく**生成器バージョンとデッキ版**でも分割を区別する。seedが違っても同一初期局面なら test は「未知の局面」ではない。
- **test は最終判定専用**にロックする。学習・調整・教師ラベル作成・ハイパーパラメータ選択に使わない。test を見ながら調整した場合、その test は探索用に降格し、新しい未知seedで最終判定をやり直す。
- 同一ブロックの席を分割をまたいで分けない。

### 2.4 先手・席順の偏りの消し方

1. **座席ローテーション**: 焦点席は各ブロックで全4席を巡回する。席別の首位クレジット（`*_first_credit_by_seat`）と席間spreadを集計レポートに記録し、特定席への偏りを監視する。
2. **初回スタートプレイヤー**: ドラフト開始前にドラフトseedと独立した乱数ストリームで抽選・公開し、ゲームへ引き継ぐ（#155確定仕様）。試合ごとに `start_player` を記録し、スタートプレイヤー席別の成績を診断値として集計する。
3. **鏡像対称性の検査**: 4人戦の鏡像armの首位クレジットは対称性から **約25%** に近づくはずである。大きく偏る場合は座席・開始プレイヤー・ドラフト受け渡しの非対称を疑い、**差の解釈を止める**（`docs/m13-head-to-head-plan.md` §3）。
4. **ドラフト受け渡しの非対称**: 右回り固定のためパケットの流れは席に対して非対称になる。座席ローテーションで平均化し、単一席のみの評価を禁止する。
5. **配布の公平性**: 同一seedなら両armで同一の配布。同一カードは全プレイヤーで一度しか配らない。人数適格・公式照合済みフィルタ後のプールから配布する。
6. **ハードウェア偏り**: time-budgeted の結果は壁時計依存であり、同一SHA・同一seedでもビット単位一致は保証しない（再現性の主張は simulation-capped に限る）。`cpu_model` を記録し、異なるCPU間の時間比較は比のみ・注記付きとする（`docs/perf/` の運用慣行）。

### 2.5 版の違うAI同士の対戦の組み方

**版の同一性**

- 版は `policy_id + version + config_id + weights_hash（学習モデルがある場合）+ details_policy_id + code_sha` で識別する。**同名PUCTでも設定が違えば別ID**として登録し、データ混在を集約側で拒否する（`paired_eval_stats.py` の config ID 検証）。
- 凍結基準は「構成ID＋コードSHA＋（将来の）重みハッシュ＋ドラフト方策ID」で固定する。`paired_eval` の `--baseline-puct-*` は8フラグをすべて明示するか、まったく指定しないかの二択しか許さない fail closed 設計であり、部分凍結（残りが候補値へ沈黙追従する事故）を実行前に拒否する。

**比較の組み方（優先順）**

| 種類 | 構成 | 位置付け |
|---|---|---|
| **一次比較（主要）** | 候補1席 vs 凍結基準3席＋基準鏡像arm。同一seed×全4席。locked test・事前登録1件 | 採用判定の唯一の根拠（§3） |
| 鏡像対照 | 凍結基準の同士（全4席） | 対称性検査。単独では強さの証拠にしない |
| 過去版リーグ（探索的） | 過去版どうしの総当たり・ペア記録 | 非推移性の監視・頑健性探索。一次比較と合算しない |
| 混合場（探索的） | 相手3席に過去版を混ぜる | 特定相手への過適合の検出。探索的と明示 |
| 共通相手ベンチマーク | 両armが同じ固定場に別々に対戦 | `head_to_head=false`。直接対戦と混同しない |

**非推移性と基準の昇格**

- 版の強さは非推移的になり得る（A>B、B>C でも A>C とは限らない）。**採用判定は事前登録した直接比較のみ**で行い、リーグ結果から推移的に採用を導かない。大域評価（Elo等）の導入は §6 の未決定。
- 基準昇格（提案）: 候補が採用されたら、**次の実験登録時に**その版を新しい凍結基準にする。旧基準は構成ID付きで archive に残し、各Runの「どの版を基準にしたか」をマニフェストに記録する。過去データを遡って書き換えない。昇格のタイミング・手続きの詳細は §6 に残す。
- 相手席は常にその方策自身の既定設定で動く（time-budgeted モードでは焦点席の停止規則が壁時計であり、相手席の探索回数は相手方策の既定。#219 レビュー記録）。この非対称はマニフェストに明記する。

### 2.6 学習用自己対戦（データ生成）

- train seed のみで生成し、`record_self_play` → Episode API → `EpisodeRecord`（schema_version=1）として記録する。全件を再演検証し、学習サンプルは `assert_public()` で非公開情報の非混入を検査する。ドラフト履歴は各席が正当に観測した `DraftEpisode.views[seat]` からのみ渡す。
- 相手構成は過去版の混合を許す（単一相手への過適合回避）。混合比は事前宣言し、**評価場の固定とは独立**に管理する。
- オフライン生成には1手10秒制約を適用しない。ただし最終受け入れ対象の方策は §3.5 の10秒観測を別途満たす必要がある。生成CPU予算・所要は評価とは別記録にする。
- データセットはモード別・生成器版別・デッキ版別に分離する（provenance一様性チェックが混在を拒否）。

### 2.7 実行基盤と予算モード

- **実行場所**: 大量試合・AI比較は原則 GitHub Actions の GitHub-hosted 標準CPU（`ubuntu-24.04`）。ローカルは小規模スモーク・故障再現・デバッグのみ（AGENTS.md 8/13）。有料GPU・大型ランナーは明示判断なしに使わない。
- **起動**: 強さの実験は `workflow_dispatch` 等で明示起動する。通常PRの必須CI（60秒目標）に大量試合を組み込まない。main統合時の `Mode-wide Simulator Verification` / `G0 gate` 自動起動は安定性・証拠のゲートであり、強さの主張ではない。
- **予算モードは2種類を混ぜない**:
  - `simulation-capped`: 探索回数固定。決定論的再現（ビット単位一致）が可能。回帰・等回数アブレーション用。
  - `time-budgeted`: 探索＋詳細決定を1つの時計で束縛（`DecisionBudget`・`detail_reserve_ms`）。**同一時間予算の比較を主要結果**とする（ロードマップ§3.3・M13）。予算値はマニフェスト固定。最終モードの標準予算値は §6 の未決定。
- シャードはブロック単位で分割し（250ブロックなら8シャード等）、シャード上限時間内に収まるようパイロットで外挿する。集約は欠落・重複・失敗・再演不一致があれば赤判定とし、不完全結果を強さの証拠にしない。
- 全試合で再演ハッシュを検証する（`replay_verified=true`・14ラウンド完走を必須）。完走は安定性の試験であり、ルール正確性の証明ではない（ロードマップ§4.1）。

## 3. 評価指標の定義と集計・版の優劣判定

### 3.1 指標の定義

すべて**コーディネータ側の権威状態**（エンジン内部の完全状態）から計算する。AIの観測から計算しない（観測は非公開情報を含まないため、順位・得点の正本たり得ない）。

| 指標 | 定義 | 備考 |
|---|---|---|
| 最終得点 | `standings_with_cards` 系の得点（印刷得点＋終了時カードボーナス）。公式準拠の資源タイブレーク後に competition rank を付与 | rank = 1＋（より高得点、または同得点で資源が多いプレイヤー数）。同得点・同資源は同順位とし、次の順位は同順位者数だけ飛ばす |
| **首位率（首位クレジット）** | 各試合で `credit = 1/k`（焦点席が1位のとき。`k` = 同率1位者数）、それ以外0。armの全試合平均 | ロードマップ§3.1。**評価用の勝利クレジットであり、公式ルールの順位判定を変更しない** |
| 期待順位 | competition rank（1〜4）の平均。小さいほど良い | 行には焦点席の rank を `expected_rank_observation` として記録 |
| **得点差** | `score_margin = 焦点席の最終得点 − 相手3人の最終得点の平均` | 探索・学習の報酬（P2）と同一定義。平均と分布を記録 |
| 計算コスト | 焦点席の1手時間 p50/p95/p99/max、タイムアウト率、フォールバック率、games/sec、decisions/sec、CPU（wall）秒 | §3.5 の10秒観測に使う |

参考値として **単独1位率**（`solo_first_rate`）・**同率首位を含む首位到達率**（`first_reach_rate`）・**同率1位が発生した試合の割合**（`tied_first_game_rate`）を首位率と分けて記録する（ロードマップ§3.1）。これらは `paired_eval_stats.py` に実装済み。

### 3.2 集計方法（seedブロック・ブートストラップ）

- **独立標本単位は seed ブロック**。ブロック `b` の差を `d_b = mean_seats(credit_candidate − credit_baseline)` とする。**4席を4つの独立試合として数え上げない**（同一seed・同一配布由来の相関があるため）。
- 点推定 = `mean(d_b)`。差の95%区間は**ブロック・ブートストラップ（percentile法）**で推定する: ブロックを復元抽出で再標本化し、**反復10,000回・bootstrap seed 20261106**（既存実装の固定値。手法・反復数・seedは評価コードに固定してレポートに記録する）。
- 補助として各armの首位率の95%区間を併記してよいが、単純二項近似は**複数座席・同点・共有seedの相関を扱っていない**ことを明記する（ロードマップ§3.2）。
- **期待順位差・得点差差**も同一のブロック構造（`d_b^rank`, `d_b^margin`）で集計し、同じブートストラップ規約で区間を出す。
- 必要ブロック数の再推定: `ceil(((1.96+0.84)*s_d/0.05)^2)`（`s_d` = `d_b` の観測標準偏差）。実装済み（`required_seed_blocks_estimate_5pp_80pct_power`）。
- 参考: 独立二群近似では5pp差・80%検出力で各群約1,600試合が目安だが、4人戦・同率・座席相関・ペア設計で必要数は変わるため**固定基準にしない**（ロードマップ§3.2）。

### 3.3 版の優劣判定（事前登録・辞書式二層）

判定は**実行前にマニフェストへ登録した規則**で行い、結果を見てから規則を変えない。一次比較（候補 vs 凍結基準・locked test・§2.5）に対する判定区分:

**第一層: 首位率**

| 区分 | 条件 | 扱い |
|---|---|---|
| **採用（目標達成）** | 点推定 ≥ +5pp かつ 差の95%CI下限 > 0 | 暫定採用。基準昇格は §2.5 の手続き |
| **改善確認（目標未達）** | CI下限 > 0 だが点推定 < +5pp | 改善として記録。**+5pp目標の達成にはしない**（ロードマップ§3.2） |
| **判定保留** | CIが0を跨ぐ | 必要ブロック数を再推定し、事前宣言した上限・回数で追加計測。最終判定時点で再判定 |
| **不採用** | 点推定 ≤ 0（特にCI上限 < 0 なら明確な劣化） | 採用しない。理由と条件を記録 |

**第二層: 期待順位（第一層が統計的に判別できない場合のみ）**

- 首位率の差が判別できない（判定保留・未判定）ときに限り、期待順位差のブロック区間を参照する。期待順位が有意に小さい版を「期待順位で優位（首位率は未判定）」として**報告上の順位付け**に使う。
- **第二層は採用判定の代替ではない。** 採用（目標達成）は常に第一層の基準を満たすことを要求する。ロードマップの「得点差だけで強いAIと断定しない」「首位率の悪化を下位指標で隠さない」原則を維持する。
- 両層とも判別できない場合は「**未判定（同等の証明ではない）**」とする。得点差・計算コストはロードマップ§3の順位に従い補助情報として記録するが、採用根拠にしない。
- 第二層の統計規約（CIが0を除外することを要求するか、同等性マージンを置くか）は未決定（§6）。確定するまで第二層の出力は記述的参照に留める。

**複数比較の規律**

- validation で一次候補を1つ選び、locked test では**事前登録した一次比較1件**のみを主要検定とする。多数の候補・条件を試した最大値を無補正で採用しない（`docs/ai-experiments-m12-m14.md` §2）。
- 探索的比較（リーグ・混合場・アブレーション）は「探索的」と明示し、主要判定と合算しない。

### 3.4 条件の妥当性ガード（判定の前に検査）

| ガード | 条件 | 不合格時の扱い |
|---|---|---|
| 飽和（天井） | いずれかのarmの首位率 ≥ 95%（`saturation.ceiling_limited`） | その条件は+5ppを判別できない。**差を強さとして報告せず**、相手場・モードを変える |
| 鏡像対称性 | 4人戦鏡像armの首位率 ≈ 25% | 偏りが大きければ座席・先手・ドラフト非対称を疑い、差の解釈を止める |
| 直接対戦性 | `comparison_design.head_to_head=true` | false の結果を直接対戦として書かない |
| 条件一様性 | search_mode・予算・デッキハッシュ・provenance・config ID が全行一致 | 不一致は集約拒否（fail closed） |
| 完全性 | 全行 finished・14ラウンド・`replay_verified=true`・キー集合完全 | 欠落・重複・失敗があれば赤判定。不完全結果を証拠にしない |
| 10秒主張の資格 | time-budgeted・予算 ≤ 10,000ms・`whole_decision_budget_enforced=true` | simulation-capped の結果から10秒遵守を主張しない |

### 3.5 1手10秒上限の受け入れ計測

- 測定対象は**対戦中のCPUの1回の意思決定**（ワーカー配置・カード・資源・配置などの詳細決定を含む）。**ドラフトの1ピック（職業＋小進歩の同時選択）も独立した1意思決定**として同じ上限で評価する（ロードマップ§3.3）。なお章1実装はドラフトピックの期限を**強制せず観測のみ**であり、`draft_pick_budget_enforced=false`・`pick_over_budget_ms_count` に観測値を記録するに留まる（§5.3）。本項を満たす強制機構が実装されるまでは、ドラフトの10秒遵守は主張しない。
- 予算は探索＋詳細決定を1つの時計で束縛し、詳細用の予約（`detail_reserve_ms`）を予算内に確保する。協調的 deadline の観測許容は既存規約どおり `max(予算の1%, 1ms)` とし、厳密な超過（overshoot）も記録する。
- 検索開始前から必ず合法な初期候補を確保し、期限切れ時はその候補へフォールバックする。未確定の不正手・パニックを返さない。
- **最終受け入れは観測した全焦点手が10秒以内**（`focus_observed_all_decisions_within_10s`）を要求する。平均・中央値・p95・p99・最大・タイムアウト率・フォールバック率を記録する。
- 基準CPU・実行モード（Rust release）・`cpu_model`・rustc版・測定時刻を記録する。ハードウェア差で結果が変わるため、異なるCPU間の絶対時間比較はしない（§2.4）。
- オフライン学習・大量バッチには10秒制約を適用しない。バッチ速度を10秒遵守の証拠にしない。

### 3.6 報告の様式

一次比較の報告には次を必ず含める: 両armの首位率・期待順位・得点差（平均と分布）、差の点推定と95%CI、席別内訳とspread、参考値3種（単独1位率・首位到達率・同率試合率）、ガードの結果（飽和・鏡像・head_to_head）、判定区分（§3.3）、必要ブロック数再推定、試合/秒・意思決定/秒・1手時間分位・タイムアウト/フォールバック率、実行SHA・Run URL・Artifact・seed範囲・bootstrap規約。

様式の先行例: `docs/m13-puct-ablation-219-2026-11-09.md` §6 の採択判定表（pt6・+8.05pp・CI [+5.2, +11.0]pp）。**数値の改善だけでルールの正しさを判定しない**（ロードマップ§6.6）。

## 4. 10-7ドラフトの評価

### 4.1 対象モードと前提条件

- 対象は `draft_10_7_simultaneous`（4人・職業10＋小進歩10から各7枚を7回の同時ピックで選択・各束3枚破棄・受け渡し右回り固定・ドラフト前に初回スタートプレイヤー抽選）。`choose_10_7`（非ドラフト選択）は別モードであり対象外（§1.5）。
- **前提条件（未達のうちは正式評価をしない）**:
  1. M10 G1: 4人適格・公式照合済み・実装済みの職業40枚＋小進歩40枚（`card_pool_report` の実測で確認。古い文書の枚数記載を流用しない）。
  2. M11: ドラフト観測履歴（`own_observation_history`・公開ピック・残り枚数）の受け入れ、保存・再演整合。
  3. #155 の残る慣行（同時ピックの順序・時間切れ方針・人数別例外）の確定。
- 前提未達のうちは `test_fixture`（FIX-*）プールで**機能検証のみ**を行い、「実戦の強さ」と表示しない。先行例: `compare_draft_ais` は機能比較であり強さ計測ではないと明記されている（`src/draft_ai.rs`）。

### 4.2 二段階の計測

ドラフトの評価は次の2段に分ける。**L1（ドラフト単体）だけでは強さを主張しない。**

| 段 | 測るもの | 相手・条件 | 判定への使い方 |
|---|---|---|---|
| **L1: ドラフト切り出し** | ドラフト方策単体の品質・合法性・速度・情報利用 | ドラフトのみ実行。ゲームは始めない | 開発・選別用の代理指標。採用判定の根拠にしない |
| **L2: ドラフト→対戦接続** | ドラフトの差が14ラウンドの対戦結果に与える効果 | ドラフト後に固定ゲーム方策で完走 | §3 の物差し（首位率→期待順位）で判定 |

### 4.3 L1: ドラフトだけを切り出して測る

**実行設計**（`run_draft` / `compare_draft_ais` の拡張）:

- 同一seedで配布を固定し、**焦点席に候補ドラフト方策、残り3席に凍結参照ドラフト方策**を置く。ブロック内で全4席を巡回する（§2.4）。鏡像対照（全席参照方策）も同seedで実行する。
- 1ピック = 職業1＋小進歩1の同時選択を**1意思決定**として扱う。1ピック10秒の上限・フォールバックを §3.5 と同じ規約で計測する。
- 参照方策は現時点では `CardValue` / `Synergy`（公開カタログの宣言点数・費用・効果タグのみを使う手作り評価）。**参照が弱すぎる条件は天井に張り付き判別力を失う**ため、参照の更新は版管理し、飽和ガード（§3.4）をL1にも適用する。探索ベースの強い参照ドラフト方策は未実装（§6）。

**L1の指標**:

1. **合法性・完全性・再現性**: 全ピックが `offered_ids` 由来で合法、枚数不変条件（選択7＋残束3＝配布10、カードID重複0）、ドラフトイベント列の再演ハッシュ一致、固定seedでのビット単位再現。
2. **速度**: 1ピック時間 p50/p95/p99/max、タイムアウト率、合法フォールバック率。
3. **手札品質の代理指標**（公開カタログと正当な観測履歴のみから計算）: 印刷得点合計・費用加重価値・効果系統カバレッジ・シナジー。既存 `base_value`（`points*30 + tags*8 − cost`）は粗い暫定式であり、**L2との相関検証なしに選別根拠にしない**（§4.5）。
4. **情報利用の監査**: 観測履歴（見た束・渡した束・公開ピック・残り枚数）を使う方策と、使わない消融armを同条件で比較し、**ドラフト記憶の寄与**を測る。非干渉テスト（他人の非公開手札・内部seedだけが異なる2状態で観測と挙動が同一）を必須とする。
5. **自損妨害の監視**: 妨害系カードの選択頻度と、それを選んだ場合の自己手札品質損失を記録する（§1.4。操作的検出は §6）。

**L1の集計**: seedブロック単位で §3.2 と同じブートストラップ規約を使う（1ブロック = 1 seed × 全席 × 両arm）。ただしL1の差は「ドラフト代理指標の差」であり、対戦強さの差ではないとレポートに明記する。

### 4.4 L2: 対戦結果とつなぐ

**寄与分離の実験設計**:

- **ドラフト寄与arm**: 焦点席のドラフト方策だけを候補版にし、**ゲーム方策は全4席で凍結基準PUCT（pt6）に固定**する。対照armはドラフトもゲームも凍結基準。同一seed×全4席ローテーションで14ラウンド完走させ、§3 の指標・集計・判定をそのまま適用する。
- **最終形arm（フルスタック）**: ドラフト方策・ゲーム方策の両方を候補版にする。最終形の採用判定はこちらで行う。
- **要因分解（探索的）**: (ドラフト新旧) × (ゲーム新旧) の2×2を同一seed群で実行し、ドラフト・ゲーム・交互作用の寄与を分解する。一次比較は事前登録1件とし、2×2全体を主要検定にしない（§3.3）。
- 同一seedは同一配布を保証するが、ピックが違えば初期手札が変わり対戦軌跡は分岐する。**対応付けはseedブロック単位**であり、軌跡単位のペアではない。ブロック・ブートストラップはこの設計でそのまま機能する。
- **交互作用の注意**: ドラフトの良し悪しはゲーム方策に依存する（現行PUCTに良い手札が将来の方策に良いとは限らない）。**ゲーム方策を更新したらL2を再実行**し、古いL2結果を新しい方策の証拠に流用しない。
- ドラフト由来の `start_player` はゲームへ引き継がれ、全試合に記録する（§2.4）。ドラフトイベント・各席の最終手札・破棄カードはコーディネータ側記録に含め、AI観測には出さない（§5）。

### 4.5 L1とL2の接続（代理指標の検証）

- L1の手札品質代理指標とL2の対戦成績（首位クレジット・得点差）の**ブロック単位相関**を分析として報告する。相関が確認できない代理指標は選別に使わない。
- L1で良くてもL2で改善しない場合（例: 高得点カード偏重で序盤の食料・労働力が不足）、その失敗を記録し代理指標を修正する。**L1の改善をL2の改善と混同しない。**
- 接続の定量基準（どの相関・どのL2差をもって代理指標を「検証済み」とするか）は未決定（§6）。初回のL2実測データができるまで固定しない。

### 4.6 ドラフト評価の記録

L1/L2 とも §5 の記録形式に従い、加えて次を残す: ドラフトイベント列（各席の正当な観測投影を含む）・ドラフト再演ハッシュ・`start_player`・ピック別時間・参照ドラフト方策の版ID・プール版（`card_set_hash` と40+40ゲート実測）・破棄カードID（コーディネータ側のみ）。

## 5. 計測の記録形式

**目的: あとから版どうしを比べられること。** そのためには「どの条件で・どの版で・どのseedで・どの規約で集計したか」が機械可読に固定され、条件の違いが暗黙に混ざらないことが必要である。本章のスキーマはもともと設計提案だったが、**行スキーマ2・マニフェスト2は章1〜3実装（#418/#419/#420、いずれも未マージ）で実装済み**であり、以下は2026-11-30の改訂で実装確定名へ合わせたものである。変更していない設計の意味（§1〜§4、§6）は初版のまま。既存実装のフィールドは §1.7 の基盤を正本とする。

### 5.1 記録の層

| 層 | ファイル | 役割 | 既存基盤 |
|---|---|---|---|
| 実行マニフェスト | `run-manifest.json`（＋実行前に `run-manifest.pre.json`） | 実験同一性・条件・事前登録（判定規則・追加上限・seed範囲） | `docs/m13-runs/*/run-manifest.json`、m8-3設計§5。schema 2 は章1実装（#418）で `run-manifest.pre.json`→`run-manifest.json` の二段書き（§5.2） |
| 試合行 | `shard-N/matches.jsonl` | 1試合1行。再演検証付きの権威側記録 | `paired_eval` schema v1。章1〜3実装（#418/#419/#420）は**行スキーマ2**（`schema_version: 2`）を書き、`scripts/eval_report.py` が検証する（§5.3/§5.4） |
| ドラフト記録 | 試合行に内包（`draft-events.jsonl` は未採用） | ドラフトイベント・ピック時間・観測投影 | `DraftState`/`DraftEpisode`（`src/draft.rs`）。行スキーマ2は `draft_actions` / `draft_event_count` / `draft_state_hash` / `draft_replay_hash` を試合行に内包する（§5.3） |
| 集計レポート | `report.json` | 指標・区間・ガード・判定区分 | 既存 v1 行は `paired_eval_stats.py`。行スキーマ2は `scripts/eval_report.py`（REPORT_SCHEMA_VERSION=1）（#419/#420） |
| 失敗記録 | `errors.jsonl` | 失敗seed・理由・再現コマンド | m8-3設計§5 |
| 学習データ | `episodes.jsonl` | `EpisodeRecord`（評価試合とは別系統） | `src/episode_data.rs` |
| G0証拠 | `evidence.json` + `checks.json` | 実ファイルから再計算したhash束縛 | `docs/m12-dataset-split-and-g0.md` |

### 5.2 実行マニフェスト（`run-manifest.json`、行スキーマ2）

実装（章1 #418）が書くのは **2段階** である。まず試合開始**前**に `run-manifest.pre.json`（`status: "running"`）を書き、全試合終了後に `run-manifest.json`（`status: "finished"`）を書く。最終マニフェストは `preregistration_file`（`run-manifest.pre.json`）と `preregistration_sha256`（pre.json の SHA-256）で事前登録を束縛する。`scripts/eval_report.py` は `preregistration_sha256` と実ファイルの一致を検証し、不一致なら拒否（fail closed）する。マニフェストの冪等性のため、出力先に `run-manifest.json` / `run-manifest.pre.json` / `shard-0/matches.jsonl` が既に存在する場合は実行自体を拒否する。

```json
{
  "schema_version": 2,
  "harness": "eval_harness",
  "experiment_id": "eval-4-<cards>-<draft>-<condition_id先頭12桁>",
  "run_id": "<condition_id先頭12桁>-s<seed_start>-b<block_start>-<draft>-<cards>",
  "status": "finished",
  "run_mode": "smoke|unregistered",
  "strength_claim_allowed": false,
  "condition_id": "<SHA256(condition_parts)>",
  "condition_parts": {
    "players": "4",
    "ruleset": "agricola-revised-2016-draft-right-v1",
    "deck_content_hash": "...",
    "card_condition": "fixture_4p",
    "draft_mode": "draft_10_7_simultaneous",
    "additional_action_space": "false",
    "opponent_profile": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0",
    "baseline_policy": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0",
    "compute_budget": "time-budgeted:10000ms:reserve=derived:mcts=32x2:puct=puct-...:max_sims=...:draft_pick=none(observed)",
    "engine_version": "<crate version (CARGO_PKG_VERSION)>",
    "code_sha": "<40/64 hex>"
  },
  "code_sha": "<40/64 hex|unknown>", "provenance_incomplete": false,
  "engine_version": "<crate version>", "engine_sha": "<code identity = code_sha>", "package_version": "<crate version>",
  "players": 4, "additional_action_space": false, "cards": "fixture_4p", "card_set_count": 80, "card_set_hash": "...",
  "official_pool_ready": false, "official_final_mode": false,
  "official_final_mode_blocked_by": ["G1 40+40 official verified pool is not met", "U1 (#155) 10-7 draft conventions remain undecided"],
  "draft": {
    "mode": "draft_10_7_simultaneous",
    "ruleset_id": "eval-4p-10-7-right-v1",
    "deck_version": "eval-fixture-4p-v1",
    "draft_ruleset": { "direction_occupation": "right", "direction_minor": "right", "start_player_stream": "independent (draft seed xor constant)", "pick_order": "not decided (U1 / #155)" },
    "protocol_open_items": ["U1: #155 simultaneous-pick order/timeout conventions are not decided"]
  },
  "arms": {
    "candidate": { "game_policy_id": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0", "policy": "puct", "puct_config_id": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0", "draft_policy_id": "card_value@draft-ai-v1", "details_policy_id": "simple_details|card_choice_details" },
    "baseline":  { "game_policy_id": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0", "policy": "puct", "puct_config_id": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0", "draft_policy_id": "...", "details_policy_id": "simple_details" },
    "opponent":  { "game_policy_id": "puct-s32-d2-c1.5-pt6-vt8-terminal-rl0-fp0", "policy": "puct", "stopping_rule": "policy default (fixed 32 simulations)", "simulation_count": 32, "time_budgeted": false, "note": "opponent seats use the frozen baseline configuration" }
  },
  "compute_budget": {
    "search_mode": "time-budgeted|simulation-capped", "decision_budget_ms": 0, "detail_reserve_ms": 0,
    "mcts_simulations": 32, "mcts_tree_depth": 2, "puct_simulations": 32, "puct_config_id": "puct-...",
    "time_budget_max_simulations": 0,
    "draft_pick_budget_ms": 0, "draft_pick_budget_enforced": false,
    "opponent_seats_time_budgeted": false, "opponent_stopping_rule": "policy default (fixed 32 simulations)",
    "opponent_simulations": 32, "budget_description": "..."
  },
  "seeds": {
    "seed_start": 0, "draft_seed_start": 0, "first_block": 0, "blocks": 250, "shards": 1,
    "split_version": null, "test_range_locked": null,
    "block_seed": "seed_start + block_index", "draft_block_seed": "draft_seed_start + block_index",
    "bootstrap": { "method": "percentile-block", "iterations": 10000, "seed": 20261106 }
  },
  "preregistration": {
    "registered": true,
    "primary_comparison": "candidate focus seat vs baseline opponents (head-to-head) + baseline mirror arm",
    "comparison_kind": "game_policy|puct_config|draft_contribution|full_stack|common_opponent",
    "changed_factors": ["game_policy"],
    "decision_rule_version": "lexicographic-first-v1 (design §3.3)",
    "interim_plan": "initial 250 blocks -> 1 predeclared increment -> final",
    "max_blocks": 1000,
    "note": "This harness records the plan; a strength claim needs an experiment registered before the run."
  },
  "preregistration_file": "run-manifest.pre.json", "preregistration_sha256": "<SHA256(run-manifest.pre.json)>",
  "pool_gate_snapshot": { "players": 4, "usable_occupations_4p": 40, "usable_minor_improvements_4p": 40, "g1_met": true, "g1_required_per_kind": 40, "measured_at_sha": "..." },
  "comparison_design": { "head_to_head": true, "mirror_baseline": true, "opponent_is_baseline": true, "comparison_kind": "game_policy", "changed_factors": ["game_policy"] },
  "environment": { "host_os": "...", "cpu_model": "...", "build_profile": "release", "rustc_version": "...", "rustc_version_source": "captured only when the build sets RUSTC_VERSION", "measurement_started_at_unix": 0 },
  "started_at_unix": 0, "finished_at_unix": 0, "elapsed_seconds": 0.0,
  "attempt": 1, "artifact_url": null,
  "artifact": { "matches": "shard-0/matches.jsonl", "row_schema_version": 2, "shards": 1 },
  "unimplemented": ["...（manifest の `unimplemented` 配列を参照）"],
  "row_count": 2000
}
```

- `run_mode` は `smoke`（配線確認・強さの主張不可）または `unregistered`（事前登録なし・強さの主張不可）であり、`strength_claim_allowed` は常に `false`。事前登録済みの本実行（`run_mode` の拡張、例: `full`）と採用判定は §3.3 の別途登録を要する（章1実装の範囲外）。`eval_report.py` は `run_mode` が `smoke|unregistered|full` であること、`strength_claim_allowed=false` であることを fail closed で検証する。
- `engine_version` は crate version（`CARGO_PKG_VERSION`）、`engine_sha` は code identity（`code_sha` と同値）、`package_version` も crate version。`code_sha` は `--code-sha` 引数 / `EVAL_CODE_SHA` / `GITHUB_SHA` の順に解決され、非 `smoke` 実行では40/64桁hexが必須。取得できない場合は `provenance_incomplete=true` が記録され、非 smoke 実行では拒否される（`engine_version` と `engine_sha` は**同名別義ではなく用途が違う**: 前者は crate の semver、後者はコードの同一性）。
- `preregistration` は**実行前**に確定して記録する（§5.2 の pre.json 二段書き）。結果を見てから判定規則・追加上限・seed範囲を書き換えない。`preregistration` にも `comparison_kind` / `changed_factors` を記録し、`comparison_design`（manifest 本体）と同じ値を取る。smoke/exploratory 実行では `registered=false`・`max_blocks=null` が正直な記録であり、強さの主張に使わない。
- `pool_gate_snapshot` は配布可能枚数の実測（`card_pool_report` 相当。実装は `src/card_pool.rs` の builtin registry を fail closed で計測）を登録時のSHA付きで残す。40+40 未達の場合、実装は実行自体を拒否することはなく、`official_final_mode=false` と `official_final_mode_blocked_by` に理由（G1未達・U1未決・fixtureプール）を記録したうえで機能検証として走る。「最終モードの実行自体を拒否」するのではなく「**最終モードとしての地位と強さの主張を拒否**」する、というのが実装の挙動である。
- 相手席の方策が焦点席と異なる既定設定で動く場合（§2.5）、そのことを `arms` に明記する。実装は `arms.opponent` に `stopping_rule` / `simulation_count` / `time_budgeted` / `note` として記録し、`comparison_design.opponent_is_baseline` で直接対戦（鏡像）か共通相手ベンチマークかを表す。`arms.candidate` / `arms.baseline` の `puct_config_id` が異なる場合（PUCT構成差）も `comparison_kind=puct_config` として記録される。
- `condition_id` は `condition_parts`（文字列→文字列の map。キーは `BTreeMap` で昇順ソート）を JSON オブジェクトへ直列化したバイト列の SHA-256（`src/eval_harness.rs` の `condition_id`）。`docs/github-actions-mass-simulation-m8-3.md` §3 の定義（`players, ruleset, deck_version, opponent_profile, budget, engine_version`）を、ドラフト方式・カード条件・予算モード詳細・コード同一性で拡張したものであり、**m8-3 の `deck_version`→`deck_content_hash`、`budget`→`compute_budget`（モード・予算値・PUCT構成・ドラフトピック予算の記述文字列）への改名を含む**。m8-3 側の式もこの改名を反映するかは未実施（残件 Issue 側で扱う）。

### 5.3 試合行（`paired_eval` schema v1 ＋ 最終モード拡張＝行スキーマ2）

**検証器の棲み分け**: `scripts/paired_eval_stats.py`（main に存在）は **schema v1 行だけ**を受理し、`row["schema_version"] != 1` を拒否（fail closed）する。章1〜3実装が書く**行スキーマ2**は `scripts/eval_report.py`（#419/#420。同一ファイルが両PRに含まれる）が検証し、行の欠落・重複・`condition_id` 不一致・ブロック/arm/席の欠落・`run-manifest.pre.json` のSHA不一致を拒否する。行スキーマ2を paired_eval_stats.py に食わせると拒否されるため、v2 行の検証は必ず eval_report.py を使う。

**既存の必須フィールド（schema v1。`paired_eval_stats.py` が検証する。抜粋）**:

- 同一性: `schema_version(=1)`, `block_index`, `seed`, `arm_id`, `candidate_seat`, `players`, `cards`, `additional_action_space`, `focus_policy`, `opponent_policy`, `candidate_puct_config_id`, `baseline_puct_config_id`, `puct_config_id`, `focus_puct_config_id`。PUCTスカラーは候補構成を表す: `puct_simulations_config`, `puct_tree_depth`, `puct_c`, `puct_prior_temperature`, `puct_value_temperature`, `puct_leaf`, `puct_root_limit`, `puct_final_prior_weight`。凍結ベースライン構成は `baseline_puct_simulations`, `baseline_puct_tree_depth`, `baseline_puct_c`, `baseline_puct_prior_temperature`, `baseline_puct_value_temperature`, `baseline_puct_leaf`, `baseline_puct_root_limit`, `baseline_puct_final_prior`（計8個）。
- 完全性: `finished`, `rounds_completed=14`, `replay_verified`, `replay_hash`（64桁hex）, `card_set_count`, `card_set_hash`。
- 結果: `scores_by_seat`, `ranks_by_seat`, `first_place_credit`, `expected_rank_observation`, `score_margin`。
- 時間: `total_wall_ms`, `decisions`, `focus_decisions`, `max_policy_select_ms`, `p50/p95/p99_policy_select_ms`, `focus_max/p95/p99_decision_ms`, `focus_max/p95_detail_ms`, `timeout_count`, `fallback_count`, `focus_*_fallback_count`（`focus_decision_fallback_count` / `focus_selection_fallback_count` / `focus_detail_fallback_count` / `focus_detail_declined_count`）, `focus_late_decision_count`, `focus_late_beyond_tolerance_count`, `focus_max_decision_overshoot_ms`, `focus_budget_tolerance_ms`, `focus_timeout_count`。
- 予算モード: `search_mode`, `decision_budget_ms`, `mcts_deadline_active`, `search_deadline_active`, `deterministic_policy_selection`, `search_budget_enforced`, `whole_decision_budget_enforced`, `detail_reserve_ms`, `time_budget_max_simulations`, `mcts_simulations_cap`, `mcts_simulations_completed`, `search_simulations_completed`, `mcts_simulations_per_decision`, `max_deadline_overshoot_ms`, `max_search_elapsed_ms`, `mcts_tree_depth`, `focus_observed_all_decisions_within_budget(_tolerance/_10s)`。

**最終モード拡張（行スキーマ2。`schema_version: 2`。章1 #418 で実装済み）**:

| フィールド | 内容 | 公開境界 |
|---|---|---|
| `condition_id` | `condition_parts` の SHA-256（§5.2）。manifest と行で一致しなければ eval_report.py が拒否 | 条件メタデータ |
| `draft_seed` | ドラフトseed（`draft_seed_start + block_index`）。非ドラフト時は `null` | 条件メタデータ |
| `draft_mode`, `draft_ruleset_id`, `draft_deck_version` | ドラフト方式と確定パラメータ（デッキ版を含む） | 条件メタデータ |
| `draft_policy_id_by_seat`, `game_policy_id_by_seat` | 全4席の方策版（焦点席だけでなく全席） | 条件メタデータ |
| `draft_replay_hash` | ドラフトイベント列の再演ハッシュ | コーディネータ側 |
| `draft_state_hash` | ドラフト終了時の状態ハッシュ（第三者再演用） | コーディネータ側 |
| `draft_actions` | ドラフトイベント（各席の正当な観測投影に基づく行動列） | コーディネータ側 |
| `draft_event_count` | `draft_actions` の件数（`u64`） | コーディネータ側 |
| `start_player` | ドラフト前抽選の初回スタートプレイヤー | 公開情報 |
| `final_hands_by_seat`, `discarded_private_ids` | 各席の最終手札（`[{occupations: [...7枚], minor_improvements: [...7枚]} × players]`）と破棄カードID（平坦なリスト。**席への帰属は未実装**・章1 manifest の `unimplemented` に記載） | **コーディネータ側のみ。AI観測・学習サンプルに出さない** |
| `focus_pick_max_ms`, `focus_pick_p95_ms`, `pick_timeout_count` | 1ピック単位の時間（職業＋小進歩の同時選択を1意思決定）と、判定時間を超えたピック数。`search_mode=time-budgeted` のときだけ実測値、それ以外 `0`／`pick_timeout_count` は観測値 | 計測 |
| `pick_over_budget_ms_count` | 判定予算（`decision_budget_ms`）を超えたピック数。**期限超過の件数そのもの（観測のみ）** | 計測 |
| `pick_illegal_fallback_count` | 非法手を合法候補へ差し替えた回数（**期限フォールバックではない**）。非ドラフト時は `null` | 計測 |
| `draft_pick_budget_enforced` | ドラフトピックの期限を**強制しない**ことを示すフラグ。章1実装は常に `false`（期限は観測のみ） | 計測 |
| `focus_observed_all_picks_within_budget` | 全ピックが予算内だったか。強制を行わないため原則 `null`（`search_mode=time-budgeted` の行で `bool` が書かれる実装上の不整合あり → 残件 Issue 参照） | 計測 |
| `interference_proxy` | 妨害系カードのプレイ/選択回数と自己得点損失の代理計数（§1.4）。**実装は `null` 固定（U2 未決のため未実装）** | 計測 |
| `game_start_player`, `initial_state_hash`, `draft_wall_ms`, `policy_select_only` | ゲーム開始プレイヤー／初期状態ハッシュ（再演の基点）／ドラフト所要ms／ポリシーが行動層を直接選んだことの印 | コーディネータ側 |

- 行は**信頼できるコーディネータ側の記録**であり、`TrainingSample`（公開情報のみ）とは別物。この境界は `EpisodeRecord` と同じ規約で保つ。
- 集約側は拡張フィールドの型・範囲・席数一致を検証し、`draft_mode` と行の条件が一致しないレポートを拒否する。**行スキーマ2の検証は `scripts/eval_report.py` を正本とする**（v1 用 `paired_eval_stats.py` は schema_version≠1 を拒否する）。`final_hands_by_seat` は `7+7` を席数分含み、`draft_policy_id_by_seat` / `game_policy_id_by_seat` は全席分を含むことが検証される。
- ドラフト記録の `draft-events.jsonl`（別ファイル化）は未採用。行に内包する。

### 5.4 集計レポート（v1: `paired_eval_stats.py` ／ v2: `scripts/eval_report.py`）

schema v1 行のレポートは既存 `paired_eval_stats.py` のもの（首位クレジット・差・95%CI・席別内訳・参考値3種・`comparison_design`・`saturation`・必要ブロック数・速度・config ID・10秒観測フラグ）。行スキーマ2のレポートは `scripts/eval_report.py`（#419/#420、REPORT_SCHEMA_VERSION=1）であり、そこへの反映を実装に合わせて次とする:

- **判定区分**（§3.3）: `decision.layer1_signal`（`adopted_target_met` / `improvement_below_target` / `hold` / `rejected`。※旧提案名 `layer1_category`・値 `adopted` は実装に存在しない）、`decision.layer2_rank_reference`（`{reference_allowed, status, point, ci95, direction}`。期待順位差と区間・参照可否。層2は記述的参照のみで採用判定に使わない＝U5）、`decision.final`（`undetermined` を含む。事前登録がなければ、またはガード不合格なら `undetermined`）、`decision.guards_passed` / `decision.unresolved_guards` / `decision.preregistered`。
- **比較種別**: `comparison_design` に `comparison_kind`（`game_policy` / `puct_config` / `draft_contribution` / `full_stack` / `common_opponent`）と `changed_factors`（`game_policy` / `draft_policy` / `puct_config`）を記録し、`head_to_head` と併せて出力する。`manifest.comparison_design.comparison_kind` / `changed_factors` が arm 同一性から導かれる値と矛盾する場合は eval_report.py が拒否（fail closed）する。`preregistration` にも `comparison_kind` / `changed_factors` が記録される（章1実装では両者に同一の値が書かれるが、両者の一致を機械検証する強制はない → 残件 Issue 参照）。`scripts/eval_compare.py`（章3 #420）は同一 `condition_id` のRun間の対応差を `comparison_kind` 付きで出力する。
- 期待順位差・得点差差のブロック区間（§3.2）。得点差は平均に加えて分布（分位・ヒストグラム。実装は5点刻みのヒストグラム）を記録する。
- ドラフト節（L1/L2）: ピック時間分位・フォールバック率・手札代理指標・L1↔L2相関（§4.5）。**未実装**（章1〜3の範囲外。残件 Issue 側で扱う）。
- ガード結果一覧（§3.4）と、ガード不合格時の「判定不能」明示（実装は `smoke_mode` / `unregistered_mode` ガードを含む）。

### 5.5 版どうしの比較可能性の規則

1. **直接比較は `condition_id` 一致が前提**。モード・デッキ版・ドラフト方式・予算モード・予算値・相手構成のいずれかが違えば別条件であり、合算しない。
2. provenance（engine/rules/cards/code/AI版）の一様性を集約側で強制し、不一致は fail closed で拒否する。config ID と行内スカラーの矛盾も拒否する（schema v1 用 `paired_eval_stats.py` に存在する検証。行スキーマ2の `eval_report.py` は manifest 側の PUCT スカラーと行を突合しない → 残件 Issue 参照）。
3. **未知の `schema_version` は拒否**する。旧形式行（config IDなし等）は履歴として受理するが、新形式と暗黙に混在させない。
4. 異なるRun間の比較は、同一 `condition_id`・同一bootstrap規約の場合のみ「比較可能」と表示する。条件をまたぐ主張は**橋渡し実験**（同一seed群で両条件を実行）を別途登録して行う。
5. **過去データを書き換えない**。基準が昇格しても旧Runは旧基準の記録として残し、各Runのマニフェストが「どの版を基準にしたか」を保持する（§2.5）。
6. 数値は実ファイルから再計算する。試合数・hashを手入力した証拠は受理しない（`g0_evidence.py` の規約。G0 evidence v2）。

### 5.6 保全（長期archive）

- GitHub Actions Artifactは保持期間で消える。**正式Runはリポジトリ内 `docs/eval-runs/<date>-<slug>/` に保全する**（`run-manifest.json`・`report.json`・`shard-N.matches.jsonl.gz`・evidence）。先行例: `docs/m13-runs/`・`docs/g0-runs/`。ポインタ方針は `docs/perf/` のREADME慣行に倣う。
- 保全対象は「あとから版を比較するのに必要な最小完全セット」（マニフェスト・全試合行・レポート・証拠）。生ログはArtifact側に残し、長期保全は圧縮試合行とする。
- 秘密情報（内部seedのAI入力・非公開手札の観測流出）は記録に含めない。コーディネータ側フィールドとAI観測の境界（§5.3）を保全時も保つ。

### 5.7 スキーマ進化

- `schema_version` は単調増加。読取側は未知版を拒否（fail closed）。
- 追加フィールドは旧行で欠落を許す（後方互換）。**意味の変更は新版＋移行フィクスチャ**（旧版で生成した実データを新版が読めることの証明）を伴う。旧データを無言で再解釈しない（評価試合行 schema v1→v2 の先例。v1 は `paired_eval_stats.py` が、v2 は `eval_report.py` がそれぞれfail closedで検証し、混在を拒否する）。

### 5.8 学習データとG0証拠（別系統）

- 学習データは `EpisodeRecord`（schema_version=1）のJSONL。全件再演検証・`inspect_dataset` による件数/重複seed/破損/provenance検査・`training_samples(viewer)` の `assert_public()` を経て分割Manifestへ渡す。
- G0証拠は evidence v2（`matches_sha256`・`checks_sha256` を実ファイルから計算）で束縛し、`dataset_split g0` が scale・ブロック完全性・seedブロック・test範囲ロックを**行から再計算**して pass/hold/fail を出す。自己申告では合格しない（`docs/m12-dataset-split-and-g0.md`）。
- 評価試合の記録（§5.3）と学習データは seedプール・用途が異なる（§2.1）。同一ファイルを両用しない。

## 6. 未決定の一覧

**決められない点は決めずに残す。** 各項目は「理由」と「決定の場所・時期」を持つ。未決定項目をコードや評価条件に暗黙に固定しない。決定は実験マニフェストへの事前登録（§5.2）またはユーザー裁定で行い、本書へ追記する。

| # | 未決定事項 | 理由 | 決定の場所・時期 |
|---|---|---|---|
| U1 | 10-7同時ドラフトの残る慣行（同時ピックの順序・時間切れ方針・人数別例外） | #155 の open rule decision。公式付録にパス式10-7の具体手順がなく、推測固定は AGENTS.md 3 違反。ドラフト評価条件（§4）が変わる | #155 のユーザー裁定。確定まで最終モード正式評価は保留 |
| U2 | 自損妨害禁止（P3）の強制機構 | 得点差報酬は `h > 3c` 型の自損妨害を正当化し得る（§1.4）。候補フィルタ・報酬ペナルティ・辞書式報酬のいずれも反実事実の近似が必要で、実験なしに選べない。操作的な検出定義も未確立 | 専用Issueで小規模実験。現行プールは他人影響カードを隔離しており（M10-ADVANCED）、プール拡張前に決定 |
| U3 | 得点差報酬（R-B）標準化後も R-A/R-C を対照として残すか | ロードマップ§3.4は報酬3種の比較を求めるが、前提P2は R-B を標準に固定する。比較の範囲・コストの折り合いが未決 | M13/M14 の報酬実験登録時。最終検証が首位率である原則は維持 |
| U4 | 最終モード一次比較の標準時間予算値 | 10秒は人間対戦の上限。4人戦は1試合の決断数が多く（概算80超）、10秒予算の1,000試合/armは実行時間が大きい。短い開発予算は別条件になり混同できない | パイロット実測（所要時間・区間幅）の後、マニフェストに固定 |
| U5 | 第二層（期待順位）の統計規約 | ロードマップは首位率の判定基準しか定義していない。CIが0を除外することを要求するか、同等性マージンを置くかで「優位」の主張が変わる | 第二層を判定に使う前に事前登録。それまで第二層出力は記述的参照（§3.3） |
| U6 | 最終モード評価のseed範囲 | 使用済み・予約済み範囲（§2.3）と重複できず、プール版が変われば同一seedでも初期状態が変わる。登録時に実測照合が必要 | 最初の実験登録時にレジストリ照合のうえ割当 |
| U7 | 最終モードの凍結参照場（相手3席）の構成 | 提案は凍結pt6の3席固定（ロードマップ§4.6）。過去版混合を一次場に入れるかは頑健性と判別力のトレードオフで未決 | 最初の最終モード実験登録時。混合場は探索的に別途 |
| U8 | 基準昇格のタイミング・手続き | §2.5 の提案（採用→次回登録時に昇格）は比較連鎖の解釈に関わる。どの時点で旧基準をarchiveし、連鎖をどう表示するかは運用合意が必要 | ユーザー裁定のうえ本書へ追記 |
| U9 | 大域評価モデル（Elo/TrueSkill等）の導入 | 版の強さは非推移的（§2.5）。採用判定は事前登録直接比較で足り、レーティングは探索的リーグの補助に留まる。費用対効果が未検証 | リーグ運用の必要性が出た時点で別Issue |
| U10 | ドラフト手札品質の代理指標の定義と検証基準 | 既存 `base_value` は粗い暫定式。L2対戦成績との相関が未実測で、どの相関・差をもって「検証済み」とするか決められない | 初回のL2実測データ後（§4.5） |
| U11 | 参照ドラフト方策の強さと更新方針 | CardValue/Synergy は弱く、L1が天井に張り付く恐れ（§4.3）。探索ベースの強い参照は未実装で、M11観測履歴・#223に依存 | M11受け入れ後。参照更新は版管理し飽和ガードを適用 |
| U12 | M10 G1（40+40）の現況 | `docs/implementation-status.md` の枚数記載は古く、その後のカード実装PRで変わっている。本書は古い数値を現況として引用しない | 実験登録時に `card_pool_report` を実測し `pool_gate_snapshot` に記録 |
| U13 | 10秒計測の基準CPU固定 | GitHub-hostedランナーはCPUが不均一で、絶対時間のRun間比較は無効（§2.4）。基準機を固定するか、比＋注記で運用するかは未決 | 最終受け入れの環境規約としてマニフェスト登録時 |
| U14 | ドラフト記憶を使う探索（ISMCTS/情報集合PUCT）の評価 | #223 は後段。M10/M11の観測履歴・合法性・再演受け入れが前提で、現行の再抽選型とは別実装・別評価になる | M11受け入れ後、#223 の別Issue |
| U15 | 最終モード評価をmain push自動起動に含めるか | AGENTS.md 13 の自動起動は安定性・証拠ゲート（Mode-wide Verification / G0）。強さ実験は明示起動が原則で、自動起動は計算費用の判断が必要 | 費用便益を確認のうえ管理者判断 |

### 6.1 未決定の扱い

- 未決定項目に依存する評価は、依存が解消するまで**正式判定を実施しない**（機能検証・パイロットは可。強さの主張は不可）。
- 未決定を理由に評価条件を後から変更して目標未達を隠さない（ロードマップ§8）。
- 本書の決定済み事項（P1〜P5、§2〜§5の規約）も、ロードマップ・公式ルールと相違が見つかった場合は正本を優先し、相違を報告する。