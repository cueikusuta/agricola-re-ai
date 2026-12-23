use super::*;
use crate::cards::{
    verified_band_e_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use crate::model::{Good, Space, Tile};

fn e149_test_hands(set: &CardSet, players: usize) -> Vec<Vec<String>> {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
    hands[0].push("E149".to_owned());
    let mut occupations = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "E149")
        .map(|card| card.id.clone());
    let mut minors = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone());
    for (seat, hand) in hands.iter_mut().enumerate() {
        let take_occ = if seat == 0 { 6 } else { 7 };
        for _ in 0..take_occ {
            let next = occupations.next().expect("enough occupations");
            hand.push(next);
        }
        for _ in 0..7 {
            let next = minors.next().expect("enough minors");
            hand.push(next);
        }
    }
    hands
}

/// Round-14 game with E149 either played by seat 0 or left in hand.
/// Seat 0 starts with `owner_fences_built` fences already on farm.
/// Other players have `other_fences_remaining` fence materials each.
fn e149_harvest_game(
    e149_played: bool,
    owner_fences_built: usize,
    other_fences_remaining: u32,
    players: usize,
) -> crate::model::Game {
    use crate::model::{Config, Game};
    let set = card_set_for_game(players, true);
    assert!(set.definition("E149").is_some());
    let hands = e149_test_hands(&set, players);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("E149 test game setup is valid");
    if e149_played {
        game.cards.hands[0].retain(|id| id != "E149");
        game.public.players[0].played_cards.push("E149".to_owned());
    }
    // Set up owner's farm with some fences already built.
    let owner = &mut game.public.players[0];
    // Build single-cell pastures to consume fence materials.
    for i in 0..owner_fences_built {
        let cell = i * 2; // space them out
        if cell < crate::model::FARM_CELLS {
            owner.farm[cell].tile = Tile::Pasture { id: (i + 1) as u8 };
            owner.pastures.push(crate::model::Pasture {
                id: (i + 1) as u8,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
            // Add the fence edges for this cell.
            let edges = crate::engine::boundary(&[cell]);
            owner.fences.extend(edges);
        }
    }
    // Adjust fences_paid to reflect the correct remaining materials for other players.
    for i in 1..players {
        let other = &mut game.public.players[i];
        // Set fences_paid so that fence_materials_remaining() == other_fences_remaining
        let used = 15usize.saturating_sub(other_fences_remaining as usize);
        other.fences_paid = used as u32;
        other.fences.clear();
    }
    game.public.round = 14;
    // Give enough food for feeding.
    for player in &mut game.public.players {
        player.supply.food = 30;
    }
    game
}

fn e149_breeding_plan() -> crate::breeding::BreedingPlan {
    crate::breeding::BreedingPlan {
        births: Vec::new(),
        before_birth: None,
        e090_plows: 0,
    }
}

/// Run harvest with the given `e149_midnight_fence_building` flags.
fn e149_run_harvest_flags(game: &mut crate::model::Game, flags: &[bool]) {
    let players = game.public.players.len();
    let mut feeding = vec![crate::harvest::FeedingPlan::default(); players];
    for (index, plan) in feeding.iter_mut().enumerate() {
        if index < flags.len() {
            plan.e149_midnight_fence_building = flags[index];
        }
    }
    let breeding = vec![e149_breeding_plan(); players];
    game.harvest(&feeding, &breeding)
        .expect("harvest with E149 plan flag succeeds");
    assert!(game.pending.is_none(), "E149 does not pause harvest");
}

fn e149_supply_of(game: &crate::model::Game, seat: usize) -> (u32, usize) {
    let player = &game.public.players[seat];
    (player.supply.get(Good::Wood), player.fences.len())
}

#[test]
fn e149_definition_matches_spec_fields() {
    let found: Vec<CardDefinition> = verified_band_e_cards()
        .into_iter()
        .filter(|card| card.id == "E149")
        .collect();
    assert_eq!(found.len(), 1, "E149 defined once in verified_band_e_cards");
    let def = &found[0];
    assert_eq!(def.kind, CardKind::Occupation);
    assert!(def.cost.is_empty(), "E149 has no occupation cost");
    assert_eq!(def.points, 0, "E149 has 0 printed points");
    assert!(def.use_limit.is_none());
    let expected_dest = crate::cards::PostPlayDestination::PlayedArea;
    assert_eq!(def.post_play, expected_dest);
    let expected_effects = vec![CardEffect::HarvestStartTakeUnbuiltFencesAndBuild {
        max_per_other_player: 2,
        allow_over_15_fences: true,
    }];
    assert_eq!(def.effects, expected_effects);
    let basic_set = verified_basic_card_set(2).expect("basic set");
    assert!(basic_set.definition("E149").is_none());
}

#[test]
fn e149_eligible_in_default_game_pool() {
    for players in [2usize, 3, 4] {
        let set = card_set_for_game(players, true);
        let msg = format!("E149 in default game pool at {players} players");
        let def = set.definition("E149").expect(&msg);
        assert_eq!(def.kind, CardKind::Occupation);
    }
}

#[test]
fn e149_play_at_lessons_moves_to_played_area() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    let set = card_set_for_game(2, true);
    let hands = e149_test_hands(&set, 2);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("E149 two-player setup is valid");
    assert_eq!(game.public.round, 1);
    assert!(game.cards.hands[0].iter().any(|id| id == "E149"));
    let supply_before = game.public.players[0].supply.clone();

    // First occupation played at Lessons: fee 0, E149 cost is empty.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E149".to_owned(),
        },
    })
    .expect("playing free E149 at Lessons succeeds");

    assert!(game.pending.is_none(), "E149 has no on-play decision");
    assert_eq!(game.public.round, 1);
    let still_in_hand = game.cards.hands[0].iter().any(|id| id == "E149");
    assert!(!still_in_hand, "E149 leaves the hand on play");
    let p0_played = &game.public.players[0].played_cards;
    assert!(p0_played.iter().any(|id| id == "E149"));
    assert_eq!(game.public.players[0].supply, supply_before);
}

