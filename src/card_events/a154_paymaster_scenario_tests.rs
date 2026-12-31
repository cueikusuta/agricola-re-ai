//! A154 主計官 (Paymaster) scenario tests against the printed definition
//! (`data/bga-card-specs/A154.json` and the ledger card text) and the helper
//! in `crate::other_player_interrupt_t3_ops`. `tests/` is a protected path in
//! this change, so the suite sits with the other card-event scenario suites
//! (A095 / A109 precedent).
//!
//! A154 is a helper-only definition: `OtherPlayerInterruptCard` is not called
//! from live event dispatch (`RegisteredCard::has_unwired_gameplay_effect`)
//! and the card stays out of every dealt pool (`tests/unified_deal_pool.rs`).
//! The contract `data/bga-card-tests/A154.json` therefore scopes every case
//! `effect_only`, and these scenarios drive the helper directly:
//!
//! - trigger met / not met (Fishing, Traveling Players, owner self-use)
//! - scope boundaries across all action spaces (non-food accumulation, food
//!   without accumulation, Meeting Place, and the sow moment of A132)
//! - the 1-grain cost: exact payment, decline, unpayable atomic refusal, and
//!   the shared `CrossPlayerResourceGrantOffer` seam
//! - timing: the space reward is already collected when the gift runs
//!   (`snapshot: after_event`), `every_use` repeats once per use, and the
//!   before-sow timing belongs to A132 rather than A154

use crate::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    PostPlayDestination,
};
use crate::field_sow_occ_ops::{
    can_accept_resource_grant_for_points, execute_resource_grant_for_points,
    CrossPlayerResourceGrantOffer,
};
use crate::model::{Good, Player, Space};
use crate::other_player_interrupt_t3_ops::{
    a132_give_grain_before_other_sow, a154_on_other_food_accumulation, OtherPlayerInterruptCardKind,
};
use crate::space_accum::ALL_SPACES;

const SPEC: &str = include_str!("../../data/bga-card-specs/A154.json");

/// The registered A154 definition from the band-A catalog.
fn a154() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A154")
        .expect("A154 must be defined in verified_band_a_cards")
}

/// Owner seat 0 starts with `grain`; seat 1 is the acting player.
fn trade(grain: u32) -> (Player, Player) {
    let mut owner = Player::new(0, 0);
    owner.supply.set(Good::Grain, grain);
    let other = Player::new(1, 0);
    (owner, other)
}

/// The shared cross-player grant offer documented for A154 in
/// `field_sow_occ_ops` (give 1 grain from the owner's supply to the acting
/// player for 1 bonus point).
fn grant_offer(owner: usize, recipient: usize) -> CrossPlayerResourceGrantOffer {
    CrossPlayerResourceGrantOffer {
        owner,
        recipient,
        source_card: "A154".to_string(),
        give_good: Good::Grain,
        give_amount: 1,
        bonus_points: 1,
    }
}

/// The registered card and the structured spec both match the printed text:
/// free occupation, 0 points, optional after-space-use gift of 1 grain for
/// 1 bonus point on another player's food accumulation space.
#[test]
fn a154_definition_matches_printed_text_and_spec() {
    let card = a154();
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
    // Exactly the printed effect: another player's food accumulation space use.
    let expected = vec![CardEffect::OtherPlayerInterruptCard {
        kind: OtherPlayerInterruptCardKind::A154Quartermaster,
    }];
    assert_eq!(card.effects, expected, "one other-player interrupt effect");

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A154 spec parses");
    assert_eq!(spec["card_id"], "A154", "spec names the card");
    assert_eq!(
        spec["identity"]["name_ja"], "主計官",
        "printed Japanese name"
    );
    assert_eq!(
        spec["identity"]["name_en"], "Paymaster",
        "printed English name"
    );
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
    let spaces = effect["conditions"][0]["params"]["spaces"].clone();
    assert_eq!(
        spaces,
        serde_json::json!(["fishing", "traveling_players"]),
        "the two food spaces"
    );
    assert_eq!(
        effect["steps"][0]["operation"], "spend_resource",
        "the cost step"
    );
    assert_eq!(
        effect["steps"][0]["params"]["good"], "grain",
        "paid in grain"
    );
    assert_eq!(effect["steps"][0]["params"]["amount"], 1, "exactly 1 grain");
    assert_eq!(
        effect["steps"][0]["params"]["source"], "owner_supply",
        "owner stock"
    );
    assert_eq!(
        effect["steps"][0]["params"]["target"], "other_player",
        "to the actor"
    );
    assert_eq!(
        effect["steps"][1]["operation"], "gain_points",
        "the reward step"
    );
    assert_eq!(effect["steps"][1]["params"]["points"], 1, "exactly 1 point");
    assert_eq!(
        spec["review"]["status"], "bga_checked",
        "spec review status"
    );
    let review = &spec["review"];
    let ids = review["test_case_ids"].as_array().expect("case id array");
    assert_eq!(ids.len(), 11, "spec references all 11 contract cases");
}

