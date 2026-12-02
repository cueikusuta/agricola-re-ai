# PROGRESS

## DeepAI — 台帳×コード実装状態の同期（ブランチ `research/deepai-ledger-code-sync`）

- 基点: `origin/main` = `6650320`。成果物: `result-deepai-ledger-code-sync.md`、台帳13行、仕様13ファイル、`scripts/build_bga_card_specs.py`。
- 対象: コードにIDがあるが台帳 `implementation_status=not_started` の19枚。
- 現在地: 19枚を全件調査し、**13枚を更新**（implemented 10 / in_progress 3）。**6枚はオープンPRが同一カードを編集中のため保留**（D004 #395/#560、D005 #414/#560、D062 #502、D100 #414、D105 #414、D109 #428）。
- implemented: D030, D032, D034, D035, D054, D061, D063, D065, D081, D084。
- in_progress: D009（定義はあるが `build_default_registry()` 未接続）、D012（家畜の家収容禁止が未実装）、D026（「両方を大進歩1回で」が未実装）。
- 検証: `python scripts/validate_bga_card_specs.py` = errors 0、`python -m unittest tests.test_bga_card_specs_builder` = 3 tests OK、`cargo fmt --check` = OK。Rustコードは無変更。Actions（HEAD `2d3db7b`）: Rust CI / Pipeline Gates / Script test suites すべて success（run URLは結果ファイル参照）。
- 次: **PR #616 を作成済み（マージしない）**。保留6枚は各PR着地後に同じ同期を1回かける。詳細と根拠は結果ファイル参照。
