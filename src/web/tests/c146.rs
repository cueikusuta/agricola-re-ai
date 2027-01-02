use super::replay::assert_session_replay;
use super::*;
use crate::cards::per_card_generated::c146::tests::{
    c146_legal_four_player_lessons_ready, stored_pairs,
};
use crate::cards::{card_set_for_game, CardKind};
use crate::engine::ConstructionPayment;
use crate::model::{Good, House, Improvement, RoundCard};

fn legal_take(game: &mut Game, seat: usize, space: Space) {
    assert_eq!(game.public.active_player, seat);
    let tr = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|e| panic!("seat {seat} on {space:?} failed: {e}"));
    assert_eq!(tr, Transition::Completed);
}

fn legal_buy(game: &mut Game, seat: usize, improvement: Improvement) {
    assert_eq!(game.public.active_player, seat);
    let tr = game
        .apply_with_decisions(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement,
                instant_bake: 0,
            },
        })
        .unwrap_or_else(|e| panic!("seat {seat} buy {improvement:?} failed: {e}"));
    assert_eq!(tr, Transition::Completed);
}

fn legal_play_occ(game: &mut Game, seat: usize, card_id: &str) {
    assert_eq!(game.public.active_player, seat);
    let tr = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        })
        .unwrap_or_else(|e| panic!("seat {seat} play {card_id} failed: {e}"));
    assert_eq!(tr, Transition::Completed);
}

fn deal_legal_hands(
    players: usize,
    fixed: &[&[&str]],
) -> (crate::cards::CardSet, Vec<Vec<String>>) {
    let set = card_set_for_game(players, true);
    let mut hands: Vec<Vec<String>> = (0..players)
        .map(|seat| {
            fixed
                .get(seat)
                .map(|cards| cards.iter().map(|id| (*id).to_owned()).collect())
                .unwrap_or_default()
        })
        .collect();
    let mut reserved = std::collections::BTreeSet::new();
    for hand in &hands {
        for id in hand {
            assert!(set.definition(id).is_some(), "missing card {id}");
            reserved.insert(id.clone());
        }
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(&card.id))
            .map(|card| card.id.clone())
            .collect();
        deck.sort();
        let mut deck = deck.into_iter();
        for hand in &mut hands {
            let count = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(deck.by_ref().take(7 - count));
        }
    }
    (set, hands)
}

fn c146_legal_three_player_two_improvements_ready() -> Game {
    let (set, hands) = deal_legal_hands(3, &[&["C146"]]);
    let seed = (1..256u64)
        .find(|&candidate| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed: candidate,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .is_ok_and(|g| g.public.revealed[0] == RoundCard::MajorImprovement)
        })
        .expect("a natural 3p seed reveals MajorImprovement in round 1");
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("legal 3p game");

    // R1: S0 gains clay+food; S1/S2 prepare R4 harvest food.
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Forest);
    legal_take(&mut game, 2, Space::ReedBank);
    legal_take(&mut game, 0, Space::DayLaborer);
    legal_take(&mut game, 1, Space::Fishing);
    legal_take(&mut game, 2, Space::Grove);

    // R2: S0 gathers clay and buys Fireplace2.
    legal_take(&mut game, 0, Space::Hollow);
    legal_take(&mut game, 1, Space::Forest);
    legal_take(&mut game, 2, Space::ReedBank);
    legal_buy(&mut game, 0, Improvement::Fireplace2);
    legal_take(&mut game, 1, Space::Grove);
    legal_take(&mut game, 2, Space::DayLaborer);

    // R3: S0 gathers 2 clay for Fireplace3.
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Forest);
    legal_take(&mut game, 2, Space::ReedBank);
    legal_take(&mut game, 0, Space::Hollow);
    legal_take(&mut game, 1, Space::DayLaborer);
    legal_take(&mut game, 2, Space::Grove);

    // R4: S0 gathers 3rd clay and buys Fireplace3; R4 harvest feeds all seats.
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Forest);
    legal_take(&mut game, 2, Space::ReedBank);
    legal_buy(&mut game, 0, Improvement::Fireplace3);
    legal_take(&mut game, 1, Space::Grove);
    legal_take(&mut game, 2, Space::Fishing);

    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace3));
    game
}

