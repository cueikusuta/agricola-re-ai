//! Tests for the repeated-use "optional extra plow" cards B090/B091/A091/E019.
//!
//! Every test drives the real dispatch path (`dispatch_after_worker` + typed
//! pending resolution), so the assertions cover what actually changes state:
//! fields plowed, food charged only on accept, and the Grain Seeds occupancy
//! gate of B090.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_e_cards, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet,
};
use agricola_re_ai::model::{Config, Game, Good, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

const TARGET_CARDS: [&str; 4] = ["A091", "B090", "B091", "E019"];

fn target_pool() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.extend(verified_band_b_cards());
    definitions.extend(verified_band_e_cards());
    definitions.retain(|card| TARGET_CARDS.contains(&card.id.as_str()));
    CardSet { definitions }
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("FILLER_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    }
}

fn game_with_target_cards(seed: u64) -> Game {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, 2, true);
    let mut card_set = card_set_from_pool(&registry, &pool);
    for card in target_pool().definitions {
        if !card_set.definitions.iter().any(|c| c.id == card.id) {
            card_set.definitions.push(card);
        }
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .count();
        for i in count..14 {
            card_set.definitions.push(filler_card(kind, i));
        }
    }
    card_set.validate(2).expect("card set is valid");
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .expect("game builds")
}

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

fn setup(card_id: &str) -> (Game, usize) {
    let mut game = game_with_target_cards(7);
    let owner = game.public.active_player;
    move_card_to_played_area(&mut game, owner, card_id);
    (game, owner)
}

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

fn stamp_and_resolve(game: &mut Game, resolution: PendingResolution) -> Result<Transition, String> {
    let hash = game.state_hash();
    if let Some(pending) = game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    game.resolve_pending_and_resume(resolution)
}

fn plow_sites(game: &Game) -> Vec<usize> {
    match &game.pending().expect("a pending decision").kind {
        PendingKind::PlowFields { valid_sites, .. } => valid_sites.clone(),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

#[test]
fn cards_are_reachable_and_carry_the_printed_shape() {
    let registry = build_default_registry().expect("default registry builds");
    for id in TARGET_CARDS {
        assert!(registry.card_id(id).is_some(), "{id} must be registered");
    }
    let pool = target_pool();
    let b091 = pool.definition("B091").expect("B091 definition");
    assert_eq!(b091.kind, CardKind::Occupation);
    assert_eq!(b091.points, 0);
    let b090 = pool.definition("B090").expect("B090 definition");
    assert!(b090.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkerSpaceOptionalPlow {
            requires_occupied_space: Some(Space::GrainSeeds),
            ..
        }
    )));
    let a091 = pool.definition("A091").expect("A091 definition");
    assert!(a091.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkerSpaceOptionalPlow {
            cost: Some((Good::Food, 3)),
            ..
        }
    )));
    let e019 = pool.definition("E019").expect("E019 definition");
    assert_eq!(e019.kind, CardKind::MinorImprovement);
    assert_eq!(e019.cost, vec![(Good::Wood, 1)]);
    assert_eq!(e019.points, 1);
    assert!(e019.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(3),
        }
    )));
}

#[test]
fn b091_plows_one_extra_field_on_day_laborer() {
    let (mut game, owner) = setup("B091");
    let transition = dispatch_aw(&mut game, owner, Space::DayLaborer, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let sites = plow_sites(&game);
    assert!(!sites.is_empty());
    let before = field_count(&game, owner);
    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(field_count(&game, owner), before + 1);
    assert!(matches!(
        game.public.players[owner].farm[sites[0]].tile,
        Tile::Field { .. }
    ));
}

#[test]
fn b091_is_silent_on_other_worker_spaces() {
    let (mut game, owner) = setup("B091");
    let transition = dispatch_aw(&mut game, owner, Space::Forest, 0).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
}

#[test]
fn b090_needs_grain_seeds_occupied() {
    let (mut game, owner) = setup("B090");
    // Grain Seeds not yet occupied this round: no trigger.
    let transition = dispatch_aw(&mut game, owner, Space::Cultivation, 0).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());

    // With Grain Seeds occupied, the same Cultivation use offers the plow.
    game.public.used.insert(Space::GrainSeeds);
    let transition = dispatch_aw(&mut game, owner, Space::Cultivation, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let before = field_count(&game, owner);
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(field_count(&game, owner), before + 1);
}

#[test]
fn a091_requires_three_food_before_offering() {
    let (mut game, owner) = setup("A091");
    game.public.players[owner].supply.set(Good::Food, 2);
    let transition = dispatch_aw(&mut game, owner, Space::Forest, 0).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[owner].supply.food, 2);
}

#[test]
fn a091_pays_food_only_when_the_plow_is_accepted() {
    let (mut game, owner) = setup("A091");
    game.public.players[owner].supply.set(Good::Food, 3);
    let transition = dispatch_aw(&mut game, owner, Space::Forest, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let before = field_count(&game, owner);

    // Declining the optional effect must not charge the food.
    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(game.public.players[owner].supply.food, 3);
    assert_eq!(field_count(&game, owner), before);

    // Accepting charges exactly 3 food and plows one field.
    let transition = dispatch_aw(&mut game, owner, Space::Forest, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 0);
    assert_eq!(field_count(&game, owner), before + 1);
}

#[test]
fn e019_charges_two_food_for_the_extra_field() {
    let (mut game, owner) = setup("E019");
    game.public.players[owner].supply.set(Good::Food, 2);
    let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let before = field_count(&game, owner);
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 0);
    assert_eq!(field_count(&game, owner), before + 1);
}

#[test]
fn e019_is_silent_below_two_food() {
    let (mut game, owner) = setup("E019");
    game.public.players[owner].supply.set(Good::Food, 1);
    let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[owner].supply.food, 1);
}

#[test]
fn repeated_use_keeps_offering_the_plow() {
    // Unlike A018 (once per game), B091 fires on every Day Laborer use and
    // never consumes a per-game counter.
    let (mut game, owner) = setup("B091");
    for _ in 0..2 {
        let transition = dispatch_aw(&mut game, owner, Space::DayLaborer, 0).unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        stamp_and_resolve(
            &mut game,
            PendingResolution::PlowFields {
                site_indices: vec![0],
            },
        )
        .unwrap();
    }
    assert_eq!(field_count(&game, owner), 2);
    assert_eq!(game.public.card_uses_game.get("B091"), None);
}
