# A015 切り分け監査（PR #954）

## 結論

PR #954 の A015 差分は `data/bga-card-specs/A015.json` の
`review.implementation_status` を `not_started` から `implemented` に変える1行だけで、
A015 の実装コード・テスト変更は含まれていない。監査時点の `main`（`208ed973`）には
A015 の仕様・Rust 実装・対象テストが既にそろっており、印刷本文の意味と一致するため、
再実装や仕様変更は行わない。記録目的でこの監査文書のみを追加する。

## 印刷本文との照合

`data/bga-card-base-ledger.csv` の A015 行に保持されているカード本文の転記を基準に、
効果を「木材の累積スペースを使った直後、所有者の木材ストックが7以上なら、任意で
木材1を支払い、厩を1軒だけ建設できる」と解釈して照合した。本文の長文引用や画像は
この記録に含めない。

- `data/bga-card-specs/A015.json`: 発動は `after_worker_space`、対象は `forest` / `copse` /
  `grove`、閾値は所有者の木材7、建設数は1、建設コストは木材1、任意効果、使用ごと。
  `snapshot: after_event` と `decision_owner: owner` も、スペース利用後に所有者の状態を
  判定する内容と整合する。
- `src/cards/after_worker_space.rs`: A015 の小進歩コストを木材1、発動スペースを上記3種、
  閾値7、厩1軒の木材コスト1として定義する。カードをプレイするコスト（木材1）と、
  効果で建てる厩のコスト（木材1）は別々に表現されている。
- `src/card_events/worker.rs`: 対象スペース以外、木材不足、建設可能地なしでは提案を作らず、
  条件成立時に所有者へ厩の建設先を選ぶ決定を作る。
- `src/model.rs` / `src/pending.rs`: 辞退（場所なし）なら何も建てず木材も払わない。選択時は
  提示された合法地に建設し、指定コストを支払う。
- `data/bga-card-tests/A015.json`: 木材7での発火・木材6での不発を契約例として記録する。

この確認で、発動条件・対象範囲・効果コストに本文との食い違いは見つからなかった。

## 既存の対象テスト

`tests/ch03_afterworker_space_cards.rs` には次の A015 専用ケースが既にある（テストファイルは
保護対象のため変更していない）。

- `a015_triggers_on_wood_space_creates_build_stable_pending`
- `a015_resolve_build_stable_actually_builds_and_pays_wood`
- `a015_decline_leaves_farm_and_wood_untouched`
- `a015_does_not_trigger_below_7_wood`
- `a015_does_not_trigger_on_non_wood_space`
- `a015_headless_apply_builds_stable_and_continues`
- `a015_logged_play_survives_save_load_and_replay`
- `mutation_a015_wood_requirement_detected`

この監査作業では、依頼どおりローカル Rust ツールチェインの導入・`cargo` 実行はしていない。
この監査PRのヘッドでの検証結果は GitHub Actions のチェックを参照する。

## 出典・範囲

- 一次情報として扱うもの: 印刷カード本文（リポジトリ内の A015 台帳転記）。本記録は本文の
  原文を再掲せず、効果要件を要約している。
- 照合資料: `data/bga-card-specs/A015.json` に記録された BGA Wiki カード項目
  (`https://agricola.cloudfree.jp/?p=3410`)。これは二次資料であり、一次出典とは扱わない。
- 実行仕様・回帰テスト: 上記 JSON、Rust 定義・効果処理、および A015 専用ケース。
- PR #954 の他カードや他の変更はこの切り分けの対象外。元PRのマージ・ラベル解除は行わない。
