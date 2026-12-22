# C094 厩掃除人 — PR #2153 切り分け監査

日付: 2026-12-21  
対象: PR #2153 の C094 のみ。元 PR の HEAD は `d9b71fba74d981689c7f4b2b81f259b6f7672832`、監査対象の main は `90e75db918475fce1eeb2964cb200dd379d03a5e`。

## 結論

- main には仕様 JSON と契約ケースがあるが、C094 の Rust カード定義・実行経路はない。実装状況は `not_started` のままとする。
- 仕様は印刷本文の要点（任意の時点、人物なしの厩建設、厩ごとに木材1と食料1）と整合する。発動窓の細かい境界は仕様でも未確定で、独自に確定しない。
- 元 PR のカード定義は費用と人物不要の要点を表すが、他カードを含む共通基盤に依存する。現行エンジンへ正確に接続する基盤は1カードの切り分け範囲を超えるため、移植しない。必要な作業は Issue [#2706](https://github.com/cueikusuta/agricola-re-ai/issues/2706) に記録した。
- この PR は監査記録のみで、実装済みとは扱わない。`.github/workflows/`、`Cargo.toml`、`tests/` は変更しない。

## 着手前確認

PR #2153 に REST API で `atelier:external` を付与した。開いている PR の本文に `Part of #2153` と C094 の両方を含む切り分け PR はなかった。PR #2153 に `atelier:in-progress` はなく、直近の Hermes 実行は失敗・終了済み。GitHub Actions に Hermes と判別できる実行中ワークフローもなかった。終了済み実行と `atelier:external` は停止理由にしない。ラベルは解除しない。

compare API `main...arena/1ed976ca-agricola-re-ai` は `diverged`、ahead 37、behind 174、merge base `51a08d541cc194b7f3478a525e84d53a740a7932`。`pulls/2153/files` をページングし、対象ファイル単位の patch を確認した。全体 diff は取得していない。

## 本文・仕様・実装の比較

印刷本文は `data/bga-card-base-ledger.csv` の C094 行、構造化仕様は `data/bga-card-specs/C094.json`、契約ケースは `data/bga-card-tests/C094.json` を参照した。以下は本文の要約であり原文の複製ではない。物理カードと公式ルールの原本は本環境では直接確認していない。仕様 JSON の参照先は BGA Wiki（第三者資料）で、公式資料ではない。

| 項目 | 印刷本文・仕様 | main / 元 PR の確認 |
| --- | --- | --- |
| 職業 | プレイ後は場に残る。印刷点0、カード固有コストなし | main の仕様と元 PR の `CardDefinition` は一致。通常の職業アクション自体の費用は別途適用される。 |
| 時点・回数 | いつでも任意に、繰り返し使用 | 仕様は `anytime` / `unlimited`。他人の手番・収穫・未解決選択の中断境界は未解決。main の `Game::current_action_window` は手番プレイヤーで pending がない場合のみ。元 PR の `ActionWindow::Anytime` も pending 中は閉じるため、その制限を本文の確定解釈とは扱えない。 |
| 対象・人物 | 人物を配置せず通常の厩建設を行う | 仕様は空きまたは牧場の合法な区画と在庫上限を記述。元 PR は建設先のリストを受け付ける。main の `stable_site_available` 等との一貫性と、建設に連動する効果は実行時に要検証。 |
| 費用 | この方法で建てる厩1軒につき木材1と食料1 | 仕様・元 PR の定義とも各1。複数軒では軒数分を支払う。main に C094 の能力はない。 |

`review.status` は `needs_resolution` のまま。仕様の `unresolved_fields` は時点の境界、直接呼び出しの原子性、エンジン基盤の不足を記録する。公式一次資料による時点境界の解決を要する。

## ファイル単位の調査

- `src/cards/v05_v10_turn_flow.rs`（元 PR の追加）: C094 の職業を `AnytimeFreeAction` / `BuildStablesWithoutPerson`、木材1・食料1で定義する。共通の新しい `CardEffect` と `turn_flow` に依存する。
- `src/turn_flow.rs`（元 PR の追加）: 共通の受付窓と複数カードの操作を実装。`execute_card_free_action` は各厩の食料を払ってから建てるため、公開関数を直接呼ぶと途中失敗で支払い・先行建設が残りうる。元 PR の `apply_free` のクローン経由とは区別する（Issue #714）。
- `tests/v05_v10_turn_flow_foundation.rs`（元 PR の追加、保護対象）: 家族配置後・他プレイヤーの手番で2軒建設し、資源不足を拒否する例がある。pending・収穫時の境界と直接関数の途中失敗はこの例では証明されない。
- `data/bga-card-specs/C094.json`（元 PR の変更）: `implementation_status` の `tested` 化のみ。未解決事項は残存しており、実行基盤を移植しない本 PR では変更しない。
- main の `src/engine/anytime.rs`: 共通の `CardAnytime` 選択・実行窓はあるが C094 の厩建設アクションはない。`src/turn_flow_ops.rs` の `grant_action` もそれ自体は C094 の実行経路ではない。
- `data/bga-card-tests/C094.json`: 1軒、2軒、人物不要、資源不足の4契約ケース。実行テストの成功を示すものではない。

## 検証と追跡

`python scripts/card_spec_diff.py C094` で台帳と仕様を照合した。表示された差は台帳 `inventory_only` と仕様 `needs_resolution` のレビュー状態であり、本文上の費用・条件の相違ではない。`rg` で main に C094 の Rust 定義がないことを確認した。Rust ツールチェーンの導入・ローカル Cargo 実行は行わず、PR の GitHub Actions に委ねる。

必要な窓の設計、合法性・建設イベントとの統合、原子性、実行経路の回帰テストは [#2706](https://github.com/cueikusuta/agricola-re-ai/issues/2706) で追跡する。関連する過去のレビューは #714、任意時点の受付窓に関する先行 Issue は #2631（いずれもクローズ済み）。
