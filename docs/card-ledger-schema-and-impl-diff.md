# 台帳スキーム拡張と実装×台帳の一対一差分（Issue #115 / M10-DATA）

更新日：2026-12-13。対象：Issue #115。
**本ファイルは台帳側の監査記録であり、カードの効果が公式ルールと一致することの証明ではない。**
公式照合は 0 件のまま（`docs/card-catalog-audit-method.md` の受入条件どおり、
「構造検証済み」と「公式照合済み」を別々に数える）。

## 1. この変更で台帳に入ったもの

2026-11-15 の所有者決定で**設計だけ**が決まり、台帳には未実装だった列を実装した。
`docs/card-catalog-ae-audit.csv` は 14 列から 19 列になり、うち 5 列が新しい。

| 列 | 値域 | 意味 |
|---|---|---|
| `review_origin` | `preliminary` / `reviewed` | 行の由来。`preliminary` は自動一次分類から引き継いだだけで人手の照合記録が無い行、`reviewed` は監査者が何らかの出典に当たった行。 |
| `verification_category` | `simple` / `multiplayer_effect` / `complex` / `unresolved` / 空 | 照合区分。空は「未分類」。 |
| `literature_resolution` | `resolved` / `unresolved` / `not_applicable` / 空 | 文献照合で動作が確定したか。 |
| `source_summary_ja` | 自由文 | 根拠記述の日本語要約。公式原文・カード全文は書かない。 |
| `checklist_issue_url` | GitHub URL | 人間チェックリスト行き論点の追跡先。 |

**既存 14 列の値は 1 つも変えていない**（移行スクリプトが旧 CSV と突き合わせて検証済み）。
全 840 行が `review_origin=preliminary` / `review_status=unverified` のまま。
`verification_category` が入ったのは、`docs/card-verification-blockers.json` で
既に区分が決まっていた 6 枚（A005, A060, D025, D059, D060, D159）だけである。
残り 834 行の区分は**推測で埋めない**。空欄は「未分類」であって `simple` ではない。

### CI が強制する組み合わせ

`scripts/validate_card_catalog.py` は次を機械的に落とす（`tests/test_card_catalog_validator.py`）。

- `review_origin=preliminary` の行は `review_status=unverified` でなければならない。
  自動一次分類から `verified` へ飛ぶ経路を塞ぐ。
- `review_status` が `unverified` 以外なら `verification_category` 必須。
- `complex` / `unresolved` は `literature_resolution` 必須。
- `unresolved` は `literature_resolution=resolved` にできない（矛盾）。
- `unresolved` は `checklist_issue_url`（GitHub URL）必須、かつ `unverified` 固定。
- `simple` は `source_summary_ja` 必須、`literature_resolution=not_applicable`。
- 列そのものが欠けた台帳は読み込み時に失敗する（任意列として黙って無視しない）。

### レポートの分離（受入条件）

`--report` の JSON に `coverage` を追加し、3 つの分母を別々に出す。

- `structure_validated` = 列挙値・ID・必須列の検査を通った行（現在 840/840）
- `audited_rows` = `review_origin=reviewed` の行（現在 0）
- `verified_rows` = 出典・人数適格が揃った行（現在 0）

**「構造検証済み 840」は「公式照合済み 840」ではない。** M10 の利用可能枚数に
数えてよいのは `verified_rows` だけであり、`verified_eligible_by_players` の
集計は従来どおり `verified` 行だけを対象とする。

## 2. 実装×台帳の一対一差分（`scripts/card_impl_diff.py`）

`src/cards/*.rs` の `CardDefinition` を機械的に読み、台帳・仕様JSON・コードの
三者を突き合わせる。テストモジュールとコメントは読む前に除去する。

```sh
python3 scripts/card_impl_diff.py                      # docs/card-implementation-diff.{json,md}
python3 scripts/card_impl_diff.py --stdout             # 標準出力に JSON
python3 scripts/card_impl_diff.py --check              # 台帳とコードが食い違えば exit 1
python3 scripts/card_impl_diff.py --sample-size 40
```

### 読み取りの対象

- 構造体リテラル `CardDefinition { .. }`
- ローカルヘルパー `fn card(..) -> CardDefinition`（`(ファイル, 名前, 引数の数)` で同定。
  同名 4 引数/5 引数のヘルパーが同じファイルにあるため、名前だけでは衝突する）
- 表形式の定義（`new_mechanism_card_definitions` の `("A040", vec![..])` 表 + `matches!` の種別腕 + `match` の費用/点数腕）
- クロージャ（`let gain = |space, good, amount| CardEffect::..`）と効果ヘルパー

`build_default_registry()` から呼び出しグラフを辿り、既定レジストリに載るか
（`registered_pools`）を別に記録する。

### 差分の3分類

