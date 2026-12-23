//! Band D card scenario tests (5 cards: D005, D009, D038, D070, D109).

use super::harness::Scenario;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_d_cards, verified_exchange_cards, CardKind,
};
use agricola_re_ai::engine::{Action, Detail, Plant, PurchaseMode};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, Improvement, RoundCard, Space, Tile,
};

fn band_d_minor_scenario(id: &str) -> Scenario {
    let definition = verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == id)
        .expect("scenario card must be registered in band D");
    Scenario::with_extra_cards(2, vec![definition])
}

// ---------------------------------------------------------------------------
// D005 畑の粘土 (Field Clay): cost 1 food; gain 1 clay per sown field; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d005_pays_one_food_and_gains_clay_per_cultivated_field() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, Some((Crop::Vegetable, 1)))
        .set_field(0, 4, None) // empty field must NOT count
        .give_hand_card(0, "D005");

    s.play_minor("D005").expect("D005 should play");
    assert_eq!(s.good(0, Good::Clay), 2);
    assert_eq!(s.good(0, Good::Food), 0);
    // This issue leaves the separately tracked pass-left behavior unchanged.
    assert!(s.player(0).played_cards.iter().any(|id| id == "D005"));
}

#[test]
fn d005_rejects_play_with_only_empty_or_opponent_fields() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_field(0, 2, None)
        .set_field(1, 2, Some((Crop::Grain, 2)))
        .give_hand_card(0, "D005");

    assert!(s.play_minor("D005").is_err());
    assert_eq!(s.good(0, Good::Food), 1);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert!(s.hand(0).iter().any(|id| id == "D005"));
    assert!(!s.player(0).played_cards.iter().any(|id| id == "D005"));
}

#[test]
fn d005_is_not_offered_until_the_owner_sows_a_field_and_replays_normally() {
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["D005".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut definitions = set
            .definitions
            .iter()
            .filter(|d| d.kind == kind && d.id != "D005");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(definitions.by_ref().take(count).map(|d| d.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 42,
            players: 2,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let play = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D005".into(),
        },
    };
    let before = game.save_json().unwrap();
    assert!(game.public.players[0].supply.food >= 1);
    assert!(!game
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|id| id == "D005"));
    assert!(game.apply(play.clone()).is_err());
    assert_eq!(game.save_json().unwrap(), before);

    let mut field = None;
    let mut sown = false;
    for _ in 0..32 {
        let available = game.available_spaces();
        let owner = game.public.active_player == 0;
        if owner && sown && available.contains(&Space::MeetingPlace) {
            assert!(game
                .detail_hints(Space::MeetingPlace)
                .minors
                .iter()
                .any(|id| id == "D005"));
            let prior = game.public.players[0].supply.clone();
            game.apply(play).unwrap();
            let p = &game.public.players[0];
            assert_eq!(p.supply.clay, prior.clay + 1);
            assert_eq!(p.supply.food, prior.food - 1);
            let saved = game.save_json().unwrap();
            assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
            return;
        }
        let basic = |space| Action {
            space,
            detail: Detail::None,
        };
        let action = if owner && field.is_none() && available.contains(&Space::Farmland) {
            let cell = game.detail_hints(Space::Farmland).plow_cells[0];
            field = Some(cell);
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell },
            }
        } else if owner
            && field.is_some()
            && game.public.players[0].supply.grain == 0
            && !sown
            && available.contains(&Space::GrainSeeds)
        {
            basic(Space::GrainSeeds)
        } else if let Some(cell) = field.filter(|_| {
            owner
                && !sown
                && game.public.players[0].supply.grain > 0
                && available.contains(&Space::GrainUtilization)
        }) {
            sown = true;
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            }
        } else {
            basic(
                [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::Forest,
                    Space::ReedBank,
                    Space::ClayPit,
                ]
                .into_iter()
                .find(|space| available.contains(space))
                .unwrap(),
            )
        };
        game.apply(action).unwrap();
    }
    panic!("did not reach the first payable D005 with a cultivated field");
}

