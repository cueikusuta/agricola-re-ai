//! C153 原型製作者 (Pattern Maker) — canonical Web-path acceptance evidence.
//!
//! Spec (`data/bga-card-specs/C153.json`, `bga_checked`, `decision_owner: owner`):
//!   Each time another player renovates, you MAY exchange exactly 2 wood for
//!   1 grain, 1 food and 1 bonus point.
//!
//! The word "may" makes this an owner-owned optional choice, exactly like A037
//! 大枠のこぎり (`PendingKind::RenovationExchange`, Web view
//! `a037_renovation_exchange`). C153 opens its own Custom pending decision after
//! another seat's completed renovation. These tests exercise that decision on
//! the canonical `Game::apply` / `apply_with_decisions` path with a clean
//! 4-player card set, verify accept/decline accounting, and verify that the
//! one-shot human path cannot silently consume the choice.

use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Space, Tile};
use agricola_re_ai::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
use agricola_re_ai::pending::{Continuation, PendingKind, PendingResolution, Transition};

const C153: &str = "C153";

#[derive(Clone, Copy)]
enum Goal {
    /// Seat 1 renovates while the owner (seat 0) holds C153 and 2+ wood.
    OtherSeatRenovation,
    /// Seat 0 renovates its own house.
    OwnerRenovation,
}

/// The test owns its card definition: no registry, deal-pool, or generated
/// per-card lookup can silently change the effect under test.
fn c153_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: C153.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::C153PatternMaker,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A clean 4-player CardSet: the explicit C153 definition plus inert fillers
/// only, so no unrelated card effect can pay, charge, or pause the renovation.
fn c153_set(players: usize) -> CardSet {
    let mut definitions = vec![c153_definition()];
    for index in 0..7 * players {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("C153_TEST_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("C153_TEST_MIN_{index}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions }
}

fn c153_game() -> Game {
    let players = 4;
    let set = c153_set(players);
    let mut hands = vec![vec![]; players];
    hands[0].push(C153.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != C153)
            .collect();
        deck.sort_by(|a, b| a.id.cmp(&b.id));
        let mut deck = deck.into_iter();
        for hand in hands.iter_mut() {
            let fixed = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(deck.by_ref().take(7 - fixed).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .expect("4-player game with C153 in seat 0's hand")
}

fn rooms_of(player: &agricola_re_ai::model::Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| cell.tile == Tile::Room)
        .count() as u32
}

fn play_c153(g: &mut Game) {
    assert_eq!(g.public.active_player, 0);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: C153.to_owned(),
        },
    })
    .expect("C153 is played through the canonical Lessons action");
    assert!(g.public.players[0].played_cards.iter().any(|id| id == C153));
}

fn fill(g: &mut Game, goal: Goal) {
    let seat = g.public.active_player;
    let legal = g.legal_spaces();
    let supply = &g.public.players[seat].supply;
    let mut priority: Vec<Space> = Vec::new();
    if seat == 0 {
        match goal {
            Goal::OtherSeatRenovation => {
                if supply.get(Good::Wood) < 6 {
                    priority.extend([Space::Forest, Space::Copse, Space::Grove]);
                }
            }
            Goal::OwnerRenovation => {
                if supply.get(Good::Clay) < rooms_of(&g.public.players[0]) {
                    priority.extend([Space::ClayPit, Space::Hollow]);
                }
                if supply.get(Good::Reed) < 1 {
                    priority.push(Space::ReedBank);
                }
                if supply.get(Good::Wood) < 6 {
                    priority.extend([Space::Forest, Space::Copse, Space::Grove]);
                }
            }
        }
    } else if seat == 1 && matches!(goal, Goal::OtherSeatRenovation) {
        if supply.get(Good::Clay) < 2 {
            priority.extend([Space::ClayPit, Space::Hollow]);
        }
        if supply.get(Good::Reed) < 1 {
            priority.push(Space::ReedBank);
        }
    }
    if supply.get(Good::Food) < 6 {
        priority.extend([Space::DayLaborer, Space::Fishing]);
    }
    priority.extend([
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::TravelingPlayers,
    ]);
    let space = priority
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a legal filler space exists");
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("filler work action");
}

