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
- 対象カードの定義ファイル。現行の1枚1ファイル実装では `src/cards/per_card/{ID}.rs`、旧レイアウトで残るカードは対象カードを収録する `src/cards/band_*.rs`（例：A006 は `src/cards/band_a.rs`）。対象カードの `CardDefinition` 定義と単体テストに限る。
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
- 効果の未実装部分をダミー（空効果・無条件化・近似）でごまかさない。

## 5. 提出と検証

ワーカー・DeepAI・レビュー担当はローカルで Cargo や rustc を実行しない。旧指示や CI 混雑時も同様。作業ブランチを各ワーカーが push し、PR を作成・更新する（旧 Atelier の監督プロセスによる代行 push は行わない）。最新 HEAD の GitHub Actions で `CI required` と適用対象のチェックが成功するまでマージしない。未実行・待機・中断・旧 SHA の結果で代替しない。

必要なら scripts/pre_pr_gate.py にカード名を渡して Python 検査のみ実行できる。Rust の検証結果は Actions のログで確認する。

PRでは[変更パス別の実行条件](../ci-performance.md)に沿って `CI required` と `Pipeline gates (spec/catalog/blockers)`、該当する各ジョブを確認し、PR本文にチェック名・結論・run URLを記録する（AGENTS.md 第18項）。

## 6. 提出前チェック（頻出指摘）

- 同じカードが main に既に実装されていないか確認する（`git grep -nE '"<ID>"' origin/main -- src`。`src/cards/per_card/` だけで判断しない）。
- 台帳 `implementation_status` と `data/bga-card-specs/{ID}.json` の `review.status` を実装状態に合わせる（別バッチで更新する場合は PR 本文に明記）。`tested` への昇格は [カード受入ポリシー](../card-acceptance-policy.md) の条件（Web 本人選択の正準経路の検証を含む）を確認し、状態更新だけを目的に上げない。
- 表示・操作が必要な効果はレーンBで近似せず §3 に従って分離し、レビュー時の「Web pending 配線」の対象として記録する。
- 差分を対象カードのみに保ち、生成物・改行コード変更（CRLF 全行置換）・作業ツールの制御ファイルを混ぜない。
