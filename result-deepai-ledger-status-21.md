# 台帳と実装状況の突合（C帯21枚）

- ブランチ: `research/deepai-ledger-status-21`（基点 `origin/main` = `6650320`）
- 目的: `data/bga-card-base-ledger.csv` の `implementation_status` と、各カード仕様 `data/bga-card-specs/<ID>.json` の `review.implementation_status` を、**コードの実態**に合わせて記録し直す。
- 対象: C004 C005 C007 C055 C063 C068 C083 C142 C017 C076 C106 C111 C116 C147 C006 C066 C002 C013 C064 C067 C141 の21枚。
- **効果の解釈・実装・テストは一切変更していない。** 変更は記録（CSV / JSON）と、仕様JSONの正本である生成表 `scripts/build_bga_card_specs.py` の該当2件の状態値のみ。

## 0. 判定基準

`docs/bga-card-specification.md` §32-33 の語彙に合わせ、次の4区分で判定した。

| 状態 | 定義 |
|---|---|
| `tested` | `CardDefinition` があり、効果ハンドラへ接続され、そのカードの挙動を駆動するRustテストがある |
| `implemented` | `CardDefinition` があり接続済み。ただし挙動テストはなく、定義・点数などの静的検査のみ |
| `in_progress` | `CardDefinition` の一部は接続済みだが、印刷された効果の一部が未実装（コード内に未実装の明記あり） |
| `not_started` | コードに定義・効果実装がない（仕様・テストデータ・コメント上の言及のみ） |

「テストがある」はカードIDを含むテスト関数がカードの定義または効果を実際に駆動していることを確認して数えた。

## 1. 章1: 台帳（`data/bga-card-base-ledger.csv`）の21行

変更前は21枚すべて `not_started` だった。変更後は **tested 17 / implemented 3 / in_progress 1**。

| ID | 変更 | 定義 | 接続（ディスパッチ） | テスト（代表） |
|---|---|---|---|---|
| C002 | not_started → in_progress | `src/cards/presets.rs:2599` | `src/registry.rs:1195`, `src/card_events.rs:787` | `tests/ch05_build_stable.rs:103,114` |
| C004 | not_started → tested | `src/cards/band_c.rs:136` | `src/card_events.rs:762` | `tests/ch03_onplay_per_count.rs:167,193,213` |
| C005 | not_started → tested | `src/cards/band_c.rs:147` | `src/card_events.rs:762` | `tests/ch03_onplay_per_count.rs:245,277,308` |
| C006 | not_started → tested | `src/cards/band_c.rs:292` | `src/card_events.rs:1381,1390` | `src/cards/band_c.rs:566,613,658,1173` |
| C007 | not_started → tested | `src/cards/band_c.rs:310` | `src/card_events.rs:1384,1390` | `src/cards/band_c.rs:711,745,807,1280,1351` |
| C013 | not_started → tested | `src/cards/presets.rs:2280`（`PassiveRule::FirstRenovationStoneDiscount`） | `src/engine.rs:273`（専用パス） | `tests/c013_wooden_slide_hammer.rs:91-168`（6件） |
| C017 | not_started → tested | `src/cards/band_c.rs:339` | `src/card_events.rs:772` | `src/cards/band_c.rs:896,911,937,991`, `src/card_events.rs:14557` |
| C055 | not_started → tested | `src/cards/band_c.rs:214` | `src/harvest.rs:957` | `src/harvest.rs:1149,1167` |
| C063 | not_started → tested | `src/cards/band_c.rs:273` | `src/harvest.rs:1007` | `src/harvest.rs:1211,1238,1273` |
| C064 | not_started → tested | `src/cards/presets.rs:2941` | `src/card_events.rs:1348` | `tests/ch06_round_start_gains.rs:230` |
| C066 | not_started → tested | `src/cards/presets.rs:1262` | `src/card_events.rs:1227` | `tests/harvest_feeding.rs:113,131,189` |
| C067 | not_started → tested | `src/cards/presets.rs:1392` | `src/card_events.rs:1170` | `src/cards/presets.rs:2117` |
| C068 | not_started → implemented | `src/cards/band_c.rs:121` | `src/card_events.rs:6638`（after-play走査） | なし（定義・効果のテスト0件） |
| C076 | not_started → tested | `src/cards/band_c.rs:41` | `src/card_events.rs:843` | `src/cards/band_c.rs:396,443` |
| C083 | not_started → implemented | `src/cards/band_c.rs:166` | `src/card_events.rs:777` | `src/cards/band_c.rs:864`（定義・点数のみ） |
| C106 | not_started → tested | `src/cards/band_c.rs:69` | `src/card_events.rs:713,1178` | `src/cards/band_c.rs:461,475`, `src/card_events.rs:10860,12336` |
| C111 | not_started → tested | `src/cards/band_c.rs:91` | `src/card_events.rs:1124` | `src/card_events.rs:10816,12541`, `tests/c111_well_food_timing.rs:76` |
| C116 | not_started → tested | `src/cards/band_c.rs:104` | `src/card_events.rs:6615`（+`713`） | `src/card_events.rs:11054,11154,11208,11258`, `src/cards/band_c.rs:508` |
| C141 | not_started → tested | `src/cards/presets.rs:1288` | `src/card_events.rs:1263` | `src/cards/presets.rs:1568` |
| C142 | not_started → tested | `src/cards/band_c.rs:193` | `src/card_events.rs:871` | `tests/c142_market_crier.rs:104,184,248,334` |
| C147 | not_started → implemented | `src/cards/band_c.rs:178` | `src/card_events.rs:886` | `src/cards/band_c.rs:880`（定義のみ） |