/// Build a 100% legal 4-player Session where seat 0 owns C146 with one placed
/// (Wood, Clay) pair, seat 1 owns B168 (triggering ChooseTriggerOrder on
/// renovation) and B145 (enabling WithConstructionPayment wood-for-reed
/// renovation), and HouseRedevelopment naturally reveals in Round 5.
/// When `harvesting` is false, stops at Round 5 seat 1 worker 1.
/// When `harvesting` is true, seat 2 takes MeetingPlace in Round 6 so Round 7
/// runs S2 -> S3 -> S0 -> S1 and stops at seat 1 worker 2 (final worker before
/// Round 7 harvest).
fn c146_legal_four_player_b168_renovation_session(harvesting: bool) -> Session {
    let (set, hands) = deal_legal_hands(4, &[&["C146"], &["B168", "B145"]]);
    let seed = (1..512u64)
        .find(|&candidate| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed: candidate,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .is_ok_and(|g| {
                g.public.revealed[0] == RoundCard::MajorImprovement
                    && g.hidden_round_deck.iter().rev().nth(3)
                        == Some(&RoundCard::HouseRedevelopment)
            })
        })
        .expect("a natural 4p seed reveals MajorImprovement in R1 and HouseRedevelopment in R5");
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("legal 4p game");

    // R1: S0 collects 2 clay (Hollow) and food; S1 plays B168 (0 food) and collects 1 clay.
    legal_take(&mut game, 0, Space::Hollow);
    legal_play_occ(&mut game, 1, "B168");
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::GrainSeeds);
    legal_take(&mut game, 0, Space::DayLaborer);
    legal_take(&mut game, 1, Space::ClayPit);
    legal_take(&mut game, 2, Space::Fishing);
    legal_take(&mut game, 3, Space::TravelingPlayers);

    // R2: S0 buys Fireplace2, S1 gathers reed+clay, S0 plays C146.
    legal_buy(&mut game, 0, Improvement::Fireplace2);
    legal_take(&mut game, 1, Space::ReedBank);
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::GrainSeeds);

    let Transition::Paused(place_pending) = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C146".to_owned(),
            },
        })
        .expect("play C146")
    else {
        panic!("C146 must pause for pair placement");
    };
    assert_eq!(place_pending.player, 0);
    assert_eq!(
        c146_offer(&place_pending, place_pending.id).expect("c146_place_pairs view")["type"],
        "c146_place_pairs"
    );
    let done = game
        .resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
            pairs: vec![(Good::Wood, Good::Clay)],
        })
        .expect("place (Wood, Clay) pair on C146");
    assert_eq!(done, Transition::Completed);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    // Resolve remaining R2 placements directly on session.game (no CPU loop).
    legal_take(&mut session.game, 1, Space::ClayPit);
    legal_take(&mut session.game, 2, Space::Grove);
    legal_take(&mut session.game, 3, Space::Copse);

    // R3: S1 plays B145 (2nd occ, 1 food) and collects wood for WithConstructionPayment.
    legal_take(&mut session.game, 0, Space::Fishing);
    legal_play_occ(&mut session.game, 1, "B145");
    legal_take(&mut session.game, 2, Space::ClayPit);
    legal_take(&mut session.game, 3, Space::GrainSeeds);
    legal_take(&mut session.game, 0, Space::DayLaborer);
    legal_take(&mut session.game, 1, Space::Forest);
    legal_take(&mut session.game, 2, Space::TravelingPlayers);
    legal_take(&mut session.game, 3, Space::Hollow);

    // R4: Feed all four seats through R4 harvest.
    legal_take(&mut session.game, 0, Space::Fishing);
    legal_take(&mut session.game, 1, Space::DayLaborer);
    legal_take(&mut session.game, 2, Space::TravelingPlayers);
    legal_take(&mut session.game, 3, Space::ClayPit);
    legal_take(&mut session.game, 0, Space::GrainSeeds);
    legal_take(&mut session.game, 1, Space::Grove);
    legal_take(&mut session.game, 2, Space::Forest);
    legal_take(&mut session.game, 3, Space::ReedBank);

    assert_eq!(session.game.public.round, 5);
    assert!(session
        .game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment));

    if !harvesting {
        legal_take(&mut session.game, 0, Space::DayLaborer);
        assert_eq!(session.game.public.active_player, 1);
        assert!(!session.game.will_harvest_after_work());
        return session;
    }

    // R5: gather food and extra clay without spending HouseRedevelopment.
    legal_take(&mut session.game, 0, Space::DayLaborer);
    legal_take(&mut session.game, 1, Space::Fishing);
    legal_take(&mut session.game, 2, Space::TravelingPlayers);
    legal_take(&mut session.game, 3, Space::ClayPit);
    legal_take(&mut session.game, 0, Space::Forest);
    legal_take(&mut session.game, 1, Space::Hollow);
    legal_take(&mut session.game, 2, Space::Grove);
    legal_take(&mut session.game, 3, Space::ReedBank);

    // R6: S2 takes MeetingPlace so R7 runs S2 -> S3 -> S0 -> S1.
    legal_take(&mut session.game, 0, Space::ClayPit);
    legal_take(&mut session.game, 1, Space::Fishing);
    legal_take(&mut session.game, 2, Space::MeetingPlace);
    legal_take(&mut session.game, 3, Space::DayLaborer);
    legal_take(&mut session.game, 0, Space::GrainSeeds);
    legal_take(&mut session.game, 1, Space::Forest);
    legal_take(&mut session.game, 2, Space::TravelingPlayers);
    legal_take(&mut session.game, 3, Space::Grove);

    // R7: advance to seat 1 worker 2 (final placement before R7 harvest).
    legal_take(&mut session.game, 2, Space::Forest);
    legal_take(&mut session.game, 3, Space::DayLaborer);
    legal_take(&mut session.game, 0, Space::ClayPit);
    legal_take(&mut session.game, 1, Space::Grove);
    legal_take(&mut session.game, 2, Space::ReedBank);
    legal_take(&mut session.game, 3, Space::GrainSeeds);
    legal_take(&mut session.game, 0, Space::Fishing);

    assert_eq!(session.game.public.round, 7);
    assert_eq!(session.game.public.active_player, 1);
    assert_eq!(session.game.public.workers_placed[1], 1);
    assert!(session.game.will_harvest_after_work());
    session
}

