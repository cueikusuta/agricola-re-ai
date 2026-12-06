//! Contract tests for worker movement/reuse/recall infrastructure (13 cards).
//!
//! These tests define the expected behavior for the new common infrastructure
//! that handles: worker movement API, simultaneous 2-space usage, recall during
//! work phase, card-based person placement, and end-of-work-phase movement.
//!
//! Cards covered:
//! - A129 放浪者 (Swagman)
//! - A130 ママっ子 (Mummy's Boy)
//! - B130 汎農 (Full Peasant)
//! - B150 大規模農家 (Large-Scale Farmer)
//! - B152 駆け出し画家 (Junior Artist)
//! - C022 籠椅子 (Basket Chair)
//! - C023 雇用契約 (Job Contract)
//! - C150 オウムブリーダー (Parrot Breeder)
//! - D093 羊調査員 (Sheep Inspector)
//! - D094 恐妻家 (Henpecked Husband)
//! - D103 運河の船頭 (Canal Boatman)
//! - D150 信仰深い配偶者 (Godly Spouse)
//! - E010 麦わら帽子 (Straw Hat)

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Config, Game, Pasture, Space};
use agricola_re_ai::pending::Transition;
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};
use std::collections::BTreeSet;

/// Build a CardSet containing exactly the 13 worker movement cards for targeted testing.
fn worker_movement_card_set() -> CardSet {
    let mut cards = Vec::new();
    cards.extend(verified_band_a_cards());
    cards.extend(verified_band_b_cards());
    cards.extend(verified_band_c_cards());
    cards.extend(verified_band_d_cards());
    cards.extend(verified_band_e_cards());

    // Filter to only the 13 target cards
    let target_ids: BTreeSet<&str> = [
        "A129", "A130", "B130", "B150", "B152", "C022", "C023", "C150", "D093", "D094", "D103",
        "D150", "E010",
    ]
    .into_iter()
    .collect();

    cards.retain(|c| target_ids.contains(c.id.as_str()));

    CardSet { definitions: cards }
}

/// Check if a card definition is eligible for the given player count
/// (no `MinimumPlayers > players`).
fn card_eligible_for_players(card: &CardDefinition, players: usize) -> bool {
    for effect in &card.effects {
        if let CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(min),
        } = effect
        {
            if *min > 0 && *min as usize > players {
                return false;
            }
        }
    }
    true
}

/// Create a filler card for padding card sets to meet the 7 cards/kind/player requirement.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("FILLER_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Build a valid CardSet for the given player count using the experimental pool
/// from the default registry, filtered to only include cards eligible for the player count.
fn valid_card_set_for_players(players: usize) -> CardSet {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, players, true); // experimental_mode = true
    let mut full_set = card_set_from_pool(&registry, &pool);

    // Filter out cards that have MinimumPlayers > players
    full_set
        .definitions
        .retain(|card| card_eligible_for_players(card, players));

    // Add worker movement cards if they're eligible for this player count
    for wm_card in worker_movement_card_set().definitions {
        if card_eligible_for_players(&wm_card, players)
            && !full_set.definitions.iter().any(|c| c.id == wm_card.id)
        {
            full_set.definitions.push(wm_card);
        }
    }

    // Ensure we have at least 7 cards of each kind per player by adding filler cards
    let min_per_kind = 7 * players;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = full_set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .count();
        if count < min_per_kind {
            for i in count..min_per_kind {
                full_set.definitions.push(filler_card(kind, i));
            }
        }
    }

    // Validate the card set
    full_set
        .validate(players)
        .expect("filtered card set should be valid");
    full_set
}

/// Build a game with a valid card set for the given player count.
fn game_with_valid_cards(players: usize, seed: u64) -> Game {
    let card_set = valid_card_set_for_players(players);
    Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .unwrap()
}

