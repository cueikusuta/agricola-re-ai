# 補充原案（2026-12-07）結果ログ

作業の経過を区切りごとに追記する。成果物は `docs/replenishment-plan.md`。PR は作成まで、マージしない。

## 1. 資料の取得と機械判定（第1〜2章）

- 基点: `origin/main` = `40513fc3`（2026-12-07）。ブランチ `docs/replenishment-plan-1207`。
- 台帳: 840枚。Hermes `status.json`: 2026-12-08 04:22 JST、キュー102件（未実装83・実装中10・レビュー待ち1・レビュー中1・要人間対応9、マージ済み252）。開いている PR: 141本（#292〜#840）。
- 実装判定: コミット `3142d04` の `scripts/sync_card_implementation_status.py` を `--check` で実行（リポジトリへは復旧せず、台帳も書き換えず）。
  - 現行 main: 抽出161・実行可能効果あり152・台帳35→133（118枚が昇格対象）・builder 不一致54。
  - `3142d04`: 抽出217・実行可能効果あり205・台帳181→181・不一致0。
  - 和集合206枚を実装済みとして扱った。差分54枚は現行 main で実装が検出できず（PR #548 マージによる退行）。台帳の `card_text` 列も現行 main には無い。
- 未実装634枚からの除外: Hermes 題名のID 71枚、PR 題名 134枚、PR 本文のみ 376枚、Hermes 束の仕組み一致 104枚（重複あり）。残り27枚。
- 結果: 第1〜2章を `docs/replenishment-plan.md` に作成し、コミット・push。

## 2. 前回原案の復元と束（第3〜4章）

- `docs/` に前回原案文書が無いため、Hermes キューの27束とマージ済み／オープン PR から復元し、すべて「送付済み・マージ済み・PR 対応中・基盤のみ実装済み」に該当することを確認して原案から外した（第3章）。
- 補充原案は2束・5枚。
  - 束1「進歩のプレイ・建設に連動する即時獲得」: A055 / B075 / E122（難易度2、`after_improvement`＋`before_improvement` 1つ）。
  - 束2「プレイ時の状態参照で数量が決まる獲得」: C161 / E076（難易度2、`empty_fields` / `stables` のカウント源と厩の返却）。
- 第3〜4章を追記し、コミット・push。

## 3. 除外と確認事項・検証（第5〜7章）

- 残った28枚の処分: 採用5、束にしない3（A048/E089/E029）、D/E 8、束・PR と重なる12。
- DeepAI・Arena・Neon の正確な対象一覧は repo・Gist・PR から特定できないため、送付前の人手確認事項として第6章に記録した。あわせて、PR #548 による現行 main の退行54枚と台帳 `card_text` 列の消失も記録した。
- 検証: `validate_bga_card_specs.py`・`card_verification_blockers.py`・`validate_card_catalog.py` の3本が終了コード0（errors/problems なし）。Rust・データ・仕様は無変更のため cargo はローカル実行せず、Actions を正とする。
- 第5〜7章と付録A・Bを追記し、コミット・push。PR を作成（マージしない）。

## 4. PR と Actions の状態

- PR #843 を作成（base `main`、head `docs/replenishment-plan-1207`）。マージしない。
- GitHub Actions は**この PR で起動していない**。リポジトリ全体で `startup_failure`（0秒、"workflow file issue"）が継続しており、他ブランチの実行も同様（例: Rust CI run 47900433334）。head の check-runs は0件。Actions 復旧後に再実行し、結果を追記する。
- ローカルの Python ゲート3本は終了コード0（`errors: []` / `problems: []` / `errors: {}`）。Rust・データ・仕様は無変更。