#[test]
fn c146_lessons_requires_distinct_offered_pairs() {
    let game = c146_legal_three_player_two_improvements_ready();
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    session
        .play(&json!({
            "space": Space::Lessons,
            "detail": Detail::PlayOccupation { card_id: "C146".to_owned() }
        }))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c146_place_pairs");
    assert_eq!(offer["count"], 2);
    assert_eq!(offer["candidate_pairs"].as_array().unwrap().len(), 6);
    let id = offer["decision_id"].as_u64().unwrap();
    let pair = json!(["wood", "reed"]);
    for bad in [
        json!({"decision_id": id + 1, "pairs": [pair, ["clay", "stone"]]}),
        json!({"decision_id": id}),
        json!({"decision_id": id, "pairs": [pair]}),
        json!({"decision_id": id, "pairs": [pair, pair]}),
        json!({"decision_id": id, "pairs": [["reed", "wood"], pair]}),
        json!({"decision_id": id, "pairs": [["wood", "food"], ["clay", "stone"]]}),
    ] {
        assert!(session.resolve_decision(&bad).is_err(), "must reject {bad}");
        assert_eq!(session.view()["decision"], offer);
        assert!(stored_pairs(&session.game).is_empty());
    }
    let save = session.export_save().unwrap();
    session.import_save(&save).unwrap();
    assert_eq!(session.view()["decision"], offer);
    session
        .resolve_decision(&json!({"decision_id":id,"pairs":[pair,["clay","stone"]]}))
        .unwrap();
    assert_eq!(
        stored_pairs(&session.game),
        vec![(Good::Wood, Good::Reed), (Good::Clay, Good::Stone)]
    );
    assert_session_replay(&mut session);
}

