//! C142 てき屋 (Market Crier): each time the OWNER uses GrainSeeds, the owner
//! may take 1 grain + 1 vegetable as an all-or-nothing bundle; if taken,
//! every other player gains 1 grain. Part of the bundle, or other-players-only
//! gain, is impossible by construction.
//!
//! Spec: data/bga-card-specs/C142.json; cases C142-take-extra / C142-decline /
//! C142-not-triggered (data/bga-card-tests/C142.json).
//!
//! Coverage:
//! - dispatch creates the owner yes/no pending exactly on the owner's
//!   GrainSeeds use (C142-take-extra decision shape)
//! - decline grants nothing to anyone (C142-decline)
//! - other spaces and other players never trigger (C142-not-triggered)
//! - the confirmed resolution grants the bundle and each other player's grain
//!   atomically, exactly once, and survives save/load
//! - C142 is out of the 2-player pool and of verified_basic_card_set

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{verified_band_c_cards, verified_basic_card_set, CardEffect, CardSet};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, CardPool};
use serde_json::json;

fn c142_set() -> CardSet {
    CardSet {
        definitions: verified_band_c_cards(),
    }
}

/// Dispatch the after-worker chain for `actor` on `space` with `owner`
/// holding C142, returning the transition, any pending decision, and the
/// resulting players.
fn dispatch(
    set: &CardSet,
    owner: usize,
    actor: usize,
    space: Space,
) -> (Transition, Option<PendingDecision>, [Player; 3]) {
    let mut cards = Default::default();
    let mut players = [Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
    players[owner].played_cards.push("C142".to_string());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 100u32;
    let mut uses = std::collections::BTreeMap::new();
    let mut uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    let used = std::collections::BTreeSet::new();
    let mut accumulations = std::collections::BTreeMap::new();
    let animal_accumulations = std::collections::BTreeMap::new();
    // main's dispatcher threads the round's start player and the per-game
    // use ledger next to the per-round one; the actor is the start player in
    // this single-action fixture (same convention as a066/a140 tests).
    let transition = dispatch_after_worker(
        set,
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
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .expect("dispatch_after_worker must succeed");
    (transition, pending, players)
}

/// Build the C142 pending decision payload/context exactly as the handler
/// emits it, stamped with the current state hash so it is resolvable.
fn c142_decision(confirmed: bool, state_hash_before: &str) -> PendingDecision {
    let context = serde_json::json!({
        "card": "C142",
        "type": "after_worker_optional_bundle_gain",
        "space": "grain_seeds",
        "owner_goods": [["grain", 1], ["vegetable", 1]],
        "others_good": "grain",
        "others_amount": 1,
        "owner": 0,
    });
    let kind = PendingKind::Custom {
        source_card: "C142".to_string(),
        payload: json!({ "confirmed": confirmed }),
    };
    PendingDecision::new(0, 0, kind, state_hash_before.to_string(), context)
}

/// C142-take-extra: the owner's GrainSeeds use pauses with the optional
/// bundle decision; nothing is granted until confirmed.
#[test]
fn c142_take_extra_creates_the_bundle_decision() {
    let set = c142_set();
    let (transition, pending, players) = dispatch(&set, 0, 0, Space::GrainSeeds);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "owner's GrainSeeds must pause"
    );
    let Some(decision) = pending else {
        panic!("expected a pending decision");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        panic!("expected Custom pending, got {decision:?}");
    };
    assert_eq!(source_card, "C142");
    assert_eq!(
        payload.get("confirmed").and_then(|v| v.as_bool()),
        Some(false),
        "pending starts unconfirmed"
    );
    let ctx = decision
        .context
        .as_object()
        .expect("pending context must be an object");
    assert_eq!(
        ctx.get("type").and_then(|v| v.as_str()),
        Some("after_worker_optional_bundle_gain")
    );
    assert_eq!(ctx.get("owner").and_then(|v| v.as_u64()), Some(0));
    let owner_goods = ctx
        .get("owner_goods")
        .and_then(|v| v.as_array())
        .expect("owner_goods array");
    assert_eq!(owner_goods.len(), 2);
    assert_eq!(owner_goods[0], json!(["grain", 1]));
    assert_eq!(owner_goods[1], json!(["vegetable", 1]));
    assert_eq!(
        ctx.get("others_good").and_then(|v| v.as_str()),
        Some("grain")
    );
    assert_eq!(ctx.get("others_amount").and_then(|v| v.as_u64()), Some(1));
    // Nothing is granted before the decision resolves.
    assert_eq!(players[0].supply.grain, 0);
    assert_eq!(players[0].supply.vegetable, 0);
    assert_eq!(players[1].supply.grain, 0);
    assert_eq!(players[2].supply.grain, 0);
}

/// C142-decline: resolving the decision declined grants nothing to anyone
/// and clears the decision.
#[test]
fn c142_declined_grants_nothing_to_anyone() {
    let mut game = Game::new(Config {
        players: 3,
        seed: 2,
        additional_action_space_enabled: false,
    });
    let decision = c142_decision(false, &game.state_hash());
    game.pending = Some(decision);
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": false }),
    })
    .expect("declined decision must resolve");
    assert!(!game.has_pending(), "decision must be cleared on decline");
    for player in &game.public.players {
        assert_eq!(player.supply.grain, 0, "no grain for {player:?} on decline");
        assert_eq!(
            player.supply.vegetable, 0,
            "no vegetable for {player:?} on decline"
        );
    }
    game.validate().expect("game stays valid after decline");
}

