# 全840枚の仕様・実装・テスト・不足語彙一覧

確認基準日: 2026-12-09<br>
対象スナップショット: `origin/main` / `697e6efb98d6`

## 目的と範囲

A〜E各168枚、合計840枚について、仕様JSONの確認状態、コード上のカードID記載、台帳と仕様JSONそれぞれの実装状態、テスト契約JSON、Rustテスト関数内のカードID記載、および既存の語彙検出器が見つける不足項目を同じ一覧で照合する。カードのルール本文や画像は収録せず、カードの実装・仕様・テスト変更も行わない。

ここでいう「語彙」はカード効果仕様JSONで使われる発動時点・条件・操作の識別名を指す。「Rust」は本リポジトリの実装言語、「JSON」は機械可読な構造化データ形式である。`review.status` はBGA向けの仕様確認度で、Lookout公式ルールとの照合済みを意味しない。

## 集計

| 対象 | 件数 | 判定方法 |
|---|---:|---|
| 全カード | 840 | A〜E各168枚の基本台帳ID |
| 仕様JSON | 816 | `data/bga-card-specs/` にカード別JSONあり |
| 仕様JSONなし | 24 | 基本台帳IDとの差分 |
| 本番RustソースにカードID記載あり | 267 | `scripts/analyze_card_unlocks.py` のID抽出を `src/` 全体に適用し、コメントと `#[cfg(test)]` 項目を除外 |
| 本番RustソースにカードID記載なし | 573 | 840枚から上記の機械抽出IDを差し引いた数 |
| 台帳の実装状態 | `implemented` 46 / `not_started` 794 | `data/bga-card-base-ledger.csv` の値。コード実態と一致しない |
| 仕様JSONの確認状態 | `bga_checked` 504 / `needs_resolution` 297 / `partial` 15 / JSONなし 24 | 仕様JSONの `review.status` |
| 仕様JSONの実装状態 | `implemented` 127 / `in_progress` 21 / `tested` 17 / `not_started` 651 | 仕様JSONの `review.implementation_status`。コードID検出とは別の自己申告値 |
| テスト契約JSON | 815枚 / 2020ケース | `data/bga-card-tests/` のカード別契約とケース数 |
| Rustテスト関数本体にID記載あり | 258枚 | `src/` と `tests/` の各テスト本体に大文字小文字を区別したID形式の文字列があるか（コメント内も数える） |
| 語彙不足を検出 | 405枚 / 313識別名 / 687枚・語彙の組 | 本番RustソースID記載なしのカードに対し、効果仕様JSON中の語彙を既存検出器で照合 |
| 語彙状態を判定できない | 92枚 | 本番RustソースID記載なしで仕様JSONなし、または `effects: null` |
| 効果欄の定義はあるが不足語彙検出なし | 76枚 | `effects: []` または現検出器が不足語彙を見つけない。仕様・実装が正しいことを保証しない |

### デッキ別内訳

| デッキ | 全体 | 本番RustソースID記載あり | 仕様JSON | テスト契約JSON | Rustテスト関数ID参照 | ソースIDなし・不足語彙検出あり | ソースIDなし・語彙未判定 |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 168 | 72 | 168 | 168 | 72 | 75 | 4 |
| B | 168 | 64 | 168 | 168 | 62 | 96 | 1 |
| C | 168 | 53 | 155 | 154 | 50 | 63 | 19 |
| D | 168 | 41 | 168 | 168 | 42 | 76 | 43 |
| E | 168 | 37 | 157 | 157 | 32 | 95 | 25 |

### 実装状態の不一致とテスト上の注意

- 台帳は実装済み46枚としていますが、`src/` のID抽出は267枚です。台帳が `not_started` なのにソースIDが見つかるカードは221枚あります。台帳の `implementation_status` はコード実態の判定元として使えません。
- 仕様JSONでは `not_started` 651枚ですが、そのうち107枚でソースIDが見つかります。`in_progress` は16/21枚、`tested` は16/17枚、`implemented` は127/127枚でソースIDが見つかります。一方、仕様JSONが `in_progress` でもソースIDがないカードは5枚、`tested` でもソースIDがないカードは1枚です。
- ソースIDの出現は実装の存在を確認する手掛かりにすぎず、カード定義が通常のゲーム経路から到達可能であること、効果が仕様どおりであること、カードプールに含まれることまでは証明しない。未接続・休眠・部分実装をこの一覧だけで区別できない。
- テスト契約JSONは815枚分あります。仕様JSONの `review.test_case_ids` と契約JSONのケースID集合が一致しないカードは 7枚（`B097`, `B101`, `B106`, `B109`, `B110`, `B112`, `B120`）。これはID対応の差異であり、テスト実行結果ではない。
- Rustテスト列はテスト関数本体にカードID形式の文字列があるテスト関数の数を機械的に数える。コメント内の一致も含み、関数名は対象外。特定の挙動を検証する assertion の十分性・成功・網羅性は確認していない。仕様JSONのテスト契約とは独立して表示する。

## 不足語彙の集計（本番RustソースID記載なしの573枚）

現行検出器は本番RustソースにID記載のない573枚に限定して集計し、そのうち405枚で不足語彙を検出、313種類（`<unspecified>`を含む。名前のある識別名は312種類）、延べ687枚・語彙の組を報告する。残る92枚は仕様JSONがないか `effects: null` なので語彙を判定できない。残る76枚は効果欄が空、または現検出器で不足が見つからない。カード別一覧の「不足語彙」列はソースIDの有無で絞らず、仕様がある全カードについて検出結果を表示するため、ソースID記載ありのカードにも検出語彙が記載されることがある。行単位の列値をこの573枚限定の集計や上位20項目へ加算してはならない。

`<unspecified>` は不足語彙の通常の識別名ではなく、`operation: other` に `params.kind` がない仕様を検出器が代替表示したもの。これを独立エンジン機能として数えないこと。

| 順位 | 区分 | 検出名 | 該当カード数 |
|---:|---|---|---:|
| 1 | other.kind | &lt;unspecified&gt; | 55 |
| 2 | other.kind | `place_on_round_spaces` | 41 |
| 3 | operation | `grant_action` | 34 |
| 4 | other.kind | `choice` | 31 |
| 5 | trigger | `round_end` | 19 |
| 6 | predicate | `round_in` | 13 |
| 7 | predicate | `round_space_has_placed_good` | 11 |
| 8 | predicate | `action_space_name` | 10 |
| 9 | predicate | `other_player_only` | 10 |
| 10 | operation | `plow_field` | 10 |
| 11 | trigger | `after_renovation` | 9 |
| 12 | trigger | `after_room_construction` | 8 |
| 13 | trigger | `any_time` | 7 |
| 14 | predicate | `round_space_has_marker` | 7 |
| 15 | other.kind | `substitute_cost` | 6 |
| 16 | predicate | `worker_on_space` | 6 |
| 17 | trigger | `after_work_phase` | 6 |
| 18 | predicate | `sow_unconditional` | 6 |
| 19 | trigger | `before_bake_bread` | 5 |
| 20 | trigger | `before_worker_space` | 5 |

