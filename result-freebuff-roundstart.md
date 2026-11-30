# Freebuff ラウンド開始時獲得カード実装 — 結果

担当ブランチ `feat/freebuff-roundstart-gain-impl`（基点 `origin/main`）。**PR は作成まで。マージしない。**

## 範囲の決め方

- 対象の洗い出しは `data/bga-card-specs/` の `effects` が `trigger: "round_start"` の36枚から行い、
  そのうち資材・食料の獲得（`gain_resource` または同等の `other`）を含むものを対象とした。
- 着手時に `origin/main`（`1576429` 時点の取得）と open PR 全件を確認し、
  main に実装済みのカードと他担当が PR 中のカードは対象外にした。
- `on_play` の獲得部分（PR #502）と終了時得点系（PR #503）は他担当の範囲なので触っていない。

## 実装したカード（1枚）

| ID | カード名 | 種別 | コスト | 印刷点 | 実装内容 |
|---|---|---|---|---|---|
| A081 | 一時保管庫 (Interim Storage) | 小進歩 | food 2 | 0 | 粘土坑→wood 1、葦原→clay 1、東西の石切場→reed 1 をカード上に保管。ラウンド7/11/14の開始時にカード上の品物を全てストックへ移す。 |

- 保管には既存の `PublicState::card_accumulations`（player → card → good）をそのまま使い、新しい永続フィールドを増やしていない。
- 新規 `CardEffect` は `AfterWorkerStackOnCard { space, good, amount }` と
  `StartRoundReleaseCardGoods { rounds }` の2つ。`verified_band_a_cards()` から既定レジストリへ登録。
- 台帳は after-worker と round-start の dispatch にだけ `DispatchContext::card_accumulations` として通す。
  既存の `dispatch_after_worker` / `dispatch_start_round` は互換ラッパーとして残し、台帳なしでは no-op。
- `state_hash` の v5 タプルは不変（`card_accumulations` は従来どおり `integrity_hash` 側）。

## 対象から外したカード（20枚）

### 将来のラウンドスペースへの予約配置が要る（7枚・他担当 PR #321 の `delayed_goods` 台帳と重複）

A074 厩の木 / A111 壁装飾人 / A120 レンガ大工 / B093 腹心の友 / B096 養樹園の指物師 /
B119 杣人 / B125 借地農夫

これらは `round_start` の獲得条件が `round_space_has_placed_good` / `wood_on_this_round_space`
（過去のトリガーで将来ラウンドのスペースに置いた品物）で、置く側の機構が main に存在しない。
PR #321（`feat/deepai-cards-c070-120-08`、未マージ）が `Game.delayed_goods` として実装中であり、
二重実装を避けるため対象外。E047 樹液採取器も同じ機構が必要（かつ `needs_resolution`）。

### 資材・食料の獲得ではない（6枚）

- A019 手押し鋤: ラウンドスペースから畑を取る（獲得ではない）。
- A022 電報: 追加の人物を置く。
- B018 草地鍬 / B020 鎖状農具: 畑を耕す。
- E028 しおり: 職業を出すアクションの付与。
- E088 柵作りの達人: 木材を払って柵を建てる任意効果。

### ラウンド開始の任意選択チャネルが必要（1枚）

- C046 マンドリン: 野菜1を任意で払い1点＋次の2ラウンドの食料。round start で PendingDecision を
  生成しても解決窓がない（`Game::start_round` は dispatch の Transition を破棄する）ため保留。
  A090/A151/A152/B097/B135/C064 が dormant のままなのと同じ制約。

### `needs_resolution` ゲート（6枚）

A089 厩設計士 / D091 鋤手 / E056 ローマ土器 / E126 収税官 / E162 起業家 / E168 見習い調教師

仕様JSON の `review.status = needs_resolution` は実装停止ゲートのため、推測実装しない。
（E047 は上の予約配置グループにも重複して該当。）

## main で実装済みだったラウンド開始時獲得カード（14枚・対象外）

A049 営巣地 / A090 鋤職人 / A151 吟遊楽人 / A152 夜学生 / A157 ボヘミアン /
B057 食器洗い場 / B097 学者 / B106 清廉潔白な人 / B107 召使 / B114 子なし /
B118 小作人 / B135 栄養士 / C064 穀物蒸留酒製造所 / C067 ミネラルフィーダー

