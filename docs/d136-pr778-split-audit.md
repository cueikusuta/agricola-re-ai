# D136 家畜活動家 — PR #778 切り分け監査

## 判定

PR #778 の差分には、D136 のカード定義・効果実装・仕様JSON・カード専用テストの変更がない。したがって同PRから D136 の実装を移植できる差分はなく、カード定義を推測して追加することもしない。このPRは D136 の監査記録のみを追加する。

## 確認範囲と結果

- PR #778 の差分全体を調べた。D136 が出る変更は `docs/all-cards-classification-final.md` と `docs/needs-resolution-exclusion-list-2026-12-06.md` のカード棚卸し行だけだった。`src/`、`data/bga-card-specs/D136.json`、`data/bga-card-tests/D136.json` に対する D136 固有の変更はない。
- PR #778 の本文も、実装対象11枚を列挙し、別途 D136 を PR #726 の対象として「一切触れていない」と明記している。
- 現行 `main`（監査時 HEAD `f97252a0896702a065f628ba922d68853c0fd527`）には `data/bga-card-specs/D136.json` と `data/bga-card-tests/D136.json` はあるが、`CardDefinition` として登録された D136 はない。
- D136 の仕様JSONは `review.status: needs_resolution`、`implementation_status: not_started` のままで、未解決欄はプレイ時の残りラウンド数別木材獲得と得点時の柵内厩最多判定に必要な効果語彙・基盤を挙げている。

## 印刷本文との照合メモ

正本として `data/bga-card-specs/D136.json` と `data/bga-card-base-ledger.csv` の D136 行を確認した。そこに記録されたカード条件は、3人以上、職業、プレイコストなし、印刷点0。効果の要約は、未開始ラウンド数が3/6/9以上のとき単一の最高段階に応じて木材2/3/4を得ること、および得点時に柵に囲われた厩が最多のプレイヤーへ2点を与えること。

`docs/rule-decisions.md` の D135/D136 記録は単一段階の木材獲得と最多タイ全員への2点を記載し、Official Rules p.11 を典拠としている。今回はこの既存記録を照合したが、公式資料そのものを新たに取得・検証したとは主張しない。カード本文の値を本監査で変更していない。

## 現行 main の関連基盤と差分を作らなかった理由

- `OnPlayUnstartedRoundsWoodAndFence` は E136 向けに存在するが、木材だけでなく無料柵アクションも実行する効果であり、D136 の木材獲得をそのまま表す定義ではない。
- `AllPlayerScoreBonusRule::MostPastures` は牧場数を比べる規則である。印刷本文の「柵に囲われた厩」の数とは対象が異なるため、これを D136 に流用すると得点対象を誤る。
- 以上から、現行の D136 定義は存在せず、PR #778 に移植可能な D136 実装もない。仕様JSONを `bga_checked` や `implemented` に昇格させたり、異なる集計規則でカードを仮登録したりしなかった。

## 重複・実行状況の確認

- 開いているPRを検索し、本文に `Part of #778` と D136 を含む D136 専用の切り分けPRは見つからなかった。PR #2396 は題名・対象が D135 で、D136 の記載は兄弟カードの共通判断への言及であり、D136 の切り分けPRではない。
- GitHub Actions の取得可能な実行一覧に Hermes の実行中ジョブは見つからなかった。一方、Hermes の非公開実行盤はこの環境から参照できず、`gh gist list` は `Resource not accessible by integration` で失敗したため、Hermes 側の running 状態を直接確認できたとは主張しない。
- 着手ラベル `atelier:external` は PR #778 に REST API で追加し、他カードの切り分けを妨げないよう解除していない。

## 検証・スコープ

- `git diff --check`: 成功。
- 変更は本監査記録のみ。`.github/workflows/`、`Cargo.toml`、`tests/` は変更していない。新しい artifact は追加していない。
- Rustコードを変更していないため、ローカル Rust 検証は実施していない。PR作成後は指定どおり GitHub Actions の `Rust CI` / `CI required` を確認する。
