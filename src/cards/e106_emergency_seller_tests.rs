//! End-to-end tests for E106 急ぎの売り手 (Emergency Seller): the optional
//! on-play sale pauses on a Custom decision naming the shared family-size cap
//! and converts wood/clay at 2 food each and reed/stone at 3 food each.
use super::*;
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "E106";

fn inert_pad(id: impl Into<String>, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn e106_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("E106 definition in band E")
}

fn e106_game(seed: u64) -> Game {
    let mut definitions = vec![e106_definition()];
    let mut seat0_hand = vec![CARD.to_owned()];
    let mut seat1_hand = Vec::new();
    for i in 0..14 {
        let id = format!("E106_M_{i}");
        definitions.push(inert_pad(&id, CardKind::MinorImprovement));
        if i < 7 {
            seat0_hand.push(id);
        } else {
            seat1_hand.push(id);
        }
    }
    for i in 0..13 {
        let id = format!("E106_O_{i}");
        definitions.push(inert_pad(&id, CardKind::Occupation));
        if i < 6 {
            seat0_hand.push(id);
        } else {
            seat1_hand.push(id);
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        vec![seat0_hand, seat1_hand],
        0,
    )
    .expect("E106 scenario game setup")
}

fn seed_building(game: &mut Game, wood: u32, clay: u32, reed: u32, stone: u32) {
    let supply = &mut game.public.players[0].supply;
    supply.set(Good::Wood, wood);
    supply.set(Good::Clay, clay);
    supply.set(Good::Reed, reed);
    supply.set(Good::Stone, stone);
}

fn play_e106_via_lessons(game: &mut Game) -> Transition {
    game.public.active_player = 0;
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    })
    .expect("E106 Lessons play resolves or pauses on the sale decision")
}

/// Contract case E106-convert-mixed-materials / E106-cap-at-family-size: the
/// offer names the family-size cap and both rate tiers, and a mixed sale
/// inside the cap converts wood at 2 food and stone at 3 food.
#[test]
fn e106_paused_offer_and_mixed_sale_inside_the_family_cap() {
    let mut game = e106_game(106);
    seed_building(&mut game, 2, 1, 0, 1);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let transition = play_e106_via_lessons(&mut game);
    assert!(matches!(transition, Transition::Paused(_)));
    let pending = game.pending().expect("E106 sale decision must be paused");
    assert_eq!(pending.player, 0);
    assert!(matches!(
        &pending.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "E106" && payload["type"] == "e106_emergency_seller"
    ));
    let cap = pending.context["cap"].as_u64().expect("cap in context");
    assert_eq!(cap, u64::from(game.public.players[0].family));
    let available = pending.context["available"]
        .as_array()
        .expect("available stock in context");
    let rate = |good: &str| {
        available
            .iter()
            .find(|entry| entry["good"] == good)
            .and_then(|entry| entry["food_each"].as_u64())
            .expect("listed good carries its food rate")
    };
    assert_eq!(rate("wood"), 2);
    assert_eq!(rate("clay"), 2);
    assert_eq!(rate("stone"), 3);
    assert!(
        !available.iter().any(|entry| entry["good"] == "reed"),
        "goods absent from the supply are not offered"
    );

    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "type": "e106_emergency_seller", "sell": { "wood": 1, "stone": 1 } }),
    })
    .expect("mixed sale inside the cap resolves");
    let player = &game.public.players[0];
    assert_eq!(player.supply.get(Good::Wood), 1);
    assert_eq!(player.supply.get(Good::Stone), 0);
    assert_eq!(player.supply.get(Good::Food), food_before + 5);
    assert!(!game.has_pending(), "the sale closes the decision");
}

/// Contract case E106-cap-at-family-size: a sale above the shared
/// family-size cap is refused and leaves the paused decision untouched.
#[test]
fn e106_refuses_a_sale_above_the_family_cap() {
    let mut game = e106_game(116);
    seed_building(&mut game, 2, 1, 0, 1);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let cap = game.public.players[0].family;
    assert_eq!(cap, 2);
    let _ = play_e106_via_lessons(&mut game);
    let result = game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "type": "e106_emergency_seller", "sell": { "wood": 2, "clay": 1 } }),
    });
    assert!(result.is_err(), "over-cap sale must be an error");
    let player = &game.public.players[0];
    assert_eq!(player.supply.get(Good::Wood), 2);
    assert_eq!(player.supply.get(Good::Clay), 1);
    assert_eq!(player.supply.get(Good::Food), food_before);
    assert!(game.has_pending(), "the refused answer keeps the decision");
}

/// Contract case E106-no-building-resources: with no building resource in
/// stock there is nothing to sell, so the play completes without an offer.
#[test]
fn e106_offers_nothing_without_building_resources() {
    let mut game = e106_game(126);
    seed_building(&mut game, 0, 0, 0, 0);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let transition = play_e106_via_lessons(&mut game);
    assert!(matches!(transition, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Food), food_before);
}

/// An empty sale is the printed "may" declined: no conversion and no stock
/// change. The headless default takes exactly this answer.
#[test]
fn e106_empty_sale_declines_and_is_the_headless_default() {
    let mut game = e106_game(136);
    seed_building(&mut game, 1, 0, 1, 0);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let _ = play_e106_via_lessons(&mut game);
    let pending = game.pending().expect("E106 sale decision must be paused");
    assert_eq!(
        pending.kind.default_resolution(),
        Some(PendingResolution::Custom {
            payload: serde_json::json!({ "type": "e106_emergency_seller", "sell": {} }),
        })
    );
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({ "type": "e106_emergency_seller", "sell": {} }),
    })
    .expect("an empty sale is a legal decline");
    let player = &game.public.players[0];
    assert_eq!(player.supply.get(Good::Wood), 1);
    assert_eq!(player.supply.get(Good::Reed), 1);
    assert_eq!(player.supply.get(Good::Food), food_before);
    assert!(!game.has_pending());
}
