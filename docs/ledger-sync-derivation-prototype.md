# 台帳ステータス読み出し時導出のプロトタイプ検証

長期案（`implementation_status` を台帳・仕様JSONへ書き戻さず、読み出し時に導出する）の実現可能性を、既存の `scripts/sync_card_ledger.py` の解析・受入ロジックを**書き込みなし**で呼び出して検証した。実装変更は行っていない。

## 方法

- 対象リポジトリ状態: 2026-12-28 時点のローカル作業ツリー。
- 840 仕様（`data/bga-card-specs/*.json`、台帳 841 行）のうち、現在の台帳ステータスごとに均等に抽出した **41 カード**を標本にした（実装変更なしの読み取り専用スクリプト）。
- 比較する導出値:
  1. **静的診断** `derive_status` の結果
  2. **既存ポリシー込みの同期先** `accepted_sync_status` + `preserve_status_contract` の結果（現行 Ledger Sync と同じ計算）
- 各々を現在の台帳の `implementation_status` と仕様JSONの `review.implementation_status` に照合した。

## 結果

- 台帳の現在値の分布: `tested` 801 / `not_started` 21 / `implemented` 13 / `in_progress` 5。
- 標本 41 カードの結果:

| 導出方法 | 台帳と一致 | 仕様JSONと一致 |
| --- | ---: | ---: |
| 静的診断のみ | 31 / 41（76%） | 31 / 41 |
| 既存ポリシー込み | **40 / 41（98%）** | 40 / 41 |

- 唯一の不一致は **A081**（台帳・仕様 `not_started`、静的診断 `tested`、同期先 `in_progress`）。これは未反映の既知 drift であり、導出ロジックの不一致ではない。
- 静的診断のみでは 10 件が台帳と食い違った:
  - `implemented` 6件（C022, C049, C089, C154, D094, E025）: 静的診断は `tested`、既存受入として `implemented` を維持
  - `in_progress` 2件（C094, D151）: 静的診断は `tested`、明示的 hold で `in_progress` を維持
  - `tested` 1件（E016）: 静的診断は `in_progress`、既存合意の受入を維持
  - `not_started` 1件（A081）: 既知 drift（上記）
- 標本の導出理由分布: `historical_agreement_source_present` 18、`source_evidence_missing` 11、`historical_acceptance_disputed` 6、`explicit_hold` 5、`runtime_and_executed_test_evidence_unknown` 1。

## 移行の難所

1. **受入ポリシーの分離が必要**。静的診断だけでは 41 件中 10 件（24%）が現在の台帳と食い違う。`tested`/`implemented` の履歴的受入、明示的 hold（`C094`, `D151` 等）、`_STATUS_CONTRACT_HOLDS` を別の裁定データとして保持し、導出値と混ぜない設計が必要。単純な「コードから再計算して置き換え」は受入状態を失う。
2. **約10本の Python スクリプトへの影響**。`implementation_status` を参照するのは `validate_bga_card_specs.py`, `run_spec_tests.py`, `check_bga_card_status_consistency.py`, `card_status_drift.py`, `card_spec_diff.py`, `sync_card_ledger.py`, `audit_card_reachability.py`, `build_bga_card_specs.py`, `collect_bga_card_data.py`, `progress_report.py`。CSV/JSONの列・フィールド読み書きを導出API呼び出しへ置き換える必要がある。
3. **生成スクリプトとデータ形式**。`build_bga_card_specs.py` は多数カードの `implementation_status` を生成しており、840 仕様JSONと台帳CSVのスキーマ変更、検証テスト・仕様スキーマ・生成処理の同時更新が必要。Rust 実行コードは台帳を `include_str!` で読み、主に runtime の eligibility 列を使うため、CSV自体は残しても status 列削除の影響確認が必要。
4. **性能とキャッシュ**。今回の標本検証でもソース全体のスキャンを含めローカルで約4.5秒（`sync_card_ledger.py --check` は別計測で約18.1秒）。CI の複数ジョブで毎回導出するとコストになるため、ジョブ内で一度だけ導出して JSON を共有する、またはカード単位キャッシュ・差分計算が必要。
5. **意味論の維持**。現行の「静的な証拠だけで `tested`/`implemented` に自動昇格しない」保守的受入を維持しなければならない。読み出し時導出でも、承認済み受入と静的診断を明確に分離して表示・比較する必要がある。
6. **互換性**。外部スクリプト・ドキュメント・PR 手順が `implementation_status` の存在を前提にしている。列・フィールドを削除する前に、移行期間中は現行フィールドを残したまま導出APIを追加して二重計算の差分を観測するのが安全。

## 結論

読み出し時導出は**技術的に可能**で、既存の `derive_status` / `accepted_sync_status` / `preserve_status_contract` と `SourceIndex` をそのまま使えば標本の 40/41（既知 drift を除けば 40/40）を再現できた。ただし現状の一致は「既存の受入状態を入力として使っている」ため、単純に台帳のステータスを消すと静的診断だけでは約24%のカードで現在値と食い違う。移行は次の順が現実的:

1. 読み取り専用の導出APIと、現行ステータスとの差分レポートを追加（既存フィールドは保持）
2. 受入・hold の裁定データを独立した安定データへ分離
3. 参照する10本のスクリプトとテストを導出APIへ移行
4. 台帳・仕様JSONへの書き戻しを停止し、最後に不要になったフィールド・列を削除

「必須化」や「自動PR停止」と違い、この変更はカード受入・検証・仕様生成の広い範囲に及ぶため、段階1/2の観測結果を見ながら別PR単位で進めるのがよい。
