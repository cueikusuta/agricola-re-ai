# 家族増加カード（A021 共通化・B092・C021）実装記録

- 起点: `main` `4e8d903` から派生した作業ブランチ。
- 目的: PR #562「家族増加カード B092・C021 の実装と A021 共通化」の内容を、分割後の現在のコード構成（`src/cards/` 配下のバンド別ファイル、`src/registry.rs` への登録）に合わせて移植する。
- 判定の正本は `data/bga-card-specs/{A021,B092,C021}.json` と台帳 `data/bga-card-base-ledger.csv` の `card_text` 列（第三者のBGA向けWiki参照文、`source_url` 付き）。公式 Lookout 原文・カード画像は本リポジトリに置かない（`AGENTS.md` 第6項）。

## 1. 3枚の効果と実装形

| ID | 種別 | 費用 | 効果（要約） | 実装 |
|---|---|---|---|---|
| A021 家族向け住宅 | 小改善 | なし | 部屋数 > 家族数のとき「部屋の建設」を使うたび、追加で家族増加＋食料1 | 既存 `AfterWorkerSpaceFamilyGrowth` を共通ヘルパーへ寄せる |
| B092 靴下編み | 職業 | なし | ラウンド5から、累積スペース「羊市場」を使うたび、住む場所があれば追加で家族増加 | 新規 `AfterWorkerSpaceFamilyGrowthIfRoom { space, min_round }` |
| C021 石の心臓 | 小改善 | 食料4 | 累積スペース「石切り場」が公開されるたび、空き部屋があればすぐ人物を置かず家族増加 | 新規 `StartRoundFamilyGrowthIfRevealed { round_cards }` |

- B092 の `AfterWorkerSpaceFamilyGrowthIfRoom` は after-worker ディスパッチ（`TriggerPhase::After`, `EventKind::WorkerPlaced`）に載せる。追加の家族増加「アクション」は人物配置を要求しないため、ハンドラは成長だけを行う。
- C021 の `StartRoundFamilyGrowthIfRevealed` は `EventKind::RoundStart` のスキャンで、`PhaseTriggerData::revealed_round_cards.last()`（`Game::start_round` が今ラウンド公開したカード）だけを見る。カードプレイ前に公開済みの石切り場では発火しない。
- 石切り場は `RoundCard::WesternQuarry` / `EasternQuarry` の2枚（累積は石材1）。

## 2. 共通化した家族増加ルール

`src/model.rs` の `Player` に判定と変更を1か所だけ置いた。

- `Player::empty_rooms()` = `rooms() + extra_housing + homekeeper_extra_capacity() - family`（飽和減算）。印刷部屋に加え、B010 移動住宅の追加住宅と A085 家政婦の追加容量を含む。
- `Player::has_room_for_family_growth()` = `empty_rooms() > 0`。
- `Player::grow_family(room_required)` = 家族上限5と（必要なら）空き部屋を判定してから `family += 1; newborns += 1`。`room_required=false` は「部屋がなくても増やす」用で、上限5だけを見る。
- `engine::can_place` の `FamilyGrowthWithRoom` / `ModestFamilyGrowth` と `engine::grow`、A021/B092/C021 の各ハンドラがすべてこの2つを共有する。`engine::grow` はエラー文言を従来の `"family growth not permitted"` に保つ。
- 空き部屋の判定は「印刷部屋＋カード追加住宅」で行い、A021 のスキャン条件（印刷 `rooms()` > 家族数）とは別式のままにしている。印刷部屋だけで家族を超えていれば空き部屋は必ず存在するため、A021 側では両者が矛盾しない。

## 3. #562 からの変更点（移植メモ）

