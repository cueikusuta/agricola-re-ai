# #1613 replacement: safety fixes and remaining implementation

## Scope and status

This is an **incomplete, draft replacement**, not completion of #799 or of the
four playable cards. Supersedes #1613 as a remediation work item. The session
branch starts at current `origin/main` (`d7443362`); the original PR head examined
was `3ec49c45`. Its unsafe registrations, empty event handlers and duplicate
manual `Game` APIs are deliberately **not transplanted**. Existing operation
primitives in `src/space_transfer_group_de_ops.rs` remain the single foundation.
No change is made to the verified pool, replay format, policy or content hash.

The original PR's tests call manual APIs and are not evidence of gameplay
integration. They are not imported into protected `tests/`. New source-local
unit regressions instead cover the supported primitives and explicitly assert
that these unfinished cards do not enter the 2/3/4-player verified pools.

## Review disposition

| Finding | Safe disposition in this replacement | Still required for feature completion |
| --- | --- | --- |
| Four effects unreachable / false conditions / no-op resolution | Do not introduce the four CardEffect variants or register their cards | Implement real action/event paths, explicit accept/decline, AI defaults, save/resume and normal-flow tests |
| D138 forced and available in 2-player games | Keep D138 out of every verified pool; test this boundary | Enforce 3+ players; restrict to Sheep/Pig/Cattle Market with exactly one animal; optional replacement, not an additional normal take |
| D138 matching animal | Retain canonical helper returning `LeaveBehindAnimalGrant`, including matching species; test no bonus on empty/mixed piles and atomic overflow rejection | Apply matching common-supply animal through normal placement/acquisition hooks |
| E166 supply fallback | No duplicate API accepting player supply; canonical operation only transfers food already on the used space | Couple pre-use snapshot, optional decision, N-1 collection and cattle placement atomically |
| E015 arbitrary timing | No manual Game API introduced | Offer only after the owner's wood accumulation action; pay stone and execute canonical fencing atomically, including fencing hooks |
| E152 bypasses play dispatcher / unlimited timing | No manual Game API introduced | Offer at round start once; direct minor play with normal payment/prerequisites, CardPlayed/on_play/post_play; do not trigger literal minor-action replacements |
| State/spec mismatch | Preserve `not_started`; update stale claims that TravelingPlayers and basic transfer primitives do not exist | Promote only after gameplay integration and normal-flow tests succeed |
| Whole-file newline churn / generated audit churn | No engine or generated audit file changes | Keep later implementation diffs localized |

Additional defensive fixes in the canonical helpers reject destination overflow
before any payment/move, and reject either D138 bonus overflow before granting
anything. These are atomicity checks, not a substitute for gameplay integration.

## Evidence and source limitations

Rule descriptions derive from the existing four specification JSON files and
#1613's independent review records, not from newly inspected official material.
The existing JSON references identify the BGA wiki and bug reports, and the
**unofficial** Compendium v4.1 (D138 p.41, E166 p.44). They are secondary evidence;
this replacement does not claim a fresh primary-source verification or upgrade
`review.status` for unresolved cards. See the individual JSON `bga.references`
and `review.unresolved_fields` for previously checked sources and remaining
engine/decision-channel gaps. E015 retains its existing `bga_checked` rules
status but remains `not_started` as an engine implementation.

## Original CI investigation

Run: https://github.com/cueikusuta/agricola-re-ai/actions/runs/50333591520

- `rustfmt`, `clippy`, and `cargo test`: success on original head `3ec49c45`.
- `M1/M2/M7 seeded performance`: failure in step
  `Run M1/M2/M7 seeded benchmarks and M10 pool report in parallel`; shared release
  benchmark binary build succeeded. Annotations only expose exit code 1 and
  cache/deprecation messages, not the benchmark error itself.
- `CI required`: failure, downstream of the performance failure.
- `gh run view 50333591520 --log-failed` could not retrieve the log body:
  GitHub's results-receiver log download returned EOF in this sandbox. Thus the
  underlying original performance failure is **not diagnosed or claimed fixed**.

## Validation protocol

Rust tooling is neither installed nor executed locally in this session. Rust
validation is exclusively the existing `Rust CI` on GitHub-hosted ubuntu-24.04.
No workflows, Cargo.toml or tests/ files are modified, and no new Actions artifact
is introduced. Record the replacement's exact-head check results and run URL in
the PR. CI success validates this limited safety patch, not the missing features.

The queue summary helper was attempted per AGENTS.md, but the installed `gh`
rejects its `api --slurp` flag. PR #1613, its comments, changed files, check runs,
job steps and annotations were inspected directly through `gh pr view`/`gh api`.
