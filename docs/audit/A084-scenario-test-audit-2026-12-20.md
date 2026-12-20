# A084 Silage scenario-test audit — 2026-12-20

## Scope

Added focused scenario coverage for A084 (穀物飼料 / Silage), preserving the card definition and production logic. The tests exercise the real round-end card dispatcher; the existing `tests/t_da381e3f_non_harvest_round_end.rs` continues to cover the field-grain happy path.

## Coverage added

- **Supply payment and species order:** grain in supply is consumed before grain standing in a field; sheep are selected before boar, and only one species breeds in a round.
- **Field payment and recurrence:** with no supply grain, one planted grain is consumed; the effect can fire again at a later non-harvest round end.
- **Trigger and eligibility boundaries:** harvest-round dispatch does not fire; a full pasture/no available birth leaves grain unpaid; no grain prevents breeding even with eligible animals.
- **Machine-readable contract:** added `A084-priority-and-repeat` to `data/bga-card-tests/A084.json` and synchronized its ID in `data/bga-card-specs/A084.json`.

## Verification

Python contract validation, status consistency, vocabulary tests, JSON parsing and `git diff --check` were run for this change. Rust formatting and tests could not be run in this environment because `cargo`/`rustfmt` are not installed; CI remains the source of truth for Rust compilation and tests.

## Notes

The existing A084 card data and implementation were not modified. The new Rust module is `src/card_events/a084_silage_scenario_tests.rs`, registered from `src/card_events.rs`.
