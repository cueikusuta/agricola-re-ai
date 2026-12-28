use super::*;

fn e132_before_normal_harvest(target: u8, limited_grain: bool, with_d099: bool) -> Session {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::model::RoundCard;

    let cards = card_set_for_game(2, true);
    assert!(cards.definition("E132").is_some());
    let mut hands = vec![vec!["E132".to_owned()], Vec::new()];
    if with_d099 {
        hands[0].push("D099".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count0 = if kind == CardKind::Occupation {
            if with_d099 {
                5
            } else {
                6
            }
        } else {
            7
        };
        let mut pool = cards
            .definitions
            .iter()
            .filter(|d| d.id != "E132" && (!with_d099 || d.id != "D099") && d.kind == kind);
        hands[0].extend(pool.by_ref().take(count0).map(|d| d.id.clone()));
        hands[1].extend(pool.by_ref().take(7).map(|d| d.id.clone()));
    }
    let mut game = (1..=64)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.hidden_round_deck.iter().rev().nth(6) == Some(&RoundCard::VegetableSeeds))
                .then_some(game)
        })
        .expect("a genuine R8 vegetable seeds reveal");
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=target {
        assert_eq!(game.public.round, round);
        let first = match round {
            1 => Space::Lessons,
            2 if with_d099 => Space::Lessons,
            3 if with_d099 => Space::ClayPit,
            5..=7 if limited_grain => Space::ReedBank,
            2..=7 => Space::GrainSeeds,
            _ => Space::VegetableSeeds,
        };
        let detail = if round == 1 {
            Detail::PlayOccupation {
                card_id: "E132".into(),
            }
        } else if round == 2 && with_d099 {
            Detail::PlayOccupation {
                card_id: "D099".into(),
            }
        } else {
            Detail::None
        };
        work(&mut game, 0, first, detail);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        if round == target {
            break;
        }
        work(&mut game, 1, Space::Fishing, Detail::None);
    }
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::Fishing,
        detail: Detail::None
    }));
    assert!(matches!(session.pending, Some(PendingHarvest::Feeding(_))));
    session
}

fn e132_finish_web_harvest(session: &mut Session, exchange: bool) {
    session
        .harvest(&json!({"feeding": FeedingPlan {
            e132_exchange: exchange, ..FeedingPlan::default()
        }}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding after the feeding decision");
    };
    let preview = work.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&preview.players[0]);
    session.harvest(&json!({"breeding": breeding})).unwrap();
}

#[test]
fn e132_grain_and_vegetable_are_spent_once_per_harvest() {
    let initial = e132_before_normal_harvest(9, false, false);
    let mut kept = initial.clone();
    let mut swapped = initial.clone();
    e132_finish_web_harvest(&mut kept, false);
    e132_finish_web_harvest(&mut swapped, true);
    let (a, b) = (
        &kept.game.public.players[0].supply,
        &swapped.game.public.players[0].supply,
    );
    assert_eq!(
        (b.grain, b.vegetable, b.food),
        (a.grain - 1, a.vegetable - 1, a.food + 6)
    );
}

