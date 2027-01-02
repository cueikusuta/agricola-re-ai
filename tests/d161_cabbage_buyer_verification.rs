//! D161 キャベツ買い (Cabbage Buyer) — real-game acceptance evidence.
//!
//! Printed effect (`data/bga-card-specs/D161.json`, `decision_owner: owner`,
//! optional): whenever any player, the owner included, renovates and then
//! builds an improvement (none / minor / major), the owner may buy 1 vegetable
//! for 3 / 2 / 1 food.
//!
//! These scenarios run the canonical `Game::apply_with_decisions` path in a
//! clean 4-player game (D161 is 4-player only). Each renovation opens at most
//! one owner Custom decision (`d161_cabbage_buyer`); accepting pays exactly the
//! price for the built improvement size, declining changes nothing, an
//! unaffordable owner is never offered the purchase, a forged receipt or price
//! is refused atomically, and a paused save replays to the same offer.

use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Improvement, Space, Tile};
use agricola_re_ai::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
use agricola_re_ai::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

const D161: &str = "D161";

#[derive(Clone, Copy)]
enum Goal {
    /// Seat 1 renovates while the owner (seat 0) holds D161 and 2+ wood.
    OtherSeatRenovation,
    /// Seat 0 renovates its own house.
    OwnerRenovation,
}

/// The test owns its card definition: no registry, deal-pool, or generated
/// per-card lookup can silently change the effect under test.
fn d161_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: D161.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D161CabbageBuyer,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A clean 4-player CardSet: the explicit D161 definition plus inert fillers
/// only, so no unrelated card effect can pay, charge, or pause the renovation.
fn d161_set(players: usize) -> CardSet {
    let mut definitions = vec![d161_definition()];
    for index in 0..7 * players {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("D161_TEST_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("D161_TEST_MIN_{index}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions }
}

fn d161_game() -> Game {
    let players = 4;
    let set = d161_set(players);
    let mut hands = vec![vec![]; players];
    hands[0].push(D161.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != D161)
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
    .expect("4-player game with D161 in seat 0's hand")
}

fn rooms_of(player: &agricola_re_ai::model::Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| cell.tile == Tile::Room)
        .count() as u32
}

fn play_d161(g: &mut Game) {
    assert_eq!(g.public.active_player, 0);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: D161.to_owned(),
        },
    })
    .expect("D161 is played through the canonical Lessons action");
    assert!(g.public.players[0].played_cards.iter().any(|id| id == D161));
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

fn is_d161_offer(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == D161
                && payload["type"] == "d161_cabbage_buyer"
    )
}

fn offer_payload(pending: &PendingDecision) -> serde_json::Value {
    match &pending.kind {
        PendingKind::Custom { payload, .. } => payload.clone(),
        _ => panic!("D161 offer must be a custom decision"),
    }
}

