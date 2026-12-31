// Renovation follow-up tests (D081 屋根梯子 / B016 解体ハンマー / A037 大枠のこぎり).
//
// Included from `engine.rs` so the full-API pause/resume path
// (`apply_with_plans` + `resolve_pending_and_resume`) and the private
// renovation helpers are reachable. These 11 lib tests cover the dispatcher
// and definition surface end-to-end (there is no separate `tests/renovation_followup.rs`).

use crate::cards::{verified_band_a_cards, verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Good, House, Improvement, RoundCard, Space, Tile, Player};
use crate::pending::{PendingKind, PendingResolution, Transition};

const SEED: u64 = 0x5EED_1234;

/// Play a minor-improvement card through the canonical MeetingPlace path:
/// cost is paid, the card moves hand -> played, and its on-play / passive
/// effects dispatch exactly as in production play.
fn play_minor(game: &mut Game, card_id: &str) {
    game.public.players[0].supply.wood = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_string(),
        },
    })
    .expect("play minor card");
}

/// Push a second card straight into the played zone (like the p1_tests
/// fixtures): card partition stays valid, its on-play effects are not run.
/// The card may live in either seat's hand.
fn play_card_by_zone_move(game: &mut Game, card_id: &str) {
    let seat = game
        .cards
        .hands
        .iter()
        .position(|hand| hand.contains(&card_id.to_string()))
        .expect("card must be in some hand");
    game.cards.hands[seat].retain(|id| id != card_id);
    game.public.players[0].played_cards.push(card_id.to_string());
}
fn build_game(set: CardSet, target: RoundCard, minors: &[&str]) -> Game {
    let all_minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    let all_occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();

    let mut hand0: Vec<String> = minors.iter().map(|s| s.to_string()).collect();
    assert!(
        hand0.len() <= 7,
        "hand0 is all minor improvements: {minors:?}"
    );
    for id in &all_minors {
        if hand0.len() >= 7 {
            break;
        }
        if !hand0.contains(id) {
            hand0.push(id.clone());
        }
    }
    assert_eq!(hand0.len(), 7);
    for id in &all_occs {
        if hand0.len() >= 14 {
            break;
        }
        hand0.push(id.clone());
    }
    assert_eq!(hand0.len(), 14);

    let mut hand1: Vec<String> = Vec::new();
    for id in &all_occs {
        let occ_count = hand1.iter().filter(|id2| {
            set.definition(id2)
                .is_some_and(|c| c.kind == CardKind::Occupation)
        }).count();
        if occ_count >= 7 {
            break;
        }
        if !hand0.contains(id) && !hand1.contains(id) {
            hand1.push(id.clone());
        }
    }
    for id in &all_minors {
        if hand1.len() >= 14 {
            break;
        }
        if !hand0.contains(id) && !hand1.contains(id) {
            hand1.push(id.clone());
        }
    }
    assert_eq!(hand1.len(), 14);

    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: SEED,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
        0,
    )
    .expect("game");
    if game.public.revealed[0] != target {
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == target)
            .expect("target round card in deck");
        let original = game.public.revealed[0];
        game.public.revealed[0] = target;
        game.hidden_round_deck[index] = original;
    }
    game
}

/// Build a 2-player card set that includes A041 (band A) on top of the
/// player-count-projected basic preset, so A041 is a known, playable card at
/// 2 players without pulling in cards that lose all effects at 2 players.
fn a041_card_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("verified 2-player set");
    let a041 = verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A041")
        .expect("A041 is registered in band A");
    set.definitions.push(a041);
    set
}

// ----- engine unit helpers --------------------------------------------------------

#[cfg(test)]
mod renovation_engine_unit_tests {
    use super::*;

    use crate::engine::{build_stable_with_wood, can_renovate, renovation_reed_cost};

    fn player_for_renovation(house: House, rooms: usize, reed: u32, clay: u32) -> Player {
        let mut p = Player::new(0, 0);
        p.house = house;
        // Player::new starts with rooms at farm[0] and farm[5].
        let mut extra = rooms.saturating_sub(2);
        for cell in p.farm.iter_mut().skip(1) {
            if extra == 0 {
                break;
            }
            cell.tile = Tile::Room;
            extra -= 1;
        }
        p.supply.reed = reed;
        p.supply.clay = clay;
        p
    }

