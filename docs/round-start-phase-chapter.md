# 第2章 ラウンド開始前・準備フェイズ・労働フェイズ開始時トリガー（ch07）

対象 Issue の 15 枚のうち、**仕様 JSON の `review.status = bga_checked` かつ実装可能な 8 枚**を
実装した chapter。残り 7 枚は下記の理由で実装していない（推測実装は AGENTS.md 第3項・
PR #505 の前例に従わない）。

## 実装した 8 枚

| ID | カード | 発火タイミング | 実装 |
|---|---|---|---|
| A076 | わら粘土 (Cob) | 労働フェイズ開始 | `WorkPhaseStartOptionalExchange`（grain 1 → clay 2 + food 1、clay 1 以上が条件） |
| A096 | 受注生産職人 (Task Artisan) | on_play + 準備フェイズ（石材累積スペース新規定着） | `OnPlayGain`(wood 1) + `StartRoundGainIfStoneSpaceRevealed`(wood 1) |
| B070 | 新規購入 (New Purchase) | 収穫ラウンド開始前 | `StartRoundBuyCropsIfHarvestRound`（food 2→grain 1 / food 4→vegetable 1、各種1まで） |
| B089 | 馬手 (Groom) | on_play + ラウンド開始（石の家） | `OnPlayGain`(wood 1) + `StartRoundBuildStableIfStoneHouse`（wood 1 で厩 1） |
| B110 | 路面舗装工 (Pavior) | 準備フェイズ終わり | `StartRoundGainIfStoneStock`（stone 1 以上で food 1、ラウンド14 は vegetable 1） |
| B116 | 岸辺の林業者 (Shoreforester) | on_play + 「葦原」が空の状態で葦を受けたとき | `OnPlayGain`(wood 1) + `StartRoundGainIfReedBedReceivedReed`(wood 1) |
| C103 | 青果商 (Green Grocer) | ラウンド開始 | `StartRoundChooseExchange`（6 択の交換を 1 度だけ） |
| E102 | 獲得者 (Acquirer) | ラウンド開始 | `StartRoundBuyGoodForFamilyFood`（家族数と同数の food で品物 1 つ） |

## 発火タイミングの engine 対応

- **ラウンド開始前 / 準備フェイズ中・終 / ラウンド開始時**は、`Game::start_round` が累積補充
  （= 準備フェイズの終わり） immediately 後に回す `dispatch_start_round`
  （`EventKind::RoundStart`）の 1 回でまかなう。B110「各準備フェイズの終わり」と
  B070「収穫のある各ラウンドがはじまる前」は、どちらもこの dispatch 地点（補充後の
  スナップショット）で判定する。
- **労働フェイズ開始**は別地点として新設した `EventKind::WorkPhaseStart` +
  `dispatch_work_phase_start_with_accumulations`。`start_round` が round-start dispatch の直後にもう一度
  呼ぶ（準備フェイズが終わり、最初の労働者も置かれていない＝`used` は空）。
  保存形式は変えない（`EventKind` は列の末尾追加、`LOG_VERSION` 不変）。

## 任意選択の扱い（決定の記録）

`Game::start_round` は dispatch の `Transition` を破棄し、round 境界をまたぐ
PendingDecision を持てない（AGENTS.md 第8項、PR #505 と同じ制約）。よって各カードの
「任意」効果は固定 engine ポリシーで解決する（B009 むち / A001 雨除けと同じ手法）：

- A076 / C103: 実行可能なときだけ適用（A076 は grain と clay の両方があれば交換、
  C103 は印刷順の最初に実行可能な 1 交換だけ）。
- B089: stone house かつ wood 1 以上で法律サイトがあるときだけ厩を 1 建設。
- E102: 支払えるときだけ購入（PR #490 の E102「払えないときは何も消費しない」を維持）。
  PR #490 は open のままなので、その修正内容を実装側で尊重した。

## 記録した制限（推測しない）

- A096 の「小さい進歩」アクション付与: round-start dispatch に action grant のスロットが
  ないため、木材獲得のみ実装。アクション付与は未実装として記録。
- C103 の动物側（牛↔野菜・2 羊↔野菜）: round-start dispatch は動物配置計画を運べないため、
  definition には印刷どおり載せるが handler は动物オプションをスキップする。食料/小麦側の
  2 交換のみ解決。
- E102 の动物オプション（羊/猪/牛）: 同上の理由で `Good` 6 種のみ実装。

## 対象外にした 7 枚と理由

| ID | 状態 | 理由 |
|---|---|---|
| C123 | needs_resolution | 「労働フェイズ開始」の正確な時機（人の配置の前後）、粘土/石の家条件の同時成立、改築直後の発動の 3 点が spec で未解決。実装停止ゲート。 |
| C157 | needs_resolution | 「他の全てのプレイヤーより厳密に多い（単独最多）が 2 種類以上」の比較対象を spec 語彙に落とせていない。 |
| C159 | needs_resolution | 「漁」vs「小劇場」の累積比較の語彙化が未了。 |
| D048 | needs_resolution | 手札（非公開情報）の職業/進歩比較。AI 観測リークの設計が未確定。 |
| E088 | bga_checked | ラウンド開始の柵建設（wood 2→柵3本 / wood 3→柵4本）。柵建設の決まり方（牧場区域の決め方）を含み、round-start dispatch には配置計画チャネルがない。 |
| E126 | needs_resolution | 「4 択から 1 つ選ぶ」か「全部取れる」かが spec で未解決。 |
| E168 | needs_resolution | 空き部屋数（部屋数−家族数）と素材→動物マッピングの語彙化が未了。 |

## テスト

- `tests/ch07_round_start_phase_cards.rs` — 9 テスト（定義の spec 一致、A076 の発火・非発火、
  A096 の quarry 公開のみ、B070 の収穫ラウンド限定・各種 1 まで、B089 の石の家限定と
  厩数・木材、B110 の round 14 野菜、B116 の空き葦原のみ、C103 の双方向交換、
  E102 の支払い不可時の無消費）。
- 既存の round-start テスト（`ch06_round_start_gains.rs`）と既定 registry の
  パリティ テストはそのまま通る（新カードは `verified_round_start_phase_cards()` に分離）。

## 仕様 JSON の更新

8 枚の `review.implementation_status` を `implemented` に更新し、`implementation_notes` を追加。
`review.status` は `bga_checked` のまま（公式照合はしない）。