# A/B band implemented-card audit against printed card text

Status: audit report only (no card code or spec changed in this PR).
Base: `main` @ a7f0c7b. Branch: `arena/872f8415-agricola-re-ai`.

## Scope and method

- Universe: the A/B rows of `data/bga-card-base-ledger.csv` with
  `implementation_status` in {implemented, tested, in_progress}
  (about 123 cards; the ledger holds 336 A/B rows).
- Printed text: the ledger `card_text` column (BGA-Wiki Japanese text,
  with `source_url`), allowed by AGENTS.md. Direct fetch was done for A001
  (agricola.cloudfree.jp ?p=3424). The other rows were compared through the
  ledger text, not through a fresh fetch.
- Implementation: `src/cards/band_a.rs`, `src/cards/band_b.rs`,
  `src/cards/after_worker_space.rs`, `src/cards/presets.rs`,
  `src/card_pool.rs`, `src/cards/mod.rs`.
- Specs: `data/bga-card-specs/<ID>.json` (`play.prerequisites`,
  `play.cost`, `post_play.destination`, effects).
- **Coverage is partial.** The table below covers the 11 cards that were
  checked end to end (ledger text, spec, and code). The remaining A/B cards
  in the universe are not yet audited, and this report does not claim them
  clean.

## Findings (checked cards)

Categories: (1) implementation differs from printed card; (2) spec JSON
differs from printed card while the implementation is correct; (3) not
determinable from printed text alone.

| Card | Printed text (ledger) | Spec | Code | Category | Action in this PR |
|---|---|---|---|---|---|
| A001 雨除け | 1農場スペースだけの牧場があれば厩1軒をコストなしで建設。左隣の手札へ。 | post `left_neighbor_hand` (correct) | `PostPlayDestination::PlayedArea` (band/presets A001 at presets.rs ~2581); comment says the pass-left "awaits its own chapter" | (1) | none; planned fix below |
| A002 移動耕作 | 畑を1つ耕す。左隣の手札へ。 | post `left_neighbor_hand` (correct) | `PlayedArea` (band_a.rs ~487); comment says the engine has no left-hand counterpart | (1) | none; planned fix below |
| A005 粘土積み場 | 手元のレンガ2つにつき、レンガ1を得る。左隣の手札へ。 Cost food:1. | post `left_neighbor_hand`; `cost`/`prerequisites`/`printed_points` are null (incomplete) | `OnPlayGainPerStored(clay, /2)`, cost food 1, `PlayedArea` (presets.rs ~690) | (1) for destination; (2) for null fields | none; planned fix below |
| A018 車輪鋤 | 職業2 prerequisite. Once per game, first person on Farmland/Cultivation plows 2. | prerequisites `[]` | no prerequisite (after_worker_space.rs) | (1) and (2) | none |
| A044 池の小屋 | ちょうど職業2 (exactly 2 occupations). | prerequisites `[]` (spec note calls it a gap) | no prerequisite (band_a.rs ~632) | (1) and (2) | none |
| A052 手投げ斧 | ラウンド7またはその後に出す. | prerequisites `[]` | no prerequisite (band_a.rs ~556) | (1) and (2) | none |
| A024 脱穀板 | 職業2 prerequisite | prerequisite `occupation_count` n=2 (correct) | `MinimumOccupations(2)` (after_worker_space.rs ~84) | matches | none |
| B037 Grange | 畑タイル6と全種類の家畜 prerequisite. Printed 3 points, food 1 on play. | prerequisites `field_count` 6 + `all_animal_types` (correct) | no prerequisite (band_b.rs ~206); points 3 and food 1 match | (1) | none; (3) for enforcement scope, see below |
| B050 Butter Churn | 職業3以下 | `at_most_occupations` 3 | `MaximumOccupations(3)` (presets.rs ~1141) | matches | none |
| B051 Digging Spade | ラウンド7またはその後に出す; clay pit trigger; food per boar | `round_in` 7–14 | `MinimumRound(7)` + `AfterWorkerGainPerAnimal` (band_b.rs ~881) | matches | none |
| B061 Three-Field Rotation | 職業3 prerequisite | `at_least_occupations` 3 (correct) | no prerequisite (presets.rs ~1176) | (1) | none |