    #[test]
    fn renovation_reed_cost_saturates_at_zero() {
        let base = player_for_renovation(House::Clay, 2, 0, 1);
        assert_eq!(renovation_reed_cost(&base), 1);

        let mut discounted = base.clone();
        discounted.renovation_reed_discount = 1;
        assert_eq!(renovation_reed_cost(&discounted), 0);

        let mut overdiscounted = base;
        overdiscounted.renovation_reed_discount = 255;
        assert_eq!(renovation_reed_cost(&overdiscounted), 0);
    }

    #[test]
    fn can_renovate_honours_the_discount() {
        let mut base = player_for_renovation(House::Clay, 2, 0, 0);
        base.supply.stone = 2;
        assert!(!can_renovate(&base), "no reed => renovation illegal");

        let mut discounted = base;
        discounted.renovation_reed_discount = 1;
        assert!(can_renovate(&discounted), "the 1-reed discount waives the reed");
    }

    /// D121 左官（clay renovation = exactly 1 clay + 1 reed）and D081
    /// 屋根梯子（each renovation costs 1 less reed）are a base override plus a
    /// relative discount: the discount applies on top of the override, the
    /// same order BGA #51354 pins for the C122 clay discount. The tender the
    /// Web editor prints (`work_renovation_quotes`) and the settlement must
    /// charge the same amount.
    #[test]
    fn d121_clay_renovation_keeps_the_reed_discount_in_step_with_the_quote() {
        use crate::cards::RenovateCost::Normal;
        use crate::engine::{renovation_payment_with_e123_stack, work_renovation_quotes};

        let set = CardSet {
            definitions: Vec::new(),
        };
        // Four-room wooden house holding exactly 1 clay and no reed.
        let mut p = player_for_renovation(House::Wood, 4, 0, 1);
        p.played_cards.push("D121".to_string());
        assert!(
            !can_renovate(&p),
            "D121 still needs the printed 1 reed when no discount is in play"
        );
        assert!(
            work_renovation_quotes(&p, &set).is_empty(),
            "an unaffordable renovation is not offered"
        );

        p.renovation_reed_discount = 1; // D081 屋根梯子
        assert!(
            can_renovate(&p),
            "the relative reed discount applies on top of D121's base"
        );
        let quotes = serde_json::to_value(work_renovation_quotes(&p, &set)).expect("quotes");
        let ordinary = quotes
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|quote| quote["target"] == serde_json::json!("clay"))
            })
            .map(|quote| &quote["ordinary"])
            .expect("clay renovation quote");
        assert_eq!(ordinary["material"], serde_json::json!("clay"));
        assert_eq!(ordinary["amount"], serde_json::json!(1));
        assert_eq!(
            ordinary["reed"],
            serde_json::json!(0),
            "the printed tender shows the discounted reed, not a fixed 1"
        );

        // The plain settlement path (no B145 substitution) charges the tender.
        let (house, after) =
            renovation_payment_with_e123_stack(&p, Normal, None, None, None)
                .expect("settlement");
        assert_eq!(house, House::Clay);
        assert_eq!(after.clay, 0, "D121 charges exactly 1 clay for a 4-room house");
        assert_eq!(
            after.reed, 0,
            "the settlement charges the 0 reed the tender shows"
        );
    }

    #[test]
    fn build_stable_with_wood_charges_the_given_amount() {
        let mut p = Player::new(0, 0);
        // Default rooms at farm[0] and farm[5]; cell 6 borders room 5.
        p.supply.wood = 3;
        build_stable_with_wood(&mut p, 6, 0).expect("wood 0 stable is legal");
        assert_eq!(p.supply.wood, 3);
        assert!(p.farm[6].stable);

        let mut p2 = player_for_renovation(House::Wood, 2, 1, 0);
        p2.supply.wood = 1;
        assert!(build_stable_with_wood(&mut p2, 6, 1).is_ok());
        assert_eq!(p2.supply.wood, 0);
    }
}

// ----- game-level tests ----------------------------------------------------------