仕様JSONのトリガー語彙（`on_use_grain_utilization` など）は `src/cards` の効果語彙より
細かく、1対1に対応しない。家族レベルの相違は監査の材料であって実装誤りの証明ではない。
そこで**重い差分 / 情報提供 / パーサ限界**を分けて出す。

- **重い差分**：実装または台帳の不整合を具体的に示すもの
- **情報提供**：語彙の粗さに由来する可能性があるもの
- **パーサ限界**：本スクリプトが式を読めず、効果について何も主張しないもの

### 2026-12-11 時点の結果

| 項目 | 値 |
|---|---:|
| 台帳の行数 | 840 |
| コードが定義するカードID | 229 |
| 定義の総数（人数別バリアントを含む） | 235 |
| コードにあり台帳に無いID | 0 |
| 一次台帳が実装済みと主張してコードに無いID | 0 |
| コードにあるが一次台帳が未実装と主張するID | 182 |
| 既定レジストリに未接続のID | 2（A036, D009） |
| 差分が1件以上あるカード | 203 |
| うち**重い差分** | **8** |
| 情報提供の差分だけのカード | 194 |
| パーサ限界だけのカード | 1（B121） |

重い差分 8 枚（いずれも `src/cards` を直接読んで確認した）。

| ID | 日本語名 | 差分 | 確認した内容 |
|---|---|---|---|
| A005 | 粘土積み場 | `spec-cost-unrecorded`, `spec-points-unrecorded` | コードは費用 food 1・点数 0。仕様JSON `play.cost` / `printed_points` が `null` のまま。**仕様側の未記録**であって、コードの誤りではない。 |
| A037 | 大枠のこぎり | `effect-hook-unresolved-in-code` | `presets.rs` が意図的に `effects: vec![]` を積み、コメントで「語彙が交換効果を得るまで保留」と明記。仕様は `after_renovation` を記録。台帳側は `unverified` なので矛盾ではないが、**実装が効果を持たない事実**は記録する。 |
| B054 / B117 / B151 / B160 | 肥料運搬車 / 情報屋 / 小百姓 / 飲み屋の亭主 | `duplicate-id-across-builders` | 同じ ID が `verified_band_b_cards()` と `verified_b_onplay_simple_cards_extended()` の**両方**に定義されている。既定レジストリは重複を拒否するため、片方は到達しない。 |
| C117 | 補助作業員 | `kind-differs-from-*` | コードは `CardKind::MinorImprovement`（`new_mechanism_card_definitions`）、一次台帳・監査台帳・仕様JSON はすべて `occupation`。**3 対 1 で不一致**。 |
| D043 | ウサギ小屋 | `points-differ-from-spec` | 仕様は `printed_points: 1`。`band_d.rs` のローカル `card()` ヘルパーが `points: 0` を固定しており、呼び出し側から点数を渡せない。**点数 1 点が実装から落ちている**。 |

**これらはカード効果エンジン（`src/`）の範囲なので、本 PR では修正しない。**
台帳側の `review_status` も動かさない（`unverified` のまま）。記録のみ行い、
後続 Issue の入力とする。

### 2026-12-13 の再生成と分類追補

上表の作成後、`src/cards/counter_cards.rs`（#709 のカウンター21枚）と
後続の実装 PR（#746, #1149, #1160, #1162 等）が `main` に入ったが、
コミット済みレポート（`docs/card-implementation-diff.{json,md}`）と
分類ルールが追随しておらず `script-tests` の `Python unittest discovery`
が落ちていた。本更新で次を行う。

- コミット済みレポートを現在のツリーで再生成（`python3 scripts/card_impl_diff.py`）。
  コードが定義するカードIDは **229 → 256**、定義数は **235 → 262**。
- **分類追補**：仕様JSON の `review.implementation_status` が `not_started`
  （＝仕様側がエンジン実装をまだ主張していない）のカードについて、
  費用・点数の不一致（`cost-differs-from-spec`, `points-differ-from-spec`,
  `spec-cost-unrecorded`, `spec-points-unrecorded`）を**情報提供**として
  記録する。差分そのものは消さず件数・一覧には残る。構造的な重い差分
  （`duplicate-id-across-builders`, `kind-differs-from-*`,
  `effect-hook-unresolved-in-code`）は実装状態に関わらず重い差分のまま。
  実装状態を主張するカード（A005 `implemented`, B054 等 `tested`,
  C117 `implemented`, D043 `in_progress`）の費用・点数不一致は従来どおり重い差分。
- 結果として**重い差分は上表の8件のまま**（ピン付きのレビュー済み集合と一致）。

