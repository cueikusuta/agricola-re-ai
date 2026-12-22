use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn game_with_estate_worker(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let definition = set.definition("B125").unwrap();
    assert!(definition.cost.is_empty());
    assert_eq!(definition.kind, CardKind::Occupation);
    assert_eq!(definition.points, 0);
    assert!(card_set_for_game(players, false)
        .definition("B125")
        .is_none());

    let mut hands = vec![Vec::new(); players];
    hands[0].push("B125".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B125");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 45,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn advance(game: &mut Game, target: u8, leave_owner_turn: bool) -> Option<[u32; 4]> {
    let mut boundary_stock = None;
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
            return boundary_stock;
        }
        let space = filler
            .iter()
            .copied()
            .find(|&space| {
                game.available_spaces().contains(&space)
                    && (space != Space::MeetingPlace || game.public.active_player == 0)
            })
            .unwrap();
        if game.public.round + 1 == target {
            let mut counts = game.public.workers_placed.clone();
            counts[game.public.active_player] += 1;
            if counts == game.public.work_quota {
                assert_ne!(game.public.active_player, 0);
                boundary_stock = Some(stock(game));
            }
        }
        game.apply(work(space)).unwrap();
    }
    panic!("did not reach round {target}");
}

const GOOD_ORDER: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

fn stock(game: &Game) -> [u32; 4] {
    GOOD_ORDER.map(|good| game.public.players[0].supply.get(good))
}

fn markers(game: &Game) -> Vec<(u8, Good)> {
    game.public.players[0]
        .round_space_deliveries
        .iter()
        .flat_map(|(&round, entries)| {
            entries
                .iter()
                .filter(|entry| entry.card_id == "B125")
                .map(move |entry| {
                    let RoundSpacePayload::Good { good, amount: 1 } = entry.payload else {
                        panic!("unexpected Estate Worker delivery: {:?}", entry.payload);
                    };
                    assert!(entry.action.is_none());
                    (round, good)
                })
        })
        .collect()
}

#[test]
fn estate_worker_keeps_the_first_goods_when_late_rounds_are_missing() {
    for seats in 2..=4 {
        for play_round in [1, 10, 11, 12, 13, 14] {
            let mut game = game_with_estate_worker(seats);
            let _ = advance(&mut game, play_round, true);
            let before = stock(&game);
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B125".into(),
                },
            })
            .unwrap();
            assert_eq!(stock(&game), before);
            let expected: Vec<_> = GOOD_ORDER
                .iter()
                .copied()
                .enumerate()
                .map(|(i, good)| (play_round + u8::try_from(i + 1).unwrap(), good))
                .take_while(|(round, _)| *round <= 14)
                .collect();
            assert_eq!(markers(&game), expected);
            let saved = game.save_json().unwrap();
            game = Game::load_json(&saved).unwrap();
            assert_eq!(game.save_json().unwrap(), saved);
            for (i, &(round, _)) in expected.iter().enumerate() {
                let mut prior = advance(&mut game, round, false).unwrap();
                prior[i] += 1;
                assert_eq!(stock(&game), prior);
                assert_eq!(markers(&game), expected[i + 1..]);
                assert!(game.public.players[1..]
                    .iter()
                    .all(|p| p.round_space_deliveries.is_empty()));
            }
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        }
    }
}