#[test]
fn d081_plays_and_renovates_with_zero_reed_gaining_stone() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["D081"]);
    play_minor(&mut game, "D081");
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 0; // the discount waives the reed entirely
    let p = &game.public.players[0];
    assert_eq!(p.supply.wood, 0, "D081 costs wood 1");
    assert_eq!(p.family, 2, "MeetingPlace play does not grow the family");
    assert_eq!(
        p.renovation_reed_discount,
        1,
        "the PassiveRule reaches the player field"
    );
    game.public.active_player = 0;
    assert!(
        game.legal_spaces().contains(&Space::HouseRedevelopment),
        "reed 0 must still allow renovation (discount waives the reed)"
    );

    game.public.active_player = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovation is legal at reed 0 thanks to the discount");
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Clay);
    assert_eq!(p.supply.clay, 0, "wood->clay payment");
    assert_eq!(p.supply.reed, 0, "discount waives the reed payment entirely");
    assert_eq!(p.supply.stone, 1, "D081 grants 1 stone after the renovation");
    game.validate().expect("state stays valid");
}

#[test]
fn d081_discount_applies_to_clay_to_stone_upgrade_too() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["D081"]);
    play_minor(&mut game, "D081"); // wood 1 paid, the PassiveRule applies the discount
    {
        let player = &mut game.public.players[0];
        player.house = House::Clay;
        // Clay -> Stone pays stone (rooms), reed waived by D081's discount.
        player.supply.stone = 2;
        player.supply.reed = 0;
    }
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("clay->stone renovation");
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Stone);
    assert_eq!(p.supply.stone, 1, "2 stone paid, 1 stone gained via D081");
    assert_eq!(p.supply.reed, 0, "discount waives the reed payment");
    game.validate().expect("state stays valid");
}

#[test]
fn d081_stays_dormant_on_room_addition_and_first_wooden_house() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["D081"]);
    play_minor(&mut game, "D081");
    // Add rooms (not a renovation: house material unchanged).
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 20;
    game.public.players[0].supply.reed = 10;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("room build must be legal and must not pause");
    assert!(game.pending().is_none());
    assert_eq!(game.public.players[0].supply.stone, 0, "room addition does not grant stone");
    assert_eq!(game.public.players[0].house, House::Wood);

    // Fresh game: D081 played, wooden house -> wood->clay IS a renovation
    // (material change), so stone IS granted.
    let mut game2 = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["D081"]);
    play_card_by_zone_move(&mut game2, "D081");
    game2.public.players[0].supply.clay = 2;
    game2.public.players[0].supply.reed = 1;
    game2.public.active_player = 0;
    game2
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect("wood->clay is a renovation");
    let p2 = &game2.public.players[0];
    assert_eq!(p2.house, House::Clay);
    assert_eq!(p2.supply.reed, 0, "first wooden->clay move IS a renovation, stone granted");
    assert_eq!(p2.supply.stone, 1);
}

#[test]
fn b016_plays_and_pauses_for_the_optional_stable() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["B016"]);
    game.public.players[0].supply.food = 0;
    play_minor(&mut game, "B016");
    let p = &game.public.players[0];
    assert_eq!(p.supply.food, 1, "B016 grants 1 food on play");
    assert_eq!(p.supply.wood, 0);
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;

    game.public.active_player = 0;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation is legal");
    let Transition::Paused(pending) = transition else {
        panic!("B016 must pause the chain for the optional stable, got {transition:?}")
    };
    let PendingKind::AfterRenovationBuildStable {
        source_card,
        free_stables,
        cells,
    } = &pending.kind
    else {
        panic!("unexpected pending kind: {:?}", pending.kind)
    };
    assert_eq!(source_card, "B016");
    assert_eq!(*free_stables, 1);
    assert!(cells.contains(&2), "cell 2 must be offered as a legal stable site: {cells:?}");
    assert!(!cells.contains(&0), "a room cell is never a stable site");
    assert_eq!(pending.player, 0);
    assert!(game.pending().is_some());
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert!(!game.public.players[0].farm[2].stable);

    let outcome = game
        .resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable {
            cell: Some(2),
        })
        .expect("stable placement resolves");
    assert_eq!(outcome, Transition::Completed);
    let p = &game.public.players[0];
    assert!(p.farm[2].stable, "the stable must stand at cell 2");
    assert_eq!(p.supply.wood, 3, "the stable costs no wood");
    assert_eq!(p.house, House::Clay);
    assert_eq!(p.supply.clay, 0);
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");
}

