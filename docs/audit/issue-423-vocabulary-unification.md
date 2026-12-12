# 仕様JSON語彙統一の実施記録（Issue #423）

対象: `data/bga-card-specs/`（840ファイル）と `data/bga-card-tests/`（840ファイル）。
正本: `docs/bga-card-effect-vocabulary.md`（語彙）、`schemas/bga-card-spec.schema.json`（構造）、
`src/model.rs` / `src/registry.rs` / `src/card_events.rs`（エンジン名）。
ルールの正本は2016年改訂版 Lookout 公式ルールで、本作業はカード固有の意味を変えない**表記の統一**に限る
（`AGENTS.md` 6項: 公式PDF・カード画像・原文データは取り込まない）。

## 1. 結論

- 仕様JSON・テスト契約のうち、**名前の揺れだけで意味が変わらないもの**を正本表記へ統一した。
  対象語彙の出現数は **256箇所 / 149ファイル → 0箇所 / 0ファイル**（`origin/main` の 2026-12-11 時点。
  分岐後に `main` が進み 340 ファイルが更新されたため、最新 `main` を取り込んだうえで数え直した値）。
  実差分は `git diff origin/main --numstat` のとおり（仕様118ファイル・テスト55ファイル）。
- `scripts/build_bga_card_specs.py` の生成値も同じ表記へ更新した。CI の再生成一致テスト
  （`tests/test_bga_card_specs_builder.py`）は同一結果を返す。
- 意味が一意に決まらない値、エンジン側の型・語彙が無いものは**置換せず残した**（§4）。
- 再発防止として `tests/test_bga_card_vocabulary.py` を追加した。

## 2. 統一した表記（根拠: エンジンの serde 名と語彙ドキュメント）

| 旧表記 | 新表記 | 箇所の性格 |
|---|---|---|
| `wild_boar` | `boar` | `good` / `animal` / テーブルキー / テスト契約の setup・expected キー |
| `brick` | `clay` | 同上（日本語「レンガ」の訳語揺れ） |
| `wheat` | `grain` | 同上（日本語「小麦」の訳語揺れ） |
| `scoring` / `final_scoring` / `game_end_scoring` / `end_game_scoring` | `end_scoring` | `effects[].trigger` |
| `ongoing` / `continuous` | `passive` | `effects[].trigger`（イベントではなく状態・権限） |
| `any_time` | `anytime` | `effects[].trigger`（V10） |
| `after_play_occupation` | `after_occupation` | `effects[].trigger` |
| `end_of_work_phase` | `after_work_phase` | `effects[].trigger` |
| `after_stable_construction` / `after_stables_built` | `after_stable_built` | `effects[].trigger`（G-05 の二重登録を解消） |
| `each_field_phase` | `harvest_field_phase` | `effects[].trigger` |
| `each_time` | `every_use` | `effects[].frequency` |
| `continuous` | `always` | `effects[].frequency` |
| `once_per_trigger` | `once_per_event` | `effects[].frequency` |
| `persistent` | `permanent` | `effects[].duration` |
| `space_name` / `name` | `space` | スペース述語の `params` キー。対象述語は `action_space_name` / `action_space_name_in` / `accumulation_space_name` / `is_action_space` / `is_cumulative_space` / `space_is` / `space_occupied` / `occupies_accumulation_space` / `accumulation_space_unoccupied` |
| `scoring` / `game_end_scoring` 等（テスト契約のイベントキー・`event` 値） | `end_scoring` / `after_work_phase` | `action` ブロックの裸キー、`event` の値 |
| `羊市場` / `柵の建設` / `小麦の種` / `野菜の種` / `日雇い労働者` / `小劇場` | `sheep_market` / `fencing` / `grain_seeds` / `vegetable_seeds` / `day_laborer` / `small_theater` | スペース述語の `params` 値 |
| `gain_points` の `amount` | `points` | `steps[].params` キー |
| `grant_action` の `action_type` | `action` | `steps[].params` キー（`actions`（配列）は複数付与として残す） |

テスト契約側は、`action` ブロックの裸のイベントキー（`{"scoring": true}` など）と `event` の値を
同じ正本へ揃えた（`end_scoring` / `after_work_phase`）。`setup` / `expected` の品物・家畜キーも
エンジン名（`boar` / `clay` / `grain`）に合わせている。

`schema` は `trigger` / `frequency` / `duration` を自由文字列で受けるため、この統一はスキーマ違反を
生まない（`schemas/bga-card-spec.schema.json` は変更していない）。

## 3. エンジン側の未登録として残したもの

- `small_theater`（小劇場）は `src/model.rs` の `Space` にまだ無い。仕様側の統一先だけを確定し、
  エンジン登録（E帯スペースのID確定）は別作業とした（G-06）。
