//! D161 キャベツ買い (Cabbage Buyer) — real-game acceptance evidence.
//!
//! Printed effect (`data/bga-card-specs/D161.json`, `decision_owner: owner`,
//! optional): whenever any player, the owner included, renovates and then
//! builds an improvement (none / minor / major), the owner may buy 1 vegetable
//! for 3 / 2 / 1 food.
//!
//! These scenarios run the canonical `Game::apply_with_decisions` path in a
//! clean 4-player game (D161 is 4-player only) using the real D161, B007, and
//! A016 card definitions with zero `supply.set` injection. Every acceptance,
//! boundary, shortage, pass-left minor, kept minor, major, owner-own, and
//! forged-receipt scenario checks actual Work log events, resource deltas, and
//! post-answer canonical save -> load -> re-save replay.

use agricola_re_ai::cards::{
    card_definition, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, RecordedAction};
use agricola_re_ai::model::{Config, Game, Good, House, Improvement, RoundCard, Space};
use agricola_re_ai::pending::{
    Continuation, PendingDecision, PendingKind, PendingResolution, Transition,
};

const D161: &str = "D161";
const B007: &str = "B007";
const A016: &str = "A016";

/// A clean 4-player CardSet containing the real D161, B007, and A016
/// definitions plus inert fillers only, so unrelated card effects cannot pay,
/// charge, or pause the renovation.
fn d161_set(players: usize) -> CardSet {
    let mut definitions = vec![
        card_definition(D161).expect("real D161 definition"),
        card_definition(B007).expect("real B007 definition"),
        card_definition(A016).expect("real A016 definition"),
    ];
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
    hands[1].push(B007.to_owned());
    hands[1].push(A016.to_owned());
    let reserved = [D161, B007, A016];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !reserved.contains(&card.id.as_str()))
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
    (1..=256)
        .find_map(|seed| {
            let game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .expect("4-player game with real D161/B007/A016");
            (game.hidden_round_deck.iter().rev().nth(3) == Some(&RoundCard::HouseRedevelopment))
                .then_some(game)
        })
        .expect("a seed that reveals HouseRedevelopment in round 5")
}

fn work(g: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(g.public.active_player, seat);
    g.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("seat {seat} on {space:?}: {e}"));
}

/// Drive Rounds 1–4 through strictly legal actions (zero `supply.set`) so:
/// - seat 0 holds D161 and starts Round 5 with exactly `owner_food` (1, 2, or 3);
/// - seat 1 holds B007 & A016 in hand and starts Round 5 with 8 clay, 2 reed,
///   2 food (R1 ClayPit 1 + R2 Hollow 4 + R2 ClayPit 1 + R4 Hollow 2; 4-player
///   Hollow accumulates 2 clay per round. Reed: R1 ReedBank 1 + R3
///   ResourceMarket 1, whose 4-player take also grants 1 stone and 1 food);
/// - seats 2 and 3 feed cleanly at Round 4 harvest and wait with 0 food.
///
/// MeetingPlace is only ever taken by seat 0 (Round 3, owner_food 1 or 2):
/// the marker already sits on seat 0 and card-enabled games grant it no
/// accumulated food, so that take is inert. Any other seat taking
/// MeetingPlace would move the start player marker, and Round 5 would not
/// open with seat 0.
fn ready_other_seat_renovation(owner_food: u32) -> Game {
    ready_other_seat_renovating(owner_food, true)
}

/// Same ledger with seat 0 leaving D161 in hand: Round 1 opens with the inert
/// MeetingPlace take instead of the Lessons play. The "no played card, no
/// offer" premise is then established entirely through logged events, so the
/// scenario survives load_json's event replay (an out-of-band removal from
/// played_cards would replay as played and diverge).
fn ready_other_seat_renovation_without_playing_d161(owner_food: u32) -> Game {
    ready_other_seat_renovating(owner_food, false)
}