#[test]
fn b016_only_triggers_for_its_owners_renovation_after_play() {
    for owner_played in [false, true] {
        let mut game = build_game(
            verified_basic_card_set(2).expect("verified 2-player set"),
            RoundCard::HouseRedevelopment,
            &["B016"],
        );
        if owner_played {
            play_minor(&mut game, "B016");
        }
        // Before play, the owner renovates; after play, the other player does.
        let actor = usize::from(owner_played);
        game.public.active_player = actor;
        game.public.players[actor].supply.clay = 2;
        game.public.players[actor].supply.reed = 1;
        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::HouseRedevelopment,
                    detail: Detail::Renovate {
                        bonus_improvement: None,
                        instant_bake: 0,
                        pastures: vec![],
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("renovation succeeds");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[actor].house, House::Clay);
        assert!(game.public.players.iter().all(|p| p.occupied_stables() == 0));
    }
}

#[test]
fn b016_room_addition_is_not_a_renovation() {
    let mut game = build_game(
        verified_basic_card_set(2).expect("verified 2-player set"),
        RoundCard::HouseRedevelopment,
        &["B016"],
    );
    play_minor(&mut game, "B016");
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("room construction succeeds");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending().is_none());
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].occupied_stables(), 0);
}

#[test]
fn b016_also_triggers_on_clay_to_stone_renovation() {
    let mut game = build_game(
        verified_basic_card_set(2).expect("verified 2-player set"),
        RoundCard::HouseRedevelopment,
        &["B016"],
    );
    play_minor(&mut game, "B016");
    let player = &mut game.public.players[0];
    player.house = House::Clay;
    player.supply.stone = 2;
    player.supply.reed = 1;
    game.public.active_player = 0;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("stone renovation succeeds");
    assert!(matches!(
        transition,
        Transition::Paused(ref pending)
            if matches!(pending.kind, PendingKind::AfterRenovationBuildStable { .. })
    ));
    assert_eq!(game.public.players[0].house, House::Stone);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable {
            cell: Some(2),
        })
        .expect("stable placement succeeds"),
        Transition::Completed
    );
    assert!(game.public.players[0].farm[2].stable);
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn b016_decline_leaves_the_farm_unchanged() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["B016"]);
    play_minor(&mut game, "B016");
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;
    game.public.active_player = 0;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation is legal");
    let Transition::Paused(pending) = transition else {
        panic!("B016 must pause: {transition:?}")
    };
    assert!(matches!(
        pending.kind,
        PendingKind::AfterRenovationBuildStable { .. }
    ));
    let outcome = game
        .resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable { cell: None })
        .expect("declining resolves");
    assert_eq!(outcome, Transition::Completed);
    let p = &game.public.players[0];
    assert!(p.farm.iter().all(|c| !c.stable), "declining builds nothing");
    assert_eq!(p.house, House::Clay);
    assert_eq!(p.supply.wood, 0);
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");
}

#[test]
fn b016_with_full_stable_capacity_resolves_without_a_decision() {
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["B016"]);
    play_minor(&mut game, "B016");
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 1;
    let player = &mut game.public.players[0];
    // Occupy all four stable sites directly.
    for cell in [2, 3, 4, 6] {
        player.farm[cell].stable = true;
    }
    assert_eq!(player.occupied_stables(), 4);

    game.public.active_player = 0;
    // One-shot apply: no legal cell, no decision channel, no pause.
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .expect("renovation still legal at capacity");
    assert!(game.pending().is_none());
    assert_eq!(game.public.players[0].occupied_stables(), 4);
}

