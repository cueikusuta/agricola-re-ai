# 台帳 × コード整合 作業進捗

- 対象タスク: DeepAI 8（台帳と実装の突合）
- ブランチ: `research/deepai-ledger-code-sync-2`
- 基点: `origin/main` 6650320（2026-12-02 21:52 +0900）
- 更新日: 2026-12-03

## 現在地

- 第0章 完了: 対象18枚を `origin/main` 上で実測し、判定を確定した。
- 第1章 完了: E帯12枚の台帳・仕様JSON・ビルダーを更新（E001 は `in_progress` 維持）。
- 第2章 未着手: 記録衝突6枚の是正。
- 第3章 未着手: ゲート実行・PR作成。

## 実測サマリ

- 12枚（E001/E006/E024/E032/E034/E035/E050/E107/E111/E113/E117/E118）はすべて `main` に型付き効果の定義と登録、テストがある。
- このうち E001 は pass-left（左隣への手札移動）が未実装で、`post_play` が `PlayedArea` のまま。仕様JSONも `in_progress`。他の11枚は印刷効果を実装済み。
- A005 は `main` に定義・登録・テストがあり台帳は `implemented`。仕様JSONだけ `not_started` で遅れている。
- C070/A091/B090/B091/E019 は `main` に定義がない。PR #558（A091/B090/B091/E019）と PR #321（C070 を含まない）はいずれも `CONFLICTING` で未マージ。main の台帳・仕様JSON（`not_started`）が正しい。

## 第1章の変更（E帯12枚）

- 台帳 `data/bga-card-base-ledger.csv`: 12行の `implementation_status` を更新。
  - E001: `not_started` → `in_progress`（pass-left 未実装のため）。
  - E006/E024/E032/E034/E035/E050/E107/E111/E113/E117/E118: `not_started` → `implemented`。
- 仕様JSON: E001 を除く11枚を `review.implementation_status = implemented` に更新。E001 は既に `in_progress` のため変更なし。
- ビルダー: `scripts/build_bga_card_specs.py` の E006/E024/E032/E034/E035 に `implementation_status: implemented` を追加（再生成一致のため）。
- 検証: `python scripts/validate_bga_card_specs.py` → `errors: []`、`python tests/test_bga_card_specs_builder.py` → 3 tests OK。

## 次の作業

1. 第2章: A005 仕様JSONを `implemented` に更新し、A091/B090/B091/E019/C070 の記録を未マージPRと突合して確定する。
2. 第3章: 3本のPythonゲートを実行し、PRを作成する（マージしない）。
3. PROGRESS.md / 結果ファイルへ章ごとの要約を追記する。