補足:

- **C002 を in_progress とした理由**: `OnPlayBuildStable` は接続済みだが、印刷された「pass left」が未実装。定義側にも `src/cards/presets.rs:2608-2610` に「pass-left awaits its own chapter」と明記がある。
- **C068 / C083 / C147 を implemented とした理由**: 効果ハンドラへ接続済みで、定義（費用・点数・効果型）を固定するテストはあるが、そのカードの効果挙動を駆動するテストがない。
- **C055 / C063**: 仕様JSONは `in_progress` だったが、harvest の給餌交換は実装済みで専用テストがあるため `tested` とした（実装の変更なし）。

## 2. 章2: 仕様JSON（`review.implementation_status`）

### 2.1 更新した14枚

| ID | 変更前 → 後 |
|---|---|
| C013 | implemented → tested |
| C017 | not_started → tested |
| C055 | in_progress → tested |
| C063 | in_progress → tested |
| C064 | not_started → tested |
| C067 | not_started → tested |
| C068 | not_started → implemented |
| C083 | not_started → implemented |
| C106 | not_started → tested |
| C111 | not_started → tested |
| C116 | not_started → tested |
| C141 | not_started → tested |
| C142 | not_started → tested |
| C147 | not_started → implemented |

`review.status` / `unresolved_fields` / `notes` は変更していない。

### 2.2 生成表との同期

`data/bga-card-specs/C017.json` と `C083.json` は `scripts/build_bga_card_specs.py` の `CARDS` 表が正本で、`tests/test_bga_card_specs_builder.py::test_regeneration_matches_committed_files` が再生成一致を検査する。このため同表の該当2件にも `implementation_status` を追加した（`C017: tested`, `C083: implemented`）。他の12枚は生成表に項目がなく、コミット済みJSONが直接の正本である。

### 2.3 仕様JSONを変更しなかった3枚（他担当のPRと衝突するため）

| ID | 理由 | 台帳の扱い |
|---|---|---|
| C006 | PR #406（`cherry-fix`）が `data/bga-card-specs/C006.json` を変更中（`not_started` → `tested`） | 台帳のみ `tested` に更新 |
| C007 | 同上（PR #406 が `not_started` → `tested` に変更中） | 台帳のみ `tested` に更新 |
| C076 | PR #473（C071-087 batch）が `data/bga-card-specs/C076.json` を作り直し中 | 台帳のみ `tested` に更新 |