fn ready_other_seat_renovating(owner_food: u32, play_d161: bool) -> Game {
    assert!((1..=3).contains(&owner_food));
    let mut g = d161_game();

    // Round 1 (S0, S1, S2, S3, S0, S1, S2, S3)
    if play_d161 {
        work(
            &mut g,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: D161.to_owned(),
            },
        );
    } else {
        // MeetingPlace: the marker already sits on seat 0 and card-enabled
        // games grant it no accumulated food, so this take is inert and the
        // food ledger below is unchanged.
        work(&mut g, 0, Space::MeetingPlace, Detail::None);
    }
    work(&mut g, 1, Space::ClayPit, Detail::None);
    work(&mut g, 2, Space::TravelingPlayers, Detail::None); // S2: 3 -> 4
    work(&mut g, 3, Space::Fishing, Detail::None); // S3: 3 -> 4
    let r1_s0_food = match owner_food {
        1 | 3 => Space::ResourceMarket, // +1 food -> 3
        2 => Space::DayLaborer,         // +2 food -> 4
        _ => unreachable!(),
    };
    work(&mut g, 0, r1_s0_food, Detail::None);
    work(&mut g, 1, Space::ReedBank, Detail::None); // S1: 1 reed
    work(&mut g, 2, Space::Forest, Detail::None);
    work(&mut g, 3, Space::Copse, Detail::None);

    // Round 2
    work(&mut g, 0, Space::DayLaborer, Detail::None); // S0: 5 (1|3) or 6 (2)
    work(&mut g, 1, Space::Hollow, Detail::None); // S1: 1 + 4 = 5 clay
    work(&mut g, 2, Space::Grove, Detail::None);
    work(&mut g, 3, Space::GrainSeeds, Detail::None);
    work(&mut g, 0, Space::Forest, Detail::None);
    work(&mut g, 1, Space::ClayPit, Detail::None); // S1: 6 clay
    work(&mut g, 2, Space::ReedBank, Detail::None);
    work(&mut g, 3, Space::Copse, Detail::None);

    // Round 3
    let r3_s0 = if owner_food == 3 {
        Space::DayLaborer // S0: 5 -> 7
    } else {
        Space::MeetingPlace // marker stays on seat 0, no accumulated food
    };
    work(&mut g, 0, r3_s0, Detail::None);
    work(&mut g, 1, Space::ResourceMarket, Detail::None); // S1: 3 -> 4 food
    work(&mut g, 2, Space::Forest, Detail::None);
    work(&mut g, 3, Space::Grove, Detail::None);
    work(&mut g, 0, Space::GrainSeeds, Detail::None);
    work(&mut g, 1, Space::Copse, Detail::None);
    work(&mut g, 2, Space::Hollow, Detail::None);
    work(&mut g, 3, Space::ClayPit, Detail::None);

    // Round 4
    work(&mut g, 0, Space::Forest, Detail::None);
    // DayLaborer, not MeetingPlace: seat 1 taking MeetingPlace would move the
    // start player marker to seat 1 and Round 5 would not open with seat 0.
    work(&mut g, 1, Space::DayLaborer, Detail::None); // S1: +2 food
    work(&mut g, 2, Space::Copse, Detail::None);
    work(&mut g, 3, Space::Grove, Detail::None);
    work(&mut g, 0, Space::GrainSeeds, Detail::None);
    work(&mut g, 1, Space::Hollow, Detail::None);
    work(&mut g, 2, Space::ClayPit, Detail::None);
    work(&mut g, 3, Space::ReedBank, Detail::None);

    // Round 5: S0 takes Forest (0 food) so S1 acts next on HouseRedevelopment.
    // The revealed round card is what this setup guarantees; legal_spaces()
    // filters from the active player's perspective and the owner (seat 0)
    // gathers no renovation materials here, so the affordability-based legal
    // check belongs to the renovating seat 1 and is exercised by the tests
    // that apply the renovation action.
    assert_eq!(g.public.round, 5);
    assert!(g.public.revealed.contains(&RoundCard::HouseRedevelopment));
    work(&mut g, 0, Space::Forest, Detail::None);
    assert_eq!(g.public.active_player, 1);
    assert_eq!(g.public.players[0].supply.get(Good::Food), owner_food);
    assert_eq!(g.public.players[0].supply.get(Good::Vegetable), 0);
    assert_eq!(g.public.players[1].supply.get(Good::Clay), 8);
    assert_eq!(g.public.players[1].supply.get(Good::Reed), 2);
    if play_d161 {
        assert!(g.public.players[0].played_cards.iter().any(|id| id == D161));
    } else {
        assert!(g.cards.hands[0].iter().any(|id| id == D161));
    }
    assert!(g.cards.hands[1].iter().any(|id| id == B007));
    assert!(g.cards.hands[1].iter().any(|id| id == A016));
    g
}

