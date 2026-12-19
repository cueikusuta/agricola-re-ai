# `Player` 永続状態の追加方針（C3a）

- 決定日: 2026-12-18
- 関連: Issue #2118 / `docs/audit/refactor-card-implementation-candidates-2026-12-18.md`（C3a）

## 規則

1. **カード固有の永続状態を `Player` の新フィールドとして追加しない。** 既存の型付き拡張スロットへ置く。
   - `persistent_effects`: 型付きルール（`src/persistent_effects.rs`）
   - `card_fields`: カード ID ごとの型付き値
   - `card_animal_holdings` / `card_uses` / `card_accumulations`: カード上の家畜・使用回数・累積
2. どうしても新フィールドが必要な場合は、**同じ PR で `data/player-model-allowlist.json` を更新し**、なぜ拡張スロットで表現できないかを PR 本文に書く。レビューはその説明を確認する。
3. フィールドの削除・改名も同じ手順（許可リストの陳腐化を防ぐため、`--strict` は削除も失敗させる）。

## なぜ凍結するか

`Player` は 86 フィールド（`#[serde(default...)]` 73、`model.rs` 外から書き込み 52、ドキュメントコメントにカード ID を含むもの 54）。フィールドを足すたびに保存形式・`state_hash`（LOG_VERSION=5）・検証・clone コストの判断が発生し、`skip_serializing_if` で互換性を保つ運用が続いている。カードは残り 511 枚あり、この複利を止める。

## ゲート

```bash
python3 scripts/check_player_model_growth.py            # 警告のみ
python3 scripts/check_player_model_growth.py --strict   # 追加・削除で失敗（CI 配線は未整備、ローカル実行のみ）
python3 scripts/check_player_model_growth.py --update   # 許可リスト更新（理由を PR に書く）
```

CI: `.github/workflows/card-audits.yml`（`src/model.rs` / `src/cards/**` / `scripts/**` の変更時）を予定。未整備のため、現時点ではローカル実行のみ。追加は保護パスのため人手での取り込みを待つ。

## 対象外

既存 86 フィールドの派生化・削除（C3b）。`state_hash` のバイト一致が要求されるため、移行アダプタを伴う別 Issue とする。
