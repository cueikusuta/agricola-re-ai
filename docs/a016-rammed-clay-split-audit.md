# A016 踏み粘土 — PR #730 切り分け監査（main は本文どおり実装済み）

日付: 2026-12-19
対象: PR #730 `agricola/t_92f9a414-8`（HEAD `ef175fcf9465e82ba87e4e36c8f5af077569f273`）からの
カード **A016 踏み粘土 (Rammed Clay)** の切り分け。

## 結論

- 現在の `main`（`f86ceeae11d457d606e7d9edbd1770a632b17454`）は A016 を印刷本文どおりに実装済みであり、
  本文との食い違いは **0 件**。
- PR #730 の A016 関連差分は、現在の main のテスト済み #550 基盤を削除・退行させる並行実装であり、
  本文準拠の修正ではないため持ち込まない（理由は後述）。
- 本 PR はコード・データを変更せず、この監査記録のみを追加する。
  （実装コードの修正は不要でした。）

## 印刷本文との照合

| 項目 | 印刷本文の軛点（典拠は下記） | `main` の実装 | 判定 |
| --- | --- | --- | --- |
| 種別・印刷点 | 小進歩・0点 | `CardKind::MinorImprovement`・`points: 0` | 一致 |
| コスト・前提 | なし | `cost: []`・`prerequisites: []` | 一致 |
| 発動条件（出したとき） | プレイした直後に粘土1をすぐ得る | `CardEffect::OnPlayGain { good: Good::Clay, amount: 1 }` | 一致 |
| 発動条件2（ずっと） | 柵を建てるとき、木材の代わりに粘土（レンガ）を支払ってよい。柵1本単位・混合可・所有者が選択 | `CardEffect::Passive { rule: PassiveRule::SubstituteCost { scope: CostSubstitutionScope::FenceBuilding, material_from: Good::Wood, material_to: Good::Clay, max_per_action: None } }` → `player.cost_substitutions`（プレイ時に登録、常時・任意・所有者選択可） | 一致。人間決定 #550（柵1本単位・混合可・所有者選択可）を反映。記録は `docs/rule-decisions.md`「A016 踏み粘土：柵の支払いを所有者が選ぶ（#550）」 |
| 対象範囲 | 柵（追加分）の支払いのみ | `CostSubstitutionScope::FenceBuilding` のみに適用。改築本体（木→石等）には掛からない | 一致 |
| 収録状況 | 2〜4人・基本収録・効果欄に記載あり | spec `eligibility` すべて `yes`・`base_2016: yes`・`bga.playable: yes` | 一致 |

## `main` の A016 実装照合（ファイル単位）

- `src/cards/band_a.rs`（`verified_band_a_cards()`）— A016 定義本体（上表）。
  `verified_band_a_cards()` のプール経由でカードセットに含まれ、ゲーム中に出せる
  （`src/cards/mod.rs` のカードセット構築・`src/registry.rs` のプール登録）。
- `src/engine/fencing.rs`（`build_pastures_with_plan` / `_on_space`）— 柵の新規エッジから
  無料分（場隣接の無料柵・外枠無料化・`free_fence_wood`・C088・palisade 補正）を先に差し引いた後に、
  `FenceBuilding` スコープの置換計画を `pay_with_substitution_plan` で適用する。
  無料分を先に反映し、残った支払いを木材・粘土・混合から選べるという人間決定（#550）と一致。
  所有者の明示選択は `Detail::WithCostSubstitution` で計画を渡す経路（`resolve_cost_with_substitution_plan`）で、
  柵ごとの任意割合（全木・全粘土・任意の混合）を指定できる。支払い未指定は従来どおり木優先・不足分を粘土充当
  （`resolve_cost_with_substitutions_auto`。既存棋譜の再演互換）。
- `src/model.rs` — `fence_material_budget()` が `FenceBuilding` 置換分（粘土残量と `max_per_action`）を
  柵建設可能予算に計上する。`resolve_cost_with_substitution_plan` は計画の厳密検証
  （上限超過・ソース=ターゲット・二重置換・一致ルール無し・残量不足を fail-closed で拒否）を行い、
  `enumerate_cost_substitution_plans` が取りうる計画を列挙する。
- `src/evaluation.rs` — `explicit_fence_projection_respects_the_selected_split_and_edge_discounts` テストが
  A016 相当の明示的分割（0 本〜必要数+1）と柵の割引併用をカバーする。
- `src/fence_mixed_payment_ops.rs` — #550 の柵支払い owner-choice 基盤
  （`FencePaymentSplit`・`FencePaymentGranularity::{SingleMaterialOnly, MixedAllowed}`・混合支払い列挙/原子的適用）。
  A016 の owner choice を支える土台。
- `tests/substitute_cost_foundation.rs`（保護対象 `tests/`）— 実エンジンで A016 をプレイして粘土が +1 されること、
  木材 0・粘土 4 で 1 マス牧場（4 柵）を構築できることを検証する E2E。
- `src/engine/explicit_cost_substitution_tests.rs` — `FenceBuilding` スコープの置換計画の単体テスト
  （A016 のテストケースを含む）。
- `data/bga-card-specs/A016.json` — `review.implementation_status: "tested"`。
  `notes` は「無料分を先に適用し、残った支払いを所有者が木/粘土で選べる」ことと、
  「支払い未指定は従来の自動ルールを維持し、所有者の明示選択を強制しない」こと、
  追跡イシュー（#550 / #1647）を記録。`test_case_ids` は `data/bga-card-tests/A016.json` と一致。
- `data/bga-card-tests/A016.json` — プレイ直後の粘土+1／全粘土払い／全木払い／混合払い／無料分先引き／
  不足時は配置不可の 6 ケース。`scripts/build_bga_card_specs.py` の出力とバイト一致（python3 で照合済み）。