// ---------------------------------------------------------------------------
// D009 獲物の交換 (Game Trade): cost 2 sheep -> gain 1 boar + 1 cattle; pass left.
// ---------------------------------------------------------------------------

#[test]
fn d009_normal_exchange_and_pass_left() {
    let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
    s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), 3)
        .set_stable(0, 4)
        .set_stable(0, 6)
        .give_hand_card(0, "D009");

    s.play_minor("D009").expect("D009 should exchange 2 sheep");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).animal_count(Animal::Boar), 1);
    assert_eq!(s.player(0).animal_count(Animal::Cattle), 1);
    assert!(s.hand(1).iter().any(|id| id == "D009"));
}

#[test]
fn d009_rejected_with_zero_or_one_sheep() {
    for sheep in [0u32, 1u32] {
        let mut s = Scenario::with_extra_cards(2, verified_exchange_cards());
        if sheep > 0 {
            s.add_pasture(0, 0, vec![2, 3], Some(Animal::Sheep), sheep);
        }
        s.set_stable(0, 4)
            .set_stable(0, 6)
            .give_hand_card(0, "D009");
        let err = s.play_minor("D009");
        assert!(err.is_err(), "D009 must be rejected with {sheep} sheep");
    }
}

// ---------------------------------------------------------------------------
// D109 種まきの達人 (Sowing Master): on_play +1 wood; after sow spaces +2 food.
// ---------------------------------------------------------------------------

#[test]
fn d109_on_play_wood() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0).give_hand_card(0, "D109");
    s.play_occupation("D109").expect("D109 plays free");
    assert_eq!(s.good(0, Good::Wood), 1);
}

#[test]
fn d109_sow_spaces_gain_food_and_non_sow_does_not() {
    // GrainUtilization (sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::GrainUtilization)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, None);
        s.must_apply(
            Space::GrainUtilization,
            Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // Cultivation (plow/sow action space) -> +2 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::Cultivation)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(
            Space::Cultivation,
            Detail::Cultivate {
                plow: Some(2),
                plantings: vec![],
            },
        );
        assert_eq!(s.good(0, Good::Food), 2);
    }
    // GrainSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::GrainSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // VegetableSeeds (take-only, no sow action; PR #1057) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "D109")
            .set_good(0, Good::Food, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
    // Non-sow space (Forest) -> 0 food
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "D109").set_good(0, Good::Food, 0);
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
    }
}

// ---------------------------------------------------------------------------
// D038 搾乳台 (Milking Stool): requires 2 occupations; harvest food & scoring
// ---------------------------------------------------------------------------

#[test]
fn d038_milking_stool_requires_two_occupations_and_scores_cattle() {
    // 0 occupations -> illegal.
    {
        let mut s = band_d_minor_scenario("D038");
        s.give_hand_card(0, "D038").set_good(0, Good::Wood, 1);
        assert!(s.play_minor("D038").is_err());
    }
    // 1 occupation -> still illegal.
    {
        let mut s = band_d_minor_scenario("D038");
        s.add_played_occupations(0, 1, &[])
            .give_hand_card(0, "D038")
            .set_good(0, Good::Wood, 1);
        assert!(s.play_minor("D038").is_err());
    }
    // 2 occupations -> legal, pays 1 wood, and grants +2 bonus points for 5 cattle.
    let mut base = band_d_minor_scenario("D038");
    base.add_played_occupations(0, 2, &[]).add_pasture(
        0,
        1,
        vec![5, 6, 7],
        Some(Animal::Cattle),
        5,
    );
    let base_total = base.score(0).total;

    let mut with_d038 = band_d_minor_scenario("D038");
    with_d038
        .add_played_occupations(0, 2, &[])
        .give_hand_card(0, "D038")
        .set_good(0, Good::Wood, 1)
        .add_pasture(0, 1, vec![5, 6, 7], Some(Animal::Cattle), 5);
    with_d038
        .play_minor("D038")
        .expect("D038 legal with 2 occupations");
    assert_eq!(with_d038.good(0, Good::Wood), 0);
    assert_eq!(with_d038.score(0).total, base_total + 2);
}

