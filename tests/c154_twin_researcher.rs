//! C154 双子の研究者 (Twin Researcher): each time the OWNER uses one of the
//! two accumulation spaces for the same type of good that contained exactly
//! the same number of goods BEFORE the take, the owner may pay 1 food to
//! buy 1 bonus point (optional, every use, permanent).
//!
//! Spec: data/bga-card-specs/C154.json; cases C154-normal / C154-decline /
//! C154-offer-created / C154-no-pair / C154-empty-pair / C154-three-way-tie /
//! C154-pre-take-snapshot / C154-type-mismatch / C154-other-player /
//! C154-non-accumulation-space / C154-zero-food
//! (data/bga-card-tests/C154.json).
//!
//! Coverage:
//! - the dispatch offers the optional after-worker decision exactly when a
//!   same-good sibling held an equal NON-ZERO count before the use
//! - the comparison runs on the pre-take snapshot, not the post-take map
//! - the one-shot headless apply auto-declines the offer yet still completes
//!   the take (full capture -> dispatch -> commit -> resume threading)
//! - accepting pays 1 food and grants exactly 1 bonus point; declining and
//!   the zero-food case change nothing
//! - C154 is out of the 2-player pool and of verified_basic_card_set

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::{
    verified_band_c_high_count_cards, verified_basic_card_set, CardEffect, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Config, Game, Player, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};
use std::collections::{BTreeMap, BTreeSet};

fn c154_set() -> CardSet {
    CardSet {
        definitions: verified_band_c_high_count_cards(4),
    }
}

/// The printed C154 deal payload carried by the optional after-worker
/// decision: pay 1 food to buy 1 bonus point.
fn c154_payload(points: u32) -> serde_json::Value {
    serde_json::json!({
        "type": "after_worker_optional",
        "card": "C154",
        "space": Space::Forest,
        "action": "buy_bonus_point",
        "cost_good": agricola_re_ai::model::Good::Food,
        "cost_amount": 1,
        "points": points,
    })
}

/// Dispatch the after-worker chain for `actor` using `space`, with `owner`
/// holding C154 and an explicit pre-take snapshot + accumulation map.
/// Returns the transition and any pending decision.
fn dispatch(
    owner: usize,
    actor: usize,
    space: Space,
    accumulations: &BTreeMap<Space, u32>,
    before: Option<u32>,
    food: u32,
) -> (Transition, Option<PendingDecision>) {
    let set = c154_set();
    let mut cards = Default::default();
    let mut players: Vec<Player> = (0..4).map(|i| Player::new(i, 0)).collect();
    players[owner].played_cards.push("C154".to_string());
    players[actor].supply.food = food;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let animal_accumulations = BTreeMap::new();
    // The pre-take snapshot the handler reads (`previous_accumulations`):
    // the used space's count before the take. `None` keeps the offer
    // dormant, exactly like a dispatch path that cannot supply evidence.
    let mut previous_snapshot = BTreeMap::new();
    if let Some(count) = before {
        previous_snapshot.insert(space, count);
    }
    let previous_accumulations = if before.is_some() {
        Some(&previous_snapshot)
    } else {
        None
    };
    let mut live_accumulations = accumulations.clone();
    let mut well_food_schedule = BTreeMap::new();
    let transition = dispatch_after_worker_with_previous(
        &set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        actor,
        &used,
        &mut live_accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_food_schedule,
        None,
        previous_accumulations,
        None,
        1,
        vec![],
    )
    .expect("dispatch_after_worker_with_previous must succeed");
    (transition, pending)
}

fn map(pairs: &[(Space, u32)]) -> BTreeMap<Space, u32> {
    pairs.iter().copied().collect()
}

fn assert_spend_points_offer(pending: &Option<PendingDecision>) {
    let Some(decision) = pending else {
        panic!("expected an optional after-worker decision");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        panic!(
            "expected Custom after_worker_optional pending, got {:?}",
            decision.kind
        );
    };
    assert_eq!(source_card, "C154");
    assert_eq!(
        payload,
        &c154_payload(1),
        "the printed deal: pay 1 food for 1 bonus point"
    );
}

