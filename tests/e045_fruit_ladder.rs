use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn game_with_ladder(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let definition = set.definition("E045").unwrap();
    assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
    assert_eq!(definition.points, 1);
    assert!(card_set_for_game(players, false)
        .definition("E045")
        .is_none());

    let mut hands = vec![Vec::new(); players];
    hands[0].push("E045".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E045");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 45,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    game.apply(work(Space::Forest)).unwrap();
    game
}

fn advance(game: &mut Game, target: u8, leave_owner_turn: bool) {
    let filler = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::ResourceMarket,
        Space::MeetingPlace,
    ];
    for _ in 0..128 {
        if game.public.round == target && (!leave_owner_turn || game.public.active_player == 0) {
            return;
        }
        let space = filler
            .iter()
            .copied()
            .find(|&space| {
                game.available_spaces().contains(&space)
                    && (space != Space::MeetingPlace || game.public.active_player == 0)
            })
            .unwrap();
        game.apply(work(space)).unwrap();
    }
    panic!("did not reach round {target}");
}

fn markers(game: &Game) -> Vec<u8> {
    game.public.players[0]
        .round_space_deliveries
        .iter()
        .filter_map(|(&round, entries)| {
            let own = entries
                .iter()
                .filter(|d| d.card_id == "E045")
                .collect::<Vec<_>>();
            if own.is_empty() {
                return None;
            }
            assert_eq!(own.len(), 1);
            assert_eq!(
                own[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1
                }
            );
            assert!(own[0].action.is_none());
            Some(round)
        })
        .collect()
}

#[test]
fn fruit_ladder_schedules_only_future_even_rounds_and_delivers_once_to_the_owner() {
    for seats in 2..=4 {
        for round in [2, 5, 13, 14] {
            let mut game = game_with_ladder(seats);
            advance(&mut game, round, true);
            let mut control = game.clone();
            let wood = game.public.players[0].supply.wood;
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E045".to_owned(),
                },
            })
            .unwrap();
            control.apply(work(Space::MeetingPlace)).unwrap();
            assert_eq!(game.public.players[0].supply.wood, wood - 2);
            assert_eq!(game.public.players[0].card_points, 1);
            assert_eq!(
                markers(&game),
                (round + 1..=14).filter(|n| n % 2 == 0).collect::<Vec<_>>()
            );
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
            if round < 14 {
                advance(&mut game, round + 1, false);
                advance(&mut control, round + 1, false);
                assert_eq!(
                    game.public.players[0].supply.food,
                    control.public.players[0].supply.food + u32::from(round % 2 == 1)
                );
                assert!(!markers(&game).contains(&(round + 1)));
                assert!(game
                    .public
                    .players
                    .iter()
                    .zip(&control.public.players)
                    .skip(1)
                    .all(|(a, b)| a.supply.food == b.supply.food));
                let collected = game.save_json().unwrap();
                assert_eq!(
                    Game::load_json(&collected).unwrap().save_json().unwrap(),
                    collected
                );
            }
        }
    }
}
