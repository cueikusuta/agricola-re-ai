# D/E帯 needs_resolution 20枚 仕様確定結果

- ブランチ: `spec/de-unresolved-20`
- 対象: D039 / D058 / D059 / D060 / D067 / D069 / D083 / D110 / D113 / D115 / E021 / E027 / E047 / E048 / E052 / E053 / E057 / E121 / E122 / E127
- 結果: 19枚 `bga_checked`、E052のみ `partial`
- 実装: 未着手（`review.implementation_status` は全枚 `not_started` のまま）。Rustコード・ゲーム挙動は変更していない。
- マージ: 禁止。

## 判定方法

1. 日本語BGAカードページ（各カードの `https://agricola.cloudfree.jp/?p=` ページ）でコスト・前提・得点・効果・注記を確認。
2. 英語カード一覧（`https://agricola.cloudfree.jp/cardlist_en/`）でカードID・英語名・コスト/効果の対応を照合。
3. BGAと既存台帳が食い違う場合はBGAを優先。カード原文はリポジトリに転載せず、仕様に必要な意味だけを記述。
4. `play.cost` は「未記載の基本コスト＋代替コスト」ではなく、BGAのコスト欄全体をコストとして扱った。

## D帯（10枚）

| ID | カード | 判定 | 確定内容（要約） |
|---|---|---|---|
| D039 | トリュフスライサー | `bga_checked` | 木材累積スペース使用後、猪1以上・食料1以上なら食料1で1点。1使用1回。 |
| D058 | 種子散布機 | `bga_checked` | 野菜播種を含むアクション終了時、播種後の野菜畑1つにつき食料1。 |
| D059 | 掘り土窯 | `bga_checked` | かまど返却。いつでも野菜1→3、猪1→3、羊1→2、牛1→3。パン焼きは穀物1→2を上限なし。 |
| D060 | 大製陶所 | `bga_checked` | いつでも粘土1→食料2。最終得点3/5/6/7粘土→1/2/3/4点。 |
| D067 | 刈り取りフック | `bga_checked` | 4/7/9/11/13/14の次3つに穀物1を自動配置。各開始時に取得。 |
| D069 | 小温室 | `bga_checked` | 現在+4/+7のラウンドスペースに野菜1。開始時に食料1で任意取得。 |
| D083 | 残飯 | `bga_checked` | コストは食料2または小麦1。柵スペース取得時、柵建設前に猪1。 |
| D110 | 養魚家 | `bga_checked` | 漁1/2/3以上で葦原/粘土坑/森使用時に食料2。使用前の累積で判定。 |
| D113 | 食料商人 | `bga_checked` | 収穫小麦1につき食料3で野菜1。畑の最後の1粒は食料2。 |
| D115 | 飼い葉の栽培人 | `bga_checked` | 繁殖フェイズで新生家畜1頭につき、受入可能な畑1つに播種。空畑限定ではない。 |

D110はBGA注記の「ちょうど1/2」ではなく、カード効果と英語一覧の「1/2/3以上」を採用した。

## E帯（10枚）

| ID | カード | 判定 | 確定内容（要約） |
|---|---|---|---|
| E021 | 羊皮の絨毯 | `bga_checked` | コストは羊1。占有されていても任意の「子を欲しがる」スペースを使える。 |
| E027 | 貯金箱 | `bga_checked` | 労働フェイズ終了時に自分の供給から食料1を任意でカードへ。食料6で大進歩1つを無料建設。 |
| E047 | 樹液採取器 | `bga_checked` | コストは木1+石1。アクションスペースの木獲得1以上で次のラウンドに食料1。開始時に取得。 |
| E048 | 町役場 | `bga_checked` | コストは木2+粘土2。食料供給フェイズ開始時に粘土の家で1、石の家で2。 |
| E052 | 小部屋 | `partial` | 部屋1つにつき一般供給から食料1をカードへ。食料供給開始時に全取得。コストのORのみ未表現。 |
| E053 | ボアスピア | `bga_checked` | コストは木1+石1。繁殖フェイズ以外の猪取得1頭につき食料4へ任意交換。 |
| E057 | チーズフォンデュ | `bga_checked` | コストは粘土1。パン焼き時に羊1以上で+1、牛1以上で+1。両方で+2。 |
| E121 | 丘の耕作者 | `bga_checked` | 小麦の種で粘土2、野菜の種で粘土3。レンガではなく粘土。 |
| E122 | 小作農 | `bga_checked` | 進歩の支払い後、木1または粘土1をちょうど1つ選択。両方は不可。 |
| E127 | 勤勉な農夫 | `bga_checked` | 上限4点の8部門中3部門がちょうど4点で部屋1つを任意無料建設。柵付き厩は牧場と別。 |

