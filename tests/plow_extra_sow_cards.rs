//! Scenario tests for C090 畑番 / C091 耕作の英雄 / D090 鋤鍛冶 (repeated-use
//! optional extra plow, commonised with PR #558's A091/B090/B091/E019 pattern)
//! and D112 若い農夫 (Major Improvement: +1 grain, then a Sow action).
//!
//! A090 鋤職人 and A094 怠惰な種まき are intentionally NOT covered here: A090
//! needs a round-start field-location decision channel and A094 needs the
//! before-sow / sow-declined trigger point, both of which are foundation work
//! in progress by other workers (see the PR body).

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, CardDefinition, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::model::{Config, Game, Good, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

const TARGET_CARDS: [&str; 4] = ["C090", "C091", "D090", "D112"];

fn target_pool() -> CardSet {
    let mut definitions = verified_band_c_cards();
    definitions.extend(verified_band_d_cards());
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
    let pool = CardPool::new(&registry, 2);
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
    worker_ordinal: u8,
) -> Result<Transition, String> {
    let previous = game.public.players[player].clone();
    dispatch_after_worker_with_previous(
        &game.card_set,
        player,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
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
        Some(previous),
        None,
        None,
        worker_ordinal,
        game.public.revealed.clone(),
    )
}

fn stamp_and_resolve(game: &mut Game, resolution: PendingResolution) -> Result<Transition, String> {
    let hash = game.state_hash();
    if let Some(pending) = game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    game.resolve_pending_and_resume(resolution)
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

#[test]
fn cards_are_registered_with_printed_shape() {
    let registry = build_default_registry().expect("default registry builds");
    for id in TARGET_CARDS {
        assert!(registry.card_id(id).is_some(), "{id} must be registered");
    }
    let pool = target_pool();
    for id in TARGET_CARDS {
        let card = pool.definition(id).expect("definition");
        assert_eq!(card.kind, CardKind::Occupation, "{id}");
        assert!(card.cost.is_empty(), "{id}");
        assert_eq!(card.points, 0, "{id}");
    }
    let c091 = pool.definition("C091").unwrap();
    assert!(c091.effects.iter().any(|e| matches!(
        e,
        CardEffect::AfterWorkerSpaceOptionalPlow {
            cost: Some((Good::Food, 1)),
            first_person_only: true,
            ..
        }
    )));
    let d112 = pool.definition("D112").unwrap();
    assert!(d112.effects.iter().any(|e| matches!(
        e,
        CardEffect::AfterWorkerSpaceGrantSowOnSpace {
            space: Space::MajorImprovement
        }
    )));
}

#[test]
fn c090_plows_extra_field_on_grain_seeds_without_cost() {
    let (mut game, owner) = setup("C090");
    let transition = dispatch_aw(&mut game, owner, Space::GrainSeeds, 2).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    match &game.pending().expect("pending").kind {
        PendingKind::PlowFields {
            source_card, cost, ..
        } => {
            assert_eq!(source_card, "C090");
            assert_eq!(*cost, None);
        }
        other => panic!("expected PlowFields, got {other:?}"),
    }
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(field_count(&game, owner), 1);

    // Silent on other spaces.
    let (mut game, owner) = setup("C090");
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 1).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
}

#[test]
fn d090_pays_food_only_when_accepted_and_repeats() {
    let (mut game, owner) = setup("D090");
    game.public.players[owner].supply.set(Good::Food, 2);
    // Decline: no payment, no field.
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 2).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 2);
    assert_eq!(field_count(&game, owner), 0);
    // Accept twice (Cultivation too): 1 food each, 1 field each.
    for space in [Space::Cultivation, Space::Farmland] {
        let transition = dispatch_aw(&mut game, owner, space, 2).unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        stamp_and_resolve(
            &mut game,
            PendingResolution::PlowFields {
                site_indices: vec![0],
            },
        )
        .unwrap();
    }
    assert_eq!(game.public.players[owner].supply.food, 0);
    assert_eq!(field_count(&game, owner), 2);
    // No food: no offer.
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 1).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
}

