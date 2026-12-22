//! Tests for B066 荷車 (Sack Cart): on-play grain reservations on the round
//! spaces 5, 8, 11 and 14, collected at each marked round's start.
//!
//! B066 is a Minor Improvement costing 2 wood, printing 0 VP, with the
//! prerequisite "2 occupations" (spec `occupation_count n=2`, read as "at
//! least 2 in play" like A008/B006/B068). Its mandatory on-play effect
//! (`optional: false`, `decision_owner: none`) places 1 grain on each of the
//! listed round spaces that has NOT yet begun, and the owner gains that grain
//! at the beginning of each marked round. The engine models both halves with
//! `CardEffect::OnPlayPlaceOnRoundSpaces` (`RoundSpaceTargets::Absolute`,
//! whose resolver keeps only rounds strictly after the play round) and
//! `CardEffect::StartRoundCollectOwnRoundSpace`.
//!
//! Dispatcher cases mirror `data/bga-card-tests/B066.json`
//! (`B066-early` / `B066-mid` / `B066-late`) and drive the production
//! dispatchers (`dispatch_play` / `dispatch_start_round`) directly. Because
//! the printed effect is mandatory there is no decline case: a play never
//! pauses and never creates a PendingDecision (asserted on every dispatch).

use agricola_re_ai::card_events::{dispatch_play, dispatch_start_round};
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::cards::verified_band_b_cards;
use agricola_re_ai::cards::{can_play, CardDefinition, CardEffect, CardKind, CardRequirement};
use agricola_re_ai::cards::{CardSet, PostPlayDestination, RoundSpaceTargets};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Player, RoundCard};
use agricola_re_ai::model::{RoundSpacePayload, Space};
use agricola_re_ai::pending::PendingDecision;
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

/// The real B066 definition, taken from the production band pool.
fn b066_card() -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B066")
        .expect("B066 must be defined in verified_band_b_cards")
}

fn filler_occ(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn filler_minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Small dispatch-level set: B066 plus two named filler occupations (play
/// validation is not part of the dispatcher, so no dealing floor is needed).
fn b066_set() -> CardSet {
    CardSet {
        definitions: vec![
            b066_card(),
            filler_occ("occ1"),
            filler_occ("occ2"),
            filler_occ("occ3"),
        ],
    }
}

fn b066_player(played: &[&str]) -> Player {
    let mut player = Player::new(0, 0);
    player.played_cards = played.iter().map(|id| (*id).to_owned()).collect();
    player
}

/// Dispatch the play of `card_id` at `round` through the production play
/// dispatcher (the caller-side zone move matches `cards.rs` `play`).
/// B066's effect is mandatory, so the dispatch must never pause.
fn play_card(player: &Player, card_id: &str, round: u8) -> Player {
    let set = b066_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    players[0].played_cards.push(card_id.to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    dispatch_play(
        &set,
        0,
        card_id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("dispatch_play must resolve the placement");
    assert!(
        pending.is_none(),
        "the printed effect is mandatory; the play must not pause for a decision"
    );
    players[0].clone()
}

/// Run the round-start collection for `round` through the production
/// round-start dispatcher.
fn start_round(player: &Player, round: u8) -> Player {
    let set = b066_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    let revealed: Vec<RoundCard> = vec![RoundCard::MajorImprovement];
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        round,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &revealed,
    )
    .expect("round-start dispatch must resolve the collection");
    assert!(
        pending.is_none(),
        "the printed round-start gain is automatic; no decision may pause it"
    );
    players[0].clone()
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    let mut rounds: Vec<u8> = player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
        .map(|(round, _)| *round)
        .collect();
    rounds.sort_unstable();
    rounds
}

fn scheduled_payload(player: &Player, card_id: &str, round: u8) -> Option<RoundSpacePayload> {
    player
        .round_space_deliveries
        .get(&round)?
        .iter()
        .find(|entry| entry.card_id == card_id)
        .map(|entry| entry.payload)
}

// ========================================================================
// Definition shape (cost / prerequisite / points / targets / payloads)
// ========================================================================

#[test]
fn b066_definition_matches_spec_and_ledger() {
    let card = b066_card();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 2)], "printed cost is 2 wood");
    assert_eq!(card.points, 0, "printed points are 0");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects.len(),
        3,
        "prerequisite + placement + collection"
    );
    assert!(matches!(
        &card.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(2)
        }
    ));
    assert_eq!(card.effects[0].public_tag(), "prerequisite");
    match &card.effects[1] {
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            action,
            from_supply,
        } => {
            let targets = targets.clone();
            let payloads = payloads.clone();
            let action = action.clone();
            let from_supply = *from_supply;
            assert_eq!(targets, RoundSpaceTargets::Absolute(vec![5, 8, 11, 14]));
            assert_eq!(
                payloads,
                vec![RoundSpacePayload::Good {
                    good: Good::Grain,
                    amount: 1
                }],
                "1 grain is placed per marked round"
            );
            assert!(action.is_none(), "the delivery is automatic");
            assert!(!from_supply, "the grain is not paid from stock");
        }
        other => panic!("expected OnPlayPlaceOnRoundSpaces, got {other:?}"),
    }
    assert_eq!(
        card.effects[1].public_tag(),
        "on_play_place_on_round_spaces"
    );
    assert!(matches!(
        card.effects[2],
        CardEffect::StartRoundCollectOwnRoundSpace
    ));
    assert_eq!(
        card.effects[2].public_tag(),
        "start_round_collect_own_round_space"
    );
}

