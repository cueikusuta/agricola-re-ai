//! The owner's actual Grove and Forest actions pay at the work boundary,
//! before feeding, and do not depend on which other seats used the board.
use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};

fn action(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn fixture() -> Game {
    let set = card_set_for_game(4, true);
    let owner = 3;
    let mut hands = vec![vec![]; 4];
    hands[owner].push("B158".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B158");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                rest.by_ref()
                    .take(7 - usize::from(kind == CardKind::Occupation && seat == owner))
                    .map(|c| c.id.clone()),
            );
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 2,
            players: 4,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for space in [Space::Fishing, Space::DayLaborer, Space::ClayPit] {
        g.apply(action(space)).unwrap();
    }
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B158".into(),
        },
    })
    .unwrap();
    g
}

fn harmless(g: &Game) -> Space {
    let non_reward = [
        Space::DayLaborer,
        Space::Fishing,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::WesternQuarry,
        Space::ResourceMarket,
    ];
    let legal = g.legal_spaces();
    non_reward
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap()
}

#[test]
fn b158_round_reward_requires_four_person_experimental_games() {
    let normal = verified_basic_card_set(2).unwrap();
    assert_eq!(normal.definitions.len(), 58);
    assert!(normal.definition("B158").is_none());
    for n in 2..=4 {
        assert_eq!(
            card_set_for_game(n, true).definition("B158").is_some(),
            n == 4
        );
        assert!(card_set_for_game(n, false).definition("B158").is_none());
    }
}

#[test]
fn b158_r4_feeding_preview_and_commit_use_the_same_owner_rewards() {
    for swap in [false, true] {
        let (a, b) = if swap {
            (Space::Grove, Space::Forest)
        } else {
            (Space::Forest, Space::Grove)
        };
        let mut g = fixture();
        while g.public.round < 4 {
            g.apply(action(harmless(&g))).unwrap();
        }
        while !g.will_harvest_after_work() {
            let space = if g.public.active_player == 3 {
                a
            } else {
                harmless(&g)
            };
            g.apply(action(space)).unwrap();
        }
        assert_eq!(g.public.active_player, 3);
        let before = g.save_json().unwrap();
        assert!(g.legal_spaces().contains(&b));
        let on = g.preview_harvest(&action(b), None).unwrap();
        let off = g.preview_harvest(&action(Space::Copse), None).unwrap();
        assert_eq!(on.players[3].supply.food, off.players[3].supply.food + 5);
        assert_eq!(g.save_json().unwrap(), before);
        g.apply(action(b)).unwrap();
        assert_eq!(g.public.round, 5);
        assert_eq!(
            g.public.players[3].supply.food,
            on.players[3].supply.food - 4
        );
        let after = g.save_json().unwrap();
        assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
    }
}

#[test]
fn b158_completes_nontharvest_round_once_and_does_not_pay_for_other_seats() {
    for both_own in [false, true] {
        let mut g = fixture();
        while g.public.round < 2 {
            g.apply(action(harmless(&g))).unwrap();
        }
        assert_eq!(g.public.active_player, 0);
        g.apply(action(if both_own {
            Space::Hollow
        } else {
            Space::Grove
        }))
        .unwrap();
        g.apply(action(Space::ClayPit)).unwrap();
        g.apply(action(Space::ReedBank)).unwrap();
        g.apply(action(Space::Forest)).unwrap();
        while g.public.workers_placed.iter().copied().sum::<u8>() + 1
            < g.public.work_quota.iter().copied().sum::<u8>()
        {
            g.apply(action(harmless(&g))).unwrap();
        }
        let food = g.public.players[3].supply.food;
        g.apply(action(if both_own { Space::Grove } else { Space::Copse }))
            .unwrap();
        assert_eq!(g.public.round, 3);
        assert_eq!(
            g.public.players[3].supply.food,
            food + if both_own { 5 } else { 0 }
        );
        assert!(g
            .public
            .used_by_player
            .iter()
            .all(|spaces| spaces.is_empty()));
    }
}

#[path = "card_scenarios/harness.rs"]
mod harness;

#[test]
fn b158_late_worker_resumes_with_food_and_keeps_the_breeding_pair() {
    use agricola_re_ai::model::{Animal, Good, Improvement};
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
    use harness::Scenario;

    for reverse in [false, true] {
        // Set up the otherwise lengthy farm and occupations directly. The
        // final eight placements, suspension and feeding use the real engine.
        let mut s = Scenario::new(4);
        let owner = 3;
        s.set_round(4)
            .place_played_card(owner, "B158")
            .place_played_card(owner, "A042")
            .place_played_card(owner, "B121")
            .add_major(owner, Improvement::Fireplace2)
            .add_pasture(owner, 1, vec![13, 14], Some(Animal::Sheep), 2)
            .set_good(owner, Good::Food, 0);
        for space in [
            Space::Hollow,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Grove,
            Space::ClayPit,
            Space::Fishing,
            Space::GrainSeeds,
        ] {
            s.must_apply(space, Detail::None);
        }
        assert!(s.game.will_harvest_after_work());
        let Transition::Paused(pending) =
            s.apply_with_decisions(Space::Forest, Detail::None).unwrap()
        else {
            panic!("expected work effect order");
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = pending.kind else {
            panic!("expected work effect order");
        };
        let mut chosen_order: Vec<_> = (0..triggers.len()).collect();
        if reverse {
            chosen_order.reverse();
        }
        assert!(matches!(
            s.resolve_pending(PendingResolution::ChooseTriggerOrder { chosen_order })
                .unwrap(),
            Transition::Completed
        ));
        assert_eq!(s.game.public.round, 5);
        assert_eq!(s.player(owner).animal_count(Animal::Sheep), 3);
    }
}
