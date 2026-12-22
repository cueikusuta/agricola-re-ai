# M11 ドラフト詳細設計（Issue #104、独立レビュー案）

初版: 2026-11-06。一次資料照合: 2026-11-08。対象: 2〜4人、職業と小進歩。基本設計・未決定事項を含む文書であり、末尾に実装済み機能・検証範囲を追記している。**受け渡し方向と初回スタートプレイヤーは2026-11-09に、残る慣行（7-7のフェーズ順、10-7同時のコミット方式と時間切れ、2・3人戦の採用、`ruleset_id`）は2026-12-18にプロジェクト仕様として決定済み**（§13）。

## 2026-11-09 ユーザー確定仕様（Issue #155 / 実装 #200）

- **両カード種別の受け渡しは右回り（時計回り）固定**。表示上の1P→2P→3P→4P→1Pは内部seat 0→1→2→3→0を指す。2人・3人も同一循環。左回り・職業と小進歩の逆方向指定は本プロジェクトのパス式ドラフトで拒否する。
- **ドラフト開始より前に初回スタートプレイヤーをランダムに選び、公開する**。抽選はドラフトseedから独立した乱数ストリームで公平に選び、同一seedなら再現する。ゲーム開始時の別のseedで再抽選しない。初期食料、手番、初期ログ、保存・再演に同じ席を引き継ぐ。
- **右回りはユーザー指定のプロジェクトルール**。公式Appendixの7-7左パス紹介例とは異なる。7-7の職業/小進歩のフェーズ順や10-7の同時ピック/時間切れなどは引き続き#155の未決定事項で、右回りの確定を理由に推測固定しない。（これらの項目は2026-12-18に決定。§13参照。）
- `DraftState` schema v2で従来v1の方向意味の保存データを無言で再解釈しない。ゲームセーブではドラフトで決めた`start_player`を`GameLog.initial_start_player_override`で復元する。**ドラフト由来のブラウザセーブ自体は観測履歴未保存のため引き続き拒否**（PR #195）。ここでの保存・再演とはエンジン層の検証を意味する。（2026-12-21追補: 観測履歴ごと保存可能になった。§14を参照）

## 1. 典拠と分類

- **基本ルールと公式付録を区別**: 通常のゲーム開始は職業7枚・小進歩7枚の配布（[Lookout Revised Rules p.11](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf)）。一方、出版社による[2016 Appendix §7「Variants」pp.8–9](https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=8) は、普及した**選択的な変則ルールの例**として、①play-agricola.com方式の「職業7枚を各1枚取って左回し→同じ操作を小進歩にも行う7-7」、②Agricola app方式の「職業1＋小進歩1を同時に選び、残りを左回し」、③10枚から7枚を選ぶ非パス方式を紹介している。これらは基本ルールの唯一の必須手順ではない。
- **採用判断が必要な方式**: 公式付録記載の7-7左回し方式・app同時ピック方式のどちらを採用するか、10-7の**パス式ドラフト（公式付録には具体手順の記載なし）**、独自の逆回し・左右非対称、タイムアウト処理、2〜4人戦の例外。変則ルールの紹介は既定採用の強制ではない。名称だけから推測せず、採用時は `ruleset_id` と各パラメータを表示する（#155）。
- **プロジェクト固有の提案**: 以下の確定的な状態機械、観測履歴、API、検証ゲート。これらは実装設計案であり、外部の公式手順とは主張しない。

## 2. モード定義

| mode_id | 配布（各人） | 選択 | 受け渡し | 最終手札（各人） |
|---|---|---|---|---|
| `deal_7` | 職業7 + 小進歩7 | なし | なし | 7 + 7 |
| `draft_7_7` | 職業7 + 小進歩7 | 各種別7ラウンド、各回1枚 | 各ラウンド末、未選択の束を隣へ | 7 + 7 |
| `draft_10_7_simultaneous` | 職業10 + 小進歩10 | 各ラウンド**両種別を同時に**各1枚、7ラウンド | 両種別の束をそれぞれ規定方向に回す。**全員の選択確定後**一括移送 | 7 + 7（各束3枚破棄） |
| `choose_10_7` | 職業10 + 小進歩10 | 自分の候補から種別ごとに7枚を選ぶ | なし | 7 + 7（各3枚破棄） |