## レビュー対応（PR #505 初回独立レビュー / 判定「要修正」、対象 HEAD `473f8ad`）

### P1 順序選択後の A081 保管 no-op — 修正

- 原因: `Game::apply_pending_resolution` の `ChooseTriggerOrder` 解決が
  `DispatchContext { card_accumulations: None }` を渡していた。A081 と B122 のように同じスペースで
  2 つの After 効果が成立すると順序決定で pause し、解決時に保管が落ちていた。
- 修正: 同経路に `Some(&mut self.public.card_accumulations)` を渡す。post-work 再開チェーン
  (`ChainStep::AfterWorker`) も `Some(&mut next.public.card_accumulations)` に統一し、全再開経路へ台帳を渡す。
- 回帰テスト: `engine::p1_tests::p1_a081_storage_survives_the_choose_trigger_order_resolution`。
  A081 + B122 で ClayPit を使用 → pause → `chosen_order: vec![1, 0]` で解決 → B122 の石 1 と
  A081 の木材 1 が両立することを assert。修正行を一時的に `None` に戻すと同テストが失敗することを実測。

### P2 追加粘土スペース（Hollow）— 正本を確認して実装

- 文献: BGA アグリコラカード情報wiki（`?p=3344`、`cardlist` 日本語、`cardlist_en`）の効果文は
  「レンガ/葦/石材の累積スペースを使うたび」/「clay/reed/stone accumulation space」という**カテゴリ指定**。
  仕様JSONの `notes` にあった "additional spaces when enabled" はトグル限定の表現で、正本のカテゴリ指定とずれていた。
- 判定: Hollow は 3・4人盤の粘土の累積スペース（B122/A140 と同じ扱い）。Clay Pit と同じく木材 1 を保管する。
  Grove/Copse は木材、ResourceMarket は資材市場でいずれも対象外。
- 反映: `verified_band_a_cards()` の A081 に `Hollow -> Wood` を追加。`A081.json` の `spaces`/`mapping` を
  5スペースに、`notes` をカテゴリ指定に修正し、`A081-hollow` をテスト契約と `review.test_case_ids` に追加。
- テスト: 定義テストと dispatcher テストに Hollow を追加、3人盤で実際に Hollow を使って木材 1 が
  カード上に載る engine テストを追加。

### P2 実worker→保管→save/load→解放の連続テスト — 追加

- `a081_real_worker_storage_survives_save_load_and_releases_at_round_7`:
  明示手札（7職業+7小進歩、席0にA081）で開始 → MeetingPlace で A081 を正規プレイ（食料2）→ 席1の後に
  ClayPit を使用 → カード上に木材1 → `save_json`/`load_json`（replay 検証込み）→ ラウンド7開始で
  木材1が供給へ移り台帳が空になることを assert。
- `a081_accumulates_distinct_goods_from_consecutive_uses`: 契約 A081-normal の3スペース連続 setup を固定。

### ローカルゲート（push 前）

- `cargo fmt --check` / `cargo clippy --all-targets --all-features --locked -- -D warnings`: 合格
- `cargo test --test roundstart_gain_ch01_a`: 8 passed
- `cargo test --lib p1_tests`: 8 passed
- `cargo test --test ch06_round_start_gains`: 14 passed
- `python scripts/validate_bga_card_specs.py`: exit 0、`errors: []`
- Actions の結果は push 後の PR チェックで確認する。P1 修正差分は AGENTS.md #15 により独立再レビューが必要（未実施）。

## テスト結果

- `cargo test --test roundstart_gain_ch01_a` → 5 passed
  - 定義（種別・コスト・保管マッピング・解放ラウンド・レジストリ一致）
  - 4スペースの保管先が仕様どおり（Forest と他人の使用では保管しない）
  - ラウンド7/11/14のみ解放、解放後に台帳が空になり二重付与しない
  - 台帳を渡さない旧経路が no-op でパニックしない
- `cargo test --test ch06_round_start_gains` → 14 passed（既存のラウンド開始章に回帰なし）
- 詳細は PR 本文の Actions チェック欄に記す。