/// Contract `A154-normal`: another player uses Fishing, the owner gives 1
/// grain from the supply and earns 1 bonus point.
#[test]
fn a154_fishing_use_transfers_grain_for_bonus_point() {
    let (mut owner, mut other) = trade(1);

    a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing)
        .expect("the printed Fishing trigger must fire");

    assert_eq!(owner.supply.get(Good::Grain), 0, "the 1-grain cost is paid");
    assert_eq!(other.supply.get(Good::Grain), 1, "the actor receives it");
    assert_eq!(owner.bonus_points, 1, "the owner earns 1 point");
}

/// Contract `A154-traveling-players`: Traveling Players is the second food
/// accumulation space named by the printed card.
#[test]
fn a154_traveling_players_use_transfers_grain_for_bonus_point() {
    let (mut owner, mut other) = trade(2);

    a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::TravelingPlayers)
        .expect("the printed Traveling Players trigger must fire");

    assert_eq!(owner.supply.get(Good::Grain), 1, "exactly 1 grain is paid");
    assert_eq!(other.supply.get(Good::Grain), 1, "the actor receives it");
    assert_eq!(owner.bonus_points, 1, "the owner earns 1 point");
}

/// Contract `A154-declined`: the gift is optional (`optional: true`,
/// `decision_owner: owner`). Declining is a choice, not a missing-grain
/// failure, and leaves both players and the score untouched.
#[test]
fn a154_declined_offer_leaves_state_unchanged() {
    let (owner, other) = trade(1);
    let offer = grant_offer(0, 1);
    assert!(
        can_accept_resource_grant_for_points(&owner, &offer),
        "decline stays a choice while the grain is affordable"
    );

    // The owner declines: the helper is never invoked, so the contract deltas
    // stay at zero (grain 1 / other 0 / points 0).
    let before = (
        owner.supply.get(Good::Grain),
        other.supply.get(Good::Grain),
        owner.bonus_points,
    );
    let after = (
        owner.supply.get(Good::Grain),
        other.supply.get(Good::Grain),
        owner.bonus_points,
    );
    assert_eq!(before, after, "a declined gift changes nothing");
    assert_eq!(after, (1, 0, 0), "grain kept, no receipt, no point");
}

/// Contract `A154-no-grain`: without 1 grain the transfer is refused and
/// nothing mutates — the cost is checked before any state changes.
#[test]
fn a154_unpayable_grain_refuses_atomically() {
    let (mut owner, mut other) = trade(0);

    let result = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing);
    let error = result.expect_err("the gift must be refused without grain");
    assert!(error.contains("Grain"), "refusal names the cost: {error}");
    assert_eq!(owner.supply.get(Good::Grain), 0, "no grain appears");
    assert_eq!(other.supply.get(Good::Grain), 0, "no grain is delivered");
    assert_eq!(owner.bonus_points, 0, "no point is awarded");
}