/// C142-take-extra: confirming grants the owner grain+vegetable and each
/// other player 1 grain, exactly once.
#[test]
fn c142_confirmed_grants_bundle_to_owner_and_grain_to_others() {
    let mut game = Game::new(Config {
        players: 3,
        seed: 3,
        additional_action_space_enabled: false,
    });
    let decision = c142_decision(true, &game.state_hash());
    game.pending = Some(decision);
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("confirmed decision must resolve");
    assert!(
        !game.has_pending(),
        "decision must be cleared on confirmation"
    );
    assert_eq!(game.public.players[0].supply.grain, 1, "owner grain");
    assert_eq!(
        game.public.players[0].supply.vegetable, 1,
        "owner vegetable"
    );
    assert_eq!(
        game.public.players[1].supply.grain, 1,
        "other player 1 grain"
    );
    assert_eq!(
        game.public.players[2].supply.grain, 1,
        "other player 2 grain"
    );
    game.validate().expect("game stays valid after grant");
}

/// The resolution applies at most once: re-resolving is rejected and no
/// second grant can occur (replay/resume cannot double-grant).
#[test]
fn c142_resolution_applies_exactly_once() {
    let mut game = Game::new(Config {
        players: 3,
        seed: 4,
        additional_action_space_enabled: false,
    });
    let decision = c142_decision(true, &game.state_hash());
    game.pending = Some(decision.clone());
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("first resolution must succeed");
    let err = game
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "confirmed": true }),
        })
        .unwrap_err();
    assert!(
        err.contains("no pending decision"),
        "a cleared decision must not be re-resolvable, got: {err}"
    );
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[2].supply.grain, 1);
}

/// The pending decision survives save/load and still resolves exactly once.
#[test]
fn c142_pending_survives_save_load_and_resolves_once() {
    let mut game = Game::new(Config {
        players: 3,
        seed: 5,
        additional_action_space_enabled: false,
    });
    let decision = c142_decision(true, &game.state_hash());
    game.pending = Some(decision);
    let saved = game.save_json().expect("save must succeed");
    let mut restored = Game::load_json(&saved).expect("load must succeed");
    assert!(restored.has_pending(), "pending must survive save/load");
    restored
        .resolve_pending(PendingResolution::Custom {
            payload: json!({ "confirmed": true }),
        })
        .expect("resumed decision must resolve");
    assert!(!restored.has_pending());
    assert_eq!(restored.public.players[0].supply.grain, 1);
    assert_eq!(restored.public.players[0].supply.vegetable, 1);
    assert_eq!(restored.public.players[1].supply.grain, 1);
    assert_eq!(restored.public.players[2].supply.grain, 1);
}

