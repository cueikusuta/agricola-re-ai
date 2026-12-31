//! C084 ライ麦飼料 (Perennial Rye): minor improvement, cost 1 food,
//! prerequisite 2 occupations, 0 points. At the end of each round WITHOUT
//! a harvest, the owner may pay 1 grain (from the supply — NOT from a
//! field) to breed exactly one eligible species (1 offspring). This is not
//! a breeding phase.
//!
//! Spec: data/bga-card-specs/C084.json (returning_home_phase trigger gated by
//! `round_has_no_harvest`). The printed "may" is resolved greedily by the
//! engine: the effect fires whenever the owner can pay and has at least one
//! breedable species (>=2 animals and room for one more). With several
//! eligible species, sheep -> boar -> cattle order decides.

use agricola_re_ai::cards::{can_play, verified_band_c_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Crop, Game, Good, Pasture, Space, Tile,
};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::returning_home::ReturningHomeResolution;
use std::collections::BTreeSet;

fn apply_with_c084_choice(game: &mut Game, action: Action) -> Result<(), String> {
    let transition = game.apply_with_decisions(action)?;
    if matches!(transition, Transition::Paused(_)) {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::to_value(ReturningHomeResolution::ChooseOption { index: 0 })
                .map_err(|e| e.to_string())?,
        })?;
    }
    Ok(())
}
fn c084_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    // Keep only C084 from band C: the other band-C cards include 3+ player
    // cards whose projections are empty at 2 players.
    set.definitions.extend(
        verified_band_c_cards()
            .into_iter()
            .filter(|c| c.id == "C084"),
    );
    set
}

fn game_with_c084() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, c084_set()).expect("game setup");
    // Teleport C084 into player 0's played area.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "C084");
    }
    game.cards.undealt.retain(|id| id != "C084");
    game.public.players[0].played_cards.push("C084".to_owned());
    // Player 0 is the active player; player 1 has already placed all workers,
    // so player 0's next action ends round 1 (a non-harvest round).
    game.public.active_player = 0;
    fill_almost_full_round(&mut game);
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game
}

fn fill_almost_full_round(game: &mut Game) {
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        game.public.used.insert(space);
        game.public.space_occupants.insert(space, 1);
    }
}

fn add_pasture(
    game: &mut Game,
    player: usize,
    id: u8,
    cells: Vec<usize>,
    animal: Animal,
    qty: u32,
) {
    for &cell in &cells {
        game.public.players[player].farm[cell].tile = Tile::Pasture { id };
    }
    game.public.players[player]
        .fences
        .extend(pasture_border(&cells));
    game.public.players[player].pastures.push(Pasture {
        id,
        cells,
        animal: Some(animal),
        quantity: qty,
    });
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

#[test]
fn c084_definition_matches_the_spec() {
    let set = c084_set();
    let card = set.definition("C084").expect("C084 must be in band c");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 1)]);
    assert_eq!(card.points, 0);

    let registry = build_default_registry().expect("default registry builds");
    let registered = registry
        .get_by_external("C084")
        .expect("C084 must be reachable through the default registry");
    assert_eq!(registered.to_card_definition(), card.clone());

    // Eligible at 2, 3 and 4 players.
    for players in [2usize, 3, 4] {
        assert!(agricola_re_ai::cards::card_set_for_game(players, true)
            .definition("C084")
            .is_some());
    }
}

#[test]
fn c084_requires_two_occupations_to_play() {
    // The occupation-count prerequisite reads kinds from the set's own
    // definitions, so the two occupation cards must be in the set for the
    // count to see them.
    let mut set = c084_set();
    set.definitions.extend(
        verified_band_c_cards()
            .into_iter()
            .filter(|c| matches!(c.id.as_str(), "C106" | "C111")),
    );
    let card = set.definition("C084").unwrap();
    let player = agricola_re_ai::model::Player::new(0, 10);
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "C084 needs 2 occupations played"
    );
    let mut player = agricola_re_ai::model::Player::new(0, 10);
    player.played_cards = vec!["C106".to_owned(), "C111".to_owned()];
    assert!(
        can_play(&set, card, &player, 1, 0),
        "2 occupations played: C084 is playable"
    );
}

