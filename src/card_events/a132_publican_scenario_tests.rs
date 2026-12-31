//! A132 居酒屋の店主 (Publican) scenario tests against the printed definition
//! (`data/bga-card-specs/A132.json`) and the seven-case contract
//! (`data/bga-card-tests/A132.json`).
//!
//! A132 stays out of the dealt pools (`tests/unified_deal_pool.rs` pins the
//! pool hold), but its before-sow offer is wired into live dispatch so the
//! printed effect works once the card is in play. These scenarios cover:
//!
//! - registered definition and structured spec agree (free occupation, 0
//!   points, before another player's unconditional Sow, give 1 grain for 1
//!   bonus point, optional, owner decides)
//! - offer shape: owner seat, acting seat, 1 grain / 1 bonus point payload
//! - A132-normal: accepting gives the grain before the sow spends its seed
//! - A132-declined: declining leaves the owner untouched and the sow proceeds
//! - A132-owner-sows: the owner's own sow never fires the gift
//! - A132-no-grain-to-pay: an owner without grain opens no decision
//! - A132-constrained-sow: empty / non-sow details never fire A132
//! - A132-unconditional-sow-boundary: GrainUtilization and Cultivation sow
//!   actions open the offer, AgrarianFences does not
//! - A132-before-sow-timing: the transferred grain is available to the same
//!   sow, invalid answers are refused atomically, and the headless default
//!   declines

use super::dispatch_before_work_step;
use crate::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use crate::engine::{Action, Detail, Plant};
use crate::model::{Config, Crop, Game, Good, Player, RoundCard, Space, Tile};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
use crate::pending::{BeforeWorkStage, PendingKind, PendingDecision, PendingResolution, Transition};
use std::collections::{BTreeMap, BTreeSet};

const SPEC: &str = include_str!("../../data/bga-card-specs/A132.json");
const CONTRACT: &str = include_str!("../../data/bga-card-tests/A132.json");

/// The registered A132 definition from the band-A catalog.
fn a132() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A132")
        .expect("A132 must be defined in verified_band_a_cards")
}

/// A 4-player game with only A132 in the card set, Grain Utilization revealed,
/// the owner holding the card, and the acting seat holding an empty field at
/// cell 2 ready to sow grain.
fn publican_game(owner: usize, actor: usize, owner_grain: u32, actor_grain: u32) -> Game {
    let mut game = Game::new(Config {
        seed: 132,
        players: 4,
        additional_action_space_enabled: false,
    });
    game.replace_card_set(CardSet {
        definitions: vec![a132()],
    });
    if !game.public.revealed.contains(&RoundCard::GrainUtilization) {
        game.public.revealed.push(RoundCard::GrainUtilization);
    }
    game.public.players[owner]
        .played_cards
        .push("A132".to_owned());
    game.public.players[owner]
        .supply
        .set(Good::Grain, owner_grain);
    if actor != owner {
        game.public.players[actor]
            .supply
            .set(Good::Grain, actor_grain);
    }
    game.public.players[actor].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.active_player = actor;
    game
}

/// Unconditional grain sow on cell 2 via Grain Utilization.
fn sow_action() -> Action {
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    }
}

fn grain_planting(cell: usize) -> Plant {
    Plant {
        cell,
        crop: Crop::Grain,
        extra: false,
    }
}

/// Run the before-work dispatcher for actor seat 1 with owner seat 0 holding
/// A132 and 1 grain. Returns the whole tuple so shape assertions can inspect
/// the continuation coordinates.
fn dispatch_as_actor(action: &Action) -> Option<(PendingDecision, BeforeWorkStage, usize, usize)> {
    let set = CardSet {
        definitions: vec![a132()],
    };
    let mut players: Vec<Player> = (0..4).map(|id| Player::new(id, 0)).collect();
    players[0].played_cards.push("A132".to_owned());
    players[0].supply.set(Good::Grain, 1);
    let mut budget = crate::model::default_event_budget();
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    dispatch_before_work_step(
        &set,
        1,
        action,
        &players,
        &[],
        &[],
        1,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        BeforeWorkStage::Actor,
        0,
        0,
        1,
    )
    .expect("dispatch succeeds")
}

fn offers_on(action: &Action) -> bool {
    dispatch_as_actor(action).is_some()
}

