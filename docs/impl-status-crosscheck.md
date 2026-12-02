# 台帳と仕様JSONの `implementation_status` 突き合わせ（全840枚）

- 基準: `origin/main` = `6650320`
- 実施日: 2026-12-02
- 対象: `data/bga-card-base-ledger.csv` の `implementation_status` と
  `data/bga-card-specs/<ID>.json` の `review.implementation_status`
- 突き合わせ範囲: 台帳840行 × 仕様JSON 840ファイル（欠落・余剰なし）
- 再現: `python scripts/audit_impl_status_crosscheck.py [--markdown]`

## 1. 結論

| 項目 | 値 |
|---|---:|
| 台帳の `implemented` | 35 |
| 仕様JSONの `implemented` | 45 |
| 食い違い（台帳 ≠ 仕様JSON） | **48** |
| うち台帳のみ `implemented` | 1（A005） |
| うち仕様JSONのみ `implemented` | 11 |
| うちその他（`tested` / `in_progress` と `not_started` の差） | 36 |
| うちコードに定義がないカード | 0 |
| 依頼文の除外範囲に該当 | 48 |
| **今回の記録変更件数** | **0** |

48件はすべて、依頼文が「他の担当が処理中」と指定した範囲に該当した。
全件でコード側にカード定義と効果が存在するため、**記録の誤りは47件が台帳側、
1件（A005）が仕様JSON側**と判定できるが、いずれも他担当の判定対象であり、
本作業では触っていない（第6章）。

## 2. 方法

1. 台帳を `card_id` で引き、仕様JSON 840件と1対1で対応付けた（欠落0・余剰0）。
2. 両者の `implementation_status` が異なる行だけを抽出した（48件）。
3. コード側の実態は `src/cards/*.rs` の `pub fn verified_*`（本番プール）内だけを
   走査して求めた。テストモジュールやコメント中のIDは数えない。定義の検出は
   次の3形式（`id: "A033"` / `card("B121", …)` / 複数行の `card(\n  "D100",`）。
4. 効いていない側を次の規則で分類した。
   - コードに定義あり ＋ 台帳 `not_started` → 台帳が誤り（仕様JSONの値が実態に合う）
   - コードに定義なし ＋ 仕様JSON `implemented` → 仕様JSONが誤り
5. 依頼文の除外範囲を適用した。
   - コードにID記載があり台帳が `not_started`（依頼文の122枚）
   - 記録の食い違いが既知の6枚（A005, C070, A091, B090, B091, E019）
   - 仕様JSONの `review.status` が `in_progress`

`review.status` が `in_progress` の仕様JSONは、基準時点で0件だった
（内訳: `bga_checked` 489 / `needs_resolution` 346 / `partial` 5）。

## 3. 全体の内訳

- 台帳の `implementation_status` は `implemented` 35 / `not_started` 805 の2値のみ。
- 仕様JSONは `implemented` 45 / `tested` 16 / `in_progress` 20 / `not_started` 759。
- 台帳 `implemented` の35枚のうち、34枚は仕様JSONも `implemented`。残る1枚が A005。
- 仕様JSON `implemented` の45枚はすべて台帳に存在する（台帳にない仕様JSONは0件）。

### 台帳のみ `implemented`（1件）

| カード | 台帳 | 仕様JSON | コード定義 | 判定 |
|---|---|---|---|---|
| A005 | implemented | not_started | `src/cards/presets.rs:694`（`OnPlayGainPerStored` / `OnPlayGainIfHouse`） | 仕様JSONが誤り（依頼文で名指し除外） |

A005 の仕様JSONは `review.status = partial` で、`docs/bga-card-specification.md` も
「未完成のサンプル」と明記している。`implementation_status` だけが実態に遅れている。

### 仕様JSONのみ `implemented`（11件）

A025, A026, A036, A085, A087, C013, C076, D009, D100, D105, D109。

いずれも `src/cards/` の `pub fn verified_*` に定義があり、効果の variant を持つ
（例: A036 `OnPlayExchange` / A085・A087 `Passive` / C076 `AfterWorkerGain` /
D100 `EndGameBonus` / D109 `EndGameBonus`）。台帳の `not_started` が実態に遅れている。

D100 と D105 は仕様JSONの `review.status` が `needs_resolution`（未確定要素あり）だが、
`implementation_status` の軸は別であり、コードに定義がある以上 `implemented` が実態に合う。

### その他（36件）

`tested` 16件と `in_progress` 20件が、台帳 `not_started` と食い違う。全件に定義がある。

