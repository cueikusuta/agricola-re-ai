//! A053 陶器パイプ (Claypipe): in each returning-home phase, 2 food if the owner
//! gained 7 or more building resources during that round's work phase.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::Space::{
    ClayPit, DayLaborer, Fishing, Forest, GrainSeeds, Grove, Hollow, Lessons, MeetingPlace,
    ReedBank, ResourceMarket,
};
use agricola_re_ai::model::{
    Config, Game, Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
};
use agricola_re_ai::pending::{PendingResolution, Transition};

/// Seat 0 moves first with `cards` in hand; the filler around them stays there.
fn deal(players: usize, cards: &[&str]) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![Vec::new(); players];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool: Vec<String> = Vec::new();
        let mut filler: Vec<String> = Vec::new();
        for card in set.definitions.iter().filter(|card| card.kind == kind) {
            if cards.contains(&card.id.as_str()) {
                pool.push(card.id.clone());
            } else {
                filler.push(card.id.clone());
            }
        }
        pool.extend(filler);
        for (hand, dealt) in hands.iter_mut().zip(pool.chunks(7)) {
            hand.extend_from_slice(dealt);
        }
    }
    let config = Config {
        players,
        seed: 42,
        // Two players only get a Resource Market from the additional spaces.
        additional_action_space_enabled: players == 2,
    };
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

/// The same deal with `cards` already played by seat 0.
fn in_play(players: usize, cards: &[&str]) -> Game {
    let mut game = deal(players, cards);
    for &card in cards {
        game.cards.hands[0].retain(|id| id != card);
        game.public.players[0].played_cards.push(card.into());
    }
    game
}

fn take(game: &mut Game, space: Space, detail: Detail) {
    let (round, seat) = (game.public.round, game.public.active_player);
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("R{round} seat {seat} {space:?}: {error}"));
}

/// Put `wood` on the Forest, place one round's workers in turn order and return
/// the food seat 0 gained.
fn food_in_round(game: &mut Game, wood: u32, spaces: &[Space]) -> u32 {
    let (round, food) = (game.public.round, game.public.players[0].supply.food);
    game.public.accumulations.insert(Forest, wood);
    for &space in spaces {
        take(game, space, Detail::None);
    }
    assert_eq!(game.public.round, round + 1);
    game.public.players[0].supply.food - food
}

/// Take the Forest up to A108's offer to put 1 wood back for 2 food.
fn take_forest_with_offer(game: &mut Game) {
    let forest = Action {
        space: Forest,
        detail: Detail::None,
    };
    let paused = game.apply_with_decisions(forest).unwrap();
    assert!(matches!(paused, Transition::Paused(_)));
}

fn accept_offer(game: &mut Game) {
    let payload = serde_json::json!({ "confirmed": true });
    game.resolve_pending_and_resume(PendingResolution::Custom { payload })
        .unwrap();
}

/// The scene of the test of this name in PR #1156.
#[test]
fn a053_claypipe_triggers_at_7_building_materials_and_not_at_6() {
    let mut game = in_play(2, &["A053"]);
    let spaces = [Forest, DayLaborer, ClayPit, GrainSeeds];
    assert_eq!(food_in_round(&mut game, 3, &spaces), 0);
    let spaces = [Forest, DayLaborer, GrainSeeds, Fishing];
    assert_eq!(food_in_round(&mut game, 6, &spaces), 0);
    assert_eq!(food_in_round(&mut game, 7, &spaces), 2);
}

/// Round 4 ends in a harvest. Seat 0 holds 2 food and has to feed 4.
#[test]
fn a053_pays_in_time_for_the_same_rounds_feeding() {
    let mut game = in_play(2, &["A053"]);
    for _ in 1..=3 {
        let spaces = [Forest, DayLaborer, ClayPit, GrainSeeds];
        assert_eq!(food_in_round(&mut game, 3, &spaces), 0);
    }
    assert_eq!(game.public.players[0].supply.food, 2);
    game.public.accumulations.insert(Forest, 8);
    for space in [Forest, DayLaborer, MeetingPlace] {
        take(&mut game, space, Detail::None);
    }
    let last = Action {
        space: GrainSeeds,
        detail: Detail::None,
    };
    let preview = game.preview_harvest(&last, None).unwrap();
    assert_eq!(preview.players[0].supply.food, 4);
    game.apply(last).unwrap();
    assert_eq!(game.public.round, 5);
    let owner = &game.public.players[0];
    assert_eq!((owner.supply.food, owner.begging), (0, 0));
}