/// C154-normal (offer half): an equal-count same-good sibling before the
/// take creates the optional pay-food-for-point decision.
#[test]
fn c154_equal_pair_offers_the_point_purchase() {
    let accumulations = map(&[(Space::Forest, 2), (Space::Copse, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(2), 1);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "equal pair must pause with the offer"
    );
    assert_spend_points_offer(&pending);
}

/// C154-three-way-tie: a three-way equal count also qualifies — at least
/// ONE other same-good space held exactly the pre-take count (human
/// decision 2026-12-08).
#[test]
fn c154_three_way_equal_count_qualifies() {
    let accumulations = map(&[(Space::Forest, 2), (Space::Copse, 2), (Space::Grove, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(2), 1);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_spend_points_offer(&pending);
}

/// C154-no-pair: no other same-good space holds exactly the pre-take
/// count — no decision.
#[test]
fn c154_no_equal_sibling_no_offer() {
    let accumulations = map(&[(Space::Forest, 2), (Space::ClayPit, 3)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(2), 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "no pair means no offer");
}

/// C154-type-mismatch: equal counts of DIFFERENT good types are not a
/// pair (type and count of the goods actually placed are compared).
#[test]
fn c154_equal_counts_of_different_goods_no_offer() {
    let accumulations = map(&[(Space::Forest, 2), (Space::ClayPit, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(2), 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(
        pending.is_none(),
        "wood2 vs clay 2 must not count as a pair"
    );
}

/// C154-empty-pair: an all-zero pair never qualifies (non_empty).
#[test]
fn c154_empty_pair_never_qualifies() {
    let accumulations = map(&[(Space::Forest, 0), (Space::Copse, 0)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(0), 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "0 == 0 must not offer");
}

/// C154-pre-take-snapshot (unit half): the used space's live count is
/// already 0 after the take, yet the pre-take snapshot still matches the
/// intact sibling — a post-take comparison would see 0 and stay dormant.
#[test]
fn c154_pair_uses_pre_take_count_not_post_take_map() {
    let after_take = map(&[(Space::Forest, 0), (Space::Copse, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &after_take, Some(2), 1);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the snapshot before the take must drive the pair check"
    );
    assert_spend_points_offer(&pending);
    // Without the snapshot the handler stays dormant instead of guessing.
    let (transition, pending) = dispatch(0, 0, Space::Forest, &after_take, None, 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "missing snapshot keeps C154 dormant");
}

/// C154-non-accumulation-space: a non-accumulation space can never carry
/// the pair condition, even with a plausible snapshot.
#[test]
fn c154_non_accumulation_space_never_triggers() {
    let accumulations = map(&[(Space::Forest, 2), (Space::Copse, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Farmland, &accumulations, Some(2), 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none());
}

/// C154-other-player: the card fires only on the owner's own use.
#[test]
fn c154_other_players_use_does_not_trigger() {
    let accumulations = map(&[(Space::Forest, 2), (Space::Copse, 2)]);
    let (transition, pending) = dispatch(0, 1, Space::Forest, &accumulations, Some(2), 1);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "actor without C154 must see no offer");
}

/// C154-zero-food: with no food the optional purchase is unplayable, so
/// the decision is not offered at all.
#[test]
fn c154_zero_food_offers_nothing() {
    let accumulations = map(&[(Space::Forest, 2), (Space::Copse, 2)]);
    let (transition, pending) = dispatch(0, 0, Space::Forest, &accumulations, Some(2), 0);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "unaffordable optional offer is skipped");
}

/// Build a4-player game whose card set contains C154, with player 0
/// holding it in play, an equal wood pair on the board, and food to spend.
fn game_with_c154(seed: u64, food: u32) -> Game {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, 4, true);
    let mut card_set = card_set_from_pool(&registry, &pool);
    if !card_set.definitions.iter().any(|c| c.id == "C154") {
        card_set
            .definitions
            .extend(verified_band_c_high_count_cards(4));
    }
    card_set.validate(4).expect("card set validates");
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    // C154 in play for player 0.
    for h in &mut game.cards.hands {
        h.retain(|id| id != "C154");
    }
    game.cards.undealt.retain(|id| id != "C154");
    game.public.players[0].played_cards.push("C154".to_string());
    game.public.players[0].supply.food = food;
    game.public.accumulations.insert(Space::Forest, 2);
    game.public.accumulations.insert(Space::Copse, 2);
    game
}

/// C154-offer-created: the full engine run captures the pre-take count,
/// creates the optional after-worker decision, auto-declines it in the
/// one-shot API (headless default), and still completes the take — proving
/// the whole capture -> dispatch -> commit -> resume threading end to end.
#[test]
fn c154_one_shot_apply_offers_and_auto_declines() {
    let mut game = game_with_c154(11, 2);
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("the headless default resolves the optional offer inline and completes");
    // The offer really happened: a pending_resolution event carrying the
    // headless decline (`confirmed: false`) is on the log (absent when no
    // offer fires). Only player 0 holds a played card (C154), so this
    // decline can only be the C154 offer.
    assert!(
        game.log
            .events
            .iter()
            .any(|e| e.kind == "pending_resolution"
                && e.payload.to_string().contains("\"confirmed\":false")),
        "the optional after-worker decision must be offered then auto-declined"
    );
    // Declined: no food paid, no point bought.
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "declined pays nothing"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 0,
        "declined gains no point"
    );
    // The take itself completed: 2 wood collected, Forest emptied, Copse intact.
    assert_eq!(game.public.players[0].supply.wood, 2, "the take still runs");
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        0
    );
    assert_eq!(
        game.public.accumulations.get(&Space::Copse).copied(),
        Some(2)
    );
    game.validate()
        .expect("game stays valid after auto-decline");
}

/// C154-offer-created (zero-food half): without food there is no offer,
/// hence no pending_resolution event, and the take completes untouched.
#[test]
fn c154_one_shot_apply_without_food_never_offers() {
    let mut game = game_with_c154(12, 0);
    game.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("Forest placement must apply without any offer");
    assert!(
        !game
            .log
            .events
            .iter()
            .any(|e| e.kind == "pending_resolution"),
        "no food means no decision is ever created"
    );
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].bonus_points, 0);
    assert_eq!(game.public.players[0].supply.wood, 2, "the take still runs");
    game.validate().expect("game stays valid");
}

/// Build the C154 after-worker optional decision exactly as the handler
/// emits it, stamped with the current state hash so it is resolvable.
fn c154_decision(state_hash_before: &str) -> PendingDecision {
    let kind = PendingKind::Custom {
        source_card: "C154".to_string(),
        payload: c154_payload(1),
    };
    let context = serde_json::json!({
        "card": "C154",
        "type": "after_worker_optional",
        "space": "forest",
    });
    PendingDecision::new(0, 0, kind, state_hash_before.to_string(), context)
}

/// C154-normal: accepting pays 1 food and buys exactly 1 bonus point.
#[test]
fn c154_accept_pays_food_and_gains_one_point() {
    let mut game = Game::new(Config {
        players: 4,
        seed: 13,
        additional_action_space_enabled: false,
    });
    game.public.players[0].supply.food = 2;
    let decision = c154_decision(&game.state_hash());
    game.pending = Some(decision);
    game.resolve_pending(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    })
    .expect("accepting the purchase must resolve");
    assert!(!game.has_pending(), "decision clears on accept");
    assert_eq!(game.public.players[0].supply.food, 1, "1 food paid");
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "1 bonus point bought"
    );
    game.validate().expect("game stays valid after accept");
}

/// C154-decline: declining the optional offer pays nothing and grants
/// nothing.
#[test]
fn c154_declined_pays_nothing() {
    let mut game = Game::new(Config {
        players: 4,
        seed: 14,
        additional_action_space_enabled: false,
    });
    game.public.players[0].supply.food = 2;
    let decision = c154_decision(&game.state_hash());
    game.pending = Some(decision);
    game.resolve_pending(PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": false }),
    })
    .expect("declining the purchase must resolve");
    assert!(!game.has_pending(), "decision clears on decline");
    assert_eq!(game.public.players[0].supply.food, 2, "no food paid");
    assert_eq!(game.public.players[0].bonus_points, 0, "no point gained");
    game.validate().expect("game stays valid after decline");
}

/// The pending decision survives save/load and still resolves exactly once.
/// The pre-save game stays untouched (a hand-mutated public state would not
/// replay from the logged events); the owner is funded after the load and
/// the decision is re-stamped to the restored state hash, which
/// `resolve_pending` verifies.
#[test]
fn c154_pending_survives_save_load_and_resolves_once() {
    let mut game = Game::new(Config {
        players: 4,
        seed: 15,
        additional_action_space_enabled: false,
    });
    let decision = c154_decision(&game.state_hash());
    game.pending = Some(decision);
    let saved = game.save_json().expect("save must succeed");
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    assert!(restored.has_pending(), "pending must survive save/load");
    restored.public.players[0].supply.food = 2;
    restored.pending = Some(c154_decision(&restored.state_hash()));
    restored
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("resumed decision must resolve");
    assert!(!restored.has_pending());
    assert_eq!(restored.public.players[0].supply.food, 1);
    assert_eq!(restored.public.players[0].bonus_points, 1);
    // Re-resolving is rejected: the purchase applies exactly once.
    let err = restored
        .resolve_pending(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .unwrap_err();
    assert!(
        err.contains("no pending decision"),
        "a cleared decision must not be re-resolvable, got: {err}"
    );
    assert_eq!(restored.public.players[0].bonus_points, 1);
}

/// C154 is a 4+ player occupation: out of the 2-player pool and of
/// verified_basic_card_set, eligible at 4 players only.
#[test]
fn c154_player_count_eligibility() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C154").expect("C154 must be registered");
    let review = registry
        .review(card_id)
        .expect("C154 must have review metadata");
    assert_eq!(
        review.eligibility_at(2),
        Some(Eligibility::No),
        "C154 must not be eligible at 2 players"
    );
    assert_eq!(review.eligibility_at(3), Some(Eligibility::No));
    assert_eq!(review.eligibility_at(4), Some(Eligibility::Yes));
    assert!(
        !CardPool::new(&registry, 2, true).contains(card_id),
        "C154 must not be in the experimental 2-player pool"
    );
    assert!(!CardPool::new(&registry, 3, true).contains(card_id));
    assert!(CardPool::new(&registry, 4, true).contains(card_id));
    assert!(
        verified_basic_card_set(2)
            .unwrap()
            .definition("C154")
            .is_none(),
        "C154 must not be in verified_basic_card_set"
    );
}

/// The CardEffect vocabulary carries C154 under its public tag.
#[test]
fn c154_public_tag() {
    let effect = CardEffect::AfterWorkerAccumulationPairBuyPoints {
        cost: (agricola_re_ai::model::Good::Food, 1),
        points: 1,
    };
    assert_eq!(
        effect.public_tag(),
        "after_worker_accumulation_pair_buy_points",
        "public tag must name the effect without exposing card text"
    );
}