#[test]
fn d038_milking_stool_harvest_cattle_thresholds_in_real_engine() {
    for (cattle, expected_bonus_food) in [(0u32, 0u32), (1, 1), (3, 2), (5, 3)] {
        let mut s = band_d_minor_scenario("D038");
        s.set_round(4)
            .place_played_card(0, "D038")
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        if cattle > 0 {
            s.add_pasture(0, 1, vec![5, 6, 7], Some(Animal::Cattle), cattle);
        }
        // Place P0 on non-food spaces so only D038 affects P0's food during round 4.
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1 -> triggers round 4 harvest
                                                       // 10 starting food - 4 feeding (2 family members) + D038 field-phase bonus.
        assert_eq!(
            s.good(0, Good::Food),
            6 + expected_bonus_food,
            "real engine harvest food mismatch for {cattle} cattle"
        );
    }
}
// ---------------------------------------------------------------------------
// D070 わら肥料 (Straw Manure): prereq 2 fields; before harvest field phase
// begins, optionally pay 1 grain from supply to place 1 vegetable on up to 2
// fields with vegetables (at most 1 per field; 1 field or decline allowed).
// ---------------------------------------------------------------------------

#[test]
fn d070_play_requires_two_fields() {
    let mut s_one = band_d_minor_scenario("D070");
    s_one.set_field(0, 2, None).give_hand_card(0, "D070");
    assert!(
        s_one.play_minor("D070").is_err(),
        "D070 must require at least 2 fields"
    );

    let mut s_two = band_d_minor_scenario("D070");
    s_two
        .set_field(0, 2, Some((Crop::Vegetable, 1)))
        .set_field(0, 3, None)
        .give_hand_card(0, "D070");
    s_two
        .play_minor("D070")
        .expect("D070 must play with 2 fields");
    assert!(s_two.player(0).played_cards.iter().any(|id| id == "D070"));
}

#[test]
fn d070_adds_only_to_selected_fields_before_harvest_or_declines() {
    for (fields, grain, remaining) in [
        (vec![], 1, [0, 0]),
        (vec![2], 0, [1, 0]),
        (vec![3], 0, [0, 1]),
        (vec![3, 2], 0, [1, 1]),
    ] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "D070")
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, 1)
            .set_field(0, 2, Some((Crop::Vegetable, 1)))
            .set_field(0, 3, Some((Crop::Vegetable, 1)));
        s.finish_round_with_feeding(vec![
            FeedingPlan {
                d070_fields: fields,
                ..Default::default()
            },
            FeedingPlan::default(),
        ]);
        assert_eq!(s.good(0, Good::Grain), grain);
        assert_eq!(s.good(0, Good::Vegetable), 2);
        for (cell, amount) in [2, 3].into_iter().zip(remaining) {
            assert_eq!(
                s.player(0).farm[cell].tile,
                Tile::Field {
                    crop: (amount != 0).then_some(Crop::Vegetable),
                    remaining: amount,
                }
            );
        }
    }
}

#[test]
fn d070_rejects_invalid_selection_or_unavailable_payment_atomically() {
    for (owns, grain, targets) in [
        (false, 1, vec![2]),   // holding no played grant
        (true, 0, vec![2]),    // cannot pay with the upcoming grain harvest
        (true, 1, vec![2, 3]), // grain on the second target
        (true, 1, vec![4]),    // fallow
        (true, 1, vec![2, 2]),
        (true, 1, vec![2, 3, 4]),
        (true, 1, vec![99]),
    ] {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .set_good(0, Good::Food, 4)
            .set_good(0, Good::Grain, grain)
            .set_field(0, 2, Some((Crop::Vegetable, 1)))
            .set_field(0, 3, Some((Crop::Grain, 2)))
            .set_field(0, 4, None);
        if owns {
            s.place_played_card(0, "D070");
        }
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::Fishing, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        let last = Action {
            space: Space::ClayPit,
            detail: Detail::None,
        };
        s.game.preview_harvest(&last, None).unwrap();
        let before = s.game.save_json().unwrap();
        let plans = vec![
            FeedingPlan {
                d070_fields: targets,
                ..Default::default()
            },
            FeedingPlan::default(),
        ];
        assert!(s.game.preview_harvest(&last, Some(&plans)).is_err());
        assert!(s
            .apply_with_feeding(last.space, last.detail, plans)
            .is_err());
        assert_eq!(s.game.save_json().unwrap(), before);
    }
}

