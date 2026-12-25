#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, Plant};
use agricola_re_ai::model::{Crop, Game, Improvement, RoundCard, Space, Tile};
use card_deal::{
    assert_normally_dealt_in_standard_pool, find_round_order_seed,
    game_with_explicit_cards_from_pool,
};

const ID: &str = "A122";

fn act(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let seat = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("R{round} seat {seat} {space:?}: {e}"));
}

fn next_owner_turn(game: &mut Game, seat_one: Option<(Space, Detail)>) {
    let mut seat_one = seat_one;
    while game.public.active_player != 0 {
        if game.public.active_player == 1 {
            if let Some((space, detail)) = seat_one.take() {
                act(game, space, detail);
                continue;
            }
        }
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::TravelingPlayers,
            Space::Grove,
            Space::Hollow,
            Space::Copse,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("an unused ordinary action space");
        act(game, space, Detail::None);
    }
    assert!(seat_one.is_none());
}

fn first_empty(game: &Game, seat: usize) -> usize {
    game.public.players[seat]
        .farm
        .iter()
        .position(|cell| cell.tile == Tile::Empty)
        .unwrap()
}

fn materials(game: &Game, seat: usize) -> (u32, u32) {
    let s = &game.public.players[seat].supply;
    (s.clay, s.wood)
}

#[test]
fn pan_baker_is_normally_dealt_in_standard_pool() {
    for players in 2..=4 {
        let (game, seat, _scanned) = assert_normally_dealt_in_standard_pool(players, ID);
        assert!(game.cards.hands[seat].iter().any(|id| id == ID));
    }
}

#[test]
fn pan_baker_rewards_sowing_baking_or_both_once_on_its_printed_space() {
    for players in 2..=4 {
        let deck = card_set_for_game(players, true);
        let card = deck.definition(ID).expect("Pan Baker in standard pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let seed = find_round_order_seed(players, |game| {
            game.public
                .revealed
                .iter()
                .chain(game.hidden_round_deck.iter().rev().take(2))
                .any(|&card| card == RoundCard::MajorImprovement)
        });
        let mut required_hands: Vec<&[&str]> = vec![&[]; players];
        required_hands[0] = &[ID];
        let start = game_with_explicit_cards_from_pool(&deck, players, seed, 0, &required_hands);
        assert_eq!(start.public.active_player, 0);
        assert!(start
            .public
            .revealed
            .iter()
            .chain(start.hidden_round_deck.iter().rev().take(2))
            .any(|&card| card == RoundCard::MajorImprovement));

        for (sow, bake) in [(true, false), (false, true), (true, true)] {
            let mut game = start.clone();
            let other_field = first_empty(&game, 1);
            let field = first_empty(&game, 0);
            let before = materials(&game, 0);
            act(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation { card_id: ID.into() },
            );
            assert_eq!(materials(&game, 0), before, "no play-time resources");
            next_owner_turn(
                &mut game,
                Some((Space::Farmland, Detail::Plow { cell: other_field })),
            );
            act(&mut game, Space::GrainSeeds, Detail::None);
            next_owner_turn(&mut game, None);
            assert_eq!(game.public.round, 2);
            act(&mut game, Space::Farmland, Detail::Plow { cell: field });
            assert_eq!(
                materials(&game, 0),
                before,
                "Farmland is not Grain Utilization"
            );
            next_owner_turn(&mut game, Some((Space::GrainSeeds, Detail::None)));
            act(&mut game, Space::ClayPit, Detail::None);
            next_owner_turn(&mut game, None);
            assert_eq!(game.public.round, 3);
            act(
                &mut game,
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            );
            next_owner_turn(&mut game, None);
            act(&mut game, Space::GrainSeeds, Detail::None);
            next_owner_turn(&mut game, None);
            assert_eq!(game.public.round, 4);
            act(&mut game, Space::ReedBank, Detail::None);
            next_owner_turn(&mut game, None);
            let before = game.save_json().unwrap();
            assert!(game
                .apply(Action {
                    space: Space::GrainUtilization,
                    detail: Detail::SowDetailed {
                        plantings: vec![],
                        baking: vec![],
                    },
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), before);
            let (clay, wood) = materials(&game, 0);
            let grain = game.public.players[0].supply.grain;
            act(
                &mut game,
                Space::GrainUtilization,
                Detail::SowDetailed {
                    plantings: if sow {
                        vec![Plant {
                            cell: field,
                            crop: Crop::Grain,
                            extra: false,
                        }]
                    } else {
                        vec![]
                    },
                    baking: if bake {
                        vec![BakeAllocation {
                            improvement: Improvement::Fireplace2,
                            grain: 1,
                        }]
                    } else {
                        vec![]
                    },
                },
            );
            assert_eq!(materials(&game, 0), (clay + 2, wood + 1));
            assert_eq!(
                game.public.players[0].supply.grain,
                grain - u32::from(sow) - u32::from(bake)
            );
            next_owner_turn(&mut game, None);
            assert_eq!(game.public.round, 5);

            let before_other = materials(&game, 1);
            act(&mut game, Space::GrainSeeds, Detail::None);
            assert_eq!(materials(&game, 0), (clay + 2, wood + 1));
            assert_eq!(game.public.active_player, 1);
            act(
                &mut game,
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: other_field,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            );
            assert_eq!(materials(&game, 1), before_other);
            assert_eq!(materials(&game, 0), (clay + 2, wood + 1));
            let save = game.save_json().unwrap();
            assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
        }
    }
}
