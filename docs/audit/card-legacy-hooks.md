# 旧カードフックの利用状況（Issue #2114）

2026-12-18、リポジトリ内の呼び出しと `#[cfg(test)]` を確認した。

| 経路 | 利用状況 | 判断 |
|---|---|---|
| `cards::after_worker` / `after_worker_if_used` | `evaluation.rs` の観測からの行動価値推定とイベント差分テスト | 本番の AI が使用。推定はイベント予算・使用回数上限を再現しないため、同一動作とみなして削除しない |
| `cards::start_round_rewards` / `harvest_field_rewards` / `after_clay_construction` / `after_harvest_baking` | イベント差分テスト。`harvest_field_rewards` は統合テストからも参照 | 公開 API でもあり、互換性と既存差分テストを維持する |
| `card_events::legacy::apply_on_play_effects_legacy` / `harvest_field_rewards_legacy` | `#[cfg(test)]` 限定。複数経路の差分テストで使用 | 比較基準として維持する |
| `card_events::legacy` の `after_worker_legacy`, `after_worker_if_used_legacy`, `start_round_rewards_legacy`, `after_clay_construction_legacy` | テスト限定モジュール内にも呼び出しなし | 未使用の4関数のみ削除。公開の `cards::*` フックと差分テストは残す |

`cards` 側のフックは、配送側の全効果・中断再開・使用回数制御を実装したものではない。統合を行う場合は、公開 API と AI の評価値への影響を別途検証する。今回、ルールや効果の発動順は変更しない。
