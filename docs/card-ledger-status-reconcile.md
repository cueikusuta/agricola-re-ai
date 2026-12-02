# 台帳・仕様・実装の implementation_status 照合（14枚）

対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
基準 main: `6650320`（2026-12-02）。**コード・テストは変更しない。** 記録（台帳・仕様JSON・ビルダー）のみを実態に合わせる。

## 0. 目的と方法

この14枚は `data/bga-card-base-ledger.csv` ではすべて `implementation_status = not_started` だが、コードにはIDの記載がある。
1枚ずつ「定義」「プールへの登録」「効果ハンドラが実際に動くか」「テスト」を読み、台帳と仕様JSONの状態を決めた。

判定の語彙（`schemas/bga-card-spec.schema.json` の `review.implementation_status`）:

| 値 | 本稿での意味 |
|---|---|
| `not_started` | 定義がない、または効果に着手していない |
| `in_progress` | 定義・登録はあるが、効果の一部欠落・休眠・未接続でゲーム中に正しく動かない |
| `implemented` | 定義・プール登録・効果ハンドラが揃い、仕様の効果を表現している |
| `tested` | `implemented` に加え、本番経路を通る統合テストがある（本稿では既存判定の A145 のみ） |

「コードに `verified_*` の定義がある」だけでは `implemented` としない。`cards/mod.rs` の `verified_basic_card_set`（2人プリセット）と
`registry.rs` の `build_default_registry`（全プール）のどちらかに入り、かつ `card_events.rs` の汎用走査で効果が適用されることを条件にした。

## 1. 一覧（台帳 / 仕様JSON の before → after）

| ID | カード | 台帳 | 仕様JSON | 定義（main） | 登録 | 効果の実態 | テスト |
|---|---|---|---|---|---|---|---|
| A036 | ファサード彫刻 | not_started → **in_progress** | implemented → **in_progress** | `presets.rs:3025` `OnPlayExchange`（cap はラウンドから動的導出） | **なし**（`verified_exchange_cards` は `registry.rs:1175-1200` にも `mod.rs:3636-3665` にも無い） | ハンドラ `card_events.rs:733` は完成。カードがプールに入らないため対戦では出せない | `tests/ch06_onplay_exchange.rs`（normal/capped/optional）, `presets.rs:3080` |
| A037 | 大枠のこぎり | not_started → **in_progress** | not_started → **in_progress** | `presets.rs:1470-1478`（`effects: vec![]`） | `registry.rs:1177` / 2人プリセット `mod.rs:3655` | 費用と種別のみ。改築後の交換（木1→麦1+1点）の語彙が無く空効果 | `renovation_followup_tests.rs:495` が空効果を固定 |
| A042 | 森の湖畔荘 | not_started → **implemented** | not_started → **implemented** | `presets.rs:325-336`（Fishing→木1、Forest/Copse/Grove→食1） | `registry.rs:1155` / 2人プリセット `mod.rs:3642` | `AfterWorkerGain` を `card_events.rs:843` で適用 | `presets.rs:534,539,544,554` |
| A049 | 営巣地 | not_started → **implemented** | not_started → **implemented** | `presets.rs:1373-1386` | `registry.rs:1177` | `StartRoundGainIfAccumulationGrew` を `card_events.rs:1151` で適用（走査条件 `:1722`） | `presets.rs:2160-2172` |
| A050 | ミルクがめ | not_started → **implemented** | not_started → **implemented** | `presets.rs:1300-1319`（自分3食+他1食） | `registry.rs:1177` | `AfterAnyWorkerGain` / `AfterAnyWorkerOthersGain` を `card_events.rs:1263-1264` で適用 | `presets.rs:1667`（実ディスパッチ） |
| A051 | 流し網船 | not_started → **implemented** | not_started → **implemented** | `presets.rs:337-343` | `registry.rs:1155` / `mod.rs:3642` | `AfterWorkerGain` | `presets.rs:506,511,520` |
| A077 | 背負いかご | not_started → **in_progress** | not_started → **in_progress** | `presets.rs:734-748`（on_play の粘土1のみ） | `registry.rs:1176` | Pig Market の any-player 粘土2が**未実装**。`AfterAnyWorkerGain` は既にある（`card_events.rs:1263`）ため語彙不足ではない | `presets.rs:839,849`（on_play のみ） |
| A090 | 鋤職人 | not_started → **in_progress** | not_started → **in_progress** | `presets.rs:2836-2848` | `registry.rs:1181` | ハンドラ `card_events.rs:1286` はあるが、汎用走査が `:1982` で false（ラウンド開始の決定チャネル未整備）→ ゲーム中は発動しない | `tests/ch06_round_start_gains.rs:119`（構造のみ） |
| A121 | レンガの刻印打ち | not_started → **implemented** | not_started → **implemented** | `presets.rs:395-410`（Lessons/ExtraLessons/ClayPit） | `registry.rs:1155` / `mod.rs:3642` | `OnPlayGain` + `AfterWorkerGain` | `presets.rs:570-680`, `tests/a121_extralessons.rs` |
| A122 | 鍋パン作り | not_started → **implemented** | not_started → **implemented** | `presets.rs:964-971` | `registry.rs:1160` / `mod.rs:3649` | `AfterWorkerGain`（粘土2+木1） | `presets.rs:1049,1061,1076` |
| A151 | 吟遊楽人 | not_started → **in_progress** | not_started → **in_progress** | `presets.rs:2853-2866`（4人前提+コピー） | `registry.rs:1181` | ハンドラ `card_events.rs:1298` はあるが汎用走査 `:1983` が false → 発動しない | `tests/ch06_round_start_gains.rs:136`（構造のみ） |
| A152 | 夜学生 | not_started → **in_progress** | not_started → **in_progress** | `presets.rs:2870-2883`（4人前提+Lessons過少時） | `registry.rs:1181` | ハンドラ `card_events.rs:1307` はあるが汎用走査 `:1984` が false → 発動しない | `tests/ch06_round_start_gains.rs:155`（構造のみ） |
| A145 | 綱作り | not_started → **tested** | tested（変更なし） | `presets.rs:1242-1253` | `registry.rs:1177`（2人プリセットは `mod.rs:3657` で除外） | `AfterHarvestGain` を `card_events.rs:1216` で適用 | `tests/harvest_feeding.rs:172`（本番経路） |
| A157 | ボヘミアン | not_started → **implemented** | not_started → **implemented** | `presets.rs:1357-1369` | `registry.rs:1177`（2人プリセットは `mod.rs:3657` で除外） | `StartRoundGainIfLessonsOccupants` を `card_events.rs:1147` で適用（走査条件 `:1719`） | `presets.rs:2147-2158` |