#[test]
fn c146_cpu_renovation_waits_for_owner_before_resuming() {
    for harvesting in [false, true] {
        let mut base = c146_legal_four_player_b168_renovation_session(harvesting);
        // Save/load before the CPU renovation passes on both non-harvest and harvest positions.
        let pre_save = base.export_save().unwrap();
        base.import_save(&pre_save).unwrap();
        let expected_s1_works = if harvesting { 14 } else { 9 };

        for wrapped in [false, true] {
            let mut session = base.clone();
            let base_renovate = Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            };
            let detail = if wrapped {
                Detail::WithConstructionPayment {
                    detail: Box::new(base_renovate),
                    payment: ConstructionPayment::Renovation,
                }
            } else {
                base_renovate
            };
            let s1_before = session.game.public.players[1].supply.clone();
            assert_eq!(session.game.public.players[1].house, House::Wood);
            assert!(session.try_cpu_candidate(&Action {
                space: Space::HouseRedevelopment,
                detail,
            }));
            let offer = session.view()["decision"].clone();
            assert_eq!(offer["type"], "c146_claim_pair");
            assert_eq!(offer["player"], 0);
            assert_eq!(offer["available_pairs"], json!([["wood", "clay"]]));
            let id = offer["decision_id"].as_u64().unwrap();
            if harvesting {
                assert!(
                    session.export_save().is_err(),
                    "PendingHarvest::PostWorkSequence intentionally blocks mid-stage save"
                );
                if let Some(PendingHarvest::PostWorkSequence { game: staged, .. }) =
                    &session.pending
                {
                    assert_eq!(staged.public.workers_placed[1], 2);
                    assert_eq!(staged.public.players[1].house, House::Clay);
                } else {
                    panic!("expected PendingHarvest::PostWorkSequence");
                }
            } else {
                assert_eq!(session.game.public.workers_placed[1], 1);
                assert_eq!(session.game.public.players[1].house, House::Clay);
                let paused_save = session.export_save().unwrap();
                session.import_save(&paused_save).unwrap();
                assert_eq!(session.view()["decision"], offer);
            }
            for bad in [
                json!({"decision_id":id + 1,"pair":null}),
                json!({"decision_id":id,"pair":["wood","stone"]}),
                json!({"decision_id":id}),
                json!({"decision_id":id,"cancel":true}),
            ] {
                assert!(session.resolve_decision(&bad).is_err());
                assert_eq!(session.view()["decision"], offer);
            }
            for claim in [false, true] {
                let mut trial = session.clone();
                let pair = claim.then(|| json!(["wood", "clay"]));
                let wood0 = trial.game.public.players[0].supply.wood;
                let answer = json!({"decision_id":id,"pair":pair});
                trial.resolve_decision(&answer).unwrap();
                assert_ne!(trial.view()["decision"], offer);
                assert!(trial.resolve_decision(&answer).is_err());
                if harvesting {
                    assert!(trial.pending.is_some());
                    let harvest_view = trial.view();
                    assert_eq!(harvest_view["harvest"]["phase"], "feeding");
                    trial
                        .harvest(&json!({
                            "feeding": {
                                "priorities": [
                                    "stored_food", "joinery", "pottery", "basketry",
                                    "vegetables", "grain", "sheep", "boar", "cattle"
                                ],
                                "preserve_pairs_first": true
                            }
                        }))
                        .unwrap();
                    if trial.view()["harvest"]["phase"] == "breeding" {
                        trial
                            .harvest(&json!({
                                "breeding": { "births": [], "before_birth": null }
                            }))
                            .unwrap();
                    }
                    assert!(trial.pending.is_none());
                    assert_eq!(trial.game.public.round, 8);
                    assert_eq!(
                        trial.game.public.players[1].supply.food,
                        s1_before.food + 2 - 4
                    );
                } else {
                    assert_eq!(trial.game.public.active_player, 0);
                    assert_eq!(trial.game.public.workers_placed[1], 1);
                    assert_eq!(trial.game.public.players[1].supply.food, s1_before.food + 2);
                }
                assert_eq!(trial.game.public.players[1].house, House::Clay);
                assert_eq!(trial.game.public.players[1].supply.clay, s1_before.clay - 2);
                assert_eq!(
                    trial.game.public.players[1].supply.reed,
                    s1_before.reed - u32::from(!wrapped)
                );
                assert_eq!(
                    trial.game.public.players[1].supply.wood,
                    s1_before.wood - u32::from(wrapped)
                );
                assert_eq!(stored_pairs(&trial.game).is_empty(), claim);
                assert_eq!(
                    trial.game.public.players[0].supply.wood,
                    wood0 + u32::from(claim)
                );
                let s1_work_events = trial
                    .game
                    .log
                    .events
                    .iter()
                    .filter(|event| event.kind == "work" && event.player == Some(1))
                    .count();
                assert_eq!(s1_work_events, expected_s1_works);
                let order_idx = trial
                    .game
                    .log
                    .events
                    .iter()
                    .position(|event| {
                        event.kind == "pending_resolution"
                            && matches!(
                                serde_json::from_value::<crate::engine::RecordedAction>(
                                    event.payload.clone()
                                ),
                                Ok(crate::engine::RecordedAction::PendingResolution {
                                    player: 1,
                                    resolution: PendingResolution::ChooseTriggerOrder { .. },
                                    ..
                                })
                            )
                    })
                    .expect("B168 ChooseTriggerOrder must be logged as prefix pause");
                let claim_idx = trial
                    .game
                    .log
                    .events
                    .iter()
                    .position(|event| {
                        event.kind == "pending_resolution"
                            && matches!(
                                serde_json::from_value::<crate::engine::RecordedAction>(
                                    event.payload.clone()
                                ),
                                Ok(crate::engine::RecordedAction::PendingResolution {
                                    player: 0,
                                    resolution: PendingResolution::ClaimPlacedResourcePair { .. },
                                    ..
                                })
                            )
                    })
                    .expect("C146 ClaimPlacedResourcePair must be logged");
                assert!(
                    order_idx < claim_idx,
                    "B168 ChooseTriggerOrder must precede C146 ClaimPlacedResourcePair"
                );
                assert_session_replay(&mut trial);
            }
        }
    }
}

