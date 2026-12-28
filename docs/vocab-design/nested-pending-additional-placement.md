# 設計メモ：追加配置の2手目が入れ子の対話決定を開く場合の pending 継続チェーン

## 対象と結論

- 対象：D151 スピンドクター (Spin Doctor) の追加配置（`Game::apply_d151_spin_doctor_placement`、`src/model/pending_resume.rs`）。2人目の人物を任意のアクションスペースに置き、そのスペースのアクションも実行する効果。
- 結論：**現行の最小実装では解消できない**。`Game.pending: Option<PendingDecision>` は同時に1件しか持てず、2人目のアクションの実行中に発生する入れ子の対話決定（スペース自身が要求する選択）を外側の継続へ差し戻す経路が無い。D151 は引き続き spec の `review.unresolved_fields` に英語1件を残し、`needs_resolution` を維持する。
- この文書は論点・現状の挙動・必要となる設計・却下した代替案を記録するためのもので、実装計画の承認を求めるものではない（AGENTS.md 第3項）。

## 現状の挙動（fail-closed）

`apply_d151_spin_doctor_placement` は次の2箇所で入れ子の対話決定を明示的に拒否する。

1. `self.execute_growth_checked_worker(&before, &second)?` の直後に `if self.pending.is_some()` なら `Err("unresolved D151 action detail")`。
2. `apply_post_work_card_effects(...)` の戻り `Transition` が `Completed` 以外なら `Err("unresolved D151 follow-up choice")`。

つまり、2人目のアクションが単発で完結するスペース（資材取得・農地1枚など、入力を `detail` で完全に指定できるもの）は成功し、スペース自身が選択を要求する場合（家族増加、レッスンの職業選択、かまどの改善選択など）は、状態を壊さずエラーで巻き戻る。既存テスト12件超はこの範囲を固定しており、成功範囲とエラー範囲の境界がテスト契約になっている。

## なぜ最小実装で解消しないか

- **決定の同時保持が1件**：`src/pending.rs` の `PendingDecision` は `Game.pending` に単独で格納され、`available_spaces()` は保留中に空を返す。外側の D151 の継続（`Continuation::PostWork`）を保持したまま内側の決定を提示する表現が無い。
- **再開経路の前提**：`resolve_pending_and_resume`（`src/model.rs`）は1件の `PendingDecision` の解決直後に「その継続を再開する」前提で書かれており、再開の途中で再度決定が発生する二重中断は型付きの専用経路（`commit_second_pause` 周辺）でしか扱えない。D151 の2人目のアクションが開く決定種別は `PendingKind` の12種とカード固有の `Custom` のいずれでもあり得るため、汎用の再入が要る。
- **副作用の巻き戻し**：2人目のアクションは `goods`/`animals` の累積を外側の時点で凍結して使い、`PostWorkMode::Commit(false)` と commit（`commit_typed_card_action` または `commit_work_action` + `record_work_phase_commit`）の分担が「1回で完結する」前提になっている。配置回数の検証期待値（`DeltaExpectation`）も1手番1配置を前提にする。
- **Web/決定プロトコル**：`src/web.rs` の決定 type と `UNHANDLED_PENDING_ALLOWLIST`、AI 観測（`src/policy/`）は「1つの pending に対して1つの入力」を前提にしており、入れ子の決定を外側の継続に紐づける識別子が無い。

## 必要となる設計（案）

- `PendingDecision` に外側の決定を再帰的に抱かせる代わりに、`Continuation` 側へ **フレームのスタック** を導入し、入れ子発生時は `Game.pending` を内側の決定へ差し替えつつ外側のフレーム（`PostWork` の resume/completion、D151 の凍結した `goods`/`animals`、commit 分担）を保存する。
- 内側の決定が完了した時点で外側フレームの `Transition` を判定し、`Completed` なら commit へ進み、さらに決定が発生するならもう1フレーム積む。失敗時は従来どおり全体を巻き戻す。
- `DeltaExpectation` は「1手番で追加配置1回を含む」期待値へ拡張する（既存の `{0, 0}` 再開セグメントと同様に、フレームを跨ぐ検証値の指定を要する）。
- 影響範囲の見込み：`src/pending.rs`、`src/model.rs` / `src/model/pending_resume.rs`、`src/validation.rs`、`src/web.rs`（決定種別の payload と allowlist）、`src/policy/` の観測。状態機械の中心を触る中〜大規模の変更であり、D151 単独の受入同期（1 Issue=1 PR の小単位）とは分離すべき。

## 却下した代替案

- **対応スペースを「入れ子決定を発生させないスペース」に限定する**：実装は小さいが、カード原文の「好きなスペース（使用済みでもよい）」を満たさなくなり、仕様の忠実度が下がる。受入の `bga_checked` 昇格には使えない。
- **2人目の細部をすべて `detail` で事前指定させる**：`Detail` は1スペース分の入力を表す語彙で、多段の対話選択（改善選択 → 支払い方法 → 派生効果）を1つの JSON で表現できない。
- **2人目のアクションを「単発スペースのみ」として先に列挙し、後で広げる**：上記と同じ忠実度の問題が残り、既存テストの成功範囲を増やすだけで未解決論点は残る。

## 追跡

- 新規 Issue #4111：入れ子の対話決定を含む追加配置の pending 継続チェーン（D151 受入昇格の前提）。
- 関連する既存 Issue：#2697（カード使用直後の手札カード選択・入れ子プレイ基盤の語彙）、#2248（使用直後の任意の柵建設：選択・継続・費用計算基盤）、#3982（anytime 窓・割り込み・アクション置換タイミング基盤）、#2331（CLOSED、E097 で独立2ステップの再開を実現した前例）。
- D151 の受入状態：`data/bga-card-specs/D151.json` は `review.status = needs_resolution`、`implementation_status = in_progress` のまま。入れ子問題が解消した時点で `unresolved_fields` を空にし、`bga_checked` へ昇格させる。