/// MOVE `card_id` into `player`'s played area (a real play).
fn move_card_to_played_area(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

/// Helper: the currently active player owns `card_id` (in its played area).
fn setup_active_player_with_card(game: &mut Game, card_id: &str) -> usize {
    let player = game.public.active_player;
    move_card_to_played_area(game, player, card_id);
    player
}

/// Count occupation cards in `player`'s played area (spec predicate: occupation_count).
/// Judge by CardKind, not by id prefix — e.g. C023 starts with 'C' but is a minor improvement.
fn occupation_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .played_cards
        .iter()
        .filter(|c| {
            game.card_set
                .definition(c)
                .map(|d| d.kind == CardKind::Occupation)
                .unwrap_or(false)
        })
        .count()
}

/// Dispatch the after-worker effect for `player` placing on `space`.
fn dispatch_aw(
    game: &mut Game,
    player: usize,
    space: Space,
    start_player: usize,
) -> Result<Transition, String> {
    dispatch_after_worker(
        &game.card_set,
        player,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
        &mut game.public.well_food_schedule,
    )
}

/// Start a new round (clears worker placement tracking).
fn start_round(game: &mut Game) {
    game.start_round().unwrap();
}

/// Place a worker for a player on a space (simulates the engine's worker placement).
fn place_worker(game: &mut Game, player: usize, space: Space) {
    // Mark space as used
    game.public.used.insert(space);
    // Increment space_occupants
    *game.public.space_occupants.entry(space).or_default() += 1;
    // Record first non-accumulating space if applicable
    if space.accumulation().is_none() && game.public.first_non_accum_space_used.is_none() {
        game.public.first_non_accum_space_used = Some(space);
    }
    // Record space occupant owner (first player only)
    game.public
        .space_occupant_owner
        .entry(space)
        .or_insert(player);
    // Increment workers_placed for this player
    game.public.workers_placed[player] += 1;
}

// ============================================================================
// Invariant Tests
// ============================================================================

#[test]
fn worker_placement_invariant_holds_after_moves() {
    // Worker placement invariant: sum of space_occupants minus same_person_co_occupied count
    // equals workers_placed for each player
    let mut game = game_with_valid_cards(3, 1);
    let player = setup_active_player_with_card(&mut game, "A129"); // 放浪者

    // Place first worker on Farm Expansion
    place_worker(&mut game, player, Space::FarmExpansion);
    assert_eq!(game.public.workers_placed[player], 1);
    assert_eq!(
        game.public.space_occupants.get(&Space::FarmExpansion),
        Some(&1)
    );

    // TODO: When A129 moves worker to Grain Seeds, verify invariant holds
    // (space_occupants[FarmExpansion] should be 0 or 1 depending on co-occupation tracking)
}

#[test]
fn space_usage_invariant_once_used_stays_used() {
    // Space usage invariant: once a space enters PublicState.used this round,
    // it remains used even if its worker is recalled/moved (Lookout 2016 p.8)
    let mut game = game_with_valid_cards(3, 2);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::FarmExpansion);
    assert!(game.public.used.contains(&Space::FarmExpansion));

    // TODO: After A129 moves worker away, FarmExpansion should still be in `used`
}

#[test]
fn round_start_clears_worker_tracking() {
    // Round-start clearing: space_occupants, space_occupant_owner,
    // worker_space_history, same_person_co_occupied, persons_on_cards,
    // workers_placed all cleared at round boundary
    let mut game = game_with_valid_cards(3, 3);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::FarmExpansion);
    assert_eq!(game.public.workers_placed[player], 1);
    assert!(!game.public.space_occupants.is_empty());
    assert!(!game.public.space_occupant_owner.is_empty());

    start_round(&mut game);

    assert_eq!(game.public.workers_placed[player], 0);
    assert!(game.public.space_occupants.is_empty());
    assert!(game.public.space_occupant_owner.is_empty());
    assert!(game.public.first_non_accum_space_used.is_none());
}

