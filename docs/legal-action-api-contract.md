# M8-2 合法詳細行動 API 契約（Issue #109）

## 1. 設計原則: 合法性検証と探索候補生成の分離
- **エンジン合法性検証器（共通権威）**: 人間 UI（手動詳細入力）と AI（CPU 探索）は同一のエンジン検証経路（`Game::apply` / `Game::apply_free` および読み取り専用 dry-run API `src/legal_action_api.rs`）を使用する。
- **探索候補生成器（`SimpleDetails` / ポリシー層）**: AI の探索幅を絞るための有望候補列挙に限定し、合法手の定義には用いない。`SimpleDetails` が生成しない詳細手であっても、ルール上合法であればエンジンは受理する。

## 2. 段階的入力・検証フロー
1. **行動種別の選択**: ワークアクション（`Space`）またはフリーアクション（`FreeAction`）を選択。
2. **詳細パラメータの問い合わせ**: 既存のヒント API（`src/hints.rs`）および段階的選択肢により、配置先セル・播種作物・家畜移動先・カード ID 等を指定。
3. **読み取り専用 dry-run 検証（`src/legal_action_api.rs`）**:
   - `dry_run_free_action(&Game, player, &FreeAction) -> DryRunReport`
   - `dry_run_work_action(&Game, &Action) -> DryRunReport`
   - 元 `Game` を一切変更せず（`record_events = false` のクローン上で検証）、`LOG_VERSION=5` の `state_hash`・イベントログを不変に保つ。
4. **確定実行**: 検証を通過した詳細手を `Game::apply` / `Game::apply_free` に渡し、状態遷移とハッシュ連鎖を記録する。

## 3. 7 カテゴリ横断マトリクス（合法受理 / 不正拒否）
| カテゴリ (`ActionCategory`) | 主な対象アクション | 検証責務 |
|---|---|---|
| `Fences` | `Space::Fencing` / 柵配置 | 連続牧場・閉路・既存柵重複・木材コスト検証 |
| `Fields` | `Space::Farmland` / `Space::Cultivation` | 空マス・隣接制約・部屋/厩重複拒否 |
| `Sow` | `Space::GrainUtilization` | 空畑・種（穀物/野菜）保有数・カード畑制約検証 |
| `AnimalPlacement` | 家畜市場 / `RearrangeAnimals` | 牧場収容上限・異種混在禁止・ペット枠検証 |
| `RoomOrRenovation` | `FarmExpansion` / `HouseRedevelopment` | 隣接部屋・資材段階（木→レンガ→石）・コスト検証 |
| `Feeding` | 収穫給餌 / `ConvertCrop` / `CookAnimal` | 食料換算レート・保有数不足拒否・物乞いカード処理 |
| `FreeAction` | `FreeAction::*` | 任意タイミング制約・資源/家畜残数・非破壊 dry-run |

## 4. 観測隔離と互換性
- AI 観測 API へは未公開手札・内部 RNG シード・未公開ラウンド順を渡さない。
- `src/legal_action_api.rs` は `PublicState` / `PublicStateHashMaterialV5` を変更せず、既存セーブ・リプレイ・M1/M2/M7 ベンチマークと完全互換を保つ。

## 5. describe / preview / commit（Issue #2651）

`Episode`（`src/api.rs`）に段階契約を固定した: `describe_action_details` / `describe_free_action_details`（読み取り専用ヒント・窓・残回数）、`preview_action_details` / `preview_free_action_details` / `validate_free`（クローン上 `apply` / `apply_free` の読み取り専用検査）、`commit_action_details` / `commit_free_action_details`（`request_id` と `observation_version` を照合し、最新状態でエンジン再検証してから一度だけ適用。再送はレシート再利用）。HTTP 側は `POST /api/action_details/describe|preview|commit` で、既存の `/api/preview`・`/api/play`・`/api/free` と同一ハンドラに接続する。詳細は `docs/legal-detail-api.md` 第6〜8節。

なお `src/legal_detail_api.rs` の `validate_detail_submission` は呼び出し側供給値に対する純粋ペイロード形状検証であり、エンジン合法性の権威ではない。`Game` に対する確定判定には本節の dry-run / validate / commit 経路を使う。
