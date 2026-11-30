# 種まき・畑カード章 結果（DeepAI）

ブランチ: `feat/deepai-sow-field-cards` / base: `origin/main` `3b3149c` / PR: （作成後追記）

## 第1章: 畑を追加する4枚（完了）

### 実装したカード

| ID | 名前 | 効果（本エンジンでの表現） | 任意/必須 |
|---|---|---|---|
| B090 | 組合の鋤手 | 耕作使用時、種子の入手源が今ラウンド使用済みなら追加で畑1 | 必須（spec `optional: false`） |
| B091 | 鋤手助手 | 日雇い使用時に追加で畑1 | 必須（spec `optional: false`） |
| A091 | 焼畑農家 | 森または小林の使用後、食料3を支払えば畑1 | 任意 |
| B017 | 森林鋤 | 森・小林・木立の使用後、木材2を支払えば畑1。支払った木材はそのスペースの累積へ戻す | 任意 |

### 共通化した点

- 追加耕作の合法セル計算を `plow_candidate_sites` に一本化し、既存 A018 と共用。
  - 空きセル・厩なし・既存畑がある場合は隣接、畑がまだ無い場合はどこでも可。
- 必須の追加耕作は `AfterWorkerSpaceExtraPlowFields` で即時実行（Pending を作らない）。
  - カード文面は配置先を所有者に委ねるが、ヘッドレス経路の決定的既定として
    合法セルの先頭から置く。将来 UI 用の Pending を足す場合も同じ候補列を使える。
- 任意の有料耕作は `AfterWorkerSpacePayPlowFields` + `PendingKind::PayAndPlowFields` に統一。
  - 支払いは解決時のみ。辞退（空の `site_indices`）では支払わない。
  - B017 の「支払った木材をスペースへ戻す」は `return_to_space` で表現。
- 効果フェーズ・ディスパッチ（本経路と legacy 経路）・条件判定・
  `public_tag`・レジストリのイベント対応・金額集計・AI 優先度を同時に更新。

### テスト

`tests/ch06_sow_field_cards.rs`（5件）:

1. `sow_field_cards_are_reachable_via_default_registry` — 4枚が既定レジストリから引ける。
2. `b091_day_laborer_plows_one_extra_field` — 日雇いで畑+1、食料+2。
3. `b090_cultivation_extra_field_requires_grain_seeds_used` — 種子の入手源が使用済みなら2畑、未使用なら1畑。
4. `a091_forest_pays_three_food_for_one_field` — 食料3→0、畑1。
5. `b017_forest_pays_two_wood_returned_to_the_space` — 森の木材蓄積が2に戻る。

受け入れ経路は実際の `Game::apply` を使用している。

`src/card_events.rs` 内（2件）:

- `a091_declined_paid_plow_costs_nothing` — 一時停止→辞退で食料も畑も変化なし。
- `b017_declined_paid_plow_keeps_wood` — 一時停止→辞退で木材も畑も変化なし。

`src/pending.rs` 内（1件）:

- `pay_and_plow_fields_validate_resolution` — 空（辞退）と完全選択を許可し、部分・過多・範囲外・重複を拒否。

### 仕様の解釈と注意

- B090 の「種子の入手源が使用済み」は、`public.used` に種子の入手源が含まれるかで判定した。
  仕様の `worker_space_used` 条件と `required_space` をそのまま表現している。
- B090/B091 は必須効果のため、合法セルが不足する場合は何も置かない（エラーにしない）。
  これは既存の決定的自動配置（`auto_plow_fields` が失敗するのとは別）と揃えた判断。
- A091 の対象は spec の `forest` / `copse` のみ。追加スペースON時の小林は含む。
  3/4人戦の通常スペースである木立（Grove）を含めるかは spec の条件に無いため、
  人間確認事項とした。
- 支払いの原子性: セル検証→配置→支払いの順で、支払い失敗時は配置もロールバックされる
  トランザクション内で実行される（`apply_pending_resolution` の呼び出し元が状態を複製）。

### 延期したカードと理由

- **E018 種子図鑑**: 小改善プレイ後の任意支払い。`dispatch_play` は `Result<()>` を返し、
  改善プレイ経路で Pending を返すチャネルがない。無理に即時支払いすると任意性を壊すため延期。
- **D141 種屋**: 3/4人戦専用。`verified_band_d_cards` に3人以上専用カードを足すと、
  既存の2人戦 D 帯テストが `projected_for_players(2)` で fail-closed になる。
  2人戦帯と3人以上帯の分離設計が必要。
- **A105 猫車押し**: 「畑を獲得した」イベントが未整備。
- **C020 もぐら鋤**: ラウンド9以降ゲート。`can_play` にラウンド引数がない。
- **種まき付与系**: `grant_action`（#497）と before_sow/after_sow（#467/#538）の
  進行中スコープに属するため、本章では触れていない。

### 公式・出典

仕様 JSON の `bga.references`（いずれも第三者 BGA ウィキ、2026-11-09 確認）:

- A091: https://agricola.cloudfree.jp/?p=3334
- B017: https://agricola.cloudfree.jp/?p=3240
- B090: https://agricola.cloudfree.jp/?p=3167
- B091: https://agricola.cloudfree.jp/?p=3166
- 英語一覧（ID 照合）: https://agricola.cloudfree.jp/cardlist_en/

ルール正本は 2016年改訂版 Lookout 公式ルール。カード原文・画像・PDF はリポジトリに含めない。

### ローカル検証

- `cargo fmt --all`（差分なし）
- `cargo clippy --all-targets --all-features --locked -- -D warnings` 成功
- `cargo test --test ch06_sow_field_cards --locked` 5件成功
- `cargo test --lib declined_paid_plow --locked` 2件成功
- `cargo test --lib pay_and_plow_fields_validate_resolution --locked` 1件成功
- `cargo test --lib cards:: --locked` 206件成功
- `cargo test --lib registry --locked` 24件成功
- Python ゲート3本（spec / blockers / catalog）成功、`errors: []`

### GitHub Actions

（PR 作成後に追記）

## 第2章以降

未着手。再開位置は `PROGRESS.md` を参照。