#[test]
fn d070_real_play_preview_save_and_replay_agree() {
    let cards = card_set_for_game(2, true);
    assert!(cards.definition("D070").is_some());
    let config = Config {
        players: 2,
        seed: 7070,
        additional_action_space_enabled: false,
    };
    // Deal two legal 7+7 hands with D070 in the starting player's minor slot.
    let mut hands = Game::with_cards(config.clone(), cards.clone())
        .unwrap()
        .cards
        .hands;
    if !hands[0].iter().any(|id| id == "D070") {
        let slot = hands[0]
            .iter()
            .position(|id| cards.definition(id).unwrap().kind == CardKind::MinorImprovement)
            .unwrap();
        let displaced = std::mem::replace(&mut hands[0][slot], "D070".into());
        if let Some(other) = hands[1].iter().position(|id| id == "D070") {
            hands[1][other] = displaced;
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let mut s = Scenario { game };
    // No direct changes to the board, supplies, round order, or log.
    for round in 1..=11 {
        assert_eq!(s.game.public.round, round);
        assert_eq!(s.game.public.active_player, 0);
        match round {
            1 | 2 => s.must_apply(
                Space::Farmland,
                Detail::Plow {
                    cell: usize::from(round) + 1,
                },
            ),
            3 => s.must_apply(
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D070".into(),
                },
            ),
            9 | 10 => s.must_apply(Space::VegetableSeeds, Detail::None),
            _ => s.must_apply(Space::GrainSeeds, Detail::None),
        };
        s.must_apply(Space::Fishing, Detail::None);
        if round == 10 {
            s.must_apply(
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: [2, 3]
                        .into_iter()
                        .map(|cell| Plant {
                            cell,
                            crop: Crop::Vegetable,
                            extra: false,
                        })
                        .collect(),
                    bake: 0,
                },
            );
        } else {
            s.must_apply(Space::DayLaborer, Detail::None);
        }
        if round < 11 {
            s.must_apply(Space::Forest, Detail::None);
        }
    }
    assert!(s.player(0).played_cards.iter().any(|id| id == "D070"));
    let before = s.game.save_json().unwrap();
    assert!(
        !before.contains("d070_fields"),
        "declines must keep the v5 encoding"
    );
    let grain = s.good(0, Good::Grain);
    let plans = vec![
        FeedingPlan {
            d070_fields: vec![2, 3],
            ..Default::default()
        },
        FeedingPlan::default(),
    ];
    let last = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    let preview = s.game.preview_harvest(&last, Some(&plans)).unwrap();
    assert_eq!(s.game.save_json().unwrap(), before);
    s.apply_with_feeding(last.space, last.detail, plans)
        .unwrap();
    assert_eq!(s.game.public.round, 12);
    assert_eq!(s.good(0, Good::Grain), grain - 1);
    assert_eq!(s.good(0, Good::Vegetable), 2);
    assert_eq!(preview.players[0].supply, s.player(0).supply);
    assert_eq!(preview.players[0].farm, s.player(0).farm);
    for cell in [2, 3] {
        assert_eq!(
            s.player(0).farm[cell].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );
    }
    let saved = s.game.save_json().unwrap();
    assert!(saved.contains("d070_fields"));
    let loaded = Game::load_json(&saved).unwrap();
    let replayed = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(0),
        &s.game.log.events,
    )
    .unwrap();
    for restored in [loaded, replayed] {
        assert_eq!(restored.state_hash(), s.game.state_hash());
        assert_eq!(restored.integrity_hash(), s.game.integrity_hash());
        assert_eq!(restored.public, s.game.public);
    }
}

