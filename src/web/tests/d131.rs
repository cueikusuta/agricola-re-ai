use super::*;

#[test]
fn last_human_major_via_minor_oven_offers_registered_sources() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    use crate::cards::{card_set_for_game, CardKind};
    let mut set = card_set_for_game(3, true);
    if set.definition("E064").is_none() {
        set.definitions
            .push(crate::cards::card_definition("E064").unwrap());
    }
    set.definitions
        .sort_by_key(|card| !matches!(card.id.as_str(), "D131" | "E064"));
    let mut hands = vec![Vec::new(); 3];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for hand in &mut hands {
            hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 3600,
            additional_action_space_enabled: false,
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
                card_id: "D131".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "E064".into(),
            },
        ),
        (Space::DayLaborer, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::ReedBank, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    for _ in 4..7 {
        for space in [
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::DayLaborer,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    for space in [
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(game.public.players[0].supply.clay >= 3);
    assert!(game.public.players[0].supply.stone >= 1);
    let before = game.public.clone();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::MeetingPlace,
            "detail":Detail::BuyDetailed {improvement:Improvement::ClayOven,instant_baking:vec![]}
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "registered_bake_grant");
    assert_eq!(offer["source_card"], "ClayOven");
    let id = offer["decision_id"].as_u64().unwrap();
    for source in [None, Some(BakingSource::Minor(MinorBakingSlot::SimpleOven))] {
        let mut branch = session.clone();
        let baking = source.map(|source| vec![BakingSourceAllocation { source, grain: 1 }]);
        branch
            .resolve_decision(&json!({"decision_id":id,"baking_sources":baking}))
            .unwrap();
        let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
            panic!("missing manual feeding")
        };
        let projected = work.preview(&branch.game, None).unwrap();
        assert!(projected.players[0]
            .improvements
            .contains(&Improvement::ClayOven));
        assert_eq!(
            projected.players[0].supply.clay,
            before.players[0].supply.clay - 3
        );
        assert_eq!(
            projected.players[0].supply.stone,
            before.players[0].supply.stone - 1
        );
        assert_eq!(
            projected.players[0].supply.grain,
            1 - u32::from(source.is_some())
        );
        assert_eq!(projected.workers_placed, vec![2, 2, 2]);
        branch
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("missing breeding")
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        branch
            .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
            .unwrap();
        assert_eq!(branch.game.public.start_player, 0);
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}