この表は `scripts/analyze_card_unlocks.py` と同じ順序（該当カード数の降順、単独で解放するカード数の降順、区分・識別名の昇順）で上位20項目を示す。同数の項目はこの規則で並べる。全カード別の検出結果は後掲一覧の「不足語彙」列に記録する。語彙の不足を人間が解釈して新規語彙に統合した結果ではない。

## 判定方法と限界

1. 対象IDは `data/bga-card-base-ledger.csv` の840行（A〜E各168枚）を基準とし、IDの欠落・重複がないことを確認した。
2. 仕様状態は `data/bga-card-specs/<ID>.json` の有無と `review.status` から取得。実装状態は仕様JSONと基本台帳の値を別列で保持し、両者の食い違いを解消・上書きしない。
3. 本番RustソースIDの有無は `scripts/analyze_card_unlocks.py` の `extract_implemented_card_ids` に `src/` 全体を渡して抽出する。抽出器はコメントと `#[cfg(test)]` 項目を除き、カードID形式の文字列を集める。この一覧では抽出IDの有無を記録するが、カード定義・通常経路への接続・効果の忠実性までは保証しない。
4. テスト契約JSONはファイルと `cases` 件数を数え、仕様JSONの `review.test_case_ids` とケースIDを集合で比較。Rustテストは `src/` と `tests/` の各 `#[test]` / `#[tokio::test]` 関数本体を括弧対応で切り出し、大文字小文字を区別する正規表現 `\b[A-E]\d{3}\b` に一致するカードIDを数える。コメント内の一致も含め、関数名の一致は含めない。これはソース上の言及数であり、実行結果や挙動検証の評価ではない。
5. 不足語彙は同スクリプトの `find_missing_vocabulary` と `SUPPORTED_TRIGGERS`、`SUPPORTED_OPERATIONS`、`SUPPORTED_PREDICATES`、`SUPPORTED_OTHER_KINDS` を使用。別名トリガーの正規化もスクリプトに従う。調査器は仕様の trigger、condition/precondition の predicate、step の operation、`other.kind` を照合する。
6. 現検出器は仕様JSONに書かれた値だけを対象とし、未記載・不明のルール解釈を推定しない。また、パラメータの妥当性、発火点の実配線、カードの合法性、第三者情報との照合はこの集計から判定できない。したがって「検出なし」は実装可能・実装済みの意味ではない。
7. 本文はカード本文・画像・公式PDFの複製を含まない。カード挙動の公式判定や人数別適格性の再審査を行う資料ではない。

### 再現用確認

```sh
python scripts/validate_bga_card_specs.py
python scripts/validate_card_catalog.py
python scripts/card_verification_blockers.py
python scripts/analyze_card_unlocks.py --cards-rs src --include-all-statuses --json
```

カード別一覧の列は、上記スクリプトの語彙照合と、JSON/CSVの読み取りをスナップショット時点で結合したもの。再現用コマンドは `--cards-rs src` を指定して本番ソースID抽出の範囲を全 `src/` に合わせる。語彙集計・上位20項目は本番ソースID記載なしの573枚に限定する一方、各行の不足語彙列は仕様がある全カードを対象とする。

## 関連する公開中PRとの境界

