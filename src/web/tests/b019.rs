use super::*;

#[test]
fn b019_c020_choose_order_and_finish_the_real_web_r9_harvest() {
    b019_farmland_optional_plows_preserve_order(false, true);
}

#[test]
fn b019_b090_and_three_way_order_survive_normal_farmland_replay() {
    b019_farmland_optional_plows_preserve_order(true, false);
    b019_farmland_optional_plows_preserve_order(true, true);
}

#[test]
fn b019_farmland_c026_keeps_real_source_and_bake_choice_in_web() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::{Improvement, RoundCard};

    let set = card_set_for_game(2, true);
    let featured = ["B019", "C026", "A101"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => 5,
                (0, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let (config, mut game) = (1..=128)
        .find_map(|seed| {
            let config = Config {
                seed,
                ..Config::default()
            };
            let game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::MajorImprovement)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|card| *card == RoundCard::MajorImprovement))
            .then_some((config, game))
        })
        .expect("market is revealed by R3");
    let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        let owner = match round {
            1 => [
                (Space::Forest, Detail::None),
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "A101".into(),
                    },
                ),
            ],
            2 => [
                (Space::MeetingPlace, minor("B019")),
                (Space::ClayPit, Detail::None),
            ],
            3 => [
                (Space::MeetingPlace, minor("C026")),
                (
                    Space::MajorImprovement,
                    Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                ),
            ],
            _ => [
                (Space::GrainSeeds, Detail::None),
                (Space::DayLaborer, Detail::None),
            ],
        };
        for ((space, detail), other) in owner.into_iter().zip([Space::ReedBank, Space::Fishing]) {
            work(&mut game, 0, space, detail);
            work(&mut game, 1, other, Detail::None);
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    let food = game.public.players[0].supply.food;
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
        clock: fresh_match_clock(&json!({}), 2).unwrap(),
    };
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "farmland_trigger_order");
    let cards = order["cards"].as_array().unwrap();
    let c026 = cards.iter().position(|card| card == "C026").unwrap();
    let b019 = cards.iter().position(|card| card == "B019").unwrap();
    assert_eq!(cards.len(), 2);
    let id = order["decision_id"].as_u64().unwrap();
    for confirmed in [false, true] {
        let mut trial = session.clone();
        trial
            .resolve_decision(&json!({"decision_id":id,"order":[c026,b019]}))
            .unwrap();
        let offer = trial.view()["decision"].clone();
        assert_eq!(offer["type"], "farmland_bake");
        assert_eq!(offer["source_card"], "C026");
        let bake_id = offer["decision_id"].as_u64().unwrap();
        assert!(trial
            .resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}))
            .is_err());
        assert_eq!(trial.view()["decision"], offer);
        trial
            .resolve_decision(&json!({"decision_id":bake_id,"confirmed":confirmed}))
            .unwrap();
        let plow = trial.view()["decision"].clone();
        assert_eq!(plow["type"], "farmland_plow");
        assert_eq!(plow["source_card"], "B019");
        let plow_id = plow["decision_id"].as_u64().unwrap();
        trial
            .resolve_decision(&json!({"decision_id":plow_id,"cell":null}))
            .unwrap();
        assert_eq!(
            trial.game.public.players[0].supply.grain,
            u32::from(!confirmed)
        );
        assert_eq!(
            trial.game.public.players[0].supply.food,
            food + 2 * u32::from(confirmed)
        );
        assert_eq!(
            trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
            2
        );
        let saved = trial.export_save().unwrap();
        trial.import_save(&saved).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &trial.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, trial.game.public);
        assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
    }
}

fn assert_b019_last_site(mut trial: Game) {
    // Only B019 is active here. Normal plowing takes the last legal site.
    use crate::model::Tile;

    let player = &mut trial.public.players[0];
    let cell = crate::sow_hooks::valid_plow_sites_for_player(player)[0];
    for (index, space) in player.farm.iter_mut().enumerate() {
        if index != cell && matches!(space.tile, Tile::Empty) {
            space.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    assert_eq!(
        crate::sow_hooks::valid_plow_sites_for_player(player),
        [cell]
    );
    let result = trial
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell },
        })
        .unwrap();
    assert!(matches!(result, crate::pending::Transition::Completed));
    let player = &trial.public.players[0];
    assert!(matches!(player.farm[cell].tile, Tile::Field { .. }));
    assert!(crate::sow_hooks::valid_plow_sites_for_player(player).is_empty());
    assert_eq!(trial.public.card_accumulations[&0]["B019"][&Good::Food], 2);
}

