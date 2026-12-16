//! Scenario tests for D071 植え替え (Changeover).
//!
//! Contract (`data/bga-card-specs/D071.json`, test cases
//! `D071-field-with-one-good-replant` / `D071-field-with-multiple-goods-no-effect`
//! / `D071-no-fields-with-one-good`): minor improvement, no cost, no
//! prerequisite, printed points 0, passes to the left neighbour's hand. Once
//! a harvest's field phase has yielded, a field left holding exactly ONE good
//! may be replanted: the owner discards that good and immediately performs
//! the Sow action on that field only (「その品物を捨てて、すぐにその畑に
//! だけ『種をまく』アクションができる」).
//!
//! The effect is plan-driven via the 畑上農作物の直接操作・収穫ルール変更
//! mechanism (`FeedingPlan::d071_replant_fields`, executed in
//! `Game::harvest` after the field-phase yields): the card itself carries no
//! automatic `CardEffect`, and the harvest policy builds the plan from the
//! post-field-phase observation.

use agricola_re_ai::cards::{
    can_play, verified_band_d_cards, verified_basic_card_set, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{D071Replant, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Crop, Game, Observation, Player, Space, Tile};
use std::collections::BTreeSet;

fn band_d_set() -> CardSet {
    CardSet {
        definitions: verified_band_d_cards(),
    }
}

/// Round-4 harvest fixture (same pattern as `tests/d006_d038_band_d.rs`): one
/// worker short of the quota so a single DayLaborer placement (+2 food, then
/// harvest field phase, then feeding -4 food for 2 family members) runs the
/// full production harvest through the public API.
fn round4_harvest_fixture() -> Game {
    let mut set = verified_basic_card_set(2).expect("2p base set");
    set.definitions.extend(verified_band_d_cards());
    let config = Config {
        players: 2,
        seed: 19,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game with band D cards");
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game
}

fn teleport_into_play(game: &mut Game, player_idx: usize, ids: &[&str]) {
    for id in ids {
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != id);
        }
        game.cards.undealt.retain(|c| c != id);
        game.public.players[player_idx]
            .played_cards
            .push((*id).to_string());
    }
}

fn plant_field(game: &mut Game, player_idx: usize, cell: usize, crop: Crop, remaining: u8) {
    game.public.players[player_idx].farm[cell].tile = Tile::Field {
        crop: Some(crop),
        remaining,
    };
}

/// A harvest policy that replants every field the post-field-phase
/// observation leaves holding exactly one good — the shape the real policy
/// uses for an owner of D071.
struct ReplantPolicy;

impl HarvestDetailPolicy for ReplantPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        let me = &obs.public.players[obs.player_id];
        if me.played_cards.iter().any(|c| c == "D071") {
            plan.d071_replant_fields = (0..me.farm.len())
                .filter(|&cell| {
                    matches!(
                        me.farm[cell].tile,
                        Tile::Field {
                            crop: Some(_),
                            remaining: 1
                        }
                    )
                })
                .map(|cell| D071Replant {
                    cell,
                    crop: Crop::Vegetable,
                })
                .collect();
        }
        plan
    }
}

/// A policy that unconditionally names one field for replanting — used to
/// show that an illegal plan (a field without exactly one good) errors
/// loudly instead of resolving partially.
struct BlindReplantPolicy {
    cell: usize,
}

impl HarvestDetailPolicy for BlindReplantPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        let me = &obs.public.players[obs.player_id];
        if me.played_cards.iter().any(|c| c == "D071") {
            plan.d071_replant_fields = vec![D071Replant {
                cell: self.cell,
                crop: Crop::Grain,
            }];
        }
        plan
    }
}

fn day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

// =========================================================================
// Definition
// =========================================================================

#[test]
fn d071_definition_and_preset_exclusion() {
    let set = band_d_set();
    let card = set.definition("D071").expect("D071 registered in band_d");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.effects, vec![CardEffect::PostPlayPassLeft]);

    let preset = verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition("D071").is_none(),
        "D071 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn d071_needs_no_cost_and_no_prerequisite() {
    let set = band_d_set();
    let card = set.definition("D071").unwrap();
    let p = Player::new(0, 0);
    assert!(can_play(&set, card, &p, 0, 0), "D071 is free to play");
}

// =========================================================================
// Harvest replant effect (plan-driven through the mechanism)
// =========================================================================

#[test]
fn d071_field_with_one_good_is_discarded_and_replanted() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D071"]);
    // A vegetable field with two goods: the field phase yields one, leaving
    // exactly one good standing — the D071 state.
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    game.public.players[0].supply.vegetable = 1;

    game.apply_with_harvest_policy(day_laborer(), &ReplantPolicy)
        .unwrap();

    let p0 = &game.public.players[0];
    // The yield (+1) and the paid seed (-1) net to the one held seed.
    assert_eq!(p0.supply.vegetable, 1);
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        },
        "the discarded good left the farm and one vegetable seed grew into the sow yield"
    );
}

#[test]
fn d071_field_with_multiple_goods_is_not_replanted() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D071"]);
    // Three goods: the field phase yields one, leaving two — not the
    // "exactly one good" state, so the effect never applies.
    plant_field(&mut game, 0, 2, Crop::Vegetable, 3);
    game.public.players[0].supply.vegetable = 1;

    game.apply_with_harvest_policy(day_laborer(), &ReplantPolicy)
        .unwrap();

    let p0 = &game.public.players[0];
    assert_eq!(
        p0.supply.vegetable, 2,
        "only the normal yield reached the supply; no seed was paid"
    );
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        },
        "no field held exactly one good, so nothing was replanted"
    );
}

#[test]
fn d071_without_the_printed_card_resolves_nothing() {
    let mut game = round4_harvest_fixture();
    // No D071 in played_cards: the policy adds no entry (ownership gate).
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    game.public.players[0].supply.vegetable = 1;

    game.apply_with_harvest_policy(day_laborer(), &ReplantPolicy)
        .unwrap();

    let p0 = &game.public.players[0];
    assert_eq!(
        p0.supply.vegetable, 2,
        "only the normal yield; no seed was paid"
    );
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        },
        "the last good stays standing for the next harvest"
    );
}

#[test]
fn d071_replant_of_a_field_without_one_good_is_rejected() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D071"]);
    plant_field(&mut game, 0, 2, Crop::Vegetable, 3);
    game.public.players[0].supply.grain = 1;

    let res = game.apply_with_harvest_policy(day_laborer(), &BlindReplantPolicy { cell: 2 });
    assert!(
        res.is_err(),
        "a plan naming a field with two goods must error loudly"
    );
}

#[test]
fn d071_replant_plan_serializes_and_stays_backward_compatible() {
    // The durable plan round-trips with the crop choice.
    let plan = FeedingPlan {
        d071_replant_fields: vec![D071Replant {
            cell: 2,
            crop: Crop::Grain,
        }],
        ..Default::default()
    };
    let json = serde_json::to_string(&plan).unwrap();
    assert!(json.contains("d071_replant_fields"));
    let back: FeedingPlan = serde_json::from_str(&json).unwrap();
    assert_eq!(back.d071_replant_fields, plan.d071_replant_fields);
    assert!(plan.validate().is_ok());

    // `#[serde(default)]`: a pre-D071 plan JSON (no such key) still loads,
    // with the route dormant.
    let mut value = serde_json::to_value(FeedingPlan::default()).unwrap();
    value
        .as_object_mut()
        .expect("plan object")
        .remove("d071_replant_fields");
    let back: FeedingPlan = serde_json::from_value(value).unwrap();
    assert!(back.d071_replant_fields.is_empty());
}