/// Drive Rounds 1–4 legally so seat 0 holds D161, 3 food, 4 clay, 1 reed, and
/// renovates its own house first in Round 5.
fn ready_owner_renovation() -> Game {
    let mut g = d161_game();

    // Round 1
    work(
        &mut g,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: D161.to_owned(),
        },
    );
    work(&mut g, 1, Space::ClayPit, Detail::None);
    work(&mut g, 2, Space::TravelingPlayers, Detail::None);
    work(&mut g, 3, Space::Fishing, Detail::None);
    work(&mut g, 0, Space::ResourceMarket, Detail::None); // S0: 1 reed, 1 stone, 3 food
    work(&mut g, 1, Space::DayLaborer, Detail::None); // S1: 5 food
    work(&mut g, 2, Space::Forest, Detail::None);
    work(&mut g, 3, Space::Copse, Detail::None);

    // Round 2
    work(&mut g, 0, Space::DayLaborer, Detail::None); // S0: 5 food
    work(&mut g, 1, Space::Forest, Detail::None);
    work(&mut g, 2, Space::Grove, Detail::None);
    work(&mut g, 3, Space::GrainSeeds, Detail::None);
    work(&mut g, 0, Space::Hollow, Detail::None); // S0: 4 clay
    work(&mut g, 1, Space::ReedBank, Detail::None);
    work(&mut g, 2, Space::Copse, Detail::None);
    work(&mut g, 3, Space::ClayPit, Detail::None);

    // Round 3
    work(&mut g, 0, Space::DayLaborer, Detail::None); // S0: 7 food
    work(&mut g, 1, Space::Grove, Detail::None);
    work(&mut g, 2, Space::Forest, Detail::None);
    work(&mut g, 3, Space::ClayPit, Detail::None);
    work(&mut g, 0, Space::GrainSeeds, Detail::None);
    work(&mut g, 1, Space::ReedBank, Detail::None);
    work(&mut g, 2, Space::Copse, Detail::None);
    work(&mut g, 3, Space::Hollow, Detail::None);

    // Round 4
    work(&mut g, 0, Space::Forest, Detail::None);
    // DayLaborer, not MeetingPlace: seat 1 taking MeetingPlace would move the
    // start player marker to seat 1 and Round 5 would not open with seat 0.
    work(&mut g, 1, Space::DayLaborer, Detail::None); // S1: +2 food
    work(&mut g, 2, Space::Copse, Detail::None);
    work(&mut g, 3, Space::Grove, Detail::None);
    work(&mut g, 0, Space::GrainSeeds, Detail::None);
    work(&mut g, 1, Space::Hollow, Detail::None);
    work(&mut g, 2, Space::ClayPit, Detail::None);
    work(&mut g, 3, Space::ReedBank, Detail::None);

    assert_eq!(g.public.round, 5);
    assert_eq!(g.public.active_player, 0);
    assert!(g.legal_spaces().contains(&Space::HouseRedevelopment));
    assert_eq!(g.public.players[0].supply.get(Good::Food), 3);
    assert_eq!(g.public.players[0].supply.get(Good::Clay), 4);
    assert_eq!(g.public.players[0].supply.get(Good::Reed), 1);
    g
}

fn is_d161_offer(pending: &PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "D161"
                && payload
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    == Some("d161_cabbage_buyer")
    )
}

fn offer_payload(pending: &PendingDecision) -> serde_json::Value {
    match &pending.kind {
        PendingKind::Custom { payload, .. } => payload.clone(),
        _ => panic!("D161 offer must be a custom decision"),
    }
}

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

fn assert_logged_renovation_work(g: &Game, expected_seat: usize) {
    let found = g.log.events.iter().any(|event| {
        if event.kind != "work" {
            return false;
        }
        matches!(
            serde_json::from_value::<RecordedAction>(event.payload.clone()),
            Ok(RecordedAction::Work { player, action, .. })
                if player == expected_seat && action.space == Space::HouseRedevelopment
        )
    });
    assert!(found, "actual HouseRedevelopment work event must be logged");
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

fn renovate_and_play_minor_action(card_id: &str) -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::RenovateAndPlayMinor {
            card_id: card_id.to_owned(),
            pastures: vec![],
        },
    }
}

