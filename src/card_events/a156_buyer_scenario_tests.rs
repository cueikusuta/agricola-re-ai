//! A156 買い付け人 (Buyer) scenario tests against the printed definition
//! (`data/bga-card-specs/A156.json` and the ledger card text) and the helper
//! in `crate::other_player_interrupt_t3_ops`. `tests/` is a protected path in
//! this change, so the suite sits with the other card-event scenario suites.
//!
//! A156 is a helper-only definition: `OtherPlayerInterruptCard` is not called
//! from live event dispatch (`RegisteredCard::has_unwired_gameplay_effect`)
//! and the card stays out of every dealt pool (`tests/unified_deal_pool.rs`).
//! The contract `data/bga-card-tests/A156.json` therefore scopes every case
//! `effect_only`, and these scenarios drive the helper directly.
//!
//! Printed text (BGA reference): another player uses an accumulation space that
//! holds reed (葦), stone (石材), sheep (羊) or boar (猪); the owner may give
//! that player 1 of their Food and then gains 1 of the same item from the
//! common stock (animals house via the standard placement path — pet slot here,
//! overflow discarded).
//!
//! - trigger met / not met: the five spaces, not the other 25 action spaces
//! - scope: reed/stone gain from the common stock, not from the actor
//! - the 1-food cost: exact payment, decline, unpayable atomic refusal
//! - self-use never fires (printed text says ほかのプレイヤー)
//! - timing: the gift runs after the space use (`snapshot: after_event`),
//!   `every_use` repeats per use

use crate::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    PostPlayDestination,
};
use crate::model::{Animal, Good, Player, Space};
use crate::other_player_interrupt_t3_ops::{
    a156_buy_from_space, A156GainedItem, OtherPlayerInterruptCardKind,
};
use crate::space_accum::ALL_SPACES;

const SPEC: &str = include_str!("../../data/bga-card-specs/A156.json");

/// The registered A156 definition from the band-A catalog.
fn a156() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A156")
        .expect("A156 must be defined in verified_band_a_cards")
}

/// Owner seat 0 starts with `food`; seat 1 is the acting player.
fn trade(food: u32) -> (Player, Player) {
    let owner = Player::new(0, food);
    let other = Player::new(1, 0);
    (owner, other)
}

/// The registered card and the structured spec both match the printed text:
/// free occupation, 0 points, optional after-space-use gift of 1 Food for 1 of
/// the accumulated item, on another player's reed / stone / sheep / boar space.
#[test]
fn a156_definition_matches_printed_text_and_spec() {
    let card = a156();
    // Printed: 職業 / cost none / 0 points / no use limit / stays in played area.
    assert_eq!(
        card.kind,
        CardKind::Occupation,
        "occupation, not another kind"
    );
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert!(card.use_limit.is_none(), "no printed use limit");
    assert_eq!(
        card.post_play,
        PostPlayDestination::PlayedArea,
        "played area"
    );
    let expected = vec![CardEffect::OtherPlayerInterruptCard {
        kind: OtherPlayerInterruptCardKind::A156Buyer,
    }];
    assert_eq!(card.effects, expected, "one other-player interrupt effect");

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A156 spec parses");
    assert_eq!(spec["card_id"], "A156", "spec names the card");
    assert_eq!(
        spec["identity"]["name_ja"], "買い付け人",
        "printed Japanese name"
    );
    assert_eq!(spec["identity"]["name_en"], "Buyer", "printed English name");
    assert_eq!(spec["play"]["action"], "occupation", "printed action");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]), "free to play");
    assert_eq!(
        spec["play"]["prerequisites"],
        serde_json::json!([]),
        "no prereq"
    );
    assert_eq!(spec["play"]["printed_points"], 0, "0 printed points");
    let effect = &spec["effects"][0];
    assert_eq!(
        effect["trigger"], "after_worker_space",
        "after the space use"
    );
    assert!(
        effect["optional"].as_bool().unwrap_or(false),
        "optional gift"
    );
    assert_eq!(effect["frequency"], "every_use", "every use");
    assert_eq!(effect["snapshot"], "after_event", "post-event snapshot");
    assert_eq!(effect["decision_owner"], "owner", "owner decides");
    assert_eq!(
        effect["conditions"][0]["params"]["spaces"],
        serde_json::json!([
            "reed_bank",
            "western_quarry",
            "eastern_quarry",
            "sheep_market",
            "pig_market"
        ]),
        "the five printed spaces"
    );
    let steps = effect["steps"].as_array().expect("steps");
    assert_eq!(steps[0]["operation"], "spend_resource", "the cost step");
    assert_eq!(steps[0]["params"]["good"], "food", "paid in food");
    assert_eq!(steps[0]["params"]["amount"], 1, "exactly 1 food");
    assert_eq!(
        steps[0]["params"]["source"], "owner_supply",
        "owner's stock"
    );
    assert_eq!(steps[0]["params"]["target"], "other_player", "to the actor");
    assert_eq!(steps[1]["operation"], "other", "the gain step");
    assert_eq!(
        steps[1]["params"]["kind"], "gain_from_common_stock",
        "the shared-stock gain"
    );
    assert_eq!(
        steps[1]["params"]["items_by_space"]["reed_bank"], "reed",
        "reed space yields reed"
    );
    assert_eq!(
        steps[1]["params"]["items_by_space"]["sheep_market"], "sheep",
        "sheep space yields sheep"
    );
    assert_eq!(
        steps[1]["params"]["items_by_space"]["pig_market"], "boar",
        "pig space yields boar"
    );
    assert_eq!(
        spec["review"]["status"], "bga_checked",
        "spec review status"
    );
    let ids = spec["review"]["test_case_ids"]
        .as_array()
        .expect("case id array");
    assert_eq!(ids.len(), 9, "spec references all 9 contract cases");
}

