# DeepAI — 14枚の implementation_status 照合と修正

対象: A036 A037 A042 A049 A050 A051 A077 A090 A121 A122 A145 A151 A152 A157。
ブランチ: `research/deepai-card-ledger-status`（基点 `origin/main` = `6650320`）。PR は作成まで・マージしない。

## 第0章 調査と判定

- 14枚すべてについて、`src/cards/*.rs` の定義、`registry.rs` のプール登録、`card_events.rs` のハンドラと汎用走査、`tests/` と単体テストを読んだ。
- 判定結果: **implemented 7**（A042/A049/A050/A051/A121/A122/A157）、**tested 1**（A145、既存判定）、**in_progress 6**（A036/A037/A077/A090/A151/A152）。
- 根拠の一覧と、定義だけでは implemented としない理由は `docs/card-ledger-status-reconcile.md` にまとめた。
- 要点:
  - A036 は効果も契約テストもあるが、`verified_exchange_cards()` が `build_default_registry` に入っておらず未接続。
  - A037 は費用と種別だけで `effects` が空。
  - A077 は Pig Market の any-player 効果が未実装（語彙は既存）。
  - A090/A151/A152 はハンドラはあるが、`card_events.rs:1970-1985` の汎用走査で休眠し発動しない。
- この章では文書のみ追加し、データはまだ変えていない。次章で implemented/tested 側、その次で in_progress 側を更新する。
