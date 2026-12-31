# Rust効果実装への移行（Issue #202）

本Issueは当初「A〜E 840枚の効果仕様JSON先行整備」を目的としていたが、2026-11-09の決定でそれを撤回し、カード効果はRustの型付き効果と共通イベントで一元的に実装する方針へ移った。本書はその移行後も **Issue #202が保持する役割**（台帳・仕様・テスト契約・検証ゲート）と、Rust実装との状態の受け渡し方を定める。旧効果JSONの量産、公式照合（#115）、4人プール（#105/#139）の条件は変更しない。

## 1. 移行後にIssue #202が担うもの

| 成果物 | 場所 | 現行の扱い |
|---|---|---|
| 基本台帳（840ID） | `data/bga-card-base-ledger.csv` | 維持。ID・日英名称・種別・人数適格・コスト・出典は引き続き正本 |
| 効果仕様 | `data/bga-card-specs/<ID>.json` | 実行正本ではなく、Rust実装の仕様メモ。`null` は未調査、`[]` は効果なし確認済み |
| テスト契約 | `data/bga-card-tests/<ID>.json` | 期待値の設計資料。Rust回帰テストの代替ではない |
| 語彙 | `docs/bga-card-effect-vocabulary.md` | 仕様JSONの綴りの正本。Rustの型名一元化は別作業 |
| 公式照合 | `docs/card-catalog-ae-audit.csv` | **#115専用。本移行の対象外で、BGA情報から昇格させない** |

「JSONファイルが存在する＝実装済み」ではない。`python3 scripts/validate_bga_card_specs.py` が出す `spec_records` / `bga_checked` / `spec_by_implementation` / `official_verified_cards` は互いに別の数を数えている。

## 2. 実装状態を何で判定するか

`implementation_status` は台帳と仕様JSONの双方にあり、どちらも「そのカードがRustでどこまで動くか」を記録する。ここが並行作業で片側だけ更新され、2026-12-11時点で **67枚が食い違い**、`docs/audit/` の監査（`deepai-test-audit-deck-*.md`, `freebuff-impl-source-check-part2.md`）は台帳を使わず `src/cards/*.rs` を手作業で数え直す必要があった。

`scripts/check_bga_card_status_consistency.py` がこの突合を機械化する。判定は fail closed（弱い側に倒す）で、次の根拠だけを使う。

| 状態 | 根拠 |
|---|---|
| `not_started` | `#[cfg(test)]` とコメントを除いた本番RustにカードID文字列が一度も現れない |
| `implemented` | 本番Rustに定義がある |
| `tested` | 本番Rustに定義があり、**専用テスト**がある。専用テストは `fn c006_stones_...` のような小文字ID始まりのテスト関数、または `tests/a006_storage_barn.rs` のようなファイル名で判定する |
| `in_progress` | 定義はあるが、印刷効果の一部が未接続、または仕様側に未解決事項が残る「保留」状態。**コードからは機械判定できない**ため、根拠として数えず、記録済みの値を保持する（定義の無いカードには与えない） |

この表は**機械的整合ゲートの判定根拠**であり、`tested` 受入の証明ではない。`implemented`→`tested` の受入条件の正本は [`docs/card-acceptance-policy.md`](card-acceptance-policy.md) にある。

`implementation_status` とは別に、カードごとのテスト実施状況を台帳と仕様JSONの `web_test_status` / `simulator_test_status` に記録する。値は `not_run` / `passed` / `failed` / `not_applicable`。`passed` の根拠は、Web テストでは `tests/e2e/` のカード別ブラウザ E2E ファイルまたは `src/web/tests.rs`・`src/web/tests/` のカード別テスト関数、シミュレータテストでは `SourceIndex` が検出する専用の Rust テストである。台帳を正本として仕様JSONを同期し、`scripts/check_card_test_status.py` と `scripts/validate_bga_card_specs.py` が値・一致・証拠を検査する。

`--plan` は、食い違う2つの記録が「1回の編集で支持される値に寄る」場合に限り、その編集先を列挙する。高い主張は証拠まで下げ、両側が同じだけ過少なら上げ、`in_progress` は昇格させずに伝播させる。推測で新しい状態を作らない。

## 3. 2026-12-11 の是正

突合ゲートをCIに接続する前提として、既存の67枚の食い違いを記録の編集だけで解消した。**Rustの挙動、テスト、`review.status`、`review.unresolved_fields`、公式照合、プールは変更していない。**

