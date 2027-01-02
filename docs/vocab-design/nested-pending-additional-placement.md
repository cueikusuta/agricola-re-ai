# 設計メモ：追加配置の2手目が入れ子の対話決定を開く場合の pending 継続チェーン

## 対象と結論

- 対象：D151 スピンドクター (Spin Doctor) の追加配置（`Game::apply_d151_spin_doctor_placement`、`src/model/pending_resume/worker_placement.rs`）。2人目の人物を任意のアクションスペースに置き、そのスペースのアクションも実行する効果。
- 結論：**`Continuation::Nested` フレームで解消した**（Issue #4111）。`Game.pending` は同時に1件しか持てないという制約はそのままに、入れ子の決定へ「内側の継続」と「外側の継続」の組を運ばせる。解決時は内側を最後まで実行し、その完了後に外側（一時停止していたトリガーアクション）を再開する。ターンは途中で進めない。
- この文書は論点・確定した設計・検証範囲を記録するためのもので、実装計画の承認を求めるものではない（AGENTS.md 第3項）。

## 実装した設計

### フレーム

`src/pending.rs` の `Continuation` 末尾に2つ追加した（既存の serde 表現とタグは不変）。

- `Nested { inner, outer, allow_occupied }`
  - `inner`：いま実行中のアクション（D151 の2人目）の継続。
  - `outer`：一時停止したまま保持するトリガーアクション（Traveling Players）の継続。
  - `allow_occupied`：内側のアクションだけに許す「使用済みスペースへの再入」（カード原文の「占有されていてもよい」）。トリガースペース自身と占有済み Meeting Place は対象外のまま。
- `AfterActionExecution { player, completion }`
  - 2人目のアクションが `execute_growth_checked_worker` の途中（職業の即時選択など、post-work 前・配置コミット前）で停止した場合の内側フレーム。基底効果は適用済み、after-worker 連鎖と配置コミットは未実行という位置を表す。

`allow_occupied` は既定 `false`・`skip_serializing_if` 付きなので、この語彙を使わない既存セーブの JSON は1バイトも変わらない。

### 提示と再開

- 提示：`Game::install_nested_decision`（`src/model/pending_resume/nested.rs`）が決定 id と `state_hash_before` を1回だけ刻み、`Game.pending` を内側の決定へ差し替える。外側は `Nested.outer` に退避する。
- 再開：`Game::resume_nested_continuation` が `inner` を実行し、`Completed` なら `outer` を続ける。内側の実行中にさらに決定が開いた場合は `resume_post_work` / `resume_before_work` / `resume_after_action_execution` が自分の停止を再度 `Nested` で包むので、`PendingKind` の種類を問わず同じ経路で何段でも積める（3段目は中間フレームを新しい `outer` に畳む）。
- 1回だけの会計：内側の `PostWork` 継続は「コミット済みか」を `resume.space_applied` で持ち、2人目の配置・`used`・`workers_placed` は内側の完了時に1回だけ確定する。外側はトリガースペースの分だけを確定する。したがって `DeltaExpectation` の拡張（`EXTRA_PLACEMENT_MOVE` 等）は不要で、`src/validation.rs` は変更していない。
- 内側がターンを進めない：`resume_before_work_impl` / `resume_post_work_impl` は `nested` 付きで呼ばれた場合、連鎖完了時に `Completed` を返してターン遷移・収穫判定を外側へ委ねる。最後の1人からの収穫は外側の完了時に通常どおり走る。
- 可用性検査：`Game::validate_continuation_space_availability` が `PostWork` / `BeforeWork` / `AfterActionExecution` / `Nested` を一様に検査する。`Nested` は内側にだけ `allow_occupied` を渡し、外側は通常規則のまま。
- 二重発火の回避：`apply_pending_with_field_gains` は D151 のオファー解決時に `dispatch_room_build_rewards` / `settle_field_gains` を再実行しない（2人目のアクションが自分で実行済みで、入れ子決定の `state_hash_before` を陳腐化させるため）。`resume_pending_with_room_event` は解決の最後に、入れ子フレームの `state_hash_before` を再刻印する（同じ解決中に確定したマイルストーン・順序付き効果を含めるため）。

## 実装前の挙動（fail-closed、履歴）

`apply_d151_spin_doctor_placement` は次の2箇所で入れ子の対話決定を明示的に拒否していた。

1. `self.execute_growth_checked_worker(&before, &second)?` の直後に `if self.pending.is_some()` なら `Err("unresolved D151 action detail")`。
2. `apply_post_work_card_effects(...)` の戻り `Transition` が `Completed` 以外なら `Err("unresolved D151 follow-up choice")`。

