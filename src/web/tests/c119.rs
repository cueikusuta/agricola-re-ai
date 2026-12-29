use super::replay::assert_session_replay;
use super::*;
use crate::cards::per_card_generated::c119::tests::{renovation, round_five_for};

fn session_for(owner: usize, last: bool) -> Session {
    let mut game = round_five_for(true, owner);
    if last {
        // The next seat takes Meeting Place in R6, leaving the owner last in R7.
        let mut place = |space| {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        };
        for round in [5, 6] {
            place(Space::Fishing);
            place(if round == 6 {
                Space::MeetingPlace
            } else {
                Space::Forest
            });
            place(Space::ClayPit);
            place(Space::Grove);
            place(Space::DayLaborer);
            place(Space::ReedBank);
            place(Space::GrainSeeds);
            place(Space::Copse);
        }
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::Grove,
            Space::Fishing,
            Space::DayLaborer,
            Space::ReedBank,
            Space::GrainSeeds,
        ] {
            place(space);
        }
    }
    assert_eq!(game.public.active_player, owner);
    assert_eq!(game.will_harvest_after_work(), last);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
}

fn finish_harvest(session: &mut Session) {
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("expected manual breeding");
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    let breeding = BreedingPlan::simple(&fed.players[0]);
    session.harvest(&json!({"breeding":breeding})).unwrap();
    assert_eq!(session.game.public.round, 8);
}

#[test]
fn c119_web_orders_both_rewards_before_ordinary_work_or_manual_harvest() {
    for last in [false, true] {
        let mut session = session_for(0, last);
        let before = session.game.public.players[0].supply.clone();
        let action = renovation();
        session
            .play(&json!({"space":action.space,"detail":action.detail}))
            .unwrap();
        let offer = session.view()["decision"].clone();
        assert_eq!(offer["type"], "e013_trigger_order");
        let cards = offer["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 2);
        assert!(cards.contains(&json!("C119")) && cards.contains(&json!("D081")));
        let id = offer["decision_id"].as_u64().unwrap();
        assert!(session.export_save().is_err());
        let saved = session.game.save_json().unwrap();
        let Some(PendingHarvest::PostWorkSequence { game, .. }) = &session.pending else {
            panic!("expected a staged renovation");
        };
        let mut wrong = game.pending().unwrap().clone();
        wrong.player = 1;
        assert!(!is_renovation_work_choice(&wrong));
        for bad in [
            json!({"decision_id":id+1,"order":[0,1]}),
            json!({"decision_id":id,"order":[0,0]}),
        ] {
            assert!(session.resolve_decision(&bad).is_err());
            assert_eq!(session.game.save_json().unwrap(), saved);
            assert_eq!(session.view()["decision"], offer);
        }
        for order in [[0, 1], [1, 0]] {
            let mut branch = session.clone();
            branch
                .resolve_decision(&json!({"decision_id":id,"order":order}))
                .unwrap();
            if last {
                let Some(PendingHarvest::Feeding(work)) = &branch.pending else {
                    panic!("expected manual feeding after both rewards");
                };
                let projected = work.final_work_projection(&branch.game).unwrap();
                let supply = &projected.public.players[0].supply;
                assert_eq!(supply.wood, before.wood + 2);
                assert_eq!(supply.stone, before.stone + 1);
                finish_harvest(&mut branch);
            } else {
                let supply = &branch.game.public.players[0].supply;
                assert_eq!(supply.wood, before.wood + 1);
                assert_eq!(supply.stone, before.stone + 1);
            }
            assert_session_replay(&mut branch);
        }
    }
}

#[test]
fn c119_cpu_renovation_keeps_the_order_off_the_human_seat() {
    for last in [false, true] {
        let mut session = session_for(1, last);
        let before = session.game.public.players[1].supply.clone();
        assert!(session.try_cpu_candidate(&renovation()));
        assert_ne!(session.view()["decision"]["type"], "e013_trigger_order");
        if last {
            finish_harvest(&mut session);
        } else {
            session.advance_cpu().unwrap();
        }
        let supply = &session.game.public.players[1].supply;
        assert_eq!(supply.wood, before.wood + if last { 2 } else { 1 });
        assert_eq!(supply.stone, before.stone + 1);
        assert_session_replay(&mut session);
    }
}
