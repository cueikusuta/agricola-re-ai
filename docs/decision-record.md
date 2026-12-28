# 意思決定記録（プロジェクト運用）

ユーザーと Captain が下したプロジェクト運用上の決定を日付順に記録する。ゲームルールの解釈は [`docs/rule-decisions.md`](rule-decisions.md)、運用ルールの正本は [`docs/agents/operations-policy.md`](agents/operations-policy.md)、現状のワークフロー記述は [`docs/workflow-current.md`](workflow-current.md) を参照する。ここは決定の履歴であり、規約そのものを変える場合は各正本にも反映する。

## 2026-12-26

- **カード実装の作業単位**: カード実装は1枚単位の Issue で起票してよい（共通の仕組み・語彙を複数カードで要する場合のみバッチ可）。旧「1枚だけのカード実装 Issue を新規に切らない」条項を撤廃した。正本は [`docs/agents/operations-policy.md`](agents/operations-policy.md) §1.3・§2。
- **進捗管理とワークフロー改善の担当**: 進捗管理とワークフロー改善の crew を **4本常時稼働**させる。完了したスレッドは、同一 PR／領域の続きなら再利用し、別系統なら新規 thread にする。完了した進捗管理・ワークフロー系 PR は CI 緑を確認後にマージ可。マージ方法・ラベル整理は Captain に委任する（実装 PR のマージはユーザー確認）。

## 2026-12-28

- **カード実装・受入タスクの打ち切り（現在の姿勢）**: 2026-12-26 の「カード実装を先に完了させる」方針を上書きし、カード実装・受入タスクは打ち切る。以後は **CI 効率化とワークフロー最適化のみ**を進める。進め方は計測→仮説→1レバー変更→再計測とする。進行中だったカード PR（#4151 AGRI-32、B048 AGRI-33 など）は区切りまでとする。カード実装を再開する場合は、別途ユーザーの指示を受ける。
- **ワークフロー変更は承認制**: `.github/workflows/` など CI・ワークフローの実行設定を変更する PR は、ユーザー（Captain 経由）の承認を得てからマージする。CI 効率化のための変更でも同様に扱い、承認前に自動マージ・強制マージしない。
- **報告は日本語**: ユーザー・Captain への報告、進捗連絡、GitHub への記録で用いる言語は日本語にする。
- **常時稼働の維持**: 4本の crew を常時稼働させる方針を継続する。新しい作業が無い場合も稼働チェックを続ける。
- **運用主体は T3 Code**: Hermes Atelier はすでに使用しておらず、現在は T3 Code で運用する。`atelier:*` ラベルは機械的に残っている名称であり、勝手にリネームしない。リネームは提案のみとし、実施には別途承認を得る。
- **カード受入（implemented→tested）の条件**: `implemented`→`tested` の昇格には、Web 本人選択の正準経路の検証を含める。本人選択を伴う効果は、通常の Web 対局で提示・回答され、実エンジンで決済され、受諾／辞退・誤所有者拒否・preview と実決済の一致・保存再演がテストで固定されていることを要する。条件の正本は [`docs/card-acceptance-policy.md`](card-acceptance-policy.md)、裁定の記録は [`docs/rule-decisions.md`](rule-decisions.md) の 2026-12-28 節。

## 参照（既存の関連決定の正本）

- 文書のみの PR の独立レビュー省略: [`docs/agents/reviewer.md`](agents/reviewer.md)
- Persistent 専用の自己レビュー例外・自律着手: `AGENTS.md`、[`docs/agents/operations-policy.md`](agents/operations-policy.md)
- 無料枠の積極利用と有料経路の禁止、T3 Code 運用: `AGENTS.md`、[`docs/agents/operations-policy.md`](agents/operations-policy.md)