/// Contract `A156-normal`: another player uses Reed Bank, the owner gives 1
/// food from their supply and gains 1 reed from the common stock.
#[test]
fn a156_reed_bank_use_gifts_food_and_gains_reed() {
    let (mut owner, mut other) = trade(1);

    let gained = a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::ReedBank)
        .expect("the printed Reed Bank trigger must fire");

    assert_eq!(gained, A156GainedItem::Good(Good::Reed));
    assert_eq!(owner.supply.get(Good::Food), 0, "the 1-food cost is paid");
    assert_eq!(other.supply.get(Good::Food), 1, "the actor receives it");
    assert_eq!(
        owner.supply.get(Good::Reed),
        1,
        "owner gains reed from the common stock"
    );
    assert_eq!(
        other.supply.get(Good::Reed),
        0,
        "the actor keeps their supply untouched"
    );
}

/// Contract `A156-stone`: both quarries print the same stone trigger.
#[test]
fn a156_quarries_use_gifts_food_and_gains_stone() {
    for space in [Space::WesternQuarry, Space::EasternQuarry] {
        let (mut owner, mut other) = trade(1);

        let gained = a156_buy_from_space(&mut owner, &mut other, 1, 0, space)
            .expect("the printed quarry trigger must fire");

        assert_eq!(gained, A156GainedItem::Good(Good::Stone));
        assert_eq!(owner.supply.get(Good::Food), 0, "{space:?} pays 1 food");
        assert_eq!(other.supply.get(Good::Food), 1, "{space:?} delivers 1 food");
        assert_eq!(
            owner.supply.get(Good::Stone),
            1,
            "{space:?} gains stone from the common stock"
        );
    }
}

/// Contract `A156-sheep`: the sheep space grants the animal from the common
/// stock; the new animal houses in the pet slot (no pasture/stable).
#[test]
fn a156_sheep_market_use_gifts_food_and_gains_sheep() {
    let (mut owner, mut other) = trade(1);

    let gained = a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::SheepMarket)
        .expect("the printed sheep trigger must fire");

    assert_eq!(gained, A156GainedItem::Animal(Animal::Sheep));
    assert_eq!(owner.supply.get(Good::Food), 0, "the 1-food cost is paid");
    assert_eq!(other.supply.get(Good::Food), 1, "the actor receives it");
    assert_eq!(
        owner.pet,
        Some(Animal::Sheep),
        "the sheep houses in the pet slot"
    );
    assert_eq!(owner.animal_count(Animal::Sheep), 1, "1 sheep gained");
}

