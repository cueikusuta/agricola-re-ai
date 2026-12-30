# D101 穀物活用後の任意得点支払い未提示（P1）調査・Park 記録

- 日付: 2026-12-30
- ブランチ: `dot-d101-p1-worker-connection`（ベース: `61e095cdfeae706a350140c7b5f8b4a0deaaf991`）
- 調査中の最新 `origin/main`: `e48b332357db45cc7e1c231c43556342216ba3ab`（PR #4493 マージ済み）
- 結論: **P1 実在（確定）・scope 競合のため PARK**（製品コード・既存 fixture・旧 protected TODO・台帳・仕様 JSON は未変更）
- PR / CI: 作成・起動なし（指示どおり通常 push / readback のみ）

## 1. 結論と確認済みの事実

D101（菓子職人 / Confectioner）の実ゲーム Web 経路で、穀物活用（`Space::GrainUtilization`）使用後に「食料 1 を同スペースに置いてボーナス 1 点を得る」任意選択が提示されない **P1 不具合は実在する**。

ただし修復に必要な最小編集箇所（`src/web.rs` の `after_worker_optional_offer` と `web/index.html` の `after_worker_optional` 表示分岐）が、現在オープン中の複数 PR（特に **PR #4483** と **PR #4505** が同一 `space_return_or_place_exchange` 共有契約を別実装で同時編集中、さらに **PR #4474** も同一ブロックを編集中）と**行単位で直接競合**している。AGENTS.md の「共有ファイルごとに編集担当を1人に限定する」および「Web 配線は他の作業と競合しない場合に限り別途1並列」に従い、本ブランチでは共有コードを変更せず **park** する。

## 2. エンジン・Web 経路の根本原因（`61e095cdf` 実測）

### エンジン層（本番ディスパッチ自体は配線済み）

- カード定義 `src/cards/band_d.rs:427-447`: `CardEffect::AfterWorkerSpaceReturnOrPlaceExchange`（`spaces: [Space::GrainUtilization]`, `give_good: Good::Food`, `give_amount: 1`, `place_on_space: true`, `place_only_if_min_players: None`, `is_extra_good: true`, `gain_goods: []`, `gain_animal: None`, `gain_bonus_points: 1`, `plow_fields: 0`）。
- 発火条件 `src/card_events/conditions.rs:246-249`: `EventKind::WorkerPlaced` かつ `trigger.space` が `spaces` に含まれること。
- 決定生成 `src/card_events/worker.rs:4118-4175`: `PendingKind::Custom { source_card: "D101", payload: { "type": "after_worker_optional", "action": "space_return_or_place_exchange", ... } }` を返す。
- 収集順序 `src/engine/work.rs:4195` → `src/engine/card_hooks.rs:1203`: `collect_space_extra_goods(&mut self.public, id, space)` は `execute_work_with_substitution_impl` 内で完了し、その後の post-work で `dispatch_after_worker_with_board_spaces_and_accumulations` が走るため、新しく置いた食料を同手番に自己回収しない。
- 決定適用 `src/card_events/worker/optional_decision.rs:172-232` / `src/model/pending_resume.rs:4711`: `Some(&mut self.public.space_extra_goods)` が渡され、`confirmed: true` で食料 `-1`、`space_extra_goods[GrainUtilization][Food] += 1`、`bonus_points += 1`。
- Web 公開状態 `src/web.rs:9012`: `"public": &self.game.public` で `space_extra_goods` を公開（なお `Player::bonus_points` は `src/model.rs:740-741` でゼロ時省略）。
- 既存エンジン回帰テスト: `tests/t_d7124910_d019_d068_d098_d101.rs:251-301`（`d101_production_dispatch_offers_food_for_bonus_point`）が `Detail::Sow` 経路での提示・受諾を検証済み。

### Web 層（P1 根本原因）

1. `src/web.rs:3859-3942`（`after_worker_optional_offer`）:
   - `3903-3916` の allowlist に `("D101", "space_return_or_place_exchange")` が含まれていない（`C036`・`C102`・`C114`・`D019`・`D068`・`E075` も同様）。
   - `3917-3941` の JSON 投影に `gain_bonus_points`（および `gain_goods`, `gain_animal`, `place_on_space`, `is_extra_good`）が含まれていない。
   - `after_worker_optional_offer` が `None` を返すため、`stage_human_work`（`src/web.rs:10563-10584`）および `finish_web_followups`（`src/web.rs:5718-5779`）が生きた Web 選択として保持せず、`PendingKind::default_resolution`（`src/pending.rs:2555-2575`）の `{"confirmed": false}` により**プレイヤーへ一度も提示せず黙示辞退**される。
2. `web/index.html:2085-2121`:
   - `decision.type === "after_worker_optional"` の文言生成に `decision.action === "space_return_or_place_exchange"` 分岐がない。このまま提示すると末尾フォールスルー `` `次の${decision.rounds}ラウンドのラウンドスペースに食料1を置く` ``（`次のundefinedラウンド...`）になる。
   - `#afterWorkerOptionalAccept` / `#afterWorkerOptionalDecline` ボタン（`2113-2120`）と回答変換 `after_worker_optional_answer`（`src/web.rs:3944-3994`）は既存のまま利用可能。
3. 最新 `origin/main`（`e48b33235`、PR #4493 マージ後）でも `("C082", "optional_multi_exchange")` と `"gains"` が追加されたのみで、`space_return_or_place_exchange` は未配線・未表示のまま。