#[test]
fn d070_second_seat_failure_restores_first_seat_and_harvest_window() {
    use agricola_re_ai::harvest_window_and_adjacency::{
        HarvestDecisionChoice, HarvestDecisionOffer, HarvestSubStage, QueuedHarvestOffer,
    };
    use agricola_re_ai::pending::{Continuation, PendingResolution, Transition};

    let mut s = Scenario::new(2);
    s.set_round(4).place_played_card(0, "D070");
    for seat in 0..2 {
        s.set_good(seat, Good::Grain, 1)
            .set_good(seat, Good::Food, 4)
            .set_field(seat, 2, Some((Crop::Vegetable, 1)));
    }
    s.must_apply(Space::Forest, Detail::None)
        .must_apply(Space::Fishing, Detail::None)
        .must_apply(Space::DayLaborer, Detail::None);
    let plans = vec![
        FeedingPlan {
            d070_fields: vec![2],
            ..Default::default()
        };
        2
    ];
    // Only seat zero owns the card. The attempted payment by seat one
    // rejects the whole last placement, not just the second payment.
    let before = s.game.save_json().unwrap();
    let err = s
        .apply_with_feeding(Space::ClayPit, Detail::None, plans.clone())
        .unwrap_err();
    assert!(err.contains("requires a played D070"));
    assert_eq!(s.game.save_json().unwrap(), before);

    // A bad second plan normally fails before the pause. Use a synthetic
    // continuation fixture to exercise the resume transaction independently.
    s.game.enqueue_harvest_offer(QueuedHarvestOffer {
        offer: HarvestDecisionOffer {
            offer_id: "optional-before-field".into(),
            card_id: "fixture".into(),
            player: 0,
            stage: HarvestSubStage::FieldPhase,
            discard_down_to: vec![],
            follow_up: None,
            optional: true,
        },
        follow_up_choices: vec![],
    });
    let transition = s
        .game
        .apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let pending = s.game.pending.as_mut().unwrap();
    let Continuation::HarvestWindow(cont) = &mut pending.continuation else {
        panic!("expected a field-phase harvest window");
    };
    cont.feeding = plans;
    let paused = s.game.save_json().unwrap();
    let err = s
        .game
        .resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Decline,
            chosen_follow_up: None,
            sites: vec![],
        })
        .unwrap_err();
    assert!(err.contains("requires a played D070"), "{err}");
    assert_eq!(s.game.save_json().unwrap(), paused);
}

// ---------------------------------------------------------------------------
// D127 稼ぎ頭 (Hardworking Man): 3+ players occupation. Personal action space
// only the owner can use. Usable only when every other player has strictly
// more rooms than the owner. Grants Day Laborer (+2 food, without triggering
// Space::DayLaborer combos), Build Room, and Major Improvement (major only).
// ---------------------------------------------------------------------------

#[test]
fn d127_condition_met_take_all_three() {
    let mut s = Scenario::new(3);
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 3)
        .set_good(0, Good::Food, 0)
        .set_good(0, Good::Wood, 5)
        .set_good(0, Good::Reed, 2)
        .set_good(0, Good::Clay, 2)
        .give_hand_card(0, "D127");
    s.play_occupation("D127").expect("D127 plays");
    // P1 and P2 take filler actions so turn returns to P0.
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);

    assert!(
        s.game.legal_spaces().contains(&Space::HardworkingMan),
        "D127 personal space should be legal when all other players have strictly more rooms"
    );

    s.must_apply(
        Space::HardworkingMan,
        Detail::HardworkingMan {
            rooms: vec![2],
            improvement: Some(Improvement::Fireplace2),
            instant_bake: 0,
            mode: PurchaseMode::Auto,
        },
    );

    assert_eq!(s.good(0, Good::Food), 2, "Day Laborer grants +2 food");
    assert_eq!(s.player(0).rooms(), 3, "Build Room sub-action adds 1 room");
    assert_eq!(s.good(0, Good::Wood), 0, "5 wood spent for the wooden room");
    assert_eq!(s.good(0, Good::Reed), 0, "2 reed spent for the wooden room");
    assert!(
        s.player(0).improvements.contains(&Improvement::Fireplace2),
        "Major Improvement sub-action buys Fireplace2"
    );
    assert_eq!(s.good(0, Good::Clay), 0, "2 clay spent for Fireplace2");
}

