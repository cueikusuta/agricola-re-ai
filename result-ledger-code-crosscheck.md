# 台帳 `data/bga-card-base-ledger.csv` の `implementation_status` と main のコード実態の照合結果

担当: Arena Agent。ブランチ `arena/723d02ca-agricola-re-ai`（基点 `8f8ca71`）。
成果物: 本ファイル + `data/bga-card-base-ledger.csv` の修正（`implementation_status` 列のみ）。
方針: **台帳ではなくコードを正とする**。PRは作成まで行い、**マージしない**。`target/` は含めない。検証は GitHub Actions（`ci.yml` / `pipeline-gates.yml`）主体、ローカルは仕様・台帳・ブロッカーの Python ゲート3本のみ。

## 0. 方法と前提

### 0-1. 比較の基準

- コードの「今の姿」として GitHub 上の `main` を参照した。`gh api repos/cueikusuta/agricola-re-ai/commits/main` は `0592fbb6107f7fedc9492bbaf1f5d2088d6bfe21`（2026-12-09T03:27:34Z, "Merge pull request #626"）を返し、ローカル `origin/main` と先頭 SHA が一致することを確認した。
- ローカルのクローンは depth 1 の shallow で、ブランチ基点 `8f8ca71` との共通祖先が存在しない（`git merge-base` が失敗）。このため履歴ベースの比較は避け、ファイル単位で `git show origin/main:<path>` による比較を行った。
- `data/bga-card-base-ledger.csv` は基点 `8f8ca71` と `origin/main` で byte 同一（`git diff HEAD origin/main -- data/bga-card-base-ledger.csv` が無出力）を確認した。よって本PRの diff は本修正分だけになる。
- 仕様JSON（`data/bga-card-specs/*.json`）は本PRでは一切変更しない（§5）。

### 0-2. 判定方法

1. `src/` 配下のカード定義（`CardDefinition { id: "XXXn" }` または `card("XXXn", ...)`／band ビルダー／`presets.rs`）を正とする。IDリテラルの出現だけではなく、定義体の有無を確認した。
2. 各カードが宣言する `CardEffect` に対応する本実装のハンドラ（テスト限定のダミーや `Ok(EffectResult::Resolved)` のみの dormant no-op は「実装済み」としない）と、本経路の配線の到達可能性を確認した。本経路の代表: `model.rs` の round start → `dispatch_start_round`（`card_events.rs`）、`dispatch_play`（CardPlayed 系 Before/After）、`dispatch_after_worker`（WorkerPlaced 系）、Harvest系（`harvest.rs` の FeedingPlan 等）。
3. dormant / 未配線 / 部分実装は `in_progress` とする。逆方向（台帳が `implemented` だがコードに見当たらない）も検査した。
4. 開いているPRとの重複は、open の 144 PR のうち `data/bga-card-specs/*.json` または台帳に触る 87 PR について、GitHub compare API（`compare/main...refs/pull/N/head`）で取得した merge-base からの差分で調べた（ローカル ref 名 `pf-N` は分析専用で、push していない）。

### 0-3. 限界と注意

- shallow クローンのため履歴の連続性は検証できない。ただし `main` の先端は GitHub API とローカル ref で一致を確認済み。
- ローカル `origin/main` はブランチ基点 `8f8ca71` との間に共通祖先が無い（force-push による履歴書き換えの可能性）。本PRの diff を main のIRに正確に乗せるため `git diff HEAD origin/main -- data/bga-card-base-ledger.csv` で対象ファイルが byte 同一であることを確認した。仕様JSONや `src/` はこの手法では完全性を保証できない（本PRは `data/` のうち台帳CSVと本報告のみを変更する）。
- 81枚（B106/C072/D070を除く）の判定根拠は前回の照合結果を踏襲したものであり、本セッションでは `git show origin/main:<path>` による一次確認（定義の存在・ハンドラ形跡・RoundStart / CardPlayed / Harvest 等の本経路への到達）に留まる。端的な突き合わせ（印刷カード本文との読み合わせ、全ハンドラのセマンティクス精査）は行っていない。
- 「`not_started` ∧ IDリテラルが `src` に出現」の機械的一次検出（§4）については、個々のハンドラの動作検証までは行っていない。
- カード本文の印刷値との読み合わせ、及び仕様JSONとの突合は別タスク。本PRは台帳の実装フラグのみを扱う。
- BGA / cloudfree.jp の外部一次出典への再照合は本タスクでは行っていない。