/// last_used_space persists across rounds (for C150 オウムブリーダー)
#[test]
fn last_used_space_persists_across_rounds() {
    let mut game = game_with_valid_cards(4, 4);
    let _player = setup_active_player_with_card(&mut game, "C150");

    // TODO: Test that right neighbor's last_used_space is remembered across rounds
}

// ============================================================================
// A129 放浪者 (Swagman) Tests
// ============================================================================

/// A129-normal: normal move (FarmExpansion->GrainSeeds, GrainSeeds->FarmExpansion)
#[test]
fn a129_normal_move_farm_expansion_to_grain_seeds() {
    let mut game = game_with_valid_cards(3, 10);
    let player = setup_active_player_with_card(&mut game, "A129");

    // Place on Farm Expansion
    place_worker(&mut game, player, Space::FarmExpansion);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::FarmExpansion, start_player);
    assert!(result.is_ok());

    // TODO: Verify the move to Grain Seeds is offered/pending
    // TODO: Resolve the move and verify Grain Seeds effect executes
    // TODO: Verify original space (FarmExpansion) is freed, destination (GrainSeeds) occupied
}

/// A129-normal: Grain Seeds -> Farm Expansion
#[test]
fn a129_normal_move_grain_seeds_to_farm_expansion() {
    let mut game = game_with_valid_cards(3, 11);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::GrainSeeds);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::GrainSeeds, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to Farm Expansion offered
}

/// A129-declined: declined move
#[test]
fn a129_declined_move() {
    let mut game = game_with_valid_cards(3, 12);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::FarmExpansion);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::FarmExpansion, start_player);
    assert!(result.is_ok());

    // TODO: Verify player can decline the move
    // TODO: Verify no state change when declined
}

/// A129: destination space may be occupied by another player (even_occupied: true)
#[test]
fn a129_destination_occupied_by_other_player() {
    let mut game = game_with_valid_cards(3, 13);
    let player = setup_active_player_with_card(&mut game, "A129");
    let _other = (player + 1) % 3;

    // Other player occupies Grain Seeds
    place_worker(&mut game, _other, Space::GrainSeeds);
    game.public.used.insert(Space::GrainSeeds);

    // Player uses Farm Expansion
    place_worker(&mut game, player, Space::FarmExpansion);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::FarmExpansion, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to Grain Seeds still offered even though occupied by other
}

// ============================================================================
// A130 ママっ子 (Mummy's Boy) Tests
// ============================================================================

/// A130-normal: normal reuse - 3rd+ person may reuse 2nd person's space
#[test]
fn a130_normal_reuse() {
    let mut game = game_with_valid_cards(3, 20);
    let player = setup_active_player_with_card(&mut game, "A130");

    // Place 1st person
    place_worker(&mut game, player, Space::FarmExpansion);

    // Place 2nd person on Day Laborer
    place_worker(&mut game, player, Space::DayLaborer);

    // Place 3rd person - should be able to reuse Day Laborer
    place_worker(&mut game, player, Space::DayLaborer); // This should be allowed via A130

    // TODO: Verify the 3rd person placement on Day Laborer succeeds
    // TODO: Verify both 2nd and 3rd persons are tracked on Day Laborer
}

/// A130-twice: attempt twice in same round (should fail second time)
#[test]
fn a130_reuse_twice_in_same_round_fails() {
    let mut game = game_with_valid_cards(3, 21);
    let player = setup_active_player_with_card(&mut game, "A130");

    place_worker(&mut game, player, Space::FarmExpansion);
    place_worker(&mut game, player, Space::DayLaborer);

    // First reuse - should work
    place_worker(&mut game, player, Space::DayLaborer);

    // Second reuse attempt (4th person) - should fail
    // TODO: Verify 4th person cannot reuse 2nd person's space again
}

// ============================================================================
// B130 汎農 (Full Peasant) Tests
// ============================================================================

