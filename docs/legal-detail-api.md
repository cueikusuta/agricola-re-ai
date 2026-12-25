# 合法詳細行動APIの現行契約（M8-2 / #109）

更新: 2026-12-15。対象: `main` の現行Rust実装。**これは実装済みAPIの棚卸しであり、未実装APIを完成と見なす仕様変更ではない。** 詳細行動の受け入れは2016年改訂版ルールに基づく共通エンジンが判定する。

## 1. 責務と呼び出しの流れ

```text
Game の完全な状態
   |
   +-- available_spaces()  構造上の利用可能スペース（人間UI向け）
   |         |
   |         +-- detail_hints(space) / fence_hints() / hints::*()
   |         |       追加情報・候補・制約の提示（合法手集合ではない）
   |         |
   |         +-- 人間が Action{space, detail} を構築
   |                         |
   |                         +-- validate_action(&action) / preview_harvest(...)
   |                         |       状態を変更しない事前検査・収穫プレビュー
   |                         |
   |                         +-- apply(action) / apply_with_harvest_policy(...)
   |                                 共通Rustエンジンが確定・記録
   |
   +-- legal_spaces()    AI候補へ絞ったスペース（全合法スペースではない）
               |
               +-- AI詳細方針の提案 → 共通Rustエンジンが合法性検査
```

`SimpleDetails` はCPU向けの既定詳細生成ポリシーであり、合法詳細行動全体の定義ではない。AI向け候補に含まれない手を、候補外という理由だけで不正としない。

## 2. 現在存在するRust APIと境界

| API | ファイル | 現時点の責務・限界 |
|---|---|---|
| `Game::available_spaces()` | `src/engine.rs` | ラウンド公開・未使用・追加タイルの排他制約による構造的候補。詳細パラメータが合法かの証明ではない |
| `Game::legal_spaces()` | `src/engine.rs` | AIなどの候補生成に使う絞り込み済みスペース。全合法詳細行動の列挙を保証しない |
| `Game::detail_hints(space)` / `Game::fence_hints()` | `src/engine.rs` | 農場・詳細入力のヒント。候補集合をエンジンの合法行動集合に昇格させない |
| `hints::feeding_hints(player)`, `breeding_hints(player)`, `free_action_hints(player)` | `src/hints.rs` | 給餌・繁殖・変換などの入力補助。入力提案は最終合法性検査の代用ではない |
| `Game::validate_action(&Action)` | `src/engine.rs` | `self`を複製し、`apply_with_plans`を試す読み取り専用の事前検査。実行後の`self`は不変 |
| `Game::preview_harvest(&Action, Option<&[FeedingPlan]>)` | `src/engine.rs` | 収穫直前の配置・畑収穫・指定給餌から`PublicState`を試算。最終的なゲーム確定・全繁殖選択を代替しない |
| `Game::apply(action)` / `apply_with_harvest_policy` | `src/engine.rs` | 共通の状態遷移、必要な収穫処理。コミットされた行動はイベントに記録され、再演経路で検証される |
| `Game::validate_free(player, &FreeAction)` | `src/engine.rs` | `self`をクローンして`apply_free`を実行する読み取り専用事前検証（#206）。成功・失敗を問わず元のゲーム/ログは不変 |
| `Game::apply_free(player, FreeAction)` | `src/engine.rs` | フリーアクションをコピー上で実行・`validate()`した後に原子的に確定。失敗時は`self`を置換しない |

**重要**：`validate_action`は読み取り専用だが、別のスナップショットで確認した詳細が、その後の状態で必ず合法とは限らない。確定時のエンジン検証を省かない。

## 3. ブラウザ・CPU・観測

`src/web.rs` はローカル単一人間UIとして`POST /api/play`、`POST /api/free`、`POST /api/harvest`を提供し、Rust側に処理を委ねる。UIの入力ヒントやCPUの詳細候補が妥当性判定を確定するわけではない。

### 確定前の事前確認（#109の一部）

人物配置と任意操作の編集画面に「事前確認」があります。入力中の操作を `POST /api/preview` に渡します。人物配置は `{"kind":"work","space":...,"detail":...}`、任意操作は `{"kind":"free","action":...}`。両方とも応答は `{"legal":true}` または `{"legal":false}` のみです。JSONとして読めない本体や未知の種別では固定のリクエストエラーになります。操作の入力が不正なら `legal: false` です。いずれもエンジンの詳細エラー、結果の盤面、相手の手札や次の乱数は返しません。