- `data/bga-card-base-ledger.csv` — A016 行の `implementation_status` は `tested`。`card_text`（本文）は
  上表の内容と一致し、`goods`（木材|レンガ）・`role`（柵）も一致。
- 検証コマンド（ローカル。cargo は実行禁止のため Rust 系は CI に委ねる）:
  - `python3 scripts/validate_bga_card_specs.py` → `errors: []`
  - `python3 scripts/check_bga_card_status_consistency.py` → `disagreements: 0`, `errors: []`

## PR #730 の A016 関連差分を持ち込まない理由

PR #730 は、#550 基盤（`39e0bb18 feat: add owner-choice & mixed-material fence payment foundation (#550) (#1486)`）
導入前の base（`cc0220f9`、#632 マージ時点）に対し、柵支払いを A016 専用の並行機構
（`PassiveRule::FenceMaterialSubstitution`／`Player::fence_material_substitution`／
`clay_segments` パラメータ／`fence_clay` AI ヘルパ）で実装し直したもの。
`ef175fcf` では次の削除・退行を伴う：

- `src/fence_mixed_payment_ops.rs`（#550 基盤）を削除
- `src/engine/explicit_cost_substitution_tests.rs` を削除
- `tests/substitute_cost_foundation.rs`（A016 を実エンジンで通す E2E）を削除
- `tests/after_fence_build_exchange_vocab.rs` を削除
- `data/bga-card-specs/A016.json` から印刷日本語カード画像と Lookout 2016 改訂版 Appendix p.7 の参照と
  `notes` を削除し、`implementation_status` を `tested` → `implemented` に退行、
  `test_case_ids` を renamed 系へ改名
- `data/bga-card-tests/A016.json` を `clay_segments` 意味へ改名・再構成
  （main の契約は `selected_clay` ベースで `build_bga_card_specs.py` と一致。非互換）

これらは本文準拠の修正ではなく、main のテスト済み実装とその検証資産・出典参照・仕様状態を捨てる退行である。
また #730 の柵支払い機構の刷新は A016 単独ではなく C016／B088／E094 など柵を含む他カードと共有されるため、
1カード=1PR の切り分け単位としても不適。よって本 PR では採用しない。

なお、`tests/e2e/a016-fence-payment.test.cjs` など `tests/` 配下は保護対象のため変更しない。
`src/cards/band_a.rs` の `A028`（職業コストの木材代替）を含む `SubstituteCost` 一般の置き換えも
#730 内で行われており、A016 切り分けの範囲を超える。

## 曖昧さとその取り扱い（典拠）

- 「柵のとき、木材の代わりに粘土（レンガ）を使ってよい」の解釈は、
  **柵1本単位・木材だけ・粘土だけ・任意の混合を所有者が選べる。無料分・割引を先に差し引き、
  残った柵の支払いに適用する。両方を合わせても不足すれば配置も支払いも行わない。
  支払い指定のない既存棋譜は従来どおり再演する。農場の再開発では追加の柵だけが対象で、
  改築本体は含めない。** という人間判断で確定済みであり、
  記録は `docs/rule-decisions.md`「A016 踏み粘土：柵の支払いを所有者が選ぶ（#550）」、
  追跡はイシュー #550 / #1647、語彙経路は `docs/bga-card-effect-vocabulary.md`（#711 で所有者選択の実装経路を追跡）。
- 典拠（本 PR では一次資料をリポジトリに複製しない）: BGA カードページ「踏み粘土」
  （<https://agricola.cloudfree.jp/?p=3409>）、印刷日本語カード画像
  （<https://agricola.cloudfree.jp/wp-content/uploads/A016.jpg>、2026-12-16 に spec で確認済み）、
  Lookout 2016 年改訂版 Appendix p.7（各新規柵は木材1で独立して数える、2026-12-16 に spec で確認済み）、
  および `data/bga-card-specs/A016.json` の参照リスト。
  - 本 PR 本文・本書にはカード原文の全文は転記しない（内容の要約のみ）。
- BGA 実配布・実局の個別挙動は未確認（`docs/rule-decisions.md` にも未確認と記録）。仕様としては
  「本文が認めた代替を所有者が明示選択できる」ことを満たす実装であり、本文との矛盾はない。

## 残っている既知の制限（本文矛盾ではないもの）

- 支払い未指定の場合は木優先・不足分粘土充当の従来どおりの自動ルールとなり、
  木材が足りているのに自発的に全額粘土で払うなどの任意選択は `Detail::WithCostSubstitution`
  経路で所有者が計画を明示したときだけ効く。これは #550 の人間判断（未指定棋譜は従来どおり再演）に
  基づく仕様であり、印刷本文が「使ってよい」とした範囲を満たす。
- Web UI／AI のフェンス詳細選択（明示計画を UI で組める経路）の完成度は #550 / #1647 / #711 で追跡中。
  A016 固有の機構を追加する話ではない（追加すれば #730 が捨てた並行機構を復元することになり非目的）。

## 検証結果まとめ

- Python ゲート 2 本（`validate_bga_card_specs.py` / `check_bga_card_status_consistency.py`）: 変更なし・ともに 0 件のエラー。
- Rust 系ゲートはローカル実行禁止のため、本 PR の GitHub Actions `Rust CI` / `CI required` の結果に依る。
  ドキュメントのみの変更のため `rustfmt`/`clippy`/`nextest` 系ジョブはパスフィルタ上スキップされ、
  `CI required` は成功する構成である（`.github/workflows/ci.yml` の変更検出で `docs/**` のみを除外扱い）。