fn drive_until(g: &mut Game, goal: Goal, ready: impl Fn(&Game) -> bool) {
    for _ in 0..600 {
        if ready(g) {
            return;
        }
        assert!(!g.public.finished, "game finished before the target state");
        fill(g, goal);
    }
    panic!("target state was never reached");
}

fn is_c153_offer(pending: &agricola_re_ai::pending::PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == C153
                && payload["type"] == "c153_pattern_maker_exchange"
    )
}

/// Resolve incidental pauses, but require the C153 owner to answer explicitly.
/// `owner_answer == None` is used for the owner's own renovation, where no
/// C153 offer is legal. The return value records whether the offer appeared.
fn finish_renovation(g: &mut Game, action: Action, owner_answer: Option<bool>) -> bool {
    let mut transition = g.apply_with_decisions(action).expect("renovation action");
    let mut saw_c153 = false;
    for _ in 0..16 {
        match transition {
            Transition::Completed => break,
            Transition::Paused(pending) => {
                if is_c153_offer(&pending) {
                    assert_eq!(pending.player, 0, "C153 belongs to the card owner");
                    assert!(!saw_c153, "one renovation offers C153 only once");
                    saw_c153 = true;
                    let confirmed = owner_answer.expect("an other-seat renovation requires an answer");
                    transition = g
                        .resolve_pending_and_resume(PendingResolution::Custom {
                            payload: serde_json::json!({"confirmed": confirmed}),
                        })
                        .expect("the owner's C153 answer is legal");
                    continue;
                }
                assert!(
                    !matches!(pending.kind, PendingKind::RenovationExchange { .. }),
                    "the clean card set has no unrelated renovation exchange"
                );
                let resolution = if matches!(pending.kind, PendingKind::Renovate { .. }) {
                    Some(PendingResolution::Renovate { confirmed: true })
                } else {
                    pending.kind.default_resolution()
                }
                .expect("incidental pending is resolvable");
                transition = g.resolve_pending_and_resume(resolution).unwrap();
            }
        }
    }
    assert!(g.pending().is_none(), "the renovation chain completed");
    saw_c153
}

fn check_replay(g: &Game) -> Game {
    let save = g.save_json().expect("save_json");
    let restored = Game::load_json(&save).expect("load_json replays every logged event");
    assert_eq!(restored.save_json().expect("save_json after load"), save);
    restored
}

fn renovation_action() -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}

/// Advance through the renovation's own confirmation and stop at the actual
/// C153 owner offer. This is deliberately separate from the headless default
/// path so the test can inspect the choice before answering it.
fn advance_to_c153(g: &mut Game, action: Action) -> agricola_re_ai::pending::PendingDecision {
    let mut transition = g.apply_with_decisions(action).expect("renovation action");
    for _ in 0..16 {
        match transition {
            Transition::Completed => panic!("renovation completed without a C153 owner offer"),
            Transition::Paused(pending) => {
                if is_c153_offer(&pending) {
                    return *pending;
                }
                let resolution = if matches!(pending.kind, PendingKind::Renovate { .. }) {
                    PendingResolution::Renovate { confirmed: true }
                } else {
                    pending
                        .kind
                        .default_resolution()
                        .expect("incidental renovation pause has a default")
                };
                transition = g.resolve_pending_and_resume(resolution).unwrap();
            }
        }
    }
    panic!("C153 owner offer did not appear within the renovation chain")
}

fn ready_for_other_seat_renovation() -> Game {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OtherSeatRenovation,
        |g| {
            g.public.active_player == 1
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[1].supply.get(Good::Clay) >= 2
                && g.public.players[1].supply.get(Good::Reed) >= 1
                && g.public.players[0].supply.get(Good::Wood) >= 2
        },
    );
    g
}

fn tamper_pending(
    g: &mut Game,
    mutate: impl FnOnce(&mut agricola_re_ai::pending::PendingDecision),
) {
    // Pending decisions are intentionally outside Game::state_hash. Re-stamp
    // the hash after changing the test fixture so the receipt validator, not
    // the generic stale-state guard, is what rejects the forged offer.
    let hash = g.state_hash();
    let pending = g.pending.as_mut().expect("paused C153 offer");
    mutate(pending);
    pending.state_hash_before = hash;
}