1. **ファイル構成**: #562 は `src/cards/band_b.rs` / `band_c.rs` に追記していたため、配置はそのまま。ただし #562 当時は `src/cards.rs` 単一ファイルだった `CardEffect` 定義・`public_tag`・amount 検査は `src/cards/mod.rs` に置いた。
2. **効果の共通化**: 新しい `CardEffect` 2種は A021 の `AfterWorkerSpaceFamilyGrowth` を置き換えず、条件付きの別バリアントとして追加した。既存カードの挙動・シリアライズ・`content_hash` は変えていない。
3. **A021 の食料**: #562 の P1 修正（家族上限5では成長も食料も得ない）をそのまま移植した。`grow_family` が `Err` を返したら食料も加算しない。
4. **テスト**: #562 は `card_events.rs` 内のユニットテストだったが、本移植では `tests/card_scenarios/band_b.rs` / `band_c.rs` のシナリオテストに置き換えた（A021 の e2e は既存 `tests/ch03_afterworker_space_cards.rs`）。
5. **仕様ビルダー**: #562 は `scripts/build_bga_card_specs.py` の A021 エントリに `implementation_status` を足していたが、本移植ではビルダーを変更せず、`scripts/sync_card_implementation_status.py`（Rust 定義・ハンドラから機械的に判定）で B092/C021 の台帳と仕様JSONを同時に更新した。A021 は既に `implemented` のため変更なし。
6. **A021 のテスト契約JSON**: A021 に `a021_*` の Rust シナリオテストが付いたため、`data/bga-card-tests/A021.json` を削除（`scripts/build_bga_card_specs.py` の `rust_scenario_migrated_cards()` が要求する移行規則）。
7. **ドキュメント**: 章立て・進捗記録（`PROGRESS.md` の章表）は移植せず、本ファイルに判定と根拠を集約した。

## 4. 仕様JSON・印刷文との食い違い

| 論点 | 仕様JSON・カード文 | 実装 | 扱い |
|---|---|---|---|
| B092 の任意性 | 仕様は `optional: false`、カード文は「追加で…アクションを得る」 | 自動適用（選択UIなし） | 仕様JSONの明示値を決定として採用。任意なら辞退UIを別PR |
| C021 の任意性 | 仕様は `optional: false`、カード文は「行うことができる」 | 自動適用 | 同上 |
| 人物配置 | C021 は「人物を配置せずに」と明示、B092 は追加アクション | どちらも人物を消費しない | 仕様どおり |
| 空き部屋なし | C021 は「空き部屋がある場合」、B092 は「住む場所があれば」 | 発火しない（成長なし） | 空振りで、追加アクションの付与としても記録しない |
| C021 の発火範囲 | 「石切り場が公開されるたび」 | 今ラウンド開始時に新規公開された石切り場のみ | プレイ前の公開では遡及しない |
| A021 の食料 | 「追加で家族増加アクションと食料1を得る」 | 上限5で成長不可なら食料も得ない（改修前の動作を維持） | 独立した利益と解する余地あり → 別PR |

- E155 空想家（他全員が増えるまで家族増加不可）と A092 養父母（新生児を働かせる）は本移植の対象外で、カード効果からの家族増加には制限を掛けていない。
- D160 助産師は仕様JSONが `effects: null` / `needs_resolution` のため実装しない。

## 5. 検証

- `cargo test --lib --locked`: 696 件成功。
- `cargo test --test card_scenarios --locked`: 91 件成功（うち B092 10件、C021 10件、A021 3件）。
- `cargo test --test ch03_afterworker_space_cards --locked`: 45 件成功。
- `cargo test --test m6_verified_pool --locked`: 3 件成功。MCTS ダイジェスト 1 件成功。
- `cargo fmt --all -- --check`: 成功。
- `cargo clippy --all-targets --all-features --locked`: 追加の指摘なし（既存の 1.88 系ツールチェーン由来の指摘のみ。CI は `-D warnings` で緑）。
- Python ゲート: `validate_bga_card_specs.py`（errors: []）、`sync_card_implementation_status.py --check`（0 mismatches）、`card_verification_blockers.py`、`validate_card_catalog.py`、`python3 -m unittest discover -s tests`（360件）すべて成功。
