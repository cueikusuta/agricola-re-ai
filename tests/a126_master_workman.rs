//! A126 熟練職人 (Master Workman): immediately before using an action space
//! in rounds 1-4, gain 1 of a round-specific resource (1=wood, 2=clay,
//! 3=reed, 4=stone).
//!
//! Implementation reuses the existing `BeforeWorkerSpaceGain` foundation
//! (one effect per round); no new effect variant or dispatcher change was
//! needed. Mirrors `data/bga-card-tests/A126.json`
//! (A126-round1 / A126-round4 / A126-not-triggered).

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::registry::build_default_registry;

fn a126_definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A126")
        .expect("A126 must be defined in verified_band_a_cards")
}

fn game_with_a126(round: u8) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.push(a126_definition());
    // Seat 0's starting hand must be 7 occupations + 7 minor improvements;
    // A126 itself is placed in the played area directly (no on-play effect).
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "A126")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() >= 14 && minors.len() >= 14, "base set must offer 14 occupations and 14 minor improvements");
    let mut seat0: Vec<String> = occupations[..7].to_vec();
    seat0.extend_from_slice(&minors[..7]);
    let mut seat1: Vec<String> = occupations[7..14].to_vec();
    seat1.extend_from_slice(&minors[7..14]);
    let hands = vec![seat0, seat1];
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        set.clone(),
        hands.clone(),
        0,
    )
    .expect("game setup with A126");
    game.public.round = round;
    game.public.players[0].played_cards.push("A126".to_owned());
    game
}

fn use_day_laborer(game: &mut Game) {
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("DayLaborer must be legal and resolve without a pending decision");
}

#[test]
fn a126_definition_uses_existing_before_worker_gain_vocabulary() {
    let card = a126_definition();
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);

    let mut found = [false; 4];
    for effect in &card.effects {
        if let CardEffect::BeforeWorkerSpaceGain { rounds, good, amount } = effect {
            if rounds == &[1] && *good == Good::Wood && *amount == 1 {
                found[0] = true;
            }
            if rounds == &[2] && *good == Good::Clay && *amount == 1 {
                found[1] = true;
            }
            if rounds == &[3] && *good == Good::Reed && *amount == 1 {
                found[2] = true;
            }
            if rounds == &[4] && *good == Good::Stone && *amount == 1 {
                found[3] = true;
            }
        }
    }
    assert!(
        found.iter().all(|&x| x),
        "expected BeforeWorkerSpaceGain for rounds 1=wood, 2=clay, 3=reed, 4=stone"
    );

    let registry = build_default_registry().expect("default registry builds");
    let registered = registry
        .get_by_external("A126")
        .expect("A126 must be reachable through the registry");
    assert_eq!(registered.to_card_definition(), card);
}

// A126-round1: round 1 + action space use -> gain 1 wood.
#[test]
fn a126_round1_grants_wood_before_worker() {
    let mut game = game_with_a126(1);
    let before = game.public.players[0].supply.wood;
    use_day_laborer(&mut game);
    assert_eq!(
        game.public.players[0].supply.wood,
        before + 1,
        "A126 grants 1 wood before using an action space in round 1"
    );
    assert!(!game.has_pending());
}

// A126-round4: round 4 + action space use -> gain 1 stone.
#[test]
fn a126_round4_grants_stone_before_worker() {
    let mut game = game_with_a126(4);
    let before = game.public.players[0].supply.stone;
    use_day_laborer(&mut game);
    assert_eq!(
        game.public.players[0].supply.stone,
        before + 1,
        "A126 grants 1 stone before using an action space in round 4"
    );
    assert!(!game.has_pending());
}

// A126-not-triggered: round 5 -> nothing granted.
#[test]
fn a126_round5_not_triggered() {
    let mut game = game_with_a126(5);
    let before_wood = game.public.players[0].supply.wood;
    let before_stone = game.public.players[0].supply.stone;
    use_day_laborer(&mut game);
    assert_eq!(
        game.public.players[0].supply.wood,
        before_wood,
        "A126 must not grant in round 5"
    );
    assert_eq!(
        game.public.players[0].supply.stone,
        before_stone,
        "A126 must not grant in round 5"
    );
    assert!(!game.has_pending());
}

#[test]
fn a126_is_part_of_verified_card_set() {
    let set: CardSet = CardSet {
        definitions: vec![a126_definition()],
    };
    assert!(set.definition("A126").is_some());
    let _ = build_default_registry();
}