#[test]
fn d081_and_b016_together_choose_order_then_no_second_pause() {
    // D081's passive reed discount applied through the real play path; B016's
    // printed on-play gain is covered by the dedicated B016 test, so this
    // fixture keeps the zone-move push documented above.
    let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["D081", "B016"]);
    play_minor(&mut game, "D081");
    play_card_by_zone_move(&mut game, "B016");
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.reed = 0; // D081's discount waives the reed
    let p = &game.public.players[0];
    assert_eq!(p.renovation_reed_discount, 1);
    assert_eq!(p.rooms(), 2);
    assert_eq!(p.family, 2);
    assert_eq!(p.supply.wood, 0);

    game.public.active_player = 0;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("renovation with two pending effects is legal");
    let Transition::Paused(pending) = transition else {
        panic!("two simultaneous renovation effects must pause on ChooseTriggerOrder, got {transition:?}")
    };
    let PendingKind::ChooseTriggerOrder { site, triggers, .. } = &pending.kind else {
        panic!("expected ChooseTriggerOrder, got {:?}", pending.kind)
    };
    assert_eq!(*site, crate::registry::EventKind::ClayConstruction);
    assert_eq!(triggers.len(), 2, "both D081 and B016 are triggerable: {triggers:?}");

    let outcome = game
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("chosen order resolves");
    assert_eq!(
        outcome,
        Transition::Completed,
        "chosen-order execution must not pause again (documented needs_resolution)"
    );
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 1, "D081 grants 1 stone after the renovation");
    assert!(
        p.farm.iter().all(|c| !c.stable),
        "the optional wood-0 stable is declined by the chosen-order execution"
    );
    assert!(game.pending().is_none());
    game.validate().expect("state stays valid");
}

#[test]
fn a037_definition_is_the_optional_renovation_exchange() {
    let set = verified_basic_card_set(2).expect("verified 2-player set");
    let card = set.definition("A037").expect("A037 is registered");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![crate::cards::CardEffect::AfterRenovationOptionalExchange {
            give: Good::Wood,
            give_amount: 1,
            receive: Good::Grain,
            receive_amount: 1,
            bonus_points: 1,
        }]
    );
}

#[test]
fn a037_accept_and_decline_on_normal_renovation() {
    for confirmed in [true, false] {
        let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["A037"]);
        play_minor(&mut game, "A037"); // wood 1 paid
        game.public.players[0].supply.wood = 3;
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        let before = game.public.players[0].clone();
        game.public.active_player = 0;
        let transition = game.apply_with_plans(Action { space: Space::HouseRedevelopment, detail: Detail::Renovate { bonus_improvement: None, instant_bake: 0, pastures: vec![] } }, None, None, &SimpleHarvestDetails).expect("renovation legal");
        let Transition::Paused(pending) = transition else { panic!("A037 must pause for the optional exchange, got {transition:?}") };
        assert!(matches!(pending.kind, PendingKind::RenovationExchange { .. }), "got {:?}", pending.kind);
        assert_eq!(pending.player, 0);
        let outcome = game.resolve_pending_and_resume(PendingResolution::RenovationExchange { confirmed }).expect("exchange resolves");
        assert_eq!(outcome, Transition::Completed);
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Clay);
        assert_eq!(p.supply.wood, before.supply.wood - u32::from(confirmed));
        assert_eq!(p.supply.grain, before.supply.grain + u32::from(confirmed));
        assert_eq!(p.bonus_points, before.bonus_points + i32::from(confirmed));
        assert!(game.pending().is_none());
        game.validate().expect("state stays valid");
    }
}

#[test]
fn a037_does_not_fire_without_wood_owner_or_renovation() {
    // Wood shortage at renovation time: no exchange is offered, nothing is paid.
    {
        let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["A037"]);
        play_minor(&mut game, "A037");
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        let before = game.public.players[0].clone();
        game.public.active_player = 0;
        let transition = game.apply_with_plans(Action { space: Space::HouseRedevelopment, detail: Detail::Renovate { bonus_improvement: None, instant_bake: 0, pastures: vec![] } }, None, None, &SimpleHarvestDetails).expect("renovation legal");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending().is_none());
        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, before.supply.grain);
        assert_eq!(p.bonus_points, before.bonus_points);
        game.validate().expect("state stays valid");
    }
    // Non-owner renovates: owner's card does not fire for the other player.
    {
        let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["A037"]);
        play_minor(&mut game, "A037");
        game.public.players[1].supply.clay = 2;
        game.public.players[1].supply.reed = 1;
        game.public.players[1].supply.wood = 3;
        let before0 = game.public.players[0].clone();
        game.public.active_player = 1;
        let transition = game.apply_with_plans(Action { space: Space::HouseRedevelopment, detail: Detail::Renovate { bonus_improvement: None, instant_bake: 0, pastures: vec![] } }, None, None, &SimpleHarvestDetails).expect("other renovation legal");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending().is_none());
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.wood, before0.supply.wood);
        assert_eq!(p0.supply.grain, before0.supply.grain);
        assert_eq!(p0.bonus_points, before0.bonus_points);
        game.validate().expect("state stays valid");
    }
    // Room addition is not a renovation: no offer.
    {
        let mut game = build_game(verified_basic_card_set(2).expect("verified 2-player set"), RoundCard::HouseRedevelopment, &["A037"]);
        play_minor(&mut game, "A037");
        game.public.players[0].supply.wood = 5;
        game.public.players[0].supply.reed = 2;
        game.public.players[0].supply.clay = 1;
        let before = game.public.players[0].clone();
        game.public.active_player = 0;
        let transition = game.apply_with_plans(Action { space: Space::FarmExpansion, detail: Detail::Build { rooms: vec![1], stables: vec![] } }, None, None, &SimpleHarvestDetails).expect("room build legal");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending().is_none());
        let p = &game.public.players[0];
        assert_eq!(p.supply.grain, before.supply.grain);
        assert_eq!(p.bonus_points, before.bonus_points);
        game.validate().expect("state stays valid");
    }
}