## 1. サマリ

| 項目 | 変更前（基点 8f8ca71） | 変更後 |
|---|---|---|
| `not_started` | 794 | 706 |
| `implemented` | 46 | **130**（+84） |
| `in_progress` | 0 | **4**（+4） |
| 変更行数 | — | 88（`implementation_status` 列のみ） |

- 840行・32列・行順は変更前と完全一致。BOM（`EF BB BF`）と CRLF（841行、bare LF 0）を保持。変更した列は `implementation_status` のみ（他列差分 0）。
- 逆方向（台帳が `implemented` / `in_progress` だがコードにIDが見つからない）は **0件**。
- 仕様・台帳・ブロッカーの Python ゲート3本は全て `errors: []` / `problems: []` で通過（§6）。

## 2. 本PRで台帳を変更したもの（88行）

### 2-1. `not_started` → `implemented`（84枚）

全84枚を定義＋ハンドラ＋到達可能な本経路で確認した（本セッションでは B106 / C072 / D070 を個別に再確認。残る81枚は前回の照合〔registry・ハンドラ・wiring 監査〕の判定を踏襲したが、今回の shallow-化以降は同一バイトの検証は再実施していない。この点は §0-3 を参照）。

- A帯15: A015 A018 A021 A023 A024 A025 A026 A085 A087 A091 A095 A115 A118 A135 A149
- B帯12: B015 B019 B021 B026 B048 B068 B087 B090 B091 **B106** B108 B131
- C帯20: C008 C014 C019 C025 C028 C031 C033 C041 C047 C049 **C072** C092 C107 C113 C115 C120 C131 C138 C144 C148
- D帯20: D004 D005 D006 D007 D016 D028 **D070** D100 D105 D109 D118 D131 D133 D144 D155 D158 D160 D163 D166 D168
- E帯17: E007 E008 E019 E027 E031 E038 E051 E052 E056 E060 E073 E074 E091 E130 E131 E141 E162

**B106 / C072 / D070** は初回スキャン後に定義＋ハンドラ＋本経路の配線を再確認して `implemented` に入れた（B106: RoundStart → `dispatch_start_round` 内で `handle_start_round_gain_if_goods_on_round_spaces` を実装済みかつ配線済み。C072: `OnPlayGrantAction` が `dispatch_play` の Before フェーズ本経路で処理済み。D070: `harvest.rs` の `FeedingPlan::d070_manure_fields` → `execute_d070_manure` で本経路済み）。

### 2-2. `not_started` → `in_progress`（4枚）

| ID | 名称（台帳の `card_name_ja`） | 配線状況 | 理由 |
|---|---|---|---|
| E026 | 日時計 | `WorkPhaseEndOfferSow` の定義とテストはあるが、`EventKind::WorkPhaseEnd` を発火する production 経路が存在しない（`dispatch_work_phase_end` は `card_events.rs` のコメント内言及のみ） | 効果が実ゲームで発火しない |
| E087 | 改築名人 | 同上（`WorkPhaseEndOfferRenovate`） | 同上 |
| B097 | 学者 | RoundStart 経路には乗る（`dispatch_start_round` に `handle_start_round_play_card_if_stone_house` の呼び出しあり）が、ハンドラ本体は設計上の no-op（選択肢を dispatcher で表現できない。PR #385 finding (c)） | 毎ラウンド無効な効果だけが走る状態 |
| C059 | シュナップス蒸留所 | 給餌フェーズの「野菜1 → 5飯」のみ配線（`harvest.rs` の `c059_cook` 処理）。終了時得点（5野菜で1点／6野菜で2点）は未配線。残作業は開いている **PR #546**（`feat(cards): C059 シュナップス蒸留所の終了時得点を実装`）が所有 | 効果の半分だけが動作 |

