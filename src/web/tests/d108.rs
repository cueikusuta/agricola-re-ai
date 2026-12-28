use super::*;

#[test]
fn d108_real_web_feeding_choice_matches_post_feeding_projection_and_replay() {
    use crate::cards::{card_set_for_game, CardKind};

    let mut set = card_set_for_game(2, true);
    set.definitions.sort_by_key(|card| card.id != "D108");
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3218,
            additional_action_space_enabled: true,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D108".into(),
            },
        ),
        (Space::Forest, Detail::None),
        (Space::ResourceMarket, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.players[0].supply.stone, 1);
    for _ in 2..=3 {
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(game.public.round, 4);
    for space in [Space::DayLaborer, Space::Forest, Space::Fishing] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    assert_eq!(session.view()["harvest"]["phase"], "feeding");

    let mut outcomes = Vec::new();
    for exchange in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({
                "feeding": FeedingPlan {
                    d108_exchange: exchange,
                    ..Default::default()
                }
            }))
            .unwrap();
        let Some(PendingHarvest::Breeding(action, feeding)) = &branch.pending else {
            panic!("actual ordinary manual breeding");
        };
        let preview = action.preview(&branch.game, Some(feeding)).unwrap();
        let owner = &preview.players[0];
        let expected = owner.supply.clone();
        assert_eq!(expected.stone, u32::from(!exchange));
        let breeding = BreedingPlan::simple(owner);
        branch.harvest(&json!({"breeding": breeding})).unwrap();
        assert_eq!(branch.game.public.round, 5);
        let actual = &branch.game.public.players[0].supply;
        assert_eq!(actual.stone, expected.stone);
        assert_eq!(actual.food, expected.food);
        outcomes.push((actual.stone, actual.food));
        let saved = branch.export_save().unwrap();
        let mut restored = Session::new(branch.game.config.clone()).unwrap();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
    assert_eq!(outcomes[0].0, 1);
    assert_eq!(outcomes[1].0, 0);
    assert_eq!(outcomes[1].1, outcomes[0].1 + 3);
}
