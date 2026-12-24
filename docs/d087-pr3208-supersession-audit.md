# D087 建築士 — PR #3208 置換・競合解消の監査

日付: 2026-12-24

- 置換対象: [PR #3208](https://github.com/cueikusuta/agricola-re-ai/pull/3208)（#3200 の置換、Issue #3124）。
- 比較対象の旧 HEAD: `3d4159093f46f2b66ddf23add69e752a2322299d`。
- 確認した最新 main: `9eee38646092819dce06049696f660949b7d3a30`。
- 両者の merge base: `2bf64a29f2c24935f7ad6ff255306d1f3a24cf31`。
- 作業ブランチ: `arena/f76b6bf9-agricola-re-ai`。旧 PR ブランチへの切替・push は行わない。

## 結論と移植範囲

D087 の実装は [PR #3192](https://github.com/cueikusuta/agricola-re-ai/pull/3192)
（`a7b5617b46c9e2b926f9636a839533d6f3534682`）で main に統合済み。
旧 PR #3208 の固有コミットは生成レポートの再生成2件だけであり、**merge base に対する実質差分は CRLF → LF の正規化のみ**である。
最新 main は既に LF で、後続のカード変更も反映している。

そのため旧レポートをコピーしたり、D087 を再実装・再登録したりせず、
最新 main 上で `python scripts/card_impl_diff.py` を実行した。
生成レポート2ファイルは実行前後でバイト単位に変更なし。
置換 PR の変更は本監査文書だけとし、競合していた旧生成物を持ち込まない。
初回 CI 後に main へ統合された D076（PR #3209）も同じ作業ブランチへ取り込み、
上記の比較対象・件数を更新して、更新後 HEAD で検証し直した。

## 競合と既存コメントの照合

`python scripts/ai_tasks.py review 3208 --commits <main SHA> <旧 HEAD SHA>` は、
競合パスとして次の2ファイルだけを報告した。GitHub のレビュー・未解決レビュースレッドは0件で、
既存の issue コメントが指摘した「D087 統合済み」「古い生成物の巻き戻しを避ける」を差分から再確認した。

| パス | merge base | #3208 HEAD | 最新 main | 採用結果 |
| --- | --- | --- | --- | --- |
| `docs/card-implementation-diff.json` | CRLF 38,841行 | LF 38,841行 | LF 39,172行 | 最新 main の再生成結果を維持 |
| `docs/card-implementation-diff.md` | CRLF 822行 | LF 822行 | LF 828行 | 最新 main の再生成結果を維持 |

`git diff --ignore-space-at-eol <merge base> <旧 HEAD>` の出力は空。
さらに両ファイルについて、merge base のバイト列の `\r\n` を `\n` に置換した結果が
旧 HEAD のバイト列と完全一致することを Python で確認した（空白一般を無視した判定だけには依存しない）。

| レポート内の件数 | #3208 HEAD | 最新 main |
| --- | ---: | ---: |
| `code_cards` | 659 | 664 |
| `code_definitions` | 661 | 666 |
| `default_registry_cards` | 648 | 652 |

最新 main のレポートには旧 HEAD にない `A039` / `A060` / `D048` / `D060` / `D076` の行がある。
旧生成物の採用はこれらを消すため行わない。D087 のレポート行自体は旧 HEAD と最新 main で同一で、
`implemented: true`、`definitions: 1`、参照先 `src/cards/per_card/d087.rs` を確認した。
これは登録・静的解析の記録であり、公式照合済みへの昇格を意味しない。

## D087 の同一性と既存テスト

次の3ファイルは旧 HEAD と最新 main で**バイト単位に一致**する。

- `src/cards/per_card/d087.rs`
- `data/bga-card-specs/D087.json`
- `data/bga-card-tests/D087.json`

既存定義は `AnytimeFrequency::OncePerGame`、
`BuildRoomWithoutPerson { minimum_rooms: 5, stone_only: false }`、
`triggers_downstream: false` を使用する。実装や共有エンジンの変更はない。

同じ `d087.rs` 内には以下の6つの単体テストが存在する。
本作業では Rust テストをローカル実行しておらず、以下はテストの存在・内容の静的確認である。

| 既存テスト | 確認対象 |
| --- | --- |
| `d087_definition_matches_the_printed_spec_and_is_registered` | 定義と仕様、登録の一意性、契約ケースID |
| `d087_plays_for_no_cost_and_stays_in_the_played_area` | プレイ時の費用と配置先 |
| `d087_grants_the_free_room_once_from_five_wood_rooms_in_the_before_work_window` | 5部屋で無料1部屋、ゲーム中1回の制限 |
| `d087_grants_the_free_room_from_six_clay_rooms_in_the_after_work_window` | 6部屋でも有効、粘土の家・労働後 |
| `d087_is_blocked_below_five_rooms_on_illegal_sites_or_off_turn` | 4部屋・不正な建設位置・他者手番の拒否 |
| `d087_free_room_is_not_a_build_rooms_action` | 置人・Build Rooms の保留決定・同アクション連動効果を発生させない |

仕様 JSON の5ケース（4部屋／5部屋／6部屋／使用済み／Build Rooms 非該当）も維持している。

## 典拠・曖昧なルール・対象外

- 既存の仕様記録: `data/bga-card-specs/D087.json` と
  `docs/rule-decisions.md` の「2026-12-14 Lane-C Batch C2-3」内 D087 節。
  Issue #3124 は台帳 `data/bga-card-base-ledger.csv` の D087 `card_text` を指定している。
  カード原文は本書に転載しない。
- 仕様が挙げる BGA wiki と Unofficial Compendium v4.1 は二次資料、
  BGA bug #77890 の開発者修正は BGA 実装の裁定資料であり、Lookout の公式正誤表とは区別する。
  本作業では印刷カード・Lookout 公式ルール原本を新たに直接確認しておらず、公式確認済みとは扱わない。
- 「いつでも」の既存実装は自ターンの労働前／労働後。他者手番・収穫への割り込みへ拡張しない。
  仕様の `needs_resolution`、`unresolved_fields`、`implementation_status: not_started` は変更せず、
  既存記録と実装のずれを本監査だけで解決済み・`bga_checked` としない。
- Rust、他カード、台帳、仕様 JSON、レジストリ、`.github/workflows/`、`Cargo.toml`、`tests/` は変更しない。
  旧 PR のマージ・クローズは行わず、置換関係と CI 結果を記録して Atelier の処理へ引き継ぐ。

## ローカル検証

すべて非 Rust の検証のみを実行した。Cargo / rustc は実行していない。

| 検証 | 結果 |
| --- | --- |
| `python scripts/card_impl_diff.py` | 再生成前後で生成レポートの変更なし |
| `python scripts/card_impl_diff.py --check-reports` | exit 0 |
| `python scripts/validate_card_catalog.py` | exit 0、`errors: []` |
| `python scripts/validate_bga_card_specs.py` | exit 0、`errors: []`、状態不一致0 |
| `python scripts/card_verification_blockers.py` | exit 0、`problems: []`、`register_holds: true` |
| `python scripts/run_script_tests.py` | 505 tests、OK |
| 生成 JSON・D087 仕様・D087 テスト契約の JSON 構文検査 | すべて成功 |
| 旧差分の改行正規化・D087 の同一性の Python アサーション | すべて成功 |

最終的な検証対象 HEAD・GitHub Actions のチェック名・結論・run URL は置換 PR 本文に記録する。
文書のみの変更なので Rust ジョブは既存の変更パス判定に従ってスキップされる。
`Script test suites` はこの監査文書のパスでは自動起動しないため、
同じセッションブランチの HEAD に対して既存の `workflow_dispatch` で追加実行し、
自動起動する `Pipeline Gates` / `CI required` とともに確認する。