/// C142-not-triggered: Farmland (another space) never creates the decision.
#[test]
fn c142_other_space_does_not_trigger() {
    let set = c142_set();
    let (transition, pending, players) = dispatch(&set, 0, 0, Space::Farmland);
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "no pending on a non-matching space");
    assert_eq!(players[0].supply.grain, 0);
    assert_eq!(players[0].supply.vegetable, 0);
}

/// C142-not-triggered: another player's GrainSeeds use never triggers the
/// owner's card.
#[test]
fn c142_other_players_grain_seeds_does_not_trigger() {
    let set = c142_set();
    let (transition, pending, players) = dispatch(&set, 0, 1, Space::GrainSeeds);
    assert!(matches!(transition, Transition::Completed));
    assert!(
        pending.is_none(),
        "no pending when a non-owner uses GrainSeeds"
    );
    assert_eq!(players[0].supply.grain, 0, "owner must not gain");
    assert_eq!(
        players[1].supply.grain, 0,
        "actor without C142 must not gain"
    );
}

/// C142-not-triggered: a declined decision leaves the door open — a later
/// GrainSeeds use creates a fresh decision that grants exactly once.
#[test]
fn c142_decline_then_take_grants_exactly_once() {
    let mut game = Game::new(Config {
        players: 3,
        seed: 6,
        additional_action_space_enabled: false,
    });
    // First use: declined.
    game.pending = Some(c142_decision(false, &game.state_hash()));
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": false }),
    })
    .unwrap();
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.grain, 0);
    // Second use: a brand-new decision, confirmed.
    let hash = game.state_hash();
    game.pending = Some(c142_decision(true, &hash));
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 1);
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(game.public.players[2].supply.grain, 1);
    assert!(!game.has_pending());
}

/// C142-not-triggered: out of the 2-player pool and the verified preset;
/// eligible at 3 and 4 players only.
#[test]
fn c142_player_count_eligibility() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C142").expect("C142 must be registered");
    let review = registry
        .review(card_id)
        .expect("C142 must have review metadata");
    assert_eq!(
        review.eligibility_at(2),
        Some(agricola_re_ai::card_pool::Eligibility::No),
        "C142 must not be eligible at 2 players"
    );
    assert_eq!(
        review.eligibility_at(3),
        Some(agricola_re_ai::card_pool::Eligibility::Yes)
    );
    assert_eq!(
        review.eligibility_at(4),
        Some(agricola_re_ai::card_pool::Eligibility::Yes)
    );
    assert!(
        !CardPool::new(&registry, 2).contains(card_id),
        "C142 must not be in the experimental 2-player pool"
    );
    assert!(CardPool::new(&registry, 3).contains(card_id));
    assert!(CardPool::new(&registry, 4).contains(card_id));
    assert!(
        verified_basic_card_set(2)
            .unwrap()
            .definition("C142")
            .is_none(),
        "C142 must not be in verified_basic_card_set"
    );
}

/// The CardEffect vocabulary carries C142 under its public tag.
#[test]
fn c142_public_tag() {
    let effect = CardEffect::AfterWorkerOptionalBundleGain {
        space: Space::GrainSeeds,
        owner_goods: vec![(Good::Grain, 1), (Good::Vegetable, 1)],
        others_good: Good::Grain,
        others_amount: 1,
    };
    assert_eq!(
        effect.public_tag(),
        "after_worker_optional_bundle_gain",
        "public tag must name the effect without exposing card text"
    );
}

#[test]
fn c142_headless_declines_the_bundle_but_interactive_keeps_the_decision() {
    use agricola_re_ai::engine::{Action, Detail};
    let mut interactive = Game::with_cards(
        Config {
            players: 4,
            seed: 22,
            additional_action_space_enabled: false,
        },
        agricola_re_ai::cards::card_set_for_game(4, true),
    )
    .unwrap();
    let seat = interactive.public.active_player;
    interactive.public.players[seat]
        .played_cards
        .push("C142".into());
    let mut automatic = interactive.clone();
    let action = Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    };
    let Transition::Paused(pending) = interactive.apply_with_decisions(action.clone()).unwrap()
    else {
        panic!("interactive owner should have a real choice")
    };
    assert_eq!(pending.player, seat);
    interactive
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({ "confirmed": false }),
        })
        .unwrap();
    automatic.apply(action).unwrap();
    assert!(!automatic.has_pending());
    assert_eq!(automatic.state_hash(), interactive.state_hash());
    assert_eq!(automatic.public.players, interactive.public.players);
}

