//! A030 パン焼き天板 (Baking Sheet) regression tests.
//!
//! Spec `data/bga-card-specs/A030.json`: minor improvement, no cost, printed
//! 0 points; playable only when the owner has no grain field
//! (`grain_field_count` n=0); printed effect `after_bake_bread`
//! (`optional: true`, `frequency: every_use`, `duration: permanent`,
//! `decision_owner: owner`): spend exactly 1 grain to gain 2 food and
//! 1 bonus point.
//!
//! Contract cases: `data/bga-card-tests/A030.json` — `A030-normal` (grain 1 ->
//! grain -1, food +2, points +1) and `A030-not-triggered` (grain 0 -> no
//! change).
//!
//! The printed trigger is `after_bake_bread` with `conditions: []`, i.e. every
//! Bake Bread action — not A063's `round_after_harvest` window. A063 keeps its
//! printed gate in its own condition arm, so
//! [`a030_fires_every_round_while_a063_keeps_its_round_gate`] pins both sides.
//!
//! Owning test: the status checker treats a `#[test] fn a030_*` name as A030's
//! regression test, and `tests/` is not modified by this change.
use super::*;
use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet, CardState};
use crate::model::{Crop, Good, Player, Space, Tile};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_a030() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A030")
            .collect(),
    }
}

fn a030_definition() -> CardDefinition {
    let set = set_with_a030();
    set.definition("A030")
        .expect("A030 must exist in band A")
        .clone()
}

/// Run one bake dispatch for a single owner at `round`.
///
/// Returns the pending decision the dispatcher raised (if any) and the
/// post-dispatch owner. `pause_permitted` mirrors the engine's post-work chain
/// flag (`allow_pause = true` for `apply_with_plans`, `false` on the one-shot
/// headless path).
fn dispatch_bake(
    set: &CardSet,
    player: &mut Player,
    round: u8,
    pause_permitted: bool,
) -> (Option<PendingDecision>, Player) {
    let mut cards = CardState::default();
    let mut players = vec![player.clone()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        pause_permitted,
    )
    .unwrap();
    (pending, players[0].clone())
}

/// Resolve the A030 `Custom` decision the way the engine does: confirm or
/// decline, then apply the payload through the shared resolver.
fn resolve_a030(decision: &PendingDecision, player: &mut Player, confirmed: bool) {
    let crate::pending::PendingKind::Custom { payload, .. } = &decision.kind else {
        panic!(
            "A030 must pause on a Custom decision, got {:?}",
            decision.kind
        );
    };
    // `validate_resolution` accepts any Custom/Custom pair; the confirmation
    // is the only field the resolver reads.
    decision
        .validate_resolution(&crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": confirmed }),
        })
        .unwrap();
    crate::card_events::apply_after_bake_optional_exchange_decision(payload, player, confirmed)
        .unwrap();
}

#[test]
fn a030_definition_matches_the_bga_spec() {
    let card = a030_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty(), "A030 prints no cost");
    assert_eq!(card.points, 0, "A030 prints 0 points");
    assert_eq!(
        card.post_play,
        crate::cards::PostPlayDestination::PlayedArea
    );
    // Exactly the printed pair: the "no grain field" prerequisite and the
    // optional bake exchange.
    assert_eq!(card.effects.len(), 2, "printed effects only: {card:?}");
    assert_eq!(
        card.effects[0],
        CardEffect::Prerequisite {
            rule: crate::cards::CardRequirement::MaximumCropFields {
                crop: Crop::Grain,
                max: 0,
            },
        }
    );
    assert_eq!(
        card.effects[1],
        CardEffect::AfterBakeOptionalExchange {
            give: Good::Grain,
            give_amount: 1,
            receive: Good::Food,
            receive_amount: 2,
            points: 1,
        }
    );
}

