# A067（穀物スコップ / Corn Scoop）シナリオテスト網羅監査

対象: `origin/main`（基点 `c3892e4`）のカード定義・既存テスト。印刷本文は `data/bga-card-base-ledger.csv` の日本語本文「『小麦の種』のアクションスペースを使うたびに、追加で小麦1を得る。」を基準に照合した。

## 定義と本文の照合

- コスト: 木材1（台帳 `wood:1` / 仕様 `wood 1`）
- 前提条件: なし（台帳 `none` / 仕様 `[]`）
- 印刷点: 0（台帳 `0` / 仕様 `printed_points 0`）
- 効果: 「小麦の種」（`grain_seeds`）の使用時、所有者に小麦1（仕様 `after_worker_space` + `worker_space_used(grain_seeds)` → `gain_resource(owner, grain, 1)`、`every_use`）
- 実装: `src/cards/presets.rs` の `verified_minor_worker_cards`（`AfterWorkerGain { GrainSeeds, Grain, 1 }`、木材1、点0）

`scripts/card_spec_diff.py A067` の差分は `review_status`（台帳 `inventory_only` / 仕様 `bga_checked`）の1件のみで、カード効果・コスト・前提条件・点数・本文に食い違いはない。定義と本文の食い違いは見つからなかったため、定義の修正は行っていない。台帳の審査状態は本PRでは変更しない（A034 監査と同じ扱い）。

## 既存テストで確認済みの範囲

- 発動条件を満たす場合: `tests/card_scenarios/band_a.rs::a067_grain_seeds_vs_other_space`、`tests/card_scenarios/preset_gain_and_scoring_cards.rs::a067_grain_seeds_use_grants_one_grain`、`src/cards/presets.rs::a067_bonus_grain_is_limited_to_seeds_action`
- 発動条件を満たさない場合・対象範囲の境界（森、農地）: 上記に加え `preset_gain_and_scoring_cards.rs::a067_other_space_and_other_actor_do_not_trigger`
- 他プレイヤーの「小麦の種」使用で所有者は得ない: `preset_gain_and_scoring_cards.rs::a067_other_space_and_other_actor_do_not_trigger`
- エンジン経路で基本の小麦1に上乗せされる: `preset_gain_and_scoring_cards.rs::a067_engine_path_adds_one_grain_to_the_space_gain`
- コスト不足の拒否（供給が空なら支払えない）と印刷点0: `src/cards/presets.rs::a067_cost_rejects_empty_supply_and_prints_zero_points`
- 他カードとの相互作用（B099 の計数で小改善は数えない）: `preset_gain_and_scoring_cards.rs` の B099 テスト

## 不足していた範囲と追加したテスト

既存テストは `place_played_card` で場に直接置いてから効果を確認しており、手札からの実プレイ（木材コストの支払い、不足時の拒否、プレイ直後の発動タイミング）を確認していなかった。そこで次の5件を `src/card_events/a067_corn_scoop_tests.rs` に追加した（`tests/` は保護対象のため変更せず、既存の専用テスト `src/card_events/b062_b121_condition_boundary_tests.rs` と同じ配置）。

| テスト | 確認内容 |
| --- | --- |
| `a067_play_pays_exactly_one_wood_and_moves_card_to_played_area` | 木材2で手札からプレイ → 木材1が残る（コストは1のみ）、場に出る、手札から消える、プレイ自体では小麦を得ない（タイミング） |
| `a067_play_without_wood_is_rejected_and_keeps_card_in_hand` | 木材0ではプレイが拒否され、手札に残り、場に出ず、木材が変化しない（コスト支払いの否定） |
| `a067_card_played_from_hand_adds_one_grain_on_next_grain_seeds_use` | プレイ後の所有者の「小麦の種」使用で、対照ゲームより正確に+1。カードは場に残る（消費されない） |
| `a067_other_players_grain_seeds_use_does_not_pay_the_owner` | 他プレイヤーの「小麦の種」使用では所有者の小麦は0のまま（対象者の境界） |
| `a067_owner_using_a_non_grain_seeds_space_gains_nothing` | 所有者が森を使っても小麦は得ない（対象スペースの境界） |

「穀物の利用」など他の穀物系スペースは、ラウンドカードで公開されていないとアクションできず、前提を誤ると検証が不安定になるため今回は追加していない。

## 検証

- Rust のローカル実行は行っていない（CI の `Rust CI` で検証する方針）。
- 保護対象（`.github/workflows/`、`Cargo.toml`、`tests/`）は変更していない。
- 仕様JSON（`data/bga-card-specs/A067.json`）と台帳は変更していない。