fn b019_farmland_optional_plows_preserve_order(b090: bool, c020: bool) {
    use crate::cards::{card_set_for_game, CardKind};

    let set = card_set_for_game(2, true);
    let occupation = if b090 { "B090" } else { "A101" };
    let mut featured = vec!["B019", occupation];
    if c020 {
        featured.push("C020");
    }
    let mut hands = vec![
        featured.iter().map(|id| (*id).to_owned()).collect(),
        Vec::new(),
    ];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = match (seat, kind) {
                (0, CardKind::MinorImprovement) => {
                    if c020 {
                        5
                    } else {
                        6
                    }
                }
                (0, CardKind::Occupation) => 6,
                _ => 7,
            };
            hand.extend(remaining.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        seed: 19,
        ..Config::default()
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=8 {
        let (first, detail, second) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Detail::PlayOccupation {
                    card_id: occupation.into(),
                },
            ),
            2 => (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B019".into(),
                },
                Detail::None,
            ),
            _ => (Space::Forest, Detail::None, Detail::None),
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        let second_space = if round == 1 {
            Space::Lessons
        } else {
            Space::DayLaborer
        };
        work(&mut game, 0, second_space, second);
        let last = if round == 8 {
            Space::MeetingPlace
        } else {
            Space::ReedBank
        };
        work(&mut game, 1, last, Detail::None);
        if round == 2 && !b090 {
            assert_b019_last_site(game.clone());
        }
    }
    assert_eq!(game.public.round, 9);
    work(
        &mut game,
        1,
        if b090 {
            Space::GrainSeeds
        } else {
            Space::ClayPit
        },
        Detail::None,
    );
    let detail = if c020 {
        Detail::PlayMinor {
            card_id: "C020".into(),
        }
    } else {
        Detail::None
    };
    work(&mut game, 0, Space::MeetingPlace, detail);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert!(game.will_harvest_after_work());
    let base_cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let mut session = Session {
        game,
        mcts: false,
        budget: 8,
        pending: None,
        draft: None,
        clock_match_id: next_clock_match_id(),
        harvest_spend_done: Vec::new(),
        harvest_spend_choices: Vec::new(),
        clock: fresh_match_clock(&json!({}), 2).unwrap(),
    };
    session
        .play(&json!({"space": Space::Farmland, "detail": Detail::Plow { cell: base_cell }}))
        .unwrap();
    let order = session.view()["decision"].clone();
    assert_eq!(order["type"], "farmland_trigger_order");
    let order_id = order["decision_id"].as_u64().unwrap();
    assert!(
        session.export_save().is_err(),
        "the work is still only staged"
    );
    let cards = order["cards"].as_array().unwrap();
    assert_eq!(cards.len(), if b090 && c020 { 3 } else { 2 });
    assert!(cards.contains(&json!("B019")));
    assert_eq!(cards.contains(&json!("B090")), b090);
    assert_eq!(cards.contains(&json!("C020")), c020);
    let mut permutations = Vec::new();
    for first in 0..cards.len() {
        for second in (0..cards.len()).filter(|&i| i != first) {
            let mut sequence = vec![first, second];
            sequence.extend((0..cards.len()).filter(|&i| i != first && i != second));
            permutations.push(sequence);
        }
    }
    for sequence in permutations {
        let mut trial = session.clone();
        assert!(trial
            .resolve_decision(&json!({"decision_id":order_id,"order":[0,0]}))
            .is_err());
        assert_eq!(trial.view()["decision"], order);
        trial
            .resolve_decision(&json!({"decision_id":order_id,"order":sequence}))
            .unwrap();
        let mut previous_id = order_id;
        let mut chosen_cells = vec![json!(base_cell)];
        let mut b019_used = false;
        for (step, &index) in sequence.iter().enumerate() {
            let offer = trial.view()["decision"].clone();
            assert_eq!(offer["type"], "farmland_plow");
            assert_eq!(offer["source_card"], cards[index]);
            assert_eq!(offer["amount"], 1);
            let id = offer["decision_id"].as_u64().unwrap();
            assert_ne!(id, previous_id);
            assert!(trial
                .resolve_decision(&json!({"decision_id":previous_id,"cell":null}))
                .is_err());
            assert!(trial
                .resolve_decision(&json!({"decision_id":id,"cell":base_cell}))
                .is_err());
            assert_eq!(trial.view()["decision"], offer);
            let sites = offer["valid_sites"].as_array().unwrap();
            assert!(chosen_cells.iter().all(|cell| !sites.contains(cell)));
            // Accept the first (and third, when offered); decline the middle/second.
            let cell = if step == 1 {
                Value::Null
            } else {
                sites[0].clone()
            };
            if !cell.is_null() {
                chosen_cells.push(cell.clone());
                b019_used |= cards[index] == "B019";
            }
            trial
                .resolve_decision(&json!({"decision_id":id,"cell":cell}))
                .unwrap();
            previous_id = id;
        }
        assert_eq!(trial.view()["harvest"]["phase"], "feeding");
        trial
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
            panic!("manual breeding must follow feeding");
        };
        let projected = work.preview(&trial.game, Some(feeding)).unwrap();
        let breeding = BreedingPlan::simple(&projected.players[0]);
        trial.harvest(&json!({"breeding":breeding})).unwrap();
        assert_eq!(trial.game.public.round, 10);
        let farm = &trial.game.public.players[0].farm;
        assert_eq!(
            farm.iter()
                .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                .count(),
            chosen_cells.len()
        );
        assert_eq!(
            trial.game.public.card_accumulations[&0]["B019"][&Good::Food],
            if b019_used { 1 } else { 2 }
        );
        let save = trial.export_save().unwrap();
        trial.import_save(&save).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &trial.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, trial.game.public);
        assert_eq!(replay.integrity_hash(), trial.game.integrity_hash());
    }
}