fn tamper_pending(g: &mut Game, mutate: impl FnOnce(&mut PendingDecision)) {
    let hash = g.state_hash();
    let pending = g.pending.as_mut().expect("paused D161 offer");
    mutate(pending);
    pending.state_hash_before = hash;
}

fn assert_rejected_without_change(mut g: Game, payload: serde_json::Value) {
    let before = g.save_json().expect("save forged pending state");
    let result = g.resolve_pending_and_resume(PendingResolution::Custom { payload });
    assert!(
        result.is_err(),
        "forged or malformed D161 answer was accepted"
    );
    assert_eq!(
        g.save_json().expect("save after rejected answer"),
        before,
        "a rejected answer leaves the complete paused state unchanged"
    );
}

#[test]
fn other_seat_none_renovation_accept_pays_three_food_for_one_vegetable() {
    let mut g = ready_other_seat_renovation(3);
    let owner_before = g.public.players[0].supply.clone();
    let actor_before = g.public.players[1].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(None))
        .expect("another seat's renovation opens D161");
    assert_eq!(offer.player, 0);
    let payload = offer_payload(&offer);
    assert_eq!(payload["actor_seat"], serde_json::json!(1));
    assert_eq!(payload["from_house"], serde_json::json!("wood"));
    assert_eq!(payload["to_house"], serde_json::json!("clay"));
    assert_eq!(payload["improvement_size"], serde_json::json!("None"));
    assert_eq!(
        payload["improvement_receipt"],
        serde_json::json!({"kind": "none"})
    );
    assert_eq!(payload["price"], serde_json::json!(3));

    let transition = answer(&mut g, true);
    finish_chain(&mut g, transition);
    assert_eq!(g.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(
        g.public.players[0].supply.get(Good::Vegetable),
        owner_before.get(Good::Vegetable) + 1
    );
    assert_eq!(g.public.players[1].house, House::Clay);
    assert_eq!(
        g.public.players[1].supply.get(Good::Clay),
        actor_before.get(Good::Clay) - 2
    );
    assert_eq!(
        g.public.players[1].supply.get(Good::Reed),
        actor_before.get(Good::Reed) - 1
    );
    assert_eq!(
        g.public.players[1].supply.get(Good::Stone),
        actor_before.get(Good::Stone)
    );
    assert_logged_renovation_work(&g, 1);
    check_replay(&g);
}

#[test]
fn other_seat_none_renovation_decline_changes_nothing() {
    let mut g = ready_other_seat_renovation(3);
    let owner_before = g.public.players[0].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    assert_eq!(offer.player, 0);
    let transition = answer(&mut g, false);
    finish_chain(&mut g, transition);
    assert_eq!(g.public.players[0].supply, owner_before);
    assert_eq!(g.public.players[1].house, House::Clay);
    assert_logged_renovation_work(&g, 1);
    check_replay(&g);
}