- `E130`「子供がほしい」は**正式ID未定**のため値もキーも変更していない（F-17 / G-06）。
- 家畜コスト（`D009` の羊2）は `Good` だけの `play.cost` に格納できない。V08 の
  `play.cost_expr`（`kind: "animal"`）へ移し、`play.cost` は台帳どおり「未確認（`null`）」のまま
  フェイルクローズにした。Rust の `CardDefinition.cost: Vec<(Good, u32)>` は変更していない（G-02）。

## 4. 意図的に置換しなかったもの（推測禁止）

- 語義が一意に決まらない trigger / frequency: `once`（15）、`harvest_end`（2）、
  `on_use_*`（16）、`harvest`（4）、`once_at_scoring`（5）、`on_action_space_use` /
  `on_action_space_used`（10）、`game_end` 相当の `game_end` を持つ `B098` / `B099` の扱い、
  `on_build_fence` / `on_build_stable` / `your_turn_in_work_phase` ほか。
  `end_scoring` へ寄せると権利や時期が変わるものは動かしていない。
- pseudo-good（`bonus_points` / `family_growth` / `clay_or_stone` / `goods` 等、G-07）と
  未登録の `other.kind`・predicate（G-03）。エンジンの型・語彙が決まるまで現状保持。
- `E133` の `gain_points` 小数値 `0.5` は、整数化（丸め／2倍化）の決定が無いため値も解釈も変えていない（F-13）。
- `review.notes` / `review.unresolved_fields` / `branch.references[].note` などの散文は**逐語保持**した。
  監査の根拠文を書き換えないため、統一の対象は構造化された値だけに限っている。

## 5. 再発防止テスト（`tests/test_bga_card_vocabulary.py`）

1. 引退した別名（表記・キー）が specs / test contracts のどちらにも残っていないこと
2. `good` / `animal` の値がエンジン名（または未登録として明示的に列挙した pseudo-good）であること
3. スペース述語が `space` / `spaces` キーと snake_case ID を使うこと
4. `gain_points` が `points`、`grant_action` が `action` を使うこと
5. `trigger` / `frequency` / `duration` が lower snake_case であること
6. 語彙ドキュメントに別名表が残っていること、`D009` の `cost_expr` が維持されていること
7. テスト契約の `action_type` が識別子であり続けること（`grant_action` のキー統一の対象外であることの明示）
8. `play.action` がカード使用種別の enum（`occupation` 等）であり、trigger 語彙の対象外であること

## 6. ローカル事前検査（Rust は CI に委譲）

実行したもの（このPRの変更は非Rustのみ）:

```
python3 scripts/validate_bga_card_specs.py                      # errors: []
python3 -m unittest discover -s tests -p "test_bga_card_specs_builder.py"   # OK (3 tests)
python3 -m unittest discover -s tests -p "test_bga_card_vocabulary.py"      # OK (9 tests)
python3 scripts/run_script_tests.py                             # OK (356 tests)
python3 -c 'import json; ...'  # 全1680ファイルのJSONパース確認
```

`cargo` はローカルに無いため実行しない（`AGENTS.md` 18項の方針どおり、最終検証はPR上のGitHub Actions）。

### データ変更に追随した Rust 側の1箇所

`tests/ch07_animal_holding_contracts.rs` の A011 ピンが `data/bga-card-tests/A011.json` の
`expected.wild_boar_delta` を直接参照していたため、契約キーの統一に合わせて `boar_delta` へ追随させた
（CI の `cargo test` がキー不一致で落ちた実績がある）。コメントや関数引数名など実行に影響しない識別子は
変更していない。他の Rust テストは契約JSONを機械的に読んでいない（`grep '"wild_boar"\|"space_name"` 等で確認）。

## 7. 残件（本Issueで閉じないもの）

| # | 内容 | 次に必要な作業 |
|---|---|---|
| G-02 | 家畜コストの型（`CardDefinition.cost` は `Good` のみ）。仕様側は `cost_expr` で表現済み | エンジンのコスト型拡張と台帳記法 |
| G-03 | trigger / predicate / `other.kind` の登録表が無い | 語彙の登録表と schema の閉じた語彙化 |
| G-06 | `small_theater` ほかE帯スペースが `Space` に未登録 | スペースIDの確定とエンジン登録 |
| G-07 | pseudo-good（`bonus_points` 等） | `Good`/`Animal` 以外の付与型の設計 |
| G-08 | `on_action_space_use` 系の before/during/after/permission 表現 | `TriggerPhase` との対応表 |
| F-13 | `E133` の `0.5` 点 | ポイントの整数化規則 |
| F-15 | `order` 重複13ファイル（指示により対象外） | 個別カードの監査 |