全モードで開始時のカード抽選は「配布対象の候補プールから、同一カードは全プレイヤーで一度しか配らない」。配布要求数は `7*N` または `10*N` を職業/小進歩**別々**に検証する。複合種別カードは公式照合・専用制約が整うまで抽選対象から除外。4人10-7は各種別40枚の**4人適格・効果検証済み**カードを最低要件とする（Issue #105、#115）。

## 3. ドラフト手順と画面状態

- `setup` → `dealing` → `drafting`/`choosing` → `finalize` → `playing`。
- `draft_7_7`: `phase=occupation` の7回選択完了後、`phase=minor` の7回。職業→小進歩の順次は**2026-12-18に採用決定（#155、§13）**。パス方向はプロジェクト採用の右回りで、公式Appendix p.8の左回し紹介例とは異なる。逆順・同時進行を許す場合は別 `ruleset_id` とし、同一モード内で無言変更しない。公式付録のapp方式（職業＋小進歩を各ピックで同時選択）とも混同しない。
- `draft_10_7_simultaneous`: `phase=both`、7ピック。プレイヤーは各ピックで職業1＋小進歩1をまとめて送る。束が移動するのは全プレイヤーのコミットが揃った後だけ。未入力・重複コミットはエラー。時間切れの席はホストがタイムアウト記録付きで `commit_timeout_pick` を呼び、エンジンが固定seed由来の乱数で合法ピックを補う（2026-12-18決定、§13）。AIの10秒制限は**職業・小進歩を選ぶ一回のピック単位**。
- `choose_10_7`: 各人が自分の職業10中7、小進歩10中7を一括選択。選択順には戦略的効果なし。すべて確定してからゲームへ。3枚ずつの未選択カードは `discarded_private` として内部管理し、公開しない。
- `packet_id` と `owner_seat` を区別し、各ラウンドでパケットが席順方向に1席移動する。 `direction_occupation`、`direction_minor` はプロジェクト採用値の **right/right** に固定。2人戦でも明示記録。旧 left/right・left/left はドラフトschema v1の履歴であり、v2の既定として使わない。公式Appendix p.8の紹介例は left/left で、本プロジェクトの採用ルールとは異なる。
- パス方向と初回スタートプレイヤーは2026-11-09に、フェーズ順（7-7は職業→小進歩の順次）、10-7同時の全員同時コミットと時間切れのランダム合法ピック補完、2人戦・3人戦の同一循環採用、`ruleset_id`（`draft-10-7-clockwise`、旧ID `issue-155-4p-10-7-v1` は読み取り互換）は2026-12-18に確定（§13）。確定値は `DraftRuleset::default()` として組み込まれ、明示入力がなくてもドラフトを開始できる。カスタム慣行は `DraftRuleset::explicit` で明示する。

### 数量・保存不変条件
- 選択済み手札 + 未選択パケット + 未配布 + 破棄 = 開始時カード集合。カードID重複0。
- `draft_7_7`: 各種別の各ラウンドで束サイズは7,6,…,1。7ラウンド後、各人選択済み7、残束0。
- `draft_10_7_simultaneous`: 束サイズは10,9,…,4。7ラウンド後、各人7枚＋残束3枚、全パケット残束を破棄領域へ。
- `choose_10_7`: 初期10→選択7/破棄3。
- カード効果はゲーム中の公開済みカード以外は発動しない。選択中のピックから対戦処理を開始できない。

## 4. 観測モデルと非公開情報

権威状態 `DraftState`（非公開）と `DraftObservation{viewer, ruleset_id, phase, round, offered_ids, own_picked_ids, own_observation_history, public_picks, hand_counts, remaining_to_pick, request_token}` を**別型**にする。 `DraftObservation` は観測者が正当に知ったカードと公開枚数のみを含み、内部seed・デッキ順・他人の候補束の全容・他人の最終手札をシリアライズしない。

