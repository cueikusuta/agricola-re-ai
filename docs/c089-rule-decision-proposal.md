# C089 厩の親方：裁定記録案（未採択・2026-12-31）

この文書は `docs/rule-decisions.md` に追加する候補であり、未採択の調査結果である。現行 `review.status: needs_resolution`、`implementation_status: implemented`、Web/simulator の既存状態、E012 の配布除外・旧 #3859 の保護条件を変えない。

## 確認できた事実と出典

- C089 はプレイ時に木材1で厩1つを任意建設し、柵外の厩のうち1つに同種家畜を最大3頭収容する。印刷面転記 `data/bga-card-base-ledger.csv` と第三者 [BGA wiki C089](https://agricola.cloudfree.jp/cardlist_425/) / [英語一覧](https://agricola.cloudfree.jp/cardlist_en/) の記述は一致。後段に建てた厩の限定、選定の固定時期、選定マーカーは記載されていない。
- [Lookout 2016改訂版公式ルール p.8](https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=8)、Details on Building Stables: “Each stable may have at most one special ability.” 同ページの Anytime actions は家畜の合法な随時移動を認める。カード本文は基本ルールに優先するが、C089 に複数能力を重ねる特例は書かれていない。
- E012 Animal Bedding の印刷転記と [第三者 BGA wiki](https://agricola.cloudfree.jp/cardlist_684/) は柵外厩毎に同種1頭追加、厩付牧場毎に同種2頭追加。公式の一般的な1能力制限と C089 の絶対上限3から、同じ厩を4頭にする加算は否定するのが妥当。C089+E012 の個別公式回答ではなく、一次一般規則・両印刷文からの実装解釈である。
- [旧版 Lookout 公式 Appendix](https://lookout-spiele.de/upload/de_agricola.html_Rules_Agricola_EN.pdf) Shepherd’s Pipe / Stablemaster の項は両能力の併用を禁止する。[旧版非公式 Compendium](https://www.reedstonefood.com/agricola/compendium) の E29 / E208 は Stablemaster を使用する厩に Pipe は効かず、他厩には効くという説明。旧版の参考資料であり新版 E012 と同一カードではない。
- 現行 840 枚の E029 は Heirloom（家宝、追加効果なし）、E208 は対象外。これらは旧版カード番号との混同であり、現在のカード同士の未解決相互作用ではない。
- [Corbarius 公開公式 clarification](https://www.lookout-spiele.de/en/news/rule-clarification-agricola-decks.html) は無条件播種の説明のみ。[2016年公式 Appendix](https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf) と [BGA公開 bug clarifications](https://en.doc.boardgamearena.com/Bugsclarification_agricola)、新版非公式 Compendium v4.1 には C089 の選定厩変更を直接明言する裁定を見つけていない。

## 本プロジェクトの実装裁定案（公式個別回答ではない）

1. 一つの柵外厩だけ同種3頭、他の柵外厩は通常容量。両カード所有の将来検証では C089 厩3頭、他厩 E012 で2頭、厩付牧場には E012 の独立効果+2。C089 厩4頭への加算はしない。
2. 現行 live 方式を採用する案：通常容量を超える厩は同時に一つだけ。合法な再配置、減少、柵変更によりその厩が通常容量内又は対象外となれば、別の柵外厩に能力を使ってよい。同時に二厩を上限超過させず、異種混在・頭数消失を認めない。建設時の固定指定・独立マーカーは導入しない。
3. 2 は原文が固定を要求せず公式の家畜随時移動と整合するという推論。選定変更を許す個別公式裁定は確認できない。現 `AGENTS.md` §3 は確定できない項目を推測で `bga_checked` にしない規定のため、本資料だけでは status を更新しない。採択するなら本PJの明示決定として、公式裁定と混同せず記録する。

## 現実装・実証と残範囲

- `src/model/player_methods.rs` の `c089_enhanced_stable_cell` は通常容量超過から live に導出し、`unfenced_stable_cell_capacity` は `base.max(3)`。規範案と一致する。既存 #4455 実Chromium 4 PASS、#4596 評価対照、#4602 通常出生は正規対局・再演を証明した。#4605 A165、#4606 D084 は単独容量の別経路で、E012複合を証明するものではない。
- 新規昇格前は仕様確定に加え、`docs/card-acceptance-policy.md` の全条件と真正 Web の収容／出生 preview・決済・再演範囲を確認する。
- E012 との複合保存・容量・出生・再配置・配布は別追跡。#3859 の draft / merge / distribution hold、E012 の eligibility・pool・台帳及び他カードを変更しない。

## 2026-12-31 20:43 JST 本人回答（暫定・公式裁定とは区別）

- C089: 対象厩はいつでも変更可能との見解（本人の留保「たぶん」付き）。現行 live 選定を支持するプロジェクト内暫定判断であり、個別公式回答ではない。通常容量内に戻した厩から別の柵外厩へ同種3頭を合法な再配置で移せる解釈を維持する。
- E012 との重複: 本人回答は不明。上記非加算案は依然として公式一般の1厩1能力規則と両カード文本から導いた解釈で、組合せの公式個別確認や本人による確定ではない。旧 #3859 の配布/merge hold を維持する。
- 現main `0fba2b7b7a8f4a8499b7304bb6fd831fd8cc6915` の `Player::c089_enhanced_stable_cell` は過員厩から live に導出し、`rearrange_animals` は全厩の旧家畜/追加頭数を一旦消して合法な最終配置を検証する。従って二つの柵外厩間の選定変更を静的に妨げる P1 はない。既存テストも柵変更後の再選定・同時二厩の過員拒否・頭数保存を検証済み。二つの柵外厩間の直接変更の専用 Chromium はこの調査で新規実行していない。
- `review.status`、Web/sim、台帳昇格、他席/収穫窓、E012 保護等は変更しない。

### B088 についての別件メモ（現担当と保留を維持）

本人の見解は「改築不能でも出すことはできるはず」（確定表現でないため暫定）。#2253 本文の「2部屋はプレイ前提でなく発動条件」「改築不能なら柵不発」と一致し、現担当の #4442 exact `3dec7b99125f45255cbbec78e6b8f4d46a3f2bb1` の実装も職業自体の前提なし、実改築可能な2部屋では改築を必須処理、不能なら成功receiptなし・後続有料柵なしとなっている。日本語版券面／Lookout Bubulcus 付録の必須改築の解釈と、非公式 Compendium の不可時プレイ不可注記は区別する。後者と出典の食い違いは本人の暫定見解だけでは公式個別裁定として解消しない。#2253 の atelier:needs-spec / claim:t3 / actor:arena、#4442 の作者・枝、台帳は変更しない。正式合成・検証は現担当の範囲に留める。