| 対象 | 枚数 | 内容 |
|---|---:|---|
| 台帳＋仕様を `tested` に | 17 | A006, A008, A112, A118, A134, A145, B006, B007, B037, B054, B117, B151, B160, C006, C007, C076, D005 |
| 台帳＋仕様を `in_progress` に | 17 | A001, A019, A044, A047, A062, A135, A153, B020, B132, B154, C059, D012, D035, D043, D062, D084, E001 |
| 台帳＋仕様を `implemented` に | 33 | 上記以外（例: A005, A025, B002, B030, C016, C035, D009, D100, E096, E102） |

`in_progress` の18枚は、変更前から台帳・仕様のどちらか（多くは仕様側だけ）が記録していた保留を、両側へ揃えたものである。専用テストが揃っていても `tested` へは上げていない。`A001` のように印刷効果の一部（左隣への受け渡しなど）が未接続のカードを、テストの存在だけで完成扱いにしないためである。

内訳の要点:

- `C006`/`C007` は台帳だけが `tested` で仕様JSONが `not_started` だった。`src/cards/band_c.rs` に定義と専用単体テストが揃っているため、仕様JSONを台帳に合わせた。
- `C076` は台帳 `tested` / 仕様 `implemented` だった。`c076_*` の専用テストがあるため `tested` に統一し、生成正本 `scripts/build_bga_card_specs.py` の表も同じ値にした。
- `A005` は台帳 `implemented` / 仕様 `not_started` だった。`src/cards/presets.rs` に定義と `a005_clay_bonus_*` のテストがある。仕様JSONの `review.notes` は「例示用の未完成エントリ」と述べているが、`review.status` と `unresolved_fields` はそのまま保持する（仕様の完成度とRust実装の有無は別軸のため）。
- 生成正本の表（`scripts/build_bga_card_specs.py` の `CARDS`）と、コミット済み仕様JSONの間に残っていた差も本PRで解消した。`C007` は表に `implementation_status` が無く、`C076` は表が `implemented` だった。再生成一致テスト（`tests/test_bga_card_specs_builder.py`）が今後この差を検出する。
- 作業中に `main` へ統合された `035da71`（#599）は、カード定義と専用テストを追加した一方で台帳の該当行を `not_started` のまま残していた。最新 `main` を取り込んだ後の突合で21枚（`tested` 18 / `in_progress` 3）を追加で揃えた。

是正後の分布（`check_bga_card_status_consistency.py` の出力）:

| 記録 | `not_started` | `in_progress` | `implemented` | `tested` | 合計 |
|---|---:|---:|---:|---:|---:|
| 基本台帳 | 697 | 21 | 72 | 50 | 840 |
| 仕様JSON | 697 | 21 | 72 | 50 | 840 |

本番RustにIDがあるカードは248枚、うち専用テストを持つカードは230枚。専用テストの有無だけでは「効果が正しいか」「全部の印刷効果が接続済みか」は分からない。`tested` は回帰テストの所在を示す記録であって、公式照合やプール採用の根拠ではない。

## 4. ゲートと運用手順

- 判定: `python3 scripts/check_bga_card_status_consistency.py`（`errors: []` が合格）。`--json` で台帳・仕様それぞれの分布、`--plan` で必要な編集、`--self-test` で判定規則の回帰確認を出す。
- CI: 既存の [Pipeline Gates](../.github/workflows/pipeline-gates.yml) と [BGA Card Spec Contract](../.github/workflows/bga-card-contract.yml) が実行する `scripts/validate_bga_card_specs.py` から呼ばれる。workflow ファイル自体の変更は不要で、新しい必須チェック名も増えない。
- ローカル: `scripts/pre_pr_gate.sh <test>` / `.ps1` の3本目のゲート（`validate_bga_card_specs.py`）に含まれる。
- 回帰テスト: `python3 scripts/check_bga_card_status_consistency.py --self-test`。判定規則のフィクスチャはスクリプト内に置く（`tests/` は保護パスのため本変更では触らない）。`tests/` を触れる作業でテストモジュールへ移すか、`--self-test` を CI に残すかを判断する。既存の `tests/test_bga_card_specs_builder.py` / `tests/test_bga_card_spec_cost_gate.py` は `validate_bga_card_specs.py` の終了コードを見ているため、本突合の失敗も同じテストで検出される。
- カード実装PRでは、実装と同じPRで `data/bga-card-specs/<ID>.json` と台帳の該当行を更新する。片側だけの更新はこのゲートで落ちる。
- 定義だけなら `implemented`、印刷効果の一部が未接続なら理由を仕様の `notes` / `unresolved_fields` に書いて `in_progress` とする。`tested` への昇格は [`docs/card-acceptance-policy.md`](card-acceptance-policy.md) の受入条件（Web 本人選択の正準経路の検証を含む）を満たし、独立レビューで実行証拠を確認してから行う。専用テストの存在や本数だけでは昇格しない。`in_progress` の乱用は防げないため、レビューでは `notes` と実装の差を読む。
- 状態の判定に台帳・仕様JSON・専用テスト以外（BGA Wikiの記述、カード画像、Issueのコメント）を使わない。それらは効果の内容を確認する材料であり、実装状態の根拠ではない。

