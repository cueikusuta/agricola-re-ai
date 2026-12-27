# D013 こて — PR #3141 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-24
対象: PR #3141 `codex/631-animal-validation`（HEAD `fa03ebb21fa868b3bedcaf608b91e39b3dd94d7b`、
ベース `ecd4b2020855a95159be9c7c001e9dbfb085db6e`、変更46ファイル）からの
カード **D013 こて (Trowel)** の切り分け。着手時点の `main` は
`87400bef3a87497521e2a91b63204d0cc4975a4e`。compare API では
`main...codex/631-animal-validation` は `diverged`（ahead 9 / behind 43）。

## 結論

- 現在の `main` は D013 を印刷本文どおりに実装済みであり、発動条件・対象範囲・コストの
  食い違いは **0 件**。定義コードの修正は不要でした。
- PR #3141 のファイル単位差分（ページング取得、46ファイル）に D013 の定義ファイル
  `src/cards/per_card/d013.rs` の変更は **0 件**。同ファイルは #3141 HEAD と `main` で
  バイト単位で同一であり、`src/anytime_free_action_ops.rs`（材質別改築コストの
  ドメインヘルパー）も同一です。#3141 の `src/engine/anytime.rs`・`src/cards/types.rs`
  の差分は `FarmExchange`／`BuildRoomWithoutPerson`／`D106`／`C143` 等の他カード向けの
  共有機構であり、`RenovateToStoneByMaterial` の経路は変更されていません。
- #3141 の差分に現れる D013 への言及は新規テスト `src/cards/anytime_tests.rs` の
  `workerless_building_and_renovation_require_the_printed_conditions` に含まれる
  D013 ケースのみ（偽装ペイロード拒否・人物なし改築）。その条件を D013 固有テストとして
  `src/cards/per_card/d013.rs` に移植したのが本 PR のコード差分です
  （`d013_rejects_a_forged_payload_atomically_and_renovates_without_a_worker`）。
  あわせて、#3141 の同テストが使うレジストリ射影
  （`to_card_definition_for_players`）が印刷定義をそのまま運ぶことも同じテストで固定します。
- 本書はその照合記録です（前例: C045・A088・A016・E167 の監査 PR）。

## 印刷本文との照合

典拠は `data/bga-card-specs/D013.json`（構造化仕様）と
`data/bga-card-base-ledger.csv` の D013 行（`card_text`、AGENTS §6 の台帳例外）、
`data/bga-card-tests/D013.json`（契約ケース `D013-wood-house` / `D013-brick-house`）。
仕様の参照（Compendium v4.1、BGA Wiki、BGA バグ #92281・#142468）は二次資料であり、
公式印刷カード画像の直接確認は主張しません。カード原文の全文は本書に転記せず要約のみ記します。

| 項目 | 印刷本文・仕様の要点 | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `src/cards/per_card/d013.rs` の `CardKind::MinorImprovement`・`points: 0` | 一致 |
| プレイコスト・前提 | 木材1・前提なし | `cost: vec![(Good::Wood, 1)]`・前提効果なし（仕様 `play.cost` / `prerequisites: []` と一致） | 一致 |
| 持続 | プレイ後は場に残る | `post_play: PostPlayDestination::PlayedArea` | 一致 |
| 発動条件 | 「いつでも」石の家へ改築できる（改築アクションスペース・人物なし） | `AnytimeSpec`（`OwnTurnBeforeWork` + `OwnTurnAfterWork`、`HardCommitImmediate`、下記の窓の制約を参照）。実行は `src/engine/anytime.rs` の `RenovateToStoneByMaterial` アームで、対象が石家・改築禁止・部屋0のとき拒否 | 一致（窓は既知の制約） |
| 対象範囲 | 自分の家（木の家またはレンガの家）を石の家へ | `House::Wood` / `House::Clay` からのみ改築し `House::Stone` へ遷移。既に石家なら拒否 | 一致 |
| コスト（木家） | 部屋あたり石1・葦1・食料1（葦も部屋数分） | `wood_per_room: [(Stone,1),(Reed,1),(Food,1)]` を部屋数倍（`material_renovation_cost`）。不足時は原子的に拒否 | 一致 |
| コスト（レンガ家） | 部屋あたり石1（葦不要） | `clay_per_room: [(Stone,1)]` を部屋数倍。葦・食料0で可 | 一致 |
| 頻度 | 石家化後は対象なし（実質1回） | `frequency: Unlimited` だが石家化後は合法手が消え再実行も拒否 | 一致 |
| 下流トリガー | 通常の改築イベントとして他カードと連動 | `triggers_downstream: true` → `advance_free_renovation` で改築後イベントを発火（D077 で固定） | 一致 |
| 収録状況 | 2〜4人で使用可 | `verified_band_a_cards` プール経由で `card_set_for_game(2..=4)` に参加し既定レジストリに登録（`d013_is_collected_...` テストで固定） | 一致 |