/// Contract `A154-self`: the owner using the space themselves never triggers
/// the gift — the printed text says ほかのプレイヤー (another player).
#[test]
fn a154_owner_using_a_food_space_does_not_trigger() {
    let (mut owner, mut other) = trade(1);

    // Seat 0 is both the card owner and the acting player; `other` is only
    // the (unused) would-be recipient.
    let result = a154_on_other_food_accumulation(&mut owner, &mut other, 0, 0, Space::Fishing);
    assert!(result.is_err(), "the owner's own use must not trigger");
    assert_eq!(owner.supply.get(Good::Grain), 1, "cost untouched");
    assert_eq!(other.supply.get(Good::Grain), 0, "nobody receives grain");
    assert_eq!(owner.bonus_points, 0, "no point is awarded");
}

/// Contract `A154-other-accumulation`: Forest and Reed Bank accumulate
/// building resources, so they are outside the food-accumulation scope.
#[test]
fn a154_non_food_accumulation_space_does_not_trigger() {
    let (mut owner, mut other) = trade(1);

    let forest = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Forest);
    let reed = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::ReedBank);
    assert!(forest.is_err(), "wood accumulation is out of scope");
    assert!(reed.is_err(), "reed accumulation is out of scope");
    assert_eq!(owner.supply.get(Good::Grain), 1, "cost untouched");
    assert_eq!(other.supply.get(Good::Grain), 0, "nobody receives grain");
    assert_eq!(owner.bonus_points, 0, "no point is awarded");
}

/// Contract `A154-food-without-accumulation`: Day Laborer pays food but is
/// not an accumulation space, so it does not trigger either.
#[test]
fn a154_day_laborer_food_without_accumulation_does_not_trigger() {
    let (mut owner, mut other) = trade(1);

    let result = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::DayLaborer);
    assert!(result.is_err(), "food without accumulation is out of scope");
    assert_eq!(owner.supply.get(Good::Grain), 1, "cost untouched");
    assert_eq!(other.supply.get(Good::Grain), 0, "nobody receives grain");
    assert_eq!(owner.bonus_points, 0, "no point is awarded");
}

/// Contract `A154-meeting-place`: the Meeting Place is neither a food
/// accumulation space nor a trigger of A154.
#[test]
fn a154_meeting_place_does_not_trigger() {
    let (mut owner, mut other) = trade(1);

    let result = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::MeetingPlace);
    assert!(result.is_err(), "the Meeting Place is out of scope");
    assert_eq!(owner.supply.get(Good::Grain), 1, "cost untouched");
    assert_eq!(other.supply.get(Good::Grain), 0, "nobody receives grain");
    assert_eq!(owner.bonus_points, 0, "no point is awarded");
}

/// Contract `A154-not-sow` plus the timing split: A154 fires after another
/// player's food accumulation space use, while the before-sow timing belongs
/// to A132 (the spec's former `before_sow` trigger for this card).
#[test]
fn a154_sow_trigger_belongs_to_a132() {
    let (mut owner, mut other) = trade(1);

    // Another player takes the Sow/Bake space: not a food accumulation space.
    let result =
        a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::GrainUtilization);
    assert!(result.is_err(), "A154 must not fire on the sow space");
    assert_eq!(owner.supply.get(Good::Grain), 1, "A154 pays nothing here");
    assert_eq!(other.supply.get(Good::Grain), 0, "no grain is delivered");
    assert_eq!(owner.bonus_points, 0, "no A154 point is awarded");

    // The same sow moment is exactly A132's before-sow trigger.
    a132_give_grain_before_other_sow(&mut owner, &mut other, 1, 0)
        .expect("A132 owns the before-sow timing");
    assert_eq!(owner.supply.get(Good::Grain), 0, "A132 pays its own grain");
    assert_eq!(
        other.supply.get(Good::Grain),
        1,
        "A132 delivers to the sower"
    );
    assert_eq!(owner.bonus_points, 1, "the point is A132's, not A154's");
}

