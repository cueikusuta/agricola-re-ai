use super::*;

fn e142_session_before_ordinary_harvest(
    skip: bool,
) -> (Session, crate::cards::CardSet, Vec<Vec<String>>) {
    use crate::cards::{card_set_for_game, CardKind};
    let cards = card_set_for_game(2, true);
    let named = ["E142", "B021", "C108"];
    let mut hands = vec![named.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 6,
                (0, CardKind::Occupation) => 5,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 1,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let (space, detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E142".into(),
                },
            ),
            2 => (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B021".into(),
                },
            ),
            _ if skip => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "C108".into(),
                },
            ),
            _ => (Space::DayLaborer, Detail::None),
        };
        work(&mut game, 0, space, detail);
        work(
            &mut game,
            1,
            if round == 3 {
                Space::MeetingPlace
            } else {
                Space::Fishing
            },
            Detail::None,
        );
    }
    assert_eq!(game.public.round, 4);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert!(game.will_harvest_after_work());
    let mut session = Session::new(config).unwrap();
    session.game = game;
    session
        .play(&json!({"space":Space::DayLaborer,"detail":Detail::None}))
        .unwrap();
    (session, cards, hands)
}

#[test]
fn e142_feeding_credits_only_real_grain_and_replays_skipped_and_completed_choices() {
    use crate::harvest_conversion_ops::SmugglerExchange::{GrainForStone, WoodForGrain};
    for skip in [false, true] {
        let (session, cards, hands) = e142_session_before_ordinary_harvest(skip);
        let before = session.game.public.players[0].supply.clone();
        assert_eq!(before.grain, 0);
        assert_eq!(
            session.game.public.players[0].c108_next_harvest_skip.armed,
            skip
        );
        let reserved = |game: &Game| game.public.card_accumulations[&0]["B021"][&Good::Food];
        let initial = reserved(&session.game);
        for (exchanges, exchanged, receipts) in [
            (vec![], false, 0),
            (vec![WoodForGrain, GrainForStone], !skip, u32::from(!skip)),
            (
                vec![WoodForGrain, WoodForGrain],
                false,
                2 * u32::from(!skip),
            ),
        ] {
            let mut branch = session.clone();
            branch
                .harvest(&json!({"feeding":FeedingPlan {
                    e142_exchanges: exchanges, ..FeedingPlan::default()
                }}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
                panic!("manual breeding follows feeding");
            };
            let preview = work.preview(&branch.game, Some(feeding)).unwrap();
            branch
                .harvest(&json!({"breeding":BreedingPlan::simple(&preview.players[0])}))
                .unwrap();
            assert_eq!(branch.game.public.round, 5);
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.supply.wood, before.wood - receipts);
            assert_eq!(owner.supply.stone, before.stone + u32::from(exchanged));
            assert_eq!(reserved(&branch.game), initial - receipts);
            assert_eq!(owner.supply, preview.players[0].supply);
            let saved = branch.export_save().unwrap();
            branch.import_save(&saved).unwrap();
            let replay = Game::replay_with_setup_and_start_player(
                branch.game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.game.public);
            assert_eq!(replay.cards.hands, branch.game.cards.hands);
        }
    }
}

#[test]
fn e142_c055_conflicting_wood_is_rejected_before_breeding_and_can_be_corrected() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::harvest_conversion_ops::SmugglerExchange::WoodForGrain;
    use crate::model::Good;

    let cards = card_set_for_game(2, true);
    let named = ["E142", "C055"];
    let mut hands = vec![named.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        hands[0].extend(pool.by_ref().take(6).map(|card| card.id.clone()));
        hands[1].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
    }
    let config = Config {
        players: 2,
        seed: 1,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };

    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E142".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);

    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C055".into(),
        },
    );
    work(&mut game, 1, Space::Forest, Detail::None);

    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![1],
        },
    );
    work(&mut game, 1, Space::MeetingPlace, Detail::None);

    // Forest was emptied in R1/R2: take R3's three wood and spend two on a stable.
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.round, 4);
    let mut remaining_food = Vec::new();
    for (gather, wood, both) in [(Space::ReedBank, 1, false), (Space::Forest, 4, true)] {
        let mut game = game.clone();
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, gather, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        assert_eq!(game.public.players[0].supply.wood, wood);
        let mut session = Session::new(config.clone()).unwrap();
        session.game = game;
        session
            .play(&json!({"space": Space::DayLaborer, "detail": Detail::None}))
            .unwrap();
        assert!(matches!(&session.pending, Some(PendingHarvest::Feeding(_))));
        // Web does not export a save during its local feeding editor.
        let before = session.game.save_json().unwrap();
        let feeding_view = session.view()["harvest"].clone();
        let mut plan = FeedingPlan {
            c055_convert: Some(Good::Wood),
            e142_exchanges: vec![WoodForGrain],
            ..FeedingPlan::default()
        };
        if !both {
            assert!(session.harvest(&json!({"feeding": plan})).is_err());
            assert_eq!(session.game.save_json().unwrap(), before);
            assert_eq!(session.view()["harvest"], feeding_view);
            assert!(matches!(&session.pending, Some(PendingHarvest::Feeding(_))));
            plan.c055_convert = None;
        }
        session.harvest(&json!({"feeding": plan})).unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
            panic!("a payable card combination must advance");
        };
        let projected = work.preview(&session.game, Some(feeding)).unwrap();
        assert_eq!(projected.players[0].supply.wood, wood - 1 - u32::from(both));
        assert_eq!(projected.players[0].supply.grain, 1);
        session
            .harvest(&json!({"breeding": BreedingPlan::simple(&projected.players[0])}))
            .unwrap();
        assert_eq!(session.game.public.round, 5);
        assert_eq!(
            session.game.public.players[0].supply,
            projected.players[0].supply
        );
        remaining_food.push(session.game.public.players[0].supply.food);
        let settled = session.export_save().unwrap();
        session.import_save(&settled).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            cards.clone(),
            Some(hands.clone()),
            Some(0),
            &session.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, session.game.public);
    }
    assert_eq!(remaining_food[1], remaining_food[0] + 2);
}
