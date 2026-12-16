//! B134 名家録の編纂者 (Housebook Master): after the owner's renovation to
//! the stone house, the round decides the payout — rounds 1-11 grant 3 food
//! and 3 bonus points, round 12 grants 2/2, round 13 grants 1/1, later
//! rounds grant nothing. A wood->clay renovation never fires. 2p ineligible
//! (spec eligibility "2": "no" -> the B142/B144 MinimumPlayers(3)
//! prerequisite keeps it out of the 2-player pool).
//!
//! Dispatcher cases pin the contract table (data/bga-card-tests/B134.json:
//! B134-round11/12/13/14 + B134-clay-renovation, plus the round-10 lower
//! boundary of the 1-11 row). Engine cases drive the real HouseRedevelopment
//! renovate action end-to-end so actual reachability stays proven.

use agricola_re_ai::card_events::dispatch_after_clay_construction;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_b_cards, CardKind, CardSet, CardState,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Player, RoundCard, Space};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_b134() -> CardSet {
    CardSet {
        definitions: verified_band_b_cards()
            .into_iter()
            .filter(|card| card.id == "B134")
            .collect(),
    }
}

/// Dispatch the ClayConstruction After scan for seat 0, whose house just
/// changed from `previous_house` to `house`, at `round`. The seat holds B134.
fn dispatch_stone_renovation(house: House, previous_house: House, round: u8) -> Player {
    let set = set_with_b134();
    let mut players = vec![Player::new(0, 0)];
    {
        let p = &mut players[0];
        p.played_cards.push("B134".to_string());
        p.house = house;
    }
    let mut previous = Player::new(0, 0);
    previous.house = previous_house;
    let mut cards = CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    dispatch_after_clay_construction(
        &set,
        0,
        &previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_after_clay_construction must succeed");
    players.remove(0)
}

fn assert_gain(p: &Player, food: u32, points: i32, context: &str) {
    assert_eq!(
        p.supply.food, food,
        "{context}: food delta must match the printed round row"
    );
    assert_eq!(
        p.bonus_points, points,
        "{context}: bonus-point delta must match the printed round row"
    );
}

// --- Contract B134-round11 (round 11 -> 3 food + 3 points) ---
#[test]
fn b134_round11_clay_to_stone_grants_three_food_and_three_points() {
    let p = dispatch_stone_renovation(House::Stone, House::Clay, 11);
    assert_gain(&p, 3, 3, "round 11");
    assert_eq!(p.house, House::Stone);
}

// --- Round-10 boundary of the 1-11 row: still 3 food + 3 points ---
#[test]
fn b134_round10_still_grants_three_food_and_three_points() {
    let p = dispatch_stone_renovation(House::Stone, House::Clay, 10);
    assert_gain(&p, 3, 3, "round 10");
}

// --- Contract B134-round12 (round 12 -> 2 food + 2 points) ---
#[test]
fn b134_round12_grants_two_food_and_two_points() {
    let p = dispatch_stone_renovation(House::Stone, House::Clay, 12);
    assert_gain(&p, 2, 2, "round 12");
}

// --- Contract B134-round13 (round 13 -> 1 food + 1 point) ---
#[test]
fn b134_round13_grants_one_food_and_one_point() {
    let p = dispatch_stone_renovation(House::Stone, House::Clay, 13);
    assert_gain(&p, 1, 1, "round 13");
}

// --- Contract B134-round14 (round 14 grants nothing) ---
#[test]
fn b134_round14_grants_nothing() {
    let p = dispatch_stone_renovation(House::Stone, House::Clay, 14);
    assert_gain(&p, 0, 0, "round 14");
}

// --- Contract B134-clay-renovation (wood->clay never fires) ---
#[test]
fn b134_clay_renovation_never_fires() {
    let p = dispatch_stone_renovation(House::Clay, House::Wood, 11);
    assert_gain(&p, 0, 0, "wood->clay renovation");
}

// --- 2p ineligibility + 3p availability in the registry pools ---
#[test]
fn b134_pool_eligibility_follows_the_spec() {
    assert!(
        card_set_for_game(2, true).definition("B134").is_none(),
        "B134 is 2p-ineligible (spec eligibility 2:no) and must stay out of the 2p pool"
    );
    assert!(
        card_set_for_game(3, true).definition("B134").is_some(),
        "B134 must join the 3p registry set"
    );
    assert!(
        card_set_for_game(4, true).definition("B134").is_some(),
        "B134 must join the 4p registry set"
    );
}

// --- Definition shape mirrors data/bga-card-specs/B134.json ---
#[test]
fn b134_definition_shape_matches_the_spec() {
    use agricola_re_ai::cards::CardEffect;
    let card = verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B134")
        .expect("B134 must be defined in verified_band_b_cards");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "occupations carry no individual cost");
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects.len(),
        4,
        "one MinimumPlayers(3) prerequisite + three round rows"
    );
    assert!(matches!(
        &card.effects[0],
        CardEffect::Prerequisite {
            rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(3)
        }
    ));
    let rows: Vec<(u8, u8, u32, u32)> = card.effects[1..]
        .iter()
        .map(|effect| match effect {
            CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                min_round,
                max_round,
                food,
                points,
            } => (*min_round, *max_round, *food, *points),
            other => panic!("unexpected effect on B134: {other:?}"),
        })
        .collect();
    assert_eq!(
        rows,
        vec![(1, 11, 3, 3), (12, 12, 2, 2), (13, 13, 1, 1)],
        "the three rows must partition the round axis exactly as the spec JSON"
    );
}