- `own_observation_history` は時系列の `SeenPacket{round,kind,ids,source_packet_id}`、`OwnPick{round,kind,id}`、`PassedPacket{round,kind,ids}`、`PublicReveal{event_id,player,id}` を保持（プレイヤーごとにイベント投影）。
- 一度見たが既に手元にないカードも履歴に残る。**自分が以前見た束から相手が取ったカードは、今の手札の直接情報として出さず**、AIが観測履歴と合法なルールから推論する。
- 公開イベントのみ全員へ。相手の隠し手札、現在のパケット実体、未公開のラウンド順、内部seedはAI用構造体・UI応答・探索用の観測に含まれない。
- 将来の多人数Webでは `viewer` をHTTPクエリで自由指定させない。**サーバ側の認証/セッションで観測者を決定**する。現行 `src/web.rs` はローカル単一人間向けで `hand[0]` と `seed` を返すため、現行状態JSONをそのままAI/マルチユーザ公開APIへ流用しない。
- AIシミュレーションの隠れ状態サンプルは、公開情報・自分の履歴に整合する候補集合からのみ生成。正解の内部デッキ/相手手札/seedを参照するAPIを持たせない。

## 5. 保存・再演・監査

`DraftState` に `schema_version`, `ruleset_id`, `private_seed_or_rng_state`（権威サーバー状態にのみ保存しAI/他人への観測では絶対に出さない）, `seed_commitment`（公開が許された場合のみ）, `deck_version`, `engine_sha`, `player_count`, `round`, `phase`, `packets`, `picked`, `discarded_private`, `commitments`, `event_index` を保持。既存セーブと区別したバージョン化。ゲーム実行ログには各選択イベントを決定的に記録し、ハッシュは**秘匿を保ったサーバ側の完全ログ**と、必要なら公開観測ログを別々に算出する。

復元直後・イベント再演後に不変条件、最終配布、各人の観測履歴、公開情報、再演ハッシュが一致。未入力のコミットも保存するが他人へ明かさない。再接続とサーバプロセス再起動からの復元は**別試験**。

## 6. API契約案（正式エンドポイント名は既存web API整合確認後）

| 操作 | 入力 | 出力 | 不正時 |
|---|---|---|---|
| `create_draft` | mode, ruleset_id, player_count, eligible_deck_version, seed（信頼されたサーバのみ） | draft_id, phase, public status | 422: 未確定ルール/人数/枚数不足 |
| `observe_draft` | セッション認証（viewer はサーバ決定） | `DraftObservation` のみ | 403: 権限外 |
| `commit_pick` | draft_id, request_token, phase, round, selected card ID（同時なら職業＋小進歩） | accepted, next observation, event index | 409: 古いターン、422: 候補外/種別/重複/枚数違い |
| `confirm_choice_10_7` | 各種別7 IDs, request_token | accepted | 422: 重複/配布外/枚数不足 |
| `resume_draft` | 保存ID, session | 観測者ごとの投影 | ハッシュ・版の不一致は拒否 |

`request_token` は一度きり/冪等キーを併用し、通信再送による二重ピックを防止。失敗時は原子性を維持して状態・履歴・ハッシュを変えない。結果が揃った時にのみターンを進める。AIの合法候補は `offered_ids` から生成し、サーバで最終チェックする。

## 7. テスト・UI受入

1. 人数2/3/4 × 4モード × 職業/小進歩の各枚数、不足・重複・人数不適合・複合種別除外。
2. 全ラウンドのパケット所有者と**右回り**通過、2人時の折返し、3人時の循環、左右非対称の拒否と固定seedの初回スタートプレイヤー再現を確認。
3. 全員コミット前にパケットを移送しない、同一要求の再送・古いトークン・他人のカード指定を拒否。
4. 同一seed・版・全選択列で完全再現。選択途中の保存/復帰・プロセス再起動・ハッシュ同一。
5. **非干渉テスト**: 観測者に見えていない他人の手札/内部seedだけが異なる2状態で、観測APIの出力が同じであること。隠しイベントを別APIに誤って入れない。
6. UI Playwright：日本語カード名と自作概要、選択数、残り枚数、パス先表示、別プレイヤー視点の秘匿、通信再送、途中再開、全ピック→ゲーム開始。APIテストと別ゲート。
7. AI：同じ観測だけで合法ピック、同条件で固定seed再現、全4モードで14ラウンド完走（M10検証済みプールが揃ってから）。1ピック10秒を実測、合法候補へフォールバック。

## 8. 未確定・依存

