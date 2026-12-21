# 部屋建設反応語彙の配線（Issue #2694）

## 採否と出典

- **採否**: 採用。`src/room_renovation_events.rs`（#834、RoomConstructionEvent / collect_room_construction_triggers / apply_follow_up）が未配線のまま存在していたため、post-room-build の共通経路（`Game::dispatch_room_build_rewards` → `dispatch_room_construction_reactions`）から配線し、非 optional な反応を自動適用する。optional な follow-up は未決定ウィンドウが無いため自動適用せず、次段の decision-window で実装する。
- **著名OSSの同種機構**:
  - boardgame.io（https://github.com/boardgameio/boardgame.io）: ターン制ゲームの状態遷移を「move が状態をどう更新するか」という純粋関数に分離する設計。
  - bgb-engine（https://pypi.org/project/bgb-engine/）: AbstractGame/RulesPack/deck/flow/prompt/reaction/view のサービス分離と named handler registry・event dispatch。「反応」を個別ハンドラの登録で表し、発火点から clockwise に走査する。
  - 本リポジトリでは既に同種の駆動骨格（`src/other_player_reactions.rs` / `src/other_player_space_reaction_ops.rs` / `src/room_renovation_events.rs`）が同じ形（player ごとのルール台帳 → イベント発火時に依頼順に走査）で存在するため、外部OSSの機構をそのまま移植するのではなく、この骨格を配線するのを採用とする。
- **規則出典**: 部屋建設後の発火順は 2016年改訂版Lookout公式ルール（Issue #202 / 現行 15-stage モデル、docs/bga-card-effect-vocabulary.md の `after_room_construction` 行）に従う。他プレイヤーの発火は `EventAudience`（ActorOnly / OtherPlayersOnly / AnyPlayer）で限定し、actor から clockwise の seat 順で発火する。
- **使わないもの**: `src/room_and_renovation_triggers.rs`（#834 の別系譜、dispatch_room_build_triggers）は配線せず、本カードでは `room_renovation_events.rs` の系統を採用する。理由: 既に `dispatch.rs` / `pending_resume.rs` / `model.rs` から参照されている主系譜であるため。重複実装で両系統を維持するコストは採否しない。

## 実装内容

- 語彙定義: 既存 `RoomRenovationTriggerRule`（audience / frequency / material_filter / round_range / min_rooms_built / min_total_rooms / optional / follow_up）をそのまま使う（新規型は追加しない）。
- 配線: `src/card_events/dispatch.rs` に `dispatch_room_construction_reactions` を追加し、`src/engine/card_hooks.rs` の `Game::dispatch_room_build_rewards` から呼ぶ。全 post-room-build 経路（コミット・harvest 予演・free-action・pending resume）をこの1箇所に集約することで二重発火を防ぐ。
- 統合テスト: `src/room_construction_reactions_tests.rs`（E049 代表カード相当）— owner への食料1 gain、OtherPlayersOnly/AnyPlayer 境界、optional は適用しない、材質不一致・部屋0枚・PerRoomBuilt 倍率、いずれも `Game::dispatch_room_build_rewards` の直通経路で検証。
- 触らない範囲: 部屋建設判定経路（src/engine/construction.rs 等）・他カード定義は変更しない。ゲートは従来通り `card_set.enabled()` を要求する（E049 の既存経路と同じ）。