/// Ordinary-play fixture for the A037 ordered-exchange proofs: A037/B016/D081 are
/// played through the MeetingPlace path (costs paid, event log written) over
/// R1-R3, so the resulting game can be save/load round-tripped and replayed
/// from `log.events` exactly like a real deal (Draft #2975's fixture shape).
/// With `with_ale_benches`, A029 is played as well and A101/A104 are taken into
/// seat 0's hand for the returning-home continuation checks.
pub(crate) fn a037_before_normal_renovation(with_ale_benches: bool) -> Game {
    use crate::cards::card_set_for_game;
    let set = card_set_for_game(2, true);
    let mut named = vec!["A037", "B016", "D081"];
    if with_ale_benches { named.extend(["A029", "A101", "A104"]); }
    assert!(named.iter().all(|id| set.definition(id).is_some()), "fixture cards registered: {named:?}");
    let mut hands = vec![named.iter().map(|id| (*id).to_owned()).collect(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = match (seat, kind, with_ale_benches) {
                (0, CardKind::MinorImprovement, true) => 3,
                (0, CardKind::MinorImprovement, false) => 4,
                (0, CardKind::Occupation, true) => 5,
                _ => 7,
            };
            hand.extend(pool.by_ref().take(take).map(|card| card.id.clone()));
        }
    }
    let mut game = (1..=64).find_map(|seed| {
        let config = Config { players: 2, seed, additional_action_space_enabled: false };
        let game = Game::with_cards_and_hands_with_start_player(config, set.clone(), hands.clone(), 0).unwrap();
        (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment)).then_some(game)
    }).expect("standard stage-2 deck starts with House Redevelopment");
    let work = |game: &mut Game, player, space, detail| {
        assert_eq!(game.public.active_player, player);
        game.apply(Action { space, detail }).unwrap();
    };
    for (n, card) in named.into_iter().take(3).enumerate() {
        assert_eq!(game.public.round, (n + 1) as u8);
        let resource = if n == 1 { Space::ClayPit } else { Space::Forest };
        work(&mut game, 0, resource, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::MeetingPlace, Detail::PlayMinor { card_id: card.into() });
        work(&mut game, 1, Space::DayLaborer, Detail::None);
    }
    if with_ale_benches {
        work(&mut game, 0, Space::Lessons, Detail::PlayOccupation { card_id: "A101".into() });
    } else {
        work(&mut game, 0, Space::DayLaborer, Detail::None);
    }
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    assert_eq!(game.public.round, 5);
    game
}
#[test]
fn a037_simultaneous_order_resumes_b016_and_d081_without_repeat_or_loss() {
    let mut game = a037_before_normal_renovation(false);
    let before = game.public.players[0].clone();
    let action = Action { space: Space::HouseRedevelopment, detail: Detail::Renovate { bonus_improvement: None, instant_bake: 0, pastures: vec![] } };
    let Transition::Paused(pending) = game.apply_with_decisions(action).unwrap() else { panic!("three renovation effects need an owner order") };
    let PendingKind::ChooseTriggerOrder { triggers, .. } = &pending.kind else { panic!("expected the canonical renovation order") };
    assert_eq!(triggers.len(), 3);
    let index = |id: &str| triggers.iter().position(|(s, _, _)| s == id).unwrap();
    let (a, b, d) = (index("A037"), index("B016"), index("D081"));
    for (order, buy) in [(vec![a, b, d], true), (vec![b, d, a], false)] {
        let mut branch = Game::load_json(&game.save_json().unwrap()).unwrap();
        branch.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order: order }).expect("order resolves");
        let (mut seen_exchange, mut seen_stable) = (false, false);
        while let Some(p) = branch.pending().cloned() {
            let answer = match p.kind {
                PendingKind::RenovationExchange { .. } => { assert!(!seen_exchange); seen_exchange = true; PendingResolution::RenovationExchange { confirmed: buy } }
                PendingKind::AfterRenovationBuildStable { .. } => { assert!(!seen_stable); seen_stable = true; PendingResolution::AfterRenovationBuildStable { cell: Some(2) } }
                _other => panic!("unexpected pending"),
            };
            let saved = branch.save_json().unwrap();
            branch = Game::load_json(&saved).unwrap();
            branch.resolve_pending_and_resume(answer).expect("resume resolves");
        }
        assert!(seen_exchange && seen_stable);
        let p = &branch.public.players[0];
        assert_eq!(p.house, House::Clay);
        assert_eq!(p.supply.wood, before.supply.wood - u32::from(buy));
        assert_eq!(p.supply.grain, before.supply.grain + u32::from(buy));
        assert_eq!(p.supply.stone, before.supply.stone + 1);
        assert_eq!(p.bonus_points, before.bonus_points + i32::from(buy));
        assert!(p.farm[2].stable);
        assert!(branch.pending().is_none());
        branch.validate().expect("state stays valid");
        let saved = branch.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
        let replay = Game::replay_with_setup_and_start_player(branch.config.clone(), (*branch.card_set).clone(), branch.log.initial_hands.clone(), branch.log.initial_start_player_override, &branch.log.events).unwrap();
        assert_eq!(replay.public, branch.public);
    }
}



