# C108 居候 — PR #908 切り分け監査

2026-12-19。対象は C108 のみ。照合した main は `35246789de9c9a4b56a3f26ff62de91b542b7443`。

## 結論

カード定義の発動条件・対象・コストは手元の仕様および台帳本文と一致するため、定義を変更しない。一方、**収穫スキップがエンジンの全経路に及ぶとは確認できず、実際に対象外化のない共通経路がある**。この監査はカード全体の動作が完全であることを意味しない。横断的な修正と回帰テストは Issue #2438 に分離した。

## 出典と照合

- `data/bga-card-specs/C108.json`: プレイ時に所有者だけ次の収穫（畑・給餌・繁殖）を1回スキップ、給餌不要、2〜4人、職業、追加コストなし・0点。`review.status` は `needs_resolution`、`implementation_status` は `not_started` のまま。未解決記載は更新しない。
- `data/bga-card-base-ledger.csv` の C108 行: プレイ時に次の収穫を飛ばし給餌不要となる旨。参照先は BGA カード情報 wiki <https://agricola.cloudfree.jp/?p=2981>。仕様 JSON は同 wiki と英語一覧も参照する。
- これらは二次資料とその構造化記録であり、物理カードや公式正誤表を今回直接確認したものではない。原文を本書には転載しない。

| 項目 | main の定義・処理 | 判定 |
| --- | --- | --- |
| 種別・コスト・点数 | `src/cards/band_c.rs` の `card("C108", occupation, vec![], vec![CardEffect::SkipNextHarvest])` | 職業、カード固有コストなし、0点で一致。職業アクション自体の共通コストは別途適用 |
| 発動と対象 | `src/card_events/resolve.rs` でプレイ時に `ctx.player.c108_next_harvest_skip.arm()` | プレイした所有者のみ、次の収穫に向けて設定 |
| 回数 | `src/field_crop_batch3_ops.rs` の状態を収穫完了時に `src/harvest.rs` が消費 | 1回の意図と一致 |
| 基本の収穫 | `src/harvest.rs` の畑、給餌支払、通常繁殖計画は所有者のフラグでスキップ | 基本経路は仕様と一致。ただし下記の共通効果経路は未対応 |

PR #908 のファイル単位の差分を確認した。古いブランチと main は共通祖先があるが大きく分岐しており、C108 の現行定義を置き換える差分は不要。複数カードの変更を移植しない。

## 検証範囲と残課題

- 既存の `tests/t_62a1e802_field_crop_batch3.rs::c108_skips_next_harvest_then_disarms` は実際のプレイ後、畑の作物が残り、給餌による物乞いがなく、フラグが消えることを検査する。繁殖、他プレイヤー、次回収穫、収穫中断・再開の実挙動まではこのテストでは検査しない。`src/field_crop_batch3_ops.rs` のユニットテストはフラグの1回限りの消費を検査する。`data/bga-card-tests/C108.json` は実行結果ではなく契約ケースである。
- `execute_harvest_feeding_exchanges` は skip フラグを確認せず給餌時の自動獲得・交換を処理し、プレビュー用 `feed_after_fields` の自動獲得も同様。繁殖時には `breeding_phase_start_grants` が skip した所有者も評価する。これらと他の収穫イベントの相互作用を Issue #2438 で扱う。
- 仕様 JSON の `unresolved_fields` は収穫スキップや中断・再開等の基盤上の懸念を記録している。現行コードに基本経路は存在するが、上述の未解決経路もあり、仕様の状態を完了へ昇格しない。
- 保護対象 `tests/` は変更しない。Rust の導入・ローカル実行は禁止のため、GitHub Actions の `Rust CI` に検証を委ねる。docs のみの差分では Rust ジョブはパス判定でスキップされうる。実際のチェック結果は PR に記録する。

## 横断的修正の実装（Issue #2438 を #2729 として出し直し）

2026-12-21。上記の残課題を `src/harvest.rs` の共通経路に実装した。カード定義は変更しない。

- `execute_harvest_feeding_exchanges`: skip フラグが立った所有者は給餌フェイズの自動獲得（D012 等）と任意交換（A062・C055・C059・C063・D062・D084・E153・C109・D108）の対象外。
- `feed_after_fields`: プレビューと本番が共有する自動獲得でも skip 中の所有者を対象外（給餌支払いは既存どおり対象外）。
- 繁殖フェイズ開始付与: `run_harvest_from_stage` 内で E083 `breeding_phase_start_grants` の結果を skip 中の所有者についてフィルタし、判定自体を行わない。畑フェイズ・給餌支払い・繁殖計画・C124 購入・B082 購入の既存 skip 判定は変更しない。
- 回帰テストは `src/harvest.rs` の `harvest_feeding_tests` に追加し、`cargo nextest run c108` で実行する。所有者のみ対象外、他プレイヤーと後続収穫が通常どおりであることを検査する。
- 仕様 JSON の `unresolved_fields` と `implementation_status` は本監査の方針どおり更新しない。