/// B130-normal: normal move (GrainUtilization->Fencing or Fencing->GrainUtilization)
#[test]
fn b130_normal_move() {
    let mut game = game_with_valid_cards(3, 30);
    let player = setup_active_player_with_card(&mut game, "B130");

    place_worker(&mut game, player, Space::GrainUtilization);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::GrainUtilization, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to Fencing offered (cost 1 food)
    // TODO: Verify Fencing effect executes
}

/// B130-other-occupied: other space occupied (should not offer move)
#[test]
fn b130_other_space_occupied_no_move() {
    let mut game = game_with_valid_cards(3, 31);
    let player = setup_active_player_with_card(&mut game, "B130");
    let _other = (player + 1) % 3;

    // Other player occupies Fencing
    place_worker(&mut game, _other, Space::Fencing);
    game.public.used.insert(Space::Fencing);

    place_worker(&mut game, player, Space::GrainUtilization);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::GrainUtilization, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to Fencing NOT offered (even_occupied: false)
}

/// B130-declined: declined move
#[test]
fn b130_declined_move() {
    let mut game = game_with_valid_cards(3, 32);
    let player = setup_active_player_with_card(&mut game, "B130");

    place_worker(&mut game, player, Space::GrainUtilization);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::GrainUtilization, start_player);
    assert!(result.is_ok());

    // TODO: Verify player can decline
    // TODO: Verify no food paid, no move
}

/// B130-max-per-turn: max once per turn enforcement
#[test]
fn b130_max_once_per_turn() {
    let mut game = game_with_valid_cards(3, 33);
    let player = setup_active_player_with_card(&mut game, "B130");

    // First use of Grain Utilization
    place_worker(&mut game, player, Space::GrainUtilization);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::GrainUtilization, start_player);
    assert!(result.is_ok());
    // TODO: Use the move, pay food

    // Second use of Grain Utilization same turn - should not offer move
    // TODO: Verify no move offered
}

// ============================================================================
// B150 大規模農家 (Large-Scale Farmer) Tests
// ============================================================================

/// B150-normal: normal move (FarmExpansion->MajorImprovement or vice versa)
#[test]
fn b150_normal_move() {
    let mut game = game_with_valid_cards(4, 40);
    let player = setup_active_player_with_card(&mut game, "B150");

    place_worker(&mut game, player, Space::FarmExpansion);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::FarmExpansion, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to MajorImprovement offered (cost 1 food)
}

/// B150-not-triggered: wrong source space (should not trigger)
#[test]
fn b150_not_triggered_wrong_space() {
    let mut game = game_with_valid_cards(4, 41);
    let player = setup_active_player_with_card(&mut game, "B150");

    place_worker(&mut game, player, Space::DayLaborer);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::DayLaborer, start_player);
    assert!(result.is_ok());

    // TODO: Verify B150 does not trigger (only FarmExpansion or MajorImprovement)
}

// ============================================================================
// B152 駆け出し画家 (Junior Artist) Tests
// ============================================================================

/// B152-normal: normal move to Small Theater or Lessons
#[test]
fn b152_normal_move() {
    let mut game = game_with_valid_cards(4, 50);
    let player = setup_active_player_with_card(&mut game, "B152");

    place_worker(&mut game, player, Space::DayLaborer);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::DayLaborer, start_player);
    assert!(result.is_ok());

    // TODO: Verify move to Small Theater OR Lessons offered (cost 1 food)
    // TODO: Player chooses one, effect executes
}

/// B152-not-triggered: wrong source space
#[test]
fn b152_not_triggered_wrong_space() {
    let mut game = game_with_valid_cards(4, 51);
    let player = setup_active_player_with_card(&mut game, "B152");

    place_worker(&mut game, player, Space::FarmExpansion);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::FarmExpansion, start_player);
    assert!(result.is_ok());

    // TODO: Verify B152 does not trigger (only DayLaborer)
}

// ============================================================================
// C022 籠椅子 (Basket Chair) Tests
// ============================================================================