## 未確定・基盤追加が必要な点

### E052のコストOR（`partial`）

- 実際のコストは「葦1 + 木1または粘土1」。
- 現行 `play.cost` は排他的ORを表現できない。片方に固定すると誤仕様になるため `cost: null` とし、`unresolved_fields` に理由を残した。
- 必要語彙: コスト選択（OR）。実装は行っていない。

### 仕様確定後に実装基盤が必要な点

- `any_time`（D059/D060/E027）: フリーアクションの受付窓・連続実行・取消・再演ハッシュ。
- `harvest_feeding_phase_start` / `harvest_breeding_phase`（E048/E052/D115）: 収穫フェイズ細分フック。
- `newborn_animals_gained`（D115）、`score_categories_at_max`（E127）、`space_kind`（D039）、`vegetable_sown_this_action`（D058）、`gained_good_from_action_space`（E047）: 状態参照・イベント記録。
- `optional_repeatable_purchase`（D113）: 1粒ごとの任意購入API。

## 更新ファイル

- `data/bga-card-specs/` の対象20枚: 効果・コスト・前提・判定・出典確認日を更新。
- `data/bga-card-tests/D113.json`、`D115.json`、`E052.json`、`E121.json`、`E122.json`: 確定仕様に合わせて期待値・トリガー・資源名を整合。
- `docs/rule-decisions.md`: 20枚の解釈・出典・未確定点を追記。
- `docs/bga-card-effect-vocabulary.md`: 追加trigger/predicate/kind/数量式と、実装未整備点を追記。

## 検証

```text
python scripts/validate_bga_card_specs.py
{
  "spec_records": 797,
  "spec_by_review": {
    "bga_checked": 484,
    "needs_resolution": 307,
    "partial": 6
  },
  "cards_with_test_contracts": 797,
  "errors": []
}
```

- 対象20枚のうち `needs_resolution` は0枚。
- Python 3.12.10 の `python` で実行（この環境では `python3` エイリアスが無効）。
- `python scripts/card_verification_blockers.py`: `problems: []`。
- `python scripts/validate_card_catalog.py`: `errors: []`。
- Rust変更なし。`cargo fmt` / `clippy` / テストのローカル実行対象なし。

### Actions（実行HEAD `40a55427`、workflow_dispatch。以降はdocsのみ）

- Pipeline Gates: success（job `Pipeline gates (spec/catalog/blockers)`）https://github.com/cueikusuta/agricola-re-ai/actions/runs/47902082814
- Rust CI: success（rustfmt / clippy / nextest / seeded performance）https://github.com/cueikusuta/agricola-re-ai/actions/runs/47902320563
- Script test suites: failure（既存不具合）https://github.com/cueikusuta/agricola-re-ai/actions/runs/47902327943
  - `data/bga-card-tests/C071.json` の欠落と、A134のbuilder出力不一致。
  - `origin/main`（`40513fc3`）のdetached worktreeでも同じ2件が失敗することを確認済み。
  - このPRの変更ファイルにC071/A134は含まれない。

`pull_request` イベントではチェックが登録されず、PRの必須チェックとしては未登録のまま。

## GitHub

- ブランチ: `spec/de-unresolved-20`
- PR: [#844](https://github.com/cueikusuta/agricola-re-ai/pull/844)
- マージ禁止。
