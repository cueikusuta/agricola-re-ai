# カード受入ポリシー（implemented→tested）

本書は、カードの `implementation_status` を `implemented` から `tested` へ上げる受入条件の正本である。ゲームルールの解釈は [`docs/rule-decisions.md`](rule-decisions.md)、機械的整合ゲートの説明は [`docs/rust-effect-migration.md`](rust-effect-migration.md)、カードごとの3点検証（静的データ・テキスト整合・Web 実機）の手順と報告形式は [`docs/card-verification-rules.md`](card-verification-rules.md) を参照する。

## 0. この文書を作った背景（2026-12-28）

2026-12-28 の受入同期 PR（cueikusuta/agricola-re-ai#4164）で、`implemented` から `tested` へ status だけを上げる提案に対し、独立レビューが次を P1 として指摘し、所有者が PR を撤回した。

- 通常の Web 本人対局の経路から所有者の選択に届かず、既定の辞退になる。
- 本人向けの preview と実際の決済が一致しない。
- 自動効果の発動条件が印刷条件より広い（部屋の新築ではなく厩のみの建築でも発動する等）。

静的な専用テストの存在やテスト本数は、これらの挙動を保証していなかった。`tested` に上げてよいかの判断を再び争わないため、ここで条件を一本化する。

## 1. 二つの判定を分ける

| 判定 | 何を見るか | 使い道 |
|---|---|---|
| 機械的整合 | `scripts/check_bga_card_status_consistency.py` と `scripts/sync_card_ledger.py` が、本番Rustの定義・レジストリ登録・専用テストの存在と、台帳・仕様JSONの一致を静的に調べる | 台帳と仕様JSONの食い違い防止。自動同期は最大 `in_progress` までとし、`tested` の根拠にはしない |
| 受入判定 | 本書 §2 の条件を、対象 HEAD の実行証拠と回帰テストで確認する | `tested` への昇格。独立レビュー（規約で認められた自己レビューを含む）で判定し、PR に証拠を記録する |

状態の目安:

- `implemented`: 本番Rustに定義があり効果ハンドラへ接続済みだが、§2 の受入条件は未確認。
- `tested`: §2 の全条件を満たし、実行証拠と回帰テストが main にある。
- `in_progress`: 印刷効果の一部が未接続、Web 未配線を保留中、または挙動に影響する未解決仕様が残る状態。`tested` にしない。
- テストの実施状況は `implementation_status` と別軸で、台帳と仕様JSONの `web_test_status` / `simulator_test_status`（`not_run` / `passed` / `failed` / `not_applicable`）に記録する。`passed` は実行証拠がある場合だけ更新し、値と証拠の整合は `scripts/check_card_test_status.py` が検査する。

## 2. `tested` の受入条件

1. **仕様の確定**: `data/bga-card-specs/{ID}.json` の `review.status` が `bga_checked` で、挙動に影響する `review.unresolved_fields` が空であること。挙動に影響しない既知の実装境界（例: C042 の level-1 境界）は `review.notes` に明記したうえでなら許容する。未確定の挙動を推測で埋めない。
2. **定義・登録・配線**: カード定義がレジストリに登録され、`has_unwired_gameplay_effect` の配布除外に当たらないこと。効果が通常のゲーム進行（`Game::apply` / `Game::start_round` などの正準経路）から到達し、テスト専用の直接呼び出しや専用フックだけで駆動していないこと。
3. **Web 本人選択の正準経路**（下記 §3 の定義）: 通常の Web 対局で人間プレイヤー本人が操作したとき、効果が発火し、必要な選択が本人に提示されて回答できること。所有者の任意選択・択一・数値選択・配置などを伴う効果（新規の `PendingKind::Custom` payload を含む）は、正準経路で提示・回答され、実エンジンで決済されることをテストで固定する。テストには次を含める。
   - 提示される view と、`web/index.html` の描画・`/api/decision` 回答の分岐
   - 本人の受諾と辞退（または各選択肢）の両方の結果
   - 所有者でないプレイヤーの回答を拒否すること
   - 本人向け preview / サマリと実決済の一致
   - 保存→再読込→イベント再演で同一の状態になること
   - headless / CPU の既定解決が本人の選択を代行しないこと（通常対局で既定解消に落ちないこと）
   - 該当する場合は最後の人物や割込みなど、通常対局の境界分岐
   - Web 未配線のまま、または意図的に Web 対応を保留する場合は、`review.unresolved_fields` に追跡先を記録し、`tested` にせず `implemented` 以下に留める。