3枚とも、**コード側の実態は台帳の新しい値**（C006/C007 は挙動テストあり、C076 は挙動テストあり）。該当PRのマージ後に仕様JSON側の値が揃う。PR #473 は C076 を `not_started` で作り直す内容のため、マージ時は台帳の `tested` と突合すること。

## 3. 章3: 検証

| 検査 | コマンド | 結果 |
|---|---|---|
| 仕様コントラクト | `python scripts/validate_bga_card_specs.py` | `errors: []`（spec 840件、`spec_by_implementation`: implemented 47 / in_progress 18 / tested 27 / not_started 748） |
| ブロッカー登録 | `python scripts/card_verification_blockers.py` | `problems: []`, `register_holds: true` |
| カタログ監査 | `python scripts/validate_card_catalog.py` | `errors: []`, 840行 |
| BGAカードPythonテスト | `python -m unittest discover -s tests -p 'test_bga_card_*.py'` | 26 tests OK |
| 仕様生成の一致 | `python -m unittest discover -s tests -p 'test_bga_card_specs_builder.py'` | 3 tests OK（CARDS 249枚の再生成がコミット済みJSONと一致） |
| Rust整形 | `cargo fmt --all -- --check` | 差分なし（Rustコードは無変更） |

Rustのビルド・clippy・全テストはコード無変更のためローカルでは実行せず、PRのGitHub Actions（`ci.yml`）に委ねる。

## 4. 章4: 残課題・申し送り

1. **台帳が実装に追随しなかった原因**: `scripts/collect_bga_card_data.py:322-326` が `re.findall(r'"([A-E]\d{3})"')` でRustソース全体を走査し、コメント・テスト・仕様データ中のID文字列まで「実装済み」と数え、同ファイル `:366` で `implemented` / `not_started` の2値に落としている。加えてこのスクリプトはネットワーク取得を伴うため、本PRでは修正せず記録の是正のみ行った。推奨: 台帳の `implementation_status` はRustのレジストリ（`verified_*_cards` の収集結果）または仕様JSONから導出する。
2. **C002**: pass-left の実装は別章（`src/cards/presets.rs:2608` のコメント）。状態は `in_progress` のまま。
3. **C068 / C083 / C147**: 接続済みだが挙動テストがない。テスト追加はカード実装の別作業。
4. **C111**: `review.status = needs_resolution` の理由は `effects.0.conditions` の語彙不足（`food >= round`）であり、実装・テストは完了している。`review.status` は語彙決定まで変更しない（`unresolved_fields` に保持済み）。
5. **PR #474**: 台帳へ列追加を提案中で、台帳全行に触れる。マージ時は本PRの21行の値（章1の表）を正として再適用する。

## 5. 付録: 対象21枚の一覧（変更後）

| ID | 台帳 | 仕様JSON | 仕様JSON更新の有無 |
|---|---|---|---|
| C002 | in_progress | in_progress | なし（既に一致） |
| C004 | tested | tested | なし（既に一致） |
| C005 | tested | tested | なし（既に一致） |
| C006 | tested | not_started | 保留（PR #406） |
| C007 | tested | not_started | 保留（PR #406） |
| C013 | tested | tested | あり |
| C017 | tested | tested | あり |
| C055 | tested | tested | あり |
| C063 | tested | tested | あり |
| C064 | tested | tested | あり |
| C066 | tested | tested | なし（既に一致） |
| C067 | tested | tested | あり |
| C068 | implemented | implemented | あり |
| C076 | tested | implemented | 保留（PR #473） |
| C083 | implemented | implemented | あり |
| C106 | tested | tested | あり |
| C111 | tested | tested | あり（`review.status` は needs_resolution のまま） |
| C116 | tested | tested | あり |
| C141 | tested | tested | あり |
| C142 | tested | tested | あり |
| C147 | implemented | implemented | あり |