## 既知の制約（「いつでも」の窓）

印刷の「いつでも」のうち、実装が宣言するのは所有者の手番前後の自ターン窓のみです。
他プレイヤーの手番中と収穫サブ窓は共通 V10 境界の配線（Issue #2636）に残ります。
これは C087・D087 と同じ扱いで、`docs/rule-decisions.md` の D087 の項に既知の制約として
記録済みです。窓の拡張は D013 固有の差分ではなく共有 V10 機構の課題であるため、
1カード=1PR の切り分け範囲外として本 PR では扱いません。また PR #3141 も
D013 の窓を拡張しておらず、移植対象はありません。
このため `data/bga-card-specs/D013.json` の `review.status: needs_resolution` と
`unresolved_fields`（V10 窓・材料別改築コスト語彙）は書き換えません
（D087 の前例と同じ）。なおコスト語彙そのものは
`RenovateToStoneByMaterial` と `trowel_renovation_cost` で実装済みであり、
残課題は窓の拡張のみです。

## `main` の D013 実装照合（ファイル単位）

- `src/cards/per_card/d013.rs` — 定義本体（小進歩・木材1・0点・`RenovateToStoneByMaterial`）
  と契約ケース2件を含むテスト群（定義照合、プール・レジストリ到達、プレイ経路、
  木家／レンガ家の部屋別コスト、コスト不足の原子性、手番窓、改築禁止、本 PR で追加した
  偽装ペイロード拒否）。
- `src/cards/types.rs` — `AnytimeActionKind::RenovateToStoneByMaterial`
  （enum 末尾追記のため既存保存形式・`CardSet::content_hash` は不変）。
- `src/engine/anytime.rs` — 合法手列挙（`material_renovation_cost` で材質別コストを判定）、
  `Simple` ペイロード以外の拒否、支払い後の石家化、完了時の改築後イベント発火。
- `src/anytime_free_action_ops.rs` — `trowel_renovation_cost` /
  `apply_trowel_renovation` のドメインヘルパー（定義テストが展開コストと突合）。

## PR #3141 から移植したもの・しなかったもの

- **移植したもの**: `anytime_tests.rs` の D013 ケースの条件（偽装 `Quantity(0)` ペイロードの
  原子的拒否、状態ハッシュ不変、人物なし改築、改築後の合法手消滅）を、
  D013 固有テストとして `src/cards/per_card/d013.rs` に追加しました。
  #3141 の共有テストファイル全体（他カードを含む `anytime_tests.rs` の新設と
  `FarmExchange` 等の共通機構）は D013 の切り分け範囲外であり持ち込みません。
- **移植しなかったもの**: D013 の定義・エンジン経路の差分は #3141 に存在しません
  （上記のとおり定義ファイルは `main` と同一）。`src/cards/types.rs` の
  `AnytimeActionKind::valid_exchange` 追加は交換系カード向けの検証であり、
  `RenovateToStoneByMaterial` には影響しません。

## 記録状態について（本文矛盾ではない）

台帳・仕様 JSON の `implementation_status` は機械同期の対象であり、
生成レポート `docs/card-implementation-diff.*` が実装済みを示しています。
仕様の `review.status` の扱いは上記の窓の制約に従い本 PR では変更しません。
