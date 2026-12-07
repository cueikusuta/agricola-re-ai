# After-worker space card implementation audit (A039–A168 batch)

Date: 2026-12-07 (UTC)  
Base: `40513fc362aaf07cf2abb2eacd186ffef59a1b49` (`main`)  
Branch: `arena/1efae2d8-agricola-re-ai`

## Outcome

No card in this batch was implemented. The ten targets were checked against the
current Rust registry/code, the Hermes queue, and every open pull request. Eight
are directly owned by open PRs, A073 is owned by Hermes/open-PR foundation work,
and the remaining card (A128) needs a new cross-player optional construction
effect that the current lane-B vocabulary does not contain.

This PR is therefore documentation-only. It does not change `src/`, `Cargo.*`,
`data/bga-card-tests/`, or any card specification. No placeholder or approximate
implementation was added. Because no card was implemented, the conditional
requirement for a Rust scenario under `tests/card_scenarios/` does not apply; that
directory is absent on this base and was not created merely to hold a dummy test.

## Disposition

| Card | Disposition | Evidence |
|---|---|---|
| A039 | Exclude | Open PRs #395, #785, and #801 modify `data/bga-card-specs/A039.json`; #801 also modifies its test contract. The current engine also has no shared Chapel action space. |
| A046 | Exclude | Open PR #708 implements A046's future-round food placement. PRs #395, #785, and #801 also modify its spec. |
| A073 | Exclude / foundation-owned | Hermes `t_7c5a22bb` owns the unused-space-difference vocabulary and `t_4c960087` owns sow trigger foundations. Open PR #803 assumes and modifies the same granted-Sow path (`AfterWorkerSpaceGrantSow`, `granted_actions`, `FreeAction::Sow`); #809 also reuses that store. None of it exists on this base. |
| A081 | Exclude | Open PR #709 and Hermes `t_d69404da` own card-counter/stacking machinery. Open PR #620 also changes A081's spec notes. |
| A107 | Exclude | Open PR #605 explicitly implements A107's worker-ordinal and pre-use accumulation snapshot behavior. |
| A128 | Defer | No direct card-specific open PR was found, but Hermes `t_e8482843` (other-player passive reactions) and `t_658dce49` (other-player optional interruptions) own the required mechanism. Current Rust has no optional discounted-room effect for another player's Reed Bank use. |
| A146 | Exclude | Open PRs #785 and #801 modify A146's spec; #801 also modifies its test contract. |
| A150 | Exclude | Open PRs #785 and #801 modify A150's spec; #801 also modifies its test contract. |
| A163 | Exclude | Open PR #605 implements its worker-ordinal mechanics. Open PR #599 also corrects A163's spec from Traveling Players to Resource Market and fixes the first two reward goods. |
| A168 | Exclude | Open PR #599 directly modifies A168's spec, including the animal key correction. The user's standing instruction also excludes the livestock/accommodation batch covered by #599/#780. |

Historical PRs #722 (A073) and #598 (A107/A146/A163) were read only as reference.
Their code is not present on this base and was not copied.

## Printed-source cross-check

The ledger on this base has no `card_text` column, so the requested ledger-text
comparison cannot be performed literally. The ten spec JSON files and the ten
existing test-contract JSON files were read. Printed behavior was then checked
against the third-party BGA pages already cited by those specs. The summaries
below are paraphrases, not reproduced card text.

| Card | BGA page | Current-material finding |
|---|---|---|
| A039 | <https://agricola.cloudfree.jp/?p=3386> | The card creates a shared action space. Its user receives the bonus points; only another user pays the owner grain. The current JSON omits the two-occupation prerequisite and assigns the points to the owner. |
| A046 | <https://agricola.cloudfree.jp/?p=3379> | Each Sheep Market use schedules food on the next two round spaces. The current JSON omits the exactly-one-pasture prerequisite. |
| A073 | <https://agricola.cloudfree.jp/?p=3352> | One action that converts at least two unused farm spaces grants one extra Sow action. The current JSON matches this summary. Historical #722 adds a `can_sow` gate that is not stated in the printed summary; that gate must not be copied without a rule decision. |
| A081 | <https://agricola.cloudfree.jp/?p=3344> | Relevant accumulation-space uses stack goods on the card; the stack returns to supply at the starts of rounds 7, 11, and 14. The current JSON matches, but the stacking store is absent. |
| A107 | <https://agricola.cloudfree.jp/?p=3318> | The first/second/third worker checks a pre-use pile of exactly 5/4/3 building resources and then gains food. The current JSON matches; the engine snapshot/ordinal support is absent. |
| A128 | <https://agricola.cloudfree.jp/?p=3297> | Another player's Reed Bank use lets the owner optionally build one room, with a clay-house or stone-house discount only. The current JSON matches, but the effect, decision, and discount path are absent. |
| A146 | <https://agricola.cloudfree.jp/?p=3279> | Taking exactly 2/3/4/5 food from the relevant food-accumulation spaces grants stone/reed/clay/wood. The current JSON names only Fishing, while the printed summary covers the food-accumulation category. |
| A150 | <https://agricola.cloudfree.jp/?p=3275> | Another player's use of the printed space offers the owner one of fence, stable, or room construction. The current JSON instead says Farmland and offers Cultivation/Fencing/Build Stables. |
| A163 | <https://agricola.cloudfree.jp/?p=3262> | Resource Market use with the first through fifth worker grants wood/clay/reed/stone/stone. The current JSON instead says Traveling Players and starts with clay/wood. |
| A168 | <https://agricola.cloudfree.jp/?p=3257> | After a Lessons use, the owner may buy one sheep/boar/cow for 0/1/2 food. The current JSON broadly matches, but its animal table uses `pig` in one map and `wild_boar` in another. |