#[test]
fn a053_counts_a_material_spent_within_the_same_action() {
    let mut game = in_play(2, &["A053", "A108"]);
    let food = game.public.players[0].supply.food;
    game.public.accumulations.insert(Forest, 7);
    take_forest_with_offer(&mut game);
    accept_offer(&mut game);
    assert_eq!(game.public.players[0].supply.wood, 6);
    for space in [DayLaborer, GrainSeeds, Fishing] {
        take(&mut game, space, Detail::None);
    }
    // 2 food from A108 and 2 from A053.
    assert_eq!(game.public.players[0].supply.food, food + 4);
}

/// The market pays 1 stone to two players, a chosen resource to three and both
/// resources to four.
#[test]
fn a053_counts_the_resource_market() {
    let two = [Forest, DayLaborer, ResourceMarket, Fishing];
    let three = [
        Forest,
        DayLaborer,
        GrainSeeds,
        ResourceMarket,
        Fishing,
        ClayPit,
    ];
    let four = [
        Forest,
        DayLaborer,
        GrainSeeds,
        Fishing,
        ResourceMarket,
        ClayPit,
        ReedBank,
        Grove,
    ];
    for (players, market, enough, spaces) in [
        (2, Detail::None, 6, &two[..]),
        (3, Detail::MarketChoice(Good::Reed), 6, &three[..]),
        (3, Detail::MarketChoice(Good::Stone), 6, &three[..]),
        (4, Detail::None, 5, &four[..]),
    ] {
        for (wood, reward) in [(enough - 1, 0), (enough, 2)] {
            let mut game = in_play(players, &["A053"]);
            let food = game.public.players[0].supply.food;
            game.public.accumulations.insert(Forest, wood);
            for &space in spaces {
                let detail = match space {
                    ResourceMarket => market.clone(),
                    _ => Detail::None,
                };
                take(&mut game, space, detail);
            }
            assert_eq!(game.public.round, 2);
            // The market itself also pays 1 food.
            let gained = game.public.players[0].supply.food - food;
            assert_eq!(gained, 1 + reward, "{players} players, {market:?}");
        }
    }
}

#[test]
fn a053_counts_card_gains_even_on_another_players_turn() {
    // A116 adds 1 wood to the Forest; B143 pays 2 clay when seat 1 uses the Hollow.
    let two = [Forest, DayLaborer, GrainSeeds, Fishing];
    let three = [Forest, Hollow, DayLaborer, GrainSeeds, Fishing, ReedBank];
    for (players, card, enough, spaces) in [(2, "A116", 6, &two[..]), (3, "B143", 5, &three[..])] {
        for (wood, reward) in [(enough - 1, 0), (enough, 2)] {
            let mut game = in_play(players, &["A053", card]);
            let gained = food_in_round(&mut game, wood, spaces);
            assert_eq!(gained, reward, "{card} with {wood} wood");
        }
    }
}

/// A076 trades 1 grain for 2 clay and 1 food as round 2's work phase opens.
#[test]
fn a053_counts_a_gain_at_the_start_of_the_work_phase() {
    for (wood, reward) in [(4, 0), (5, 2)] {
        let mut game = in_play(2, &["A053", "A076"]);
        let spaces = [ClayPit, DayLaborer, GrainSeeds, Fishing];
        assert_eq!(food_in_round(&mut game, 3, &spaces), 1);
        let spaces = [Forest, DayLaborer, MeetingPlace, Fishing];
        assert_eq!(food_in_round(&mut game, wood, &spaces), reward);
    }
}