#[test]
fn a030_play_requires_no_grain_field() {
    let set = set_with_a030();
    let card = a030_definition();
    let mut player = Player::new(0, 0);
    // No fields at all: playable (the card costs nothing).
    assert!(crate::cards::can_play(&set, &card, &player, 1, 0));
    // A grain field makes the printed prerequisite false.
    player.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    assert!(
        !crate::cards::can_play(&set, &card, &player, 1, 0),
        "\"小麦畑がない\" must reject a grain field"
    );
    // A freshly plowed but unsown field is not a grain field.
    player.farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(crate::cards::can_play(&set, &card, &player, 2, 0));
    // A vegetable field is not a grain field.
    player.farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    assert!(crate::cards::can_play(&set, &card, &player, 3, 0));
    // A harvested field keeps its grain crop on the tile, so it still counts.
    player.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 0,
    };
    assert!(
        !crate::cards::can_play(&set, &card, &player, 4, 0),
        "an already-harvested grain field is still a grain field"
    );
}

/// Contract A030-normal: grain 1 -> grain -1, food +2, points +1 on a Bake
/// Bread action. The owner confirms the optional exchange through the paused
/// `Custom` decision.
#[test]
fn a030_normal_exchanges_one_grain_for_two_food_and_a_point() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 1;

    // Round 2 is NOT the round after a harvest round (harvest rounds are
    // 4/7/9/11/13/14), which pins the dispatcher gate removal: A030 prints
    // "each Bake Bread action", not A063's `round_after_harvest`.
    let (decision, mut after) = dispatch_bake(&set, &mut player, 2, true);
    let decision = decision.expect("an affordable A030 must offer the exchange");
    assert_eq!(
        after.supply.grain, 1,
        "the paused state must not pay before the choice"
    );
    assert_eq!(after.supply.food, 0);
    assert_eq!(after.bonus_points, 0);
    resolve_a030(&decision, &mut after, true);
    assert_eq!(after.supply.grain, 0, "A030-normal grain_delta -1");
    assert_eq!(after.supply.food, 2, "A030-normal food_delta +2");
    assert_eq!(after.bonus_points, 1, "A030-normal points_delta +1");
}

/// Contract A030-not-triggered: grain 0 -> grain/food/points delta 0. No
/// decision is raised at all, so the one-shot headless path cannot stall.
#[test]
fn a030_not_triggered_without_grain() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 0;

    let (decision, after) = dispatch_bake(&set, &mut player, 5, true);
    assert!(
        decision.is_none(),
        "an unpayable exchange must not raise a decision: {:?}",
        decision.map(|d| d.kind)
    );
    assert_eq!(after.supply.grain, 0);
    assert_eq!(after.supply.food, 0);
    assert_eq!(after.bonus_points, 0);
}

/// The owner may decline a trade they could afford: nothing moves.
#[test]
fn a030_declined_changes_nothing() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 2;

    let (decision, mut after) = dispatch_bake(&set, &mut player, 5, true);
    let decision = decision.expect("affordable exchange offers a decision");
    resolve_a030(&decision, &mut after, false);
    assert_eq!(after.supply.grain, 2, "a decline pays no grain");
    assert_eq!(after.supply.food, 0, "a decline gains no food");
    assert_eq!(after.bonus_points, 0, "a decline gains no point");
}

/// Only a genuine Bake Bread action opens the window: a harvest-field or
/// worker dispatch must not trade grain.
#[test]
fn a030_not_triggered_outside_a_bake_action() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 1;
    let mut cards = CardState::default();
    let mut players = vec![player.clone()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut accumulations = BTreeMap::new();
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        5,
        0,
        &BTreeSet::new(),
        &mut accumulations,
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        true,
        &mut BTreeMap::new(),
    )
    .unwrap();
    assert!(pending.is_none(), "A030 must not fire on a worker action");
    assert_eq!(players[0].supply.grain, 1);
    assert_eq!(players[0].supply.food, 0);
    assert_eq!(players[0].bonus_points, 0);
}

/// A dispatcher that cannot carry a pause (the >=2-trigger fallback and the
/// chosen-order executor that runs inside an existing resolution) takes the
/// printed trade inline instead of silently dropping it, and leaves no pending
/// decision behind. This is the path the one-shot AI / batch chain uses when a
/// second trigger shares the bake action.
#[test]
fn a030_inline_path_takes_the_trade_when_pause_is_not_permitted() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 1;

    let (decision, after) = dispatch_bake(&set, &mut player, 2, false);
    assert!(
        decision.is_none(),
        "a pause-less dispatch must not leave a decision behind"
    );
    assert_eq!(after.supply.grain, 0, "the inline path pays the grain");
    assert_eq!(after.supply.food, 2, "the inline path gains the food");
    assert_eq!(after.bonus_points, 1, "the inline path gains the point");

    // Without grain the same path changes nothing at all.
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 0;
    let (decision, after) = dispatch_bake(&set, &mut player, 2, false);
    assert!(decision.is_none());
    assert_eq!(after.supply.grain, 0);
    assert_eq!(after.supply.food, 0);
    assert_eq!(after.bonus_points, 0);
}