- [x] ユーザー指定の右回り（時計回り）とドラフト前の初回スタートプレイヤー抽選を確定（#155、実装#200）。
- [x] 7-7のフェーズ順、10-7同時の同時コミット/タイムアウト、2人戦・3人戦の人数別例外なし採用、`ruleset_id` を#155で決定（2026-12-18、§13）。公式付録の左回し紹介例は採用しない（右回り固定）。
- [ ] #115のカード人数適格・出典整備、#105の実効40+40および目標80+80。
- [ ] M8-2 #109の合法詳細行動APIとM9 UI。現行webのstate JSONとは新型契約で分離。
- [ ] 4人戦での多人数プレイヤー認証は現在の単一人間Webモデルに存在しない。AI観測の秘匿と、人間間の通信上の秘匿を混同しない。

**変更スコープ**: 本文書のみ。ルールエンジン・他AIのM8/M9 PRには変更しない。

## 9. 実装状況（2026-11-07、Task A / #104）

- `src/draft.rs` に `DraftCardInfo`、`DraftObservation::catalog`、`observe_with_catalog` を追加。カタログは `Observation::card_definitions` と同じ公開語彙のみで、未実装の効果を推測してはならない。
- `src/draft_game.rs` が確定ドラフトとゲームを接続する唯一の入口。`hands_from_completed_draft` と `start_game_from_draft` は未完了ドラフト・不明カード・人数不一致を拒否し、`Game::with_cards_and_hands` が通常のランダム再配布を回避する。
- `GameLog.initial_hands` に初期手札を保存し、`Game::replay_with_setup` と `load_json` が同じ初期状態を再構築する。`Game::with_cards` の通常配布は従来どおり（`initial_hands = None`）。
- 本番プールは `verified_basic`（現状は2人・通常7枚/7-7のみ。10-7は枚数不足で拒否）。統合検証は `test_fixture`。フィクスチャID `FIX-*` は `verified_*` に登録しない。
- ブラウザは `POST /api/draft/start-game` でドラフト完了後にゲームを開始し、観測履歴はセッションに保持する。相手の最終手札は開始後も `DraftObservation` に出さない。
- ドラフトAIは `src/draft_ai.rs` の Random / CardValue / Synergy の3種。すべて `DraftObservation` のみを入力とし、公開カタログ（宣言点数・宣言費用・実装済み効果タグ）だけを評価に使う。カタログ欠落時は合法手へフォールバックする。固定seed・座席交代の比較は `compare_draft_ais`。公式照合済みプールが不足するため、**実戦の強さは未評価**（機能検証のみ）。
## 10. ブラウザE2Eで確認した範囲（2026-11-08、Issue #104・#155）

`tests/e2e/draft-verified.test.cjs`（`npm run test:e2e` に含まれ、`web-e2e.yml` で実行）は、
描画済みのボタンとフォームだけで操作する。`state.draft` は局面判定と「サーバが何を返したか」の観察にのみ使い、
`fetch` による直接操作は行わない。

- **実装済みプールの7-7**：明示設定（職業left・小進歩right・職業先行・2人）で開始し、14回のピックをUIで完了、
  自分の最終手札7+7を確認、`この手札でゲーム開始` から通常のゲームに入り、手札がドラフト結果と一致し、
  相手手札が非公開のまま盤面操作できることを確認する。
- **供給不足の明示拒否**：`verified_basic` で10-7同時ドラフト（職業20枚必要）と4人ドラフトは拒否され、
  理由（`occupation pool has 14 cards but ... needs 20` / `two players only`）が画面に出て、
  実行中セッションの観測内容が変化しないことを確認する。
- **明示設定の可視化**：`draft_json` に `player_count`・`direction_occupation`・`direction_minor`・
  `occupation_phase_first` を公開パラメータとして追加し、画面の状態行に「人数／受渡方向／順序／ルールセットID」を表示する。
  方向・フェーズ順は未確定の対戦慣行（#155）であり、**既定値を推測せず、選んだ値をそのまま表示する**だけにした。
- **途中保存・復帰**：4ラウンド分ピックした後 `page.reload()` し、`phase`・`round`・`active_kind`・
  `own_picked`・提示札・`history`・`hand_counts`・`request_token` が完全一致することを確認。
  その後ピックを再開して完了できることまで確認する（サーバープロセス再起動をまたぐ復元は別試験のまま）。