/// B118 pays 1 wood at the start of the round and B117 1 wood after its work
/// phase: 7 in the round, but only 6 in the work phase.
#[test]
fn a053_excludes_gains_around_the_work_phase() {
    for card in ["B118", "B117"] {
        let mut game = in_play(2, &["A053", card]);
        game.public.players[0].supply.stone = 1; // more stone than clay, for B117
        let spaces = [Forest, DayLaborer, GrainSeeds, Fishing];
        assert_eq!(food_in_round(&mut game, 3, &spaces), 0);
        assert_eq!(food_in_round(&mut game, 6, &spaces), 0, "{card}");
        assert_eq!(game.public.players[0].supply.wood, 3 + 6 + 2, "{card}");
    }
}

/// A reservation with a choice pays out while the new round is paused for it.
#[test]
fn a053_excludes_a_reservation_settled_at_the_start_of_the_round() {
    for (wood, reward) in [(6, 0), (7, 2)] {
        let mut game = in_play(2, &["A053"]);
        let goods = RoundSpacePayload::Good {
            good: Good::Stone,
            amount: 7,
        };
        let choice = RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::MinorImprovement],
        };
        game.public.players[0]
            .schedule_round_space_grant_action(1, 2, "A053", goods, choice)
            .unwrap();
        for space in [Forest, DayLaborer, ClayPit] {
            take(&mut game, space, Detail::None);
        }
        let last = Action {
            space: GrainSeeds,
            detail: Detail::None,
        };
        let paused = game.apply_with_decisions(last).unwrap();
        assert!(matches!(paused, Transition::Paused(_)));
        let goods_only = PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        };
        game.resolve_pending_and_resume(goods_only).unwrap();
        assert_eq!(game.public.players[0].supply.stone, 7);
        let spaces = [Forest, DayLaborer, GrainSeeds, Fishing];
        assert_eq!(food_in_round(&mut game, wood, &spaces), reward);
    }
}

/// Round 3 brings 3 reed and 4 wood, 1 of it spent on A108: 7 gained, 6 kept.
/// Every step is logged, because a save has to replay.
#[test]
fn a053_count_is_rebuilt_from_current_and_old_saves() {
    let mut game = deal(2, &["A053", "A108"]);
    let mushroom_collector = Detail::PlayOccupation {
        card_id: "A108".into(),
    };
    let claypipe = Detail::PlayMinor {
        card_id: "A053".into(),
    };
    take(&mut game, ClayPit, Detail::None);
    take(&mut game, DayLaborer, Detail::None);
    take(&mut game, Lessons, mushroom_collector);
    take(&mut game, GrainSeeds, Detail::None);
    take(&mut game, MeetingPlace, claypipe);
    take(&mut game, DayLaborer, Detail::None);
    take_forest_with_offer(&mut game);
    accept_offer(&mut game);
    take(&mut game, GrainSeeds, Detail::None);
    take(&mut game, ReedBank, Detail::None);
    take(&mut game, DayLaborer, Detail::None);
    take_forest_with_offer(&mut game);

    // Saved in the middle of the action that gains the seventh resource.
    let saved = game.save_json().unwrap();
    assert!(!saved.contains("work_phase_building_gains"));
    let mut loaded = Game::load_json(&saved).unwrap();
    accept_offer(&mut loaded);
    accept_offer(&mut game);

    // Old saves carry neither a returning-home ledger nor an integrity stamp.
    let mut old: serde_json::Value = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    let ledger = old["public"]
        .as_object_mut()
        .unwrap()
        .remove("returning_home");
    assert!(ledger.is_some());
    old["log"]["integrity_hash"] = serde_json::Value::Null;
    let old = Game::load_json(&old.to_string()).unwrap();

    for mut game in [game, loaded, old] {
        let supply = game.public.players[0].supply.clone();
        assert_eq!(supply.work_phase_building_resources_gained(), 7);
        take(&mut game, GrainSeeds, Detail::None);
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, supply.food + 2);
    }
}

/// This fixture was recorded at the start of round 4, before the count existed.
#[test]
fn a053_an_old_fixture_goes_on_counting() {
    let saved = include_str!("fixtures/v5/cards_2p_seed7_r3.json");
    let mut game = Game::load_json(saved).unwrap();
    let seat = game.public.active_player;
    let wood = game.public.accumulations[&Forest];
    take(&mut game, Forest, Detail::None);
    let supply = &game.public.players[seat].supply;
    assert_eq!(supply.work_phase_building_resources_gained(), wood);
}
