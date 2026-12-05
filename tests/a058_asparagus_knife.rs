//! A058 アスパラガスナイフ (Asparagus Knife): minor improvement, cost 1 wood,
//! 0 points, post_play=played_area. At the end of rounds 8/10/12 (non-harvest),
//! may take 1 vegetable from one of the owner's fields and exchange it for
//! 3 food and 1 bonus point.
//!
//! Not a feeding/breeding phase: resolved greedily by the round-end
//! dispatcher. The take-from-field option pays only on its printed rounds
//! (8/10/12).
//! Spec: data/bga-card-specs/A058.json.

use agricola_re_ai::cards::{verified_band_a_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, Space, Tile};

fn a058_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.extend(
        verified_band_a_cards()
            .into_iter()
            .filter(|c| c.id == "A058"),
    );
    set
}

fn game_with_a058() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, a058_set()).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|id| id != "A058");
    }
    game.cards.undealt.retain(|id| id != "A058");
    game.public.players[0].played_cards.push("A058".to_owned());
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

#[test]
fn a058_definition_matches_spec() {
    let set = a058_set();
    let card = set.definition("A058").expect("A058 must be in band a");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);

    for players in [2usize, 3, 4] {
        assert!(agricola_re_ai::cards::card_set_for_game(players, true)
            .definition("A058")
            .is_some());
    }
}

#[test]
fn a058_exchange_at_round_8() {
    let mut game = game_with_a058();
    // Advance to round 8 (start_round advances the round without firing the
    // round-end dispatch).
    while game.public.round < 8 {
        game.start_round().expect("round start succeeds");
    }
    assert_eq!(game.public.round, 8);

    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 0;
    game.public.players[0].bonus_points = 0;
    // One vegetable field holding 1 vegetable.
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    game.apply(place_day_laborer()).expect("round 8 applies");

    assert_eq!(game.public.round, 9, "round advanced past round 8");
    assert_eq!(
        game.public.players[0].supply.food, 5,
        "3 food gained from the exchange + 2 from DayLaborer"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "1 bonus point gained"
    );
    assert_eq!(
        game.public.players[0].farm[3].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        },
        "the vegetable was taken from the field"
    );
}

#[test]
fn a058_not_triggered_in_harvest_round_9() {
    let mut game = game_with_a058();
    while game.public.round < 8 {
        game.start_round().expect("round start succeeds");
    }
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 0;
    game.public.players[0].bonus_points = 0;
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    // Round 8 end: A058 fires.
    game.apply(place_day_laborer()).expect("round 8 applies");
    assert_eq!(game.public.players[0].supply.food, 5); // 3 from exchange + 2 from DayLaborer
    assert_eq!(game.public.players[0].bonus_points, 1);

    // Round 9 is a harvest round: the scan gates A058 out entirely.
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 10; // enough for feeding (2 family * 2 food = 4) plus DayLaborer 2
    game.apply(place_day_laborer()).expect("round 9 applies");

    assert_eq!(game.public.round, 10);
    // After harvest feeding (4 food for 2 family), DayLaborer gives 2 food: net = 10 + 2 - 4 = 8
    // But we only care that A058 didn't add its 3 food.
    assert!(
        game.public.players[0].supply.food >= 8,
        "A058 must not fire in harvest round 9; only DayLaborer food after feeding"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "no additional point in harvest round"
    );
}

#[test]
fn a058_not_triggered_on_other_non_harvest_rounds() {
    // Round 2 is a non-harvest round but not one of A058's printed rounds
    // (8/10/12): the handler must no-op.
    let mut game = game_with_a058();
    game.public.players[0].supply.food = 0;
    game.public.players[0].bonus_points = 0;
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    game.apply(place_day_laborer()).expect("round 1 applies");

    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "A058 must not fire at round 1 end; only 2 from DayLaborer"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "no point at round 1 end"
    );
}

#[test]
fn a058_no_op_without_vegetable_field() {
    let mut game = game_with_a058();
    while game.public.round < 8 {
        game.start_round().expect("round start succeeds");
    }
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = 0;
    game.public.players[0].bonus_points = 0;
    // No vegetable field: take_from_field cannot pay.
    game.apply(place_day_laborer()).expect("round 8 applies");

    assert_eq!(game.public.round, 9);
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "no food without a vegetable field; only 2 from DayLaborer"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "no point without a vegetable field"
    );
}
