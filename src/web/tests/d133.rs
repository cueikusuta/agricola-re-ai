use super::*;

#[test]
fn d133_d155_real_four_player_feeding_choices_use_shared_payment_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let mut set = card_set_for_game(4, true);
    set.definitions
        .sort_by_key(|definition| match definition.id.as_str() {
            "D133" => 0,
            "D155" => 1,
            _ => 2,
        });
    let mut hands = vec![Vec::new(); 4];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 133,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        assert_eq!(game.public.round, round);
        let (first, detail) = match round {
            1 | 2 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: (if round == 1 { "D133" } else { "D155" }).into(),
                },
            ),
            _ => (Space::GrainSeeds, Detail::None),
        };
        work(&mut game, 0, first, detail);
        for (seat, space) in [Space::ClayPit, Space::Fishing, Space::ReedBank]
            .into_iter()
            .enumerate()
        {
            work(&mut game, seat + 1, space, Detail::None);
        }
        work(
            &mut game,
            0,
            if round <= 2 {
                Space::Forest
            } else {
                Space::DayLaborer
            },
            Detail::None,
        );
        work(&mut game, 1, Space::Copse, Detail::None);
        work(&mut game, 2, Space::Grove, Detail::None);
        if round < 4 {
            work(&mut game, 3, Space::Hollow, Detail::None);
        }
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Hollow,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");
    let view = session.view();
    let offers = view["feeding_hints"]["spend_choices"].as_array().unwrap();
    assert_eq!(offers.len(), 2);
    assert_eq!(offers[0]["card_id"], "D133");
    assert_eq!(offers[1]["card_id"], "D155");

    let mut results = Vec::new();
    for choices in [vec![], vec!["D133"], vec!["D155"], vec!["D133", "D155"]] {
        let mut branch = session.clone();
        let mut plan = FeedingPlan::default();
        for card in choices {
            plan.spend_choices.insert(card.into(), 0);
        }
        branch.harvest(&json!({"feeding": plan})).unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &branch.pending else {
            panic!("actual ordinary manual breeding");
        };
        let preview = action.preview(&branch.game, Some(feeding)).unwrap();
        let owner = &preview.players[0];
        let expected = owner.supply.clone();
        let expected_points = owner.bonus_points;
        let breeding = BreedingPlan::simple(owner);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 5);
        let actual = &branch.game.public.players[0];
        assert_eq!(actual.supply, expected);
        assert_eq!(actual.bonus_points, expected_points);
        results.push((actual.supply.clone(), actual.bonus_points));
        let saved = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
    let (base, points) = &results[0];
    assert_eq!(results[1].0.wood + 1, base.wood);
    assert_eq!(results[1].0.grain + 1, base.grain);
    assert_eq!(results[1].0.food, base.food + 2);
    assert_eq!(results[1].1, points + 1);
    assert_eq!(results[2].0.wood + 1, base.wood);
    assert_eq!(results[2].0.grain, base.grain + 1);
    assert_eq!(results[2].0.food, base.food + 1);
    assert_eq!(results[2].1, *points);
    assert_eq!(results[3].0.wood + 2, base.wood);
    assert_eq!(results[3].0.grain, base.grain);
    assert_eq!(results[3].0.food, base.food + 3);
    assert_eq!(results[3].1, points + 1);
}
