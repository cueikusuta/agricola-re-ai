use agricola_re_ai::accum_hetero_ops::good_on_space;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space};
use std::collections::BTreeSet;

fn normally_dealt_b122_to_first_player(players: usize) -> Game {
    let deck = card_set_for_game(players, true);
    // Try a known deal first, but require the late Stage 4 order. Adding
    // cards can change both the selected seed and when the quarry appears.
    let preferred = [19, 31, 7][players - 2];
    for seed in std::iter::once(preferred).chain(1..=2048) {
        let game = Game::with_cards(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            deck.clone(),
        )
        .unwrap();
        let first = game.public.active_player;
        let eastern_at_round_11 =
            game.hidden_round_deck.iter().rev().nth(9) == Some(&RoundCard::EasternQuarry);
        if eastern_at_round_11 && game.cards.hands[first].iter().any(|id| id == "B122") {
            return game;
        }
    }
    panic!("a standard {players}-player deal with B122 and the eastern quarry in round 11");
}

#[test]
fn b122_rewards_only_its_owner_using_the_real_clay_and_stone_spaces() {
    for players in 2..=4 {
        let mut game = normally_dealt_b122_to_first_player(players);
        let owner = game.public.active_player;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B122".into(),
            },
        })
        .unwrap();
        assert!(game.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == "B122"));

        let mut targets = BTreeSet::from([
            Space::ClayPit,
            Space::WesternQuarry,
            Space::EasternQuarry,
            Space::Forest,
        ]);
        if players >= 3 {
            targets.insert(Space::Hollow);
        }
        let mut non_owner_took_clay = false;
        let mut used_across_rounds = BTreeSet::new();

        while game.public.round <= 11 && !game.public.finished {
            let actor = game.public.active_player;
            let legal = game.legal_spaces();
            let planned = if actor == owner {
                [
                    Space::WesternQuarry,
                    Space::EasternQuarry,
                    Space::ClayPit,
                    Space::Hollow,
                    Space::Forest,
                ]
                .into_iter()
                .find(|s| targets.contains(s) && legal.contains(s))
            } else if !non_owner_took_clay && legal.contains(&Space::ClayPit) {
                Some(Space::ClayPit)
            } else {
                None
            };
            let space = planned
                .or_else(|| {
                    [
                        Space::DayLaborer,
                        Space::Fishing,
                        Space::GrainSeeds,
                        Space::ReedBank,
                        Space::Forest,
                        Space::Grove,
                        Space::Copse,
                        Space::TravelingPlayers,
                    ]
                    .into_iter()
                    .find(|s| legal.contains(s))
                })
                .expect("ordinary worker action");
            let clay = good_on_space(&game.public, players, space, Good::Clay);
            let stone = good_on_space(&game.public, players, space, Good::Stone);
            let extra = if actor == owner {
                match space {
                    Space::ClayPit | Space::Hollow => (0, 1),
                    Space::WesternQuarry | Space::EasternQuarry => (1, 0),
                    _ => (0, 0),
                }
            } else {
                (0, 0)
            };
            if extra != (0, 0) {
                assert!(clay + stone > 0, "{players} players, {space:?}");
                used_across_rounds.insert(game.public.round);
            }
            let before = game
                .public
                .players
                .iter()
                .map(|p| (p.supply.clay, p.supply.stone))
                .collect::<Vec<_>>();
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
            for (seat, p) in game.public.players.iter().enumerate() {
                let (clay_delta, stone_delta) = if seat == actor {
                    (clay + extra.0, stone + extra.1)
                } else {
                    (0, 0)
                };
                assert_eq!(
                    (p.supply.clay, p.supply.stone),
                    (before[seat].0 + clay_delta, before[seat].1 + stone_delta),
                    "{players} players, {space:?}, acting seat {actor}, checked seat {seat}",
                );
            }
            if actor == owner {
                targets.remove(&space);
            } else if space == Space::ClayPit {
                assert!(clay > 0);
                non_owner_took_clay = true;
            }
            if targets.is_empty() && non_owner_took_clay {
                break;
            }
        }
        assert!(
            targets.is_empty(),
            "{players} players: unvisited {targets:?}"
        );
        assert_eq!(game.public.round, 11);
        assert!(non_owner_took_clay);
        assert!(used_across_rounds.len() >= 3);
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}
