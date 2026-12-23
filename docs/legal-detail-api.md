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


## 6. #2651: タイマー付きプレビューの読み取り境界

時限ありの労働プレビューは、確定と同じ現在の `work_revision` を前提にする。既定の時間切れ処理で自動手が優先される状態では `legal: false` を返す。プレビュー自身は自動手を進めず、盤面・保存・時計履歴を変えない。期限処理は従来通り通常の状態取得や確定時に行う。

参考: [python-chess の公式 Board API](https://python-chess.readthedocs.io/en/latest/core.html) は検証と盤面変更の責務を分ける。本プロジェクトも非破壊確認と確定を別操作とするが、`Board.push` のような無検証適用は採用しない。人間が候補集合にない合法な詳細を指定できることと、常に同じエンジンで確定を再検証することを両立させる。