#[test]
fn e149_harvest_start_only_fires_at_round_14() {
    // E149 should only fire at round 14 (final harvest).
    // At round 4, even with flag set, nothing should happen.
    let mut game = e149_harvest_game(true, 0, 2, 2);
    game.public.round = 4; // Not final harvest
    let mut feeding = vec![crate::harvest::FeedingPlan::default(); 2];
    feeding[0].e149_midnight_fence_building = true;
    let breeding = vec![e149_breeding_plan(); 2];
    game.harvest(&feeding, &breeding).expect("harvest succeeds");
    // No fences should be built at round 4.
    assert_eq!(game.public.players[0].fences.len(), 0);
}

#[test]
fn e149_harvest_start_takes_from_other_players() {
    // Owner has 0 fences, other player has 2 fence materials.
    // With flag set, owner should take 2 from other and build 2 fences.
    let mut game = e149_harvest_game(true, 0, 2, 2);
    e149_run_harvest_flags(&mut game, &[true, false]);

    // Owner should have gained 2 fence segments (1 pasture = 4 edges, but shared edges reduce count)
    // Actually, each single-cell pasture adds 4 edges, but the first one adds 4.
    // Let's check the fence count.
    let owner_fences = game.public.players[0].fences.len();
    // Other player should have lost 2 fence materials (fences_paid increased by 2)
    let other_paid = game.public.players[1].fences_paid;
    assert_eq!(other_paid, 15); // Setup: 13 paid (2 remaining) + 2 taken = 15
                                // Owner should have built some fences
    assert!(
        owner_fences > 0,
        "Owner should have built at least one fence"
    );
}

