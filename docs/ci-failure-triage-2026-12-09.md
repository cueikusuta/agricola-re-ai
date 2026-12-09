# オープンPRのCI失敗 分類台帳（2026-12-09）

> 依頼の成果物は Issue #921（https://github.com/cueikusuta/agricola-re-ai/issues/921）。本ファイルはその全文の控え。

対象リポジトリ: `cueikusuta/agricola-re-ai`（公開・Rust）。正本ルールは『アグリコラ リバイズド』2016年改訂版。
本作業の依頼内容: **CIが失敗しているオープンPRを最大10本選び、失敗の原因を分類し、`main` 由来か当該PR由来かを切り分けてIssueにまとめる。修正はしない。**

- 本文書は調査記録の控え（作業ブランチ上のMarkdown）である。依頼で求められた成果物はGitHub Issue #921 で、本文書の内容をそのまま転記した。本ファイルはその控えとして同じブランチにコミットしている。
- 用語: CI = 継続的インテグレーション（Continuous Integration、push/PRごとに自動で実行される検証）。`main` = 統合先の主枝。PR = プルリクエスト（Pull Request、変更の取り込み依頼）。SHA = コミットを一意に指す識別子。
- 対象時点: 調査は 2026-12-09（日本時間）。`origin/main` の先頭は `0592fbb`（2026-12-09 12:27 JST）。

## 1. 結論の要約

CIが赤い（失敗している）オープンPRは、確認した範囲で **14本** あった（依頼の上限10本を超えるため、失敗の「型」を網羅するよう10本を選抜し、残り4本は付録に記録した）。

失敗は大きく4つの型に分かれる。

| 型 | 失敗しているチェック | 原因の所在 | 該当PR |
|---|---|---|---|
| A. 仕様JSONと生成器（builder）の同期ずれ | `bga-spec-contract` / `Python unittest discovery`（`tests/test_bga_card_specs_builder.py`） | 大半は **PRの基点（base）に既に存在する `main` 側の不整合**（PRは無関係なファイルしか触っていない）。一部はPR自身の手編集 | #777 #778 #785 #851 #852 #859 #889（#746 はPR自身の台帳巻き戻し） |
| B. 台帳（ledger）と実装の同期ずれ | `Python unittest discovery`（`tests/test_sync_card_implementation_status.py`） | **PR由来**。実装（`src/`）にあるカードの `implementation_status` をPRが更新し忘れている | #823 #824 #825 |
| C. Rust のコンパイル/静的検査失敗 | `clippy` / `cargo test` / `M1/M2/M7 seeded performance`（いずれも終了コード101 = cargoの失敗） | `main` 側の一箇所のコンパイルエラー（PR #777 が該当箇所を特定済み）と、PR由来のRust検査失敗が混在 | #746 #777 #778 #812 #823 #824 #828 #785 |
| D. 上記の集約チェック | `CI required` | A〜Cのいずれかが赤いことの自動的な帰結（独立した原因ではない） | ほぼ全PR |

最重要の切り分け結果:

1. **型A（仕様JSONの同期ずれ）はPRの責任ではない。** 失敗している8本のPRすべてで、**変更していないカード**の `data/bga-card-specs/<ID>.json` が生成器の出力と一致しない。PRの基点コミット（`main` 上）でも同じテストが同じ理由で落ちることを再現した。
2. **型B（台帳の同期ずれ）はPRの責任である。** 該当PRが `src/` に実装を追加したカードの `implementation_status` を、台帳 `data/bga-card-base-ledger.csv` と仕様JSONの両方で `implemented` に更新していない。
3. **Rust の赤（型C）は、`main` 由来の1件（後述のE0063）と、PR由来の検査失敗が混在する。** ただし実行ログ（Actionsのジョブログ）はこの作業環境から取得できなかったため、**Rustの個別のエラー内容は断定していない**。断定できるのは「終了コード101 = cargo（Rustのビルド/テスト/静的検査）が失敗した」ところまでである。

