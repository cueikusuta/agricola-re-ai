// Independent prototype for the cross-seat scoring metric. Does not register B136.
use agricola_re_ai::cards::{card_set_for_game, AllPlayerScoreBonusRule, CardEffect, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::score::standings_with_cards;
use agricola_re_ai::{Config, Game};

fn new_game() -> Game {
    let mut set = card_set_for_game(4, true);
    let card = set.definitions.iter_mut().find(|c| c.id == "A135").unwrap();
    card.id = "B136".into();
    // In this isolated ruleset only. No wood payout or production registry change.
    card.effects = vec![CardEffect::AllPlayerEndGameBonus {
        rule: AllPlayerScoreBonusRule::MostRooms(3),
    }];
    let mut hands = vec![vec!["B136".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B136");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(pool.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn score_delta(game: &Game) -> Vec<i32> {
    assert!(game.public.finished);
    let mut without_rule = game.card_set.as_ref().clone();
    without_rule
        .definitions
        .iter_mut()
        .find(|card| card.id == "B136")
        .expect("isolated B136 definition")
        .effects
        .clear();
    let with = standings_with_cards(&game.public.players, &game.card_set);
    let without = standings_with_cards(&game.public.players, &without_rule);
    with.scores
        .iter()
        .zip(&without.scores)
        .map(|(a, b)| {
            let delta = a.total - b.total;
            assert_eq!(
                delta,
                a.categories["card_bonus"] - b.categories["card_bonus"]
            );
            delta
        })
        .collect()
}

fn finish(targets: &[usize], play_steward: bool) -> Game {
    let mut g = new_game();
    while !g.public.finished {
        let actor = g.public.active_player;
        let legal = g.legal_spaces();
        let p = &g.public.players[actor];
        let wants_room = targets.contains(&actor) && p.rooms() == 2;
        let action = if actor == 0
            && play_steward
            && !p.played_cards.iter().any(|id| id == "B136")
            && legal.contains(&Space::Lessons)
        {
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B136".into(),
                },
            }
        } else if wants_room
            && legal.contains(&Space::FarmExpansion)
            && p.supply.get(Good::Wood) >= 5
            && p.supply.get(Good::Reed) >= 2
        {
            (0..p.farm.len())
                .map(|i| Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![i],
                        stables: vec![],
                    },
                })
                .find(|a| g.validate_action(a).is_ok())
                .expect("a legal room")
        } else {
            let gathering = [
                Space::Fishing,
                Space::DayLaborer,
                Space::TravelingPlayers,
                Space::ClayPit,
                Space::Forest,
                Space::Copse,
                Space::Grove,
                Space::Hollow,
                Space::ReedBank,
                Space::GrainSeeds,
                Space::VegetableSeeds,
                Space::WesternQuarry,
                Space::EasternQuarry,
            ];
            let priority = wants_room
                .then(|| {
                    if p.supply.get(Good::Reed) < 2 && legal.contains(&Space::ReedBank) {
                        Some(Space::ReedBank)
                    } else if p.supply.get(Good::Wood) < 5 {
                        [Space::Forest, Space::Copse, Space::Grove]
                            .into_iter()
                            .find(|s| legal.contains(s))
                    } else {
                        None
                    }
                })
                .flatten();
            let space = priority
                .or_else(|| gathering.into_iter().find(|s| legal.contains(s)))
                .expect("normal available placement");
            Action {
                space,
                detail: Detail::None,
            }
        };
        g.apply(action).unwrap();
    }
    g
}

#[test]
fn b136_all_tied_room_leaders_gain_three_even_without_owning_the_card() {
    for (build, play, sizes, expected) in [
        (vec![2], true, vec![2, 2, 3, 2], vec![0, 0, 3, 0]),
        (vec![0, 2], true, vec![3, 2, 3, 2], vec![3, 0, 3, 0]),
        (vec![2], false, vec![2, 2, 3, 2], vec![0, 0, 0, 0]),
    ] {
        let g = finish(&build, play);
        assert_eq!(
            g.public
                .players
                .iter()
                .map(|p| p.rooms())
                .collect::<Vec<_>>(),
            sizes
        );
        assert_eq!(score_delta(&g), expected);
        let saved = g.save_json().unwrap();
        let loaded = Game::load_json(&saved).unwrap();
        assert_eq!(loaded.save_json().unwrap(), saved);
        assert_eq!(score_delta(&loaded), expected);
    }
}