つまり、2人目のアクションが単発で完結するスペース（資材取得・農地1枚など、入力を `detail` で完全に指定できるもの）だけが成功し、スペース自身が選択を要求する場合（家族増加、レッスンの職業選択、かまどの改善選択など）は状態を壊さずエラーで巻き戻っていた。この2箇所を撤去し、上のフレームに置き換えた。

## なぜ「1件の pending」のまま解消できるか

- **決定の同時保持が1件**：`PendingDecision` は単独格納のままでよい。外側の継続は `Continuation` の値として決定の中に畳まれるため、`Game.pending` の型・`available_spaces()` の保留中挙動・Web の決定プロトコル（1 pending = 1 入力）は変わらない。
- **再開経路の前提**：`resolve_pending_and_resume` は従来どおり「1件を解決してからその継続を再開する」。再開の途中で再度決定が発生する二重中断は、汎用の `commit_second_pause` 経路ではなく `Nested` の再ラップで表現する。決定種別ごとの特別扱いは要らない。
- **副作用の巻き戻し**：解決の全体が従来どおり `state_snapshot` で包まれているため、不正な回答・不正な対象スペースは pending・状態・ログをまとめて巻き戻す。
- **Web/決定プロトコル**：入れ子の決定は「そのカード自身の payload」で提示される（C138 の `day_laborer_choice`、E130 の `DiscountedImprovementAction`、E167 の `e167_dairy_crier` など）。外側の識別子は不要で、`Game.pending` が入れ子フレームを持つだけである。

## 検証（`src/cards/per_card/d151.rs`、4人戦）

`crate::engine::action_grant_tests::draft` で実デッキから4人戦を構成し、席0が D151 を所有する状態だけを手で作る（既存 D151 フィクスチャと同じ流儀）。

- `d151_nested_after_worker_choice_finishes_both_actions`：使用済み Day Laborer への合法再入 → C138 家畜餌やりの入れ子選択 → 辞退 → 内側・外側の完了、人物2人消費、占有者2。
- `d151_nested_choice_rejects_a_forged_answer`：提示されていない選択肢はエラーで、`save_json` が完全一致（状態・ログ・pending が無傷）。
- `d151_nested_choice_survives_save_and_load`：入れ子決定を保存・復元し、同一回答で同じ状態へ到達。
- `d151_nested_choice_on_the_last_person_reaches_the_harvest`：他席が配置済みの最終手からラウンド4の収穫へ到達（`public.round > 4` または収穫ウィンドウの pending）。
- `d151_nested_before_work_family_growth_offer_completes_the_turn`：E130 の before-work 割引進歩が家族増加より前に開き、辞退後に家族+1。
- `d151_nested_occupation_play_choice_finishes_the_turn`：Lessons で E167 を出し、4席分の選択が順に開いて閉じた後にターン完了。

## 却下した代替案（再掲）

- **対応スペースを「入れ子決定を発生させないスペース」に限定する**：カード原文の「好きなスペース（使用済みでもよい）」を満たさず、受入の `bga_checked` 昇格に使えない。
- **2人目の細部をすべて `detail` で事前指定させる**：`Detail` は1スペース分の入力を表す語彙で、多段の対話選択を1つの JSON で表現できない。
- **旧 PR #4133 の大規模差分（`validation.rs` の `EXTRA_PLACEMENT_MOVE`、Web の専用ペイロード）をそのまま移植する**：状態機械の中心を触る変更で、`src/model/pending_resume.rs` の4モジュール分割後は競合する。本実装は `Continuation` の追加と D151 専用の糊（`nested.rs`）に閉じており、`src/validation.rs` と `src/web.rs` は無変更。

## 追跡

- Issue #4111：入れ子の対話決定を含む追加配置の pending 継続チェーン。
- 旧 PR #4133：同じ Issue に対する旧実装。本実装はそれを置換する（`Supersedes #4133`）。
- 関連する既存 Issue：#2697（カード使用直後の手札カード選択・入れ子プレイ基盤の語彙）、#2248（使用直後の任意の柵建設）、#3982（anytime 窓・割り込み・アクション置換タイミング基盤）、#2331（CLOSED、E097 で独立2ステップの再開を実現した前例）。
- D151 の受入状態：`data/bga-card-specs/D151.json` の `review.unresolved_fields` を空にし、`review.status = bga_checked` へ昇格。（`implementation_status` は台帳の `in_progress` を維持する。台帳は変更禁止。）
