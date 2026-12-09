# カード実装 PR 5 本の独立検証記録（2026-12-09）

マージ済みのカード実装 PR 5 本について、『アグリコラ リバイズド』（2016 年改訂版）の印刷カード本文と実装を独立に照合した記録です。**コードの修正は行っていません。** 各 PR への指摘は重大度（重大・中・軽微）別に当該 PR のコメントとして投稿済みです。

## 対象と結論の一覧

| PR | 内容 | 枚数 | 結論 | コメント |
|---|---|---|---|---|
| [#868](https://github.com/cueikusuta/agricola-re-ai/pull/868) | Issue #580 アクションスペース使用時トリガー | 25 | **要修正**（重大 4・中 3・軽微 2） | [#issuecomment-7547704027](https://github.com/cueikusuta/agricola-re-ai/pull/868#issuecomment-7547704027) |
| [#870](https://github.com/cueikusuta/agricola-re-ai/pull/870) | D 帯 3+/4+ 人専用 6 枚の実装＋未実装 2 枚の記録 | 8 | **要修正**（重大 1・中 2・軽微 2） | [#issuecomment-7547709578](https://github.com/cueikusuta/agricola-re-ai/pull/870#issuecomment-7547709578)＋[訂正](https://github.com/cueikusuta/agricola-re-ai/pull/870#issuecomment-7547713793) |
| [#876](https://github.com/cueikusuta/agricola-re-ai/pull/876) | Issue #595 カード上カウンター基盤と 21 枚 | 21 | **要修正**（重大 2・中 2・軽微 2） | [#issuecomment-7547722817](https://github.com/cueikusuta/agricola-re-ai/pull/876#issuecomment-7547722817) |
| [#855](https://github.com/cueikusuta/agricola-re-ai/pull/855) | C082 / C092 / C107 / C113 / C138 | 5 | **要修正**（重大 3・中 2・軽微 3） | [#issuecomment-7547734348](https://github.com/cueikusuta/agricola-re-ai/pull/855#issuecomment-7547734348)＋[訂正](https://github.com/cueikusuta/agricola-re-ai/pull/855#issuecomment-7547736358) |
| [#883](https://github.com/cueikusuta/agricola-re-ai/pull/883) | E073 大鎌 | 1 | **要修正**（重大 1・中 1・軽微 2） | [#issuecomment-7547741384](https://github.com/cueikusuta/agricola-re-ai/pull/883#issuecomment-7547741384)＋[訂正](https://github.com/cueikusuta/agricola-re-ai/pull/883#issuecomment-7547745498) |

先行して他担当が独立検証コメントを投稿済みの PR（#918 / #912 / #911 / #888 / #887）と、検証記録のみの docs PR（#853 / #860 / #861）、未マージ PR（#634 / #725）は対象から除外しました。

## 一次資料

台帳 `data/bga-card-base-ledger.csv` には `card_text` 列が無いため、印刷文は外部の一次資料から引用しています。

- **BGA アグリコラカード情報 wiki**（`https://agricola.cloudfree.jp/?p=<番号>`）: 日本語のカードページ。条件・コスト・勝利点・効果文・寸評。
- **AgricolaDB**（`https://db.agricolajp.dev/AG2/card/<ID>/`）: 公式日本語訳つきのカードテキスト。前提条件（「前提 職業1」など）が独立した項目として載っており、本検証の主要な根拠です。
- **リポジトリ内**: `data/bga-card-base-ledger.csv`（コスト・条件・印刷点）、`data/bga-card-specs/*.json`（仕様 JSON）、`src/` の実装。

## 共通して見つかった 3 つの型

5 本すべてに、次の 3 つの型の不具合が現れました。**個別のカード名より、この 3 つの型を先に把握するほうが全体像を掴みやすいです。**

### 型 1: カード定義にコスト・前提条件・勝利点が入っていない

`CardDefinition { cost, points, effects }` のうち `cost` / `points` が空・0 のまま登録され、`CardEffect::Prerequisite` も付いていない型です。`CardDefinition.cost` は `card_costs()`（`src/cards/mod.rs` 3065–3114）と `affordable()` がそのまま支払いに使うため、**無料で出せてしまいます**。

台帳の `cost` / `prerequisite` / `printed_points` と機械比較した結果は次のとおりです（括弧付きパスは定義箇所）。

| PR | カード | 欠落 |
|---|---|---|
| #868 | C025 蒸気機械 | コスト木材2（`action_space_trigger_cards.rs`） |
| #868 | C026 脱穀棒 | コスト木材1 |
| #868 | C028 教師机 | コスト木材1＋前提 職業1 |
| #868 | D016 木製ホエイ桶 | コスト木材1＋食料1 |
| #868 | D028 書き机 | コスト木材1＋前提 職業2＋勝利点1 |
| #868 | C015 猟師の囲い | 前提 職業2 |
| #868 | C020 もぐら鋤 | 前提 ラウンド9以降に出す |
| #876 | B019 突き鋤 | 前提 職業1以上 |
| #876 | B021 干し草倉 | 前提 職業1 |
| #876 | B048 森の石 | コスト木材2／石材1 の選択制（実装は無料） |
| #876 | E052 小部屋 | コスト「葦1＋木**または**レンガ1」（実装は木材固定） |

前提条件のうち、`職業N` は既存の `CardRequirement::MinimumOccupations(n)` でそのまま表現できます。`ラウンド9以降` は `RoundAtLeast` が未定義のため追加実装が必要です。

### 型 2: 給餌計画（`FeedingPlan`）のフラグを本番コードが立てない

給餌フェイズで任意効果を選ぶカードは `FeedingPlan` のフラグで実装されていますが、**本番の給餌計画生成 3 経路がどれもフラグを `true` にしません**。結果としてカードは「プレイしても何も起きない無効果カード」になります。

本番の 3 経路:

1. `SimpleHarvestDetails::plan_feeding`（`src/harvest.rs:419`）: E091 の `e091_plow_buys` だけを設定
2. `web::Session::harvest`（`src/web.rs:645–660`）: 人間席の JSON を受け取り、CPU 席は `FeedingPlan::default()`
3. `web/index.html` の `harvestPayload()`（1085–1091 行）: 送るのは `priorities` / `preserve_pairs_first` / `extra_crafting` / `c049_buys` / `c041_receive` のみ

該当カード:

| PR | カード | フラグ | 印刷文 |
|---|---|---|---|
| #855 | C092 秋の母 | `c092_grow_family` | 収穫の前、空き部屋があれば食料3で家族を増やす |
| #855 | C107 パン職人 | `c107_bake_grain` | 出したとき、および食料供給フェイズのはじめにパンを焼く |
| #855 | C113 冬場の管理人 | `c113_buy_vegetable` | 収穫の終わりに食料ちょうど2で野菜1を購入 |
| #870 | D155 黒檀細工職人 | `d155_wood` | 収穫のたび、木材1を食料1＋小麦1に交換 |
| #870 | D133 ビール露店経営者 | `d133_brew` | 木材1＋小麦1をボーナス1点＋食料2に交換 |
| #883 | E073 大鎌 | `e073_full_harvest_field` | 畑フェイズに1つの畑の全量を収穫 |

**効果の計算式そのものは正しい**ものが多いです（D133・D155・C113・E073 の機制はユニットテストで検証されており、印刷文と一致します）。問題は入力が常に「辞退」になることです。

同型の既存カード（本 5 本の責務外）: A118・C041・C049・D070・D072・E058・E112。

### 型 3: サブアクションの付与条件・回数・対象が印刷より広い／狭い

| PR | カード | 差異 |
|---|---|---|
| #868 | A149 塗装美術家 | 印刷は「1 部屋につき葦 1 安く」。実装は `2u32.saturating_sub(reed_discount_per_room)` で**定数 2** から引くため、部屋数に比例しない（`src/card_events.rs:5877–5901`） |
| #868 | A115 森林官 | 印刷は「畑 1 つ**にだけ**種をまく」。実装は既存 `PendingKind::SowAction` を再利用し、空き畑すべてに蒔ける（`src/card_events.rs:5845–5860`、`src/pending.rs:761–782`） |
| #868 | B026 耕地の垣根 | 印刷は「本来の 2 つのうち**一方の代わり**」。実装は使用**後**に柵建設を追加（蒔く＋焼く＋柵が同時に可能） |
| #868 | B015 工作台 | 印刷に無い `PassiveRule::WoodenRoomCost(2)`（B013 家具職人小屋の効果）が付いている。`src/engine.rs:407` で実際に参照される |

## 型 2 の詳細（最重要）

給餌計画の経路を図にすると次のようになります。

```
[人間] web/index.html harvestPayload()
          └─ priorities / preserve_pairs_first / extra_crafting / c049_buys / c041_receive のみ送信
       ↓
[サーバ] Session::harvest()          src/web.rs:645
          └─ plans[0] = 受信した plan、plans[1..] = FeedingPlan::default()
       ↓
[CPU] 各 seat の plan_feeding()      src/harvest.rs:419 SimpleHarvestDetails
          └─ e091_plow_buys だけ設定、他は default（＝辞退）
       ↓
[実行] Game::harvest() → feed()      src/harvest.rs:1452, 1460
          └─ plan.d155_wood / d133_brew / c092_grow_family /
             c107_bake_grain / c113_buy_vegetable / e073_full_harvest_field
             を読むが、常に false / 0 / None
```

修正するには、(a) `web/index.html` の `feedingFields()` に所有カードに応じた入力欄を追加し、(b) `SimpleHarvestDetails::plan_feeding` で所有カードと資材から妥当な既定値を選び、(c) `FeedingPlan` の `validate()` に印刷の回数上限・対象制約を入れる、の 3 点が必要です。

## PR 別の詳細

### #868（Issue #580 アクションスペース使用時トリガー 25 枚）

- 台帳との機械比較で 25 枚中 7 枚に差異（上表 型 1）。C025・C026・C028・D016 はコスト未実装、D028 はコスト＋前提＋勝利点。
- `CardEffect::Prerequisite` の出現数がファイル内で **0**。`MinimumOccupations` / `RoundAtMost` で表現可能なものも含めて前提条件が丸ごと欠けています。
- A095 釣り師の「食料 2 以下しかない漁」は `previous_player` スナップショットとの食料差分で正しく実装。C131 の「授業スペースが占有」は `used_spaces`、E131 の「ラウンド最後の人物」は `workers_placed + 1 == work_quota` で一致。C091・D090・E141 も AgricolaDB の公式テキストと一致しました。

### #870（D 帯 3+/4+ 人専用 6 枚＋未実装 2 枚）

- D144 / D160 / D163 / D166 / D168 の 5 枚は印刷文と完全一致。D165 の「左右隣接」を `Space` に座標が無いため実装しない判断、D129 の「木材を 5 枚まで捨てる」を機構不足として保留する判断はいずれも妥当です。
- D155 / D133 は型 2 で発動しません。PR 本文は `FeedingPlan` で実装済みとしていますが、フラグを立てる本番コードがありません。
- **初回コメントで「D133 の交換レートの向きが逆」と書きましたが、これは誤りでした。** `src/harvest.rs:1460–1481` と `tests/d155_d133_feeding_exchanges.rs` を再確認したところ、木材 1＋小麦 1 を支払って食料 +2・ボーナス点 +1 で正しく実装されています。当該 PR に訂正コメントを投稿済みです。

### #876（Issue #595 カード上カウンター基盤と 21 枚）

- 共通基盤（`CardCounterWhen` / `AddGoodsToCard` / `TakeGoodsFromCard` / `PlaceFieldTilesOnCard` / `PlowFieldTilesFromCard` / `ScoreBonusRule::WoodOnCardExceptPositions`）の設計は妥当で、21 枚の多くは印刷文と一致。
- 差異は B019（前提 職業 1 以上）・B021（前提 職業 1）・B048（コスト木材 2／石材 1 が無料）・E052（葦 1＋木またはレンガ 1 の選択制が木材固定）。
- `E038 釣竿集め` は台帳 `職業3` に対し spec JSON の `prerequisites` が空配列で、実装にも `Prerequisite` がありません。

### #855（C082 / C092 / C107 / C113 / C138）

- コスト・勝利点・C082 の 4 種資材購入・C138 の 4 択は完全一致。
- C092 / C107 / C113 が型 2 で発動しません。
- C092 は空き部屋の判定が無く、`pre_harvest_growth_cost`（`src/harvest.rs:999–1013`）がカードの存在だけを見て無条件に `grow()` を呼びます。
- C107 の「出したとき」半分（`OnPlayOptionalBakeBread`）は play 経路の解決箇所を特定できず、出したターンに焼けるか未確認です。

### #883（E073 大鎌）

- コスト木材 1・勝利点 0・機制の意味論（選んだ 1 畑の `remaining` 全量収穫）は印刷文と一致し、ユニットテスト `e073_full_harvest_field_yields_the_entire_stack` で検証されています。
- ただし型 2 により、実戦では `e073_full_harvest_field` が常に `None` のため発動しません。
- spec JSON と PR 本文で英名が `Scythe` / `Great Scythe` に揺れています。

## 再現手順（コスト・前提・点数）

台帳と実装の機械比較は次の手順で行いました。括弧の対応を数えるパーサで `occ()` / `minor()` / `CardDefinition { .. }` の第 2 引数（`cost`）と `points` を取り出し、台帳の `cost` / `prerequisite` / `printed_points` と突き合わせます。

```python
import re, csv

GOOD = {'wood': 'Wood', 'food': 'Food', 'stone': 'Stone', 'reed': 'Reed',
        'clay': 'Clay', 'grain': 'Grain', 'vegetable': 'Vegetable'}

def ledger_cost(s):
    s = (s or '').strip()
    if s in ('', 'none', 'ー', '—'):
        return []
    out = []
    for part in re.split(r'[;,]', s):
        part = part.strip()
        if part and ':' in part:
            k, v = part.split(':')
            out.append((GOOD[k], int(v)))
    return sorted(out)

def rust_cost(expr):
    return sorted((g, int(n))
                  for g, n in re.findall(r'\(Good::(\w+),\s*(\d+)\)', expr or ''))
```

`data/bga-card-base-ledger.csv` には `unknown` という値も入っているため、その場合は比較をスキップします（E052 などは台帳側の更新も必要です）。

## 型 2 の再現手順

```bash
# 1. フラグを立てる本番コードが無いことを確認
grep -rn "d155_wood\|d133_brew\|c092_grow_family\|c107_bake_grain\|c113_buy_vegetable\|e073_full_harvest_field" src/

# 2. 本番の給餌計画生成 3 経路を確認
sed -n '413,432p' src/harvest.rs     # SimpleHarvestDetails::plan_feeding
sed -n '645,660p' src/web.rs         # Session::harvest
sed -n '1085,1091p' web/index.html   # harvestPayload()
```

## 修正案（優先順位）

1. **型 1（コスト・前提・勝利点）**: 各定義に `cost` / `points` / `CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(n) }` を追加。`RoundAtLeast(u8)` を `CardRequirement` に追加（`RoundAtMost` の鏡）。
2. **型 2（給餌計画）**: `FeedingPlan` のフラグを所有カードから既定値として立てる `SimpleHarvestDetails` の拡張と、`web/index.html` の給餌 UI 追加。C092 の空き部屋判定も同時に。
3. **型 3（サブアクションの制約）**: A149 は `reed_discount_per_room * rooms` を合計で引く形に、A115 は `valid_sites` を 1 件に絞る追加フィールド、B026 は「代替」を表現できる `grant` への置き換え、B015 は `WoodenRoomCost(2)` の削除。
4. **台帳・spec JSON の再同期**: `implementation_status`、`bga-card-specs` の `prerequisites` / `cost` / `notes`。

## 検証できなかった項目

- `cargo` / `rustc` がサンドボックスに無いため、`cargo test` / `clippy` / `fmt` は実行できていません。検証はコードの静的な読み取りと台帳・spec との機械比較に基づきます。
- E038 の「カード上の木材の位置（1・4・7・10 番目を除く）」はカード画像との照合が必要で、今回は画像照合まで行えていません。
- C107 の「出したとき」半分が play 経路で解決されるかは特定できていません（`OnPlayOptionalBakeBread` のハンドラが見当たりませんでした）。