#[test]
fn c146_web_b109_c146_a168_legal_flow() {
    for (b109_accept, a168_accept) in [(false, true), (true, true), (true, false)] {
        let game = c146_legal_four_player_lessons_ready(true);
        let before = game.public.players[0].supply.clone();
        let workers_before = game.public.workers_placed[0];
        let mut session = Session::new(game.config.clone()).unwrap();
        session.game = game;

        session
            .play(&json!({
                "space": Space::Lessons,
                "detail": Detail::PlayOccupation { card_id: "C146".to_owned() }
            }))
            .unwrap();
        let b109_offer = session.view()["decision"].clone();
        assert_eq!(b109_offer["type"], "after_worker_optional");
        assert_eq!(b109_offer["source_card"], "B109");
        session
            .resolve_decision(&json!({
                "decision_id": b109_offer["decision_id"],
                "confirmed": b109_accept
            }))
            .unwrap();

        let c146_offer = session.view()["decision"].clone();
        assert_eq!(c146_offer["type"], "c146_place_pairs");
        assert_eq!(c146_offer["count"], 1);
        session
            .resolve_decision(&json!({
                "decision_id": c146_offer["decision_id"],
                "pairs": [["wood", "stone"]]
            }))
            .unwrap();

        let a168_offer = session.view()["decision"].clone();
        assert_eq!(a168_offer["type"], "a168_animal_purchase");
        assert_eq!(a168_offer["source_card"], "A168");
        let sheep_index = a168_offer["options"]
            .as_array()
            .unwrap()
            .iter()
            .position(|opt| opt["animal"] == "sheep" && opt["cost"] == 0)
            .expect("sheep at 0 food must be offered");
        // Verify immediate post-A168 state before Session::resolve_decision
        // advances CPU seats through the end of Round 4 harvest.
        let mut immediate = session.game.clone();
        let immediate_payload = if a168_accept {
            a168_offer["options"][sheep_index].clone()
        } else {
            json!({"confirmed": false})
        };
        assert_eq!(
            immediate
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: immediate_payload,
                })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(immediate.public.workers_placed[0], workers_before + 1);
        assert_eq!(stored_pairs(&immediate), vec![(Good::Wood, Good::Stone)]);
        let immediate_owner = &immediate.public.players[0];
        assert_eq!(
            immediate_owner.supply.wood,
            before.wood - u32::from(b109_accept)
        );
        assert_eq!(
            immediate_owner.supply.food,
            before.food - 1 + 2 * u32::from(b109_accept)
        );
        assert_eq!(
            immediate_owner.pet,
            a168_accept.then_some(crate::model::Animal::Sheep)
        );

        let option = a168_accept
            .then_some(json!(sheep_index))
            .unwrap_or(Value::Null);
        session
            .resolve_decision(&json!({
                "decision_id": a168_offer["decision_id"],
                "option": option
            }))
            .unwrap();

        assert!(session.view()["decision"].is_null());
        if session.pending.is_some() {
            assert_eq!(session.view()["harvest"]["phase"], "feeding");
            session
                .harvest(&json!({
                    "feeding": {
                        "priorities": [
                            "stored_food", "joinery", "pottery", "basketry",
                            "vegetables", "grain", "sheep", "boar", "cattle"
                        ],
                        "preserve_pairs_first": true
                    }
                }))
                .unwrap();
            if session.view()["harvest"]["phase"] == "breeding" {
                session
                    .harvest(&json!({
                        "breeding": { "births": [], "before_birth": null }
                    }))
                    .unwrap();
            }
        }
        assert!(session.pending.is_none());
        assert_eq!(session.game.public.round, 5);
        assert_eq!(stored_pairs(&session.game), vec![(Good::Wood, Good::Stone)]);
        assert_session_replay(&mut session);
    }
}