/// Resolve incidental pauses until the D161 owner offer appears, and return it.
/// `None` means the renovation chain completed without any D161 offer.
fn advance_to_d161(g: &mut Game, action: Action) -> Option<PendingDecision> {
    let mut transition = g.apply_with_decisions(action).expect("renovation action");
    for _ in 0..16 {
        match transition {
            Transition::Completed => return None,
            Transition::Paused(pending) => {
                if is_d161_offer(&pending) {
                    return Some(*pending);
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
    panic!("renovation chain did not settle within 16 pauses")
}

fn answer(g: &mut Game, accept: bool) -> Transition {
    g.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept": accept}),
    })
    .expect("the owner's D161 answer is legal")
}

/// Finish the renovation chain after the owner's answer. A second D161 offer
/// for the same renovation event is a double fire and fails the test.
fn finish_chain(g: &mut Game, mut transition: Transition) {
    for _ in 0..16 {
        match transition {
            Transition::Completed => break,
            Transition::Paused(pending) => {
                assert!(
                    !is_d161_offer(&pending),
                    "one renovation event must not re-offer D161"
                );
                let resolution = if matches!(pending.kind, PendingKind::Renovate { .. }) {
                    PendingResolution::Renovate { confirmed: true }
                } else {
                    pending
                        .kind
                        .default_resolution()
                        .expect("incidental pending is resolvable")
                };
                transition = g.resolve_pending_and_resume(resolution).unwrap();
            }
        }
    }
    assert!(g.pending().is_none(), "the renovation chain completed");
}

fn check_replay(g: &Game) -> Game {
    let save = g.save_json().expect("save_json");
    let restored = Game::load_json(&save).expect("load_json replays every logged event");
    assert_eq!(restored.save_json().expect("save_json after load"), save);
    restored
}

fn renovation_action(bonus_improvement: Option<Improvement>) -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}

fn ready_other_seat_renovation() -> Game {
    let mut g = d161_game();
    play_d161(&mut g);
    drive_until(&mut g, Goal::OtherSeatRenovation, |g| {
        g.public.active_player == 1
            && g.legal_spaces().contains(&Space::HouseRedevelopment)
            && g.public.players[1].supply.get(Good::Clay) >= 2
            && g.public.players[1].supply.get(Good::Reed) >= 1
            && g.public.players[0].supply.get(Good::Food) >= 3
    });
    g
}

fn ready_owner_renovation() -> Game {
    let mut g = d161_game();
    play_d161(&mut g);
    drive_until(&mut g, Goal::OwnerRenovation, |g| {
        g.public.active_player == 0
            && g.legal_spaces().contains(&Space::HouseRedevelopment)
            && g.public.players[0].supply.get(Good::Clay) >= 2
            && g.public.players[0].supply.get(Good::Reed) >= 1
            && g.public.players[0].supply.get(Good::Food) >= 3
    });
    g
}

fn tamper_pending(
    g: &mut Game,
    mutate: impl FnOnce(&mut agricola_re_ai::pending::PendingDecision),
) {
    // Pending decisions sit outside Game::state_hash. Re-stamp the hash so the
    // receipt validator, not the stale-state guard, rejects the forged offer.
    let hash = g.state_hash();
    let pending = g.pending.as_mut().expect("paused D161 offer");
    mutate(pending);
    pending.state_hash_before = hash;
}

fn assert_rejected_without_change(mut g: Game, payload: serde_json::Value) {
    let before = g.save_json().expect("save forged pending state");
    let result = g.resolve_pending_and_resume(PendingResolution::Custom { payload });
    assert!(result.is_err(), "forged or malformed D161 answer was accepted");
    assert_eq!(
        g.save_json().expect("save after rejected answer"),
        before,
        "a rejected answer leaves the complete paused state unchanged"
    );
}

#[test]
#[ignore = "bisect"]
fn other_seat_none_renovation_accept_pays_three_food_for_one_vegetable() {
    let mut g = ready_other_seat_renovation();
    let owner_before = g.public.players[0].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(None))
        .expect("another seat's renovation opens D161");
    assert_eq!(offer.player, 0, "the D161 owner decides");
    let payload = offer_payload(&offer);
    assert_eq!(payload["actor_seat"], serde_json::json!(1));
    assert_eq!(payload["to_house"], serde_json::json!("clay"));
    assert_eq!(payload["improvement_size"], serde_json::json!("None"));
    assert_eq!(payload["price"], serde_json::json!(3));

    let transition = answer(&mut g, true);
    finish_chain(&mut g, transition);
    let owner = &g.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), owner_before.get(Good::Food) - 3);
    assert_eq!(
        owner.supply.get(Good::Vegetable),
        owner_before.get(Good::Vegetable) + 1
    );
    assert_eq!(g.public.players[1].house, House::Clay, "actor renovated");
    check_replay(&g);
}

#[test]
#[ignore = "bisect"]
fn other_seat_none_renovation_decline_changes_nothing() {
    let mut g = ready_other_seat_renovation();
    let owner_before = g.public.players[0].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    assert_eq!(offer.player, 0);
    let transition = answer(&mut g, false);
    finish_chain(&mut g, transition);
    let owner = &g.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), owner_before.get(Good::Food));
    assert_eq!(
        owner.supply.get(Good::Vegetable),
        owner_before.get(Good::Vegetable)
    );
    assert_eq!(g.public.players[1].house, House::Clay, "actor still renovated");
}