接続制限と操作主体は確定と同じです。ローカル対戦の人間席に対し、確定と同じ入力・手番・保留選択の確認を作業用コピーで行います。確認時は元の盤面・保存・行動ログを変えず、CPUも進めません。編集を変えたり画面を閉じたりすると古い表示と処理中の確認を破棄します。確認は任意で、確定時に最新状態で再判定します。給餌・繁殖・カード追加選択の入力方法は変更していません。

観測用の`Observation`は観測者本人の手札だけを含む。相手の非公開手札、未公開ラウンド順、内部seedを、ヒント・AI方針の入力から取得する設計にしない。拒否された行動ではゲーム状態・ログの整合性を維持する。保存復元やイベント再演は`Game::load_json`と`Game::replay`等の既存検証経路で照合する。

## 4. 代表テストと未達条件

既存の代表テスト:

- `tests/m8_legal_detail_api.rs`: `SimpleDetails`外の合法詳細を受け入れ、不正な柵・畑・種まき・家畜配置を状態不変で拒否する例
- `tests/m8_human_hints.rs`、`tests/renovation_details.rs`、`tests/farm_animals.rs`、`tests/farm_crops.rs`、`tests/farm_buildings.rs`、`tests/harvest_feeding.rs`: 個別の合法性・UI支援・収穫を検証する既存ファイル
- `docs/m8-evidence-requirements.json` / `docs/m8-evidence.md`: G0の証拠対象とテスト実走結果を対応付ける。形式上の証拠があっても全合法手の形式的証明にはならない

**引き続き未実装または未完了**（#109のフォローアップとして別PRで扱う）:

1. `Game::validate_free(&self, player, &FreeAction)`の読み取り専用事前検査は#206で追加。既存`apply_free`と同じ経路を共有する。確定前の可否確認は上記のWeb操作に接続済みで、詳しい手順別ヒントや対象の拡張は別件とする。
2. 畑・柵・種まき・部屋/厩・改築・家畜・フリーアクションの**代表的な合法/不正マトリクス**は `docs/m8-detail-test-matrix.json`（#208）で既存Rustテストと結び付け、`scripts/validate_m8_detail_matrix.py`が欠落・重複を拒否する。**網羅的な全合法詳細手の証明ではなく**、給餌・繁殖のプレビュー経路は別検証。
3. 家畜収容先、改善費用、給餌順、繁殖前配置換えなどの段階的ヒント拡充。ヒント強化は人間が入力できる合法詳細の集合を制限しない。
4. 公式ルールの全状態・全詳細の形式的証明。各モードで1,000試合完走してもこれに代わらない。