// A041 キッチンスライサー (Vegetable Slicer): fireplace -> cooking-hearth
// upgrade gain. The gain fires on the ClayConstruction After scan when a
// Fireplace2/Fireplace3 is replaced by a Hearth4/Hearth5 (the engine's
// PurchaseMode::Auto exchange). Not retroactive: merely buying a fireplace, or
// any other clay construction, does not pay out.
#[test]
fn a041_normal_fireplace_to_hearth_gains_wood_and_vegetable() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    play_minor(&mut game, "A041"); // cost: wood 1
    let p = &game.public.players[0];
    assert!(
        p.played_cards.iter().any(|id| id == "A041"),
        "A041 must be played"
    );
    assert_eq!(p.supply.wood, 0, "A041 costs wood 1");

    // The player already owns a fireplace. Keep the major-improvement multiset
    // consistent (market + player tables == Improvement::ALL): remove it from
    // the market as the engine's purchase path would. Mere fireplace
    // ownership is not an upgrade, so no payout yet.
    let idx = game
        .public
        .improvement_market
        .iter()
        .position(|&i| i == Improvement::Fireplace2)
        .expect("fireplace is in the improvement market");
    game.public.improvement_market.remove(idx);
    game.public.players[0].improvements.push(Improvement::Fireplace2);
    let p = &game.public.players[0];
    assert!(p.improvements.contains(&Improvement::Fireplace2));
    assert_eq!(p.supply.wood, 0, "no gain yet: mere fireplace ownership");
    assert_eq!(p.supply.vegetable, 0, "no gain yet: mere fireplace ownership");

    // Upgrade the fireplace to a cooking hearth (Auto mode exchanges the
    // fireplace): A041 pays out 2 wood and 1 vegetable immediately.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Hearth4,
            instant_bake: 0,
        },
    })
    .expect("hearth exchange purchase is legal");
    let p = &game.public.players[0];
    assert!(
        !p.improvements.contains(&Improvement::Fireplace2),
        "fireplace is exchanged away"
    );
    assert!(
        p.improvements.contains(&Improvement::Hearth4),
        "cooking hearth is acquired"
    );
    assert_eq!(p.supply.wood, 2, "A041 grants wood 2 on the upgrade");
    assert_eq!(p.supply.vegetable, 1, "A041 grants vegetable 1 on the upgrade");
    game.validate().expect("state stays valid");
}