/// C022-normal: normal recall during work phase
#[test]
fn c022_normal_recall() {
    let mut game = game_with_valid_cards(2, 60);
    let player = setup_active_player_with_card(&mut game, "C022");

    // Play C022 during work phase (cost 1 reed)
    game.public.players[player].supply.reed = 1;

    // Place 1st person
    place_worker(&mut game, player, Space::FarmExpansion);

    // Play C022 - should recall 1st person
    // TODO: Verify recall happens, 1st person available for re-placement
    // TODO: Verify "place another person immediately" works
}

/// C022-boundary: played outside work phase should not trigger
#[test]
fn c022_boundary_outside_work_phase() {
    let mut game = game_with_valid_cards(2, 61);
    let _player = setup_active_player_with_card(&mut game, "C022");

    // TODO: Play C022 outside work phase (e.g., during setup or between rounds)
    // TODO: Verify no recall happens
}

/// C022-points: point award (1 VP)
#[test]
fn c022_points_awarded() {
    let mut game = game_with_valid_cards(2, 62);
    let _player = setup_active_player_with_card(&mut game, "C022");

    // TODO: Verify C022 grants 1 printed point
    let card = game.card_set.definition("C022").unwrap();
    assert_eq!(card.points, 1);
}

// ============================================================================
// C023 雇用契約 (Job Contract) Tests
// ============================================================================

/// C023-normal: normal two-space use (Day Laborer + Lessons)
#[test]
fn c023_normal_two_space_use() {
    let mut game = game_with_valid_cards(2, 70);
    let player = setup_active_player_with_card(&mut game, "C023");

    // Prerequisite: no occupations played (spec C023 play.prerequisites: occupation_count == 0).
    // Judge by CardKind, not by id prefix — C023 itself starts with 'C' but is a minor improvement.
    assert_eq!(
        occupation_count(&game, player),
        0,
        "C023 prerequisite: occupation_count == 0"
    );

    // Both Day Laborer and Lessons unoccupied
    // TODO: Place 1 person using both spaces in order
    // TODO: Verify both spaces become occupied
    // TODO: Verify co-occupied tracked in same_person_co_occupied
}

/// C023-lessons-taken: Lessons already occupied (should not trigger)
#[test]
fn c023_lessons_already_occupied() {
    let mut game = game_with_valid_cards(2, 71);
    let player = setup_active_player_with_card(&mut game, "C023");
    let other = (player + 1) % 2;

    // Other player occupies Lessons
    place_worker(&mut game, other, Space::Lessons);
    game.public.used.insert(Space::Lessons);

    // TODO: Verify C023 does not allow two-space use
}

/// C023-prerequisite: prerequisite violation (has occupation)
#[test]
fn c023_prerequisite_violation() {
    let mut game = game_with_valid_cards(2, 72);
    let player = setup_active_player_with_card(&mut game, "C023");

    // Player has an occupation
    move_card_to_played_area(&mut game, player, "A001");
    assert_eq!(
        occupation_count(&game, player),
        1,
        "fixture: exactly one occupation (A001) in played area"
    );

    // TODO: Verify C023 does not allow two-space use
}

// ============================================================================
// C150 オウムブリーダー (Parrot Breeder) Tests
// ============================================================================

/// C150-normal: normal reuse neighbor space
#[test]
fn c150_normal_reuse_neighbor() {
    let mut game = game_with_valid_cards(4, 80);
    let player = setup_active_player_with_card(&mut game, "C150");
    let _right_neighbor = (player + 1) % 4;

    // Right neighbor uses Farm Expansion on their turn
    // TODO: Simulate right neighbor's turn
    // TODO: Player pays 1 grain, reuses Farm Expansion
    // TODO: Verify allow_occupied: true works
}

/// C150-wrong-neighbor: left neighbor should not work
#[test]
fn c150_wrong_neighbor() {
    let mut game = game_with_valid_cards(4, 81);
    let player = setup_active_player_with_card(&mut game, "C150");
    let _left_neighbor = (player + 3) % 4;

    // Left neighbor uses a space
    // TODO: Verify C150 cannot target left neighbor's space
}

