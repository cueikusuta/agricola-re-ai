use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Improvement, RoundCard, Space, Tile};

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

/// Keep this integration scenario independent of the randomized experimental
/// pool's size and ordering. Adding a newly implemented card must not make a
/// previously valid seed search fail merely because A122 moved to another
/// dealt hand.
fn hands_with_pan_baker(deck: &CardSet, players: usize) -> Vec<Vec<String>> {
    let mut hands = vec![Vec::new(); players];
    hands[0].push(ID.to_owned());

    let mut occupations = deck
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != ID)
        .map(|card| card.id.clone());
    for (seat, hand) in hands.iter_mut().enumerate() {
        let needed = if seat == 0 { 6 } else { 7 };
        hand.extend(occupations.by_ref().take(needed));
    }

    let mut minors = deck
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone());
    for hand in &mut hands {
        hand.extend(minors.by_ref().take(7));
    }
    hands
}

#[test]
fn pan_baker_rewards_sowing_baking_or_both_once_on_its_printed_space() {
    for players in 2..=4 {
        let deck = card_set_for_game(players, true);
        let card = deck.definition(ID).expect("Pan Baker in standard pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let hands = hands_with_pan_baker(&deck, players);
        let start = (0..512)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    deck.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game
                    .public
                    .revealed
                    .iter()
                    .chain(game.hidden_round_deck.iter().rev().take(2))
                    .any(|&card| card == RoundCard::MajorImprovement))
                .then_some(game)
            })
            .expect("a seeded starting hand with an early major-improvement market");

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