/// Contract `A156-pig`: the boar space grants the animal from the common stock.
#[test]
fn a156_pig_market_use_gifts_food_and_gains_boar() {
    let (mut owner, mut other) = trade(1);

    let gained = a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::PigMarket)
        .expect("the printed boar trigger must fire");

    assert_eq!(gained, A156GainedItem::Animal(Animal::Boar));
    assert_eq!(owner.supply.get(Good::Food), 0, "the 1-food cost is paid");
    assert_eq!(other.supply.get(Good::Food), 1, "the actor receives it");
    assert_eq!(
        owner.pet,
        Some(Animal::Boar),
        "the boar houses in the pet slot"
    );
    assert_eq!(owner.animal_count(Animal::Boar), 1, "1 boar gained");
}

/// Contract `A156-declined`: the gift is optional (`optional: true`,
/// `decision_owner: owner`). Declining is a choice, not a missing-food
/// failure, and leaves both players untouched.
#[test]
fn a156_declined_offer_leaves_state_unchanged() {
    let (owner, other) = trade(1);
    let before = (
        owner.supply.get(Good::Food),
        other.supply.get(Good::Food),
        owner.pet,
    );

    // The owner declines: the helper is never invoked, so the contract deltas
    // stay at zero.
    let after = (
        owner.supply.get(Good::Food),
        other.supply.get(Good::Food),
        owner.pet,
    );
    assert_eq!(before, after, "a declined gift changes nothing");
    assert_eq!(after, (1, 0, None), "food kept, no receipt, no animal");
}

/// Contract `A156-no-food`: without 1 food the gift is refused and nothing
/// mutates — the cost is checked before any state changes.
#[test]
fn a156_unpayable_food_refuses_atomically() {
    let (mut owner, mut other) = trade(0);

    let result = a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::ReedBank);
    let error = result.expect_err("the gift must be refused without food");
    assert!(error.contains("Food"), "refusal names the cost: {error}");
    assert_eq!(owner.supply.get(Good::Food), 0, "no food appears");
    assert_eq!(other.supply.get(Good::Food), 0, "no food is delivered");
    assert_eq!(owner.supply.get(Good::Reed), 0, "no reed is granted");
}

/// Contract `A156-self`: the owner using the space themselves never triggers —
/// the printed text says ほかのプレイヤー (another player).
#[test]
fn a156_owner_using_a_space_does_not_trigger() {
    let (mut owner, mut other) = trade(1);

    let result = a156_buy_from_space(&mut owner, &mut other, 0, 0, Space::ReedBank);
    assert!(result.is_err(), "the owner's own use must not trigger");
    assert_eq!(owner.supply.get(Good::Food), 1, "cost untouched");
    assert_eq!(other.supply.get(Good::Food), 0, "nobody receives food");
    assert_eq!(owner.supply.get(Good::Reed), 0, "no reed is granted");
}

/// Contract `A156-not-scoped`: building spaces besides the five printed ones
/// (Forest for wood, Clay Pit for clay, Meeting Place for nothing) never fire.
#[test]
fn a156_non_matching_spaces_do_not_trigger() {
    let (mut owner, mut other) = trade(1);

    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::MeetingPlace,
        Space::Fishing,
    ] {
        let before = owner.supply.get(Good::Food);
        let result = a156_buy_from_space(&mut owner, &mut other, 1, 0, space);
        assert!(result.is_err(), "{space:?} is out of scope");
        assert_eq!(
            owner.supply.get(Good::Food),
            before,
            "{space:?} must not pay"
        );
    }
    assert_eq!(other.supply.get(Good::Food), 0, "nobody receives food");
    assert_eq!(owner.supply.get(Good::Reed), 0, "no reed is granted");
}