// --- Engine-level helpers ---

fn engine_game_with_b134() -> Game {
    let config = Config {
        players: 3,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, card_set_for_game(3, true))
        .expect("3p game with the registry set");
    // Zone surgery that keeps the location invariant (undealt | hand |
    // played area): B134 moves from wherever the deal put it (undealt deck or
    // a hand) into seat 0's played area, exactly one zone.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "B134");
    }
    game.cards.undealt.retain(|id| id != "B134");
    game.public.players[0].played_cards.push("B134".to_string());
    game
}

/// Reveal the HouseRedevelopment round card at round 1 (same deck surgery as
/// the renovation-followup lib tests) so the renovate action is legal all game.
fn reveal_house_redevelopment(game: &mut Game) {
    if game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        return;
    }
    let index = game
        .hidden_round_deck
        .iter()
        .position(|&card| card == RoundCard::HouseRedevelopment)
        .expect("HouseRedevelopment must exist in the round deck");
    let original = game.public.revealed[0];
    game.hidden_round_deck[index] = original;
    game.public.revealed[0] = RoundCard::HouseRedevelopment;
}

fn renovate_clay_to_stone(game: &mut Game) {
    {
        let p = &mut game.public.players[0];
        p.house = House::Clay;
        p.supply.reed = 5;
        p.supply.stone = 5;
    }
    game.public.active_player = 0;
    assert!(
        game.legal_spaces().contains(&Space::HouseRedevelopment),
        "HouseRedevelopment must be revealed and legal"
    );
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("clay->stone renovation must be legal");
}

/// End-to-end: renovate to stone in round 11 with B134 played — 3 food + 3
/// bonus points through the real action path, owner only.
#[test]
fn b134_engine_round11_renovation_grants_three_food_and_three_points() {
    let mut game = engine_game_with_b134();
    reveal_house_redevelopment(&mut game);
    while game.public.round < 11 {
        game.start_round().expect("advance round");
    }
    let food_before = game.public.players[0].supply.food;
    renovate_clay_to_stone(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Stone);
    assert_eq!(
        p.supply.food,
        food_before + 3,
        "round-11 stone renovation must grant 3 food"
    );
    assert_eq!(
        p.bonus_points, 3,
        "round-11 stone renovation must grant 3 bonus points"
    );
    assert_eq!(
        game.public.players[1].bonus_points, 0,
        "a seat without B134 must gain nothing"
    );
    game.validate().expect("state stays valid");
}

/// End-to-end boundary: the same action in round 14 grants nothing.
#[test]
fn b134_engine_round14_renovation_grants_nothing() {
    let mut game = engine_game_with_b134();
    reveal_house_redevelopment(&mut game);
    while game.public.round < 14 {
        game.start_round().expect("advance round");
    }
    let food_before = game.public.players[0].supply.food;
    renovate_clay_to_stone(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Stone);
    assert_eq!(
        p.supply.food, food_before,
        "round-14 stone renovation must grant no food"
    );
    assert_eq!(
        p.bonus_points, 0,
        "round-14 stone renovation must grant no bonus points"
    );
    game.validate().expect("state stays valid");
}