#[test]
fn c091_only_fires_for_first_person_of_round() {
    // Second person: no trigger even with food.
    let (mut game, owner) = setup("C091");
    game.public.players[owner].supply.set(Good::Food, 1);
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 2).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[owner].supply.food, 1);

    // First person on Cultivation: pay 1 food, plow 1 extra.
    let (mut game, owner) = setup("C091");
    game.public.players[owner].supply.set(Good::Food, 1);
    let transition = dispatch_aw(&mut game, owner, Space::Cultivation, 1).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(game.public.players[owner].supply.food, 0);
    assert_eq!(field_count(&game, owner), 1);
}

#[test]
fn d112_gains_grain_and_grants_sow_on_major_improvement() {
    let (mut game, owner) = setup("D112");
    // An empty field makes the sow grant meaningful (can_sow with the grain).
    game.public.players[owner].farm[0].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let grain_before = game.public.players[owner].supply.grain;
    let transition = dispatch_aw(&mut game, owner, Space::MajorImprovement, 1).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(game.public.players[owner].supply.grain, grain_before + 1);
    assert!(
        game.public.players[owner]
            .granted_actions
            .iter()
            .any(|a| a.kind == "sow" && a.source_card == "D112"),
        "D112 must grant a sow action"
    );

    // Minor-improvement-style spaces do not trigger: Day Laborer is silent.
    let (mut game, owner) = setup("D112");
    let grain_before = game.public.players[owner].supply.grain;
    dispatch_aw(&mut game, owner, Space::DayLaborer, 1).unwrap();
    assert_eq!(game.public.players[owner].supply.grain, grain_before);
    assert!(game.public.players[owner].granted_actions.is_empty());
}

#[test]
fn a018_real_saved_game_use_must_match_logged_replay() {
    use agricola_re_ai::cards::{card_set_for_game, verified_after_worker_space_cards};
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::neighbors;

    let mut set = card_set_for_game(2, true);
    // Match the existing logged A018 scenario: include the unchanged
    // production definition in the dealt test set if the pool omits it.
    if set.definition("A018").is_none() {
        let card = verified_after_worker_space_cards()
            .into_iter()
            .find(|card| card.id == "A018")
            .unwrap();
        set.definitions.push(card);
    }
    let featured = ["A018", "A111", "C120"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 18,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    let occupation = |card: &str| Detail::PlayOccupation {
        card_id: card.into(),
    };
    work(&mut game, 0, Space::Lessons, occupation("A111"));
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Lessons, occupation("C120"));
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 3);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A018".into(),
        },
    );
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        })
        .unwrap()
    else {
        panic!("A018 must offer its two extra fields");
    };
    assert!(matches!(
        &offer.kind,
        PendingKind::PlowFields {
            source_card,
            amount: 2,
            once_per_game: true,
            ..
        } if source_card == "A018"
    ));
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0, 1],
    })
    .unwrap();
    assert_eq!(game.public.players[0].farm_fields(), 3);
    assert_eq!(game.public.card_uses_game.get("A018"), Some(&1));
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    let mut forged = game.clone();
    assert_eq!(forged.public.card_uses_game.remove("A018"), Some(1));
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved A018 game use"), "{error}");

    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 5);
    let farm = &game.public.players[0].farm;
    let site = (0..farm.len())
        .find(|&cell| {
            matches!(farm[cell].tile, Tile::Empty)
                && !farm[cell].stable
                && neighbors(cell)
                    .iter()
                    .any(|&next| matches!(farm[next].tile, Tile::Field { .. }))
        })
        .unwrap();
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: site },
        })
        .unwrap();
    assert!(!matches!(
        transition,
        Transition::Paused(ref offer)
            if matches!(&offer.kind, PendingKind::PlowFields { source_card, .. } if source_card == "A018")
    ));
    assert_eq!(game.public.players[0].farm_fields(), 4);
    assert_eq!(game.public.card_uses_game.get("A018"), Some(&1));
}