#[test]
#[ignore = "bisect"]
fn renovation_with_major_build_in_same_action_prices_one_food_at_the_boundary() {
    let mut g = ready_other_seat_renovation();
    // Two rooms of clay plus the Fireplace (2 clay) need more clay than the
    // ready gate guarantees; the owner is left with exactly 1 food.
    g.public.players[1].supply.set(Good::Clay, 6);
    g.public.players[0].supply.set(Good::Food, 1);
    let offer = advance_to_d161(&mut g, renovation_action(Some(Improvement::Fireplace2)))
        .expect("renovate-then-build opens D161");
    let payload = offer_payload(&offer);
    assert_eq!(payload["improvement_size"], serde_json::json!("Major"));
    assert_eq!(payload["price"], serde_json::json!(1));
    assert!(g.public.players[1]
        .improvements
        .contains(&Improvement::Fireplace2));

    let transition = answer(&mut g, true);
    finish_chain(&mut g, transition);
    assert_eq!(g.public.players[0].supply.get(Good::Food), 0, "1 food paid");
    assert_eq!(g.public.players[0].supply.get(Good::Vegetable), 1);
}

#[test]
#[ignore = "bisect"]
fn owner_own_renovation_offers_the_owner_too() {
    let mut g = ready_owner_renovation();
    let owner_before = g.public.players[0].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(None))
        .expect("the owner's own renovation opens D161");
    assert_eq!(offer.player, 0);
    let payload = offer_payload(&offer);
    assert_eq!(payload["actor_seat"], serde_json::json!(0));
    assert_eq!(payload["price"], serde_json::json!(3));
    let transition = answer(&mut g, true);
    finish_chain(&mut g, transition);
    assert_eq!(
        g.public.players[0].supply.get(Good::Food),
        owner_before.get(Good::Food) - 3
    );
}

#[test]
fn owner_short_of_the_price_is_never_offered_the_purchase() {
    let mut g = ready_other_seat_renovation();
    // The unbuilt-improvement price is 3 food; with 2 food there is no offer.
    g.public.players[0].supply.set(Good::Food, 2);
    let owner_before = g.public.players[0].supply.clone();
    assert!(
        advance_to_d161(&mut g, renovation_action(None)).is_none(),
        "an unaffordable purchase opens no decision"
    );
    assert_eq!(g.public.players[1].house, House::Clay, "renovation completed");
    assert_eq!(g.public.players[0].supply.get(Good::Food), 2);
    assert_eq!(
        g.public.players[0].supply.get(Good::Vegetable),
        owner_before.get(Good::Vegetable)
    );
    assert!(g.pending().is_none());
}

#[test]
fn forged_price_is_refused_atomically() {
    let mut g = ready_other_seat_renovation();
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let paused = g.clone();
    let mut cheap = paused;
    tamper_pending(&mut cheap, |pending| {
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["price"] = serde_json::json!(1);
        }
    });
    assert_rejected_without_change(cheap, serde_json::json!({"accept": true}));
}

#[test]
#[ignore = "bisect"]
fn malformed_answers_are_refused_atomically() {
    let mut g = ready_other_seat_renovation();
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let paused = g.clone();
    assert_rejected_without_change(
        paused.clone(),
        serde_json::json!({"accept": true, "extra": 1}),
    );
    assert_rejected_without_change(paused.clone(), serde_json::json!({"confirmed": true}));
    assert_rejected_without_change(paused, serde_json::json!({"accept": "yes"}));
}

#[test]
fn paused_d161_offer_saves_and_replays_to_the_same_purchase() {
    let mut g = ready_other_seat_renovation();
    let owner_before = g.public.players[0].supply.get(Good::Food);
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let save = g.save_json().expect("save the paused offer");

    let mut restored = Game::load_json(&save).expect("paused save restores");
    let offer = restored.pending().expect("the D161 offer survives the save");
    assert!(is_d161_offer(offer), "the restored decision is still D161");
    let transition = answer(&mut restored, true);
    finish_chain(&mut restored, transition);
    assert_eq!(
        restored.public.players[0].supply.get(Good::Food),
        owner_before - 3
    );
    check_replay(&restored);
}

#[test]
fn without_the_played_card_no_owner_offer_opens() {
    // The same real renovation, with D161 removed from the owner's played
    // area: the receipt scan is keyed on the played card, so nothing opens.
    let mut g = ready_other_seat_renovation();
    g.public.players[0].played_cards.retain(|id| id != D161);
    assert!(
        advance_to_d161(&mut g, renovation_action(None)).is_none(),
        "no D161 card, no offer"
    );
    assert_eq!(g.public.players[1].house, House::Clay, "renovation completed");
}