#[test]
fn e132_final_harvest_spent_pair_cannot_score_and_other_pairs_are_optional() {
    let mut insufficient = e132_before_normal_harvest(14, true, false);
    e132_finish_web_harvest(&mut insufficient, true);
    assert_eq!(
        insufficient.view()["decision"]["maximum"],
        2,
        "the pair spent for food cannot be paid again during final scoring"
    );

    let mut initial = e132_before_normal_harvest(14, false, false);
    e132_finish_web_harvest(&mut initial, true);
    let view = initial.view()["decision"].clone();
    assert_eq!(view["source_card"], "E132");
    assert_eq!(view["maximum"], 3);
    let id = view["decision_id"].as_u64().unwrap();
    assert!(!initial.game.public.finished);
    let save = initial.export_save().unwrap();
    initial.import_save(&save).unwrap();
    assert_eq!(initial.view()["decision"], view);
    assert!(initial
        .resolve_decision(&json!({"decision_id":id,"count":4}))
        .is_err());
    assert!(initial
        .resolve_decision(&json!({"decision_id":id+1,"count":1}))
        .is_err());
    assert_eq!(initial.view()["decision"], view);
    let before = initial.game.public.players[0].clone();
    for count in 0..=3 {
        let mut branch = initial.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"count":count}))
            .unwrap();
        assert!(branch.game.public.finished);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.grain, before.supply.grain - count);
        assert_eq!(owner.supply.vegetable, before.supply.vegetable - count);
        assert_eq!(owner.bonus_points, before.bonus_points + count as i32 * 2);
        let score = crate::score::score_with_cards(
            crate::score::scoring_input_for_game_player(&branch.game, owner.id).unwrap(),
            &branch.game.card_set,
        );
        let mut paid = before.clone();
        paid.supply.grain -= count;
        paid.supply.vegetable -= count;
        let base = crate::score::score(&paid);
        assert_eq!(score.categories["grain"], base.categories["grain"]);
        assert_eq!(
            score.categories["vegetables"],
            base.categories["vegetables"]
        );
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
    }
}

#[test]
fn e132_and_d099_same_owner_get_distinct_ordered_final_harvest_offers() {
    let mut session = e132_before_normal_harvest(14, false, true);
    e132_finish_web_harvest(&mut session, true);
    let d099 = session.view()["decision"].clone();
    assert_eq!(
        d099["source_card"], "D099",
        "same-seat order is card ID order"
    );
    assert_eq!(d099["maximum"], 2);
    let d099_id = d099["decision_id"].as_u64().unwrap();
    let before = session.game.public.players[0].clone();
    assert!(before.supply.clay >= 2);
    for pay_clay in [false, true] {
        let mut branch = session.clone();
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], d099);
        branch
            .resolve_decision(&json!({"decision_id":d099_id, "count":if pay_clay { 2 } else { 0 }}))
            .unwrap();
        assert!(!branch.game.public.finished, "E132 is still pending");
        let e132 = branch.view()["decision"].clone();
        let id = e132["decision_id"].as_u64().unwrap();
        assert_ne!(id, d099_id);
        assert_eq!(e132["source_card"], "E132");
        assert_eq!(
            e132["maximum"],
            u32::min(before.supply.grain, before.supply.vegetable).min(3)
        );
        let midway = branch.game.public.players[0].clone();
        let clay = if pay_clay { 2 } else { 0 };
        assert_eq!(midway.supply.clay, before.supply.clay - clay);
        assert_eq!(midway.supply.grain, before.supply.grain);
        assert_eq!(midway.supply.vegetable, before.supply.vegetable);
        assert_eq!(midway.bonus_points, before.bonus_points + clay as i32);
        let paused = branch.export_save().unwrap();
        branch.import_save(&paused).unwrap();
        assert_eq!(branch.view()["decision"], e132);
        assert!(branch
            .resolve_decision(&json!({"decision_id":d099_id, "count":1}))
            .is_err());
        assert_eq!(branch.view()["decision"], e132);
        branch
            .resolve_decision(&json!({"decision_id":id,"count":2}))
            .unwrap();
        assert!(branch.game.public.finished);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.clay, midway.supply.clay);
        assert_eq!(owner.supply.grain, midway.supply.grain - 2);
        assert_eq!(owner.supply.vegetable, midway.supply.vegetable - 2);
        assert_eq!(owner.bonus_points, midway.bonus_points + 4);
        let final_score = standings_for_game(&branch.game).unwrap();
        let saved = branch.export_save().unwrap();
        branch.import_save(&saved).unwrap();
        let replay = Game::replay_with_setup_and_start_player(
            branch.game.config.clone(),
            (*branch.game.card_set).clone(),
            branch.game.log.initial_hands.clone(),
            Some(0),
            &branch.game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.game.public);
        assert_eq!(standings_for_game(&replay).unwrap(), final_score);
    }
}