/// Registered card and structured spec agree with the printed text and the
/// contract's seven effect-only cases.
#[test]
fn a132_definition_matches_printed_text_and_spec() {
    let card = a132();
    assert_eq!(card.kind, CardKind::Occupation, "occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "0 printed points");
    assert!(card.use_limit.is_none(), "no printed use limit");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A132TavernKeeper,
        }],
        "one other-player interrupt effect"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A132 spec parses");
    assert_eq!(spec["card_id"], "A132");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "居酒屋の店主");
    assert_eq!(spec["identity"]["name_en"], "Publican");
    assert_eq!(spec["bga"]["listed"], "yes");
    assert_eq!(spec["bga"]["playable"], "yes");
    assert_eq!(spec["bga"]["ban_status"], "none");
    assert_eq!(spec["bga"]["base_2016"], "no");
    assert_eq!(
        spec["bga"]["eligibility"],
        serde_json::json!({"2": "no", "3": "yes", "4": "yes"})
    );
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");

    let effect = &spec["effects"][0];
    assert_eq!(effect["trigger"], "before_sow");
    assert_eq!(
        effect["conditions"],
        serde_json::json!([
            {"predicate": "other_player_only", "params": {}},
            {"predicate": "sow_unconditional", "params": {}}
        ])
    );
    let steps = effect["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["operation"], "spend_resource");
    assert_eq!(steps[0]["target"], "owner");
    assert_eq!(steps[0]["params"]["good"], "grain");
    assert_eq!(steps[0]["params"]["amount"], 1);
    assert_eq!(steps[0]["params"]["source"], "owner_supply");
    assert_eq!(steps[0]["params"]["target"], "other_player");
    assert_eq!(steps[1]["operation"], "gain_points");
    assert_eq!(steps[1]["target"], "owner");
    assert_eq!(steps[1]["params"]["points"], 1);
    assert_eq!(effect["optional"], true);
    assert_eq!(effect["frequency"], "every_use");
    assert_eq!(effect["duration"], "permanent");
    assert_eq!(effect["snapshot"], "after_event");
    assert_eq!(effect["order"], 0);
    assert_eq!(effect["decision_owner"], "owner");

    assert_eq!(spec["review"]["status"], "bga_checked");
    assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
    let spec_ids: BTreeSet<&str> = spec["review"]["test_case_ids"]
        .as_array()
        .expect("test_case_ids")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    assert_eq!(
        spec_ids,
        BTreeSet::from([
            "A132-normal",
            "A132-declined",
            "A132-owner-sows",
            "A132-constrained-sow",
            "A132-unconditional-sow-boundary",
            "A132-no-grain-to-pay",
            "A132-before-sow-timing",
        ])
    );
    assert_eq!(spec["review"]["implementation_status"], "tested");
    assert_eq!(spec["review"]["web_test_status"], "not_run");
    assert_eq!(spec["review"]["simulator_test_status"], "passed");

    let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("contract parses");
    assert_eq!(contract["card_id"], "A132");
    let cases = contract["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 7, "seven contracted cases");
    let contract_ids: BTreeSet<&str> = cases
        .iter()
        .filter_map(|case| case["id"].as_str())
        .collect();
    assert_eq!(contract_ids, spec_ids, "contract matches spec case ids");
    for case in cases {
        assert_eq!(
            case["scope"], "effect_only",
            "case {} stays effect_only",
            case["id"]
        );
    }
}

/// The dispatcher opens an owner offer carrying the acting seat and the
/// 1-grain / 1-point transfer, continuing clockwise after the owner.
#[test]
fn a132_dispatch_offer_shape() {
    let (decision, stage, next_index, next_owner) = dispatch_as_actor(&sow_action())
        .expect("another player's unconditional sow opens the A132 offer");
    assert_eq!(decision.player, 0, "the owner answers");
    assert_eq!(stage, BeforeWorkStage::OtherPlayers);
    assert_eq!(next_index, 0);
    assert_eq!(
        next_owner, 4,
        "only owner seat 0 was scanned, so the scan is finished"
    );
    assert!(matches!(
        &decision.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "A132" && payload["type"] == "a132_publican"
    ));
    let (source, payload) = decision.a132_publican_offer().expect("A132 offer");
    assert_eq!(source.as_str(), "A132");
    assert_eq!(payload["type"], "a132_publican");
    assert_eq!(payload["actor"], 1);
    assert_eq!(payload["grain"], 1);
    assert_eq!(payload["bonus_points"], 1);
}

/// A132-normal: accepting hands the actor 1 grain before the sow pays its
/// seed, and awards the owner 1 bonus point.
#[test]
fn a132_normal_accept_gives_grain_before_sow() {
    let mut game = publican_game(0, 1, 1, 1);
    let Transition::Paused(offer) = game.apply_with_decisions(sow_action()).expect("pauses")
    else {
        panic!("expected the A132 offer");
    };
    assert_eq!(offer.player, 0);
    assert!(offer.a132_publican_offer().is_some());
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        },
        "the sow waits for the owner's answer"
    );

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": true}),
        })
        .expect("accept resolves");
    assert!(matches!(resumed, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(
        game.public.players[0].supply.get(Good::Grain),
        0,
        "the owner pays exactly 1 grain"
    );
    assert_eq!(game.public.players[0].bonus_points, 1, "1 bonus point");
    assert_eq!(
        game.public.players[1].supply.get(Good::Grain),
        1,
        "actor starts with 1, gains 1, spends the seed"
    );
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        },
        "the sow executed after the gift"
    );
}