## 4. 1件ごとの根拠

`コード定義` は `src/cards/` 配下のファイル名と行番号。

| カード | 台帳 | 仕様JSON | review.status | コード定義（ファイル:行） | 内訳 | 扱い |
|---|---|---|---|---|---|---|
| A001 | not_started | in_progress | bga_checked | presets.rs:2581 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A005 | implemented | not_started | partial | presets.rs:694 | 台帳のみ implemented | 除外: 依頼で名指しされた6枚 |
| A008 | not_started | tested | bga_checked | band_a.rs:193 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A019 | not_started | in_progress | bga_checked | band_a.rs:565 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A025 | not_started | implemented | bga_checked | presets.rs:2291 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| A026 | not_started | implemented | bga_checked | presets.rs:2299 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| A036 | not_started | implemented | bga_checked | presets.rs:3029 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| A044 | not_started | in_progress | bga_checked | band_a.rs:586 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A047 | not_started | in_progress | bga_checked | band_a.rs:609 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A062 | not_started | in_progress | bga_checked | band_a.rs:397 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A085 | not_started | implemented | bga_checked | presets.rs:2318 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| A087 | not_started | implemented | bga_checked | presets.rs:2325 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| A112 | not_started | tested | bga_checked | band_a.rs:104 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A118 | not_started | tested | bga_checked | presets.rs:1219 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A134 | not_started | tested | bga_checked | band_a.rs:437 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A135 | not_started | in_progress | bga_checked | band_a.rs:262 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A145 | not_started | tested | bga_checked | presets.rs:1244 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| A153 | not_started | in_progress | bga_checked | band_a.rs:172 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B006 | not_started | tested | bga_checked | band_b.rs:110 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B007 | not_started | tested | partial | band_b.rs:130 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B020 | not_started | in_progress | bga_checked | band_b.rs:580 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B037 | not_started | tested | partial | band_b.rs:166 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B054 | not_started | tested | bga_checked | band_b.rs:350, band_b.rs:705 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B117 | not_started | tested | bga_checked | band_b.rs:406, band_b.rs:723 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B132 | not_started | in_progress | bga_checked | band_b.rs:489 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B151 | not_started | tested | bga_checked | band_b.rs:435, band_b.rs:743 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B154 | not_started | in_progress | bga_checked | band_b.rs:298 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| B160 | not_started | tested | bga_checked | band_b.rs:462, band_b.rs:767 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C002 | not_started | in_progress | bga_checked | presets.rs:2599 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C004 | not_started | tested | bga_checked | band_c.rs:136 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C005 | not_started | tested | partial | band_c.rs:147 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C013 | not_started | implemented | bga_checked | presets.rs:2280 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| C055 | not_started | in_progress | bga_checked | band_c.rs:214 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C059 | not_started | in_progress | bga_checked | band_c.rs:252 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C063 | not_started | in_progress | bga_checked | band_c.rs:273 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C066 | not_started | tested | bga_checked | presets.rs:1262 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| C076 | not_started | implemented | bga_checked | band_c.rs:41 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| D005 | not_started | tested | bga_checked | band_d.rs:78 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D009 | not_started | implemented | bga_checked | presets.rs:3050 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| D012 | not_started | in_progress | bga_checked | band_d.rs:197 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D035 | not_started | in_progress | bga_checked | band_d.rs:161 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D043 | not_started | in_progress | bga_checked | band_d.rs:408 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D062 | not_started | in_progress | bga_checked | band_d.rs:211 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D084 | not_started | in_progress | bga_checked | band_d.rs:251 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |
| D100 | not_started | implemented | needs_resolution | band_d.rs:39 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| D105 | not_started | implemented | needs_resolution | band_d.rs:50 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| D109 | not_started | implemented | bga_checked | band_d.rs:63 | 仕様JSONのみ implemented | 除外: コードにID記載かつ台帳 not_started |
| E001 | not_started | in_progress | bga_checked | presets.rs:2619 | その他（tested/in_progress） | 除外: コードにID記載かつ台帳 not_started |

台帳 `implemented` と仕様JSON `implemented` が一致した34枚（A012, A032, A038, A063,
A067, A075, A078, A080, A088, A098, A110, A116, A119, A125, A133, A143, A155, B010,
B013, B049, B050, B057, B061, B062, B077, B095, B098, B099, B102, B107, B118, B121,
B126, B142）は食い違いがないため表から除いた。全件に `pub fn verified_*` の定義がある。

## 5. コード実態の確認