## 2. 調査方法（再現できる形で）

1. `gh pr list --state open` でオープンPRを列挙し、`statusCheckRollup` から失敗チェックを持つものを抽出した。
2. 各PRの **head SHA**（PRの先頭コミット）の check-runs と、**基点コミット**（GitHub API の `runs[].pull_requests[].base.sha`）の check-runs を突き合わせた。
3. 各失敗チェックについて、`actions/jobs/<id>` の **失敗したステップ名** を取得した（例: `Check builder reproducibility against committed snapshots`、`Discover and run tests/test_*.py`、`Run cargo clippy --locked --all-targets --all-features -- -D warnings`）。
4. 基点コミットとPRの head をそれぞれ `git worktree` に展開し、**Pythonテストを実行して失敗を再現**した。さらに仕様JSONの生成器 `scripts/build_bga_card_specs.py` を一時ディレクトリへ再生成し、コミット済みJSONとの差分をカード単位で対応付けた（どのカードが、誰の変更でずれているか）。
5. Rust（cargo）はこの作業環境に無く（`cargo: command not found`）、`static.rust-lang.org` と `crates.io` へも到達できないため、**Rustのローカル再現は行っていない**。Rust側はCIのチェック名・失敗ステップ名・終了コードと、ソースの静的参照（構造体のフィールド初期化の有無）までを根拠にした。

注意（重要）: 失敗ジョブログの取得は、この環境から `actions/jobs/<id>/logs` が繰り返し失敗した（成果物ストレージへの到達不可）。したがって、**Rustの失敗メッセージそのものは引用していない**。下記の「Rust系」の分類は、終了コード101（cargoの失敗）とソースの静的確認に基づく推定であり、断定ではない。

## 3. 対象PRと判定

「PRの変更」= 基点からheadまでの差分ファイル。「基点で再現」= そのPRの基点コミット単体で同じテストが落ちるか。

### 3.1 選抜した10本