`in_progress` はいずれも「コードに着手済みだが、そのままでは実ゲームで効かない／半分しか動かない」状態であり、台帳の `implemented` とすべきでないと判断した。

## 3. 逆方向の食い違い（台帳 `implemented` → コードに無い）

**0件**。変更後 `implemented` 130枚すべて、および `in_progress` 4枚すべてのIDリテラルが `origin/main` の `src/` に存在する。

## 4. 台帳は未着手のまま残る食い違い（コードには定義相当がある）129件

「`not_started` のまま残る」ものの中に `src/` にIDリテラルが出現するものが129件ある。理由を3区分して、**本PRでは変更せず**記録のみとする。

### 4-1. 開いているPRが台帳行の編集を所有している 107件

下表のPRが共通祖先からの差分で該当カードの台帳行に対する `implementation_status` 遷移を含むことを確認した。本PRはこれらに触れない。

| PR | 枚数 | カード |
|---|---|---|
| #613 | 21 | C002 C004 C005 C006 C007 C013 C017 C055 C063 C064 C066 C067 C068 C076 C083 C106 C111 C116 C141 C142 C147 |
| #614 | 11 | E001 E006 E024 E032 E034 E035 E107 E111 E113 E117 E118 |
| #615 | 13 | A008 A052 A062 A066 A068 A099 A101 A104 A106 A112 A117 A140 A153 |
| #616 | 13 | D009 D012 D026 D030 D032 D034 D035 D054 D061 D063 D065 D081 D084 |
| #617 | 17 | B005 B006 B007 B009 B037 B054 B071 B073 B105 B117 B122 B132 B143 B151 B153 B154 B160 |
| #618 | 14 | A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157 |
| #619 | 7 | B016 B058 B060 B064 B114 B135 B144 |
| #682 | 2 | B055 E110 |
| #746 | 2 | D038 E061 |
| #773 | 1 | C026 |
| #809 | 4 | C090 C091 D090 D112 |
| #811 | 2 | A037（#618と重複） B128 |
| #812 | 1 | C015 |

延べ108枚（A037 は2PRにまたがるため重複1件。実質107件）。これらのPRはいずれも基点が古く、表示上の遷移方向は概ね `not_started → implemented` で本PRと同方向だが、台帳を確定させる変更は各PR側の責務であり、本PRは作業の重複を避けるためスコープから外す（依頼の留意事項「既存の開いているPRと重なる仕事はしない」に従う）。

### 4-2. 開いているPRによる台帳遷移は確認できないが、本PRの検証範囲外 14件

A001 A002 A031 A109 B002 B003 B008 C020 C075 C082 C140 D020 D062 E115

IDリテラルは存在するが、定義＋ハンドラ＋本経路の到達可能性までの確認はしていない。台帳は未着手のまま残す。カード単位の検証PRで `implemented` / `in_progress` を確定させることを推奨する。

### 4-3. IDは `src` に出現するがカード定義の形がない 8件

A004 B001 C001 D001 D072 E058 E112 E168

テストヘルパー・補助関数・コメントなど、カード定義以外の出現。台帳は未着手のままとする。

### 4-4. ファイル全体書き換えPRとの兼ね合い

`data/bga-card-base-ledger.csv` をファイル全体で書き換える開いているPR（#751 / #889 / #908）は、main との差分としてそれぞれ 9〜14行の `implementation_status` 遷移を含むが、**本PRの88行とは交差しない**。ただし両者が併存するとコンフリクト解消が必要になる点に注意（§8）。

## 5. 仕様JSON（main）との食い違い（本PRでは変更しない）

変更した88行の `implementation_status` を仕様JSON（`git show origin/main:data/bga-card-specs/<ID>.json`）と突き合わせると:

| 仕様側の値 | 枚数 | カード |
|---|---|---|
| `implemented` | 60 | 残り全件 |
| `not_started` | 22 | A021 B068 B097 B106 C008 C014 C031 C033 C047 C107 C113 C138 C144 D004 D006 D007 E007 E008 E026 E073 E087 E091 |
| `tested` | 4 | A118 C072 C092 D005 |
| `in_progress` | 2 | A135 C059 |