48件すべてで、`src/cards/*.rs` の本番プール関数（`verified_*`）に `CardDefinition` が
あり、効果は空でない。代表例:

| カード | 定義 | 効果 |
|---|---|---|
| A019 | `band_a.rs:565` | `OnPlayPlaceOnRoundSpaces` + `StartRoundCollectOwnRoundSpace` |
| A062 | `band_a.rs:397` | `HarvestFeedingOptionalExchange` |
| B054 | `band_b.rs:350`, `band_b.rs:705` | `AfterSowGainPerStable` / `OnPlayGainIfHarvestsEqualOccupations` |
| C076 | `band_c.rs:41` | `Prerequisite` + `AfterWorkerGain` + `OnPlayGain` |
| D100 | `band_d.rs:39` | `EndGameBonus`（`CategoriesAtMaxFour`） |
| D109 | `band_d.rs:63` | `EndGameBonus` + `OnPlayGain` + `OnPlayGainPerCount` |

「効果の実装があるか」は variant の存在までを確認した。各効果が wiki の文言どおりに
動くか（効果の意味的一致）は本作業の対象外で、`docs/impl-source-check.md` の照合結果を
正とする。

## 6. 除外判定と、変更0件の理由

依頼文の除外範囲に、48件すべてが該当した。

| 除外理由 | 件数 | 該当カード |
|---|---:|---|
| コードにID記載があり台帳が `not_started` | 47 | A005 以外の全件 |
| 記録の食い違いが既知の6枚 | 1 | A005 |
| 仕様JSONの `review.status` が `in_progress` | 0 | — |

したがって、コード実態に照らして誤っている側は判明しているが、その記録は
他担当の判定対象なので本作業では変更していない。誤っている側は次のとおり。

- **47件: 台帳が誤り。** コードに定義と効果があり、仕様JSONの値（`implemented` /
  `tested` / `in_progress`）のほうが実態に近い。うち `tested` / `in_progress` の
  36件も、少なくとも「未着手」ではない。
- **1件（A005）: 仕様JSONが誤り。** `review.implementation_status` が `not_started` の
  ままだが、`presets.rs:694` に定義がある。仕様JSONの更新は
  `scripts/build_bga_card_specs.py` の CARDS テーブル経由で行う運用であり
  （`tests/test_bga_card_specs_builder.py` が生成物との一致を検証する）、
  単独のJSON編集では `bga-spec-contract` が赤くなる。

### 除外枚数のずれ（122 → 151）

依頼文は「コードにID記載があり台帳が `not_started` の122枚」としているが、基準時点の
main では本スクリプトの定義検出で **151枚**（コード定義のあるカード186枚のうち）だった。
依頼文の枚数は作成時点のスナップショットであり、以後のマージで増えている。
本作業は枚数ではなく「コードに定義があり、台帳が `not_started`」という条件で除外を
適用した（保守側）。このため、依頼文の122枚に含まれないカードも除外側に入っている。
それらも同じ他担当の判定対象であるため、二重作業を避けて触っていない。

### 台帳の更新経路についての注意

台帳の `implementation_status` は `scripts/collect_bga_card_data.py` が
`src/cards/` のIDリテラルから再生成する（同スクリプト366行目付近）。手修正しても
次回の収集で上書きされうるため、台帳側を直す担当は収集スクリプトの再実行、または
同等の結果になる更新を行う必要がある。収集にはネットワーク（wiki）が必要。

## 7. 推奨する次アクション

1. 台帳担当: 47件（A005 を除く全件）の `implementation_status` を、コード定義に合わせて
   `implemented` 以上へ更新する。`tested` / `in_progress` の区別は仕様JSON側の値を
   そのまま写すのではなく、テスト契約（`data/bga-card-tests/<ID>.json`）の有無で決める。
2. 仕様JSON担当: A005 の `review.implementation_status` を `implemented` へ更新する。
   `scripts/build_bga_card_specs.py` の CARDS テーブルを直し、`--cards A005 --force` で
   再生成する。`review.status = partial` と未確定フィールドはそのまま残す（実装軸と
   照合軸は別）。
3. 上記2件が済んだら本スクリプトを再実行し、`mismatches` が0になることを確認する。

## 8. 限界

- コード側の「実装あり」は構文上の定義検出であり、効果の意味的一致は検証していない。
- `tested` / `in_progress` の区別は仕様JSONの記録をそのまま表示しており、テスト実行結果
  から再判定していない。
- 除外枚数（151）は依頼文の122と異なる。依頼文のリストそのものは提示されていないため、
  条件で適用した。