/// A132-declined: declining changes nothing and the sow still runs.
#[test]
fn a132_declined_keeps_owner_stock() {
    let mut game = publican_game(0, 1, 1, 1);
    let Transition::Paused(offer) = game.apply_with_decisions(sow_action()).expect("pauses")
    else {
        panic!("expected the A132 offer");
    };
    assert_eq!(offer.player, 0);
    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": false}),
        })
        .expect("decline resolves");
    assert!(matches!(resumed, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(
        game.public.players[1].supply.get(Good::Grain),
        0,
        "actor spends its own seed"
    );
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

/// A132-owner-sows: the owner's own unconditional sow never opens the offer.
#[test]
fn a132_owner_sow_does_not_trigger() {
    let mut game = publican_game(0, 0, 1, 0);
    let transition = game
        .apply_with_decisions(sow_action())
        .expect("own sow completes");
    assert!(matches!(transition, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(
        game.public.players[0].supply.get(Good::Grain),
        0,
        "the owner spends its own seed and gives nothing"
    );
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(
        game.public.players[0].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

/// A132-constrained-sow: empty or non-sow details do not qualify as an
/// unconditional sow, so A132 stays silent.
#[test]
fn a132_constrained_sow_does_not_trigger() {
    let constrained = [
        (
            "GrainUtilization Sow without plantings",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 0,
                },
            },
        ),
        (
            "GrainUtilization plain bake detail",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::None,
            },
        ),
        (
            "GrainUtilization SowDetailed without plantings",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::SowDetailed {
                    plantings: vec![],
                    baking: vec![],
                },
            },
        ),
        (
            "Cultivation Cultivate without plantings",
            Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: None,
                    plantings: vec![],
                },
            },
        ),
        (
            "AgrarianFences with plantings",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::AgrarianFences {
                    pastures: vec![],
                    occupancy: None,
                    plantings: vec![grain_planting(2)],
                    baking: vec![],
                    fence_first: false,
                },
            },
        ),
        (
            "sow detail on a non-sow space",
            Action {
                space: Space::Farmland,
                detail: Detail::Sow {
                    plantings: vec![grain_planting(2)],
                    bake: 0,
                },
            },
        ),
    ];
    for (label, action) in constrained {
        assert!(
            !offers_on(&action),
            "{label} must not open the A132 offer"
        );
    }
}

