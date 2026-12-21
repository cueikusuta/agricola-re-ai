# C136 牧場長 — PR #778 切り分け監査

日付: 2026-12-19  
対象: C136 Ranch Provost、監査時の `main` `208ed973ab56526cd45c4aba74b0ac630d33a6d1`

## 結論

C136 は `main` に実装済みだが、プレイ時のラウンド条件と終了時の得点対象に本文との不一致がある。コスト・人数制限・単一牧場の収容力比較には、下記の範囲で不一致を確認していない。PR #778 の本文は C136 を対象外と明記しているため、同 PR に C136 の実装を移植する差分はない。

実装修正には、保護対象の既存テストが固定している旧挙動の変更と、全席対象の単一牧場収容力比較の対応が必要である。今回の作業では `tests/` を変更できないため、無理な実装修正をせず、必要な対応を [Issue #2407](https://github.com/cueikusuta/agricola-re-ai/issues/2407) に記録した。本書は修正完了の宣言ではない。

## 典拠と照合

- `data/bga-card-base-ledger.csv` の C136 行は印刷本文の転記と一次資料の URL を記録している。以下は原文の再掲ではなく要約。
- `data/bga-card-specs/C136.json` は調査済み構造化仕様。BGA wiki と Unofficial Compendium v4.1 は二次資料である。
- `docs/rule-decisions.md` の C136 決定は、未開始の完全ラウンド数で単一段階の木材を獲得し、最大収容牧場を持つ全プレイヤーに得点を与えると整理している。D135 の同型ラウンド表は `src/cards/band_d.rs` で最低数以上の最高段と解釈されている。
- 台帳に記録された公式 Consul Dirigens ルールの PDF: <https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf>。この環境の接続制限により PDF および仕様記載の外部二次資料は今回直接閲覧できていない。一次資料を直接確認したと主張するものではない。

| 項目 | 本文転記・既存決定 | 現行実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点・人数 | 職業、印刷点0、3人以上 | `src/cards/band_c.rs`: `Occupation`、`points: 0`、`MinimumPlayers(3)` | 一致 |
| カード固有コスト | 仕様 `play.cost: []` | `cost: vec![]` | 一致。授業アクション等の通常料金はカード固有コストとは別 |
| プレイ時 | 未開始の完全ラウンドが3/6/9以上で木材2/3/4。到達した最高1段のみ | 同定義の `OnPlayGainIfRemainingRounds` は `src/card_events/conditions.rs` で `15 - round` と3/6/9の**完全一致**を判定 | 不一致。現在ラウンドを含み、段階間や早いラウンドでも獲得しない |
| 終了時の比較 | 全員の各牧場のうち、一つの牧場の家畜収容力の最大を比較。最多同率全員に3点 | `src/cards/mod.rs` の `highest_capacity_cross_player_bonuses` は全席の最大単一牧場を比較し、牧場内厩などを `Player::pasture_capacity` に委ねる | 比較単位・同率判定自体は一致 |
| 終了時の得点対象 | 最多のプレイヤーはカード所有者以外も対象 | 同関数は `holds_c136(player)` を勝者ごとに要求する | 不一致。非所有者が最多でも0点 |
| カード不在 | カードがプレイされていなければカード効果は発生しない | 各席がカードを所有していなければ0点 | 一致。ただし上記の所有者限定とは別の条件 |

ラウンドの具体例: 11ラウンド目には未開始が3ラウンドなので木材2が期待されるが、現行の `15 - 11 = 4` はどの行にも一致しない。1ラウンド目には未開始が13ラウンドなので最高段の木材4が期待されるが、現行の14はどの行にも一致しない。

## 仕様・テスト契約の矛盾

- `data/bga-card-specs/C136.json` の `effects[0].notes` は3/6/9への完全一致としており、未開始ラウンドの最低数を表す既存決定と整合しない。`effects[1]` の `target: owner` は同じ効果の `notes` にある全席・同率全員、および台帳の本文転記と矛盾する。
- `data/bga-card-tests/C136.json` のプレイ時ケースは `15 - round` を注記しており、未開始ラウンドの数え方と一致しない。終了時ケースはタイの2席が得点するとしている。
- 保護対象 `tests/c136_ranch_provost.rs` は、定義を完全一致の3行と固定し、現在ラウンドを含む数での獲得・対象外を検証している。`c136_scoring_requires_the_card_and_the_lead` は非所有者の最多に得点を与えないことを固定している。これらを更新せずに本文どおりに直すと既存CIが失敗する。
- 同ファイルのタイのテストは全員に同じ C136 を所持させているため、実際に1枚だけプレイされた場合の非所有者への得点を検出できない。

## 残課題・検証

[Issue #2407](https://github.com/cueikusuta/agricola-re-ai/issues/2407) は、共有の未開始ラウンド表の利用、全席対象の最大単一牧場評価、保護対象テストと仕様・契約データの同期を追跡する。誰も牧場を持たない場合は、現行実装が0点としているが、この境界の一次資料確認は今回できていないため、修正時に出典を確認する。

今回の差分は監査文書のみで、Rust の実装・仕様・テストは変更していない。ユーザー指示によりローカルで rustup/cargo は実行せず、PR の GitHub Actions `Rust CI` / `CI required` を確認する。文書のみの場合の変更パス判定によって Rust の各実行ジョブがスキップされることと、実装修正の検証が成功したことは区別する。

## 解決記録（2026-12-22、Issue #2407／#2744 の修正）

本監査で記録した不一致は Issue #2407（再発行 #2744）の修正で解消された。C136 は共有語彙 `OnPlayUnstartedRoundsWoodAndFence`（閾値 3/6/9 → 木 2/3/4、`unstarted_rounds_remaining` = 14 − 現在ラウンド、最高段のみ）と `AllPlayerEndGameBonus::MostPastureCapacity`（全席対象・単一牧場・厩含む・同率全員 3 点、牧場が 1 つもなければ対象なし）へ移行し、`tests/c136_ranch_provost.rs`・仕様 JSON・契約 JSON も同期した。プレイ時の解釈根拠は playagricola.com の作者原文（"still 3/6/9 complete rounds left to play"）と agricola.playing.wiki の「3/6/9 以上」訳、D135 と同型表の既存決定（Official Rules p.11・BGA #111957）。
