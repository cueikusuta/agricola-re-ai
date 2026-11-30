# 残りラウンド数で量が変わる効果 — 洗い出しと実装（Freebuff）

- ブランチ: `feat/freebuff-remaining-rounds-cards`
- 基点: `origin/main`（3b3149c）
- 目的: 仕様JSON（`data/bga-card-specs/`）と main の実装から「あと何ラウンドあるか」で量・得点が変わる効果を洗い出し、共通化しながら実装する。
- 方針: PR は作成まで（マージしない）。他担当の進行範囲（未来ラウンドスペースへの配置、部屋建築後・改築後の獲得、A034、仕様JSON新規作成、台帳の card_text 転記、D007、PR #331/#439/#544、終了時得点・交換・収穫時・動物と牧場・ラウンド開始時獲得・厩の別依頼範囲）には触れない。

## 1. 洗い出し（仕様JSONの `remaining_rounds` / `rounds_remaining` / `rounds: "remaining*"`）

| ID | カード | 仕様上の形 | 今回の扱い |
|---|---|---|---|
| A135 | 家畜官 Animal Reeve | on_play 木材テーブル（1/3/6/9） | **実装済み（閾値解釈を修正）** |
| A033 | 新しい土地 Big Country | on_play ラウンド数×（食料2・1点） | **新規実装** |
| A136 | 監督官 Drudgery Reeve | on_play 木材テーブル＋終了時得点 | 対象外（終了時得点の別依頼範囲） |
| B136 | 執事 House Steward | on_play 木材テーブル＋終了時得点 | 対象外（同上） |
| C135 | 村長 Constable | on_play 木材テーブル＋終了時得点 | 対象外（同上） |
| C136 | 牧場長 Ranch Provost | on_play 木材テーブル＋終了時得点 | 対象外（同上） |
| B033 | 暖炉 Mantlepiece | on_play ラウンド数×1点＋改築禁止 | 保留（下記 4-2） |
| C127 | 愛人 Lover | 残りラウンド数ぶんの食料を払い、部屋なし増員 | 保留（下記 4-3） |
| D135 / D136 | 庭師頭 / 動物活動家 | 3/6/9 ラウンド残りで木材＋終了時得点 | 対象外（終了時得点・仕様が `needs_resolution`） |
| B066 / D047 / D057 / E041 / E044 / E045 | — | `place_on_round_spaces`（未来のラウンドスペースに配置） | 対象外（他担当の進行範囲） |

A082 / A104 / B066 などの `remaining` は「畑の残り作物」「木材累積」などラウンド数ではないため除外した。

## 2. 共通化したもの（`src/cards/mod.rs`）

1. `cards::remaining_rounds(round) = 14 - round`
   - 公式カードの文言は「まだ始まっていないラウンド」「開始前のラウンド」であり、現在のラウンドは数えない。
   - BGA wiki の A033 寸評「12Rの集会所で出れば2点4飯」＝ラウンド12では13・14の2ラウンド、が数え方を確定する。
   - 日本語コンペンディウム（B136 執事, 282番）は「ラウンド12〜13なら木1、9〜11なら木2、6〜8なら木3、6より前なら木4」と明記しており、`14 - round` と「以上」の段階表で完全に一致する。
   - `15 - round`（現ラウンドを含む）や「ちょうど一致」の解釈は、この2つの文献と矛盾する。
2. `cards::remaining_rounds_gain(rows, remaining)` — 段階表のうち「残りラウンド数以上の最大しきい値」の量を返す（段は累積。A136 の wiki 寸評「残り1(か2)でも1木」も同じ）。
3. `CardEffect::OnPlayGainPerRemainingRound { goods, points }` — ラウンド数に比例する獲得（A033 用。得点は `bonus_points` へ）。
4. `CardEffect::OnPlayGainByRemainingRounds { good, rows }` — 段階表の獲得（A135 と同型カード用）。
5. `CardRequirement::FarmyardAllUsed` — 既存の `cards::farmyard_all_used` を prerequisite から使う（E034 の終了時ボーナスと同じ判定）。

配線: `card_events` の2つの dispatch 経路・`effect_condition_holds`・`registry` の索引/検証・`policy` の評価・`cards::apply_on_play_effects`（ラウンド文脈が無いため no-op、既存 D007 と同じ扱い）。

## 3. 実装

### 3-1. A033 新しい土地（新規）

- 小進歩、コストなし、印刷得点0、条件「農場スペースが全て使用済み」。
- on_play: 未開始ラウンド1つにつき食料2と1点。
- 実装: `Prerequisite(FarmyardAllUsed)` + `OnPlayGainPerRemainingRound { goods: [(Food, 2)], points: 1 }`。
- 得点は `Player::bonus_points` に加算し、`card_points`（印刷得点の合計）は変えない。

### 3-2. A135 家畜官（閾値解釈の修正）

- 旧実装は `15 - round` の「ちょうど一致」4行で、例えばラウンド11（残り3）で2木、ラウンド10（残り4）で0木になっていた。
- コンペンディウムの B136（同一テーブル）は「12〜13Rで1木、9〜11Rで2木、6〜8Rで3木、6Rより前で4木」であり、累積しきい値だと確認できる。
- 1つの `OnPlayGainByRemainingRounds { Wood, [(1,1),(3,2),(6,3),(9,4)] }` に置換。既存の終了時得点（全動物しきい値）は変更しない。
- 旧 `OnPlayGainIfRemainingRounds` variant・専用ハンドラ・条件スキャンは削除し、A136/B136/C135/C136 がそのまま再利用できる形にした。

