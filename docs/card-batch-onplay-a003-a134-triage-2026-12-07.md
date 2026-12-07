# A-band on-play 9-card batch: pre-implementation triage (2026-12-07)

## Outcome

This is a triage record, not an implementation. No target card, engine vocabulary, scenario-test harness, ledger row, or spec JSON was changed. Under the task's explicit overlap and no-new-base rules, there is no safe card implementation to land on the current `main` snapshot: eight targets overlap open card work, and the remaining target (A047) needs future-round placement state that is absent from `main`. The requested printed-text source column is also absent from the current ledger.

The branch was clean at start and is based on `40513fc362aaf07cf2abb2eacd186ffef59a1b49`.

## P1 — current ledger has no `card_text` column; three prereq records disagree

I read the nine spec JSON files and each matching row in `data/bga-card-base-ledger.csv`. The current `HEAD` header has 32 columns and ends with `eligibility_source_url`; there is no `card_text` field, and the matching rows have no printed-text content in `notes`. The listed BGA URLs are references in the JSON/ledger, not a locally stored card-text source. The BGA pages were not independently fetched in this environment, so I did not use an unverified paraphrase to resolve a disagreement.

Three concrete discrepancies already affect play legality:

- A022: the ledger `prerequisite` field records a fence-in-supply condition; the spec's `play.prerequisites` is empty.
- A044: the ledger records an exact occupation-count condition; the spec's `play.prerequisites` is empty.
- A069: the ledger records an occupation-count condition; the spec's `play.prerequisites` is empty.

Open PRs #801 and #395 edit the A022/A069 specs; #777 and #395 edit A044. These cards are excluded rather than implemented from a possibly stale spec. Needed before retry: land/reconcile the printed-text source on `main`, then confirm each condition against BGA and regenerate/repair the spec as appropriate.

## P1 — card-level overlap with open PRs

All 137 open PR titles and bodies were searched for the target IDs; changed paths were then inspected for the matching PRs. These are direct overlaps, so they are excluded until the corresponding work resolves:

| Card(s) | Open work found | Result |
|---|---|---|
| A003, A006, A007 | [#389](https://github.com/cueikusuta/agricola-re-ai/pull/389) covers these on-play cards; [#771](https://github.com/cueikusuta/agricola-re-ai/pull/771) and [#684](https://github.com/cueikusuta/agricola-re-ai/pull/684) change their status records. | Do not port or duplicate. #389 is still open and its implementation uses the older `src/cards.rs` path; the current `src/cards/band_a.rs` contains no definitions for these IDs. Re-evaluate against current `main` after the PRs close or merge. |
| A016 | [#551](https://github.com/cueikusuta/agricola-re-ai/pull/551), [#563](https://github.com/cueikusuta/agricola-re-ai/pull/563), and [#566](https://github.com/cueikusuta/agricola-re-ai/pull/566) are open and touch A016's rule/spec decision. | Do not edit the card or spec while those PRs are open. Closed [#494](https://github.com/cueikusuta/agricola-re-ai/pull/494) was read as requested; its recorded human decision permits the owner to choose wood, clay, or a mixture when paying fence costs. Current `main` has no matching passive rule/payment-selection input, so this also needs a separate engine change before an exact card implementation. |
| A022, A069 | [#801](https://github.com/cueikusuta/agricola-re-ai/pull/801) and [#395](https://github.com/cueikusuta/agricola-re-ai/pull/395) change their specs. | Excluded, in addition to the source discrepancy above. |
| A044 | [#777](https://github.com/cueikusuta/agricola-re-ai/pull/777) changes A044's code, spec, and tests; [#395](https://github.com/cueikusuta/agricola-re-ai/pull/395) also changes its spec. | Excluded, in addition to the source discrepancy above. |
| A134 | [#615](https://github.com/cueikusuta/agricola-re-ai/pull/615) changes the ledger row and proposes printed-text data for A134. | Excluded while that card's ledger work is open. Its body also claims A134 is already in `src/cards/band_a.rs` with `ScoreBonusRule::FullPastures`; verification against this branch contradicts that claim: `git grep -w A134 HEAD -- src` finds no definition, the current `ScoreBonusRule` has no `FullPastures` variant, and `tests/a134_full_pastures.rs` is absent. This is recorded as a code-vs-status/source mismatch, not treated as proof of an implementation. |

The target set does not include any of the card IDs explicitly barred in the task's lists for open PRs #599/#780, #778, or #792.

## P1 — required effects need missing engine vocabulary

The inspection used the current code, not `implementation_status`:

- **A003** needs the three-card random occupation selection/free-play behavior; **A006** needs gains mapped to several different owned improvement types; **A007** needs separate counts for grain and vegetable fields. The current A-band registry has no definitions for these cards. The open #389 is a direct overlap in any case.
- **A016** needs the owner-selected wood/clay split in fence-cost validation and payment, in addition to the passive card rule. Neither the passive rule nor the payment input is present on this `main`.
- **A022** needs a marker tied to the current round and the fence supply, then a one-round extra-person grant. Current `main` has no such card state / round-start grant path.
- **A044 / A047 / A069** need on-play future-round-space deliveries (three food rounds; a fence-count-dependent food schedule; and vegetable at specified offsets, respectively). Current `main` has no generic on-play future-round schedule. `StartRoundPlaceFoodOnNextRoundSpaces` exists as a type, but its handler is a dormant no-op; the round-start comment for `StartRoundGainIfGoodsOnRoundSpaces` explicitly notes that future spaces cannot yet receive goods from effects.
- **A134**'s requested on-play wood/clay gain can be expressed with existing `OnPlayGain`, but the full card also has end-game points per capacity-filled pasture. No equivalent current `ScoreBonusRule` exists. Because #615 is open on A134 and the user requested this batch be card-safe, no partial A134 definition was added.

Per the task, these base mechanics were not implemented here. Each requires a separate vocabulary/engine design and tests before its dependent card can be represented without approximation.

## P2 — requested scenario-test directory is not on current `main`

`tests/card_scenarios/` and a `tests/card_scenarios.rs` integration-test root are absent from this checkout. An open, unrelated PR #832 uses a `tests/card_scenarios/band_e.rs` path, but that directory is not available on this branch. No test harness or scenario files were added to avoid colliding with ongoing work or introducing an unrequested shared test framework. Needed before the requested per-card tests: establish/merge the scenario-test root on `main`, then add card-specific Rust scenarios (no `data/bga-card-tests/` JSON files).

## Hermes and explicit exclusion preflight

`status.json` was retrieved through the GitHub API and searched across all 102 top-level card entries and 16 compose records for the nine exact target IDs. None appears in an active compose record. A022 and A134 occur only as contract-test file paths in two records whose status is `merged`; they are not active queue work. No target ID falls in the task's specified 61-card groups. The explicitly prohibited card lists for #599/#780, #778, and #792 were also checked against the requested IDs; there is no intersection.

## Re-entry steps

1. Let the open PRs listed above resolve; re-check current `main` and changed paths before claiming any card.
2. Make the requested printed-text field available on `main`, and reconcile A022/A044/A069 prerequisites against BGA before coding.
3. Establish the `tests/card_scenarios/` test root on `main` without colliding with #832.
4. Design and land the minimum shared engine vocabulary for fence-payment selection, future-round placement/markers, and full-pasture scoring in separate base work; do not approximate these effects in card definitions.
5. Re-run the registry/code audit, then implement only cards still unclaimed and fully expressible, with scenario tests per card.

## Validation

- `git diff --check`: pass for this report.
- Rust build/tests and Python card gates: not run; this PR changes documentation only and intentionally changes no executable source, specs, ledger, or test files.
- `target/` was not created or included.