/// C150-timing-pending: timing edge cases (pending resolution)
#[test]
fn c150_timing_pending() {
    // TODO: Test timing edge cases
}

// ============================================================================
// D093 羊調査員 (Sheep Inspector) Tests
// ============================================================================

/// D093-return-person-pay-cost: return person with cost paid
#[test]
fn d093_return_person_pay_cost() {
    let mut game = game_with_valid_cards(3, 90);
    let player = setup_active_player_with_card(&mut game, "D093");

    // Add 1 sheep to player's pastures
    game.public.players[player].pastures.push(Pasture {
        id: 0,
        animal: Some(Animal::Sheep),
        quantity: 1,
        cells: vec![0],
        sown_as_field: false,
        sown_crop: None,
    });
    game.public.players[player].supply.food = 2;

    // Place multiple workers
    place_worker(&mut game, player, Space::FarmExpansion);
    place_worker(&mut game, player, Space::DayLaborer);

    // End of work phase - D093 triggers
    // TODO: Verify can pay 1 sheep + 2 food to return one person
    // TODO: Verify returned person available for re-placement
}

/// D093-cannot-pay-cost: insufficient resources
#[test]
fn d093_cannot_pay_cost() {
    let mut game = game_with_valid_cards(3, 91);
    let player = setup_active_player_with_card(&mut game, "D093");

    // No sheep or food
    place_worker(&mut game, player, Space::FarmExpansion);

    // TODO: Verify cannot use effect (insufficient resources)
}

/// D093-once-per-work-phase: once per work phase enforcement
#[test]
fn d093_once_per_work_phase() {
    let mut game = game_with_valid_cards(3, 92);
    let player = setup_active_player_with_card(&mut game, "D093");

    // Add 2 sheep to player's pastures
    game.public.players[player].pastures.push(Pasture {
        id: 0,
        animal: Some(Animal::Sheep),
        quantity: 2,
        cells: vec![0],
        sown_as_field: false,
        sown_crop: None,
    });
    game.public.players[player].supply.food = 4;

    place_worker(&mut game, player, Space::FarmExpansion);
    place_worker(&mut game, player, Space::DayLaborer);
    place_worker(&mut game, player, Space::GrainSeeds);

    // TODO: Use D093 once, verify second use not available
}

// ============================================================================
// D094 恐妻家 (Henpecked Husband) Tests
// ============================================================================

/// D094-second-person-build-room-returns-first
#[test]
fn d094_second_person_builds_room_returns_first() {
    let mut game = game_with_valid_cards(3, 100);
    let player = setup_active_player_with_card(&mut game, "D094");

    // Place 1st person on Meeting Place
    place_worker(&mut game, player, Space::MeetingPlace);

    // Place 2nd person on Farm Expansion (Build Rooms)
    place_worker(&mut game, player, Space::FarmExpansion);

    // TODO: Verify 1st person returned from Meeting Place
    // TODO: Verify returned person available for re-placement
}

/// D094-first-person-build-room-no-effect
#[test]
fn d094_first_person_builds_room_no_effect() {
    let mut game = game_with_valid_cards(3, 101);
    let player = setup_active_player_with_card(&mut game, "D094");

    // 1st person builds room - no effect
    place_worker(&mut game, player, Space::FarmExpansion);

    // TODO: Verify no person returned
}

/// D094-third-person-build-room-no-effect
#[test]
fn d094_third_person_builds_room_no_effect() {
    let mut game = game_with_valid_cards(3, 102);
    let player = setup_active_player_with_card(&mut game, "D094");

    place_worker(&mut game, player, Space::FarmExpansion); // 1st
    place_worker(&mut game, player, Space::DayLaborer); // 2nd
    place_worker(&mut game, player, Space::FarmExpansion); // 3rd builds room

    // TODO: Verify no effect (only 2nd person triggers)
}