#[test]
fn other_seat_kept_minor_renovation_prices_two_food_and_replays() {
    let mut g = ready_other_seat_renovation(2);
    let actor_before = g.public.players[1].supply.clone();
    let offer = advance_to_d161(&mut g, renovate_and_play_minor_action(A016))
        .expect("renovate + kept minor opens D161 at 2 food");
    assert_eq!(offer.player, 0);
    let payload = offer_payload(&offer);
    assert_eq!(payload["improvement_size"], serde_json::json!("Minor"));
    assert_eq!(
        payload["improvement_receipt"],
        serde_json::json!({
            "kind": "minor",
            "card_id": A016,
            "destination": {"kind": "played_area"}
        })
    );
    assert_eq!(payload["price"], serde_json::json!(2));
    assert!(g.public.players[1].played_cards.iter().any(|id| id == A016));
    assert!(!g.cards.hands[1].iter().any(|id| id == A016));

    let paused_save = g.save_json().expect("save paused minor offer");
    let mut restored = Game::load_json(&paused_save).expect("restore paused minor offer");
    let transition = answer(&mut restored, true);
    finish_chain(&mut restored, transition);
    assert_eq!(restored.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(restored.public.players[0].supply.get(Good::Vegetable), 1);
    // 2 clay paid for wood->clay renovation, +1 clay gained from A016 on play.
    assert_eq!(
        restored.public.players[1].supply.get(Good::Clay),
        actor_before.get(Good::Clay) - 2 + 1
    );
    assert_eq!(
        restored.public.players[1].supply.get(Good::Reed),
        actor_before.get(Good::Reed) - 1
    );
    assert_logged_renovation_work(&restored, 1);
    check_replay(&restored);
}

#[test]
fn other_seat_pass_left_minor_b007_prices_two_food_and_replays() {
    let mut g = ready_other_seat_renovation(2);
    let actor_before = g.public.players[1].supply.clone();
    let offer = advance_to_d161(&mut g, renovate_and_play_minor_action(B007))
        .expect("renovate + B007 pass-left minor must open D161 at 2 food, not 3");
    assert_eq!(offer.player, 0);
    let payload = offer_payload(&offer);
    assert_eq!(payload["improvement_size"], serde_json::json!("Minor"));
    assert_eq!(
        payload["improvement_receipt"],
        serde_json::json!({
            "kind": "minor",
            "card_id": B007,
            "destination": {"kind": "left_neighbor_hand", "seat": 2}
        })
    );
    assert_eq!(payload["price"], serde_json::json!(2));
    // B007 moved to the left neighbor's hand (seat 2), not seat 1's played area.
    assert!(!g.public.players[1].played_cards.iter().any(|id| id == B007));
    assert!(!g.cards.hands[1].iter().any(|id| id == B007));
    assert!(g.cards.hands[2].iter().any(|id| id == B007));
    // B007 granted 2 food on play (0 bottom-row major improvements).
    assert_eq!(
        g.public.players[1].supply.get(Good::Food),
        actor_before.get(Good::Food) + 2
    );

    let paused_save = g.save_json().expect("save paused B007 offer");
    let mut restored = Game::load_json(&paused_save).expect("restore paused B007 offer");
    assert!(is_d161_offer(restored.pending().expect("paused offer")));
    let transition = answer(&mut restored, true);
    finish_chain(&mut restored, transition);
    assert_eq!(restored.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(restored.public.players[0].supply.get(Good::Vegetable), 1);
    assert_eq!(restored.public.players[1].house, House::Clay);
    assert_eq!(
        restored.public.players[1].supply.get(Good::Clay),
        actor_before.get(Good::Clay) - 2
    );
    assert_eq!(
        restored.public.players[1].supply.get(Good::Reed),
        actor_before.get(Good::Reed) - 1
    );
    assert_logged_renovation_work(&restored, 1);
    check_replay(&restored);
}

#[test]
fn renovation_with_major_build_in_same_action_prices_one_food_at_the_boundary() {
    let mut g = ready_other_seat_renovation(1);
    let actor_before = g.public.players[1].supply.clone();
    let offer = advance_to_d161(&mut g, renovation_action(Some(Improvement::Fireplace2)))
        .expect("renovate-then-build opens D161 at 1 food");
    let payload = offer_payload(&offer);
    assert_eq!(payload["improvement_size"], serde_json::json!("Major"));
    assert_eq!(
        payload["improvement_receipt"],
        serde_json::json!({"kind": "major", "improvement": "fireplace2"})
    );
    assert_eq!(payload["price"], serde_json::json!(1));
    assert!(g.public.players[1]
        .improvements
        .contains(&Improvement::Fireplace2));

    let paused_save = g.save_json().expect("save paused major offer");
    let mut restored = Game::load_json(&paused_save).expect("restore paused major offer");
    let transition = answer(&mut restored, true);
    finish_chain(&mut restored, transition);
    assert_eq!(restored.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(restored.public.players[0].supply.get(Good::Vegetable), 1);
    assert_eq!(
        restored.public.players[1].supply.get(Good::Clay),
        actor_before.get(Good::Clay) - 4
    );
    assert_eq!(
        restored.public.players[1].supply.get(Good::Reed),
        actor_before.get(Good::Reed) - 1
    );
    assert_logged_renovation_work(&restored, 1);
    check_replay(&restored);
}

#[test]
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
    assert_eq!(g.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(
        g.public.players[0].supply.get(Good::Vegetable),
        owner_before.get(Good::Vegetable) + 1
    );
    assert_logged_renovation_work(&g, 0);
    check_replay(&g);
}

#[test]
fn owner_short_of_the_price_is_never_offered_the_purchase() {
    let mut g = ready_other_seat_renovation(2);
    assert!(
        advance_to_d161(&mut g, renovation_action(None)).is_none(),
        "an unaffordable purchase opens no decision"
    );
    assert_eq!(g.public.players[1].house, House::Clay);
    assert_eq!(g.public.players[0].supply.get(Good::Food), 2);
    assert_eq!(g.public.players[0].supply.get(Good::Vegetable), 0);
    assert!(g.pending().is_none());
    assert_logged_renovation_work(&g, 1);
    check_replay(&g);
}

#[test]
fn forged_receipt_price_size_and_continuation_are_refused_atomically() {
    let mut g = ready_other_seat_renovation(3);
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let paused = g.clone();

    // 1) Forged price only.
    let mut cheap = paused.clone();
    tamper_pending(&mut cheap, |pending| {
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["price"] = serde_json::json!(1);
        }
    });
    assert_rejected_without_change(cheap, serde_json::json!({"accept": true}));

    // 2) Self-consistent forged size + price + receipt stamped into context.
    let mut forged_tier = paused.clone();
    tamper_pending(&mut forged_tier, |pending| {
        let receipt = serde_json::json!({"kind": "major", "improvement": "fireplace2"});
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["improvement_size"] = serde_json::json!("Major");
            payload["improvement_receipt"] = receipt.clone();
            payload["price"] = serde_json::json!(1);
        }
        pending.context["improvement_size"] = serde_json::json!("Major");
        pending.context["improvement_receipt"] = receipt;
        pending.context["price"] = serde_json::json!(1);
    });
    assert_rejected_without_change(forged_tier, serde_json::json!({"accept": true}));

    // 3) No renovation house change (`from_house == to_house`).
    let mut same_house = paused.clone();
    tamper_pending(&mut same_house, |pending| {
        if let PendingKind::Custom { payload, .. } = &mut pending.kind {
            payload["from_house"] = serde_json::json!("clay");
        }
        pending.context["from_house"] = serde_json::json!("clay");
    });
    assert_rejected_without_change(same_house, serde_json::json!({"accept": true}));

    // 4) Continuation-less decision is rejected on BOTH accept and decline.
    for accept in [true, false] {
        let mut detached = paused.clone();
        tamper_pending(&mut detached, |pending| {
            pending.continuation = Continuation::None;
        });
        assert_rejected_without_change(detached, serde_json::json!({"accept": accept}));
    }
}

#[test]
fn malformed_answers_are_refused_atomically() {
    let mut g = ready_other_seat_renovation(3);
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let paused = g.clone();
    assert_rejected_without_change(
        paused.clone(),
        serde_json::json!({"accept": true, "extra": 1}),
    );
    assert_rejected_without_change(paused.clone(), serde_json::json!({"confirmed": true}));
    assert_rejected_without_change(paused.clone(), serde_json::json!({"accept": "yes"}));
    assert_rejected_without_change(paused, serde_json::json!({}));
}

#[test]
fn paused_d161_offer_saves_and_replays_to_the_same_purchase() {
    let mut g = ready_other_seat_renovation(3);
    advance_to_d161(&mut g, renovation_action(None)).expect("D161 offer");
    let save = g.save_json().expect("save the paused offer");

    let mut restored = Game::load_json(&save).expect("paused save restores");
    let offer = restored
        .pending()
        .expect("the D161 offer survives the save");
    assert!(is_d161_offer(offer), "the restored decision is still D161");
    let transition = answer(&mut restored, true);
    finish_chain(&mut restored, transition);
    assert_eq!(restored.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(restored.public.players[0].supply.get(Good::Vegetable), 1);
    check_replay(&restored);
}

#[test]
fn without_the_played_card_no_owner_offer_opens() {
    // D161 stays held in hand, never played: the interrupt dispatch reads the
    // owner's played cards only, so a hand-held card opens no offer.
    let mut g = ready_other_seat_renovation_without_playing_d161(3);
    assert!(!g.public.players[0].played_cards.iter().any(|id| id == D161));
    assert!(g.cards.hands[0].iter().any(|id| id == D161));
    assert!(
        advance_to_d161(&mut g, renovation_action(None)).is_none(),
        "no D161 card, no offer"
    );
    assert_eq!(g.public.players[1].house, House::Clay);
    assert_logged_renovation_work(&g, 1);
    check_replay(&g);
}