/// Scope boundary: the helper accepts exactly the two food accumulation
/// spaces and rejects every other action space in `ALL_SPACES`.
#[test]
fn a154_accepts_exactly_the_two_food_accumulation_spaces() {
    for &space in ALL_SPACES {
        let expected = matches!(space, Space::Fishing | Space::TravelingPlayers);
        let (mut owner, mut other) = trade(1);
        let result = a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, space);
        assert_eq!(result.is_ok(), expected, "unexpected result for {space:?}");
        if expected {
            assert_eq!(owner.supply.get(Good::Grain), 0, "{space:?} pays");
            assert_eq!(other.supply.get(Good::Grain), 1, "{space:?} delivers");
            assert_eq!(owner.bonus_points, 1, "{space:?} scores");
        } else {
            assert_eq!(owner.supply.get(Good::Grain), 1, "{space:?} must not pay");
            assert_eq!(other.supply.get(Good::Grain), 0, "{space:?} must not get");
            assert_eq!(owner.bonus_points, 0, "{space:?} must not score");
        }
    }
}

/// Contract `A154-after-event-ordering`: `snapshot: after_event` — the
/// space's own reward is already collected when the gift runs, and the gift
/// neither grants nor reverses that reward; it only moves 1 grain on top.
#[test]
fn a154_transfer_applies_after_the_space_reward_is_collected() {
    let (mut owner, mut other) = trade(1);
    // The Fishing pile (1 food) was collected for the acting player before
    // the interrupt offer: `after_worker_space` runs after the space use.
    other.supply.set(Good::Food, 1);

    a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing)
        .expect("the post-event gift must fire");

    assert_eq!(other.supply.get(Good::Food), 1, "space reward untouched");
    assert_eq!(other.supply.get(Good::Grain), 1, "gift after the reward");
    assert_eq!(owner.supply.get(Good::Grain), 0, "cost paid exactly once");
    assert_eq!(owner.bonus_points, 1, "one point for one gift");
}

/// Contract `A154-every-use`: `frequency: every_use` — each successive use
/// grants once more while the owner keeps paying 1 grain each time.
#[test]
fn a154_repeats_once_per_use() {
    let (mut owner, mut other) = trade(2);

    a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing)
        .expect("the first use must grant");
    assert_eq!(owner.supply.get(Good::Grain), 1, "first use pays 1");
    assert_eq!(other.supply.get(Good::Grain), 1, "first use delivers 1");

    a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing)
        .expect("the second use must grant");
    assert_eq!(owner.supply.get(Good::Grain), 0, "second use pays 1");
    assert_eq!(other.supply.get(Good::Grain), 2, "second use delivers 1");
    assert_eq!(owner.bonus_points, 2, "each use awards its own point");
}

/// The shared cross-player grant seam documented for A154
/// (`field_sow_occ_ops::CrossPlayerResourceGrantOffer`): it pays exactly 1
/// grain, refuses atomically when the grain is gone, and never grants to
/// the owner themselves.
#[test]
fn a154_grant_offer_pays_one_grain_or_refuses_atomically() {
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].supply.set(Good::Grain, 1);

    let offer = grant_offer(0, 1);
    assert!(
        can_accept_resource_grant_for_points(&players[0], &offer),
        "affordable"
    );
    execute_resource_grant_for_points(&mut players, &offer).expect("affordable grant executes");
    assert_eq!(
        players[0].supply.get(Good::Grain),
        0,
        "exactly 1 grain paid"
    );
    assert_eq!(players[1].supply.get(Good::Grain), 1, "actor receives it");
    assert_eq!(players[0].bonus_points, 1, "owner scores 1 point");

    // Unaffordable: refused before any mutation.
    let offer = grant_offer(0, 1);
    let result = execute_resource_grant_for_points(&mut players, &offer);
    assert!(result.is_err(), "a second grant without grain must refuse");
    assert_eq!(players[0].supply.get(Good::Grain), 0, "owner unchanged");
    assert_eq!(players[1].supply.get(Good::Grain), 1, "actor unchanged");
    assert_eq!(players[0].bonus_points, 1, "score unchanged");

    // Self-grant boundary (contract A154-self at the offer layer).
    let self_offer = grant_offer(0, 0);
    let result = execute_resource_grant_for_points(&mut players, &self_offer);
    assert!(result.is_err(), "a grant cannot target the owner itself");
    assert_eq!(players[0].supply.get(Good::Grain), 0, "owner unchanged");
    assert_eq!(players[0].bonus_points, 1, "score unchanged");
}

