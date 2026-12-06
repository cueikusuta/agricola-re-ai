# FREEBBUFF_REVIEW: DeepAI 第1〜5章 遡及レビュー（#311〜#315）

## 概要
DeepAI 第1〜5章（PR #311〜#315）で実装された12枚のカードについて、経路一致・dispatcherテスト・P0発見を中心にレビューを行いました。

## レビュー対象カード
12枚: C076, C106, C111, C116, D100, D105, D109, E117, E107, E111, E113, E118

## 観点1: 経路一致（正本・dispatcher・legacy）
同一状態で `cards.rs` ヘルパ、`card_events.rs` dispatcher、legacy 複製を実行して比較。

- **一致**: C076, C106, D105, D109, E107, E111, E113, E117, E118, D100
- **不一致**: 
  - C111 — legacy `start_round_rewards` が `StartRoundGainIfFoodAtLeastRound` 未対応（実測 legacy 5 / dispatcher 6）
  - C116 — legacy `cards::play` は2番目の効果を発火しない（PR #312 本文に明記済み。実測 木0）

## 観点1の重大発見: P0 - 発火サイトの混雑
`resolve_phase_scan` はフェイズと条件だけで効果を選び、発火サイトを判別しない。
`HarvestFieldGain` / `HarvestFieldGainIfNoMinorPlayed` / `StartRoundGain*` は After フェイズ・条件常真のため、`dispatch_after_worker` でも発火する。

| 呼び出し | カード | 実測 |
|---|---|---|
| `dispatch_after_worker(DayLaborer)` | C106（野菜畑2） | 食料 +2 |
| 同上 | E117（小麦畑1） | 木 +2 |
| 同上 | E107（畑7） | 食料 +4 |
| 同上 | E111（小進歩なし） | 食料 +1・木 +1 |
| 同上 | C111（ラウンド4・食料4） | 食料 +1 |

エンジン全体でも C106 + 日雇いで食料 3 → 7（正しくは 5）。
DeepAI 以前の B057 でも同じ症状が出るため、**既存機構の欠陥**であり、第1〜5章のカードが露出を増やしたという位置づけ。
`registry.rs` には `EventKind`（RoundStart/Harvest/WorkerPlaced…）の索引が既にあるが、dispatcher が参照していない。

## 観点2: dispatcher テストと変異テスト
- dispatcher 経路テストがあるのは C106・C111（第1章）と C116（第2章）のみ。
- **第3〜5章の9枚は0件**（#317 で指摘された問題と同じ作り）。
- 変異テスト12件中11件は検出されるが、dispatcher 経路で守っているのは3枚だけ。
- D100 は閾値 4→3 の変異が `--lib` で未検出（テストデータに3点カテゴリがない）。

## 観点3: PR 主張の再測
- 追加 `#[test]` 数 8/2/4/2/4 → 主張（8/2/4/2/4）と一致
- プリセット35枚 `content_hash` = `e62c95c76bfdb96bd3b82a2affd3bbb86f8a30e4e243d46b65475e287291eccd`（`a5faf2d` と `65f2c2b` で同一）
- v5 フィクスチャ差分なし
- HEAD `cargo test --locked`: **649 passed / 0 failed**（#317 の主張と一致）
- `cargo fmt --check`: 合格
- `cargo clippy --locked -- -D warnings`: 合格
- 変異12件はすべて復元、`git diff` 空を確認
- レビュー用一時テストは削除済み

## 指摘一覧
| ID | 重大度 | 内容 |
|---|---|---|
| F-1 | P0 | dispatcher が発火サイトを判別せず収穫・ラウンド開始効果が全 After サイトで発火 |
| F-5 | P1 | 第3〜5章の9枚に dispatcher 経路テストなし／D100 閾値変異が未検出 |
| F-2 | P2 | C111 が legacy 未対応（legacy 5 vs dispatcher 6） |
| F-3 | P3 | C116 の legacy `cards::play` 非発火（仕様判断が必要） |
| F-4 | P3 | D100 のカテゴリ名リスト・閾値4が2箇所に重複 |

## 検証
- `cargo test --locked`（HEAD `65f2c2b`、一時テスト削除後）: 649 passed / 0 failed
- `cargo fmt --check`: 合格
- `cargo clippy --locked -- -D warnings`: 合格
- 変異12件はすべて復元、`git diff` 空を確認
- レビュー用一時テストは削除済み

## 曖昧なルール・範囲外
- カード効果解釈（D105 の累積スペース範囲、E118 の対象4スペース、E113 の増員3スペース等）は PR 本文の wiki 要約を前提とし、原文・画像の再確認はしていない。
- ルール疑義の判定は Issue 分離の対象。
- Web UI・Playwright・1,000試合シミュレーションは未実施（F-1 のため現状の数値は参考にならない）。

## 公式典拠
- 2016年改訂版 Lookout 公式ルール（同時発火効果の解決順・フェイズ）
- `docs/design.md`、`docs/roadmap-m7-onward.md`
- 各カードの出典 URL は PR #311〜#315 本文および `DEEPAI_PROGRESS.md` の記載による

## 関連
- #202（親）, #311〜#315（対象）, #317（第6章・レビュー済み）, #321（第8章・対象外}