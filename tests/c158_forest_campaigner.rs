use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy, SimpleDetails};

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn lesson(id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn dealt() -> Game {
    let cards = card_set_for_game(4, true);
    let chosen = ["C158", "D100"];
    let mut hands = vec![vec![]; 4];
    hands[0].extend(chosen.map(String::from));
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut options = cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !chosen.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                options
                    .by_ref()
                    .take(if seat == 0 && kind == CardKind::Occupation {
                        5
                    } else {
                        7
                    })
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 158,
            ..Config::default()
        },
        cards,
        hands,
        0,
    )
    .unwrap()
}

fn next_round() -> Game {
    let mut g = dealt();
    let start_food = g.public.players[0].supply.food;
    g.apply(lesson("C158")).unwrap();
    assert_eq!(g.public.players[0].supply.food, start_food);
    for space in [
        Space::Fishing,
        Space::DayLaborer,
        Space::ClayPit,
        Space::MeetingPlace,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Hollow,
    ] {
        g.apply(work(space)).unwrap();
    }
    assert_eq!((g.public.round, g.public.active_player), (2, 0));
    g
}

fn timber(g: &Game) -> u32 {
    g.public
        .accumulations
        .iter()
        .filter(|(space, _)| {
            space
                .accumulation_for(4)
                .is_some_and(|(good, _)| good == Good::Wood)
        })
        .map(|(_, amount)| *amount)
        .sum()
}

#[test]
fn card_owner_receives_food_before_the_timber_is_taken_and_replay_agrees() {
    for players in [2, 3] {
        assert!(card_set_for_game(players, true)
            .definition("C158")
            .is_none());
    }
    let mut g = next_round();
    assert!(timber(&g) >= 8);
    let before = g.public.players[0].supply.food;
    let others = g.public.players[1].supply.food;
    g.apply(work(Space::Forest)).unwrap();
    assert!(timber(&g) < 8);
    assert_eq!(g.public.players[0].supply.food, before + 1);
    assert_eq!(g.public.players[1].supply.food, others);
    let after = g.save_json().unwrap();
    assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
    g.apply(work(Space::Fishing)).unwrap();
    g.apply(work(Space::ClayPit)).unwrap();
    g.apply(work(Space::GrainSeeds)).unwrap();
    g.apply(work(Space::ReedBank)).unwrap();
    assert_eq!(g.public.players[0].supply.food, before + 1);
}

#[test]
fn owner_can_use_the_food_to_pay_lessons_and_only_accumulation_wood_counts() {
    for (extras, space, permitted) in [
        (0, Space::ClayPit, false),
        (1, Space::ClayPit, true),
        (1, Space::MeetingPlace, false),
    ] {
        let mut g = next_round();
        for (slot, amount) in &mut g.public.accumulations {
            if slot
                .accumulation_for(4)
                .is_some_and(|(good, _)| good == Good::Wood)
            {
                *amount = 0;
            }
        }
        g.public.accumulations.insert(Space::Forest, 7);
        if extras != 0 {
            g.public
                .space_extra_goods
                .entry(space)
                .or_default()
                .insert(Good::Wood, extras);
        }
        g.public.players[0].supply.food = 0;
        assert_eq!(g.legal_spaces().contains(&Space::Lessons), permitted);
        let obs = g.observation(0).unwrap();
        assert_eq!(
            CardChoiceDetails.produce(&obs, Space::Lessons).is_some(),
            permitted
        );
        assert_eq!(
            SimpleDetails.produce(&obs, Space::Lessons).is_some(),
            permitted
        );
        let before = g.state_hash();
        assert_eq!(g.apply(lesson("D100")).is_ok(), permitted);
        if permitted {
            assert_eq!(
                g.public.players[0].supply.food, 0,
                "the new food paid the fee"
            );
            assert!(g.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D100"));
        } else {
            assert_eq!(g.state_hash(), before);
        }
    }
}

#[test]
fn legal_zero_food_turn_can_pay_for_lessons_and_save_without_an_extra_worker() {
    use agricola_re_ai::engine::FreeAction;
    let mut g = next_round();
    let quantity = g.public.players[0].supply.food;
    g.apply_free(
        0,
        FreeAction::DiscardGood {
            good: Good::Food,
            quantity,
        },
    )
    .unwrap();
    assert_eq!(g.public.workers_placed[0], 0);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert!(g.legal_spaces().contains(&Space::Lessons));
    assert!(g
        .detail_hints(Space::Lessons)
        .occupations
        .iter()
        .any(|id| id == "D100"));
    g.apply(lesson("D100")).unwrap();
    assert_eq!(g.public.workers_placed[0], 1);
    assert_eq!(g.public.players[0].supply.food, 0);
    // No worker collected timber, so the same owner receives another food
    // before their second placement. Other seats do not have the occupation.
    for space in [
        Space::Fishing,
        Space::ClayPit,
        Space::GrainSeeds,
        Space::ReedBank,
    ] {
        g.apply(work(space)).unwrap();
    }
    assert_eq!(g.public.workers_placed[0], 2);
    assert_eq!(g.public.players[0].supply.food, 1);
    let save = g.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
}

#[test]
fn an_occupation_in_hand_does_not_pay_for_its_own_placement() {
    let mut g = dealt();
    g.public.accumulations.insert(Space::Forest, 8);
    let food = g.public.players[0].supply.food;
    g.apply(lesson("C158")).unwrap();
    assert_eq!(g.public.players[0].supply.food, food);
}