/// Three real seed receipts load B021 to its last food. Another seat's
/// confirmed C142 grant is the fourth, notifying E113 before the next turn.
#[test]
fn c142_other_seat_grain_completes_b021_and_notifies_e113_once() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    use agricola_re_ai::engine::{Action, Detail};
    use Space::*;

    let set = card_set_for_game(3, true);
    let featured = ["A111", "E113", "B021", "C142"];
    assert!(featured.iter().all(|card| set.definition(card).is_some()));
    let mut hands = vec![
        vec!["A111".into(), "E113".into(), "B021".into()],
        vec!["C142".into()],
        vec![],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !featured.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = match (seat, kind) {
                (0, CardKind::Occupation) => 2,
                (0, CardKind::MinorImprovement) | (1, CardKind::Occupation) => 1,
                _ => 0,
            };
            hand.extend(pool.by_ref().take(7 - kept).map(|c| c.id.clone()));
        }
    }
    let config = Config {
        players: 3,
        seed: 22,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |g: &mut Game, spaces: [Space; 6], cards: &[(usize, &str)]| {
        for (i, space) in spaces.into_iter().enumerate() {
            assert_eq!(g.public.active_player, i % 3);
            assert!(g.legal_spaces().contains(&space));
            let detail =
                cards
                    .iter()
                    .find(|(step, _)| *step == i)
                    .map_or(Detail::None, |(_, card)| {
                        if *card == "B021" {
                            Detail::PlayMinor {
                                card_id: card.to_string(),
                            }
                        } else {
                            Detail::PlayOccupation {
                                card_id: card.to_string(),
                            }
                        }
                    });
            g.apply(Action { space, detail }).unwrap();
        }
    };
    work(
        &mut game,
        [Forest, ExtraLessons, ClayPit, Lessons, Fishing, Grove],
        &[(1, "C142"), (3, "A111")],
    );
    work(
        &mut game,
        [MeetingPlace, Forest, ClayPit, GrainSeeds, Fishing, Grove],
        &[(0, "B021")],
    );
    work(
        &mut game,
        [Lessons, Forest, ClayPit, GrainSeeds, Fishing, Grove],
        &[(0, "E113")],
    );
    work(
        &mut game,
        [DayLaborer, Forest, ClayPit, GrainSeeds, Fishing, Grove],
        &[],
    );
    assert_eq!(game.public.round, 5);
    game.apply(Action {
        space: Forest,
        detail: Detail::None,
    })
    .unwrap();
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: GrainSeeds,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("C142 must offer its bundle to the active seed collector");
    };
    assert_eq!(offer.player, 1);
    let food = |g: &Game| {
        g.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B021"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or_default()
    };
    assert_eq!(food(&game), 1);
    let owner = &game.public.players[0];
    let (grain, stock_food, vegetable) = (
        owner.supply.grain,
        owner.supply.food,
        owner.supply.vegetable,
    );
    let saved = game.save_json().unwrap();
    for confirmed in [false, true] {
        let mut branch = Game::load_json(&saved).unwrap();
        branch
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed": confirmed}),
            })
            .unwrap();
        assert_eq!(food(&branch), u32::from(!confirmed));
        let owner = &branch.public.players[0];
        assert_eq!(owner.family, 2 + u8::from(confirmed));
        assert_eq!(owner.supply.grain, grain + u32::from(confirmed));
        assert_eq!(owner.supply.food, stock_food + u32::from(confirmed));
        assert_eq!(owner.supply.vegetable, vegetable + u32::from(confirmed));
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.public);
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );
    }
}