#[test]
fn a041_not_triggered_on_plain_fireplace_purchase() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    play_minor(&mut game, "A041"); // cost: wood 1
    game.public.players[0].supply.clay = 2;
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    })
    .expect("fireplace purchase is legal");
    let p = &game.public.players[0];
    assert!(p.improvements.contains(&Improvement::Fireplace2));
    assert_eq!(
        p.supply.wood, 0,
        "no wood gain: buying a fireplace is not an upgrade"
    );
    assert_eq!(
        p.supply.vegetable, 0,
        "no vegetable gain: buying a fireplace is not an upgrade"
    );
    game.validate().expect("state stays valid");
}

// Move a major improvement out of the market as if it had been bought.
fn a041_give_improvement(game: &mut Game, player: usize, improvement: Improvement) {
    let index = game
        .public
        .improvement_market
        .iter()
        .position(|&item| item == improvement)
        .expect("improvement in market");
    game.public.improvement_market.remove(index);
    game.public.players[player].improvements.push(improvement);
}

#[test]
fn a041_all_fireplace_and_hearth_combinations_trigger() {
    for fireplace in [Improvement::Fireplace2, Improvement::Fireplace3] {
        for hearth in [Improvement::Hearth4, Improvement::Hearth5] {
            let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
            play_minor(&mut game, "A041");
            a041_give_improvement(&mut game, 0, fireplace);
            game.public.active_player = 0;
            game.apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: hearth,
                    instant_bake: 0,
                },
            })
            .expect("fireplace exchange");
            let player = &game.public.players[0];
            assert!(!player.improvements.contains(&fireplace));
            assert!(player.improvements.contains(&hearth));
            assert_eq!((player.supply.wood, player.supply.vegetable), (2, 1));
            game.validate().expect("valid state");
        }
    }
}

#[test]
fn a041_paying_for_hearth_is_not_an_upgrade_even_with_a_fireplace() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    play_minor(&mut game, "A041");
    a041_give_improvement(&mut game, 0, Improvement::Fireplace2);
    game.public.players[0].supply.clay = 4;
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::BuyWithMode {
            improvement: Improvement::Hearth4,
            instant_baking: vec![],
            mode: crate::engine::PurchaseMode::Pay,
        },
    })
    .expect("pay for hearth without exchanging fireplace");
    let player = &game.public.players[0];
    assert!(player.improvements.contains(&Improvement::Fireplace2));
    assert!(player.improvements.contains(&Improvement::Hearth4));
    assert_eq!(player.supply.clay, 0);
    assert_eq!((player.supply.wood, player.supply.vegetable), (0, 0));
    game.validate().expect("valid state");
}

#[test]
fn a041_cannot_be_played_without_its_wood_cost() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    game.public.players[0].supply.wood = 0;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A041".to_string(),
            },
        })
        .is_err());
    assert!(game.cards.hands[0].iter().any(|id| id == "A041"));
    assert!(!game.public.players[0].played_cards.iter().any(|id| id == "A041"));
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn a041_upgrade_before_play_does_not_pay_retroactively() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    a041_give_improvement(&mut game, 0, Improvement::Fireplace3);
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Hearth5,
            instant_bake: 0,
        },
    })
    .expect("upgrade before playing A041");
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    game.public.active_player = 0;
    play_minor(&mut game, "A041");
    let player = &game.public.players[0];
    assert!(player.improvements.contains(&Improvement::Hearth5));
    assert_eq!((player.supply.wood, player.supply.vegetable), (0, 0));
    game.validate().expect("valid state");
}

#[test]
fn a041_other_players_upgrade_does_not_pay_owner() {
    let mut game = build_game(a041_card_set(), RoundCard::MajorImprovement, &["A041"]);
    play_minor(&mut game, "A041");
    a041_give_improvement(&mut game, 1, Improvement::Fireplace2);
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Hearth4,
            instant_bake: 0,
        },
    })
    .expect("other player upgrades fireplace");
    assert!(game.public.players[1].improvements.contains(&Improvement::Hearth4));
    for player in &game.public.players {
        assert_eq!((player.supply.wood, player.supply.vegetable), (0, 0));
    }
    game.validate().expect("valid state");
}
