# C-band wave: C019 / C041 / C049 implemented, C032 / C042 deferred

Branch: `arena/096ff002-agricola-re-ai` (base `main` @ `deb3e9e`).
Deliverable: one PR, **not merged**.

## Implemented

| Card | Printed effect (source: `data/bga-card-specs/*.json`) | Engine mapping |
|---|---|---|
| C019 耕運鋤 | minor, 3 wood, prereq 3 occupations; on play 4 field tiles go ON the card; each Farmland use may plow up to `min(tiles, 2)` of them | `CardEffect::CardFieldTiles` (Before) + `CardEffect::AfterWorkerPlowCardTiles` (After). Tiles live in the new `Player::card_field_tiles` ledger; the plow reuses `PendingKind::PlowFields` with the new `up_to: bool` so a smaller choice is legal, and `Game::apply_pending_resolution` consumes one tile per field actually placed |
| C041 農産店 | minor, 2 wood + 2 clay; AFTER each harvest's feeding phase may pay 1 food for two DIFFERENT resources (six printed pairs) or 1 vegetable | `CardEffect::AfterFeedingOptionalExchange` + `FeedingPlan::c041_receive` (the chosen printed good set). Executed by `harvest::execute_after_feeding_exchanges`, called after `feed_after_fields` so its goods can never pay that harvest's food, and mirrored in `Game::preview_harvest` so the browser's "post-feeding" preview matches the commit |
| C049 ビール屋台 | minor, 1 wood; during each harvest's feeding phase, 1 grain → 5 food per empty stable NOT enclosed by fences | `CardEffect::HarvestFeedingGrainPerEmptyStable` + `FeedingPlan::c049_buys`, executed plan-driven inside `execute_harvest_feeding_exchanges`; the per-farm cap is read live (`empty_unfenced_stable_count`) |

All three are registered in `verified_band_c_cards()`, reachable through
`build_default_registry()`, and their spec `review.implementation_status` moved
from `not_started` to `implemented`.

## Deferred (documented, not faked)

| Card | Why it is not implemented |
|---|---|
| C032 張出便所 | The printed card has no effects at all (clay 2, prereq "max cards in play ≤ 4" for any player, 3 points). Only the prerequisite has no engine vocabulary: the existing `CardRequirement` variants cover occupation counts, player counts, animals, pastures and exact field counts, but not "the largest number of cards in play of any player". Implementing it would mean either silently dropping a printed play restriction or filling the registry with a zero-effect stub, both of which the repository's card rules forbid. Needs a new `CardRequirement` variant (`max_cards_in_play_any_player`), which is an engine/validation change rather than a card-definition change, so it is tracked separately |
| C042 激しい空腹 | Printed (spec `action_space_used` on 野菜の種, optional, `per_use`): may place 1 additional person on 野菜の種 AND gain 1 additional good of the space's accumulating type. The engine has no second-worker-on-one-space model (`public.space_occupants` allows at most 2 occupants but a player has one worker per family member, and `used` is a set), and no accumulation-overlay hook another card can write into; `space_occupants` bookkeeping, the harvest/work-quota invariant and `accumulations` are all single-writer. Implementing this correctly needs a new "extra worker on an accumulating space" mechanism (engine change), so the card stays `not_started` |

## Verification

* `cargo fmt --check`, `cargo clippy -D warnings` and the full
  `cargo nextest --all-targets` run in GitHub Actions (`CI required`); the three
  Python contract gates run in `Pipeline Gates`.
* New scenario tests: `tests/c019_swing_plow.rs` (offer shape, tile spend,
  declining, non-Farmland spaces, production path through
  `dispatch_after_worker` + `resolve_pending_and_resume`) and
  `tests/c041_c049_harvest.rs` (both cards through a real round-4 harvest,
  optionality, "after feeding" ordering, stable/fence caps, JSON round-trip).
* Unit tests next to the executors in `src/harvest.rs`.
* `tests/test_card_effect_labels.cjs` covers the three new Japanese effect
  labels; `node --check` covers the inline browser code.