## 4. 実装しなかったもの（理由）

### 4-1. A136 / B136 / C135 / C136

on_play の木材テーブルは A135 と同じ新 variant で表現できるが、いずれも終了時得点（全建設資材しきい値・部屋数最多・マイナス点なし・収容数最多）を持つ。終了時得点は別依頼の進行範囲のため、カードを half-implemented にせず今回は触っていない。次段で on_play だけを先行実装する場合も、`in_progress` の扱いと得点側の担当を PR で明示する必要がある。

### 4-2. B033 暖炉

「以後改築できない」を持続制約として実装するプリミティブが現状の `PassiveRule` に無い（`can_renovate` はカード由来の禁止を見ない）。得点部分だけ実装すると不正なカードになるため保留。改築禁止の共通制約（AI の合法手列挙・保存復元・UI 表示を含む）を別 Issue で設計する。

### 4-3. C127 愛人

効果自体は文献で確定（未開始ラウンド数ぶんの食料を支払い、部屋なしの増員を行う）。ただしカードのコストがラウンド依存で、`cards::can_play` / `play` とエンジンの合法手列挙にラウンド引数が無いため、正しい支払い可否を事前判定できない。ラウンド対応のコスト API（またはプレイ時支払いの Pending）を設計してから実装する。

## 5. 文献

- BGAアグリコラカード情報wiki
  - A033 新しい土地: https://agricola.cloudfree.jp/?p=3392 （「まだ始まっていないラウンド1つにつき、すぐに食料2と1点」／寸評「12Rの集会所で出れば2点4飯」）
  - A135 家畜官: https://agricola.cloudfree.jp/?p=3290 （「開始前のラウンドが1/3/6/9あれば木材1/2/3/4」）
  - A136 監督官: https://agricola.cloudfree.jp/?p=3289 （寸評「開始前のラウンドが残り1(か2)の時に出すと1木」）
  - B136 執事: https://agricola.cloudfree.jp/?p=3121
  - C135 村長: https://agricola.cloudfree.jp/?p=2954
  - C136 牧場長: https://agricola.cloudfree.jp/?p=2953
  - C127 愛人: https://agricola.cloudfree.jp/?p=2962
- アグリコラ コンペンディウム（非公式, 2019/11/30, v8.0 ベース）: https://shiwehi.com/boardgame/agricola/agricola_rule.pdf
  - 282 執事「ラウンド12〜13にプレイしたら木1、ラウンド9〜11なら木2、ラウンド6〜8なら木3、ラウンド6より前なら木4」

## 6. 検証（ローカル）

- `cargo fmt --check` 合格
- `cargo clippy --all-targets --all-features --locked -- -D warnings` 合格
- `cargo test --lib` 611件合格（新 variant の registry 索引・検証・policy 経路を含む）
- `cargo test --test a033_big_country --test a135_animal_reeve` 24件合格
  - A033: レジストリ到達、カード定義、農場全使用の条件（未使用セルで `can_play` 不可）、ラウンド12→2点4飯、ラウンド1→13点26飯、ラウンド14→0、共通カウント。
  - A135: 段階表の定義、ラウンド8→3木、11→2木、12→1木、1→4木、5→4木、14→0、段が重複しないこと、終了時得点は従来どおり。
- `python3 scripts/validate_bga_card_specs.py` エラー0（仕様JSONの状態更新後）
- `python -m unittest discover -s tests -p "test_bga_card_specs_builder.py"` 3件合格（ビルダー再生成一致）
- `cargo test --test ch03_afterworker_space_cards` 45件合格
  - A033 の追加で2人戦の初期配布が変わり、`A018` が先手に配られる seed が最初の128個から外れたため、テスト補助の探索窓を512に広げた（カードの扱いは不変）。

### GitHub Actions（PR #561, HEAD `1b3e5b9`）

| チェック | 結論 | run |
|---|---|---|
| CI required | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379495 |
| cargo test | pass（2m22s） | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379495/job/142218029644 |
| clippy | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379495/job/142218029564 |
| rustfmt | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379495/job/142218029592 |
| M1/M2/M7 seeded performance | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379495/job/142218029591 |
| Pipeline gates (spec/catalog/blockers) | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379657 |
| bga-spec-contract | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379442 |
| Python unittest discovery | pass | https://github.com/cueikusuta/agricola-re-ai/actions/runs/46523379747 |

## 7. 未実施・注意

- GitHub Actions の全ジョブ（CI / 大量シミュレーション）はこの環境では実行していない。PR のチェックで確認する。
- UI 表示・Playwright は未実施（UI 変更なし）。
- A135 の解釈変更は既存挙動を変えるため、独立レビューで文献（コンペンディウム282番・A033寸評）と境界ケースを確認してほしい。
- 仕様JSONの `A135` は main 上で `in_progress`（実装は #489 で統合済み）だったため、今回 `implemented` に更新した。A033 も `implemented` に更新した。
