# PR #847（台帳 `implementation_status` 再同期）独立検証記録

- **検証日時**: 2026-12-08 10:10 JST
- **検証対象 PR**: [#847](https://github.com/cueikusuta/agricola-re-ai/pull/847) `sync: resync ledger implementation_status from registry (fix #548 regression)`（ブランチ `sync/ledger-resync-20261208`、HEAD `5c862b6a0ada22eac7078c1884a6e0ea9fbdad14`）
- **突き合わせ対象 `main`**: `deb3e9eae4ff082e8a968c2d93f97e45e4945608`（PR #840 マージ、`2026-12-08 07:47:20 +0900`）
- **作業範囲**: 調査・検証と記録のみ（コード・台帳・仕様 JSON・PR #847 自体は変更しない）

---

## 1. 結論サマリ

1. **PR #847 の状態**: 着手時点（2026-12-08 10:10 JST）で **OPEN**（未マージ）。`mergeable: false`（`mergeable_state: "dirty"`）であり、変更対象 2 ファイルの両方で `main` とマージコンフリクトを起こしている。
2. **PR #847 のベース**: 実際の親コミット（＝現 `main` との `merge-base`）は `7c377e93`（PR #800、`2026-12-07 13:22:55 +0900`）であり、**PR #548 マージ（`6e9492c`、`2026-12-07 20:03:19 +0900`）より約 6 時間 40 分前の `main`** を起点としている。PR #548 以降の `main` は取り込まれていない。
3. **食い違いの正体**: PR #847 本文の「`implemented` 160→161 / `not_started` 639→638」は、**#548 マージ前の `7c377e9` 時点の台帳**に対して算出された数値である。一方、現在の `main`（`deb3e9e`）の台帳は PR #548 による大規模巻き戻り（743 ファイル、+8,730 / -65,116 行）の結果として `implemented: 35 / not_started: 805` に戻ったままであり、さらに **`src/` 29 ファイル（57 枚のカード実装）、仕様 JSON 43 ファイル、`scripts/sync_card_implementation_status.py` 自体も PR #548 で巻き戻り／削除**されている。
4. **現在の `main` の実態（独立再集計）**: `deb3e9e` の `src/registry.rs`（`build_default_registry()`）と `src/cards/` から数え直すと、実行可能な効果を持つ登録済みカードは **152 枚**（仕様 JSON の既存状態を加味すると `implemented: 122`、`tested: 11`、`in_progress: 19`、`not_started: 688`）。PR #847 の数値（161）とも、現 `main` 台帳（35）とも一致しない。
5. **判断**: PR #847 は **クローズ（Close）** が妥当。コンフリクトでそのままマージできず、唯一の差分である `C136` の `implemented` 化も実装実態と矛盾するため、リベースしても修復 PR にならない。
6. **台帳の信頼性**: **現在の `main` の `data/bga-card-base-ledger.csv` の `implementation_status` は信頼できない**（実態 152 枚に対し台帳 35 枚＝117 枚乖離、仕様 JSON との不一致 89 件、自動同期スクリプトも欠落）。

---

## 2. PR #847 の状態とベースの検証

| 項目 | 確認結果 |
|---|---|
| 状態 | `open`（作成: `2026-12-07T22:03:01Z` = `2026-12-08 07:03:01 JST`） |
| HEAD コミット | `5c862b6a0ada22eac7078c1884a6e0ea9fbdad14`（コミット数: 1） |
| 親コミット（`merge-base`） | `7c377e933b388462b2f4a45f035fc29ea6ece992`（PR #800 マージ、`2026-12-07 13:22:55 +0900`） |
| GitHub API 上の `base.sha` | `40513fc362aaf07cf2abb2eacd186ffef59a1b49`（PR #612 マージ時点のスナップショット） |
| `main` との差分（first-parent） | `7c377e93..deb3e9ea` の **10 コミット** が未取り込み（`#792` → `#814` → `#817` → `#519` → `#819` → `#547` → `#826` → `#548` → `#612` → `#840`） |
| マージ可否 | `mergeable: false` / `mergeable_state: "dirty"` |
| 変更ファイル | `data/bga-card-base-ledger.csv`（+1/-1 行）、`data/bga-card-specs/C136.json`（+1/-1 行）の 2 ファイルのみ |

### ベースが #548 より前であることの裏付け

1. `git merge-base HEAD origin/pr-847` が `7c377e93`（PR #800、`2026-12-07 13:22:55 +0900`）であり、PR #548 マージ（`6e9492c`、`2026-12-07 20:03:19 +0900`）より明確に前である。
2. PR #847 本文には「`scripts/sync_card_implementation_status.py` を実行した」とあるが、同スクリプト（1,105 行）は **PR #548 で削除されており、現在の `main`（`deb3e9e`）には存在しない**（`7c377e93`〜`376d5b5` には存在した）。
3. PR #847 本文で「`#792` の 4 枚（C157・C159・D048・E168）は仕様変更のみで実装未完了のため `not_started` のまま正しい」と述べているが、実際には PR #792（`3142d04`、`2026-12-07 15:03:09 +0900`）は 4 枚の Rust 実装を含んでいた。`7c377e93` は `#792` マージ前のコミットだったため、未実装に見えたものである。
4. PR #847 本文のテスト失敗報告（`dispatch_play` の第 16 引数 `Option<Space>` 不足による 13 件のコンパイルエラー）も、古い `7c377e93` ベースでの実行結果である。

---

## 3. 台帳・仕様 JSON・実装の推移（#548 前後と現在）

### 3.1 台帳 `data/bga-card-base-ledger.csv`（全 840 枚）の推移

| コミット | 時点・内容 | `implemented` | `tested` | `in_progress` | `not_started` | 仕様 JSON 数 |
|---|---|---:|---:|---:|---:|---:|
| `7c377e9` | PR #800（**PR #847 の親**） | 160 | 17 | 24 | 639 | 840 |
| `376d5b5` | PR #826（**PR #548 直前**） | 164 | 17 | 24 | 635 | 840 |
| `6e9492c` | **PR #548 マージ（巻き戻り）** | 35 | 0 | 0 | 805 | 797 |
| `40513fc` | PR #612 マージ（台帳未変更） | 35 | 0 | 0 | 805 | 797 |
| `deb3e9e` | **現在の `main`（PR #840）** | 35 | 0 | 0 | 805 | 797 |
| `5c862b6` | **PR #847 HEAD**（`7c377e9` + C136） | 161 | 17 | 24 | 638 | 840 |

※PR #612（`40513fc`）は `data/bga-card-base-ledger.csv` を変更しておらず（`A015/A018/A023/A024` の仕様 JSON、`scripts/build_bga_card_specs.py`、`PROGRESS.md` 等のみ変更）、台帳は #548 マージ直後の `35 / 805` のまま推移している。

### 3.2 PR #548 が引き起こした巻き戻りの範囲

`git diff --shortstat 376d5b5..6e9492c` によると、PR #548（`a218bcf` での `main` マージを含む）は **743 ファイル変更（+8,730 / -65,116 行）** におよび、台帳以外の領域も広く巻き戻している。

- **`src/`（29 ファイル、+2,055 / -18,279 行）**: `src/card_stack.rs`（544 行）、`src/cards/play_constraint.rs`（210 行）、`src/card_spec.rs`、`src/breeding.rs`、`src/eval_harness.rs`、`src/bin/eval_harness.rs` が削除され、`src/cards/` に出現するカード ID は **217 枚（`376d5b5`）→ 161 枚（`deb3e9e`）** に減少した（**57 枚消失**、`E061` のみ追加）。
- **`scripts/`（7 ファイル、+165 / -3,961 行）**: `scripts/sync_card_implementation_status.py`（1,105 行）を含む 5 スクリプトが削除された。
- **`data/bga-card-specs/`**: 840 ファイル → **797 ファイル（43 ファイル削除）**。残存 797 ファイルの `review.implementation_status` は `implemented: 49`、`tested: 11`、`in_progress: 19`、`not_started: 718` で、台帳との不一致が **89 件**（うち 43 件は仕様 JSON 欠損）発生している。

---

## 4. 現在の `main`（`deb3e9e`）の実態との独立突き合わせ

### 4.1 レジストリ・効果処理からの独立再集計

現在の `main`（`deb3e9e`）の `src/registry.rs`（`build_default_registry()`）と `src/cards/` を直接検査し、あわせて `376d5b5` 時点の `scripts/sync_card_implementation_status.py --check --json` を読み取り専用で実行して突き合わせた結果、`src/cards/` に出現する全 **161 枚** は過不足なく以下のように分類された（152 + 9 = 161）。

| 区分 | 枚数 | 内訳・詳細 |
|---|---:|---|
| **登録済み・実行可能な効果あり** | **152** | `implemented`: **122**（うち現台帳で `implemented` は 35 枚、残り 87 枚は台帳上 `not_started`） / `tested`: **11**（仕様 JSON の `tested` を維持） / `in_progress`: **19**（仕様 JSON 上 `in_progress` のため機械昇格不可） |
| 定義あり・`build_default_registry()` 未登録 | 2 | `A036`, `D009`（いずれも `verified_exchange_cards` に定義があるが未登録） |
| 登録済み・実行可能な `CardEffect` なし | 1 | `A037`（`effects` が空またはメタデータのみ） |
| 登録済み・効果ハンドラが休眠 no-op | 6 | `A090`, `A151`, `A152`, `B097`, `B135`, `C064`（`StartRound*` 6 バリアント） |
| `src/cards/` に定義なし | 679 | 未実装（`not_started`） |
| **合計** | **840** | 同期後の台帳期待値（現 `main` 実態ベース）: `implemented: 122`, `tested: 11`, `in_progress: 19`, `not_started: 688`（`implemented` + `tested` = **133**） |

なお、現在 `main` の台帳で `implemented` となっている 35 枚は、すべて `src/cards/` に存在し実行可能な登録済みカードに含まれている（偽陽性は 0 枚、偽陰性が大量に発生している状態）。

### 4.2 PR #847 の個別主張に対する正誤判定

| PR #847 の主張 | 判定 | 現在の `main`（`deb3e9e`）の実態と根拠 |
|---|---|---|
| 台帳：`implemented` 160→161、`not_started` 639→638（`tested` 17、`in_progress` 24） | **不一致（古いベース）** | `7c377e9`（#548 前）時点の数値。現 `main` 台帳は `implemented: 35 / not_started: 805`、現 `main` の Rust 実態ベースは `implemented: 122 / tested: 11 / in_progress: 19 / not_started: 688`。 |
| 仕様：`implemented` 162→163、`not_started` 637→636 | **不一致（古いベース）** | 現 `main` の仕様 JSON は 797 枚（43 枚欠損）で `implemented: 49 / tested: 11 / in_progress: 19 / not_started: 718`。 |
| `C136`（牧場長）を `not_started` → `implemented` に復旧 | **誤り（未実装）** | 現 `main`（`deb3e9e`）の `src/` に `C136` の定義・処理は一切存在しない。親コミット `7c377e9` でも `src/cards/mod.rs:1191` の doc コメント言及のみで未実装だった（`C136.json` も `review.status: "needs_resolution"`）。 |
| `#612` の 9 枚（A016・A020・A054・A073・B033・C008・C048・D050・E155）は `implemented` のまま維持 | **現 `main` の実態と不一致** | `#548` 直前（`376d5b5`）には `src/cards/` に実装があり台帳も `implemented` だったが、**`#548` の巻き戻りで 9 枚すべて `src/cards/` から消失**し、現 `main` では台帳・仕様 JSON とも `not_started`。 |
| `#792` の 4 枚（C157・C159・D048・E168）は「仕様変更のみで実装未完了のため `not_started` のまま維持」 | **理由が誤り（実態は #548 で消失）** | PR #792（`3142d04`）は 4 枚の Rust 実装を含んでおり、`376d5b5` では `src/cards/` に存在し台帳も `implemented` だった。現 `main` で `not_started` 相当になっているのは「未実装だったから」ではなく「`#548` で実装ごと巻き戻ったから」（`E168` は `src/registry.rs` の ID 範囲定数・テスト終端としてのみ出現）。 |
| `E061`（#548 追加分）の扱い | **未反映** | PR #847 は #548 前のベースのため、`E061`（現 `main` では `src/cards/band_e.rs` に実装あり・仕様 JSON は `implemented`・台帳は `not_started`）の同期を扱っていない。 |

---

## 5. PR #847 をこのままマージした場合の評価と判断

### 5.1 このままマージした場合の影響

- `git merge-tree --write-tree HEAD origin/pr-847` を実行した結果、変更対象 2 ファイルの両方で **コンテンツコンフリクトが発生**する（GitHub API 上も `mergeable: false`, `mergeable_state: "dirty"`）。したがって、このままでは技術的にマージできない。
  - `CONFLICT (content): Merge conflict in data/bga-card-base-ledger.csv`
  - `CONFLICT (content): Merge conflict in data/bga-card-specs/C136.json`
- 仮に PR #847 側を優先してコンフリクト解消した場合、以下の問題が生じる。
  1. 未実装の `C136` が台帳・仕様 JSON の両方で誤って `implemented` になる。
  2. 現 `main` の `src/cards/` から消失している 57 枚（`#612` の 9 枚等）を `implemented` と記載してしまい、コード実態と台帳の乖離が逆方向に拡大する。
  3. `#548` で追加された `E061` の台帳同期は行われない。

### 5.2 判断：**クローズ（Close）を推奨**

| 選択肢 | 評価 | 根拠 |
|---|---|---|
| そのままマージ | **不可** | 2 ファイルともマージコンフリクトしておりマージ不能。強行しても実態と乖離する。 |
| リベースして継続 | **不適切** | PR #847 のコミット差分は「`C136` を `implemented` に変える 2 行」のみだが、`C136` 自体が未実装である。リベースしても正しい修復にならず、さらに `main` 上では同期スクリプト自体が欠落している。 |
| **クローズ（推奨）** | **妥当** | 古いベース（#548 前）と誤った単一カード変更（`C136`）に基づく PR であり、目的である「#548 回帰の修復」を満たさない。PR #847 は閉じ、先に **#548 による大規模巻き戻りの修復方針**（`#548` の revert ＋ `E061` 再適用か、現 `main` ベースでの再同期か）を決めたうえで、最新 `main` から新規 PR で対応すべきである。 |

---

## 6. 台帳 `implementation_status` の信頼性に関する記録

現時点の `main`（`deb3e9e`）において、**`data/bga-card-base-ledger.csv` の `implementation_status` 列は信頼できない**。

1. **実装実態との大幅な乖離**: `src/registry.rs` + `src/cards/` に登録・実装済みの実行可能カードは **152 枚**（`implemented: 122`, `tested: 11`, `in_progress: 19`）あるが、台帳は **`implemented: 35`, `not_started: 805`** のみで **117 枚分の実装情報が欠落**している。
2. **仕様 JSON との不整合**: `data/bga-card-specs/` との間で **89 件の不一致**（うち 43 件は仕様 JSON ファイル自体の欠損）がある。
3. **同期・検知手段の欠落**: 台帳と仕様 JSON を Rust レジストリから機械同期する `scripts/sync_card_implementation_status.py` が `#548` で削除されており、ドリフトを自動検知・修正できない状態になっている。

**当面の運用上の注意**: `#548` の巻き戻り修復と台帳再同期が完了するまで、実装進捗の把握・未着手カードの補充計画・監査対象の選定では `data/bga-card-base-ledger.csv` の `implementation_status` を根拠にせず、`src/registry.rs`（`build_default_registry()`）と `src/cards/` の実コードを正本として確認すること。
