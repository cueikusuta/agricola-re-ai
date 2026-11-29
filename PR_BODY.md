## 概要

PR #494 (A016 踏み粘土) の独立レビュー Round 1 指摘対応（レビューカード t_8882902a）：

- **P1**: builder と committed spec の `implementation_status` 不一致を修正
- **P2**: `a016_free_fence_wood_combination` テストが支払い経路を通っていなかったのを engine-level テストに置換
- **P2**: PR 本文を A016 実装内容に書き換え（`Closes #493`）
- **P3** (記録): 代替は all-or-nothing・clay 優先（混合決済未実装）を spec notes と本文に明記

## 変更内容

### 1. Builder スクリプトの同期修正 (`scripts/build_bga_card_specs.py`)

A016 エントリに以下を追加:
- `implementation_status: "implemented"` — spec JSON の review セクションと整合
- `notes` に all-or-nothing 代替ルールを明記
- テストケース `A016-free-fence-wood` — A088 の無料柵木材 3 と A016 の粘土代替の組み合わせ動作を検証
- テストケース `A016-wood-fallback` — clay 不足時の wood fallback（all-or-nothing: clay < due なら wood 全額支払い）を検証

### 2. 生成ファイルの更新

`python scripts/build_bga_card_specs.py --cards A016 --force` で再生成:
- `data/bga-card-specs/A016.json` — `test_case_ids` に `A016-free-fence-wood`, `A016-wood-fallback` 追加、`implementation_status: "implemented"` 維持、notes に代替ルール明記
- `data/bga-card-tests/A016.json` — 新テストケース 2 件追加
- 他 spec JSON は review ブロック再インデントによる改行正規化のみ（機能変更なし）

### 3. Rust 統合テストの実装 (`tests/a016_treading_clay.rs`)

新規テスト 2 件追加（計 8 テスト）:
- `a016_free_fence_wood_combination`: A016+A088 両パッシブ効果下で 6 柵セグメント → free wood 3 適用後 due=3 を clay 3 で支払い、wood 不変・柵 6 本建つ
- `a016_wood_fallback_when_clay_insufficient`: clay=1 (< due=6)・wood=10 のとき all-or-nothing ルールで wood 6 支払い、clay 不変

既存 6 テスト含め全 8 テストが通過。

## ゲート確認（ローカル実測）

- `cargo fmt --check` ✅
- `cargo clippy --all-targets --all-features --locked -- -D warnings` ✅
- 追加テスト `cargo test --test a016_treading_clay` ✅ (8/8 passed)
- 既存テスト `cargo test --lib` ✅ (505+ passed)
- BGA Card Spec Contract `python -m pytest tests/test_bga_card_specs_builder.py::BuilderTest::test_regeneration_matches_committed_files` ✅
- Python unittest discovery (pytest 全体) ✅ (26/26 BGA 関連 passed)

## Actions チェック結果（新 HEAD: 63ef52b 以降の push 後）

- BGA Card Spec Contract: 待機中
- Python unittest discovery: 待機中
- Rust CI / Pipeline gates: 待機中

## 曖昧点・既知の制限 (P3)

- **代替は all-or-nothing**: 1 アクション内で clay が due 全額を賄える間は clay 優先、賄えなければ wood 全額に fallback（混合 wood+clay 決済・「may」の選択制は未実装）。この解釈を `data/bga-card-specs/A016.json` の `review.notes` と PR 本文に明記。
- `free_fence_wood` (A088) は due 計算の前に適用され、残 due に対して上記ルールで clay/wood いずれかが全額支払う。

## 実効 provider/model

- Implementation: nvidia/nemotron-3-ultra-550b-a55b (via nvidia provider)
- 本 PR の実装・テスト・動作確認は上記モデルで実施

## 関連ファイル

- `scripts/build_bga_card_specs.py` — builder 定義・テストケース追加・notes 明記
- `data/bga-card-specs/A016.json` — spec 同期（自動生成）
- `data/bga-card-tests/A016.json` — テストケース追加（自動生成）
- `tests/a016_treading_clay.rs` — 統合テスト実装（8 tests）
- `data/bga-card-specs/A001.json`, `A002.json`, `A004.json` — 改行正規化のみ

**Closes #493**

---

**レビュー待ちで完了。マージはレビュー通過後に実施。**