#[test]
fn b066_reachable_via_default_registry_with_all_counts_eligible() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external("B066")
        .expect("B066 must be registered");
    assert_eq!(card.external_id, "B066");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 2)]);
    assert_eq!(card.points, 0);
    // 台帳の人数適格（2/3/4 = yes）が registry 投影でも保たれていること。
    assert_eq!(card.review.eligible_at_2, Eligibility::Yes);
    assert_eq!(card.review.eligible_at_3, Eligibility::Yes);
    assert_eq!(card.review.eligible_at_4, Eligibility::Yes);
}

// ========================================================================
// Contract cases (data/bga-card-tests/B066.json)
// ========================================================================

#[test]
fn b066_contract_early_marks_all_listed_rounds() {
    // B066-early: play in round 2 -> every listed round is still to come.
    let player = play_card(&b066_player(&["occ1", "occ2"]), "B066", 2);
    assert_eq!(scheduled_rounds(&player, "B066"), vec![5, 8, 11, 14]);
    for round in [5, 8, 11, 14] {
        assert_eq!(
            scheduled_payload(&player, "B066", round),
            Some(RoundSpacePayload::Good {
                good: Good::Grain,
                amount: 1
            }),
            "round {round} must hold 1 grain"
        );
    }
    assert_eq!(
        player.supply.get(Good::Grain),
        0,
        "placing reserves nothing from stock; the grain arrives at round starts"
    );
}

#[test]
fn b066_contract_mid_marks_only_future_rounds() {
    // B066-mid: play in round 9 -> rounds 5 and 8 have already begun.
    let player = play_card(&b066_player(&["occ1", "occ2"]), "B066", 9);
    assert_eq!(scheduled_rounds(&player, "B066"), vec![11, 14]);
}

#[test]
fn b066_contract_late_marks_last_round() {
    // B066-late: play in round 12 -> only round 14 is still to come.
    let player = play_card(&b066_player(&["occ1", "occ2"]), "B066", 12);
    assert_eq!(scheduled_rounds(&player, "B066"), vec![14]);
}

// ========================================================================
// Boundary conditions
// ========================================================================

#[test]
fn b066_boundary_started_round_is_never_marked() {
    // The printed restriction is "rounds that have not yet begun": playing in
    // a listed round itself must not mark that round.
    let cases: [(u8, Vec<u8>); 6] = [
        (4, vec![5, 8, 11, 14]),
        (5, vec![8, 11, 14]),
        (8, vec![11, 14]),
        (11, vec![14]),
        (13, vec![14]),
        (14, vec![]),
    ];
    for (round, expected) in cases {
        let player = play_card(&b066_player(&["occ1", "occ2"]), "B066", round);
        assert_eq!(
            scheduled_rounds(&player, "B066"),
            expected,
            "play in round {round}"
        );
        for marked in scheduled_rounds(&player, "B066") {
            assert!(marked > round, "a started round must never be marked");
        }
    }
}

#[test]
fn b066_no_delivery_and_no_grain_without_a_marker() {
    // Non-activation: a round-start dispatch with no B066 marker grants nothing.
    let player = b066_player(&["B066"]);
    let before = player.supply.get(Good::Grain);
    let after = start_round(&player, 5);
    assert_eq!(after.supply.get(Good::Grain), before);
    assert!(after.round_space_deliveries.is_empty());
}