fn assert_rejected_without_change(mut g: Game, confirmed: bool) {
    let before = g.save_json().expect("save forged pending state");
    let result = g.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": confirmed}),
    });
    assert!(result.is_err(), "forged or stale C153 answer was accepted");
    assert_eq!(
        g.save_json().expect("save after rejected answer"),
        before,
        "a rejected answer leaves the complete paused state unchanged"
    );
}

#[test]
fn forged_or_unpresented_c153_answers_are_rejected_atomically() {
    let mut g = ready_for_other_seat_renovation();
    advance_to_c153(&mut g, renovation_action());
    let paused = g.clone();

    let mut forged_actor = paused.clone();
    tamper_pending(&mut forged_actor, |pending| {
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["actor_seat"] = serde_json::json!(2);
        }
        pending.context["actor_seat"] = serde_json::json!(2);
    });
    assert_rejected_without_change(forged_actor, true);

    let mut forged_from = paused.clone();
    tamper_pending(&mut forged_from, |pending| {
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["from_house"] = serde_json::json!("stone");
        }
        pending.context["from_house"] = serde_json::json!("stone");
    });
    assert_rejected_without_change(forged_from, false);

    let mut no_renovation = paused.clone();
    tamper_pending(&mut no_renovation, |pending| {
        pending.continuation = Continuation::None;
    });
    assert_rejected_without_change(no_renovation, false);

    let mut non_owner = paused.clone();
    tamper_pending(&mut non_owner, |pending| pending.player = 2);
    assert_rejected_without_change(non_owner, false);

    let mut insufficient = paused;
    insufficient.public.players[0].supply.set(Good::Wood, 1);
    let hash = insufficient.state_hash();
    insufficient
        .pending
        .as_mut()
        .expect("paused C153 offer")
        .state_hash_before = hash;
    assert_rejected_without_change(insufficient, true);
}

#[test]
fn other_seat_renovation_offers_owner_accept_and_decline_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OtherSeatRenovation,
        |g| {
            g.public.active_player == 1
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[1].supply.get(Good::Clay) >= 2
                && g.public.players[1].supply.get(Good::Reed) >= 1
                && g.public.players[0].supply.get(Good::Wood) >= 2
        },
    );

    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    let bystander_before = g.public.players[2].supply.clone();
    let actor_clay_before = g.public.players[1].supply.get(Good::Clay);
    let actor_reed_before = g.public.players[1].supply.get(Good::Reed);
    let action = renovation_action();

    let mut accepted = g.clone();
    assert!(
        finish_renovation(&mut accepted, action.clone(), Some(true)),
        "the other seat's renovation must open C153"
    );
    assert_eq!(accepted.public.players[1].house, House::Clay, "actor renovated");
    let owner = &accepted.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 2,
        "accepting pays exactly 2 wood"
    );
    assert_eq!(owner.supply.get(Good::Grain), owner_before.get(Good::Grain) + 1);
    assert_eq!(owner.supply.get(Good::Food), owner_before.get(Good::Food) + 1);
    assert_eq!(owner.bonus_points, bonus_before + 1);
    assert_eq!(
        accepted.public.players[2].supply, bystander_before,
        "non-owner, non-renovator seat is untouched"
    );
    assert_eq!(
        accepted.public.players[1].supply.get(Good::Clay),
        actor_clay_before - 2,
        "the actor paid its own 2 clay"
    );
    assert_eq!(
        accepted.public.players[1].supply.get(Good::Reed),
        actor_reed_before - 1,
        "the actor paid its own reed"
    );
    check_replay(&accepted);

    let mut declined = g.clone();
    assert!(
        finish_renovation(&mut declined, action, Some(false)),
        "declining must use the same owner offer"
    );
    assert_eq!(declined.public.players[1].house, House::Clay, "actor still renovated");
    assert_eq!(declined.public.players[0].supply, owner_before);
    assert_eq!(declined.public.players[0].bonus_points, bonus_before);
    assert_eq!(declined.public.players[2].supply, bystander_before);
    assert_eq!(
        declined.public.players[1].supply.get(Good::Clay),
        actor_clay_before - 2
    );
    assert_eq!(
        declined.public.players[1].supply.get(Good::Reed),
        actor_reed_before - 1
    );
    check_replay(&declined);
}

