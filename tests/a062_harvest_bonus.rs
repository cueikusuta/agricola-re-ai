use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Observation, Space};
use agricola_re_ai::{Config, Game};
use Space::*;

struct Keg {
    choice: u32,
    grain_first: bool,
}

impl HarvestDetailPolicy for Keg {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            plan.a062_grain = self.choice;
            if self.grain_first {
                let grain = plan
                    .priorities
                    .iter()
                    .position(|s| *s == FeedSource::Grain)
                    .unwrap();
                plan.priorities.swap(0, grain);
            }
        }
        plan
    }
}

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn before_harvest(grain: u32) -> Game {
    assert!((2..=3).contains(&grain));
    let set = card_set_for_game(2, true);
    assert_eq!(set.definition("A062").unwrap().points, 0);
    let occupations: Vec<_> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .take(14)
        .map(|c| c.id.as_str())
        .collect();
    let minors: Vec<_> = std::iter::once("A062")
        .chain(
            set.definitions
                .iter()
                .filter(|c| {
                    c.kind == CardKind::MinorImprovement
                        && !matches!(c.id.as_str(), "A062" | "C063")
                })
                .map(|c| c.id.as_str())
                .take(13),
        )
        .collect();
    let hands = (0..2)
        .map(|p| {
            (7 * p..7 * p + 7)
                .flat_map(|i| [occupations[i].to_owned(), minors[i].to_owned()])
                .collect()
        })
        .collect();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 17,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for action in [
        take(GrainSeeds),
        take(Fishing),
        take(Forest),
        take(ReedBank),
        take(GrainSeeds),
        take(Fishing),
        take(ClayPit),
        take(ReedBank),
        take(if grain == 3 { GrainSeeds } else { ClayPit }),
        take(Fishing),
    ] {
        game.apply(action).unwrap();
    }
    assert_eq!(game.public.players[0].supply.grain, grain);
    // Satisfy the printed stock-of-two prerequisite independently of the
    // existing, separate lack of enforcement for that play requirement.
    game.apply(Action {
        space: MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A062".into(),
        },
    })
    .unwrap();
    for space in [ReedBank, ClayPit, Fishing, Forest] {
        game.apply(take(space)).unwrap();
    }
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "A062"));
    assert_eq!((game.public.round, game.public.active_player), (4, 1));
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.grain, grain);
    game
}

fn run_harvest(game: &mut Game, choice: u32, grain_first: bool) -> Result<(), String> {
    game.apply_with_harvest_policy(
        take(ReedBank),
        &Keg {
            choice,
            grain_first,
        },
    )
}

fn verified_save(g: &Game) -> String {
    let s = g.save_json().unwrap();
    let loaded = Game::load_json(&s).unwrap();
    assert_eq!(loaded.save_json().unwrap(), s);
    assert_eq!(loaded.log.events, g.log.events);
    s
}

#[test]
fn stocked_keg_credits_earned_points_and_feeds_with_the_three_food() {
    let before = before_harvest(3);
    let saved = verified_save(&before);
    for choice in 0_u32..=3 {
        let mut game = Game::load_json(&saved).unwrap();
        run_harvest(&mut game, choice, false).unwrap();
        let p = &game.public.players[0];
        assert_eq!((game.public.round, p.feeding_phases_completed), (5, 1));
        assert_eq!(p.begging, 0);
        // The family owes 4 with only 2 food originally. When the exchange
        // succeeds its three food arrive before ordinary feeding begins.
        assert_eq!(p.supply.food, u32::from(choice != 0));
        assert_eq!(p.supply.grain, if choice == 0 { 1 } else { 3 - choice });
        assert_eq!(p.card_points, 0);
        assert_eq!(p.bonus_points, choice.saturating_sub(1) as i32);
        let breakdown = agricola_re_ai::score::score_with_cards(
            agricola_re_ai::score::ScoringInput::new(p, 0),
            &game.card_set,
        );
        assert_eq!(breakdown.categories["cards"], 0);
        assert_eq!(breakdown.categories["bonus_points"], p.bonus_points);
        assert_eq!(
            (
                game.public.players[1].card_points,
                game.public.players[1].bonus_points
            ),
            (0, 0)
        );
        verified_save(&game);
    }
}

#[test]
fn preserves_the_chosen_feeding_order_and_the_unaffordable_exchange_path() {
    use agricola_re_ai::engine::RecordedAction;

    let mut game = before_harvest(3);
    run_harvest(&mut game, 2, true).unwrap();
    let p = &game.public.players[0];
    // After paying two grain to the keg, the player explicitly feeds the
    // remaining one grain before the new stock of food.
    assert_eq!(
        (p.supply.grain, p.supply.food, p.bonus_points, p.card_points),
        (0, 2, 1, 0)
    );
    let RecordedAction::Work {
        harvest_plans: Some(plans),
        ..
    } = serde_json::from_value::<RecordedAction>(game.log.events.last().unwrap().payload.clone())
        .unwrap()
    else {
        panic!("the completed worker action must record the harvest choices");
    };
    assert_eq!(plans[0].a062_grain, 2);
    assert_eq!(plans[0].priorities[0], FeedSource::Grain);
    verified_save(&game);

    let mut unable = before_harvest(2);
    let mut decline = unable.clone();
    run_harvest(&mut decline, 0, false).unwrap();
    run_harvest(&mut unable, 3, false).unwrap();
    assert_eq!(unable.public, decline.public);
    assert_eq!(
        (
            unable.public.players[0].card_points,
            unable.public.players[0].bonus_points
        ),
        (0, 0)
    );
    verified_save(&unable);
}
