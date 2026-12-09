//! Scenario tests for D070 わら肥料 (Straw Manure).
//!
//! Contract (`data/bga-card-specs/D070.json`, test cases
//! `D070-pay-grain-gain-vegetable` / `D070-decline` / `D070-insufficient-grain`):
//! minor improvement, no cost, prerequisite 「畑2」 (at least 2 field tiles),
//! printed points 0, passes to the left neighbour's hand. During each harvest's
//! field phase, BEFORE crops are taken, the owner may pay 1 grain from the
//! stock to place 1 vegetable on each of up to 2 fields that already stand a
//! vegetable crop (「収穫の畑フェイズが始まる前に、任意でストックの小麦1を
//! 支払い、野菜のある畑を最大2つまで選んで、それぞれの畑に野菜1つずつ置く」).
//! One grain covers the whole action; 0/1/2 fields are all legal.
//!
//! The effect is plan-driven via the 畑上農作物の直接操作・収穫ルール変更
//! mechanism (`FeedingPlan::d070_manure_fields`, executed in `Game::harvest`
//! before the per-player field-phase loop): the card itself carries no
//! automatic `CardEffect` for the manure, and the harvest policy builds the
//! plan from the observation. A plan the engine cannot execute (no printed
//! card, no grain to pay, a field without a standing vegetable crop, more
//! than two fields) errors loudly instead of resolving partially.

use agricola_re_ai::cards::{
    can_play, verified_band_d_cards, verified_basic_card_set, CardEffect, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Crop, Game, Observation, Player, Space, Tile};
use std::collections::BTreeSet;

fn band_d_set() -> CardSet {
    CardSet {
        definitions: verified_band_d_cards(),
    }
}

/// Round-4 harvest fixture (same pattern as `tests/d071_band_d.rs`): one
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

fn standing_vegetable_fields(player: &Player) -> Vec<usize> {
    (0..player.farm.len())
        .filter(|&cell| {
            matches!(
                player.farm[cell].tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining,
                } if remaining >= 1
            )
        })
        .collect()
}

/// A harvest policy that manures the fields the observation still shows
/// standing a vegetable crop — the shape a real policy uses for an owner of
/// D070. The observation is taken AFTER the preview field phase, so a field
/// that just yielded its last vegetable is no longer visible; the engine
/// re-checks every named field at execution.
struct ManurePolicy {
    max_fields: usize,
}

impl HarvestDetailPolicy for ManurePolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        let me = &obs.public.players[obs.player_id];
        if me.played_cards.iter().any(|c| c == "D070") && me.supply.grain >= 1 {
            plan.d070_manure_fields = standing_vegetable_fields(me)
                .into_iter()
                .take(self.max_fields)
                .collect();
        }
        plan
    }
}

/// A policy that unconditionally names the given fields for manuring — used
/// to show that an illegal plan (a field without a standing vegetable crop,
/// no grain to pay, or no printed card) errors loudly instead of resolving
/// partially.
struct BlindManurePolicy {
    fields: Vec<usize>,
}

impl HarvestDetailPolicy for BlindManurePolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        let _ = &obs.public.players[obs.player_id];
        plan.d070_manure_fields = self.fields.clone();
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
fn d070_definition_and_preset_exclusion() {
    let set = band_d_set();
    let card = set.definition("D070").expect("D070 registered in band_d");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: agricola_re_ai::cards::CardRequirement::MinimumFields(2),
            },
            CardEffect::PostPlayPassLeft,
        ]
    );

    let preset = verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition("D070").is_none(),
        "D070 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn d070_needs_two_fields_to_play() {
    let set = band_d_set();
    let card = set.definition("D070").unwrap();
    let mut p = Player::new(0, 0);
    assert!(!can_play(&set, card, &p, 0, 1), "no field yet");
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(!can_play(&set, card, &p, 0, 1), "one field is not enough");
    p.farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    assert!(can_play(&set, card, &p, 0, 1), "two fields admit the play");
}

#[test]
fn d070_passes_to_the_left_neighbors_hand() {
    let set = band_d_set();
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["D070".to_string()], vec![]],
        undealt: vec![],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    let mut market = vec![];
    let mut ctx = agricola_re_ai::card_zones::CardMoveCtx {
        cards: &mut cards,
        players: &mut players,
        improvement_market: &mut market,
    };
    agricola_re_ai::card_zones::play_from_hand(&mut ctx, 0, "D070").unwrap();
    agricola_re_ai::card_zones::handle_post_play_destination(&mut ctx, &set, 0, "D070", 2).unwrap();
    assert!(
        ctx.cards.hands[1].iter().any(|id| id == "D070"),
        "D070 must move to the left neighbour's hand in a 2p game"
    );
    assert!(!ctx.cards.hands[0].iter().any(|id| id == "D070"));
    assert!(!ctx.players[0].played_cards.iter().any(|id| id == "D070"));
}

// =========================================================================
// Harvest manure effect (plan-driven through the mechanism)
// =========================================================================

