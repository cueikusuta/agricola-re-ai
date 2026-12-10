//! Tests for B059 食料箱 (Food Chest) through the real engine paths.
//!
//! Covered per the spec test contract (`data/bga-card-tests/B059.json`):
//! - registry reachability (B059 resolves via `build_default_registry`)
//! - B059-normal: the Major Improvement action space grants food 4 and pays wood 1
//! - B059-other: the Meeting Place minor-improvement action grants food 2
//! - the family-growth route (`GrowWithMinor`) also grants food 2
//! - a card-granted minor-improvement action (`RoundSpaceGrantedAction::MinorImprovement`)
//!   grants food 2 (not 4), matching B059's printed text
//! - other spaces (a plain worker placement) grant nothing
//! - resume/replay: save/load and full replay reproduce the exact state hash
//!   and food count without granting the effect twice

use agricola_re_ai::cards::{
    verified_band_b_cards, CardEffect, CardKind, CardSet, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Config, Game, RoundCard, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

fn b059_definition() -> agricola_re_ai::cards::CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|c| c.id == "B059")
        .expect("B059 must be defined in verified_band_b_cards")
}

/// Verified two-player preset plus the B059 definition appended.
fn set_with_b059() -> CardSet {
    let mut set = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    set.definitions.push(b059_definition());
    set
}

/// Move B059 to exactly one location (a hand, or a played area for
/// `into_play`), keeping the card partition valid.
fn relocate_b059(game: &mut Game, into_play: bool) {
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B059");
    }
    game.cards.undealt.retain(|id| id != "B059");
    if into_play {
        game.public.players[0].played_cards.push("B059".to_owned());
    } else {
        game.cards.hands[0].push("B059".to_owned());
    }
}

/// A two-player fixed-seed game with round 1 started (`Game::with_cards`
/// already calls `start_round()`).
fn fresh_game() -> (Game, CardSet) {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let mut game = Game::with_cards(config, set.clone()).unwrap();
    if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
        game.public.revealed.push(RoundCard::MajorImprovement);
    }
    relocate_b059(&mut game, false);
    game.public.active_player = 0;
    (game, set)
}

#[test]
fn b059_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry
        .card_id("B059")
        .expect("B059 must be registered (band B pool)");
    let definition = registry
        .get(card_id)
        .expect("registered B059 resolves")
        .to_card_definition();
    assert_eq!(
        definition.kind,
        agricola_re_ai::cards::CardKind::MinorImprovement
    );
    assert_eq!(
        definition.cost,
        vec![(agricola_re_ai::model::Good::Wood, 1)]
    );
    assert_eq!(definition.points, 0);
}

/// B059-normal: the Major Improvement action space grants 4 food and pays wood 1.
#[test]
fn b059_major_improvement_action_grants_four_food() {
    let (mut game, _set) = fresh_game();
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via the Major Improvement action");

    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food, 4,
        "the Major Improvement action grants 4 food"
    );
    assert_eq!(p.supply.wood, 0, "cost wood 1 is paid");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
    assert!(!game.cards.hands[0].iter().any(|id| id == "B059"));
}

/// B059-other: the Meeting Place minor-improvement action grants 2 food.
#[test]
fn b059_meeting_place_action_grants_two_food() {
    let (mut game, _set) = fresh_game();
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via the Meeting Place minor-improvement action");

    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food, 2,
        "the Meeting Place action grants the other_amount (2 food)"
    );
    assert_eq!(p.supply.wood, 0, "cost wood 1 is paid");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
}

/// Family growth with a minor from hand also resolves the non-major branch: 2 food.
#[test]
fn b059_family_growth_with_minor_grants_two_food() {
    let (mut game, _set) = fresh_game();
    if !game
        .public
        .revealed
        .contains(&RoundCard::FamilyGrowthWithRoom)
    {
        game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
    }
    game.public.players[0].extra_housing = 1;
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 0;
    let family_before = game.public.players[0].family;

    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "B059".to_owned(),
        },
    })
    .expect("B059 play via family growth");

    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 2, "the family-growth route grants 2 food");
    assert_eq!(p.supply.wood, 0, "cost wood 1 is paid");
    assert_eq!(p.family, family_before + 1, "the family grew by one");
    assert!(p.played_cards.iter().any(|id| id == "B059"));
}