// ============================================================================
// D103 運河の船頭 (Canal Boatman) Tests
// ============================================================================

/// D103-fishing-place-person-gain-stone
#[test]
fn d103_fishing_place_person_gain_stone() {
    let mut game = game_with_valid_cards(3, 110);
    let player = setup_active_player_with_card(&mut game, "D103");

    game.public.players[player].supply.food = 1;

    // Use Fishing
    place_worker(&mut game, player, Space::Fishing);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::Fishing, start_player);
    assert!(result.is_ok());

    // TODO: Verify can pay 1 food to place person on card
    // TODO: Verify gain 3 stone
    // TODO: Verify person on card recalled at return phase
}

/// D103-reed-bank-place-person-gain-grain-veg
#[test]
fn d103_reed_bank_place_person_gain_grain_veg() {
    let mut game = game_with_valid_cards(3, 111);
    let player = setup_active_player_with_card(&mut game, "D103");

    game.public.players[player].supply.food = 1;

    place_worker(&mut game, player, Space::ReedBank);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::ReedBank, start_player);
    assert!(result.is_ok());

    // TODO: Verify can pay 1 food, place person, gain 1 grain + 1 veg
}

/// D103-no-food-cannot-use
#[test]
fn d103_no_food_cannot_use() {
    let mut game = game_with_valid_cards(3, 112);
    let player = setup_active_player_with_card(&mut game, "D103");

    // No food
    place_worker(&mut game, player, Space::Fishing);
    let start_player = game.public.start_player;
    let result = dispatch_aw(&mut game, player, Space::Fishing, start_player);
    assert!(result.is_ok());

    // TODO: Verify cannot use effect (no food to pay)
}

// ============================================================================
// D150 信仰深い配偶者 (Godly Spouse) Tests
// ============================================================================

/// D150-family-growth-2nd-person-returns-1st
#[test]
fn d150_family_growth_2nd_person_returns_1st() {
    let mut game = game_with_valid_cards(4, 120);
    let player = setup_active_player_with_card(&mut game, "D150");

    // 1st person placed
    place_worker(&mut game, player, Space::FarmExpansion);

    // 2nd person uses Family Growth
    place_worker(&mut game, player, Space::FamilyGrowthWithRoom);

    // TODO: Verify 1st person returned home
    // TODO: Verify returned person available for re-placement
}

/// D150-family-growth-1st-person-no-effect
#[test]
fn d150_family_growth_1st_person_no_effect() {
    let mut game = game_with_valid_cards(4, 121);
    let player = setup_active_player_with_card(&mut game, "D150");

    // 1st person uses Family Growth - no effect
    place_worker(&mut game, player, Space::FamilyGrowthWithRoom);

    // TODO: Verify no person returned
}

/// D150-other-action-no-effect
#[test]
fn d150_other_action_no_effect() {
    let mut game = game_with_valid_cards(4, 122);
    let player = setup_active_player_with_card(&mut game, "D150");

    place_worker(&mut game, player, Space::FarmExpansion); // 1st
    place_worker(&mut game, player, Space::DayLaborer); // 2nd uses Day Laborer

    // TODO: Verify no person returned (only Family Growth triggers)
}

/// D150-second-family-growth-same-round
#[test]
fn d150_second_family_growth_same_round() {
    let mut game = game_with_valid_cards(4, 123);
    let player = setup_active_player_with_card(&mut game, "D150");

    place_worker(&mut game, player, Space::FarmExpansion); // 1st
    place_worker(&mut game, player, Space::FamilyGrowthWithRoom); // 2nd - triggers, 1st returned

    // Try 2nd Family Growth same round (3rd person)
    // TODO: Verify no effect (once per round)
}

// ============================================================================
// E010 麦わら帽子 (Straw Hat) Tests
// ============================================================================

