# 台帳・仕様の実装状況の同期（#1483 置換）

基準: `origin/main` の `6006e0ae1f2e88c981d8e168ccca43b84abbacb2`。元の #919 / #1483 の調査を引き継ぎつつ、現在の main に既に入った行を重複変更しない。旧調査の「84枚 implemented / 4枚 in_progress」「台帳のみ」という件数・範囲は、この差分には適用されない。

## 差分

840行の台帳で `implementation_status` のみを変更。対応する仕様JSONと、生成対象13件の `scripts/build_bga_card_specs.py` の生成元も同期した。`review.status` や `unresolved_fields`、公式照合の状態は変更しない。

| 状態 | main | この変更後 |
|---|---:|---:|
| not_started | 670 | 638 |
| implemented | 97 | 117 |
| in_progress | 21 | 33 |
| tested | 52 | 52 |

- `not_started` → `implemented`（20）: A015 A018 A021 A023 A024 B019 B068 B106 C019 C148 D004 D007 D118 D131 D158 D160 E007 E008 E074 E162
- `not_started` → `in_progress`（12）: B021 B048 B097 C115 C120 E027 E031 E038 E051 E052 E056 E060

## 完成扱いを見送った根拠

以下は本変更における既知の不一致であり、ゲームエンジンの修正は含まない。仕様JSONは既存の検討記録であり、今回公式一次出典を新たに検証したものではない。

- B097: `src/card_events/round.rs` のハンドラは手札選択を表現できず dormant no-op。
- B021: `src/cards/counter_cards.rs` のコストとカード上の食料を取得するトリガーが、`data/bga-card-specs/B021.json` と一致しない。
- B048: 同定義の印刷点は0だが、仕様は1点。仕様には他にも未解決事項がある。
- C115: 同定義には仕様にある葦の交換効果が含まれない。C120: 食料コストと取得トリガーが仕様と異なる。
- E027: 同定義は労働フェイズ終了ではなく収穫後で、いつでも実行できる選択も制約される。
- E031: 同定義の葦1コストは仕様の無料と異なる。E038: 印刷点が仕様と異なる。
- E051: 同定義の無料は仕様の木1コストと異なる。E052: コストと印刷点が仕様と異なる。E056: コストと印刷点が仕様と異なる。
- E060: `src/alt_action_access.rs` に代替支払いの基盤はあるが、カード定義や本番での登録は確認できず、食料を得るプレイ時効果も未確認。

これらの判定は公式印刷カードの再照合や全コード経路の独立レビューに代わらない。特に残りの `implemented` も仕様準拠・完成度を保証するものではない。既存の `needs_resolution` はそのまま残す。

## 検証

- 台帳と仕様の整合: `python3 scripts/validate_bga_card_specs.py`（食い違い0、errors なし）。この検査の Rust ソース走査は機械的な存在確認であり、効果の正しさや到達可能性を保証しない。
- 生成再現: `python3 -m unittest discover -s tests -p 'test_bga_card_specs_builder.py' -v`（3件成功）。旧 #1483 の JSON のみの変更では生成元と不一致になり、このテストが失敗する。
- `python3 scripts/validate_card_catalog.py`（errors なし）、`python3 scripts/card_verification_blockers.py`（problems なし）、`python3 scripts/check_bga_card_status_consistency.py --self-test`（成功）。
- ローカルでは Rust のビルド・テストを実行しない。最終判定は置換 PR の同一 HEAD の Actions を参照する。