/// Card-granted minor-improvement action (`RoundSpaceGrantedAction::MinorImprovement`)
/// is NOT the board's Major Improvement action space, so B059 grants 2 food (not 4).
#[test]
fn b059_round_space_granted_minor_improvement_grants_two_food() {
    let mut set = set_with_b059();
    // Configure an occupation in seat 0's hand to schedule a round-2 delivery
    // granting a Minor Improvement action (same mechanism as B096).
    let granter_id = set
        .definitions
        .iter()
        .find(|c| c.kind == CardKind::Occupation)
        .expect("preset must have an occupation")
        .id
        .clone();
    {
        let granter = set
            .definitions
            .iter_mut()
            .find(|c| c.id == granter_id)
            .unwrap();
        granter.cost.clear();
        granter.effects = vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![1]),
            payloads: vec![RoundSpacePayload::Good {
                good: agricola_re_ai::model::Good::Wood,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            }),
            from_supply: false,
        }];
    }

    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let hands = hands_with_b059(&set);
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("setup with granter and B059 in seat 0 hand");

    // Round 1: seat 0 plays the granter occupation on Lessons, scheduling the
    // round-2 delivery (1 wood + MinorImprovement granted action).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: granter_id,
        },
    })
    .expect("play granter occupation in round 1");

    // Finish round 1 placements so round 2 starts and pauses on the delivery.
    while !game.has_pending() {
        let legal = game.legal_spaces();
        let space = first_plain_space(&legal);
        game.apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .expect("finish round 1");
    }

    let food_before = game.public.players[0].supply.food;
    let wood_before = game.public.players[0].supply.wood;
    let transition = game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: "B059".to_owned(),
            }),
        })
        .expect("resolve granted MinorImprovement with B059");
    assert!(matches!(transition, Transition::Completed));

    let p = &game.public.players[0];
    assert!(p.played_cards.iter().any(|id| id == "B059"));
    // Delivery granted 1 wood, and B059 paid 1 wood -> net 0 wood change.
    assert_eq!(p.supply.wood, wood_before, "delivery wood 1 pays B059 cost");
    // Granted MinorImprovement is NOT the Major Improvement action space -> +2 food.
    assert_eq!(
        p.supply.food,
        food_before + 2,
        "card-granted MinorImprovement must grant 2 food, not 4"
    );

    let replayed = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay granted-action B059 game");
    assert_eq!(replayed.state_hash(), game.state_hash());
    assert_eq!(replayed.public.players[0].supply.food, p.supply.food);
}

/// Other spaces must not fire the on-play gain: a plain worker placement
/// (Forest) grants no B059 food even with the card already played.
#[test]
fn b059_not_triggered_by_other_spaces() {
    let (mut game, _set) = fresh_game();
    relocate_b059(&mut game, true);
    game.public.players[0].supply.food = 0;

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("a plain forest placement must be legal");

    let p = &game.public.players[0];
    assert_eq!(
        p.supply.wood, 3,
        "the forest grants its round-1 3 wood (unrelated to B059)"
    );
    assert_eq!(p.supply.food, 0, "B059 grants nothing on other spaces");
}

/// Explicit initial hands put B059 in seat 0 hand without changing any
/// post-setup state outside the action log.
fn hands_with_b059(set: &CardSet) -> Vec<Vec<String>> {
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B059")
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 14 && minors.len() >= 13);

    let mut seat_zero = occupations[..7].to_vec();
    seat_zero.push("B059".to_owned());
    seat_zero.extend_from_slice(&minors[..6]);
    let seat_one = [occupations[7..14].to_vec(), minors[6..13].to_vec()].concat();
    vec![seat_zero, seat_one]
}

fn game_with_b059() -> (Config, CardSet, Vec<Vec<String>>, Game) {
    let config = Config {
        players: 2,
        seed: 2,
        additional_action_space_enabled: false,
    };
    let set = set_with_b059();
    let hands = hands_with_b059(&set);
    let game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .expect("game setup with B059 in seat 0 hand");
    (config, set, hands, game)
}

const PLAIN_SPACES: [Space; 7] = [
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::Fishing,
    Space::DayLaborer,
    Space::GrainSeeds,
    Space::VegetableSeeds,
];