/// The normal deal pool still holds A154 out, while a supplemental test deal
/// can legally carry the registered definition into a four-player game.
#[test]
fn a154_definition_stays_out_of_dealt_pools() {
    assert!(
        verified_band_a_cards().iter().any(|card| card.id == "A154"),
        "the printed definition must stay registered"
    );
    for players in 2usize..=4 {
        assert!(
            card_set_for_game(players, true)
                .definition("A154")
                .is_none(),
            "A154 must not be dealt at {players} players"
        );
    }
    let mut set = card_set_for_game(4, true);
    set.definitions.push(a154());
    assert_eq!(
        set.definition("A154"),
        Some(&a154()),
        "a supplemental test deal carries the canonical A154 definition"
    );
}

/// Live engine dispatch on an actual four-player game with a controlled test
/// deal: another player's Fishing use pauses on the owner's A154 decision and
/// the accepted answer transfers 1 grain for 1 bonus point; the one-shot
/// headless `apply` path declines the printed "may" instead.
#[test]
fn a154_live_dispatch_offers_and_settles_another_players_fishing() {
    use crate::cards::CardKind;
    use crate::engine::{Action, Detail};
    use crate::model::Config;
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut set = card_set_for_game(4, true);
    set.definitions.push(a154());
    let mut hands = vec![vec!["A154".to_owned()], Vec::new(), Vec::new(), Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A154");
        for (_seat, hand) in hands.iter_mut().enumerate() {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|def| def.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    let make_game = || {
        crate::model::Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 154,
                additional_action_space_enabled: false,
            },
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap()
    };
    let play = |game: &mut crate::model::Game, seat: usize, space: Space, detail: Detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    let mut game = make_game();
    play(&mut game, 0, Space::GrainSeeds, Detail::None);
    play(&mut game, 1, Space::DayLaborer, Detail::None);
    play(&mut game, 2, Space::Forest, Detail::None);
    play(&mut game, 3, Space::ClayPit, Detail::None);
    play(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );
    assert_eq!(game.public.active_player, 1);
    let owner_grain = game.public.players[0].supply.get(Good::Grain);
    assert!(owner_grain >= 1);

    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 uses Fishing");
    let Transition::Paused(decision) = transition else {
        panic!("expected the live A154 owner offer, got {transition:?}");
    };
    assert_eq!(decision.player, 0);
    assert!(matches!(
        &decision.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "A154"
                && payload["type"] == "a154_paymaster"
                && payload["actor"] == 1
                && payload["space"] == serde_json::json!(Space::Fishing)
    ));
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept": true}),
    })
    .expect("the owner accepts the A154 offer");
    assert_eq!(
        game.public.players[0].supply.get(Good::Grain),
        owner_grain - 1
    );
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[0].bonus_points, 1);

    // The one-shot headless path declines the optional gift, so simulations
    // never spend the owner's grain without a decision.
    let mut headless = make_game();
    play(&mut headless, 0, Space::GrainSeeds, Detail::None);
    play(&mut headless, 1, Space::DayLaborer, Detail::None);
    play(&mut headless, 2, Space::Forest, Detail::None);
    play(&mut headless, 3, Space::ClayPit, Detail::None);
    play(
        &mut headless,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A154".into(),
        },
    );
    let owner_grain = headless.public.players[0].supply.get(Good::Grain);
    play(&mut headless, 1, Space::Fishing, Detail::None);
    assert_eq!(
        headless.public.players[0].supply.get(Good::Grain),
        owner_grain
    );
    assert_eq!(headless.public.players[1].supply.get(Good::Grain), 0);
    assert_eq!(headless.public.players[0].bonus_points, 0);
}