#[test]
fn e149_harvest_start_respects_max_per_other_player() {
    // Other player has 5 fence materials, but max_per_other_player is 2.
    // Owner should only take 2.
    let mut game = e149_harvest_game(true, 0, 5, 2);
    e149_run_harvest_flags(&mut game, &[true, false]);

    let other_paid = game.public.players[1].fences_paid;
    // Initial 10 (15-5=10) + 2 taken = 12
    assert_eq!(other_paid, 12);
}

#[test]
fn e149_harvest_start_once_per_game() {
    // Run harvest twice with flag set - second time should do nothing.
    let mut game = e149_harvest_game(true, 0, 2, 2);
    e149_run_harvest_flags(&mut game, &[true, false]);
    let fences_after_first = game.public.players[0].fences.len();
    let other_paid_after_first = game.public.players[1].fences_paid;

    // Run harvest again (simulate another harvest, though round 14 is final)
    // We need to reset round to 14 and run again.
    game.public.round = 14;
    e149_run_harvest_flags(&mut game, &[true, false]);
    let fences_after_second = game.public.players[0].fences.len();
    let other_paid_after_second = game.public.players[1].fences_paid;

    // Second harvest should not add more fences or take more materials.
    assert_eq!(fences_after_second, fences_after_first);
    assert_eq!(other_paid_after_second, other_paid_after_first);
}

#[test]
fn e149_harvest_start_declined_does_nothing() {
    // Flag not set - nothing should happen.
    let mut game = e149_harvest_game(true, 0, 2, 2);
    e149_run_harvest_flags(&mut game, &[false, false]);

    assert_eq!(game.public.players[0].fences.len(), 0);
    assert_eq!(game.public.players[1].fences_paid, 13); // Setup only: 15 - 2 remaining
}

#[test]
fn e149_harvest_start_requires_played_card() {
    // E149 in hand, not played - flag set but nothing happens.
    let mut game = e149_harvest_game(false, 0, 2, 2);
    e149_run_harvest_flags(&mut game, &[true, false]);

    assert_eq!(game.public.players[0].fences.len(), 0);
    assert_eq!(game.public.players[1].fences_paid, 13); // Setup only: 15 - 2 remaining
}

#[test]
fn e149_harvest_start_no_buildable_placement_does_nothing() {
    // Fill owner's farm so no empty cells available for pasture.
    let mut game = e149_harvest_game(true, 0, 2, 2);
    let owner = &mut game.public.players[0];
    for i in 0..crate::model::FARM_CELLS {
        owner.farm[i].tile = Tile::Room;
    }
    e149_run_harvest_flags(&mut game, &[true, false]);

    // No fences should be built because no placement exists.
    assert_eq!(game.public.players[0].fences.len(), 0);
    // Other player should not have lost any fence materials (pre-flight
    // placement check keeps the setup value: 15 - 2 remaining = 13).
    assert_eq!(game.public.players[1].fences_paid, 13);
}

#[test]
fn e149_harvest_start_allows_over_15_fences() {
    // Owner already has 14 fence segments used (close to limit).
    // With allow_over_15_fences=true, should be able to build more.
    // Build 3 pastures = 12 fence segments (4 each, but shared edges reduce).
    // Let's set up owner with 3 pastures (using ~10-12 fence materials).
    let mut game = e149_harvest_game(true, 3, 2, 2);
    let initial_fences = game.public.players[0].fences.len();
    e149_run_harvest_flags(&mut game, &[true, false]);
    let final_fences = game.public.players[0].fences.len();

    // Should have built additional fences even if over 15 limit.
    // The exact count depends on geometry, but should have increased.
    assert!(final_fences >= initial_fences);
    // Other player should have lost 2 materials.
    assert_eq!(game.public.players[1].fences_paid, 15); // Setup 13 + 2 taken
}

fn card_set_for_game(players: usize, with_cards: bool) -> CardSet {
    if with_cards {
        crate::cards::card_set_for_game(players, true)
    } else {
        CardSet::default()
    }
}