// ========================================================================
// Round-start collection
// ========================================================================

#[test]
fn b066_round_start_grants_grain_and_keeps_other_deliveries() {
    let mut player = play_card(&b066_player(&["occ1", "occ2"]), "B066", 2);
    // Another card's marker shares round 5; only B066's own marker is taken.
    player.schedule_round_space_delivery(
        5,
        "OTHER",
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 3,
        },
    );

    let player = start_round(&player, 5);
    assert_eq!(player.supply.get(Good::Grain), 1, "round 5 pays 1 grain");
    assert_eq!(
        player.supply.get(Good::Food),
        0,
        "other cards keep their goods"
    );
    assert_eq!(scheduled_rounds(&player, "B066"), vec![8, 11, 14]);
    assert_eq!(
        scheduled_payload(&player, "OTHER", 5),
        Some(RoundSpacePayload::Good {
            good: Good::Food,
            amount: 3
        }),
        "another card's marker must stay untouched"
    );

    // A round without a B066 marker changes nothing (round 6).
    let player = start_round(&player, 6);
    assert_eq!(player.supply.get(Good::Grain), 1);

    // The next marked round pays the second grain; the foreign marker on
    // round 5 is still not consumed (its collector never ran).
    let player = start_round(&player, 8);
    assert_eq!(player.supply.get(Good::Grain), 2);
    assert_eq!(scheduled_rounds(&player, "B066"), vec![11, 14]);
    assert!(player.round_space_deliveries.contains_key(&5));
}

// ========================================================================
// Cost / prerequisite gates
// ========================================================================

#[test]
fn b066_cost_gate_requires_two_wood() {
    let set = b066_set();
    let card = set.definition("B066").expect("B066 missing");
    let mut player = b066_player(&["occ1", "occ2"]);
    player.supply.set(Good::Wood, 1);
    assert!(
        !can_play(&set, card, &player, 2, 0),
        "1 wood cannot pay the printed cost"
    );
    player.supply.set(Good::Wood, 2);
    assert!(
        can_play(&set, card, &player, 2, 0),
        "2 wood pays the printed cost with the prerequisite met"
    );
}

#[test]
fn b066_prerequisite_gate_requires_two_occupations() {
    let set = b066_set();
    let card = set.definition("B066").expect("B066 missing");
    let mut player = b066_player(&[]);
    player.supply.set(Good::Wood, 2);
    assert!(
        !can_play(&set, card, &player, 2, 0),
        "0 occupations cannot play B066"
    );
    player.played_cards.push("occ1".to_owned());
    assert!(
        !can_play(&set, card, &player, 2, 0),
        "1 occupation cannot play B066"
    );
    player.played_cards.push("occ2".to_owned());
    assert!(
        can_play(&set, card, &player, 2, 0),
        "2 occupations satisfy the prerequisite"
    );
    player.played_cards.push("occ3".to_owned());
    assert!(
        can_play(&set, card, &player, 2, 0),
        "the prerequisite is a minimum, not an exact count"
    );
}

#[test]
fn b066_dispatch_rejects_play_with_unmet_occupations() {
    // The dispatcher's Replace phase enforces the printed prerequisite too:
    // fewer than 2 occupations in play must abort the play.
    let set = b066_set();
    let mut players = vec![b066_player(&["occ1"]), Player::new(1, 0)];
    players[0].played_cards.push("B066".to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    let error = dispatch_play(
        &set,
        0,
        "B066",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        2,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect_err("the 2-occupations prerequisite must block the play");
    assert!(
        error.contains("prerequisite"),
        "unexpected rejection reason: {error}"
    );
}

// ========================================================================
// Full-game integration: the grain really arrives at engine round starts.
// ========================================================================

/// Game set: B066 plus free filler cards so each seat can be dealt the
/// required 7 + 7 hand and `CardSet::validate`'s per-kind floor holds.
fn game_set() -> CardSet {
    let mut definitions = vec![b066_card()];
    for index in 0..7 {
        definitions.push(filler_occ(&format!("p0_occ_{index}")));
        definitions.push(filler_occ(&format!("p1_occ_{index}")));
    }
    for index in 0..6 {
        definitions.push(filler_minor(&format!("p0_minor_{index}")));
    }
    for index in 0..7 {
        definitions.push(filler_minor(&format!("p1_minor_{index}")));
    }
    CardSet { definitions }
}

/// Seat 0 holds [B066 + 6 filler minors, 7 occupations]; seat 1 holds
/// [7 occupations, 7 filler minors].
fn game_hands() -> Vec<Vec<String>> {
    let p0_minors: Vec<String> = std::iter::once("B066".to_owned())
        .chain((0..6).map(|index| format!("p0_minor_{index}")))
        .collect();
    let p0_occs: Vec<String> = (0..7).map(|index| format!("p0_occ_{index}")).collect();
    let p1_occs: Vec<String> = (0..7).map(|index| format!("p1_occ_{index}")).collect();
    let p1_minors: Vec<String> = (0..7).map(|index| format!("p1_minor_{index}")).collect();
    vec![[p0_minors, p0_occs].concat(), [p1_occs, p1_minors].concat()]
}

fn apply0(game: &mut Game, space: Space, detail: Detail) {
    let player = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("round {round} player {player} {space:?} must be legal: {e}"));
}

fn play_occupation(card_id: &str) -> Detail {
    Detail::PlayOccupation {
        card_id: card_id.to_owned(),
    }
}

fn play_minor(card_id: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card_id.to_owned(),
    }
}