## 2. 判定で重視した3点

### 2.1 定義だけでは implemented にしない

A036 は効果の実装もディスパッチャ契約テストも揃っているが、`verified_exchange_cards()` が `build_default_registry` の
`independent_cards`（`registry.rs:1175-1200`）に含まれず、`verified_basic_card_set`（`mod.rs:3636-3665`）にも入れていない。
そのため `card_pool` / `card_set_for_game` から到達できず、実戦では使えない。`in_progress`（未接続）とした。
2人プリセットから外している理由は `presets.rs:3021-3022` に「MCTSダイジェストを変えないため」と明記されており、除外自体は意図的である。それでも一般プールにも入っていない以上、記録は未接続のままとする。

### 2.2 空効果・休眠は in_progress

A037 は費用と種別だけの登録で `effects` が空。A090/A151/A152 は効果ハンドラまで書かれているが、
`card_events.rs:1970-1985` の汎用走査が「ラウンド開始の決定チャネルが無い」として false を返すため、ラウンド開始時に何も起きない。
いずれも「動く」とは言えないので `in_progress` とした。

### 2.3 語彙があっても未実装なら in_progress

A077 の第2効果（Pig Market を誰かが使うたび粘土2）は、`presets.rs:734-736` のコメントが「語彙が無い」としているが、
現在は `AfterAnyWorkerGain` / `AfterAnyWorkerOthersGain` が存在する（`card_events.rs:1263-1264`、A050 が使用）。
コメントが古いだけで、効果自体は未実装。`in_progress` とし、Issue 化は本PRでは行わない。

## 3. 仕様との差で残したもの

- A121 の実装は Lessons に加えて ExtraLessons でも粘土1を得る。仕様JSON の `worker_space_used.spaces` は `lessons`/`clay_pit` のみ。
  ExtraLessons は拡張スペースで、実装は「Lessons と同扱い」の拡張。**効果の意味は変えない**ため、本PRでは仕様の effects を触らず注記に留める。
- A042 の Forest/Copse/Grove の読み（Forest のみか）は文献論点として PR #411 が進行中。本PRは現行仕様（3スペース）を変えず、状態だけ記録する。
- A090/A151/A152 の休眠は PR #600（ラウンド開始前トリガー）など別系列の作業で解消されうる。本PRでは状態を記録するだけ。

## 4. 台帳と仕様JSONの同時更新

`scripts/build_bga_card_specs.py` が仕様JSONの生成元で、`tests/test_bga_card_specs_builder.py` が再生成一致を検査する。
そのため、仕様JSONを変えるカードはビルダーの `CARDS` エントリも同じ内容に更新した。
例外は A090 で、`393903d`（#229 の重複エントリ削除）以降ビルダーに載っておらず、JSONのみを更新した。

## 5. 変更しないもの

- `src/` / `tests/` のコード、`review.status`、`eligible_*`、`bga_implemented_at`、効果文。
- 台帳の `notes` 列は既存慣行（実装行は空）に合わせて空のまま。理由は本稿とPR本文に書く。
