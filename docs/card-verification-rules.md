# カード検証ルール（カードごとの三者検証）

本書は、カードごとの検証を3点に分け、他AI・別スレッドが証拠つきで報告できるよう手順と判定基準を定める。受入条件そのものは [`docs/card-acceptance-policy.md`](card-acceptance-policy.md) が正本であり、本書は検証手順と報告形式を示す。

最終更新: 2026-12-29

## 1. 目的 — カードごとに3点を証拠つきで確認する

1. **静的データの整合** — 台帳・仕様・効果テキストのあいだで、次の値が一致しているか。
   - コスト（`cost` / `cost_alternative`）
   - 前提（`prerequisite`）
   - 印刷点・勝利点（`printed_points`）
   - 人数条件（`eligible_2` / `eligible_3` / `eligible_4`）
   - デッキ・種別（`deck` / `kind` / `action`）
   - `goods` / `role` / `upgrade` / `ban` / `base_2016` / `bga_playable` などのフラグ
2. **効果テキストとの整合** — 効果テキスト（日本語・英語）が述べている内容どおりに、仕様（`effects`）と実装が動くか。
   - 発動条件、費用、もらえる資源・軽減・置換、任意か必須か、対象選択の範囲
   - テキストにない効果を足していないか、テキストにある効果を落としていないか
3. **実機 Web テスト** — 実際のブラウザで Web UI を操作して確認する。
   - カードを入手・使用・発動でき、費用が正しく支払われる
   - 効果が正しく反映される
   - 選択肢が正しく表示され、選んだとおりに決済される
   - 誤った選択・対象外では拒否される
   - 保存 → 再読込 → 再演でも同じ結果になる

## 2. 判定と記録

- 判定はカードごとに **`pass` / `fail` / `not_verifiable`**（未実装・Web 未配線など）のいずれかとする。
- 失敗は具体的な内容（期待と実際、再現手順、該当テスト名・ログ行）を添える。
- **根拠のない `pass` は書かない。** 確認できた範囲だけを `pass` とする。
- 台帳のステータス（`implementation_status` / `review_status`）は検証者自身で書き換えない。検証結果を報告し、更新は Captain 経由で行う。
- 台帳の `tested` などの状態は既存記録であり、それだけで実装・検証済みの証拠にはならない。本書の3点を確認した結果を根拠として示す。
- 検証の対象 HEAD・CI run・確認した画面やログを根拠欄に残す。

## 3. 報告フォーマット（カードごとに1行）

| card_id | 静的データ | テキスト整合 | Web 実機 | 判定 | 根拠（テスト名・ログ・該当行） |
|---|---|---|---|---|---|

## 4. 参照先

- 台帳: `data/bga-card-base-ledger.csv`
- 仕様: `data/bga-card-specs/<ID>.json`
- 既存の Web e2e テスト: `tests/e2e/`
- 受入ポリシー: [`docs/card-acceptance-policy.md`](card-acceptance-policy.md)
- ルール裁定: [`docs/rule-decisions.md`](rule-decisions.md)
- 計測・CI: [`docs/ci-performance.md`](ci-performance.md), [`docs/ci-metrics.md`](ci-metrics.md)

## 5. 分担

対象カードの現在の状態と件数は、main の台帳と [`docs/card-progress-projection.md`](card-progress-projection.md) の読み取り投影（`python3 scripts/card_progress_projection.py`）で確認する。本書に固定の枚数は記載しない。

- implemented カードの検証: AGRI-38
- in_progress カードの検証: AGRI-39〜41
- tested カードの検証: AGRI-43〜50
- 既存 e2e があるカードの確認: AGRI-33
- 台帳項目の追加: AGRI-42