- タスク指示（「判定は台帳ではなくコードを正としてください」）に従い、台帳はコードに揃えた。仕様JSONの更新は各カードの実装PRで行う運用であるため、本PRには仕様を含めない。
- PR #599（開）は `review.status` と定義のみを変更し、本タスクの変更セットの `implementation_status` は merge-base と head で同一であることを確認した。E141（約38件のPRが `partial→bga_checked`）・E162（87件のPRすべてが `bga_checked→needs_resolution`）は台帳行ではなく仕様側 `review.status` の話であり、本PRの判断には用いない。

## 6. 検証結果

- `python3 scripts/validate_bga_card_specs.py` → `errors: []`（`cards_with_test_contracts: 815`）
- `python3 scripts/validate_card_catalog.py` → `errors: []`, `error_categories: {}`
- `python3 scripts/card_verification_blockers.py` → `problems: []`, `register_holds: true`
- BOM保持 / CRLF 841 / bare LF 0 / 32列一致 / 行順一致 / 変更列は `implementation_status` のみ
- base（8f8ca71）: `not_started` 794 / `implemented` 46 → 変更後: `not_started` 706 / `implemented` 130 / `in_progress` 4

## 7. 既存PRとの重複回避の監査

- 調査対象: open の 144 PR のうち、`data/bga-card-specs/` または台帳に触るもの **87件**（`gh pr list --repo cueikusuta/agricola-re-ai --state open --limit 300` で取得）。
- merge-base からの差分で `implementation_status` を本セットと逆方向に変更するものは **見つからなかった**。
- PRs #729–#847（ポートバッチ）は A021 を `not_started → implemented` に変更しており同方向（古典基点）だが、いずれも台帳の同列を反対方向に変えるものは無い。
- 台帳に直接触れる open PR のうち本セットと交差するのは **C059（残作業を PR #546 が所有）** のみで、これは台帳 `in_progress` として記録するに留めた。
- 分析用のローカル ref（`pf-*` / `pr-599-tmp` 等）は push しておらず、本PRの commit にも含まれない。

## 8. 次のアクション

1. 本PRのレビュー → Actions のゲート（`ci.yml` / `pipeline-gates.yml`）が通ることを確認（**マージしない**。マージはレビュアの判断）。
2. §4-2 の14件・§4-3 の8件をカード単位で精査し、`implemented` / `in_progress` 化する別PR（または該当PRへ台帳修正を提案）。
3. §5 の仕様 `implementation_status` の未同期（`not_started` 22枚）と `tested` 4枚の扱いを、仕様管理側のPRとして起こす。
4. #751 / #889 / #908 のファイル全体書き換えPRのマージ順に注意（本PRより先にマージされると競合解消が必要）。

## 付記

- 一次検出 `ns ∧ IDリテラル出現` = 136枚（台帳変更前の作業ツリー）。うち78枚を初期 flip とし、その後の精査で B106・C072・D070 を `implemented` に追加、E026・E087・B097 を `in_progress` に変更、最終的に `implemented` 84枚・`in_progress` 4枚の88枚を flip 対象とした。
  - 初期 flip の棄却理由: B097 / E026 / E087（dormant: §2-2）、B106（初期は「定義のみ」と誤判定して除外）、C059（開いている PR #546 と交差するため初期除外 → 精査で部分実装と確定し `in_progress` 化）。
  - A149 / B048 / B087 / B131 / C025 / C131 は当初、PR #599 が台帳に波及する懸念から除外したが、PR #599 は `implementation_status` を変更しない（§5）ことを `compare/main...refs/pull/599/head` の merge-base（`ec0820d`）での再検証で確認したため、flip 対象に戻した。
- 変更後の残差 `ns ∧ IDリテラル出現` = 129件で、内訳は §4-1（107）+ §4-2（14）+ §4-3（8）。
- 本セッションでローカル `origin/main` は depth 1 の shallow かつブランチ基点と履歴が切れており、GitHub compare API（`compare/main...refs/pull/599/head` → merge-base `ec0820d`, 64ファイル）経由でしか履歴関係を確認できなかった。分析には `git show origin/main:<path>` と GitHub API のみを用いた。
