# 台帳 × コード整合 作業進捗

- 対象タスク: DeepAI 8（台帳と実装の突合）
- ブランチ: `research/deepai-ledger-code-sync-2`
- 基点: `origin/main` 6650320（2026-12-02 21:52 +0900）
- 更新日: 2026-12-03

## 現在地

- 第0章 完了: 対象18枚を `origin/main` 上で実測し、判定を確定した。
- 第1章 未着手: E帯12枚の台帳・仕様JSON更新。
- 第2章 未着手: 記録衝突6枚の是正。
- 第3章 未着手: ゲート実行・PR作成。

## 実測サマリ

- 12枚（E001/E006/E024/E032/E034/E035/E050/E107/E111/E113/E117/E118）はすべて `main` に型付き効果の定義と登録、テストがある。
- このうち E001 は pass-left（左隣への手札移動）が未実装で、`post_play` が `PlayedArea` のまま。仕様JSONも `in_progress`。他の11枚は印刷効果を実装済み。
- A005 は `main` に定義・登録・テストがあり台帳は `implemented`。仕様JSONだけ `not_started` で遅れている。
- C070/A091/B090/B091/E019 は `main` に定義がない。PR #558（A091/B090/B091/E019）と PR #321（C070 を含まない）はいずれも `CONFLICTING` で未マージ。main の台帳・仕様JSON（`not_started`）が正しい。

## 次の作業

1. E帯11枚の仕様JSONを `implemented` に更新（E001 は `in_progress` 維持）。
2. 台帳12行を更新（E001 は `in_progress`、他11枚は `implemented`）。
3. A005 仕様JSONを `implemented` に更新。
4. ビルダー管理カード（E006/E024/E032/E034/E035）は `build_bga_card_specs.py` も同時更新。
5. Pythonゲート実行、章ごとに commit / push、最後に PR 作成（マージしない）。