### 既存 fixture と旧 protected TODO

- 既存 fixture `e4f26f085c93c1dc77d2e0550ea40e2ca06c4441`（`origin/persistent/d101-web-verification`、`tests/e2e/d101-web-verification.test.cjs`、merge-base `180cf9eb8086fab65d2b4c2ddabf80983b1dbf98`）:
  - PR #4503 旧 head `9f4c4d895` の CI run `52737159513` では `d101-web-verification.test.cjs:29` が `bonus_points` ゼロ省略により `undefined !== 0` で失敗。
  - `e4f26f085` で `(owner(view).bonus_points ?? 0)` へ修正済みだが、Web 層未配線のため `77` 行目の `sown.view.decision?.type === "after_worker_optional"` で引き続き失敗する構造。
  - 本ブランチへ複製・改変せず `origin/persistent/d101-web-verification` にそのまま保全。
- 旧 protected TODO `tests/e2e/unwired-hooks-batch.test.cjs:141-193`:
  - CI run `52737159513` でも line 191 `"D101 must offer or grant the food-for-point option after Grain Utilization"` で既知 TODO 失敗。未変更で保持。

### 別追跡の既存ギャップ（本 P1 範囲外）

- `data/bga-card-specs/D101.json:99` に記載の「穀物活用中に D101 自身をプレイした場合（例: A097 新入生）は自己発火しない」ガード（`trigger.previous_player` 確認）は、`src/card_events/conditions.rs:246-249`・`src/card_events/worker.rs:4118-4175` に存在しない。ただし両ファイルも他 PR（#4474 / #4461 等）が編集中であり、今回の Web 未提示 P1 とは分離して追跡する。

## 3. Scope 競合の根拠（2026-12-30 時点）

| PR | ブランチ / head | 状態 | 競合箇所 |
| --- | --- | --- | --- |
| **#4483** | `fix/c-deck-web-8cards` (`d61195685`) | OPEN（CI 実行中・レビュー中） | `src/web.rs:3911` に `("C036", "space_return_or_place_exchange")`、`3938` に `place_on_space` / `gain_goods` / `gain_bonus_points`、`web/index.html:2101` に `space_return_or_place_exchange` 分岐を追加 |
| **#4505** | `persistent/web-optional-decisions-6cards` (`b28b60f5a`, `actor:persistent`) | OPEN（CI 失敗: 別件 C124 `E0107`/`E0004`） | `src/web.rs:3911` に `("C114", "space_return_or_place_exchange")`、`3938` に `gain_goods` / `gain_animal` / `gain_bonus_points` / `place_on_space` / `is_extra_good`、`web/index.html:2099` に**別文面の** `space_return_or_place_exchange` 分岐を追加 |
| **#4474** | `fix/b-web-verification-7-cards` (`fae0c041f`, `actor:persistent`) | OPEN（CI 実行中） | `src/web.rs` の `after_worker_optional_offer`、`web/index.html` の `after_worker_optional`、`src/card_events/worker.rs`、`src/card_events/worker/optional_decision.rs`、`src/model/pending_resume.rs` を編集 |
| **#4493** | `fix/web-batch16-card-decisions` (`0b333a276`, `actor:persistent`) | **MERGED** (`e48b33235`) | 調査中に `src/web.rs` の `after_worker_optional_offer` と `web/index.html` の `after_worker_optional` を更新済み |
| **#4503** | `persistent/c053-d101-d106-d110-web-batch` (`de4014648`, `actor:persistent`, `claim:persistent`) | OPEN | D101 を `e4f26f085` へ分離保全した元バッチ PR |

補足:
- `src/web.rs` の `after_worker_optional_offer` はモジュール私用の閉じた allowlist / JSON 投影であり、別ファイルで回避すると重複する決定プロトコルを増やして正規の共有契約（`after_worker_optional` / `space_return_or_place_exchange`）を侵す。
- PR #4483 と PR #4505 の間で既に `space_return_or_place_exchange` の投影項目（`is_extra_good`, `gain_animal`）と UI 文言が分岐しており、第 3 の競合編集を重ねるべきではない。
- また、ローカルでの Cargo / rustc 実行は AGENTS.md §18 で禁止されており、本タスクは PR / CI なしのため、競合する共有コード修正を未検証のまま積まずに park する。

## 4. 解除（unpark）後の最小修復手順

1. PR #4483 / #4505（および必要なら #4474）の統合状況を最新 `origin/main` で確認し、`space_return_or_place_exchange` の共有投影・UI 文言を一本化する。
2. 最新 `origin/main` の `src/web.rs` `after_worker_optional_offer` allowlist に `("D101", "space_return_or_place_exchange")` を追加する（必要に応じ `gain_bonus_points`・`place_on_space`・`is_extra_good` 投影が既存統合で入っていなければ補う）。
3. `web/index.html` の `space_return_or_place_exchange` 表示が、`gain_bonus_points: 1`, `place_on_space: true`, `is_extra_good: true`, `gain_goods: []`, `gain_animal: null`（D101 の値）で自然な日本語文言になり、`次のundefinedラウンド...` にならないことを確認する。
4. 既存 fixture `e4f26f085c93c1dc77d2e0550ea40e2ca06c4441`（`tests/e2e/d101-web-verification.test.cjs`）を正式 PR の hosted CI（`Browser UI E2E + Full Game`・`Rust CI`）で通し、別途必要なら自己発火防止ガード（`previous_player`）と台帳・旧 TODO 同期を行う。