/// A132-unconditional-sow-boundary: Grain Utilization and Cultivation sow
/// actions open the offer; AgrarianFences is a substitute action, not a
/// qualifying unconditional sow.
#[test]
fn a132_unconditional_sow_boundary() {
    let qualifying = [
        (
            "GrainUtilization Sow",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![grain_planting(2)],
                    bake: 0,
                },
            },
        ),
        (
            "GrainUtilization SowDetailed",
            Action {
                space: Space::GrainUtilization,
                detail: Detail::SowDetailed {
                    plantings: vec![grain_planting(2)],
                    baking: vec![],
                },
            },
        ),
        (
            "Cultivation Cultivate",
            Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: None,
                    plantings: vec![grain_planting(2)],
                },
            },
        ),
        (
            "Cultivation CultivateTwo",
            Action {
                space: Space::Cultivation,
                detail: Detail::CultivateTwo {
                    cells: [1, 2],
                    plantings: vec![grain_planting(2)],
                },
            },
        ),
    ];
    for (label, action) in qualifying {
        let (decision, stage, _, _) =
            dispatch_as_actor(&action).unwrap_or_else(|| panic!("{label} must open A132"));
        assert_eq!(decision.player, 0);
        assert_eq!(stage, BeforeWorkStage::OtherPlayers);
        assert!(decision.a132_publican_offer().is_some());
    }

    let agrarian = Action {
        space: Space::GrainUtilization,
        detail: Detail::AgrarianFences {
            pastures: vec![],
            occupancy: None,
            plantings: vec![grain_planting(2)],
            baking: vec![],
            fence_first: false,
        },
    };
    assert!(
        !offers_on(&agrarian),
        "AgrarianFences replaces the Grain Utilization action and must not open A132"
    );
}

/// A132-no-grain-to-pay: an owner without grain opens no decision, and the
/// actor sows with its own stock.
#[test]
fn a132_no_grain_to_pay_opens_no_offer() {
    let mut game = publican_game(0, 1, 0, 1);
    let transition = game
        .apply_with_decisions(sow_action())
        .expect("no offer without grain");
    assert!(matches!(transition, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(
        game.public.players[1].supply.get(Good::Grain),
        0,
        "only the actor's own seed is spent"
    );
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

/// A132-before-sow-timing: the gift is available to the same sow (even when
/// the actor starts with 0 grain), invalid answers fail atomically without
/// losing the pending offer, and the headless one-shot path declines.
#[test]
fn a132_before_sow_timing_and_invalid_answers() {
    let mut game = publican_game(0, 1, 1, 0);
    let Transition::Paused(offer) = game.apply_with_decisions(sow_action()).expect("pauses")
    else {
        panic!("expected the A132 offer");
    };
    assert_eq!(offer.player, 0);
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 0);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0
        },
        "the sow waits before paying its seed"
    );

    for bad in [serde_json::json!({"accept": "yes"}), serde_json::json!({})] {
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom { payload: bad })
            .expect_err("malformed A132 answer must fail");
        assert!(err.contains("A132"), "precise refusal: {err}");
        assert!(
            game.pending()
                .is_some_and(|pending| pending.a132_publican_offer().is_some()),
            "the offer survives a rejected answer"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(game.public.players[1].supply.get(Good::Grain), 0);
        assert_eq!(
            game.public.players[1].farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "no partial sow before a valid answer"
        );
    }

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": true}),
        })
        .expect("accept gives the grain in time for the sow");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(
        game.public.players[0].supply.get(Good::Grain),
        0,
        "owner pays its grain"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "point is awarded before the sow resolves"
    );
    assert_eq!(
        game.public.players[1].supply.get(Good::Grain),
        0,
        "actor receives 1 then spends it as the seed"
    );
    assert_eq!(
        game.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        },
        "the transferred grain enabled the same sow"
    );

    // One-shot headless apply declines the optional offer and completes.
    let mut headless = publican_game(0, 1, 1, 1);
    headless
        .apply(sow_action())
        .expect("headless apply declines A132 and completes");
    assert!(!headless.has_pending());
    assert_eq!(headless.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(headless.public.players[0].bonus_points, 0);
    assert_eq!(
        headless.public.players[1].supply.get(Good::Grain),
        0
    );
    assert_eq!(
        headless.public.players[1].farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    );
}

/// A132 stays held out of the dealt pools while its printed definition stays
/// registered (the pool hold is intentional and unchanged).
#[test]
fn a132_definition_stays_out_of_dealt_pools() {
    assert!(
        verified_band_a_cards()
            .iter()
            .any(|card| card.id == "A132"),
        "the printed definition must stay registered"
    );
    for players in 2usize..=4 {
        assert!(
            crate::cards::card_set_for_game(players, true)
                .definition("A132")
                .is_none(),
            "A132 must stay held out of the {players}-player dealt pool"
        );
    }
}
