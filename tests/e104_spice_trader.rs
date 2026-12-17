use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn game_with_spice_trader(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let definition = set.definition("E104").unwrap();
    assert!(definition.cost.is_empty());
    assert_eq!(definition.kind, CardKind::Occupation);
    assert_eq!(definition.points, 0);
    assert!(card_set_for_game(players, false)
        .definition("E104")
        .is_none());

    let mut hands = vec![Vec::new(); players];
    hands[0].push("E104".to_owned());
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E104");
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
                .filter(|d| d.card_id == "E104")
                .collect::<Vec<_>>();
            if own.is_empty() {
                return None;
            }
            assert_eq!(own.len(), 1);
            assert_eq!(
                own[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Vegetable,
                    amount: 3
                }
            );
            assert!(own[0].action.is_none());
            Some(round)
        })
        .collect()
}

#[test]
fn spice_trader_reserves_only_from_early_plays_and_pays_only_at_round_eleven() {
    for seats in 2..=4 {
        for play_round in [1, 4, 5, 11, 14] {
            let mut g = game_with_spice_trader(seats);
            advance(&mut g, play_round, true);
            let food_before = g.public.players[0].supply.food;
            g.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E104".into(),
                },
            })
            .unwrap();
            assert!(g.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E104"));
            assert!(g.public.players[0].supply.food <= food_before);
            assert!(g.public.players.iter().all(|p| p.supply.vegetable == 0));
            assert_eq!(markers(&g), if play_round <= 4 { vec![11] } else { vec![] });
            let saved = g.save_json().unwrap();
            let mut g = Game::load_json(&saved).unwrap();
            assert_eq!(g.save_json().unwrap(), saved);
            if play_round <= 5 {
                advance(&mut g, 10, false);
                assert!(g.public.players.iter().all(|p| p.supply.vegetable == 0));
                advance(&mut g, 11, false);
                assert_eq!(
                    g.public.players[0].supply.vegetable,
                    if play_round <= 4 { 3 } else { 0 }
                );
                assert!(g.public.players[1..]
                    .iter()
                    .all(|p| p.supply.vegetable == 0));
                assert!(markers(&g).is_empty());
                advance(&mut g, 12, false);
                assert!(g.public.players[0].supply.vegetable <= 3);
                let saved = g.save_json().unwrap();
                assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
            }
        }
    }
}
