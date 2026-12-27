# 独立レビュー・再レビュー規約

共通原則はルート直下の [`AGENTS.md`](../../AGENTS.md) を参照する。本書は旧 `AGENTS.md` 第14〜16項（独立レビュー・指摘修正後の扱い・レビュー終了条件）を切り出した正本である。

14. **独立レビューと再レビュー**：ゲームルール・状態遷移・カード効果・公開/非公開情報・保存復元・AI評価・基盤設計などに関わる重要PRは、実装担当とは別セッションによる初回独立レビューを原則必須とする。単純な文書修正など低リスク変更を除外する場合は根拠をPRに記録する。自己レビューやCIだけでは初回独立レビューを代替しない。レビュー担当は仕様・公式典拠・実際の到達可能性を実装担当とは独立に確認し、PR・レビュー時HEAD・指摘と判定を記録する。
15. **指摘修正後の扱い**：実装担当は各指摘の対応・保留理由をPRに記録し、処理のまとまり・関数・コミットごとに自己レビューする。再現できる不具合には原則回帰テストを追加し、固定seedの再現性と必要なCIを最新HEADで確認する。P0/P1の重大指摘修正、設計/広域ロジック変更、ゲームルール・非公開情報・保存データ・状態整合性・再演ハッシュに影響する修正は**修正差分の独立再レビュー必須**。局所的な低リスクP2/P3修正は自己レビュー・必要なテストとCI・対応記録で完了でき、再独立レビューは不要。指摘のP0〜P3は**重大度**を示し、開発工程番号とは区別する。
16. **レビュー終了条件**：初回独立レビュー（必要な場合）と高リスク差分の独立再レビュー、必須指摘への対応、最新HEADの必要なCI/テスト成功、未解決の重大問題なしを確認したらマージ可能とする。レビュー→修正は原則1サイクルとし、新たな重大指摘が発生した場合のみ追加確認する。既存のブランチ保護・承認失効・CIゲートは迂回しない。

## 差分確認チェックリスト（pending 決定の Web 配線）

`PendingKind` の追加・変更（`PendingKind::Custom` の新しい payload `type` を含む）や `PendingResolution` の受理変更を含む PR では、レビュー担当は判定前に次を確認し、結果を「参照した証拠」と「Web pending 配線」欄に記録する。実装担当も PR 本文に同じ確認結果を書く。

- [ ] 差分から新規・変更の pending と回答を列挙した（kind 名、Custom の payload `type`、発生元ファイル）。確認例: `git grep -n 'PendingKind::Custom' <変更ファイル>`、`git grep -n '"type":' src/web.rs src/card_events src/cards src/returning_home.rs`。
- [ ] 各 pending が `src/web.rs` のビュー投影で人間プレイヤーに提示される（`{"type":"unsupported"}` に落ちない）。view type 文字列を控える。
- [ ] 各 view type を `web/index.html` が描画し、`/api/decision` へ回答できる分岐を持つ。`src/web.rs` 側だけの追加では不十分（#3801 の C146 は `src/web.rs` に `c146_place_pairs` / `c146_claim_pair` があるのに `web/index.html` に分岐が無く、Web 対局が操作不能になった）。
- [ ] 正常系の Web テストがある（`src/web/tests.rs` の view と回答、または browser E2E）。
- [ ] Web 対応を意図的に保留する場合のみ、`data/bga-card-specs/{ID}.json` の `review.unresolved_fields` に Web 未対応と追跡先を記録し（C042・E097 の前例）、PR 本文にも明記する。記録のない未配線は P1（Web 対局が進行不能）として扱い、合格にしない。

CI は `scripts/check_web_decision_types.py` で、Web 層が返す view type と `web/index.html` の分岐、engine 側の pending payload `type` と Web 層（`src/web.rs` / `src/web/*.rs`）の参照、`PendingKind` enum のバリアントと Web 層の参照、Custom 内の op 列挙（`ReturningHomeOp` など）と Web 層の参照を突き合わせる。既知の未配線 type・バリアントはスクリプト内の allowlist に理由付きで固定している。新しい pending を追加するときは allowlist へ足すのを既定にせず、Web の提示・回答を実装する。やむを得ず保留する場合のみ spec の `review.unresolved_fields` に記録して allowlist 化し、P1 として未記録のまま合格にしない。

## GitHub 上の記録（判定証跡）

第14〜16項の独立レビューの判定は、後追い監査と将来の必須チェック化に使える形で GitHub の PR に残す。ここでは記録の可視化だけを定め、承認状態やブランチ保護、マージゲートの運用は変更しない。