/// E010-move: move from Farmland in round 3
#[test]
fn e010_move_round_3() {
    let mut game = game_with_valid_cards(3, 130);
    let player = setup_active_player_with_card(&mut game, "E010");

    // Set to round 3
    game.public.round = 3;

    // Place person on Farmland
    place_worker(&mut game, player, Space::Farmland);

    // End of work phase
    // TODO: Verify can move person from Farmland to unoccupied space and act
}

/// E010-food: gain food instead in round 3
#[test]
fn e010_gain_food_round_3() {
    let mut game = game_with_valid_cards(3, 131);
    let player = setup_active_player_with_card(&mut game, "E010");

    game.public.round = 3;
    place_worker(&mut game, player, Space::Farmland);

    // TODO: Verify can choose to gain 1 food instead of moving
}

/// E010-round4: round 4 no trigger
#[test]
fn e010_round_4_no_trigger() {
    let mut game = game_with_valid_cards(3, 132);
    let player = setup_active_player_with_card(&mut game, "E010");

    game.public.round = 4;
    place_worker(&mut game, player, Space::Farmland);

    // TODO: Verify no trigger in round 4
}

// ============================================================================
// Relocation Invariant Tests
// ============================================================================

/// Relocation rewrites the moved worker's history entry in worker_space_history
/// instead of appending a new one — the worker remains ONE person
#[test]
fn relocation_rewrites_history_entry() {
    let mut game = game_with_valid_cards(3, 140);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::FarmExpansion);
    // TODO: Move to Grain Seeds via A129
    // TODO: Verify worker_space_history has 1 entry for this worker (rewritten)
    // TODO: Verify workers_placed NOT incremented
}

/// Moved worker does NOT increment workers_placed nor add a new history entry
#[test]
fn moved_worker_not_increment_placed() {
    let mut game = game_with_valid_cards(3, 141);
    let player = setup_active_player_with_card(&mut game, "A129");

    place_worker(&mut game, player, Space::FarmExpansion);
    let _placed_before = game.public.workers_placed[player];

    // TODO: Move worker via A129
    // TODO: Verify workers_placed unchanged
}

/// Co-occupied spaces (C023) tracked separately in same_person_co_occupied
/// to preserve placement invariant
#[test]
fn co_occupied_tracked_separately() {
    let mut game = game_with_valid_cards(2, 142);
    let _player = setup_active_player_with_card(&mut game, "C023");

    // TODO: Use C023 to occupy Day Laborer and Lessons with 1 person
    // TODO: Verify same_person_co_occupied tracks both spaces
    // TODO: Verify sum(space_occupants) - same_person_co_occupied.count == workers_placed
}

/// Persons on cards (D103) tracked in persons_on_cards and recalled at
/// return phase (round start) together with history clearing
#[test]
fn persons_on_cards_recalled_at_return_phase() {
    let mut game = game_with_valid_cards(3, 143);
    let player = setup_active_player_with_card(&mut game, "D103");

    game.public.players[player].supply.food = 1;
    place_worker(&mut game, player, Space::Fishing);
    // TODO: Use D103 to place person on card
    // TODO: Verify person tracked in persons_on_cards
    // TODO: Start new round
    // TODO: Verify person recalled, persons_on_cards cleared
}

// ============================================================================
// All 13 cards present in verified card sets
// ============================================================================

#[test]
fn all_13_cards_in_verified_sets() {
    let band_a = verified_band_a_cards();
    let band_b = verified_band_b_cards();
    let band_c = verified_band_c_cards();
    let band_d = verified_band_d_cards();
    let band_e = verified_band_e_cards();

    let all_cards: Vec<_> = band_a
        .into_iter()
        .chain(band_b)
        .chain(band_c)
        .chain(band_d)
        .chain(band_e)
        .collect();

    let target_ids = [
        "A129", "A130", "B130", "B150", "B152", "C022", "C023", "C150", "D093", "D094", "D103",
        "D150", "E010",
    ];

    for id in target_ids {
        assert!(
            all_cards.iter().any(|c| c.id == id),
            "Card {id} must be present in verified card sets"
        );
    }
}
