# 動物・牧場カード 進捗（feat/animal-pasture-cards）

base: origin/main 3b3149c。PR 作成まで（マージ禁止）。

## 章 1: 牧場容量・繁殖開始時の動物獲得

- [x] D011 芝生用肥料: 1マス牧場の容量+1（無し3 / 厩あり6）。`PassiveRule::SingleSpacePastureCapacity`。
  - 仕様: data/bga-card-specs/D011.json（BGA wiki 2910）。2016年改訂版の対象人数2/3/4の扱いは台帳で未検証（人間確認の論点）。
- [x] E083 牧人の笛: 繁殖フェーズ開始時、空の無柵厩が1つ以上あれば羊1匹獲得（1木材）。
  - `CardEffect::BreedingPhaseStartGainAnimal`。`feed_after_fields` 末尾（繁殖計画の生成前）で処理するため、獲得した羊をその繁殖で増やせる。
  - 除外: 柵内の厩、動物入りの厩は対象外（tests/E083 仕様）。
- テスト: `cargo test --lib` の `breeding_start_gain_tests` / `d011_play_tests`、`harvest` 96件、`cargo clippy --all-targets --all-features --locked -D warnings` 通過。