#[test]
fn d127_condition_not_met_and_owner_exclusive() {
    let mut s = Scenario::new(3);
    // P0 has 2 rooms, P1 has 3 rooms, P2 has 2 rooms (equal -> not strictly more).
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 2)
        .give_hand_card(0, "D127");
    s.play_occupation("D127").expect("D127 plays");
    // P1 and P2 take filler actions.
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);

    assert!(
        !s.game.legal_spaces().contains(&Space::HardworkingMan),
        "D127 must not be legal when any other player has equal or fewer rooms"
    );
    assert!(
        s.apply(Space::HardworkingMan, Detail::None).is_err(),
        "applying D127 when condition is not met must fail"
    );

    // Owner-exclusive check: even if P1 has fewer rooms than P0 and P2, P1
    // cannot use P0's D127 personal action space.
    s.must_apply(Space::GrainSeeds, Detail::None); // P0 finishes turn -> P1 active
    s.set_rooms(0, 3).set_rooms(1, 2).set_rooms(2, 3);
    assert!(
        !s.game.legal_spaces().contains(&Space::HardworkingMan),
        "non-owner P1 must not see D127 in legal_spaces"
    );
    assert!(
        s.apply(Space::HardworkingMan, Detail::None).is_err(),
        "non-owner P1 must not be able to use P0's D127 action space"
    );
}

#[test]
fn d127_no_day_laborer_combo_and_rejects_minor_improvement() {
    let mut s = Scenario::new(3);
    s.set_rooms(0, 2)
        .set_rooms(1, 3)
        .set_rooms(2, 3)
        .set_good(0, Good::Food, 5)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "D127")
        .give_hand_card(0, "D144") // D144 Water Worker: +1 reed after Space::DayLaborer
        .give_hand_card(0, "D061"); // D061 minor improvement (0 cost)
                                    // Round 1: P0 plays D127 (Lessons) and D144 (ExtraLessons); P1 & P2 take
                                    // non-start-player spaces so P0 remains start player in Round 2.
    s.play_occupation("D127").expect("D127 plays");
    s.must_apply(Space::Forest, Detail::None);
    s.must_apply(Space::ClayPit, Detail::None);
    s.must_apply(
        Space::ExtraLessons,
        Detail::PlayOccupation {
            card_id: "D144".to_owned(),
        },
    );
    s.must_apply(Space::ReedBank, Detail::None);
    s.must_apply(Space::Fishing, Detail::None);
    assert_eq!(s.game.public.round, 2);
    assert_eq!(s.game.public.active_player, 0);

    // Round 2: P0 is active with D127 + D144 in play and fewer rooms than P1/P2.
    let food_before = s.good(0, Good::Food);
    let reed_before = s.good(0, Good::Reed);

    // Minor Improvement is NOT allowed on D127 (Major Improvement only).
    assert!(
        s.apply(
            Space::HardworkingMan,
            Detail::PlayMinor {
                card_id: "D061".to_owned(),
            },
        )
        .is_err(),
        "D127 must reject Minor Improvement plays"
    );

    // Using D127 grants +2 food without triggering D144's Day Laborer combo.
    s.must_apply(Space::HardworkingMan, Detail::None);
    assert_eq!(s.good(0, Good::Food), food_before + 2);
    assert_eq!(
        s.good(0, Good::Reed),
        reed_before,
        "D127 must not trigger Space::DayLaborer combos such as D144"
    );
}