/// One full round of four actions on distinct spaces, in engine turn order
/// (seat 0, seat 1, seat 0, seat 1).
fn run_round(game: &mut Game, actions: [(Space, Detail); 4]) {
    for (space, detail) in actions {
        apply0(game, space, detail);
    }
}

/// Round 5/8 filler: the forest wood / clay / reed keep the seats busy while
/// the day laborer food covers harvest feeding, so the reserved grain is
/// never baked into food and stays countable.
fn busy_round(game: &mut Game) {
    run_round(
        game,
        [
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
}

#[test]
fn b066_engine_round_starts_deliver_grain_in_full_game() {
    let config = Config {
        players: 2,
        seed: 7,
        ..Config::default()
    };
    let hands = game_hands();
    let set = game_set();
    let built = Game::with_cards_and_hands_with_start_player(config, set, hands.clone(), 0);
    let mut game = built.expect("B066 game must build");
    let grain = |game: &Game| game.public.players[0].supply.get(Good::Grain);

    // Round 1: seat 0 plays its first occupation and takes the forest wood.
    run_round(
        &mut game,
        [
            (Space::Lessons, play_occupation("p0_occ_0")),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
    assert_eq!(game.public.round, 2, "round 1 complete");

    // Round 2: the second occupation satisfies the prerequisite; the second
    // forest visit brings the wood stock to 6 (3 per visit).
    run_round(
        &mut game,
        [
            (Space::Lessons, play_occupation("p0_occ_1")),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
    assert_eq!(game.public.round, 3, "round 2 complete");
    assert_eq!(game.public.players[0].supply.get(Good::Wood), 6);

    // Round 3: play B066 for its real cost. All four listed rounds are still
    // to come, so each gets one grain reservation.
    run_round(
        &mut game,
        [
            (Space::MeetingPlace, play_minor("B066")),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&"B066".to_owned()),
        "B066 must sit in the played area"
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        4,
        "cost paid (6 -> 4)"
    );
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<u8>>(),
        vec![5, 8, 11, 14]
    );
    assert_eq!(grain(&game), 0, "no grain before the first marked round");

    // Round 4 (harvest round) opens round 5.
    busy_round(&mut game);
    assert_eq!(game.public.round, 5, "round 4 complete");
    assert_eq!(grain(&game), 1, "round 5 start collects the first grain");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<u8>>(),
        vec![8, 11, 14]
    );

    // Save/load: the surviving schedule and the grain both survive.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(grain(&loaded), 1);
    assert_eq!(
        loaded.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<u8>>(),
        vec![8, 11, 14]
    );

    // Rounds 5-7 open round 8 (the round 7 harvest feeds from the day
    // laborer food, so the grain stock is untouched).
    for _ in 0..3 {
        busy_round(&mut game);
    }
    assert_eq!(game.public.round, 8, "rounds 5-7 complete");
    assert_eq!(grain(&game), 2, "round 8 start collects the second grain");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<u8>>(),
        vec![11, 14]
    );

    // Replay from the event log reconstructs the same state: the play is
    // re-executed once and every collection is not doubled.
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay");
    assert_eq!(replay.public, game.public);
}