#[test]
fn d070_pay_grain_gains_vegetable_on_two_vegetable_fields() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D070"]);
    // Two vegetable fields with two goods each (both still stand a crop in
    // the post-yield observation) plus one grain field, and the single grain
    // the printed payment needs.
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    plant_field(&mut game, 0, 3, Crop::Vegetable, 2);
    plant_field(&mut game, 0, 4, Crop::Grain, 2);
    game.public.players[0].supply.grain = 1;

    game.apply_with_harvest_policy(day_laborer(), &ManurePolicy { max_fields: 2 })
        .unwrap();

    let p0 = &game.public.players[0];
    // 1 grain in stock - 1 manure payment + 1 from the grain field's yield.
    assert_eq!(p0.supply.grain, 1, "the single grain payment is made");
    // Each manured field gained one before the yields and then yielded one.
    assert_eq!(
        p0.supply.vegetable, 2,
        "both vegetable fields yield one vegetable"
    );
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        },
        "manure (+1) then the yield (-1) leaves the stack as it stood"
    );
    assert_eq!(
        p0.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2
        }
    );
    assert_eq!(
        p0.farm[4].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1
        },
        "the grain field is not a manure target and just yields"
    );
}

#[test]
fn d070_decline_keeps_the_grain_and_changes_nothing() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D070"]);
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    plant_field(&mut game, 0, 3, Crop::Vegetable, 2);
    game.public.players[0].supply.grain = 1;

    // The default policy declines: the manure route stays dormant.
    game.apply_with_harvest_policy(day_laborer(), &SimpleDecline)
        .unwrap();

    let p0 = &game.public.players[0];
    assert_eq!(p0.supply.grain, 1, "declining keeps the grain");
    assert_eq!(p0.supply.vegetable, 2, "only the normal yields happened");
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1
        }
    );
}

/// The default policy: an explicit decline stand-in so the dormant-route
/// assertion reads as a policy choice, not a missing plan.
struct SimpleDecline;
impl HarvestDetailPolicy for SimpleDecline {
    fn plan_feeding(&self, _: &Observation) -> FeedingPlan {
        FeedingPlan::default()
    }
}

#[test]
fn d070_insufficient_grain_is_rejected_loudly() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D070"]);
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    // No grain: a plan that still names the field is an engine/policy bug and
    // errors instead of silently declining.
    let res = game.apply_with_harvest_policy(day_laborer(), &BlindManurePolicy { fields: vec![2] });
    assert!(
        res.is_err(),
        "a manure plan without the grain to pay must error loudly"
    );
}

#[test]
fn d070_without_the_printed_card_resolves_nothing() {
    let mut game = round4_harvest_fixture();
    // No D070 in played_cards: the policy adds no entry (ownership gate).
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    game.public.players[0].supply.grain = 1;

    game.apply_with_harvest_policy(day_laborer(), &ManurePolicy { max_fields: 2 })
        .unwrap();

    let p0 = &game.public.players[0];
    assert_eq!(p0.supply.grain, 1, "no payment without the card");
    assert_eq!(
        p0.supply.vegetable, 1,
        "only the normal yield reached the supply"
    );
}

#[test]
fn d070_manure_without_the_printed_card_is_rejected() {
    let mut game = round4_harvest_fixture();
    plant_field(&mut game, 0, 2, Crop::Vegetable, 2);
    game.public.players[0].supply.grain = 1;
    let res = game.apply_with_harvest_policy(day_laborer(), &BlindManurePolicy { fields: vec![2] });
    assert!(
        res.is_err(),
        "a manure plan without the printed card must error loudly"
    );
}

#[test]
fn d070_grain_field_is_not_a_manure_target() {
    let mut game = round4_harvest_fixture();
    teleport_into_play(&mut game, 0, &["D070"]);
    plant_field(&mut game, 0, 2, Crop::Grain, 2);
    plant_field(&mut game, 0, 3, Crop::Vegetable, 2);
    game.public.players[0].supply.grain = 1;
    let res =
        game.apply_with_harvest_policy(day_laborer(), &BlindManurePolicy { fields: vec![2, 3] });
    assert!(
        res.is_err(),
        "only fields standing a vegetable crop may be manured"
    );
}

#[test]
fn d070_manure_fields_may_not_repeat_a_field_or_exceed_two() {
    // The plan validation rejects a repeated cell and a third field.
    let plan = FeedingPlan {
        d070_manure_fields: vec![2, 2],
        ..Default::default()
    };
    assert!(
        plan.validate().is_err(),
        "the same field cannot be named twice"
    );
    let plan = FeedingPlan {
        d070_manure_fields: vec![2, 3, 4],
        ..Default::default()
    };
    assert!(
        plan.validate().is_err(),
        "the printed cap is two fields per payment"
    );
}

#[test]
fn d070_manure_plan_serializes_and_stays_backward_compatible() {
    let plan = FeedingPlan {
        d070_manure_fields: vec![2, 3],
        ..Default::default()
    };
    let json = serde_json::to_string(&plan).unwrap();
    assert!(json.contains("d070_manure_fields"));
    let back: FeedingPlan = serde_json::from_str(&json).unwrap();
    assert_eq!(back.d070_manure_fields, plan.d070_manure_fields);
    assert!(plan.validate().is_ok());
    // `#[serde(default)]`: a pre-D070 plan JSON (no such key) still loads,
    // with the route dormant.
    let mut value = serde_json::to_value(FeedingPlan::default()).unwrap();
    value
        .as_object_mut()
        .expect("plan object")
        .remove("d070_manure_fields");
    let back: FeedingPlan = serde_json::from_value(value).unwrap();
    assert!(back.d070_manure_fields.is_empty());
}