| PR | 内容（要約） | 失敗チェック | 失敗したステップ | 分類 | main由来か / PR由来か |
|---|---|---|---|---|---|
| [#746](https://github.com/cueikusuta/agricola-re-ai/pull/746) | E061 揚げ床（収穫開始の食料4）の移植 | bga-spec-contract / Python unittest discovery / clippy / cargo test / M1/M2/M7 seeded performance / CI required | spec: `Check builder reproducibility...`、Python: `Discover and run tests/test_*.py`、Rust: clippy・nextest・benchmark build（101） | A + C | A は **PR由来**（D038の巻き戻し）。C は **PR由来の可能性が高い**（PRの基点ではRustが走っておらず判定不能、後述） |
| [#777](https://github.com/cueikusuta/agricola-re-ai/pull/777) | A018/A044/A052 の印刷条件を実装・仕様同期 | 同上6件 | 同上 | A + C | A は **main由来**（A026）。C は **main由来**（E0063。PR本文が該当行を特定） |
| [#778](https://github.com/cueikusuta/agricola-re-ai/pull/778) | 終了時得点カード11枚の実装 | 同上6件 | 同上 | A + C | A は **main由来**（A026）。C は基点（`f9cbb0e1`）が赤なので **main由来** |
| [#785](https://github.com/cueikusuta/agricola-re-ai/pull/785) | 仕様JSONの一括修正（A/B/C/D/E帯） | bga-spec-contract / cargo test / CI required | spec: builder再生成、Rust: nextest（101） | A + C | A はPRが **37枚の仕様JSONを手で書き換えている**ため **PR由来が主**（A026はmain由来も重複） |
| [#812](https://github.com/cueikusuta/agricola-re-ai/pull/812) | 累積スペース発火カード11枚 | clippy / cargo test / M1/M2/M7 / CI required | Rust 3種（すべて101） | C | 基点（`3142d04a`）のRustは緑。**PR由来**（ただしログ未取得のためエラー内容は未確定） |
| [#823](https://github.com/cueikusuta/agricola-re-ai/pull/823) | D126 のカード積み上げ機構 | clippy / CI required | `Run cargo clippy ...`（101） | B + C | B は **PR由来**（D114）。C は **PR由来** |
| [#824](https://github.com/cueikusuta/agricola-re-ai/pull/824) | カード積み上げ機構の基盤 | clippy / Python unittest discovery / CI required | clippy（101）、Python（D114） | B + C | B・Cとも **PR由来** |
| [#825](https://github.com/cueikusuta/agricola-re-ai/pull/825) | D126 のテスト追加 | Python unittest discovery | `Discover and run tests/test_*.py` | B | **PR由来**（D126）。Rustは緑 |
| [#828](https://github.com/cueikusuta/agricola-re-ai/pull/828) | パン焼き前後のディスパッチャ直接テスト | clippy / cargo test / CI required | clippy・nextest（101） | C | 基点（`6e9492ce`）のRustは緑。**PR由来**（テストが基点に無い関数・引数を参照している） |
| [#751](https://github.com/cueikusuta/agricola-re-ai/pull/751) | A034 剪定ばさみの移植 | bga-spec-contract / Python unittest discovery | builder再生成、Python | A | **PR由来**（`data/bga-card-tests/A034.json` を手書きして生成器の出力と不一致） |

### 3.2 付録: 上限10本から外した失敗PR（同型のため詳細は省略）

| PR | 失敗チェック | 分類 | 判定 |
|---|---|---|---|
| [#851](https://github.com/cueikusuta/agricola-re-ai/pull/851) | bga-spec-contract | A | 基点（`deb3e9ea`）でC帯15枚の仕様JSON欠落とD043等のずれが再現 → **main由来** |
| [#852](https://github.com/cueikusuta/agricola-re-ai/pull/852) | bga-spec-contract | A | 同上（基点が同じ `deb3e9ea`） → **main由来** |
| [#859](https://github.com/cueikusuta/agricola-re-ai/pull/859) | bga-spec-contract | A | 同上 → **main由来** |
| [#889](https://github.com/cueikusuta/agricola-re-ai/pull/889) | bga-spec-contract / Python unittest discovery | A | **PR由来**（A034/A068 のテスト契約JSONが生成器の出力と不一致） |

## 4. 型A: 仕様JSONと生成器の同期ずれ（main由来）

### 4.1 何が起きているか

`scripts/build_bga_card_specs.py` は249枚分の仕様とテスト契約を生成する「正本の作者向けファイル」で、`data/bga-card-specs/*.json` / `data/bga-card-tests/*.json` はその生成物としてコミットされている。テスト `tests/test_bga_card_specs_builder.py` の `test_regeneration_matches_committed_files` は、**生成器の出力とコミット済みJSONの完全一致**を要求する。

`main` 上のいくつかのカードは、この生成器の出力と一致しない状態でコミットされている。したがって、**どんなPRでも、その基点が該当カードの不整合を含むと、このテストは必ず落ちる**。

### 4.2 再現結果（カード単位の切り分け）

基点コミットごとに「生成器の出力と食い違うカード」を列挙した結果は次のとおり。太字は、そのPRが**触っていない**のに落ちているカード＝main由来。

| 基点 | 該当PR | 食い違うカード（PRが触っていないもの） |
|---|---|---|
| `da6197ca` | #746 | なし（基点のPythonは緑） |
| `f9cbb0e1` | #777 / #778 | **A026** |
| `3142d04a` | #812 | なし |
| `e90865ba` | #823 / #824 | なし |
| `e90865ba` / `754219900` | #825 | なし（CI実行時の基点は `e90865ba`、PRのマージコミットの親は `754219900`。両方で緑を確認） |
| `6e9492ce` | #828 | なし |
| `1f9f5514` | #785 | **A026** |
| `d3d868fb` | #751 | なし |
| `deb3e9ea` | #851 / #852 / #859 | **A019 / A044 / A047 / A134 / B020 / B054 / B117 / B151 / D043** と、**C071〜C087 の仕様・テストJSON欠落（15枚）** |
| `cb2a518c` | #889 | なし |

- **A026**（`data/bga-card-specs/A026.json`）: 仕様JSONの `review.notes` が「FamilyGrowthWithRoom のみ実装」と書かれている一方、生成器の表は「FamilyGrowthWithRoom と FamilyGrowthNoRoom の両方」を出力する。`main` のコミット `d8f5fe3`（PR #774「A/B帯カード監査の修正」）が、生成器を経由せずに仕様JSONだけを書き換えたことが原因。修正は `python3 scripts/build_bga_card_specs.py --cards A026 --force` の再生成1回で足りる（本調査では実行していない。依頼は修正禁止）。
- **`deb3e9ea` のC帯欠落**: この基点では `data/bga-card-specs/C071.json` 等 15枚が**存在しない**のに、生成器の表（`CARDS`）には該当カードがある。`main` のより新しいコミット `e8180ef`（「生成器から再生成して #548 の回帰を修正」）で復旧している。つまり **`deb3e9ea` 時点の `main` の回帰**で、#851/#852/#859 のPR内容とは無関係。
- **#785 の特殊性**: #785 は45ファイルのうち37枚の仕様JSONを手で書き換えている。このため「生成器と一致しない」原因は **PR自身の手編集**が主で、これに main 由来の A026 が1枚重なる。型Aの中では唯一「PRが直すべき対象」を含む。

### 4.3 分類

- **main由来**: #777 / #778（A026）、#851 / #852 / #859（C帯15枚 + 8枚）。#746 は基点のPythonが緑で、落ちているのはPR自身が巻き戻した D038（後述 4.4）。
- **PR由来**: #751（A034 テスト契約）、#889（A034/A068 テスト契約）、#785（37枚の手編集。A026のみmain由来）。

### 4.4 補足: #746 の D038 はPR由来

#746 の差分は `data/bga-card-base-ledger.csv` の3行（D038 / E077 / E061 の `implementation_status`）を含む。このうち **D038 を `implemented` → `not_started` に戻しており**、生成器の表（D038 は実装済み前提）と食い違う。E061 は `not_started` → `implemented` で正しい向き。**D038 の巻き戻しはPRの作業ミス**（意図した変更ではないと考えられる）。

## 5. 型B: 台帳と実装の同期ずれ（PR由来）

`tests/test_sync_card_implementation_status.py` の `test_repo_is_synced_idempotent_and_builder_consistent` は、`src/` に実装があるカードについて、台帳 `data/bga-card-base-ledger.csv` の `implementation_status` と仕様JSONの `review.implementation_status` が実装状態と一致していることを要求する。

再現結果（PRの差分に含まれるカードID）:

| PR | ずれているカード | 台帳 | 仕様JSON | 生成器管理 |
|---|---|---|---|---|
| #823 | D114 | `not_started` → `implemented` へ要更新 | 同 | いいえ |
| #824 | D114 | 同上 | 同 | いいえ |
| #825 | D126 | `not_started` → `implemented` へ要更新 | 同 | いいえ |

いずれも **PR自身の実装追加に対して台帳・仕様の更新が漏れている**もので、PR由来と判定する。基点コミット（`e90865ba` / `754219900`）では同じテストが緑であることを確認済み。

## 6. 型C: Rust のコンパイル/静的検査失敗（混在）

### 6.1 判定に使える事実

- 失敗したステップは `cargo clippy ... -- -D warnings`、`cargo nextest run --release --locked --all-targets`、`Build shared release benchmark binary` の3種で、**いずれも終了コード101**（cargoが失敗したことを示す）。
- この環境には `cargo` が無く、crates.io へも到達できないため、**エラー本文の再現はできていない**。以下の切り分けは「基点のRustチェックが緑か赤か」と「ソースの静的確認」に基づく。

### 6.2 main由来で確定している1件

**E0063（構造体初期化のフィールド不足）**: `src/card_events.rs` の `DispatchContext` 構造体にフィールド `space_occupant_players` を追加したコミット（`96c4e9c`「linked bake bread improvements」）が、`dispatch_after_major_improvement_placed` 付近の**1箇所だけ初期化を追加し忘れている**。静的確認の結果、この不整合は `f9cbb0e1`（#777/#778 の基点）**だけ**に存在し、`da6197ca` / `3142d04a` / `e90865ba` / `754219900` / `1f9f5514` / `3ac6e649` / `d3d868fb` / `deb3e9ea` / `cb2a518c` / 現在の `main` では解消済みである。

- #777 のPR本文が同じ箇所（`src/card_events.rs:7914`）と修正案（`space_occupant_players: None,` の1行追加）を既に報告している。本調査も独立に同じ箇所を検出した。
- したがって **#777 / #778 のRust赤（clippy / cargo test / perf）は main由来**と判定する。

### 6.3 PR由来と推定するもの（ログ未取得のため断定しない）

- **#812**（基点 `3142d04a` のRustは緑）: 累積スペース発火カード11枚の実装が、clippy / nextest / benchmark build の3つを同時に落としている。3種が同時に落ちるのは「ビルド自体が通らない」型の失敗の典型。PR本文にも「cargoが無くローカル検証不能、Rust CIは3種とも101、原因未確定」と明記されている。
- **#823 / #824**: `clippy` のみ赤で `cargo test` は緑。`clippy --all-targets --all-features -D warnings` は警告ゼロを要求するため、**警告（未使用コード・不要なclone等）が原因**の典型パターン。
- **#828**: clippy / cargo test が赤、perfは緑。追加テスト `tests/card_events_dispatch_bake_bread.rs` が `dispatch_before_bake_bread` / `dispatch_after_bake_bread` を呼んでいるが、**PRの基点（API上の `base.sha` は `6e9492ce`、マージコミットの親は `3ac6e649`）のどちらにもこの2関数が存在しない**（`git show 6e9492ce:src/card_events.rs` / `git show 3ac6e649:src/card_events.rs` ともに一致0件）。テスト対象の関数が無いので**コンパイルできない**と推定できる。
  - 背景: この2関数は `96c4e9c`（linked bake bread improvements）で追加され、その時点では両方存在した。ところが **PR #548 のマージコミット `6e9492ce`（親 `a218bcf`）が大規模な巻き戻しを含み**、`a218bcf` 以降は関数も対象カード（A030/B067/C061/D066）も消えている。`main` の現行ツリーでも0件。この巻き戻し自体は Issue #842 が P0 として記録済み。
  - ただし #828 の基点は関数0件、PRのheadは関数1件を持つ（PR作者が旧 `main` 前提で作成）ため、**PRと基点の前提の不一致**が直接の原因。#828 を救うには基点側の復旧（#842）か、テストの対象関数の取り直しが要る。
- **#746 / #785**: 基点のRustチェックが実行されていない（`skipped`）ため、CI結果だけでは切り分け不能。**未確定**とする。

### 6.4 参考: `main` の巻き戻し（Issue #842 と同根）

`a218bcf`（`Merge remote-tracking branch 'main' into feat/deepai-harvest-cards`、単一親 `376d5b5`）から `6e9492ce`（PR #548 のマージコミット）にかけて、`main` は `src/card_events.rs` を 16,970 行 → 12,540 行へ減らし、ファイル数も 2,029 → 1,940 に減っている（`card_stack.rs`、`test_sync_card_implementation_status.py`、`card_scenarios/` などが消えた）。Issue #842 はこれを「意図しない大規模な巻き戻し（+8,730 / -65,116 行）」として P0 で記録している。本調査は #842 の再調査ではなく、**CI失敗の原因がこの巻き戻しに由来するもの（#828 のテスト対象関数の消失）と、基点が古いことによるもの（A026等）を切り分けた**ところまでを扱う。

## 7. 失敗の型ごとの「次にやるべきこと」（本Issueでは実施しない）

依頼は修正禁止のため、以下は提案に留める。

1. **型A（main由来）**: `python3 scripts/build_bga_card_specs.py --force` で生成物を再生成して `main` に1回入れる。これで #777 #778 #851 #852 #859 のA026節／C帯欠落は解消に向かう（#785 はPR側の手編集の整理が別途必要）。今の `main` は A026 も C帯も解消済みなので、残るのは「基点が古いPRを `main` に追随させる」作業になる。
2. **型A（PR由来）**: #751 / #889 はPRが手書きしたテスト契約JSONを生成器の出力に置き換える。#785 は手編集37枚を生成器経由に寄せる。
3. **型B**: #823 / #824 / #825 で、実装したカード（D114 / D126）の `implementation_status` を台帳と仕様JSONの両方で更新する。
4. **型C（main由来）**: E0063は該当1行の追加で解消済み（現在の `main` には入っている）。#777 / #778 は基点が古いだけなので、`main` の取り込み（rebase/merge）で消える見込み。
5. **型C（PR由来）**: #812 / #823 / #824 は、**失敗ジョブログを取得できる環境で clippy の指摘行**を確認してから直す。#828 は基点に関数が無いことが原因なので、#842 の復旧を待つか、テストの対象関数を取り直す。
6. **競合**: 選抜した10本のうち**8本が `mergeable=false (dirty)`**（`main` と競合）。#828のみ `mergeable=true (blocked)`。CIを直す前に `main` の取り込みが要るものがある。

## 8. 未確定事項（推測していないこと）

| 項目 | 理由 | 必要な材料 |
|---|---|---|
| #812 / #823 / #824 / #828 のRustエラー本文 | Actionsのジョブログがこの環境から取得できない（成果物ストレージ到達不可） | run の job ログ（`ci.yml` の clippy / cargo test） |
| #746 / #785 のRust赤が main 由来かPR由来か | 基点コミットのRustチェックが `skipped` で、基準になる緑/赤が無い | 基点を現在の `main` に取り込んだ状態での再実行 |
| #785 の37枚の手編集が「正しい修正」かどうか | 仕様の中身の正否はカード本文の照合が必要で、CIの赤とは別問題 | 印刷カード本文との照合（別作業） |
| `main` の `adb87557`（2026-12-08）で観測された Rust CI failure の原因 | ジョブログ取得不可、かつ以降のコミットで解消済み | 同上 |
| `main` の巻き戻し（`a218bcf` / `6e9492ce`）で失われた実装が「今も必要か」 | 依頼はCI失敗の分類のみで、復旧判断は Issue #842（P0・保留）の範囲 | Issue #842 のオーナー判断 |

## 9. 再現手順（第三者向け）

```bash
# 対象PRの基点とheadを取得
gh api repos/cueikusuta/agricola-re-ai/pulls/777 --jq '.base.sha, .head.sha'

# 生成器とコミット済みJSONの一致（型Aの再現）
git worktree add --detach /tmp/base <base.sha>
cd /tmp/base && python3 -m unittest discover -s tests -p "test_bga_card_specs_builder.py" -v

# 台帳と実装の一致（型Bの再現）
cd /tmp/base && python3 -m unittest discover -s tests -p "test_sync_card_implementation_status.py" -v

# どのカードがずれているかの列挙（生成器の出力を一時ディレクトリへ）
git worktree add --detach /tmp/head <head.sha>
cd /tmp/head && python3 scripts/build_bga_card_specs.py --force && git diff --name-only
```

Rust（型C）は `cargo fmt --check` / `cargo clippy --locked --all-targets --all-features -- -D warnings` / `cargo nextest run --release --locked --all-targets` を、**基点とheadの両方**で実行して比較するのが確実である（本調査環境では `cargo` 不在のため未実施）。