## 5. 既知の限界・残課題

1. **`in_progress` は機械検証できない。** 「印刷効果のどこが未接続か」を仕様JSONからは判定できないため、本ゲートは保持と伝播だけを行う。未接続箇所の一覧はカード実装Issue側で持つ。
2. **専用テストの命名が前提。** テスト関数名・ファイル名に小文字IDを含めないテストは `tested` の根拠にならない。命名を変える場合はゲートの正規表現も同じPRで直す。
3. **IDが本番コードに現れるだけでは不十分。** 別カードの前提条件やプール一覧にID文字列があるだけでも `defined` と数える。`src/cards/mod.rs` の除外リストのように「実装していないIDを列挙する」用途があるため、この過大評価は残る。厳密な定義抽出は `docs/audit/deepai-test-audit-deck-a.md` 15項の課題として継続する。
4. **公式照合とは独立。** 本移行はBGA向けWikiの二次情報に基づく台帳を対象にし、`docs/card-catalog-ae-audit.csv` の `review_status` は全840件 `unverified` のまま変更しない。4人プールの不足（`scripts/card_verification_blockers.py` の `four_player_pool_shortages`）も解消しない。
5. **`scripts/collect_bga_card_data.py` の実装検出は未修正。** 同スクリプトはカードID文字列の出現で `implemented` / `not_started` の2値を作る古い経路で、ネットワーク取得を伴うため本PRでは変更しない。台帳を再生成するときは本ゲートを必ず後段で実行する。

## 6. 到達性の第 2 軸（C4 / Issue #2116）

§5.3 の「ID が本番コードに現れるだけでは不十分」に対する実装。`scripts/audit_card_reachability.py` が 840 ID を次の状態へ分類する。

- `defined`: `build_default_registry()` が呼ぶ `verified_*` collector の定義ファイルに `id:` 行がある
- `orphan_definition`: registry から到達しないファイルにのみ定義がある
- `reference_only`: 明示的な `CardDefinition` が見つからない（台帳のみの ID を含む）

`integration_tested` は別軸で、`tests/` のうち ID を含み、かつ `Game::apply` / `Game::start_round` / `Action` を通すファイルがある場合だけ真になる（`dispatch_*` 直呼びのテストは該当しない）。

`--check` は `data/card-reachability-known-conflicts.json` にない二重定義で失敗する。既知の 5 枚（B054/B117/B151/B160 = #2111、B001）は解消まで許可リストで保留する。`card_pool_report` は `defined_card_ids` を出力するので、静的分類と実行時の一覧を突合できる。

実行時と照合するには、対象コミットの既存 M10 ジョブから `m10-card-pool-report` の JSON を取得し、同じコミットの作業ツリーで次を実行する。

```bash
python3 scripts/audit_card_reachability.py --check --runtime-report card-pool-report.json --json
```

`runtime_comparison` の `static_only` と `runtime_only` が差分のカード ID を示す。Rust のヘルパーから生成するカードなどは静的判定に出ないため、件数差だけで不正や未実装とは判断しない。`integration_tested` も静的な手掛かりであり、全カード効果の動作保証ではない。

運用: カード定義を追加したら `python3 scripts/audit_card_reachability.py` で `defined` が増えることを確認し、台帳の `implementation_status` と差があれば同じ PR で更新する。CI は `.github/workflows/card-audits.yml`（C3a の `Player` フィールド凍結と同じ workflow）で実行する。
