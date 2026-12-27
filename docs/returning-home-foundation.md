# Returning-Home Phase & Round-End Common Foundation

Covers **Issues #633 & #685** (`帰宅フェイズとラウンド終了時の共通基盤`).

This document specifies the shared engine foundation implemented in `src/returning_home.rs` and wired into `src/model.rs`, `src/pending.rs`, and `src/engine.rs`. Individual card definitions for the 14 target cards are intentionally out of scope for this foundation PR.

## 1. Ordered Engine Lifecycle & Real Worker-Return Boundary

Each round transitions through five explicit, non-interchangeable stages:

1. **`ReturningHomeStart` (帰宅開始)** — Fires after the work phase quota is complete (`workers_placed == work_quota`) and before any person leaves their action space (`workers_returned == false`, `public.used` still holds all occupied spaces and Round 1–14 action space cards).
2. **`WorkerReturning` (人物帰還)** — Iterates over every returning person in `ReturningHomeRoundLedger::placements` (both adult workers and newborns born this round), carrying owner, space, placement ordinal, newborn flag, accumulation-space flag, and round-space-card flag. Completes the real worker-return transition by setting `workers_returned = true`.
3. **`DuringReturningHome` (帰宅中)** — Fires during the returning-home phase after individual worker returns are processed, strictly before harvest.
4. **`AfterReturningHome` (帰宅直後)** — Fires immediately after the returning-home phase completes (`workers_returned == true`), strictly **before** harvest (field phase, feeding, breeding). Distinct from both `WorkerReturning` and post-harvest `RoundEnd`.
5. **Harvest** (harvest rounds 4, 7, 9, 11, 13, 14 only): Field phase -> Feeding -> Breeding.
6. **`RoundEnd` (特定ラウンド終了)** — Fires after harvest on harvest rounds (or after `AfterReturningHome` on non-harvest rounds), before `start_round()` resets `PublicState::returning_home`.

### Single-Application & Preview Parity
- `ReturningHomeRoundLedger::completed_stages` records each completed stage so no stage can re-apply on resume or duplicate calls.
- `preview_harvest` and `apply_with_plans_impl`'s feeding/breeding preview clones run `run_pre_harvest_returning_home_stages()` on their discarded clones, guaranteeing feeding/breeding plans observe the same pre-harvest returning-home state as the committed path without committing a second effect.

### Pause / Resume & Compatibility Invariants
- Interactive primitives (`ReturningHomeOp::OptionalPayment`, `ReturningHomeOp::Choice`) suspend via `PendingDecision` (`PendingKind::Custom` with `context.type == "returning_home_decision"`) and `Continuation::ReturningHome(ReturningHomeContinuation)`.
- Simultaneous effects are canonically ordered by `(stage, worker_index, clockwise seat offset from start_player, played_cards index, card_id, effect_order)`.
- Resuming via `Game::resolve_pending_and_resume` validates `state_hash_before`, applies the resolution, and resumes strictly at `pending_effects` without re-executing prior stages or effects.
- `PublicState::returning_home` and `Player::card_play_rounds` carry `#[serde(default, skip_serializing_if = "...")]` and are excluded from `PublicStateHashMaterialV5` / `PlayerHashMaterialV5`, preserving `LOG_VERSION=5` `state_hash`, `verified_basic_card_set`, and MCTS digest compatibility while remaining visible in `Observation` and `serde_json` saves.
- The same two fields are intentionally excluded from `integrity_hash` as well. `integrity_hash` chains onto `state_hash` and exists to detect tampering with the pending-decision / round-trip bookkeeping that `state_hash` omits by versioning contract; the returning-home ledger and per-card play rounds are re-derivable bookkeeping for the returning-home pipeline (placements are re-recorded deterministically from the action log), so they are not load-bearing for save-tamper detection. Should any consumer start trusting them for save validation (e.g. `C155` `card_played_this_round`), fold them into a new `integrity_hash` tuple arm rather than weakening the exclusion silently.
- `record_supply_delta` records **net** positive supply deltas (per-good `after - before`, only when `after > before`) for the whole work-phase action, not gross gains. A card gained and then consumed inside the same action is therefore not counted in `work_phase_gains`; consumers must interpret that ledger as net per-action deltas. `A053` Claypipe does not read it: its gross count lives in `Supply::set` (`Supply::work_phase_building_resources_gained`), is reset at round start, is open only during the work phase, and is rebuilt by replay in `Game::load_json` because no save serializes it (`#[serde(skip)]`, excluded from both hashes like the fields above).

## 2. 14-Card Capability Mapping Table

