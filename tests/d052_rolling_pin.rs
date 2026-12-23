use std::cell::Cell;

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Observation, Space};

fn take(game: &mut Game, space: Space, detail: Detail) {
    let (round, seat) = (game.public.round, game.public.active_player);
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("R{round} seat {seat} {space:?}: {error}"));
}

fn plain(game: &mut Game, space: Space) {
    take(game, space, Detail::None);
}

fn pin() -> Detail {
    Detail::PlayMinor {
        card_id: "D052".into(),
    }
}

fn standard_deal() -> Game {
    let set = card_set_for_game(2, true);
    (1..=100_000)
        .find_map(|seed| {
            let game = Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                set.clone(),
            )
            .unwrap();
            let hand = &game.cards.hands[game.public.active_player];
            // A101 affects final scoring only.
            (hand.iter().any(|id| id == "D052") && hand.iter().any(|id| id == "A101"))
                .then_some(game)
        })
        .expect("D052 and A101 dealt to the starting player")
}

struct ObserveFeeding {
    owner: usize,
    food: Cell<Option<u32>>,
}

impl HarvestDetailPolicy for ObserveFeeding {
    fn plan_feeding(&self, observation: &Observation) -> FeedingPlan {
        if observation.player_id == self.owner {
            self.food
                .set(Some(observation.public.players[self.owner].supply.food));
        }
        FeedingPlan::default()
    }
}

#[test]
fn d052_printed_prerequisite_and_actual_harvest_preview_match_the_commit() {
    for last_opponent_clay in [None, Some(2), Some(3)] {
        let mut game = standard_deal();
        let owner = game.public.active_player;
        let other = 1 - owner;
        plain(&mut game, Space::Forest); // owner gains 3 wood
        plain(&mut game, Space::ReedBank);
        let before = game.save_json().unwrap();
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: pin(),
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), before, "occupation is required");
        take(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A101".into(),
            },
        );
        plain(&mut game, Space::MeetingPlace); // other starts round 2
        plain(&mut game, Space::Fishing);
        take(&mut game, Space::MeetingPlace, pin()); // owner starts round 3
        assert_eq!(game.public.players[owner].supply.wood, 2);
        assert_eq!(game.public.players[owner].played_cards, ["A101", "D052"]);
        plain(
            &mut game,
            if last_opponent_clay == Some(2) {
                Space::ClayPit
            } else {
                Space::ReedBank
            },
        );
        take(&mut game, Space::Farmland, Detail::Plow { cell: 2 });

        plain(&mut game, Space::ReedBank);
        plain(&mut game, Space::MeetingPlace); // other starts round 4
        if game.public.players[owner].supply.food < 3 {
            plain(&mut game, Space::Fishing);
        } else {
            take(&mut game, Space::Farmland, Detail::Plow { cell: 3 });
        }
        plain(
            &mut game,
            if last_opponent_clay == Some(3) {
                Space::ClayPit
            } else {
                Space::DayLaborer
            },
        );

        assert_eq!(game.public.round, 4);
        plain(&mut game, Space::Forest);
        plain(&mut game, Space::ReedBank);
        plain(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, owner);
        let last = Action {
            space: Space::ClayPit,
            detail: Detail::None,
        };
        let before = game.save_json().unwrap();
        let clay = match last_opponent_clay {
            None => 4,
            Some(round) => 4 - round,
        };
        let bonus = u32::from(clay > 2);
        assert_eq!(game.public.players[owner].supply.food, 3);
        let preview = game.preview_harvest(&last, None).unwrap();
        assert_eq!(preview.players[owner].supply.clay, clay);
        assert_eq!(preview.players[owner].supply.food, 3 + bonus);
        assert_eq!(
            preview.players[other].supply.food,
            game.public.players[other].supply.food,
        );
        let plans = vec![FeedingPlan::default(); 2];
        let fed_preview = game.preview_harvest(&last, Some(&plans)).unwrap();
        assert_eq!(fed_preview.players[owner].supply.food, 0);
        assert_eq!(fed_preview.players[owner].begging, 1 - bonus);
        assert_eq!(game.save_json().unwrap(), before, "preview is read-only");

        let policy = ObserveFeeding {
            owner,
            food: Cell::new(None),
        };
        game.apply_with_harvest_policy(last, &policy).unwrap();
        assert_eq!(policy.food.get(), Some(3 + bonus));
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[owner].supply.food, 0);
        assert_eq!(game.public.players[owner].begging, 1 - bonus);
        assert_eq!(
            game.public.players[other].supply.food,
            fed_preview.players[other].supply.food
        );

        // R5 has no harvest: the same owner gain applies exactly once.
        plain(&mut game, Space::Forest);
        plain(&mut game, Space::ReedBank);
        plain(&mut game, Space::DayLaborer);
        assert_eq!(game.public.players[owner].supply.food, 0);
        take(&mut game, Space::Farmland, Detail::Plow { cell: 7 });
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.players[owner].supply.food, bonus);
        let after = game.save_json().unwrap();
        assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
    }
}