Scope notes for category (3) (listed, not fixed):
- B037: enforcing `field_count` 6 plus `all_animal_types` needs a
  `CardRequirement` variant that does not exist yet (`CardRequirement` has
  no field-tile or all-animal-type variant). The printed text is clear,
  so this is a missing-feature gap, not an ambiguity.
- A037 大枠のこぎり: ledger cost wood 1 and printed effect (1 point and grain
  per renovation) have no code effect. Printed text is clear; the code is
  incomplete (category 1). Not yet verified against the spec in this report.
- A036, A063, A143, A020, B033, B036: code observations recorded in the
  ledger notes; not yet compared to printed text, so not classified.

## Premise corrections

- The code comments on A001 and A002 say the engine has no left-neighbour
  hand path. This is false. `PostPlayDestination::LeftNeighborHand` exists
  and `card_passes_left` (src/card_zones.rs) honours it. Both
  cards therefore have a fixable implementation gap.

## Planned fixes (not applied in this PR)

Deferred because the sandbox has no Rust toolchain, so clippy, targeted
`cargo test --lib`, and the pinned content-hash re-measurement cannot be
run locally:

1. A001, A002: set `post_play` to `LeftNeighborHand`. Update the chapter-5
   and band_a tests that assert the card stays in `played_cards`.
2. A005: set `post_play` to `LeftNeighborHand`. This changes the 2-player
   preset content hash (src/cards/mod.rs ~4771), so the hash must be
   re-measured together with the change.
3. A018, A044, A052: add `Prerequisite` effects (`MinimumOccupations(2)`,
   `MinimumOccupations(2)`+`MaximumOccupations(2)`, `MinimumRound(7)`), and
   fill the spec prerequisites to match.
4. B061: add `Prerequisite { MinimumOccupations(3) }`. This is in the
   pinned preset, so the hash must be re-measured.
5. B037: add the field and animal-type requirement once the variant exists.
6. A005 spec: fill `cost` (food 1), `prerequisites` (none), and
   `printed_points` (0).

## Build and test status

- `cargo fmt --check`, clippy, and `cargo test --lib`: **not run**.
  `cargo` is not installed in the sandbox, and static.rust-lang.org and
  index.crates.io are unreachable.
- `python3 scripts/validate_bga_card_specs.py`: passed (errors: []).
- `python3 -m unittest discover -s tests -p test_bga_card_specs_builder.py`:
  passed (3 tests, OK).
- Actions: the PR CI run results are recorded in the PR body.

## Follow-up implementation (PR: audit fixes for A018 / A044 / A052)

This PR implements item 3 of the planned-fix list above and leaves the
rest deferred with their reasons. The audit's category-1/category-2 reading
of A018, A044 and A052 is confirmed in code, in the spec JSON, and in the
ledger `card_text` column.

### Fixed (P1)

| Card | Printed text (ledger) | Before | After | Evidence |
|---|---|---|---|---|
| A018 車輪鋤 | 職業2 prerequisite; once, first person on Farmland/Cultivation plows 2 | no `Prerequisite` effect, so a seat with 0 or 1 occupation could play it | `Prerequisite { MinimumOccupations(2) }` + the existing plow effect | ledger `prerequisite` = 職業2; spec `play.prerequisites` was `[]` |
| A044 池の小屋 | ちょうど職業2 (exactly 2 occupations) | no `Prerequisite` effect; both the lower and the upper bound were unenforced | `MinimumOccupations(2)` **and** `MaximumOccupations(2)` | ledger `prerequisite` = ちょうど職業2; a minimum-only fix would still admit 3+ |
| A052 手投げ斧 | ラウンド7またはその後に出す (play in round 7 or later) | no `Prerequisite` effect, so it was playable from round 1 | `Prerequisite { MinimumRound(7) }` | ledger `prerequisite` = ラウンド7またはその後に出す; B051 carries the same printed condition as `MinimumRound(7)` |

