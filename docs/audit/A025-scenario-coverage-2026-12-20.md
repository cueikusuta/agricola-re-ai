# A025（乳母車 / Bassinet）シナリオテスト監査

監査対象: `origin/main`（基点 `0eebf7d`）のカード定義・シナリオテスト。印刷本文は `data/bga-card-base-ledger.csv` の日本語本文を基準に照合した。仕様JSON (`data/bga-card-specs/A025.json`) も同じ本文・コストを記録しており、定義と本文の不一致は見つからなかった。

## 結論

既存シナリオが発動条件、非発動条件、対象範囲、コスト支払い、労働フェイズ内およびラウンド間のタイミングを既に検証しているため、重複するシナリオテストは追加しない。`tests/` は保護対象であり変更していない。カード台帳の実装状態は `implemented`、仕様の `test_case_ids` は `A025-normal` と `A025-crowded`。

## 既存シナリオの根拠

- `tests/card_scenarios/band_a.rs::a025_first_non_accum_space_multi_turn_sequence`
  - 累積スペース (Forest) が先行しても対象を消費しない。
  - 他プレイヤーが最初に使った非累積スペースなら所有者が共有できる（発動条件）。
  - 2人目の占有後は3人目が入れず、占有者2人の境界を検証する（不発・対象範囲の上限）。
  - 所有者自身が最初の占有者の場合は再入場できず、最初の非累積スペース以外も使用できない。
- `src/engine/grow_with_minor_regression_tests.rs::a025_bassinet_engine_enters_first_single_occupied_space_once_per_round`
  - 最初の非累積スペースだけが合法で、後続の非累積スペースは不合法。
  - 累積スペースを対象外とし、効果消費後の追加共有を拒否する。
  - 次のラウンドでは使用状態と占有記録がリセットされる。
- `src/engine/grow_with_minor_regression_tests.rs::a025_bassinet_self_share_rejected`
  - 所有者自身の単独占有では効果が発動せず、アクション報酬・占有状態・使用フラグを変えない。
- `src/engine/grow_with_minor_regression_tests.rs::a025_bassinet_engine_first_space_and_once_survive_save_load`
  - 通常のワーカー配置で木・葦を集めた後、MeetingPlace から A025 を実際にプレイする。これにより木1・葦1のコスト支払いを含むプレイ経路を通し、プレイ後にカードが場に置かれることを確認する。
  - 次ラウンド以降に効果を使い、1ラウンドに一度の消費、セーブ/ロード前後の対象と消費状態を検証する。
- `src/card_events/tests.rs::a025_a026_a085_a087_passive_flags_match_across_three_paths`
  - A025のプレイ自体は受動フラグを誤って立てず、複数のプレイ経路間で状態が一致することを確認する。

本文の「各労働フェイズ」「最初に使われた」「累積でない」「人物が1人だけ」「新生児も1人」のうち、順序・累積除外・単独占有・ラウンド単位リセット・プレイヤー間の共有は上記の実行シナリオが対象とする。新生児という occupant 種別固有の専用ケースは見当たらないが、本文上は人物数に含む既存の共通占有計数を使っており、A025固有の別判定はない。追加シナリオなしで同じ一般境界を重複させるより、必要時に一般 occupant-count 機構のテストとして扱う。

## 実施した変更

この監査記録のみを追加した。Rustコード、テストコード、仕様定義、台帳、CI設定は変更していない。
