use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, Space};

#[test]
fn wage_counts_both_actual_ovens_but_not_the_well_and_passes_left() {
    let deck = card_set_for_game(2, true);
    let mut game = (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                deck.clone(),
            )
            .unwrap();
            let owner = game.public.active_player;
            game.cards.hands[owner]
                .iter()
                .any(|id| id == "B007")
                .then_some(game)
        })
        .expect("B007 is dealt from the standard pool");
    let owner = game.public.active_player;
    let purchases = [
        Improvement::ClayOven,
        Improvement::StoneOven,
        Improvement::Well,
    ];
    let mut bought = 0;

    while game.public.round <= 13 && !game.public.finished {
        let active = game.public.active_player;
        let legal = game.legal_spaces();
        let player = &game.public.players[owner];
        if active == owner {
            if let Some(&improvement) = purchases.get(bought) {
                if legal.contains(&Space::MajorImprovement)
                    && improvement
                        .cost()
                        .iter()
                        .all(|&(good, amount)| player.supply.get(good) >= amount)
                {
                    game.apply(Action {
                        space: Space::MajorImprovement,
                        detail: Detail::Buy {
                            improvement,
                            instant_bake: 0,
                        },
                    })
                    .unwrap();
                    bought += 1;
                    continue;
                }
            } else if legal.contains(&Space::MeetingPlace) {
                assert_eq!(
                    player.improvements,
                    vec![
                        Improvement::ClayOven,
                        Improvement::StoneOven,
                        Improvement::Well
                    ]
                );
                let food = player.supply.food;
                game.apply(Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "B007".into(),
                    },
                })
                .unwrap();
                assert_eq!(game.public.players[owner].supply.food - food, 4);
                assert!(!game.public.players[owner]
                    .played_cards
                    .iter()
                    .any(|id| id == "B007"));
                assert!(game.cards.hands[(owner + 1) % 2]
                    .iter()
                    .any(|id| id == "B007"));
                let save = game.save_json().unwrap();
                assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
                return;
            }
        }

        let spaces = if active == owner {
            [
                Space::WesternQuarry,
                Space::EasternQuarry,
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
                Space::GrainSeeds,
            ]
        } else {
            [
                Space::Fishing,
                Space::DayLaborer,
                Space::GrainSeeds,
                Space::Forest,
                Space::ReedBank,
                Space::ClayPit,
                Space::WesternQuarry,
                Space::EasternQuarry,
            ]
        };
        let space = spaces
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    panic!("did not reach the Wage play (bought {bought} of 3 majors)");
}
