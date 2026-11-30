# 種まき・畑カード章 結果（DeepAI）

ブランチ: `feat/deepai-sow-field-cards` / base: `origin/main` `3b3149c` / PR: #559

## 結論

種まき・畑系カードを spec 全件から棚卸しした結果、**重複しない新規実装対象は無かった**。
畑追加の主要4枚は他セッションの進行中PRが実装しているため、本章で試作した実装は撤回し、
最終差分を調査・延期判断の記録だけにした。

| カード | 重複先 |
|---|---|
| A091 焼畑農家 / B090 組合の鋤手 / B091 鋤手助手（+ E019） | PR #558 `deepai/action-space-any-player` |
| B017 森林鋤 | PR #477 `m10/ch04b-pr425-round1fix-v2`（B帯 chapter 1） |
| A002 移動耕作 | PR #389 `m10/hermes-ch01-a-onplay-simple-v2` |
| A018 車輪鋤 | main 実装済み |

## 第1章: 試作と撤回（実装なし）

### 試作した内容（最終差分には含めない）

- `AfterWorkerSpaceExtraPlowFields`（必須の追加耕作）で B090/B091 を表現。
- `AfterWorkerSpacePayPlowFields` + `PendingKind::PayAndPlowFields`（任意の有料耕作）で A091/B017 を表現。
- 耕作候補セルの共通ヘルパ、`registry` / `policy` / `public_tag` / 金額集計の配線。
- 統合テスト5件と、辞退・選択検証の単体テスト3件。

これらはローカルで fmt / clippy / 対象テスト / Python ゲート3本を通過したが、
PR #558 と #477 が同じカードと同じ基盤を実装中であることを確認したため、
`revert:` コミットで `src/`・`data/bga-card-specs/`・テストを main へ戻した。
PR #559 の最終差分にコードは含まれない。

### 撤回までに分かった設計上の注意（引き継ぎ）

1. **支払いの原子性**: 有料耕作は、供給のコピーで支払い成功を確認してから盤面を更新する。
   支払い→配置の順で直接変更すると、供給不足時に畑だけ増える部分更新が起こり得る。
2. **必須効果の配置先**: B090/B091 は文面上は所有者が選ぶが、ヘッドレス経路では
   合法セルの先頭を決定的に選ぶ必要がある。A018 の提示順と揃えるのが安全。
3. **B090 の条件**: 「種子の入手源が使用済み」はラウンド内の `public.used` で判定する。
   自分の手番か他人の手番かを問わない（spec の `worker_space_used` と同じ）。
4. **人数ガードの位置**: D141 のような3人以上専用カードを D 帯へ足す場合、
   `Prerequisite` を先頭に置くと `projected_for_players(2)` が全効果を落として失敗する。
   末尾の全体条件にしても `CardSet::validate(2)` が拒否するため、人数帯の分離が必要。

## 棚卸し（畑・種まき系）

| ID | 効果の要約 | 状態 / 依存 |
|---|---|---|
| A002 | プレイ時に畑1、左隣へ渡す | #389 が実装中 |
| A017 | 畜舎収容後に任意で畑1（1回） | 畜舎収容イベント未整備。家畜スコープ |
| A018 | 農地/耕作の初回使用で畑2 | main 実装済み |
| A020 | プレイ時に最大2畑 | 費用がラウンド依存。spec `needs_resolution` のため確定待ち |
| A091 | 森/小林の後、食料3で畑1 | #558 が実装中 |
| A105 | 畑を得るたび粘土1・食料1 | 「畑を獲得」イベント未整備 |
| B017 | 森/小林/木立の後、木材2で畑1（木材はスペースへ戻る） | #477 が実装中 |
| B090 | 耕作時、種子の入手源が使用済みなら畑1 | #558 が実装中 |
| B091 | 日雇い時に畑1 | #558 が実装中 |
| C020 | 農地/耕作の後、9ラウンド目以降に畑1 | `can_play` にラウンド引数が無い |
| D141 | 種まきスペース使用で穀物1（3/4人戦） | 3人以上専用帯の分離が必要 |
| E018 | 小改善プレイ後に食料1で畑1 | 改善プレイ経路に Pending を返すチャネルが無い |
| E019 | アクションスペース反復利用で畑追加 | #558 が実装中 |
| 種まき付与系 | Sowアクション追加、before_sow / after_sow | #497（grant_action）、#467/#538（AfterSow）が進行中 |

### 延期理由の詳細

- **A020**: 費用が「3ラウンド目まで穀物1、4〜5ラウンド目は穀物1＋食料1」とラウンド依存。
  現在の費用語彙では表現できず、spec 自身が `needs_resolution`。推測実装しない。
- **A017**: 家畜の畜舎収容完了イベントと「蓄積から取った家畜をすべて収容した」条件が必要。
  家畜スコープの基盤待ち。
- **A105**: 「畑を獲得した」副事象が未整備。`AfterWorkerSpacePlowFields` の後続では拾えない。
- **C020**: プレイ可否がラウンド9以降に依存するが、`can_play` はラウンドを受け取らない。
- **D141**: 3人以上専用カードを2人戦の帯へ混ぜると人数投影が fail-closed になる。
- **E018**: `dispatch_play` が `Result<()>` を返すため、改善プレイ後に任意選択で一時停止できない。
- **種まき付与系**: `grant_action` 基盤（#497）と before_sow/after_sow（#467/#538）の
  進行中スコープに属する。本章では触れない。

## 公式・出典

仕様 JSON の `bga.references`（第三者 BGA ウィキ、2026-11-09 確認）:

- A017: https://agricola.cloudfree.jp/?p=3408
- A020: https://agricola.cloudfree.jp/?p=3405
- A091: https://agricola.cloudfree.jp/?p=3334
- B017: https://agricola.cloudfree.jp/?p=3240
- B090: https://agricola.cloudfree.jp/?p=3167
- B091: https://agricola.cloudfree.jp/?p=3166
- 英語一覧（ID 照合）: https://agricola.cloudfree.jp/cardlist_en/

ルール正本は 2016年改訂版 Lookout 公式ルール。カード原文・画像・PDF はリポジトリに含めない。

## ローカル検証

試作時（撤回前）に以下を実行し、すべて成功した。最終差分は文書のみのため、
コードの検証結果は PR #558 / #477 のレビュー材料として記録する。

- `cargo fmt --all -- --check` 成功
- `cargo clippy --all-targets --all-features --locked -- -D warnings` 成功
- 統合テスト5件、辞退テスト2件、選択検証テスト1件 成功
- `cargo test --lib cards:: --locked` 206件成功
- `cargo test --lib registry --locked` 24件成功
- Python ゲート3本（spec / blockers / catalog）成功、`errors: []`

## GitHub Actions

最終HEAD `05aa96a`（文書のみの差分）:

- `Detect changed files` pass
- `Pipeline gates (spec/catalog/blockers)` pass
- `CI required` pass
- `rustfmt` / `clippy` / `cargo test` / `M1/M2/M7 seeded performance` は docs-only のため skipping

試作HEADでは spec の `implementation_status` 変更により `bga-spec-contract` の
ビルダー再生成テストが失敗した。status を main へ戻した最終HEADでは再現しない。