本書はコードを変更せず、現行実装の入力・検証・確定の責務境界のみを固定する。受け入れ条件と引き続き残る課題は[#109](https://github.com/cueikusuta/agricola-re-ai/issues/109)、本書の分割元は[#203](https://github.com/cueikusuta/agricola-re-ai/issues/203)。


## 5. M8代表テストマトリクス（#208）

`docs/m8-detail-test-matrix.json`は7分類の合法受理・不正拒否を**実在するRustの `#[test]` に各1件ずつ**対応付ける台帳。通常CIの`cargo test`で各テストが実走し、Script suitesの`tests/test_m8_detail_matrix.py`でテスト関数の欠落、カテゴリ不足、同一テストの重複利用、未知targetをfail closedに検出する。

```sh
python3 scripts/validate_m8_detail_matrix.py
```

マトリクスは「カテゴリごとの代表例が退行せず残る」ことを保証するものであり、候補が全合法行動を列挙できること、すべての複合手・終盤局面が正しいこと、フリーアクションの全操作や家畜/給餌の操作性が完成したことは証明しない。


## 6. #2651: `action_details` の describe / preview / commit 契約

#109 の残件設計（2026-11-09コメント）で示された3操作を、既存の検証・確定経路への薄い契約として固定する。新しい合法性判定は追加しない。

### 6.1 Rust API（`src/api.rs` の `Episode`）

| 操作 | API | 契約 |
|---|---|---|
| describe | `describe_action_details(player, space)` | アクティブな手番の席のみ。`detail_hints(space)` と（柵のみ）`fence_hints()`、構造的利用可否（`available_spaces`）、AI候補への包含（`legal_spaces`）、カテゴリ、次に尋ねるヒント欄名、`allow_non_simple_details: true`、`observation_version` を返す。読み取り専用であり、ヒントに無い詳細を不正にはしない |
| describe（フリー） | `describe_free_action_details(player)` | 発動窓（`current_action_window`）、この手番の使用回数と残り（上限 `MAX_FREE_ACTIONS_PER_TURN`）、自分の保有に基づく `free_action_hints`、エンジン列挙の `legal_anytime_actions` を返す。候補列挙であり、提出可能なフリー操作の閉集合ではない |
| preview | `preview_action_details(player, &Action)` / `preview_free_action_details(player, &FreeAction)` | クローン上で `apply` / `apply_free` を実行する読み取り専用検査。不正な行動は `Err` ではなく `legal: false` とエンジンエラーで報告し、`Err` は不正な席・終了済み・配置手番でない席（労働）に限る。元の `state_hash`・手番・ログ・時計は不変で、プレビューが確定を許可することはない |
| validate（フリー） | `validate_free(player, &FreeAction)` | `Game::validate_free` への `Episode` 委譲。`apply_free` と同一のトランザクション経路を通り、状態は不変 |
| commit | `commit_action_details(player, request_id, expected_observation_version, action)` / `commit_free_action_details(...)` | 最新状態でエンジンが再検証してから一度だけ適用する。同一 `request_id` + 同一行動の再送は前回の `ActionDetailCommitReceipt` を再利用し二重適用しない。同一IDで別行動、または古い `expected_observation_version` は状態不変で拒否する |

`observation_version` は `round{round}:active{active_player}:events{log.events.len()}` であり、**`state_hash` ではない**。`state_hash` は seed・RNG・秘匿カードを含むため信頼コーディネータ専用メタデータであり（`src/model.rs` の `state_hash` 参照）、describe / `PolicyInput` には含めない。`PolicyInput` の境界（公開観測＋自分の手札＋候補／構造スペースのみ）は変更していない。

### 6.2 HTTP API（`src/web.rs`、ループバック単一ユーザー）

| ルート | 既存ルートとの関係 | 入力 / 応答 |
|---|---|---|
| `POST /api/action_details/describe` | 新規。`web_view` のヒントをそのまま返すため画面表示と齟齬がない | `{"space": ...}` → カテゴリ・段階・`allow_non_simple_details`・構造的利用可否・AI候補包含・`hints`・`fence_hints`（柵のみ）・`free_action_hints`・給餌／繁殖ヒント・`work_revision`（兼 `observation_version`）。読み取り専用のため時計期限処理を進めない |
| `POST /api/action_details/preview` | `POST /api/preview` の別名（同一ハンドラ） | `{"kind":"work","space":...,"detail":...}` または `{"kind":"free","action":...}` → `{"legal": bool}` のみ。エンジンエラー・結果盤面・相手手札・乱数は返さない |
| `POST /api/action_details/commit` | `POST /api/play` / `POST /api/free` への振り分け（新規の適用経路は作らない） | `kind:"work"` は `play_with_match_clock_at`、`kind:"free"` は `free` をそのまま呼ぶ。成功時は従来通り `web_view` を返す |

ステータスは既存クライアント互換のため従来どおり確定（200、不正・不正JSONは400、時限労働の陳腐化は409）であり、#109 設計メモの 422 案は採用しない（同メモ自身が「正式命名は既存ルート確認後」としていた）。Web層には `request_id` ストアを持たない。時限対戦では `work_revision` 照合が陳腐化を409で止め、無制限対戦では再送はエンジン再検証で状態不変のまま失敗する（`action_details_describe_preview_commit_share_the_web_engine_path` で固定）。冪等な再送結果の再利用が必要なコーディネータは 6.1 の Rust API を使う。

### 6.3 段階ヒントと preview / commit の同一検証経路

- ヒントは `Game::detail_hints` / `fence_hints` / `hints::*` の読み取り専用クエリであり、合法集合の定義ではない。describe は画面と同じ `view()` 由来の値を返す。
- `Episode` の労働プレビューは `legal_action_api::dry_run_work_action`（クローン上 `Game::apply`）を通し、コミットは `Episode::step`（`apply_with_harvest_policy`）を通す。どちらも同じ `apply_with_plans_impl` コアであり、プレビューとコミットで判定が食い違うことはない。`Game::validate_action`（`apply_with_decisions`）は中断決定で止まる行動も受理するため、一段階コミット API のプレビューには使わない。中断を駆動する呼び出し側は従来通り Web の `stage_human_work`（プレビューと確定で同一関数をクローン上で実行し、プレビューは破棄する）を使う。
- フリーはプレビュー・`validate_free`・コミットすべて `apply_free` コアを通る。
- `src/legal_detail_api.rs` の `validate_detail_submission` は呼び出し側が供給した boolean（隣接充足など）に対する純粋ペイロード形状検証であり、エンジン権威ではない。`Game` 状態に対する確定判定には使ってはならない（モジュール冒頭にも明記）。

### 6.4 FreeAction の分離（型・権限・発動窓・回数）

| 観点 | 現行の証拠 |
|---|---|
| 型 | 人物配置は `Action { space, detail }`、フリーアクションは別型 `engine::FreeAction`（`src/engine/types.rs`）。`Episode` でも `step` と `apply_free` / `validate_free` / `preview_free_*` / `commit_free_*` が別口である |
| 権限 | `Episode` は終了済み・範囲外の席を拒否し、労働はアクティブ席に限定する。エンジンは保留決定中のフリー適用、窓が閉じた `CardAnytime`、カードの所持・頻度上限・効果種別を拒否する。Web の `stage_human_free` は人間席0固定かつ対戦中・ドラフト中・決定保留中であれば拒否する |
| 発動窓 | `Game::current_action_window` が `ActionWindow` を返し、`CardAnytime` はカード定義の `allowed_windows` と照合される。基本バリアントの一部は窓ではなく `execute_free` 内で数量・在庫等を検証するため、窓の報告は診断用であり、可否の正本は常に `validate_free` / preview である |
| 実行回数 | `MAX_FREE_ACTIONS_PER_TURN`（64）と `free_actions_this_turn` カウンタがエンジンで上限を強制し、`describe_free_action_details` が使用回数と残りを報告する。フリー適用は人物配置を消費しない |

### 6.5 タイマー付きプレビューの読み取り境界

時限ありの労働プレビューは、確定と同じ現在の `work_revision` を前提にする。既定の時間切れ処理で自動手が優先される状態では `legal: false` を返す。プレビュー自身は自動手を進めず、盤面・保存・時計履歴を変えない。期限処理は従来通り通常の状態取得や確定時に行う。describe / preview の HTTP ルートも `/api/action_details/*` を読み取り専用として扱い、期限処理を進めない。

## 7. #2651 の完了条件に対する証拠と除外範囲

| 完了条件 | 証拠 |
|---|---|
| (1) describe / preview / commit 契約の実装と文書化 | 第6節。Rust は `src/api.rs`、HTTP は `src/web.rs` の `/api/action_details/*`。新しい合法性ロジックは追加していない |
| (2) 7カテゴリ横断の合法／不正マトリクス（`SimpleDetails` が列挙しない合法詳細の正例を含む） | `docs/m8-detail-test-matrix.json` の7分類14テストを `python3 scripts/validate_m8_detail_matrix.py` が検証し、各テストは通常の `cargo test`（PR の CI）で実行される。`tests/m8_legal_detail_api.rs` が `SimpleDetails` 外の合法詳細の受理と、柵・畑・種まき・家畜の不正拒否（状態不変）を固定する。今回追加した `src/api.rs` / `src/web.rs` の単体テストは、既定候補が選ばない畑セルを describe → preview → commit まで通し、ヒント／プレビュー／確定の一致を固定する |
| (3) 段階ヒントと preview の同一エンジン検証経路 | 第6.3節。ヒントは読み取り専用クエリ、preview と commit は同一エンジンコアのクローン実行／トランザクション適用 |
| (4) FreeAction の分離 | 第6.4節 |

既に実装済みのため再実装しなかったもの: `Game::validate_action` / `validate_free`、`preview_harvest`、`legal_action_api` の dry-run、`POST /api/preview`、ヒント群、マトリクス台帳と検証スクリプト、`tests/m8_legal_detail_api.rs` / `tests/m8_validate_free.rs`。

除外するもの（別タスク）: Web 手動詳細UIの Playwright 完走、AI探索・評価の新規実装、詳細ヒントの追加列挙・画面操作性の拡張。非公開情報（他席の手札・内部 seed・未公開ラウンド順）は describe / preview / `PolicyInput` のいずれにも含めない。マトリクスは代表例の退行防止であり、全合法詳細の形式的証明ではない（第5節の留保をそのまま維持する）。

## 8. 参考OSSと採否

参考: [python-chess の公式 Board API](https://python-chess.readthedocs.io/en/latest/core.html)。同APIは合法手の列挙・判定 (`is_legal` / `legal_moves`) と盤面更新 (`push`) を分けており、本プロジェクトでも「非破壊の事前確認（preview）と確定（commit）を別操作とし、候補列挙を合法集合の定義にしない」点を採用した。一方で無検証の `push` は採用しない：確定時にも最新状態で同じエンジン検証を再実行し、失敗時は状態を一切変えない。Agricola には段階的詳細・中断決定・収穫時の一時停止があるため、チェスの手表記や単純な push/pop には寄せない。