fn first_plain_space(legal: &[Space]) -> Space {
    PLAIN_SPACES
        .iter()
        .copied()
        .find(|space| legal.contains(space))
        .expect("at least one detail-free space must be legal")
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

fn seat_zero_action(game: &Game, legal: &[Space]) -> Action {
    let player = &game.public.players[0];
    let b059_played = player.played_cards.iter().any(|id| id == "B059");

    if !b059_played && player.supply.wood < 1 && legal.contains(&Space::Forest) {
        return Action {
            space: Space::Forest,
            detail: Detail::None,
        };
    }

    if !b059_played && player.supply.wood >= 1 && legal.contains(&Space::MajorImprovement) {
        return Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "B059".to_owned(),
            },
        };
    }

    if player.supply.food < 4 && legal.contains(&Space::DayLaborer) {
        return place_day_laborer();
    }

    Action {
        space: first_plain_space(legal),
        detail: Detail::None,
    }
}

fn seat_one_action(game: &Game, legal: &[Space]) -> Action {
    if game.public.players[1].supply.food < 4 && legal.contains(&Space::DayLaborer) {
        return place_day_laborer();
    }
    Action {
        space: first_plain_space(legal),
        detail: Detail::None,
    }
}

fn apply_recorded(game: &mut Game) {
    let legal = game.legal_spaces();
    assert!(!legal.is_empty(), "a legal placement must exist");
    let action = if game.public.active_player == 0 {
        seat_zero_action(game, &legal)
    } else {
        seat_one_action(game, &legal)
    };
    game.apply(action)
        .expect("scripted placement must be legal");
    assert!(
        !game.has_pending(),
        "B059 must not create a pending decision"
    );
}

fn drive_to_finished(game: &mut Game) {
    for _ in 0..200 {
        if game.public.finished {
            return;
        }
        apply_recorded(game);
    }
    panic!("recorded drive never reached the final harvest");
}

/// Real resume/replay proof: B059 is played through the Major Improvement
/// action space with legal recorded actions only. Save/load and full replay
/// reproduce the exact state hash and food count without double-granting.
#[test]
fn b059_major_improvement_grant_survives_resume_without_double_count() {
    let (config, set, hands, mut game) = game_with_b059();
    let initial_food = game.public.players[0].supply.food;

    let mut plays = 0;
    let mut wood_before_play = 0;
    while !game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059")
    {
        assert!(plays < 200, "B059 was never played");
        plays += 1;
        assert!(
            !game.public.finished,
            "the game ended before B059 could be played"
        );
        wood_before_play = game.public.players[0].supply.wood;
        apply_recorded(&mut game);
    }
    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food,
        initial_food + 4,
        "the Major Improvement action grants 4 food exactly once on top of the setup value"
    );
    assert_eq!(
        p.supply.wood,
        wood_before_play - 1,
        "cost wood 1 is paid from the wood secured by recorded placements"
    );
    let grant_food = p.supply.food;

    let grant_hash = game.state_hash();
    let grant_loaded = Game::load_json(&game.save_json().expect("save after grant"))
        .expect("post-grant game must resume");
    assert_eq!(grant_loaded.state_hash(), grant_hash);
    assert_eq!(grant_loaded.public.players[0].supply.food, grant_food);
    assert!(grant_loaded.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));

    let grant_replayed = Game::replay_with_setup_and_start_player(
        config.clone(),
        set.clone(),
        Some(hands.clone()),
        Some(0),
        &game.log.events,
    )
    .expect("recorded B059 game must replay up to the grant");
    assert_eq!(grant_replayed.state_hash(), grant_hash);
    assert_eq!(grant_replayed.public.players[0].supply.food, grant_food);
    assert!(grant_replayed.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));

    drive_to_finished(&mut game);
    assert!(game.public.finished, "drive must reach the final harvest");
    assert_eq!(game.public.round, 14);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));

    let final_hash = game.state_hash();
    let final_food = game.public.players[0].supply.food;

    let loaded = Game::load_json(&game.save_json().expect("save recorded game"))
        .expect("saved game must resume");
    assert_eq!(loaded.state_hash(), final_hash);
    assert_eq!(loaded.public.players[0].supply.food, final_food);
    assert!(loaded.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));

    let replayed = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("recorded B059 game must replay");
    assert_eq!(replayed.state_hash(), final_hash);
    assert_eq!(replayed.public.players[0].supply.food, final_food);
    assert!(replayed.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "B059"));
}