- **観測履歴**：`#draftHistoryEntries` に「見た束」「自分の選択」「渡した束」が出ること、
  非公開情報のキー（`seed` / `packets` / `discarded_private` / `final_hands` など）が
  ブラウザ向け観測JSONに存在しないことをキー集合で確認する。
- **ドラフトAI 3種**：`random` / `card_value` / `synergy` を選択でき、`state.draft.ai` と画面表示に反映されること、
  通常配布（`deal_7`）で各AIが7+7を確定できることを確認する。

**未確認のまま残す**：フェーズ順等の採用細目（#155）、4人・10-7に必要な公式照合済みカード40+40（#105/#115）、
ドラフトAIの実戦強さ（公式照合済みプール不足）、サーバープロセス再起動からの復元、複数人間セッションの認証。


## 11. #200実装時の注意（2026-11-09）

- 10節の旧E2E条件「職業left・小進歩right」は**2026-11-08時点の履歴**であり、新しいルールの受け入れ記録ではない。最新E2Eはright/rightを要求し、ドラフト前に公開された初回プレイヤーがゲーム開始の`public.start_player`と一致することを検証する。
- 旧API/構造体の`Direction::Right`が減算方向だった問題を修正し、今後は席番号が増える順序を時計回りとする。意味を変更したため、過去のv1ドラフト状態との機械的互換は保証しない。
- 新ルールの試験はテスト用フィクスチャを使用可能。ただし4人の正式カードプール40+40は#105/#115が完了するまで受け入れ済みとしない。

## 12. #676: 検証済み2人用プールでの対戦比較

`paired_eval --cards verified --draft 10_7` は、ゲーム中の方策だけを比較する。両席のドラフト方策は `card_value` に固定する。1シードにつき1回、開始前に先手を決め、職業10枚と小進歩10枚を各席に配る。各巡で両方を1枚ずつ選び、全員の確定後に右回りで渡す。7巡で各席が7+7枚を確保し、両方の残り3枚ずつは非公開で除外する。同じ手札・先手の初期局面から、候補と基準をそれぞれ両席で測る。通常配布のまま比較する場合は `--draft` を省略する。

```sh
mkdir -p target/paired-107/shard-0
cargo run --locked --bin paired_eval -- \
  --players 2 --cards verified --draft 10_7 --draft-pick-budget-ms 10000 \
  --seed-start 778 --block-start 0 --blocks 1 --candidate greedy --baseline random \
  --opponent random --additional-action-space false --output target/paired-107/shard-0/matches.jsonl
python3 scripts/paired_eval_stats.py --root target/paired-107 --players 2 \
  --cards verified_basic_2p --draft 10_7 --seed-start 778 --blocks 1 \
  --candidate greedy --baseline random --opponent random --output target/paired-107/report.json
```