The three spec JSONs were regenerated from `scripts/build_bga_card_specs.py`
(`PREREQ` gains A018 / A044 / A052 entries) rather than hand-edited, because
those cards are builder-managed and `test_bga_card_specs_builder.py` compares
the committed JSON against builder output byte for byte. The three
`data/bga-card-tests/{A018,A044,A052}.json` contracts are retired by the
documented `rust_scenario_migrated_cards()` rule, now that
`tests/card_scenarios/band_a.rs` holds `a018_*` / `a044_*` / `a052_*`
scenario tests.

### Checked and still correct (no change)

- A063 オランダ式風車: the ledger text gates the bake bonus on the round
  after a harvest. `dispatch_after_harvest_bake` (src/card_events.rs:8445)
  already returns early unless `round >= 2` and `round - 1` is in
  `HARVEST_ROUNDS`, so the handler's unconditional food add is reached only
  inside that window. The legacy-equivalence test
  `equivalence_bake_bonus_round_gate_matches_legacy` pins the same gate.
  The earlier note that "the handler has no gate" was a reading of the
  handler in isolation and does not hold at the dispatcher boundary.
- A143 石切り: `MinimumPlayers(3)` matches the ledger's 3+/4+ eligibility
  (2-player column `no`), so the guard is correct for a 2-player preset
  exclusion.
- B050 バターチャーン: `MaximumOccupations(3)` matches 条件「職業3以下」; the
  code is already the precedent for A044's upper bound.
- B051 採掘シャベル: `MinimumRound(7)` matches ラウンド7以降; the code is
  already the precedent for A052.

### Still deferred (unchanged by this PR)

- A001 / A002 (items 1) are owned by the pass-left work
  (PR #560 / #771); A005 (items 2, 6) likewise.
- B061 (item 4) changes the pinned `verified_basic_card_set` content hash
  `90acb09e…` and the MCTS sample-game digest `987e0ce0…`, so it needs a
  dual re-measure that this PR deliberately avoids.
- B037 (item 5) still needs a `CardRequirement` variant for field count plus
  all animal types; the printed text is clear, so this remains a
  missing-feature gap rather than an ambiguity.

## Verification for this follow-up

Local runs, using the locked dependency set (`--offline`, vendored from the
exact `Cargo.lock` versions):

- `cargo build --all-targets`: success, no warnings.
- `cargo test`: 1751 passed, 0 failed across 119 test binaries — including
  `mcts::tests::sample_game_distribution_digest_is_stable`, whose pinned
  digest `987e0ce0…` is unchanged by this PR (none of A018 / A044 / A052 is
  a member of `verified_basic_card_set`).
- `python3 scripts/validate_bga_card_specs.py`: errors `[]`.
- `python3 scripts/card_verification_blockers.py`: register holds, no problems.
- `python3 scripts/validate_card_catalog.py`: errors `[]`.
- `python3 -m unittest discover -s tests -p test_bga_card_specs_builder.py`:
  3 tests, OK (`written: 249`, regeneration matches the committed files).

`cargo fmt --check` and `cargo clippy` could not be run locally: the only
toolchain available in this sandbox ships `rustc`/`cargo` but no `rustfmt`
or `clippy-driver`, and the rustfmt release asset sits on a host outside the
sandbox allowlist. Both gates run in Actions on the PR; the conclusions and
run URLs are recorded in the PR body.

### Tests added or updated

- `tests/card_scenarios/band_a.rs`: `a018_requires_two_occupations`,
  `a044_requires_exactly_two_occupations` (1 / 3 / exactly 2 boundaries),
  `a052_round_seven_gate_and_effect` (round 6 rejected, rounds 7 and 14
  accepted, plus the registered definition carrying `MinimumRound(7)`).
- `tests/ch03_afterworker_space_cards.rs`: `logged_game_with_card_played`
  now really plays the occupations a card's own prerequisite requires, so
  the A018 save/load/replay cases still exercise a legal play.
- `tests/ch04_place_on_round_spaces.rs` and
  `tests/ch04_round_space_e2e.rs`: A044's placement fixtures now satisfy
  条件「ちょうど職業2」 and locate the placement effect by variant instead of
  by `effects[0]` (a prerequisite is a leading effect).