Open PR #801 independently confirms the A039/A046/A146/A150 corrections, and open
PR #599 independently confirms the A163/A168 corrections. Those changes were not
duplicated here.

## Current Rust vocabulary audit

The following searches were run against `src/` and `tests/`:

- Exact target IDs and Japanese names: no Rust implementation found for any of
  the ten cards.
- `AfterWorkerSpaceGrantSow`, `granted_actions`, and `PendingGrant`: absent.
- `build_room_with_discount` / a typed discounted-room after-worker effect:
  absent.
- A Lessons-triggered animal purchase/payment decision: absent.

Relevant current-code facts:

- `src/cards/mod.rs` has after-worker gain, stable, plow, family-growth,
  improvement-action, and bake-bread effects, but none of the three missing
  mechanisms above.
- `src/card_events.rs` has an any-player dispatcher, but it only handles the
  existing any-player gain variants. Its pending argument is unused, so it cannot
  safely host A128's owner decision.
- `src/pending.rs` has `ChooseAnimalPlacement`, but it has no food price and no
  choice of species; it cannot represent A168 without a new vocabulary.
- `src/engine.rs` has ordinary `build_room`, but no discounted-room parameter or
  card-granted Sow free action on this base.
- `src/model.rs` has `Space::ReedBank`, but no Chapel/shared-card action space and
  no granted-action store. Its `LOG_VERSION=5` hash contract also makes ad-hoc
  persistent bookkeeping unsafe.

These are foundation changes, not lane-B card definitions. Per
`docs/agents/card-worker.md` and `docs/agents/operations-policy.md`, they were not
added to this PR.

## Findings by severity

### P0

No P0 regression was introduced. The patch changes one Markdown file only.
Counterexample search scope/method: `git diff --name-only` and `git diff --check`
were run; the changed-path set was checked for Rust, Cargo, specification, and
`data/bga-card-tests/` files, and none were present. Therefore this patch cannot
alter runtime behavior. This is a statement about the patch, not a claim that the
unimplemented cards are rule-complete.

### P1

1. **All ten targets are blocked from a lane-B implementation.** Eight have
   direct open-PR ownership (including A168, which #599 modifies and which belongs
   to the excluded livestock/accommodation batch), A073 is Hermes/open-PR
   foundation-owned, and A128 is Hermes-mechanism-owned and vocabulary-blocked.
2. **Current specs contradict printed summaries for A039, A046, A146, A150,
   A163, and A168.** The contradictions change prerequisites, recipients,
   triggers, choices, or reward tables. Implementing the current JSON would be
   wrong; the open correction PRs were left untouched.
3. **A073's historical implementation is not a safe source to copy.** It relies
   on a granted-action store absent from this base and adds a sow-legality gate
   not present in the printed summary.

### P2

1. **Ledger evidence gap:** `data/bga-card-base-ledger.csv` has no `card_text`
   column on this base. The audit used the spec citations and BGA pages instead.
2. **Local Rust toolchain unavailable:** `cargo` and `rustc` are not installed.
   Installing them failed because the sandbox cannot reach the Debian or Rust
   distribution hosts. No Rust build/test result is claimed locally.
3. **Remaining rule questions for future foundation work:** whether A073 stores
   a Sow grant when sowing is not currently legal; how A128's clay/stone discount
   stacks with other room-cost modifiers; and whether A168's Lessons condition
   includes ExtraLessons. No answer was guessed here.

### P3

1. BGA pages are third-party sources. No official PDF, card image, or verbatim
   card text was added to the repository.
2. No implementation-status field was changed. Ledger status was not used to
   decide implementation state.
3. `tests/card_scenarios/` is absent on this base. It was not populated because
   there is no implemented card to test.

## Overlap and counterexample search scope

- Hermes: downloaded `status.json` at `updated_at = 2026-12-08 04:15:03 JST`;
  scanned all 102 card entries for exact target IDs, Japanese names, and the
  relevant mechanism titles. No exact target ID was queued, but the mechanism
  ownership listed above is explicit.
- Open PRs: listed 200 open PRs with titles, bodies, and changed paths; searched
  exact target IDs and Japanese names, then inspected the matching PR files and
  diffs. Direct file overlaps include #395, #599, #605, #708, #709, #785, #801,
  and #620. Mechanism overlap for A073 includes #803 and #809.
- Rust: searched all `src/` and `tests/` Rust files for the ten IDs and for the
  required effect/store/decision symbols. No target implementation exists on
  the base.
- Data gates: the three Python gates validate the full 840-card ledger/catalog
  and the spec set, not only these ten rows.

## Local validation

Passed:

- `python3 scripts/validate_bga_card_specs.py` — `errors: []`
- `python3 scripts/card_verification_blockers.py` — `problems: []`
- `python3 scripts/validate_card_catalog.py` — `errors: []`
- `git diff --check`

Not run / unavailable:

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features --locked -- -D warnings`
- targeted Rust tests

No targeted Rust test exists because no Rust card implementation or scenario was
added. GitHub Actions results for the PR HEAD are recorded in the PR body.