/// The paused decision carries the printed parameters in its `Custom` kind
/// payload (the phase scan overwrites `context` with its resume bookkeeping),
/// and records `confirmed: true` as the headless default so a caller that can
/// resolve only defaults still has a legal answer.
#[test]
fn a030_pending_payload_and_default_resolution() {
    let set = set_with_a030();
    let mut player = Player::new(0, 0);
    player.played_cards.push("A030".into());
    player.supply.grain = 1;

    let (decision, mut after) = dispatch_bake(&set, &mut player, 2, true);
    let decision = decision.expect("affordable exchange offers a decision");
    let crate::pending::PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        panic!("A030 must pause on a Custom decision");
    };
    assert_eq!(source_card, "A030");
    assert_eq!(
        payload.get("type").and_then(|v| v.as_str()),
        Some("after_bake_optional_exchange")
    );
    assert_eq!(
        payload.get("give_good").cloned(),
        Some(serde_json::json!(Good::Grain))
    );
    assert_eq!(
        payload.get("receive_good").cloned(),
        Some(serde_json::json!(Good::Food))
    );
    assert_eq!(payload.get("give_amount").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(
        payload.get("receive_amount").and_then(|v| v.as_u64()),
        Some(2)
    );
    assert_eq!(payload.get("points").and_then(|v| v.as_u64()), Some(1));

    let default = decision
        .kind
        .default_resolution()
        .expect("A030 must have a headless default");
    assert_eq!(
        default,
        crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        }
    );
    let crate::pending::PendingResolution::Custom {
        payload: resolution,
    } = &default
    else {
        panic!("unexpected default {default:?}");
    };
    crate::card_events::apply_after_bake_optional_exchange_decision(
        payload,
        &mut after,
        resolution
            .get("confirmed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    )
    .unwrap();
    assert_eq!(after.supply.grain, 0);
    assert_eq!(after.supply.food, 2);
    assert_eq!(after.bonus_points, 1);
}

/// The dispatcher gate is gone but A063's printed `round_after_harvest`
/// restriction still holds: A063 pays only in the round directly after a
/// harvest, while A030 pays in any round. Both are driven through the same
/// bake dispatch so the split cannot silently drift.
#[test]
fn a030_fires_every_round_while_a063_keeps_its_round_gate() {
    let mut definitions = verified_band_a_cards();
    definitions.extend(crate::cards::verified_extra_simple_cards());
    let set = CardSet { definitions };

    for round in 1u8..=14 {
        let round_after_harvest = round >= 2 && crate::model::HARVEST_ROUNDS.contains(&(round - 1));
        // A030: the trade is always available when grain is in stock.
        let mut player = Player::new(0, 0);
        player.played_cards.push("A030".into());
        player.supply.grain = 1;
        let (decision, mut after) = dispatch_bake(&set, &mut player, round, true);
        let decision = decision
            .unwrap_or_else(|| panic!("round {round}: an affordable A030 must offer the exchange"));
        resolve_a030(&decision, &mut after, true);
        assert_eq!(after.supply.grain, 0, "round {round}: A030 pays grain");
        assert_eq!(after.supply.food, 2, "round {round}: A030 gains food");
        assert_eq!(after.bonus_points, 1, "round {round}: A030 gains a point");

        // A063: the printed +3 food only in the round after a harvest.
        let mut player = Player::new(0, 0);
        player.played_cards.push("A063".into());
        let (_, after) = dispatch_bake(&set, &mut player, round, true);
        let expected = if round_after_harvest { 3 } else { 0 };
        assert_eq!(
            after.supply.food, expected,
            "round {round}: A063 must keep its round_after_harvest gate"
        );
    }
}
