# レーンB カード量産ワーカー最小規則

共通原則はルート直下の [`AGENTS.md`](../../AGENTS.md) を参照する。本書は、既存エンジン語彙のみで完結するカード実装（レーンB）を担当するワーカーの最小規則を定義する。

## 1. 対象カードの正本と選定条件
- `data/bga-card-specs/{ID}.json` は調査資料として実装前に全文を確認する。実行正本はRustであり、JSONやBGA照合は公式確認・実動作合格の代わりにならない。[設計決定 v2](../card-engine-v2-design.md)も参照し、未確認事項は下記 §4 に従って記録する。
- レーンBで実装してよいカードは、次のすべてを満たすものに限定する：
  - `review.status == "bga_checked"` かつ `review.unresolved_fields` が空である。
  - 既存の `CardEffect`（および既存の `PassiveRule` / `HarvestFieldRule` / `CardRequirement` / `ScoreBonusRule` / `CountKind` 等）の組み合わせのみで、仕様のすべての前提条件・効果・`post_play` を正確に表現できる。
- 候補の抽出には `python3 scripts/analyze_card_unlocks.py` を使用する。

## 2. 変更許可ファイル限定
レーンBのPRで変更してよいファイルは次に限定する（1目的=1ブランチ=1PR）：
- `src/cards/band_*.rs` のうち対象カードを収録するファイル（例：A006 は `src/cards/band_a.rs`）。対象カードの `CardDefinition` 定義と単体テストに限る。
- `tests/` 配下の対象カード用テストファイル（必要な場合のみ）
- 対象カードの `data/bga-card-specs/{ID}.json`（`review.implementation_status` 等の状態更新が必要な場合のみ）
- プール数や検証台帳の整合更新が必要な場合の該当ドキュメント／CSV（対象カード分のみ）

次のような広域・基盤ファイルの変更はレーンBの範囲外であり禁止する：
- `src/engine.rs`, `src/engine/*.rs`, `src/card_events.rs`, `src/card_events/*.rs`, `src/harvest.rs`, `src/score.rs`, `src/registry.rs`, `src/model.rs`, `src/pending.rs`, `src/validation.rs` などのエンジン本体
- `.github/workflows/**`, `Cargo.toml`, `Cargo.lock`
- 対象外カードの定義・仕様・テスト

## 3. 既存 `CardEffect` 以外の変更禁止
- `CardEffect` / `PassiveRule` / `HarvestFieldRule` / `CardRequirement` / `ScoreBonusRule` / `CountKind` 等に**新しいバリアントやフィールドを追加してはならない**。
- 既存バリアントの挙動・シリアライズ形式・`CardSet::content_hash` の既存カード分を変えてはならない。
- 既存語彙だけでは表現できない部分は無理に近似せず、仕様JSONに記録し、語彙拡張・エンジン改修タスク（別Issue/PR）へ分離する。他の条件を満たすカードや独立して正確に実装できる範囲の作業は継続する。カード全体が §1 の条件を満たさなければ、レーンBの完成カードとして登録しない。

## 4. 推測実装の禁止・著作権配慮
- 仕様詳細は人間に判断を求めず、印刷カード・公式ルール・正誤表等の一次出典を確認し、アグリコラDB等も照合して、確定できる項目から実装する。出典の種類・参照先と根拠を自分の言葉で記録し、既存の出典間の優先方針も確認する。
- 出典で確定できない曖昧さ・矛盾・タイミングは推測せず、対象JSONの `review.unresolved_fields` に論点・確認済み出典・影響を記録する。`review.status` を無理に維持・昇格させず、未解決のまま `bga_checked` にしない。
- 未解決を人間判断に上げたりバッチ全体を止めたりせず、確定済みかつ既存語彙で正確に表せる仕様・実装・テストを進める。§1 の全条件を満たさないカードは完成・検証済みとせず、未実装部分と不足基盤を明示して追跡する。
- 公式PDF・カード画像・カード原文テキストはリポジトリおよびPR本文に含めない。自作コードと自分の言葉による要約のみを用いる。
- 台帳 `data/bga-card-base-ledger.csv` の `card_text` 列（第三者のBGA向けWikiの日本語参照文、`source_url` 付き・原文どおり）は `AGENTS.md` §6 の台帳層の例外として許可される。仕様JSONの要約でこの列を代用しないこと。転記規則は `docs/card-text-transcription.md` を正本とする。
- 効果の未実装部分をダミー（空効果・無条件化・近似）でごまかさない。

## 5. 提出前ローカル必須ゲート4本
PR作成・push前に、次のローカル必須ゲート4本をすべて通過させること。

1. **フォーマット検査**: `cargo fmt --all -- --check`
2. **静的解析**: `cargo clippy --locked --all-targets --all-features -- -D warnings`
3. **対象テスト実行**: `tests/<arg>.rs` があれば `cargo test --locked --test <arg>`、なければ `cargo test --locked --lib <arg>`
3. **対象テスト実行**: `tests/<arg>.rs` があれば `cargo test --locked --test <arg>`、なければ `cargo test --locked --lib <arg>`。後者は大文字小文字を区別する部分一致。実行結果で対象テスト名を確認する。
4. **Python仕様・台帳・ブロッカーゲート（3本一式）**:
   - `python3 scripts/validate_bga_card_specs.py`（2026-12-11以降、台帳と仕様JSONの `implementation_status` がRust定義・専用テストと一致するかの突合も含む。詳細は [Rust効果移行](rust-effect-migration.md)）
   - `python3 scripts/card_verification_blockers.py`
   - `python3 scripts/validate_card_catalog.py`

両環境とも [共通スクリプト](../../scripts/pre_pr_gate.py) を呼び出す。成功したテストが0件なら停止する。例えば `tests/a006_storage_barn.rs` の場合は次のように指定する。
- Linux / macOS / Git Bash: `scripts/pre_pr_gate.sh a006_storage_barn`
- Windows PowerShell: `.\scripts\pre_pr_gate.ps1 a006_storage_barn`

PRでは[変更パス別の実行条件](../ci-performance.md)に沿って `CI required` と `Pipeline gates (spec/catalog/blockers)`、該当する各ジョブを確認し、PR本文にチェック名・結論・run URLを記録する（AGENTS.md 第18項）。
