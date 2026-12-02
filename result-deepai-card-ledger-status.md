# DeepAI — 14枚の implementation_status 照合と修正

対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
ブランチ: `research/deepai-card-ledger-status`（基点 `origin/main` = `6650320`）。PR は作成まで・マージしない。

## 第0章 調査と判定

- 14枚すべてについて、`src/cards/*.rs` の定義、`registry.rs` のプール登録、`card_events.rs` のハンドラと汎用走査、`tests/` と単体テストを読んだ。
- 判定結果: **implemented 7**（A042/A049/A050/A051/A121/A122/A157）、**tested 1**（A145、既存判定）、**in_progress 6**（A036/A037/A077/A090/A151/A152）。
- 根拠の一覧と、定義だけでは implemented としない理由は `docs/card-ledger-status-reconcile.md` にまとめた。
- 要点:
  - A036 は効果も契約テストもあるが、`verified_exchange_cards()` が `build_default_registry` に入っておらず未接続。
  - A037 は費用と種別だけで `effects` が空。
  - A077 は Pig Market の any-player 効果が未実装（語彙は既存）。
  - A090/A151/A152 はハンドラはあるが、`card_events.rs:1970-1985` の汎用走査で休眠し発動しない。
- この章では文書のみ追加し、データはまだ変えていない。次章で implemented/tested 側、その次で in_progress 側を更新する。
## 第1章 implemented / tested 側（8枚）

- 台帳: A042 A049 A050 A051 A121 A122 A157 を `implemented`、A145 を `tested` に更新（8行、他列は不変）。
- 仕様JSON + ビルダー: 上記7枚に `implementation_status = implemented` を追加（A145 は既に `tested` のためJSON不変）。
  `scripts/build_bga_card_specs.py --force --cards ...` で再生成し、差分は status 1行ずつのみ。
- 根拠（main の行番号）:
  - A042 `src/cards/presets.rs:325-336`、登録 `registry.rs:1155`、適用 `card_events.rs:843`、テスト `presets.rs:534,539,544,554`。
  - A049 `presets.rs:1373-1386`、登録 `registry.rs:1177`、適用 `card_events.rs:1151` + 走査 `:1722`、テスト `presets.rs:2160-2172`。
  - A050 `presets.rs:1300-1319`、適用 `card_events.rs:1263-1264`、テスト `presets.rs:1667`。
  - A051 `presets.rs:337-343`、適用 `card_events.rs:843`、テスト `presets.rs:506,511,520`。
  - A121 `presets.rs:395-410`、テスト `presets.rs:570-680` と `tests/a121_extralessons.rs`。
  - A122 `presets.rs:964-971`、テスト `presets.rs:1049,1061,1076`。
  - A157 `presets.rs:1357-1369`、適用 `card_events.rs:1147` + 走査 `:1719`、テスト `presets.rs:2147-2158`。
  - A145 `presets.rs:1242-1253`、適用 `card_events.rs:1216`、統合テスト `tests/harvest_feeding.rs:172`。
- ローカル検証:
  - `python scripts/validate_bga_card_specs.py` → errors 0（spec の implemented 45→52、tested 16、in_progress 20、not_started 759→752）。
  - `python -m unittest discover -s tests -p test_bga_card_specs_builder.py` → 3 tests OK（再生成一致を含む）。
  - `python scripts/card_verification_blockers.py` / `python scripts/validate_card_catalog.py` → errors 0。
  - `cargo fmt --all -- --check` → 0。

## 第2章 in_progress 側（6枚）

- 台帳: A036 A037 A077 A090 A151 A152 を `in_progress` に更新（6行）。
- 仕様JSON: A037 A077 A151 A152 はビルダーの `notes` に未実装理由を追記し `implementation_status = in_progress` を追加して再生成。
  A036 は既に `implemented` だったため `in_progress` へ変更し、未接続の理由を notes に追記（ビルダー内の旧 `implemented` 行との二重キーは削除済み）。
- A090 は `scripts/build_bga_card_specs.py` の `CARDS` に無い（`393903d` で A070-A114 の重複エントリが削除された際に外れた）ため、JSONを直接更新した。台帳との不一致はない。
- 判定理由（コードは変えていない）:
  - A036: 効果と契約テストはあるが `verified_exchange_cards()` は `build_default_registry` にも2人プリセットにも入らない（`src/registry.rs:1175-1200`、`src/cards/mod.rs:3636-3665`）。対戦で出せないため未接続。
  - A037: `effects: vec![]`（`presets.rs:1470-1478`）。改築交換の語彙が無く、`tests/renovation_followup_tests.rs:495` が空効果を固定している。
  - A077: on_play の粘土1のみ（`presets.rs:734-748`）。Pig Market の any-player 粘土2が未実装。語彙（`AfterAnyWorkerGain`）は既にあるためコメントの「語彙が無い」は古い。
  - A090/A151/A152: ハンドラはある（`card_events.rs:1286/1298/1307`）が、汎用走査 `card_events.rs:1970-1985` がラウンド開始の決定チャネル未整備として false を返し、実戦では発動しない。
- ローカル検証（再実行）: 仕様バリデータ errors 0、ビルダー再生成テスト 3件 OK、ブロッカー・カタログゲート errors 0。
- 14枚すべてで台帳と仕様JSONの `implementation_status` が一致（不一致0）。

## 第3章 PR と Actions

- PR: https://github.com/cueikusuta/agricola-re-ai/pull/618（base `main`、作成のみ・マージしない）。
- このブランチでは `pull_request` イベントの check が付かなかった（`gh pr checks 618` が `no checks reported`）。
  そのため `workflow_dispatch` で Rust CI / Pipeline Gates / Script test suites を最終HEADに対して実行し、run URL と結論は PR 本文に記録した。
- `BGA Card Spec Contract` は `workflow_dispatch` を持たないため、同じ2ステップ（`validate_bga_card_specs.py` と `test_bga_card_specs_builder.py`）をローカルで実行して代替した。
- 最終HEADは本文書と結果ファイルの更新のみ（データ・仕様は実行HEADと同一）。