#[test]
fn headless_default_declines_a_valid_continued_offer_4p() {
    let mut g = ready_for_other_seat_renovation();
    let offer = advance_to_c153(&mut g, renovation_action());
    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    let decline = offer
        .kind
        .default_resolution()
        .expect("C153 has an explicit headless decline");
    assert_eq!(
        decline,
        PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false})
        }
    );
    g.resolve_pending_and_resume(decline)
        .expect("the continued owner offer resolves by declining");
    assert!(g.pending().is_none());
    assert_eq!(g.public.players[0].supply, owner_before);
    assert_eq!(g.public.players[0].bonus_points, bonus_before);
    check_replay(&g);
}

#[test]
fn one_shot_headless_c153_decline_is_atomic_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OtherSeatRenovation,
        |g| {
            g.public.active_player == 1
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[1].supply.get(Good::Clay) >= 2
                && g.public.players[1].supply.get(Good::Reed) >= 1
                && g.public.players[0].supply.get(Good::Wood) >= 2
        },
    );

    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    // `apply` is the engine's one-shot/headless API. It may use the same
    // deterministic decline as a CPU, but it must never make the exchange.
    g.apply(renovation_action())
        .expect("the one-shot CPU policy resolves C153 by declining");
    assert!(g.pending().is_none());
    assert_eq!(g.public.players[1].house, House::Clay);
    assert_eq!(g.public.players[0].supply, owner_before);
    assert_eq!(g.public.players[0].bonus_points, bonus_before);
    check_replay(&g);
}

#[test]
fn interactive_c153_choice_survives_paused_save_and_replay_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OtherSeatRenovation,
        |g| {
            g.public.active_player == 1
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[1].supply.get(Good::Clay) >= 2
                && g.public.players[1].supply.get(Good::Reed) >= 1
                && g.public.players[0].supply.get(Good::Wood) >= 2
        },
    );

    let offer = advance_to_c153(&mut g, renovation_action());
    assert_eq!(offer.player, 0, "the pending choice belongs to the owner");
    assert!(is_c153_offer(&offer));

    let paused_save = g.save_json().expect("save the pending C153 offer");
    let mut restored = Game::load_json(&paused_save)
        .expect("load and replay the paused renovation and C153 offer");
    assert_eq!(
        restored.save_json().expect("save after paused replay"),
        paused_save,
        "paused save/load/replay is byte-identical"
    );
    assert!(restored.pending().is_some_and(is_c153_offer));

    let owner_before = restored.public.players[0].supply.clone();
    let bonus_before = restored.public.players[0].bonus_points;
    restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true}),
        })
        .expect("the restored owner can explicitly accept");
    assert!(restored.pending().is_none());
    assert_eq!(
        restored.public.players[0].supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 2
    );
    assert_eq!(
        restored.public.players[0].supply.get(Good::Grain),
        owner_before.get(Good::Grain) + 1
    );
    assert_eq!(
        restored.public.players[0].supply.get(Good::Food),
        owner_before.get(Good::Food) + 1
    );
    assert_eq!(restored.public.players[0].bonus_points, bonus_before + 1);
    check_replay(&restored);
}

#[test]
fn owner_own_renovation_does_not_fire_the_exchange_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OwnerRenovation,
        |g| {
            g.public.active_player == 0
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[0].house == House::Wood
                && g.public.players[0].supply.get(Good::Clay)
                    >= rooms_of(&g.public.players[0])
                && g.public.players[0].supply.get(Good::Reed) >= 1
        },
    );

    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    assert!(
        !finish_renovation(&mut g, renovation_action(), None),
        "the owner's own renovation must not open C153"
    );
    assert_eq!(g.public.players[0].house, House::Clay, "owner renovated");
    let owner_after = &g.public.players[0];
    // A wood -> clay renovation still pays its ordinary per-room clay cost
    // and one reed.  Only the C153 exchange resources must remain unchanged;
    // comparing the whole supply would incorrectly reject those own costs.
    let mut expected_supply = owner_before.clone();
    expected_supply
        .pay(Good::Clay, rooms_of(owner_after))
        .expect("the scenario can pay its own clay cost");
    expected_supply
        .pay(Good::Reed, 1)
        .expect("the scenario can pay its own reed cost");
    assert_eq!(
        owner_after.supply, expected_supply,
        "the owner's own renovation pays only its ordinary costs, not the C153 exchange"
    );
    assert_eq!(owner_after.bonus_points, bonus_before);
    check_replay(&g);
}