#[test]
fn c146_web_final_worker_last_pair_then_cpu_c153() {
    let mut set = card_set_for_game(4, true);
    assert!(set.definition("C153").is_none(), "ordinary deal hold");
    set.definitions
        .push(crate::cards::card_definition("C153").expect("C153 definition"));
    let mut hands: Vec<Vec<String>> = vec![
        vec!["C146".to_owned()],
        vec!["B168".to_owned()],
        vec!["C153".to_owned()],
        vec![],
    ];
    let reserved: std::collections::BTreeSet<&str> = ["C146", "B168", "C153"].into_iter().collect();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(card.id.as_str()))
            .map(|card| card.id.clone())
            .collect();
        deck.sort();
        let mut deck = deck.into_iter();
        for hand in &mut hands {
            let count = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(deck.by_ref().take(7 - count));
        }
    }
    let seed = (1..512u64)
        .find(|&candidate| {
            Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 4,
                    seed: candidate,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .is_ok_and(|g| {
                g.public.revealed[0] == RoundCard::MajorImprovement
                    && g.hidden_round_deck.iter().rev().nth(3)
                        == Some(&RoundCard::HouseRedevelopment)
            })
        })
        .expect("a natural 4p seed reveals MajorImprovement in R1 and HouseRedevelopment in R5");
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("legal 4p game with C153 seated for CPU seat 2");

    // R1: S0 collects 2 clay + food; S1 plays B168 + 1 clay; S2 collects 3 wood + food.
    legal_take(&mut game, 0, Space::Hollow);
    legal_play_occ(&mut game, 1, "B168");
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::GrainSeeds);
    legal_take(&mut game, 0, Space::DayLaborer);
    legal_take(&mut game, 1, Space::ClayPit);
    legal_take(&mut game, 2, Space::Fishing);
    legal_take(&mut game, 3, Space::TravelingPlayers);

    // R2: S0 buys Fireplace2; S1 gathers reed + clay; S2 plays C153 (0 food) + gathers wood.
    legal_buy(&mut game, 0, Improvement::Fireplace2);
    legal_take(&mut game, 1, Space::ReedBank);
    legal_play_occ(&mut game, 2, "C153");
    legal_take(&mut game, 3, Space::GrainSeeds);
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Hollow);
    legal_take(&mut game, 2, Space::Grove);
    legal_take(&mut game, 3, Space::Copse);

    // R3: S0 plays C146 (1 improvement -> 1 placed pair).
    let Transition::Paused(place_pending) = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C146".to_owned(),
            },
        })
        .expect("play C146")
    else {
        panic!("C146 must pause for pair placement");
    };
    assert_eq!(place_pending.player, 0);
    let done = game
        .resolve_pending_and_resume(PendingResolution::PlaceResourcePairsOnCard {
            pairs: vec![(Good::Wood, Good::Clay)],
        })
        .expect("place (Wood, Clay) pair on C146");
    assert_eq!(done, Transition::Completed);
    legal_take(&mut game, 1, Space::DayLaborer);
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::GrainSeeds);
    legal_take(&mut game, 0, Space::Fishing);
    legal_take(&mut game, 1, Space::ClayPit);
    legal_take(&mut game, 2, Space::TravelingPlayers);
    legal_take(&mut game, 3, Space::Hollow);

    // R4: feed all four seats through harvest.
    legal_take(&mut game, 0, Space::Fishing);
    legal_take(&mut game, 1, Space::DayLaborer);
    legal_take(&mut game, 2, Space::TravelingPlayers);
    legal_take(&mut game, 3, Space::ClayPit);
    legal_take(&mut game, 0, Space::GrainSeeds);
    legal_take(&mut game, 1, Space::Grove);
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::ReedBank);

    // R5: keep HouseRedevelopment open.
    legal_take(&mut game, 0, Space::DayLaborer);
    legal_take(&mut game, 1, Space::Fishing);
    legal_take(&mut game, 2, Space::TravelingPlayers);
    legal_take(&mut game, 3, Space::ClayPit);
    legal_take(&mut game, 0, Space::Forest);
    legal_take(&mut game, 1, Space::Hollow);
    legal_take(&mut game, 2, Space::Grove);
    legal_take(&mut game, 3, Space::ReedBank);

    // R6: S2 takes MeetingPlace so R7 order is S2 -> S3 -> S0 -> S1.
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Fishing);
    legal_take(&mut game, 2, Space::MeetingPlace);
    legal_take(&mut game, 3, Space::DayLaborer);
    legal_take(&mut game, 0, Space::GrainSeeds);
    legal_take(&mut game, 1, Space::Forest);
    legal_take(&mut game, 2, Space::TravelingPlayers);
    legal_take(&mut game, 3, Space::Grove);

    // R7: advance to seat 1 worker 2 (final placement before harvest).
    legal_take(&mut game, 2, Space::Forest);
    legal_take(&mut game, 3, Space::DayLaborer);
    legal_take(&mut game, 0, Space::ClayPit);
    legal_take(&mut game, 1, Space::Grove);
    legal_take(&mut game, 2, Space::ReedBank);
    legal_take(&mut game, 3, Space::GrainSeeds);
    legal_take(&mut game, 0, Space::Fishing);

    assert_eq!(game.public.round, 7);
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.workers_placed[1], 1);
    assert!(game.will_harvest_after_work());
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C153"));
    assert!(game.public.players[2]
        .played_cards
        .iter()
        .any(|id| id == "C153"));
    assert!(game.public.players[2].supply.wood >= 2);

    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    let s1_before = session.game.public.players[1].supply.clone();
    let s2_before = session.game.public.players[2].supply.clone();
    let wood0_before = session.game.public.players[0].supply.wood;

    assert!(session.try_cpu_candidate(&Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }));
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c146_claim_pair");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["available_pairs"], json!([["wood", "clay"]]));
    let id = offer["decision_id"].as_u64().unwrap();

    for claim in [false, true] {
        let mut trial = session.clone();
        let pair = claim.then(|| json!(["wood", "clay"]));
        // Accepting the last C146 pair makes human_renovation_owner_choice_available
        // flip to false before resolve_post_work_sequence drains CPU seat 2's C153.
        trial
            .resolve_decision(&json!({"decision_id": id, "pair": pair}))
            .expect("human C146 choice followed by CPU C153 decline must succeed");
        assert_eq!(trial.view()["harvest"]["phase"], "feeding");
        let preview = {
            let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                panic!("manual feeding must follow C146 and CPU C153");
            };
            work.final_work_projection(&trial.game)
                .expect("final_work_projection must replay CPU C153 decline")
        };
        assert_eq!(preview.public.players[1].house, House::Clay);
        assert_eq!(preview.public.players[1].supply.food, s1_before.food + 2);
        assert_eq!(
            preview.public.players[0].supply.wood,
            wood0_before + u32::from(claim)
        );
        assert_eq!(stored_pairs(&preview).is_empty(), claim);
        assert_eq!(preview.public.players[2].supply.wood, s2_before.wood);
        assert_eq!(preview.public.players[2].supply.grain, s2_before.grain);
        assert_eq!(preview.public.players[2].supply.food, s2_before.food);
        assert_eq!(preview.public.players[2].bonus_points, 0);
        trial
            .harvest(&json!({
                "feeding": {
                    "priorities": [
                        "stored_food", "joinery", "pottery", "basketry",
                        "vegetables", "grain", "sheep", "boar", "cattle"
                    ],
                    "preserve_pairs_first": true
                }
            }))
            .unwrap();
        if trial.view()["harvest"]["phase"] == "breeding" {
            trial
                .harvest(&json!({"breeding": {"births": [], "before_birth": null}}))
                .unwrap();
        }
        assert!(trial.pending.is_none());
        assert_eq!(trial.game.public.round, 8);
        assert_eq!(trial.game.public.players[1].house, House::Clay);
        assert_eq!(
            trial.game.public.players[1].supply.food,
            s1_before.food + 2 - 4
        );
        assert_eq!(
            trial.game.public.players[0].supply.wood,
            wood0_before + u32::from(claim)
        );
        assert_eq!(stored_pairs(&trial.game).is_empty(), claim);

        let order: Vec<(usize, &str)> = trial
            .game
            .log
            .events
            .iter()
            .filter_map(|event| {
                if event.kind != "pending_resolution" {
                    return None;
                }
                match serde_json::from_value::<crate::engine::RecordedAction>(event.payload.clone())
                    .ok()?
                {
                    crate::engine::RecordedAction::PendingResolution {
                        player, resolution, ..
                    } => match resolution {
                        PendingResolution::ChooseTriggerOrder { .. } if player == 1 => {
                            Some((player, "B168"))
                        }
                        PendingResolution::ClaimPlacedResourcePair { .. } if player == 0 => {
                            Some((player, "C146"))
                        }
                        PendingResolution::Custom { payload }
                            if player == 2 && payload["confirmed"] == false =>
                        {
                            Some((player, "C153"))
                        }
                        _ => None,
                    },
                    _ => None,
                }
            })
            .collect();
        assert!(
            order
                .windows(3)
                .any(|w| w == [(1, "B168"), (0, "C146"), (2, "C153")]),
            "unexpected decision order: {order:?}"
        );
        assert_session_replay(&mut trial);
    }
}