### 記録先

1. **PR レビュー（review object）を第一の記録先とする。** コメントレビューとして残す。
   ```sh
   gh pr review <PR番号> --comment --body-file <作業ツリー外の記録ファイル>
   ```
   コメントレビューは review object として保存され、投稿者・時刻・対象 HEAD が GitHub 側に紐づく。`--approve` / `--request-changes` は権限・自己PRの制限・ブランチ保護に従い、使えない場合も `--comment` で判定を残す。承認イベントの有無を判定の代わりにしない。
2. **review object を作れない場合に限り、PR コメント（`gh pr comment <PR番号> --body-file <ファイル>`）へ同じ本文を残す。** その場合は本文末尾に review object にできなかった理由を1行添える。
3. **PR 本文の「独立レビュー・引き継ぎ」節にも判定と対象HEADを追記する。** 既存の記録運用との互換のため。正本は review object とし、本文と食い違う場合は review object の対象HEADを優先して確認する。

### 必須の最小記録

レビュー担当は次のテンプレートで記録する。各項目を空欄のままにしない。

```md
## 独立レビュー判定
- 判定: 合格 | 不合格 | 対象外
- 対象HEAD: `<40桁SHA>`（判定時点の PR HEAD）
- レビュー担当: <実装担当とは別のセッション・実行主体>
- 実施日時: `YYYY-MM-DD HH:MM`（JST、任意でUTC併記）
- 根拠: <判定の理由を1〜数行>
- 参照した証拠: <仕様・公式典拠、PR差分、確認したファイルと行、テスト、CI run URL など>
- 指摘: <P0〜P3の一覧と対応先。なければ「なし」>
- 残余リスク: <残るリスクと追跡先。なければ「なし」>
- 再レビュー: <初回 | 再レビュー（修正前HEAD: `<SHA>`）>
- Web pending 配線: <該当なし | 配線確認済み（view type: `...` / テスト: ...） | unresolved 記録（spec と行）>
```

- **判定語彙**：`合格`・`不合格`・`対象外` の3語だけを使う。未実施・待機中を合格と書かない。対象外は第14項の除外根拠（低リスクな文書修正など）を「根拠」に書く。
- **対象HEAD**：記録時点の PR HEAD を書く。push 後に旧HEADの判定を流用せず、再判定が必要なら新しいHEADで記録し直す（第15・16項、AGENTS.md 第18項）。再レビューでは修正前HEADを「再レビュー」欄に書く。
- **再独立レビュー不要の修正**：第15項の局所的なP2/P3修正は、実装担当の対応記録で完結し、追加の review を義務付けない。
- **検索しやすい固定表記**：本文先頭を `## 独立レビュー判定`、判定行を `判定: 合格`（または不合格・対象外）とし、GitHub 上で `独立レビュー判定` を検索して監査できるようにする。
- review object の state は `commented` でよい。承認必須化・ラベル自動付与・CI 必須チェック化はこの規約の対象外とする。

## 再発防止チェックリスト（頻出指摘）

batch4〜16 の独立レビューで繰り返した指摘の分類。該当するものを判定・指摘に反映する。

- **到達性**: 新しい pending・任意アクション・フラグを追加したら、`src/web.rs` と `web/index.html` の提示・回答分岐、`src/policy.rs`／`src/web.rs` の生成元まで確認し、「Web pending 配線」欄に記録する。新規カード起因の未配線は P1、語彙全体の既存ギャップは P2。
- **重複・実装済み**: 対象カードは `git grep -nE '"<ID>"' origin/main -- src` で確認する（`src/cards/per_card/` だけで判断しない。`band_*.rs` の `card("ID", ...)` もある）。`gh pr diff` が空、または `Supersedes`/`Replaces` 元が main にマージ済みなら重複として不合格・クローズ推奨。
- **台帳・仕様の同期**: 台帳 `implementation_status` と `data/bga-card-specs/{ID}.json` の `review.status` が実装と一致するかを確認する。上限・併用・トリガーは spec の notes と PR テストの期待値を並べて照合する（例: `max_uses_per_action` と「2穀物→12食料」の矛盾）。
- **差分の純度**: 生成物（`docs/card-implementation-diff.*`, `data/card-effect-meta.json`）は必要最小限か、スコープ外ファイル・ツール制御ファイル（`.elb-decision.json`, `.lb-stop.json`）・CRLF 全行置換が混入していないかを確認する。
- **ブランチ鮮度**: CONFLICTING の PR は合格でも「解消コミット後に再レビュー・最新HEADの CI」を条件として記録する。