| Card ID | Name (EN / JA) | Spec Status | Target Stage(s) | Read-Only Context Queries | Execution Primitives |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **A029** | Ale-Benches / ビールベンチ | `bga_checked` | `RoundEnd` | `round()` | `OptionalPayment` (grain -> food + bonus VP) |
| **A035** | Swimming Class / 水泳教室 | `bga_checked` | `WorkerReturning` | `workers_returned_from_space(owner, Space::Fishing)` | `Gain` (+VP) |
| **A053** | Claypipe / 陶器パイプ | `bga_checked` | `DuringReturningHome` | `work_phase_building_resources_gained(owner)` (`>= 7`, gross) | `Gain` (+food) |
| **A100** | Curator / 後見人 | `bga_checked` | `WorkerReturning` | `workers_returned_from_accumulation_spaces(owner)` (goods + animal markets, excluding card-mode `MeetingPlace`), `max_per_round: Some(1)` | `OptionalPayment` (food -> bonus VP, capped once per round) |
| **A141** | Turnip Farmer / カブ農家 | `bga_checked` | `ReturningHomeStart` *(see note below)* | `is_space_occupied(Space::GrainSeeds)`, `is_space_occupied(Space::VegetableSeeds)` | `Gain` (+goods) |
| **B139** | Forest Scientist / 森林科学者 | `needs_resolution` | `ReturningHomeStart` | `round_in(&[5, 8, 11, 14])`, `is_board_wood_empty(BoardWoodScope)` | `Gain` (+goods) |
| **C097** | Seed Researcher / 種子研究者 | `bga_checked` (+ implemented) | `ReturningHomeStart` (mandatory 2 food) + `AfterReturningHome` (optional fee-0 occupation) | `BothSpacesOccupied(GrainSeeds, VegetableSeeds)` (any player's person) | `Gain`, fee-0 `NightSchoolOccupation` offer (optional, once per round) |
| **C155** | Food Distributor / 食料供給人 | `needs_resolution` | `ReturningHomeStart` | `card_played_this_round(owner, "C155")`, `occupied_round_action_space_card_count()` (Round 1–14 cards only, any player) | `Gain` (+food) |
| **D010** | Stork's Nest / コウノトリの巣 | `bga_checked` | `AfterReturningHome` / `RoundEnd` | `rooms_exceed_family(owner)` | `OptionalPayment` + `ExtraAction(FamilyGrowth { requires_room: true })` |
| **D018** | Steam Plow / 蒸気鋤 | `needs_resolution` | `AfterReturningHome` | `workers_have_returned()` (strictly before harvest, distinct from `RoundEnd`) | `OptionalPayment` + `WorkerlessSpaceUse(Space::Farmland, PlowField)` |
| **D052** | Rolling Pin / 麺棒 | `bga_checked` | `DuringReturningHome` | `supply_exceeds(owner, Good::Clay, Good::Wood)` | `Gain` (+food) |
| **D079** | Carrot Museum / 人参博物館 | `bga_checked` | `RoundEnd` | `round_in(&[8, 10, 12])`, `vegetable_field_count(owner)`, `vegetable_in_supply(owner)` | `Gain` (+stone / +wood) |
| **D102** | Sample Stable Maker / 見本厩作り | `needs_resolution` | `ReturningHomeStart` | `has_empty_stable(owner)`, `stable_count(owner)` | `Choice` + `ExtraAction(ReturnStable)` + `ExtraAction(PlayMinorImprovement)` |
| **D107** | Bellfounder / 釣鐘鋳造師 | `needs_resolution` | `DuringReturningHome` | `supply` clay check (`> 0`) | `Choice` (optional clay spend for food/VP options) |

## 3. Notes on `needs_resolution` Specs & Known Spec Alignment Items

Per repository policy (`AGENTS.md`, `docs/rule-decisions.md`), the 5 `needs_resolution` specs remain gated and official printed card text is not reproduced verbatim here:

- **B139 (Forest Scientist)**: Unresolved scope of "no wood on the game board" — specifically whether future round-space wood reservations or card-based wood accumulation spaces count alongside board wood spaces (`Forest`, `Copse`, `Grove`). The foundation exposes `BoardWoodScope::ActionSpacesOnly` and `BoardWoodScope::ActionSpacesAndFutureRoundDeliveries` without hardcoding a ruling.
- **C155 (Food Distributor)**: Rule semantics are recorded in `docs/rule-decisions.md` (occupied Round 1–14 action space cards by any player at `ReturningHomeStart` on the play round only, excluding base/extension spaces and Lessons). Spec remains `needs_resolution` until vocabulary registration (`played_this_round`, `occupied_action_space_card_count`) and card wiring are finalized.
- **D018 (Steam Plow)**: Requires confirmation of timing (immediately after returning home vs. post-harvest), per-use cost, and repeatability across rounds. The foundation cleanly separates `AfterReturningHome` from both `WorkerReturning` and `RoundEnd`, and provides `WorkerlessSpaceUse` without mutating `used` or `workers_placed`.
- **D102 (Sample Stable Maker)**: Unresolved details include exact returning-home trigger timing (including non-harvest rounds), whether stables containing animals can be returned, and whether the granted minor improvement action executes immediately or as a deferred choice.
- **D107 (Bellfounder)**: Unresolved scope of whether bricks stored on the card itself count alongside supply clay/bricks (awaiting primary source confirmation).
- **C097 (Seed Researcher) implementation note** (Issue #3590): the card is now implemented as two effects that share one read-only condition. The mandatory 2 food is a `ReturningHomeGainIf` gain with `BothSpacesOccupied { GrainSeeds, VegetableSeeds }`, evaluated at `ReturningHomeStart` while the round's occupants are still on the board (any player's person, so the owner need not have used either space). The optional fee-0 occupation play is offered once per round in the shared `AfterReturningHome` offer window on the existing fee-0 `ReturningHomeOp::NightSchoolOccupation` op (the D097 無心する学生 shape): the headless path declines the printed 「できる」 and accepting runs the canonical `play_occupation_with_fee(..., 0, ...)` helper. `WorkerReturning` is not used as a stage for either half because the offer window is the only returning-home stage the engine can pause on; both halves still resolve inside the same returning-home phase, before harvest. Sources: ledger `card_text`, `data/bga-card-specs/C097.json` (BGA wiki JA page and English list row — third party, not an official Lookout verification) and an unofficial BoardGameGeek rules thread (2021-10-18) that confirms the any-player reading.
- **A141 (Turnip Farmer) spec trigger note**: `data/bga-card-specs/A141.json` currently labels its trigger `round_end` while its review notes refer to the start of the returning-home phase. Both `ReturningHomeStart` and `RoundEnd` can read `is_space_occupied` via `ReturningHomeContext`, keeping the foundation compatible once the spec trigger label is reconciled.