| 項目 | 値（2026-12-13） |
|---|---:|
| コードが定義するカードID | 256 |
| 定義の総数（人数別バリアントを含む） | 262 |
| コードにあり台帳に無いID | 0 |
| 一次台帳が実装済みと主張してコードに無いID | 0 |
| 差分が1件以上あるカード | 230 |
| うち**重い差分** | **8** |
| 情報提供の差分だけのカード | 221 |
| パーサ限界だけのカード | 1（B121） |

`not_started` のまま費用・点数がコードと食い違う11枚
（B021, B048, B055, C075, C120, D020, E031, E038, E051, E052, E056、
いずれも #709 の `counter_cards.rs` 定義）は情報提供として一覧に残り、
カードが着手された時点で台帳・仕様と突合する。**本更新は差分を解決せず
分類と記録を正したもので、`verified` への昇格は行わない。**

### 差分として数えないもの（誤検知の抑制）

- B102 のような `match players { 2 => .., 3 => .., 4 => .. }` による 1 ビルダー内の
  複数定義は `player-count-variants`（情報提供）。同じ ID が**別ビルダー**にある場合だけ
  重複として扱う。
- D009 の 2 羊は、このエンジンでは `Vec<(Good, u32)>` に載らないため「消費される
  動物前提条件」として表現されている。`cost-modelled-as-requirement`（情報提供）と
  して形状の違いを記録し、費用の誤りとは呼ばない。
- B121 の効果は `let mut v = ..; v.push(..)` で組み立てられており、本スクリプトは
  読めない。`effect-hook-not-modelled-in-parser`（パーサ限界）として
  **効果について何も主張しない**。

### 層化サンプル

`--sample-size`（既定 16）は、デッキ（A〜E）× 結果分類
（hard / parser-gap / hook-differs / informational / clean）のラウンドロビンで選ぶ。
デッキだけで層化すると全件が同じ `preliminary-says-unimplemented` を持ち、
一致率について何も言えなかったため。選ばれたカードは
`docs/card-implementation-diff.md` の 5 節に分類付きで並ぶ。

## 3. main との統合（2026-12-11）

`main` 側でも同じスキーム拡張が別 PR で入っていた（18列・全行空欄）。競合は
次の方針で解消した。

- **列は両方を残す**: main の 18 列 + 本 PR の `review_origin` = 19 列。
- **値は本 PR の 6 枚を残す**: main は全 840 行を空欄で開始したが、本 PR は
  `docs/card-verification-blockers.json` で区分が既に決まっていた 6 枚
  （A005, A060, D025, D059, D060, D159）を転記した。推測ではなく既存記録の移行。
- **検証は main の規則を土台に本 PR を加算**: main の
  「`unresolved` は `checklist_issue_url` 必須」はそのまま。
  main の「`checklist_issue_url` は `unresolved` 以外で禁止」だけは、
  `docs/card-catalog-audit-method.md` の表が「unresolved で必須」と定めるのみで
  他区分での保持を禁じていないため、**「文献照合が済んだのに URL が残る」
  場合だけを失敗**させる規則に置き換えた。
- 統合時に判明した 2 件のバグを修正した（いずれも回帰テストを追加）。
  1. main の区分別 reference_type 検査が `elif` の下で到達不能になっていた。
  2. その検査が未照合行にも適用され、区分だけ決まっている 6 枚を落としていた。
     「`verified` を支えられる出典か」の検査であり、`unverified` 行の
     分類ラベルを縛るものではない。

また main は仕様JSONの費用語彙を `cost`（配列）から `cost_expr`
（`item` / `all_of` / `one_of` / `by_round`）へ広げていた。差分スクリプトは
`cost_expr` を読むようにし、`one_of`（選択）と `by_round`（スケジュール）は
単一の配列で表せないため `spec-cost-not-comparable` として
**「比較不能」と「未記録」を区別**する。動物費用（D009 の羊2）は
`item.kind = animal` として読めるため、従来どおり
`cost-modelled-as-requirement` になる。

## 4. この変更が主張しないこと

- カード効果が公式ルールと一致すること（公式一次資料が無い）
- 台帳の `review_status` を `verified` に上げてよいこと（`verified` は 0 件のまま）
- 重い差分の解消方法（`src/` の変更は本 PR の範囲外）
- 差分の無いカードが正しいこと（三者が同じ誤りを持つ可能性は排除できない）

## 5. 再現手順

```sh
python3 scripts/validate_card_catalog.py --report /tmp/catalog-report.json
python3 scripts/card_verification_blockers.py
python3 scripts/card_impl_diff.py
python3 -m unittest tests.test_card_catalog_validator tests.test_card_impl_diff
```

CI（`card-catalog-audit.yml` / `script-tests.yml`）は上記のうち台帳検証・
ブロッカー検証・Python テストを実行する。`src/` を触っていないため
Rust の CI は `ci.yml` のフィルタでスキップされる。