- [PR #922](https://github.com/cueikusuta/agricola-re-ai/pull/922) は未実装カードの語彙不足に関する詳細な別調査を扱う。この文書は未実装カードだけの語彙検討を置き換えず、全840枚の仕様・コードID・テストを一つのマトリクスに結合する。
- [PR #919](https://github.com/cueikusuta/agricola-re-ai/pull/919) は基本台帳の実装状態をコード実態と照合する変更を扱う。この一覧は現在のmainの台帳値を記録し、その値が本番コードID検出と一致しないことを表示する。
- [PR #920](https://github.com/cueikusuta/agricola-re-ai/pull/920) は仕様確認済み・未実装の候補選定を扱う。この文書は候補選定や実装優先度を決めない。
- これらのPRの変更は本一覧の基準スナップショットに未統合のため取り込んでいない。

## 全840枚一覧

「本番RustソースID」は `src/` から抽出したカードID文字列の有無。「JSONケース」は効果テスト契約ファイルとケース件数。「Rustテスト関数ID」はテスト関数本体にカードID文字列がある該当関数数。「不足語彙」の `検出なし` は現検出器の結果のみであり、`未判定` は仕様不足のため検出対象外。

| カード | 仕様確認状態 | 本番RustソースID | 台帳実装状態 | 仕様実装状態 | JSONケース | Rustテスト関数ID | 不足語彙（区分:識別名） |
|---|---|:---:|---|---|---:|---:|---|
| A001 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 42 | 検出なし |
| A002 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 19 | `operation:plow_field` |
| A003 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 4 | `other.kind:pick_random_from_hand` |
| A004 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 1 | `predicate:rooms_exceed_people` |
| A005 | partial | あり | implemented | not_started | 1件・ID一致 | 2 | 検出なし |
| A006 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | `other.kind:gain_matching_improvement` |
| A007 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | 検出なし |
| A008 | bga_checked | あり | not_started | tested | 2件・ID一致 | 1 | 検出なし |
| A009 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A010 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:forbid_renovation`、`other.kind:play_via_major_improvement_only` |
| A011 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A012 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A013 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:renovate` |
| A014 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:rooms_built_at_once_at_least`、`trigger:after_room_construction` |
| A015 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 14 | 検出なし |
| A016 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:substitute_cost` |
| A017 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:plow_field`、`predicate:all_accumulated_animals_accommodated`、`trigger:after_animal_accommodation` |
| A018 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 18 | `operation:plow_field`、`predicate:first_person_of_round` |
| A019 | bga_checked | なし | not_started | in_progress | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`other.kind:take_field_from_round_space`、`predicate:round_space_has_marker` |
| A020 | bga_checked | あり | implemented | implemented | 5件・ID一致 | 5 | `operation:plow_field`、`predicate:round_at_most` |
| A021 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 9 | `operation:grant_action`、`predicate:rooms_exceed_people` |
| A022 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:grant_extra_person`、`other.kind:mark_round_space`、`predicate:round_space_has_marker` |
| A023 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 10 | `operation:grant_action` |
| A024 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 13 | `operation:grant_action` |
| A025 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 13 | `other.kind:use_first_space_of_work_phase` |
| A026 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 10 | `other.kind:ignore_occupation` |
| A027 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:build_improvement`、`predicate:has_improvement` |
| A028 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:ignore_occupation`、`other.kind:substitute_cost` |
| A029 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:round_end` |
| A030 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A031 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| A032 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A033 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A034 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A035 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:person_returned_from_fishing`、`trigger:round_end` |
| A036 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 8 | 検出なし |
| A037 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | `trigger:after_renovation` |
| A038 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A039 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:other_player_only` |
| A040 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_clay_on_unused_farmyard`、`other.kind:take_clay_from_space`、`trigger:after_farmyard_space_used` |
| A041 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:after_upgrade_fireplace` |
| A042 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | 検出なし |
| A043 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`trigger:after_stable_construction` |
| A044 | bga_checked | なし | not_started | in_progress | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| A045 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`trigger:after_renovation` |
| A046 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| A047 | bga_checked | なし | not_started | in_progress | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| A048 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_wood_gain` |
| A049 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | 検出なし |
| A050 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | 検出なし |
| A051 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | 検出なし |
| A052 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| A053 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:resources_gained_in_work_phase_at_least`、`trigger:round_end` |
| A054 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 4 | `trigger:round_end` |
| A055 | partial | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| A056 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A057 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:unused_farmyard_spaces_at_least` |
| A058 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:take_vegetable_from_one_field`、`predicate:round_in`、`trigger:round_end` |
| A059 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_harvest_vegetable_gain` |
| A060 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 未判定（`effects: null`） |
| A061 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:bake_single_grain` |
| A062 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 5 | 検出なし |
| A063 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 6 | `predicate:round_after_harvest` |
| A064 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A065 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:sow_unconditional`、`trigger:before_sow` |
| A066 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | 検出なし |
| A067 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | 検出なし |
| A068 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 8 | 検出なし |
| A069 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| A070 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:move_field_good_to_supply`、`trigger:round_end` |
| A071 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 未判定（`effects: null`） |
| A072 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:add_good_to_single_crop_type_fields` |
| A073 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`predicate:farmyard_unused_became_used` |
| A074 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good`、`predicate:stables_built_on_own_turn`、`trigger:after_stables_built` |
| A075 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A076 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:work_phase_start` |
| A077 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| A078 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 5 | 検出なし |
| A079 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:sow_unconditional`、`predicate:vegetables_planted`、`trigger:after_sow` |
| A080 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | 検出なし |
| A081 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:move_all_goods_on_card_to_supply`、`other.kind:stack_goods_on_card`、`predicate:round_in` |
| A082 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:take_good_from_accumulation` |
| A083 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_animals_on_fenced_pasture`、`predicate:new_pasture_created` |
| A084 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:breed_animal`、`trigger:round_end` |
| A085 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 7 | 検出なし |
| A086 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| A087 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 8 | `other.kind:allow_wood_to_stone_renovation` |
| A088 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A089 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_marker` |
| A090 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 6 | `operation:plow_field` |
| A091 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 3 | `operation:plow_field` |
| A092 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 未判定（`effects: null`） |
| A093 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`trigger:after_room_construction` |
| A094 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_unplaced_person`、`predicate:sow_unconditional`、`trigger:sow_action_declined` |
| A095 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 2 | `operation:grant_action`、`predicate:accumulation_at_most` |
| A096 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`trigger:stone_accumulation_space_revealed` |
| A097 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:play_occupation_without_cost`、`trigger:before_bake_bread` |
| A098 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | 検出なし |
| A099 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| A100 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:persons_returned_from_accumulation_at_least`、`trigger:round_end` |
| A101 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| A102 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`other.kind:take_top_good_from_card` |
| A103 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | 未判定（`effects: null`） |
| A104 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| A105 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_field_gained` |
| A106 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| A107 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:accumulation_exactly`、`predicate:own_placement_index_this_round` |
| A108 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A109 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 15 | 検出なし |
| A110 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 4 | 検出なし |
| A111 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`other.kind:take_all_goods_from_round_space`、`predicate:round_space_has_placed_good`、`trigger:after_room_construction` |
| A112 | bga_checked | あり | not_started | tested | 3件・ID一致 | 5 | 検出なし |
| A113 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:add_good_to_matching_fields` |
| A114 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| A115 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 3 | `operation:grant_action` |
| A116 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | 検出なし |
| A117 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | 検出なし |
| A118 | bga_checked | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| A119 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | 検出なし |
| A120 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good`、`trigger:after_renovation` |
| A121 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 12 | 検出なし |
| A122 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | 検出なし |
| A123 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:after_room_construction` |
| A124 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:round_space_in`、`trigger:before_worker_space` |
| A125 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | 検出なし |
| A126 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:round_in`、`trigger:before_worker_space` |
| A127 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:remove_person_if_no_housing`、`predicate:round_in`、`trigger:round_end` |
| A128 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | `other.kind:build_room_with_discount`、`predicate:other_player_only` |
| A129 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:use_other_space_with_same_person` |
| A130 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:reuse_second_person_space` |
| A131 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:has_improvement` |
| A132 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | `predicate:other_player_only`、`predicate:sow_unconditional`、`trigger:before_sow` |
| A133 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A134 | bga_checked | なし | not_started | tested | 3件・ID一致 | 0 | 検出なし |
| A135 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 9 | 検出なし |
| A136 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A137 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:take_from_other_accumulation` |
| A138 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A139 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action` |
| A140 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | 検出なし |
| A141 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:round_end` |
| A142 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`predicate:reed_taken_at_least` |
| A143 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 3 | 検出なし |
| A144 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_rewards_on_card` |
| A145 | bga_checked | あり | not_started | tested | 1件・ID一致 | 7 | 検出なし |
| A146 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:food_taken_in` |
| A147 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A148 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:move_card_animals_to_fields` |
| A149 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 3 | `operation:grant_action` |
| A150 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice`、`predicate:other_player_only` |
| A151 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | `other.kind:copy_unused_round_card_effect`、`predicate:round_space_in`、`predicate:round_space_unused` |
| A152 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 5 | `operation:grant_action`、`predicate:lessons_used_by_fewer_players` |
| A153 | bga_checked | あり | not_started | in_progress | 4件・ID一致 | 10 | `trigger:after_animal_acquisition` |
| A154 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:other_player_only`、`predicate:sow_unconditional`、`trigger:before_sow` |
| A155 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 16 | 検出なし |
| A156 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:gain_from_other_supply` |
| A157 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| A158 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A159 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A160 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:other_player_only` |
| A161 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:same_good_already_taken_this_work_phase` |
| A162 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:combine_reed_bank_and_clay_pit` |
| A163 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A164 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| A165 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:free_breeding_if_room`、`predicate:round_in`、`trigger:round_end` |
| A166 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:harvest_end` |
| A167 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:stables_at_least`、`trigger:after_stable_construction` |
| A168 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | 検出なし |
| B001 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 3 | `operation:grant_action` |
| B002 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| B003 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 10 | `other.kind:pick_random_from_hand` |
| B004 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 2 | 未判定（`effects: null`） |
| B005 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 10 | 検出なし |
| B006 | bga_checked | あり | not_started | tested | 2件・ID一致 | 9 | 検出なし |
| B007 | partial | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| B008 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | 検出なし |
| B009 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | `other.kind:choice` |
| B010 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 12 | 検出なし |
| B011 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B012 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B013 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 3 | 検出なし |
| B014 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:round_lte` |
| B015 | partial | あり | not_started | implemented | 2件・ID一致 | 2 | `other.kind:<unspecified>`、`trigger:on_use_wood_accumulation` |
| B016 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 8 | `trigger:after_renovation` |
| B017 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | `operation:plow_field` |
| B018 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:plow_field`、`other.kind:place_field_on_round_space`、`predicate:round_space_has_marker` |
| B019 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:place_field_tiles_on_card`、`other.kind:plow_extra_from_card` |
| B020 | bga_checked | なし | not_started | in_progress | 2件・ID一致 | 0 | `operation:plow_field`、`other.kind:place_on_round_spaces`、`predicate:round_space_has_marker` |
| B021 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 3 | `operation:grant_action`、`other.kind:place_food_on_card`、`predicate:card_food_empty`、`trigger:after_grain_stored` |
| B022 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:family_size_lte` |
| B023 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:round_lte` |
| B024 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B025 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action` |
| B026 | partial | あり | not_started | implemented | 1件・ID一致 | 1 | `other.kind:<unspecified>`、`trigger:on_use_grain_utilization` |
| B027 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:on_build_room_stable_fence` |
| B028 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:on_use_forest_accumulation` |
| B029 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `trigger:on_use_lesson_and_major_improvement` |
| B030 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:on_build_fence` |
| B031 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:has_pottery_or_upgrade` |
| B032 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:has_grain_field`、`trigger:any_time` |
| B033 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 2 | `other.kind:forbid_renovation` |
| B034 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:no_livestock`、`trigger:first_time_all_livestock_fed_from_accumulation` |
| B035 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| B036 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 4 | 検出なし |
| B037 | partial | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| B038 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:round_lte` |
| B039 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:occupation_count_gte`、`trigger:each_field_phase` |
| B040 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:occupation_count_gte`、`trigger:on_use_fishing_or_reed_accumulation` |
| B041 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B042 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:grant_public_action_space`、`predicate:round_in`、`predicate:space_is` |
| B043 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B044 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B045 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:vegetable_field_count` |
| B046 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B047 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B048 | needs_resolution | あり | not_started | implemented | 3件・ID一致 | 0 | `other.kind:place_food_on_card` |
| B049 | bga_checked | あり | implemented | implemented | 5件・ID一致 | 12 | `predicate:improvements_equal_occupations` |
| B050 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 6 | 検出なし |
| B051 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:round_in` |
| B052 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:custom` |
| B053 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`trigger:round_end` |
| B054 | bga_checked | あり | not_started | tested | 3件・ID一致 | 5 | `predicate:sow_unconditional`、`trigger:after_sow` |
| B055 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 0 | `other.kind:place_food_on_card`、`other.kind:restock_food_on_card`、`trigger:after_renovation` |
| B056 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:custom`、`predicate:worker_on_space` |
| B057 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 5 | 検出なし |
| B058 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 13 | 検出なし |
| B059 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| B060 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 6 | `other.kind:place_on_round_spaces` |
| B061 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 5 | 検出なし |
| B062 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | 検出なし |
| B063 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `trigger:before_worker_space` |
| B064 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 3 | 検出なし |
| B065 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:custom` |
| B066 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| B067 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:before_bake_bread` |
| B068 | bga_checked | あり | not_started | not_started | 1件・ID一致 | 7 | `operation:plow_field` |
| B069 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B070 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| B071 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | `predicate:harvests_equal_occupations` |
| B072 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B073 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 7 | 検出なし |
| B074 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:resource_in_hand` |
| B075 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:before_play_improvement` |
| B076 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B077 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 1 | 検出なし |
| B078 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| B079 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:on_any_player_take_accumulation` |
| B080 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:any_time` |
| B081 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:work_phase_start` |
| B082 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `trigger:harvest_end` |
| B083 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| B084 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| B085 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:on_build_stable` |
| B086 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| B087 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 5 | `operation:grant_action`、`trigger:on_use_day_laborer` |
| B088 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`operation:renovate` |
| B089 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:<unspecified>` |
| B090 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 2 | `operation:plow_field`、`trigger:on_use_cultivation` |
| B091 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 4 | `operation:plow_field`、`trigger:on_use_day_laborer` |
| B092 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `operation:grant_action`、`predicate:is_cumulative_space`、`predicate:round_at_least` |
| B093 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`other.kind:<unspecified>` |
| B094 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `operation:grant_action`、`predicate:is_action_space` |
| B095 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 2 | 検出なし |
| B096 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`other.kind:<unspecified>`、`predicate:round_is_odd`、`predicate:wood_on_this_round_space` |
| B097 | bga_checked | あり | not_started | not_started | 2件・ID差異 | 6 | `operation:grant_action` |
| B098 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 1 | `trigger:game_end` |
| B099 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 1 | `trigger:game_end` |
| B100 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `trigger:game_end_scoring` |
| B101 | bga_checked | なし | not_started | not_started | 2件・ID差異 | 0 | `predicate:any_player_has_card`、`trigger:harvest` |
| B102 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 9 | 検出なし |
| B103 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:declined_improvement`、`trigger:after_improvement_declined` |
| B104 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:has_sheep_on_farm`、`trigger:any_time` |
| B105 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| B106 | bga_checked | あり | not_started | not_started | 2件・ID差異 | 7 | 検出なし |
| B107 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | 検出なし |
| B108 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 2 | `operation:grant_action`、`predicate:is_cumulative_space` |
| B109 | bga_checked | なし | not_started | not_started | 2件・ID差異 | 0 | `predicate:pay_wood`、`trigger:on_play_occupation` |
| B110 | bga_checked | なし | not_started | not_started | 3件・ID差異 | 0 | `predicate:has_stone_in_stock`、`predicate:round_is`、`trigger:setup_phase_end` |
| B111 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:not_renovation_from_wood`、`predicate:not_stone_room`、`predicate:room_type_is`、`trigger:build_room` |
| B112 | bga_checked | なし | not_started | not_started | 2件・ID差異 | 0 | `predicate:is_most_recently_revealed_action_space` |
| B113 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| B114 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | `other.kind:<unspecified>` |
| B115 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:continuous`、`trigger:sow` |
| B116 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:reed_bed_cumulative_space_receives_reed` |
| B117 | bga_checked | あり | not_started | tested | 3件・ID一致 | 3 | `trigger:after_work_phase` |
| B118 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 6 | 検出なし |
| B119 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:wood_on_this_round_space` |
| B120 | bga_checked | なし | not_started | not_started | 2件・ID差異 | 0 | `predicate:is_action_space_above_most_recent_round_space_card` |
| B121 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 9 | 検出なし |
| B122 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 16 | 検出なし |
| B123 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | 検出なし |
| B124 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:new_pasture_created` |
| B125 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good` |
| B126 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 2 | 検出なし |
| B127 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`predicate:round_in` |
| B128 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 3 | `operation:grant_action` |
| B129 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:ignore_occupation` |
| B130 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:use_other_space_with_same_person` |
| B131 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 1 | `operation:grant_action` |
| B132 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 0 | 検出なし |
| B133 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| B134 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:round_in`、`trigger:after_renovation` |
| B135 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 4 | 検出なし |
| B136 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:award_most_rooms_bonus` |
| B137 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`predicate:round_space_in` |
| B138 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `trigger:before_worker_space` |
| B139 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:board_wood_empty`、`predicate:round_in`、`trigger:round_end` |
| B140 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:farmyard_goods_placed`、`trigger:after_work_phase` |
| B141 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`other.kind:count_as_field` |
| B142 | bga_checked | あり | implemented | implemented | 1件・ID一致 | 20 | 検出なし |
| B143 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | 検出なし |
| B144 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 12 | 検出なし |
| B145 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:substitute_reed_with_wood`、`predicate:build_room_or_renovate`、`trigger:after_event` |
| B146 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B147 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B148 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| B149 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:remove_stables` |
| B150 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B151 | bga_checked | あり | not_started | tested | 3件・ID一致 | 4 | `other.kind:ignore_occupation` |
| B152 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B153 | bga_checked | あり | not_started | not_started | 1件・ID一致 | 12 | `other.kind:score_major_improvements`、`trigger:final_scoring` |
| B154 | bga_checked | あり | not_started | in_progress | 4件・ID一致 | 6 | `predicate:animal_count_less`、`trigger:after_animal_acquisition` |
| B155 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:use_cumulative_space_food`、`trigger:pay_occupation_cost` |
| B156 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:choice` |
| B157 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:pay_animal`、`other.kind:place_food_on_future_rounds`、`trigger:anytime` |
| B158 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:both_cumulative_spaces_used`、`trigger:end_of_work_phase` |
| B159 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | `other.kind:gain_from_common_stock`、`predicate:player_places_adjacent_field`、`trigger:other_player_action` |
| B160 | bga_checked | あり | not_started | in_progress | 2件・ID一致 | 4 | `predicate:all_cumulative_spaces_occupied`、`trigger:end_of_work_phase` |
| B161 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:unused_cumulative_space_goods_ge_5`、`trigger:your_turn_in_work_phase` |
| B162 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:bonus_for_stored_wood`、`predicate:stored_exact_wood`、`trigger:store_from_cumulative_space` |
| B163 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:only_owner_with_two_room_house` |
| B164 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:place_sheep_on_future_rounds` |
| B165 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`trigger:before_harvest` |
| B166 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B167 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| B168 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:gain_animals_in_stabled_pastures`、`trigger:renovate` |
| C001 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 1 | `other.kind:rebuild_fences` |
| C002 | bga_checked | あり | not_started | in_progress | 1件・ID一致 | 4 | 検出なし |
| C003 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:place_unplaced_person` |
| C004 | bga_checked | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| C005 | partial | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| C006 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 12 | 検出なし |
| C007 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 8 | `other.kind:choice` |
| C008 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | `other.kind:add_good_to_single_good_fields` |
| C009 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:buy_animal` |
| C010 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C011 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C012 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C013 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 5 | 検出なし |
| C014 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 2 | `other.kind:ignore_cost` |
| C015 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 2 | `operation:grant_action`、`trigger:before_worker_space` |
| C016 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:build_fences_now` |
| C017 | bga_checked | あり | not_started | not_started | 1件・ID一致 | 7 | `operation:plow_field` |
| C018 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:discard_field_goods_plow_one`、`predicate:cultivated_fields_at_least` |
| C019 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 10 | `operation:plow_field`、`other.kind:stack_field_tiles_on_card` |
| C020 | partial | あり | not_started | implemented | 3件・ID一致 | 2 | `operation:plow_field` |
| C021 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`predicate:has_empty_room`、`trigger:stone_accumulation_space_revealed` |
| C022 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:recall_first_placed_person` |
| C023 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:use_two_spaces_one_person` |
| C024 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `operation:grant_action` |
| C025 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 2 | `operation:grant_action` |
| C026 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 1 | `operation:grant_action` |
| C027 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:buy_major_via_minor_action` |
| C028 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 2 | `operation:grant_action` |
| C029 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:resource_count` |
| C030 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C031 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 3 | 検出なし |
| C032 | bga_checked | あり | implemented | implemented | 3件・ID一致 | 4 | `predicate:max_cards_in_play_any_player` |
| C033 | bga_checked | あり | not_started | not_started | 5件・ID一致 | 2 | 検出なし |
| C034 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C035 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:occupations_played_count` |
| C036 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:occupations_played_count`、`trigger:after_brick_accumulation_used` |
| C037 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:round_number`、`trigger:field_placed` |
| C038 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:exact_sheep_count` |
| C039 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:accumulation_space_name`、`predicate:occupations_played_count`、`trigger:accumulation_space_used` |
| C040 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:cost_paid_with`、`predicate:occupations_played_count` |
| C041 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 6 | `trigger:after_harvest_feeding` |
| C042 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:action_space_name`、`trigger:action_space_used` |
| C043 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:major_improvement_built` |
| C044 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | 検出なし |
| C045 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:action_space_name`、`trigger:action_space_used` |
| C046 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| C047 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | 検出なし |
| C048 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:occupations_played_count`、`trigger:unused_farm_space_used` |
| C049 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 5 | `trigger:harvest_feeding_phase` |
| C050 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:pastures_count`、`predicate:stables_count`、`trigger:any_time` |
| C051 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:tax_space_use`、`predicate:other_player_only` |
| C052 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:has_improvement` |
| C053 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:cooking_conversion_goods`、`trigger:after_cooking_conversion` |
| C054 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C055 | bga_checked | あり | not_started | in_progress | 4件・ID一致 | 2 | 検出なし |
| C056 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:build_stable_alternate_cost`、`trigger:after_stable_built` |
| C057 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:field_vegetable_stacked` |
| C058 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `other.kind:conditional_gain_after_use` |
| C059 | bga_checked | あり | not_started | in_progress | 5件・ID一致 | 2 | 検出なし |
| C060 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:build_improvement`、`predicate:has_improvement` |
| C061 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C062 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:cooking_double_food` |
| C063 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 3 | 検出なし |
| C064 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 6 | `other.kind:place_on_round_spaces` |
| C065 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| C066 | bga_checked | あり | not_started | tested | 3件・ID一致 | 10 | 検出なし |
| C067 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | 検出なし |
| C068 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C069 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:field_internal_exchange`、`trigger:anytime` |
| C070 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:become_vegetable_field`、`predicate:harvested_from`、`trigger:harvest_field` |
| C071 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| C072 | bga_checked | あり | not_started | tested | 2件・ID一致 | 2 | `operation:grant_action`、`other.kind:run_field_phase` |
| C073 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:round_in`、`predicate:round_number`、`predicate:sow_unconditional`、`trigger:after_sow` |
| C074 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good` |
| C075 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`other.kind:take_goods_from_card`、`predicate:improvement_is_cooking`、`trigger:before_improvement_built` |
| C076 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 4 | 検出なし |
| C077 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good` |
| C078 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| C079 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good` |
| C080 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_field_gained` |
| C081 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| C082 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 5 | 検出なし |
| C083 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | 検出なし |
| C084 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| C085 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | 検出なし |
| C086 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C087 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| C088 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C089 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C090 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 2 | `operation:plow_field` |
| C091 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 3 | `predicate:first_person_of_round` |
| C092 | partial | あり | not_started | tested | なし | 5 | `operation:grant_action`、`predicate:has_empty_room` |
| C093 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C094 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C095 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:build_improvement` |
| C096 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C097 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C098 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C099 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C100 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C101 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C102 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C103 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C104 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| C105 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C106 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 10 | `predicate:harvested_from` |
| C107 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | `operation:grant_action` |
| C108 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| C109 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C110 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice` |
| C111 | needs_resolution | あり | not_started | not_started | 2件・ID一致 | 8 | `predicate:raw_text` |
| C112 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | `trigger:before_worker_space` |
| C113 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | 検出なし |
| C114 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C115 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`other.kind:take_goods_from_card`、`predicate:raw_text` |
| C116 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | `predicate:occupation_played_after_this` |
| C117 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:raw_text` |
| C118 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good` |
| C119 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:after_renovation` |
| C120 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:stack_goods_on_card` |
| C121 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:action_space_used` |
| C122 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| C123 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:house_type` |
| C124 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:pay_for_resource`、`predicate:harvest_number` |
| C125 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_worker_on_accumulation_space` |
| C126 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:pay_for_resource`、`predicate:action_space_used` |
| C127 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:family_growth_without_room` |
| C128 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 検出なし |
| C129 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:family_growth_without_room`、`other.kind:use_action_space_even_if_occupied` |
| C130 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:action_space_used` |
| C131 | partial | あり | not_started | implemented | 2件・ID一致 | 2 | `other.kind:play_occupation_from_hand_free`、`predicate:action_space_occupied`、`predicate:action_space_used` |
| C132 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_wood_from_supply_on_rooms`、`predicate:renovation_to_stone_house` |
| C133 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C134 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| C135 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:rounds_remaining` |
| C136 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:rounds_remaining` |
| C137 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:improvement_is_baking` |
| C138 | bga_checked | あり | not_started | not_started | 5件・ID一致 | 3 | `other.kind:choice`、`trigger:on_use_day_laborer` |
| C139 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:any_time` |
| C140 | bga_checked | あり | not_started | implemented | 7件・ID一致 | 3 | `other.kind:substitute_action`、`trigger:on_use_minor_improvement_space` |
| C141 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 3 | 検出なし |
| C142 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 3 | 検出なし |
| C143 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:buy_stone` |
| C144 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 3 | `predicate:other_player_only`、`trigger:after_renovation` |
| C145 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:other_of_pair_occupied` |
| C146 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:move_resource_pair_to_supply`、`other.kind:place_resource_pairs_on_improvements`、`predicate:other_player_only`、`trigger:after_renovation` |
| C147 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 11 | 検出なし |
| C148 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 2 | `other.kind:stack_goods_on_card`、`predicate:card_clay_at_least`、`predicate:is_cumulative_space`、`trigger:card_clay_reaches` |
| C149 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:build_room_with_discount`、`predicate:other_player_only`、`predicate:room_type_is`、`trigger:after_renovation` |
| C150 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:reuse_neighbor_used_space`、`predicate:right_neighbor_last_used`、`trigger:your_turn_in_work_phase` |
| C151 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`predicate:other_player_only` |
| C152 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 3 | `operation:grant_action`、`predicate:other_player_only` |
| C153 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C154 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C155 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C156 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C157 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C158 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C159 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C160 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C161 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C162 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C163 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C164 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C165 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C166 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C167 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| C168 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| D001 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 1 | `operation:plow_field`、`predicate:raw_text` |
| D002 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action` |
| D003 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action` |
| D004 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | 検出なし |
| D005 | bga_checked | あり | not_started | tested | 2件・ID一致 | 6 | 検出なし |
| D006 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | `other.kind:choice` |
| D007 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 10 | `predicate:round_in` |
| D008 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| D009 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 7 | 検出なし |
| D010 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:rooms_exceed_people`、`trigger:round_end` |
| D011 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| D012 | bga_checked | あり | not_started | in_progress | 2件・ID一致 | 1 | 検出なし |
| D013 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D014 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D015 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:after_room_construction` |
| D016 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 2 | `trigger:before_worker_space` |
| D017 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:plow_field`、`predicate:sow_unconditional`、`trigger:before_sow` |
| D018 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D019 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:plow_field` |
| D020 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:place_field_tiles_on_card`、`other.kind:plow_extra_from_card` |
| D021 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:declined_improvement`、`predicate:has_empty_room`、`trigger:after_improvement_declined` |
| D022 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D023 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D024 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D025 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D026 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 10 | 検出なし |
| D027 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D028 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 2 | `operation:grant_action` |
| D029 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D030 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | 検出なし |
| D031 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D032 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| D033 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D034 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 3 | 検出なし |
| D035 | bga_checked | あり | not_started | in_progress | 2件・ID一致 | 3 | 検出なし |
| D036 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D037 | bga_checked | あり | implemented | implemented | 2件・ID一致 | 2 | `predicate:unplayed_rounds_exceed_unused_farmyard_spaces` |
| D038 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 5 | 検出なし |
| D039 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D040 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D041 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D042 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D043 | bga_checked | なし | not_started | in_progress | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| D044 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D045 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D046 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D047 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| D048 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D049 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D050 | bga_checked | あり | implemented | implemented | 4件・ID一致 | 2 | `other.kind:forbid_round_spaces`、`predicate:round_at_most` |
| D051 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D052 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:round_end` |
| D053 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D054 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 11 | `trigger:work_phase_start` |
| D055 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D056 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D057 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| D058 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D059 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D060 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D061 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | 検出なし |
| D062 | bga_checked | あり | not_started | in_progress | 5件・ID一致 | 2 | `other.kind:choice` |
| D063 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 10 | 検出なし |
| D064 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D065 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 7 | 検出なし |
| D066 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:before_bake_bread` |
| D067 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D068 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D069 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D070 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 17 | `other.kind:choice` |
| D071 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`predicate:raw_text` |
| D072 | needs_resolution | あり | not_started | not_started | 3件・ID一致 | 2 | 検出なし |
| D073 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:choice` |
| D074 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:discount_cost` |
| D075 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:count_as_field` |
| D076 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:resource_count` |
| D077 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_renovation` |
| D078 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| D079 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:round_in`、`trigger:round_end` |
| D080 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:raw_text` |
| D081 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 8 | `trigger:after_renovation` |
| D082 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:substitute_cost` |
| D083 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| D084 | bga_checked | あり | not_started | in_progress | 3件・ID一致 | 3 | 検出なし |
| D085 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:grant_residence_slot` |
| D086 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:capacity` |
| D087 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:grant_action` |
| D088 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `other.kind:substitute_cost` |
| D089 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| D090 | partial | あり | not_started | implemented | 4件・ID一致 | 2 | `other.kind:choice` |
| D091 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:choice`、`other.kind:move_all_goods_on_card_to_supply`、`other.kind:place_on_round_spaces`、`predicate:round_space_has_marker` |
| D092 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:allow_family_member_to_act`、`predicate:has_empty_room`、`predicate:round_number` |
| D093 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`trigger:after_work_phase` |
| D094 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_unplaced_person`、`predicate:worker_on_space`、`trigger:after_room_construction` |
| D095 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:build_improvement`、`other.kind:substitute_cost` |
| D096 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_room_construction` |
| D097 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| D098 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:take_from_accumulations`、`trigger:before_final_harvest` |
| D099 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`predicate:round_number`、`trigger:after_final_harvest` |
| D100 | needs_resolution | あり | not_started | implemented | 3件・ID一致 | 9 | `other.kind:gain_points_per_max_category` |
| D101 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| D102 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`trigger:round_end` |
| D103 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| D104 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_field_gained` |
| D105 | needs_resolution | あり | not_started | implemented | 3件・ID一致 | 7 | 検出なし |
| D106 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D107 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice`、`trigger:round_end` |
| D108 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| D109 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 5 | 検出なし |
| D110 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 検出なし |
| D111 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`trigger:after_renovation` |
| D112 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 2 | `operation:grant_action` |
| D113 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| D114 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 未判定（`effects: null`） |
| D115 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| D116 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:move_all_goods_on_card_to_supply`、`trigger:stone_accumulation_space_revealed` |
| D117 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:substitute_cost` |
| D118 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 2 | `other.kind:stack_goods_on_card`、`other.kind:take_top_good_from_card` |
| D119 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:choice`、`trigger:before_worker_space` |
| D120 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| D121 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| D122 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| D123 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| D124 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D125 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| D126 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D127 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D128 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D129 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 2 | `operation:grant_action`、`predicate:resource_count_of_owner_at_least`、`trigger:on_harvest` |
| D130 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D131 | bga_checked | あり | not_started | implemented | 10件・ID一致 | 2 | `other.kind:<unspecified>` |
| D132 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D133 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 5 | `trigger:on_harvest_feeding` |
| D134 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D135 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D136 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| D137 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:action_space_name` |
| D138 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:accumulation_space_has_exactly_one`、`predicate:action_space_name` |
| D139 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:action_space_name`、`trigger:on_other_player_action` |
| D140 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:accumulation_resource_count_at_least`、`trigger:on_take_from_accumulation` |
| D141 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:action_space_name` |
| D142 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:accumulation_space_unoccupied`、`predicate:occupies_accumulation_space`、`trigger:end_of_work_phase` |
| D143 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:accumulation_has_at_least_3_of_non_wood_resource`、`trigger:on_take_from_accumulation` |
| D144 | bga_checked | あり | not_started | implemented | 5件・ID一致 | 7 | `predicate:action_space_used_by_owner_in`、`predicate:space_is_round_card_of_round` |
| D145 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | 検出なし |
| D146 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:accumulation_resource_count_at_least`、`trigger:on_take_from_accumulation` |
| D147 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:action_space_name` |
| D148 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | 検出なし |
| D149 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:action_space_name`、`trigger:on_other_player_action` |
| D150 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:action_type`、`predicate:person_is_second_placed_this_round` |
| D151 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:action_space_name` |
| D152 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `predicate:occupation_played_after_this`、`trigger:on_play_occupation` |
| D153 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D154 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D155 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 5 | `trigger:on_harvest_feeding` |
| D156 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D157 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D158 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`other.kind:take_goods_from_card`、`predicate:card_food_at_least`、`predicate:round_in` |
| D159 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D160 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 7 | `predicate:action_space_used_by_actor_in`、`predicate:actor_is_other_player`、`predicate:owner_action_ordinal_is_first_in_round` |
| D161 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D162 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D163 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 8 | `predicate:actor_constructed_stone`、`predicate:actor_is_other_player`、`trigger:when_played` |
| D164 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| D165 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 2 | `predicate:action_space_is_animal_accumulation`、`predicate:owner_occupies_space_adjacent_to_used_space` |
| D166 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 7 | `predicate:stables_built_by_this_action_at_least`、`trigger:on_action_build_stable` |
| D167 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 未判定（`effects: null`） |
| D168 | bga_checked | あり | not_started | implemented | 1件・ID一致 | 8 | `predicate:stable_ordinal_built_this_action`、`trigger:on_action_build_stable` |
| E001 | bga_checked | あり | not_started | in_progress | 2件・ID一致 | 7 | 検出なし |
| E002 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:renovate` |
| E003 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:return_person_from_space`、`predicate:worker_on_space` |
| E004 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:discard_field_grain` |
| E005 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:take_from_accumulations` |
| E006 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | 検出なし |
| E007 | bga_checked | あり | not_started | not_started | 1件・ID一致 | 4 | 検出なし |
| E008 | bga_checked | あり | not_started | not_started | 1件・ID一致 | 3 | 検出なし |
| E009 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `other.kind:choice` |
| E010 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:move_person_to_unoccupied_space_and_act`、`predicate:round_in`、`predicate:worker_on_space`、`trigger:after_work_phase` |
| E011 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:pasture_adjacent_to_house` |
| E012 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| E013 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action` |
| E014 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:all_other_players_more_family`、`trigger:any_time` |
| E015 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`trigger:on_use_wood_accumulation` |
| E016 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:free_outer_edge_fences` |
| E017 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:plow_field`、`other.kind:reduce_sown_goods`、`trigger:before_sow` |
| E018 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | `operation:plow_field` |
| E019 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 3 | `operation:plow_field` |
| E020 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:plow_field`、`predicate:worker_on_space`、`trigger:after_work_phase` |
| E021 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:ignore_occupation` |
| E022 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`other.kind:place_food_on_card`、`trigger:round_end` |
| E023 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`trigger:after_work_phase` |
| E024 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 9 | 検出なし |
| E025 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:run_field_phase` |
| E026 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | `operation:grant_action`、`predicate:round_in`、`trigger:after_work_phase` |
| E027 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 0 | `operation:grant_action`、`other.kind:discard_food_from_card`、`other.kind:stack_goods_on_card`、`predicate:card_food_at_least`、`trigger:after_work_phase`、`trigger:any_time` |
| E028 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`other.kind:place_on_round_spaces`、`predicate:round_space_has_marker` |
| E029 | bga_checked | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:worker_on_space` |
| E030 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:newborn_food_requirement` |
| E031 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:place_reed_for_point` |
| E032 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 6 | 検出なし |
| E033 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:disable_one_stable_pasture`、`predicate:fenced_stable_count` |
| E034 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 4 | 検出なし |
| E035 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 3 | 検出なし |
| E036 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:require_empty_pasture` |
| E037 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:animal_count_at_most` |
| E038 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 1 | `other.kind:place_up_to_two_wood_on_card` |
| E039 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| E040 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`other.kind:take_top_good_from_card` |
| E041 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E042 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E043 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E044 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E045 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E046 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_on_round_spaces` |
| E047 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:place_on_round_spaces`、`predicate:round_space_has_placed_good`、`trigger:after_wood_gain` |
| E048 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| E049 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:wood_rooms_built_at_least`、`trigger:after_room_construction` |
| E050 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:after_sow` |
| E051 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `other.kind:stack_goods_on_card`、`trigger:on_play_occupation` |
| E052 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 0 | `predicate:rooms_built_at_once_at_least`、`trigger:after_room_construction` |
| E053 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:animal_is`、`predicate:not_harvest_breeding`、`trigger:after_animal_acquisition` |
| E054 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| E055 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:space_is`、`trigger:on_use_fishing_or_reed_accumulation` |
| E056 | bga_checked | あり | not_started | implemented | 2件・ID一致 | 3 | `predicate:own_placement_index_this_round` |
| E057 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:grain_converted_at_least` |
| E058 | needs_resolution | あり | not_started | not_started | 2件・ID一致 | 2 | `other.kind:skip_field_and_breeding_for_food` |
| E059 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:on_use_day_laborer` |
| E060 | bga_checked | あり | not_started | implemented | 12件・ID一致 | 3 | `trigger:pay_occupation_cost` |
| E061 | needs_resolution | あり | not_started | implemented | 3件・ID一致 | 1 | 検出なし |
| E062 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:all_other_players_have_unplaced_people`、`predicate:has_improvement`、`trigger:your_turn_in_work_phase` |
| E063 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`trigger:before_bake_bread` |
| E064 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`trigger:before_bake_bread` |
| E065 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| E066 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:action_space_is`、`predicate:is_cumulative_space`、`trigger:other_player_action` |
| E067 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:space_is`、`trigger:on_use_grain_utilization` |
| E068 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:field_is`、`predicate:harvested_last_wood` |
| E069 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `operation:plow_field`、`predicate:field_is`、`predicate:harvested_last_vegetable` |
| E070 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:when_last_crop_removed_from_card` |
| E071 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:field_adjacent_to_pasture`、`trigger:after_sow` |
| E072 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:harvested_this_card_at_least` |
| E073 | bga_checked | あり | not_started | not_started | 2件・ID一致 | 2 | `other.kind:<unspecified>` |
| E074 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 1 | `other.kind:<unspecified>`、`predicate:cultivated_fields_at_least` |
| E075 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| E076 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| E077 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:takes_reed_or_stone_from_space` |
| E078 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>` |
| E079 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:sown_at_least_one_field`、`trigger:after_sow` |
| E080 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| E081 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:user_is_not_owner`、`trigger:on_use_this_card` |
| E082 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| E083 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:unfenced_stable_without_animal`、`trigger:breeding_phase_start` |
| E084 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:has_sheep`、`trigger:harvest_breeding` |
| E085 | bga_checked | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:animal_is`、`trigger:check_card_becomes_room`、`trigger:convert_animal_to_food` |
| E086 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:any_time` |
| E087 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 2 | `operation:renovate`、`predicate:round_is`、`trigger:end_of_work_phase` |
| E088 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>` |
| E089 | bga_checked | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:occupation_count_is`、`trigger:after_play_occupation` |
| E090 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:offspring_at_least`、`trigger:breeding` |
| E091 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 9 | `other.kind:<unspecified>`、`predicate:improvement_is`、`trigger:harvest_use_joinery`、`trigger:play_minor_improvement` |
| E092 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:house_has_exactly_2_rooms`、`predicate:house_surrounded_by_4_fields`、`trigger:use_family_growth` |
| E093 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:no_unused_farm_spaces`、`trigger:first_turn_of_round` |
| E094 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:renovate`、`other.kind:<unspecified>` |
| E095 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `operation:grant_action`、`other.kind:<unspecified>`、`trigger:other_player_uses_grain_seeds` |
| E096 | bga_checked | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:<unspecified>`、`trigger:round_1_work_phase_start` |
| E097 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:occupation_count_is` |
| E098 | bga_checked | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:is_first_occupation` |
| E099 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E100 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E101 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E102 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E103 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E104 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E105 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E106 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E107 | 仕様JSONなし | あり | not_started | — | なし | 6 | 未判定（仕様JSONなし） |
| E108 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E109 | 仕様JSONなし | なし | not_started | — | なし | 0 | 未判定（仕様JSONなし） |
| E110 | bga_checked | あり | not_started | implemented | 3件・ID一致 | 0 | `other.kind:place_goods_on_card` |
| E111 | needs_resolution | あり | not_started | not_started | 3件・ID一致 | 10 | `predicate:minor_improvement_count` |
| E112 | needs_resolution | あり | not_started | not_started | 3件・ID一致 | 1 | `other.kind:<unspecified>`、`predicate:harvesting_grain_field` |
| E113 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 2 | 検出なし |
| E114 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:stable_number_built`、`trigger:after_stable_construction` |
| E115 | partial | あり | not_started | implemented | 3件・ID一致 | 2 | `operation:grant_action` |
| E116 | needs_resolution | なし | not_started | not_started | 5件・ID一致 | 0 | `predicate:space_is_animal_accumulation`、`predicate:worker_ordinal` |
| E117 | bga_checked | あり | not_started | not_started | 3件・ID一致 | 6 | 検出なし |
| E118 | bga_checked | あり | not_started | not_started | 4件・ID一致 | 2 | 検出なし |
| E119 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:current_round_lte`、`predicate:round_is`、`predicate:round_space_has_placed_good` |
| E120 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `other.kind:<unspecified>`、`predicate:round_space_has_placed_good` |
| E121 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:action_space_name` |
| E122 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `trigger:on_card_played_or_built` |
| E123 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:use_resource_from_card`、`trigger:on_build_room_or_play_improvement_or_renovate` |
| E124 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | 検出なし |
| E125 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:all_persons_placed`、`trigger:round_end` |
| E126 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 検出なし |
| E127 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `operation:build_room`、`predicate:max_score_categories_at_4` |
| E128 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `operation:plow_field`、`trigger:on_build_major_improvement` |
| E129 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `other.kind:use_action_space`、`predicate:action_space_not_accumulating`、`predicate:has_person_on_action_space`、`predicate:round_in_range` |
| E130 | partial | あり | not_started | implemented | 1件・ID一致 | 2 | `other.kind:play_or_build_improvement`、`predicate:action_space_name` |
| E131 | partial | あり | not_started | implemented | 1件・ID一致 | 2 | `operation:move_card`、`predicate:action_space_name`、`predicate:last_person_of_round` |
| E132 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `trigger:harvest` |
| E133 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | `predicate:animal_type_at_least_2_3_bred`、`trigger:harvest_breeding` |
| E134 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:place_harvested_on_card`、`trigger:harvest` |
| E135 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:most_vegetables`、`predicate:pre_rounds_at_least`、`trigger:game_start` |
| E136 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `operation:grant_action`、`predicate:most_pastures`、`predicate:pre_rounds_at_least`、`trigger:game_start` |
| E137 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E138 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E139 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E140 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E141 | partial | あり | not_started | implemented | 1件・ID一致 | 2 | 未判定（`effects: null`） |
| E142 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E143 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E144 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E145 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E146 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E147 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E148 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E149 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E150 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E151 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E152 | needs_resolution | なし | not_started | not_started | 1件・ID一致 | 0 | 未判定（`effects: null`） |
| E153 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:harvest` |
| E154 | needs_resolution | なし | not_started | not_started | 4件・ID一致 | 0 | `trigger:after_renovation` |
| E155 | bga_checked | あり | implemented | implemented | 6件・ID一致 | 3 | `other.kind:forbid_family_growth`、`predicate:round_in` |
| E156 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `predicate:improvement_cost_includes`、`predicate:other_player_only` |
| E157 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| E158 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_work_phase` |
| E159 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:family_score_override`、`other.kind:feeding_requirement_modifier` |
| E160 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `predicate:other_player_only` |
| E161 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:grant_private_action_space` |
| E162 | bga_checked | あり | not_started | implemented | 4件・ID一致 | 0 | `other.kind:choice` |
| E163 | needs_resolution | なし | not_started | not_started | 2件・ID一致 | 0 | `other.kind:choice`、`predicate:occupation_played_from_hand` |
| E164 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `trigger:after_field_gained` |
| E165 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| E166 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | 検出なし |
| E167 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 0 | `other.kind:choice` |
| E168 | needs_resolution | なし | not_started | not_started | 3件・ID一致 | 3 | 検出なし |
