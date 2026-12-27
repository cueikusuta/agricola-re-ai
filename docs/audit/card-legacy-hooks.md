# 旧カードフックとイベント配送の使い分け（#2114）

基準は main の `c2e5c41fb`。以前の調査ブランチ `a494ae173` から呼び出し元が変わったため、関数名で `src/` と `tests/` を検索し、定義・コメント・テスト専用モジュール・同名のローカル関数を区別した。公開関数の利用者はリポジトリ外にも存在し得る。

## 呼び出し元

| 関数 | 本番の経路 | テストと公開範囲 |
|---|---|---|
| `cards::play` → `play_in_context` | 前者は `card_events/worker.rs` の林から戻って職業を出す処理に呼び出しあり。該当カードの通常配布からの到達は未確認。後者は `evaluation.rs` と `policy/card_choice.rs` も直接使う | 前者は公開、後者はクレート内。通常プレイとの差分を `card_events/tests.rs` の `equivalence_play_path_matches_legacy_cards_play` で検査 |
| `cards::apply_on_play_effects` → `apply_on_play_effects_at_round` → `apply_on_play_with_receipts` | 公開入口はラウンドなし。中央の関数は `play_in_context` から、最後の関数は B003 の `handle_moonshine` からも呼ぶ | 公開は最初の関数のみ。A127 等のラウンド依存テスト、B021 と B003 の小麦入庫テスト、今回の C140 の比較を維持 |
| `after_worker` / `after_worker_if_used` | 公開ラッパーの直接呼び出しはテストのみ。共通の `*_for_definitions` は `evaluation.rs` が観測済みの定義から順番に呼ぶ | どちらも公開。`equivalence_after_worker_chain_matches_legacy_path` など。前者は統合テスト `ch01_band_cards` と `e077_e089_band_e` でも利用 |
| `start_round_rewards` | 公開入口の直接呼び出しはテストのみ | 公開。`equivalence_start_round_exhaustively_matches_legacy` などで繰り返し発火を比較 |
| `harvest_field_rewards` | C072 の登場時に `cards/mod.rs` から呼ぶ | 公開。収穫倍率の差分テストのほか、統合テスト `a112_scythe_worker`、`d063_lynchet`、`card_scenarios/band_a` でも利用 |
| `after_clay_construction` / `after_harvest_baking` | 公開入口の直接呼び出しはテストのみ | どちらも公開。`equivalence_clay_construction_without_an_improvement_purchase` と `equivalence_bake_bonus_round_gate_matches_legacy` など |
| `card_events::legacy::{apply_on_play_effects_legacy, harvest_field_rewards_legacy}` | `#[cfg(test)]` のため本番には含まれない | A117 等の三経路比較と収穫の独立した比較対象。前者は C072 で後者も呼ぶ |

## 統合できる処理と残す違い

通常の職業プレイは支払いと領域移動の後にイベントを配送する。`play_in_context` は手元のプレイヤーに効果を投影してから手札を移動する。B003 で出す職業は先に移動し、小麦の入庫を B021 などに通知する。ここを単純に投影へ置き換えると入庫通知を失い、通常の配送を重ねると即時効果を二重に実行し得る。

通常プレイ、投影、B003 経由のいずれでも C140 の登場効果に成功すると、小進歩をパン焼きに置き換える権利を登録する。#3628 より前の B003 経由では小麦だけを得ていた。#3644 では、旧セーブの再演中に B003 と C140 の移動を確認し、後続の保留処理に残るプレイヤーの複製を旧形式に合わせる。保存済みの保留情報と整合性の検査は維持する。候補列挙と実行では場の C140 から未登録の権利を補う。左隣に渡しただけの手札には適用しない。置換を選ぶ画面や行動への接続は #2717 の範囲に残す。

配置後の投影はその場で資源を加算する。一方、実際の配送では同時発火すると解決順を選ぶために保留できる。再開時には選んだ順で各効果を一度ずつ処理し、予算と使用回数を更新する。`card_events/tests.rs` の中断なしの差分テストに加え、`choose_trigger_order_e2e_engine_path_pause_resume` と `p0_3_repro_save_load_replay_after_choose_trigger_order` がこの違いを検査する。投影には他席の手札や内部シードを渡さない。

未参照だったテスト専用の旧4関数は #2125 で削除済み。今回、追加で安全に削除できる公開関数は確認できなかった。

## 根拠と留保

- [Lookout 改訂版ルール p.11](https://lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=11) と[公式付録 p.2 §4](https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=2) によると、別のカードを通じて職業を出す場合も、指定された職業コストを支払って出した時点でその効果が有効になる。
- 第三者サイト掲載のカード面 [B003](https://agricola.cloudfree.jp/wp-content/uploads/B003.jpg)・[C140](https://agricola.cloudfree.jp/wp-content/uploads/C140.jpg)、AgricolaDB の [B003](https://db.agricolajp.dev/AG2/card/B003/)・[C140](https://db.agricolajp.dev/AG2/card/C140/)、台帳と仕様 JSON を照合した。出版社の現物は未確認で、DB の C140 日本語訳は非公式。B003 の無作為抽出を ID 順で代用する既存の制約は今回変更していない。