- `--draft-pick-budget-ms` は1席の1巡分（職業＋小進歩）の選択期限。既定10,000ms、1〜60,000ms。対戦中の `--decision-budget-ms` とは別。選択が返った時点で期限を超えていた場合、返答を破棄し、本人の各提示束からIDの辞書順最小の1枚ずつを選ぶ。処理の強制中断や実時間上限を保証するものではない。
- `draft_timeouts` は席・巡・期限のみを記録する。再演時は時計を参照せず、同じ提示束から代行選択を復元する。集計では同一ブロックの両陣営・両席でドラフト記録と初期局面ハッシュの一致を求め、時間切れをブロックごとに一度だけ数える。通常配布や異なる期限の結果とは混ぜない。
- [Lookout 2016 基本ルール p.3](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=3) の人数適格・初期手札・先手と食料に従う。[公式付録 pp.8–9](https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=8) の変則例と、[プロジェクト決定 #155](rule-decisions.md) の同時ドラフトを区別する。右回りと期限超過時の代行はプロジェクトの仕様で、採用方針（canonical rulesetではランダム合法ピック）は2026-12-18に決定（§13）。paired_evalの辞書順代行は本比較ツール固有の挙動のまま。4人戦の正式な強さの計測や非パス式の10枚中7枚選択は対象外。

## 13. 2026-12-18 ドラフト慣行の決定（Issue #155）と既定値反映（Issue #2063）

#155の未決定4点が2026-12-18に本人決定され、`DraftRuleset` の既定値へ反映された（コード本体はPR #2176、エンジン層の既定値化と記録は#2063分割1/2、ドラフト開始時の適用配線は#2063分割2/2・Issue #2173）。パス方向（職業・小進歩とも右回り）と初回スタートプレイヤー（ドラフト前ランダム抽選）は2026-11-09決定を継続する。

| 項目 | 確定値 | 根拠 |
|---|---|---|
| 7-7のフェーズ順 | 職業→小進歩の順次 | 2026-12-18 人間決定（#155決定記録コメント） |
| 10-7同時 | 全員同時コミット。時間切れは未選択のプレイヤーをランダムな合法ピックで補う | 同上 |
| 2人戦・3人戦 | 同じ循環ルールで採用し、人数別の例外は作らない | 同上 |
| `ruleset_id` | 採用ルールが読める名前 `draft-10-7-clockwise`。旧ID `issue-155-4p-10-7-v1` は読み取り互換を保つ | 同上 |

実装上の対応:

- `DraftRuleset::default()` が上記の確定値（右回り・右回り・職業先行・`draft-10-7-clockwise`）を返す。方向やフェーズ順を明示しなくてもドラフトを開始でき、#104残件の「明示入力がない場合の開始拒否」をエンジン層で解消した。カスタム慣行は引き続き `DraftRuleset::explicit` で明示する。
- ドラフト開始の適用配線（#2063分割2/2、Issue #2173）: `draft_game::draft_setup_from_card_set` がカードセットから `DraftRuleset::default()` を用いた開始準備済み `DraftSetup` を構築する。方向・フェーズ順の明示入力がなくても検証込みでドラフトを開始でき、供給不足・人数範囲外・空ラベルは構築時に拒否する。7-7の既定値での開始から実ゲーム移行と再演は `tests/m11_draft_game.rs` と `tests/m11_draft_observation.rs` で確認する。
- 時間切れ補完は canonical ruleset ではドラフトseed由来の乱数で各席の提示束から1枚ずつ選び、記録されたアクションだけで完全再演できる。旧ID・独自 `ruleset_id` の保存データは従来の辞書順フォールバックを維持し、過去の再演結果を変えない。
- ブラウザUIは職業先行チェックボックスを既定ON、受渡方向セレクトは右回りのみで、確定値を既定表示する。Web API（`/api/draft/new`）が `draft_7_7` の `occupation_phase_first` 明示を要求する契約は#104の「設定として明示」仕様に基づく現行のままで、この文書の範囲では変更しない。
## 14. 2026-12-21 ドラフト由来対局の保存・観測履歴復元（Issue #2639）

ドラフトで開始した対局をブラウザ保存（`/api/save`）できるようになり、復元後も観測履歴（`history`）が保存前と一致し、再演ハッシュが一致する。

実装（`src/web.rs`）:

- 保存エンベロープに `draft` サイドカー（`setup` / `state` / `pool_kind` / `draft_ai` / `card_set`）を同梱する。中身はエンジンの Game セーブと同じく本人だけが持つ非公開ファイルであり、公開APIには出さない。
- 復元は fail-closed。カードセット→`DraftState::from_json_verified`（構造不変条件）→ 完了済み検証 → setup との整合（mode / player_count / seed / deck_version / ruleset）→ 人数・`initial_start_player_override`・ドラフト最終手札と Game の初期手札の一致、をすべて検証し、どれか1つでも崩れていれば復元全体を拒否して実行中の対戦を無変更に保つ。
- 観測用カタログはファイル内の値を信用せず `card_set` から再構築する（改竄した catalog で偽カードを注入できない）。
- 復元後の `draft_view()` は保存前と JSON 完全一致し、内部 seed・他席の手札・`packets` / `commitments` / `discarded` などの非公開キーを一切含まない。相手の最終手札も観測には出ない。
- 未完了ドラフトの保存は引き続き拒否（完了前のチェックポイントは従来どおり `AGRICOLA_WEB_DRAFT_CHECKPOINT_DIR` のプライベートストア経由、`src/web/draft_save.rs`）。ドラフト完了後・ゲーム開始前も保存不可（ゲームの初期手札と突き合わせる対象がないため）。
- 再演ハッシュは `Game::load_json` の再演検証（イベント列の再適用と state_hash 照合）に加え、E2Eテストで `replay_with_setup_and_start_player` の結果と復元後 state_hash の一致を直接検証する。

現行 main で実装済みだった部分（今回の変更対象外・証拠）:

- エンジン層のドラフト由来ゲームの保存/復元: `Game::save_json` / `load_json` は `initial_hands` と `initial_start_player_override` を往復し、`tests/m11_draft_game.rs::draft_seeded_game_saves_loads_and_replays_by_hash` が save→load→replay のハッシュ一致を既に検証済み。
- サーバ側の未完了ドラフトの任意チェックポイント: `src/draft/checkpoint.rs` + `src/web/draft_save.rs`（形式 `agricola-private-web-draft`、内容ハッシュ付き、Linux 限定のプライベートディレクトリ）。
- エンジンから見た観測履歴の座席別再構成: `src/draft_save_restore_ops.rs::DraftSaveEnvelope::reconstruct_seat_observation_history`（サーバ内部用の参照実装。Web 復元経路には未接続）。
- ブラウザ保存拒否の旧挙動（PR #195）: 「ドラフト由来の対戦は履歴を復元できないため保存できません」と拒否していた。本節の変更でこの制約は解消され、完了済みドラフト由来ゲームは保存可能になった。

著名OSSの同種機構の調査（取り入れた点／取り入れなかった点）:

- boardgame.io（https://boardgame.io/documentation/secret-state.html 、ソース: https://github.com/boardgameio/boardgame.io）: 権威状態はサーバ側に保持し、`playerView({ G, ctx, playerID })` で観測者ごとに秘匿情報を除去した投影だけを返す方式。本実装も同型（`DraftObservation` / `draft_view` がビュアー投影、保存ファイルは権威状態を含む所有者専用ファイル）であり、投影側を保存形式にしない方針を採用した。boardgame.io 本体の導入は見送り: 既存エンジン（`Game` / イベントログ再演）と二重管理になり、依存も増えるため。案内にある「`secret` キーや他プレイヤーの `players` エントリを除去する規約」的な場当たり除去ではなく、本プロジェクトでは構造体分離（`DraftState` vs `DraftObservation`）で強制している。
- Lichess（https://database.lichess.org/ 、https://github.com/lichess-org/lila）: 棋譜（初期配置＋着手列）から完全再演できるため、配布・保存・検証のすべてを「初期状態＋操作列」の再演で担保する。本実装も `load_json` の再演検証と E2E での `replay_with_setup_and_start_player` 一致確認を採用。一方で PGN のような公開テキスト棋譜形式は採用しない: 本エンジンの保存はバージョン管理付き JSON＋ハッシュ照合のほうが強く、公開配布を前提にしない。
- OpenSpiel（https://openspiel.readthedocs.io/ 、https://github.com/google-deepmind/open_spiel）: 状態（state）と情報状態（information state）を別物として扱い、非公開情報を観測に含めない設計を強制する。本実装の `DraftState`（権威・非公開）と `DraftObservation`（投影・公開）の分離はこの考え方に沿う。一方、CFR 用の information-set サンプリング基盤は本件のスコープ外のため採用しない。
- Vassal Engine（https://www.vassalengine.org/）: セーブファイルに非公開情報を含む完全な対局状態を保存し、ファイルの秘匿性に委ねる方式。本実装も「保存ファイルは本人専用」を前提にする点は同じだが、それだけに頼らず、復元時の再検証（ハンド一致・ハッシュ一致）と観測APIの非漏洩を併用する。Vassal 方式そのものの模倣（検証なしの生読み込み）は採用しない。

E2Eテスト: `src/web.rs` の `a_draft_game_save_restores_observation_history_and_replays` が、ドラフト完走→ゲーム開始→数手指した後の保存→新規セッションへの復元→観測履歴の一致・非公開キー非含有・相手手札の非露出・再演ハッシュ一致・サイドカー改竄時の拒否、を検証する。`a_draft_in_progress_still_cannot_be_saved` が未完了ドラフトの保存拒否を検証する。検証は CI（`cargo test` 相当）に委ね、ローカルでは fmt とスクリプト検証のみ実施。