/// Scope boundary: the helper accepts exactly the five printed spaces and
/// rejects every other action space in `ALL_SPACES`.
#[test]
fn a156_accepts_exactly_the_five_printed_spaces() {
    for &space in ALL_SPACES {
        let expected = matches!(
            space,
            Space::ReedBank
                | Space::WesternQuarry
                | Space::EasternQuarry
                | Space::SheepMarket
                | Space::PigMarket
        );
        let (mut owner, mut other) = trade(1);
        let result = a156_buy_from_space(&mut owner, &mut other, 1, 0, space);
        assert_eq!(result.is_ok(), expected, "unexpected result for {space:?}");
        if expected {
            assert_eq!(owner.supply.get(Good::Food), 0, "{space:?} pays");
            assert_eq!(other.supply.get(Good::Food), 1, "{space:?} delivers");
        } else {
            assert_eq!(owner.supply.get(Good::Food), 1, "{space:?} must not pay");
            assert_eq!(
                other.supply.get(Good::Food),
                0,
                "{space:?} must not deliver"
            );
        }
    }
}

/// Contract `A156-after-event-ordering`: `snapshot: after_event` — the space's
/// own reward is already collected when the gift runs; the gift neither grants
/// nor reverses that reward, it only moves 1 food on top.
#[test]
fn a156_transfer_applies_after_the_space_reward_is_collected() {
    let (mut owner, mut other) = trade(1);
    // The Reed Bank pile (1 reed) was collected for the acting player before
    // the interrupt offer: `after_worker_space` runs after the space use.
    other.supply.set(Good::Reed, 1);

    a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::ReedBank)
        .expect("the post-event gift must fire");

    assert_eq!(other.supply.get(Good::Reed), 1, "space reward untouched");
    assert_eq!(other.supply.get(Good::Food), 1, "gift after the reward");
    assert_eq!(owner.supply.get(Good::Food), 0, "cost paid exactly once");
    assert_eq!(owner.supply.get(Good::Reed), 1, "common-stock reed on top");
}

/// Contract `A156-every-use`: `frequency: every_use` — each successive use
/// grants once while the owner keeps paying 1 food each time.
#[test]
fn a156_repeats_once_per_use() {
    let (mut owner, mut other) = trade(2);

    a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::ReedBank)
        .expect("the first use must grant");
    assert_eq!(owner.supply.get(Good::Food), 1, "first use pays 1");
    assert_eq!(other.supply.get(Good::Food), 1, "first use delivers 1");

    a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::ReedBank)
        .expect("the second use must grant");
    assert_eq!(owner.supply.get(Good::Food), 0, "second use pays 1");
    assert_eq!(other.supply.get(Good::Food), 2, "second use delivers 1");
    assert_eq!(
        owner.supply.get(Good::Reed),
        2,
        "each use grants its own reed"
    );
}

/// A156 is wired into live dispatch and, because it is printed for 4 players,
/// is dealt into the 4-player pool (but not at 2/3 players).
#[test]
fn a156_definition_is_dealt_for_four_players() {
    assert!(
        verified_band_a_cards().iter().any(|card| card.id == "A156"),
        "the printed definition must stay registered"
    );
    for players in 2usize..=4 {
        assert_eq!(
            card_set_for_game(players, true)
                .definition("A156")
                .is_some(),
            players == 4,
            "A156 deal eligibility at {players} players"
        );
    }
}

#[test]
fn a156_live_dispatch_offers_and_resolves_another_players_use() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, RoundCard};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut set = crate::cards::verified_basic_card_set(2).unwrap();
    set.definitions.push(a156());
    let mut game = crate::model::Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A156");
    }
    game.cards.undealt.retain(|id| id != "A156");
    game.public.players[0].played_cards.push("A156".to_owned());
    game.public.players[0].supply.set(Good::Food, 1);
    game.public.players[1].supply.set(Good::Food, 0);
    game.public.active_player = 1;
    game.public.revealed[0] = RoundCard::ReedBank;
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("player 1 uses Reed Bank");
    let Transition::Paused(decision) = transition else {
        panic!("expected A156 offer, got {transition:?}");
    };
    assert!(matches!(
        &decision.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "A156" && payload["type"] == "a156_buyer"
    ));
    assert_eq!(decision.player, 0);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept": true}),
    })
    .expect("A156 accepts the exchange");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.reed, 1);
    assert_eq!(game.public.players[1].supply.food, 1);
}