4. **自動効果（本人選択なし）**: 発動条件の成立と不成立の両方を正準経路の実テストで確認する。印刷条件を広げる近似がないことを、陰性ケース（例: 部屋の新築ではなく厩のみの建築では発動しない）で固定する。
5. **複合経路・保存再演**: 収穫・給餌・播種など既存パイプラインと複合する効果は、preview と実決済が一致し、固定 seed・保存→再読込→イベント再演で同一の状態ハッシュになることを確認する。対象プレイヤー以外の状態を変えないこと（他者への誤帰属を含む）も陰性ケースで確認する。
6. **仕様とテストの対応**: テストは仕様の期待値（上限、回数、条件、点数、タイミング）と一致し、`review.test_case_ids` とテストの対応を PR に記録する。
7. **台帳と仕様の同期**: 台帳 `data/bga-card-base-ledger.csv` と `data/bga-card-specs/{ID}.json` の `implementation_status` を同じ変更で揃える。status-only PR でも昇格してよいが、main 上に §2 の実行証拠と回帰テストが揃っていることを、PR の対象 HEAD で確認する。

## 3. 「Web 本人選択の正準経路」の定義

通常の Web 対局（ブラウザ UI とサーバの `src/web.rs`）で、人間プレイヤー本人が自分の手番・選択を入力し、エンジンが受理して決済する経路を指す。

- 提示: `src/web.rs` のビュー投影で、選択が `{"type":"unsupported"}` に落ちず、具体的な view type として返る。
- 描画・回答: `web/index.html` にその view type を描画する分岐と、`/api/decision` へ回答を送る分岐がある。
- 決済: 回答が正準のエンジン経路（pending  resume / 通常アクション処理）で処理され、状態・イベントログ・再演に反映される。
- 生成元: CPU 対局や通常対局で既定の解答を生成する `src/policy.rs` / `src/web.rs` の生成元と矛盾しない。
- 到達性: `scripts/check_web_decision_types.py` の allowlist に載せるだけで済ませず、allowlist 追加を既定にしない。やむを得ず保留する場合のみ §2 の 3 に従って `unresolved_fields` に記録する。

## 4. 受入の確認手順（レビュー担当・実装担当）

- PR 本文の「検証」「Web pending 配線」欄に、対象カードの view type、テスト名またはファイル、陰性ケース、保存再演の確認方法、対象 HEAD と CI run URL を書く。
- レビュー担当は独立レビュー判定の「参照した証拠」「Web pending 配線」欄でこれらを照合する。不足する昇格は不合格とするか、そのカードを昇格対象から除外して正準経路の修正を先に求める。
- status-only の昇格 PR では、テスト本数や静的な存在だけで判断せず、対象 HEAD で挙動を確認する。別 PR で main に入った証拠を使う場合は、その PR 番号とテストを PR 本文に明記する。
- `docs/rule-decisions.md` のカード解釈と異なる挙動は、受入前に仕様または実装を合わせる。

## 5. 対象外・遡及

- この条件で既存の `tested` を一括降格しない。カード実装を再開した後の新規昇格と受入同期 PR から適用する。
- 語彙全体の既存ギャップ（例: 一部カードにしか Web presenter がない `GrantedAction` など）は P2 の既存課題として扱い、新規カード起因の未配線（P1）と区別する。区別の基準は [`docs/agents/reviewer.md`](agents/reviewer.md) の「Web pending 配線」に従う。
- 静的解析や `scripts/audit_card_reachability.py` の `integration_tested` は証拠の所在を示す手掛かりであり、それだけで `tested` を承認しない。
- このポリシーは 2026-12-28 のレビュー指摘と PR #4164 の撤回を受けたプロジェクト決定である。ゲームルールの裁定ではない。