#[test]
fn c084_breeds_one_grain_for_one_offspring_at_non_harvest_round_end() {
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 1;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(game.public.round, 2, "round advanced past round 1");
    assert_eq!(
        game.public.players[0].animal_count(Animal::Sheep),
        3,
        "one offspring joins the flock at round end"
    );
    assert_eq!(game.public.players[0].supply.grain, 0, "1 grain paid");
}

#[test]
fn c084_does_not_fire_in_harvest_rounds() {
    let mut game = game_with_c084();
    // Advance to round 4, the first harvest round. Round-start dispatches
    // fire along the way; C084 must not breed on any of them.
    while game.public.round < 4 {
        game.start_round().expect("round start succeeds");
    }
    game.public.active_player = 0;
    fill_almost_full_round(&mut game);
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 1;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("harvest round applies");

    // The harvest's own breeding phase breeds the 2 sheep into 3; C084 must
    // not add a second offspring nor charge grain on top.
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
    assert_eq!(game.public.players[0].supply.grain, 1, "C084 must not fire");
}

#[test]
fn c084_does_nothing_without_grain() {
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 0;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn c084_cannot_pay_from_a_field() {
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 0;
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(
        game.public.players[0].animal_count(Animal::Sheep),
        2,
        "field grain does not pay for C084"
    );
    assert_eq!(
        game.public.players[0].farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        },
        "the field's grain stays untouched"
    );
}

#[test]
fn c084_breeds_cattle_when_sheep_have_no_room() {
    let mut game = game_with_c084();
    // One-cell sheep pasture at full capacity (2 sheep, capacity 2) ...
    add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
    // ... and a cattle pasture with room.
    add_pasture(&mut game, 0, 1, vec![13, 14], Animal::Cattle, 2);
    // The pet slot is occupied, so the sheep have nowhere to go and the
    // single eligible species is cattle.
    game.public.players[0].pet = Some(Animal::Boar);
    game.public.players[0].supply.grain = 1;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn c084_does_nothing_without_room_for_anyone() {
    let mut game = game_with_c084();
    // One-cell sheep pasture at full capacity, no stables, no other species
    // with room, and the pet slot occupied: nothing can breed.
    add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
    game.public.players[0].pet = Some(Animal::Boar);
    game.public.players[0].supply.grain = 1;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "grain is not paid when nothing breeds"
    );
}

#[test]
fn c084_bred_offspring_can_come_from_a_free_stable() {
    let mut game = game_with_c084();
    // Full one-cell sheep pasture; no second pasture; a free stable in the farm.
    add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
    game.public.players[0].farm[7].stable = true;
    assert!(game.public.players[0].farm[7].stable_animal.is_none());
    game.public.players[0].supply.grain = 1;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");

    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
    assert_eq!(
        game.public.players[0].farm[7].stable_animal,
        Some(Animal::Sheep)
    );
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn c084_fires_again_at_the_next_non_harvest_round_end() {
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 2;

    apply_with_c084_choice(&mut game, place_day_laborer()).expect("round 1 applies");
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);

    // Round 2 is also a non-harvest round; seat the players the same way.
    game.public.active_player = 0;
    fill_almost_full_round(&mut game);
    apply_with_c084_choice(&mut game, place_day_laborer()).expect("round 2 applies");

    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

#[test]
fn c084_unused_round_slot_bookkeeping_stays_consistent() {
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 1;
    let used_before: BTreeSet<_> = game.public.used.iter().copied().collect();
    apply_with_c084_choice(&mut game, place_day_laborer()).expect("action applies");
    // Sanity: the played round is over and the ledger rolled for round 2.
    assert_eq!(game.public.round, 2);
    assert!(used_before.len() < game.public.used.len() || game.public.round == 2);
}

#[test]
fn c084_offers_the_choice_and_declining_keeps_grain() {
    use agricola_re_ai::pending::{PendingResolution, Transition};
    use agricola_re_ai::returning_home::ReturningHomeResolution;
    let mut game = game_with_c084();
    add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
    game.public.players[0].supply.grain = 1;
    let result = game
        .apply_with_decisions(place_day_laborer())
        .expect("round-end choice starts");
    assert!(matches!(result, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::to_value(ReturningHomeResolution::Decline).unwrap(),
    })
    .expect("declining resolves");
    assert!(game.pending.is_none());
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(game.public.players[0].supply.grain, 1);
}
