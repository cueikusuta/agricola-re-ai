//! Chapter 4: on-play round-space placement (A019/A044/A047/B020/D043).
//!
//! Spec vocabulary: `trigger: on_play`, `operation: other`,
//! `kind: place_on_round_spaces`, plus the round-start collection half. The
//! engine models both halves with `CardEffect::OnPlayPlaceOnRoundSpaces`
//! (Before phase, resolved by `dispatch_play`) and
//! `CardEffect::StartRoundCollectOwnRoundSpace` (After phase, resolved by
//! `dispatch_start_round`), backed by
//! `Player::round_space_deliveries`.
//!
//! Every case below drives the production dispatchers directly (the same
//! call shape `dispatch_play` / `dispatch_start_round` use inside the
//! engine), so the tests exercise the real firing point instead of a
//! reimplementation. Dispatcher cases mirror `data/bga-card-tests/*.json`
//! (`A019-normal` / `A019-round`, `A044-normal` / `A044-late`,
//! `A047-normal` / `A047-more-rounds`, `B020-normal` / `B020-round`,
//! `D043-normal` / `D043-late`).

use agricola_re_ai::card_events::{dispatch_play, dispatch_start_round};
use agricola_re_ai::cards::verified_band_a_cards;
use agricola_re_ai::cards::verified_band_b_cards;
use agricola_re_ai::cards::verified_band_d_cards;
use agricola_re_ai::cards::{
    CardDefinition, CardKind, CardSet, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::model::{
    Config, Good, Improvement, Player, RoundCard, RoundSpaceAction, RoundSpaceDelivery,
    RoundSpacePayload,
};
use agricola_re_ai::pending::PendingDecision;
use std::collections::{BTreeMap, BTreeSet};

/// The five chapter cards in one set, so per-card separation can be tested
/// without rebuilding a set per case.
fn chapter_cards() -> Vec<CardDefinition> {
    let mut cards = verified_band_a_cards();
    cards.extend(verified_band_b_cards());
    cards.extend(verified_band_d_cards());
    cards
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "A019" | "A044" | "A047" | "B020" | "D043"))
        .collect()
}

/// A filler card for padding sets to the seven-per-kind-per-player floor.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("CH04_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A set holding exactly the chapter cards plus enough filler to satisfy
/// `CardSet::validate`'s seven-cards-per-kind-per-player floor at two
/// players (the chapter's five cards are all minor improvements).
fn chapter_set() -> CardSet {
    let mut definitions = chapter_cards();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    CardSet { definitions }
}

/// Play `card_id` for `player` through `dispatch_play` (the round the card is
/// played in is `round`), returning the resulting schedule.
fn play_card(player: &Player, card_id: &str, round: u8) -> Player {
    play_card_with_set(player, card_id, round, &chapter_set())
}

fn ensure_occupation_prerequisites(player: &mut Player, card_id: &str, set: &CardSet) {
    let required = set
        .definition(card_id)
        .map(|def| {
            def.effects
                .iter()
                .filter_map(|e| match e {
                    agricola_re_ai::cards::CardEffect::Prerequisite {
                        rule: agricola_re_ai::cards::CardRequirement::MinimumOccupations(min),
                    } => Some(*min as usize),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    let mut current = player
        .played_cards
        .iter()
        .filter(|id| {
            set.definition(id)
                .map(|c| c.kind == CardKind::Occupation)
                .unwrap_or(false)
        })
        .count();
    for def in &set.definitions {
        if current >= required {
            break;
        }
        if def.kind == CardKind::Occupation && !player.played_cards.contains(&def.id) {
            player.played_cards.push(def.id.clone());
            current += 1;
        }
    }
}

fn play_card_with_set(player: &Player, card_id: &str, round: u8, set: &CardSet) -> Player {
    let mut players = vec![player.clone(), Player::new(1, 0)];
    ensure_occupation_prerequisites(&mut players[0], card_id, set);
    players[0].played_cards.push(card_id.to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    dispatch_play(
        set,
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
    players[0].clone()
}

#[test]
fn fixture_b018_target_uses_stock_snapshot_and_b014_uses_absolute_round() {
    use agricola_re_ai::cards::CardEffect;

    let mut set = chapter_set();
    let card = set.definitions.iter_mut().find(|c| c.id == "A019").unwrap();
    let effect = card
        .effects
        .iter_mut()
        .find(|e| matches!(e, CardEffect::OnPlayPlaceOnRoundSpaces { .. }))
        .unwrap();
    if let CardEffect::OnPlayPlaceOnRoundSpaces {
        targets, payloads, ..
    } = effect
    {
        *targets = RoundSpaceTargets::Absolute(vec![2, 12, 15]);
        *payloads = vec![
            RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 1,
            },
            RoundSpacePayload::FieldTile,
            RoundSpacePayload::FieldTile,
        ];
    }
    let player = play_card_with_set(&empty_player(), "A019", 3, &set);
    assert_eq!(scheduled_rounds(&player, "A019"), vec![12]);
    assert_eq!(
        scheduled_kind(&player, "A019", 12),
        Some(RoundSpacePayload::FieldTile)
    );

    let card = set.definitions.iter_mut().find(|c| c.id == "A019").unwrap();
    let effect = card
        .effects
        .iter_mut()
        .find(|e| matches!(e, CardEffect::OnPlayPlaceOnRoundSpaces { .. }))
        .unwrap();
    if let CardEffect::OnPlayPlaceOnRoundSpaces {
        targets, payloads, ..
    } = effect
    {
        *targets = RoundSpaceTargets::ConstructionMaterialsInStock;
        *payloads = vec![RoundSpacePayload::FieldTile];
    }
    let mut owner = empty_player();
    owner.supply.wood = 2;
    owner.supply.clay = 1;
    owner.supply.reed = 1;
    owner.supply.stone = 1;
    owner.supply.food = 20;
    // Production pays the printed cost (`pay_for_card_play`) BEFORE it calls
    // `dispatch_play`, and the stock-counting target handler adds the printed
    // building materials back to recover the play-time stock (the presets.rs
    // harness reproduces the same order). This fixture bypasses
    // `pay_for_card_play`, so deduct A019's printed wood 1 here to keep the
    // pre-payment snapshot at 5 materials -> round 3 + 5 = 8.
    owner.supply.wood -= 1;
    let mut scheduled = play_card_with_set(&owner, "A019", 3, &set);
    assert_eq!(scheduled_rounds(&scheduled, "A019"), vec![8]);
    scheduled.supply.wood = 0;
    assert_eq!(scheduled_rounds(&scheduled, "A019"), vec![8]);
    assert!(play_card_with_set(&owner, "A019", 10, &set)
        .round_space_deliveries
        .is_empty());
    owner.supply.wood = u32::MAX;
    assert!(play_card_with_set(&owner, "A019", 3, &set)
        .round_space_deliveries
        .is_empty());
}

#[test]
fn round_space_selection_validates_consecutive_and_odd_targets() {
    let consecutive = RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 };
    assert!(consecutive.validate_selection(4, &[5, 6]).is_ok());
    assert!(consecutive.validate_selection(4, &[5, 6, 7, 8]).is_ok());
    assert!(consecutive.validate_selection(4, &[5, 7]).is_err());
    assert!(consecutive.validate_selection(4, &[5]).is_err());
    assert!(consecutive.validate_selection(13, &[14, 15]).is_err());
    let odd = RoundSpaceTargets::ChooseFutureOdd { min: 2, max: 2 };
    assert!(odd.validate_selection(4, &[5, 9]).is_ok());
    assert!(odd.validate_selection(4, &[5, 6]).is_err());
    assert!(odd.validate_selection(4, &[9, 5]).is_err());
    assert!(odd.validate_selection(4, &[5, 5]).is_err());
}

/// Run the round-start collection for `round`, returning the owner and any
/// queued interactive pending decision.
fn start_round_with_pending(player: &Player, round: u8) -> (Player, Option<PendingDecision>) {
    let set = chapter_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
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
    (players[0].clone(), pending)
}

/// Run the round-start collection for `round`, returning the owner.
fn start_round(player: &Player, round: u8) -> Player {
    start_round_with_pending(player, round).0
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

fn scheduled_amount(player: &Player, card_id: &str, round: u8) -> Option<u32> {
    player
        .round_space_deliveries
        .get(&round)?
        .iter()
        .find(|entry| entry.card_id == card_id)
        .map(|entry| match entry.payload {
            RoundSpacePayload::Good { amount, .. } => amount,
            _ => 1,
        })
}

fn scheduled_kind(player: &Player, card_id: &str, round: u8) -> Option<RoundSpacePayload> {
    player
        .round_space_deliveries
        .get(&round)?
        .iter()
        .find(|entry| entry.card_id == card_id)
        .map(|entry| entry.payload)
}

fn empty_player() -> Player {
    Player::new(0, 0)
}

// ========================================================================
// Registration / shape
// ========================================================================

#[test]
fn ch04_all_five_cards_exist_with_the_expected_shape() {
    // `wood` is u32 (cost amounts) and `points` is i32 (CardDefinition::points).
    for (id, kind, wood, points) in [
        ("A019", CardKind::MinorImprovement, 1u32, 0i32),
        ("A044", CardKind::MinorImprovement, 1, 1),
        ("A047", CardKind::MinorImprovement, 1, 0),
        ("B020", CardKind::MinorImprovement, 3, 0),
        // D043's printed point is part of its definition: the band_d `card()`
        // helper used to pin it at 0 (Issue #2128).
        ("D043", CardKind::MinorImprovement, 1, 1),
    ] {
        let set = chapter_set();
        let card = set
            .definition(id)
            .unwrap_or_else(|| panic!("{id} must be defined"));
        assert_eq!(card.kind, kind, "{id} kind");
        assert_eq!(card.cost.first().map(|(good, _)| *good), Some(Good::Wood));
        assert_eq!(card.cost.first().map(|(_, amount)| *amount), Some(wood));
        assert_eq!(card.points, points, "{id} printed points");
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        let non_prereq: Vec<_> = card
            .effects
            .iter()
            .filter(|e| !matches!(e, agricola_re_ai::cards::CardEffect::Prerequisite { .. }))
            .collect();
        assert_eq!(non_prereq.len(), 2, "{id} effects: place + collect");
        assert!(
            matches!(
                non_prereq[0],
                agricola_re_ai::cards::CardEffect::OnPlayPlaceOnRoundSpaces { .. }
            ),
            "{id} first effect must be the placement"
        );
        assert_eq!(
            *non_prereq[1],
            agricola_re_ai::cards::CardEffect::StartRoundCollectOwnRoundSpace,
            "{id} second effect must be the collection"
        );
    }
}

#[test]
fn ch04_offsets_are_absolute_from_the_play_round() {
    let set = chapter_set();
    let offsets = |id: &str| {
        set.definition(id)
            .unwrap()
            .effects
            .iter()
            .find_map(|e| match e {
                agricola_re_ai::cards::CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. } => {
                    Some(targets.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: missing placement effect"))
    };
    assert_eq!(
        offsets("A019"),
        RoundSpaceTargets::Offsets(vec![5]),
        "A019 places one tile on the round five ahead"
    );
    assert_eq!(
        offsets("B020"),
        RoundSpaceTargets::Offsets(vec![7, 8, 9]),
        "B020 places tiles on rounds +7/+8/+9"
    );
    assert_eq!(
        offsets("A044"),
        RoundSpaceTargets::Offsets(vec![1, 2, 3]),
        "A044 places food on the next three round spaces"
    );
    assert_eq!(
        offsets("D043"),
        RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
        "D043 places food on the next four round spaces"
    );
    assert_eq!(
        offsets("A047"),
        RoundSpaceTargets::PerFenceBuilt,
        "A047's target count is the built fence count, read at play time"
    );
}

#[test]
fn ch04_d043_amounts_are_0_1_2_3() {
    let set = chapter_set();
    let payloads = match &set.definition("D043").unwrap().effects[0] {
        agricola_re_ai::cards::CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. } => {
            payloads.clone()
        }
        other => panic!("unexpected first effect {other:?}"),
    };
    let amounts: Vec<u32> = payloads
        .iter()
        .map(|payload| match payload {
            RoundSpacePayload::Good { amount, .. } => *amount,
            _ => panic!("D043 places goods, not tiles"),
        })
        .collect();
    assert_eq!(amounts, vec![0, 1, 2, 3]);
}

#[test]
fn ch04_marker_cards_carry_the_field_tile_payload() {
    let set = chapter_set();
    for id in ["A019", "B020"] {
        let payloads = match &set.definition(id).unwrap().effects[0] {
            agricola_re_ai::cards::CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. } => {
                payloads.clone()
            }
            other => panic!("{id}: unexpected first effect {other:?}"),
        };
        assert_eq!(payloads, vec![RoundSpacePayload::FieldTile], "{id} payload");
    }
}

// ========================================================================
// Placement (on_play)
// ========================================================================

#[test]
fn a019_places_one_tile_five_rounds_ahead() {
    let player = empty_player();
    let after = play_card(&player, "A019", 1);
    assert_eq!(scheduled_rounds(&after, "A019"), vec![6], "round 1 + 5");
    assert_eq!(
        scheduled_kind(&after, "A019", 6),
        Some(RoundSpacePayload::FieldTile)
    );
    // Playing the card itself grants nothing.
    assert_eq!(after.supply.food, 0);
    assert_eq!(after.fields(), 0, "the tile is not plowed at play time");
}

#[test]
fn a044_places_food_on_the_next_three_rounds() {
    let player = empty_player();
    let after = play_card(&player, "A044", 1);
    assert_eq!(scheduled_rounds(&after, "A044"), vec![2, 3, 4]);
    for round in 2..=4 {
        assert_eq!(scheduled_amount(&after, "A044", round), Some(1));
    }
    assert_eq!(after.supply.food, 0, "no food at play time");
}

#[test]
fn a047_places_one_food_per_already_built_fence() {
    // No fence: the printed count is zero, so nothing is scheduled.
    let unfenced = empty_player();
    let after = play_card(&unfenced, "A047", 1);
    assert!(
        scheduled_rounds(&after, "A047").is_empty(),
        "with zero fences built nothing may be placed"
    );
    // Two fences built before the play: two deliveries, at +1 and +2.
    let mut fenced = empty_player();
    fenced.fences.insert((0, 0));
    fenced.fences.insert((0, 1));
    let after = play_card(&fenced, "A047", 3);
    assert_eq!(
        scheduled_rounds(&after, "A047"),
        vec![4, 5],
        "round 3 + 1/+2"
    );
    assert_eq!(scheduled_amount(&after, "A047", 4), Some(1));
    assert_eq!(scheduled_amount(&after, "A047", 5), Some(1));
}

#[test]
fn a047_boundary_more_fences_than_remaining_rounds() {
    // Ten fences built and only two rounds left: rounds past 14 are dropped
    // by the schedule helper, so the card never schedules a round that
    // never starts.
    let mut player = empty_player();
    for i in 0..10u8 {
        player.fences.insert((i, 0));
    }
    let after = play_card(&player, "A047", 13);
    assert_eq!(scheduled_rounds(&after, "A047"), vec![14]);
}

#[test]
fn b020_places_tiles_on_rounds_seven_eight_nine() {
    let player = empty_player();
    let after = play_card(&player, "B020", 1);
    assert_eq!(scheduled_rounds(&after, "B020"), vec![8, 9, 10]);
    for round in 8..=10 {
        assert_eq!(
            scheduled_kind(&after, "B020", round),
            Some(RoundSpacePayload::FieldTile)
        );
    }
}

#[test]
fn b020_boundary_only_the_rounds_inside_the_game_survive() {
    let player = empty_player();
    let after = play_card(&player, "B020", 7);
    // 7 + 7 = 14 is the last round; +8/+9 fall outside the game.
    assert_eq!(scheduled_rounds(&after, "B020"), vec![14]);
}

#[test]
fn d043_places_0_1_2_3_food() {
    let player = empty_player();
    let after = play_card(&player, "D043", 1);
    // The zero-amount payload grants nothing, so nothing is stored for it.
    assert_eq!(scheduled_rounds(&after, "D043"), vec![3, 4, 5]);
    assert_eq!(scheduled_amount(&after, "D043", 3), Some(1));
    assert_eq!(scheduled_amount(&after, "D043", 4), Some(2));
    assert_eq!(scheduled_amount(&after, "D043", 5), Some(3));
}

#[test]
fn d043_late_play_keeps_only_the_rounds_inside_the_game() {
    let player = empty_player();
    let after = play_card(&player, "D043", 12);
    // Offsets +1..+4 give rounds 13/14/15/16; only 14 survives, and it
    // carries the second printed amount (1). Round 13's amount is 0, so the
    // schedule helper stores nothing for it.
    assert_eq!(scheduled_rounds(&after, "D043"), vec![14]);
    assert_eq!(scheduled_amount(&after, "D043", 14), Some(1));
}

#[test]
fn a019_late_play_never_schedules_a_round_outside_the_game() {
    let player = empty_player();
    let after = play_card(&player, "A019", 12);
    assert!(
        scheduled_rounds(&after, "A019").is_empty(),
        "round 12 + 5 = 17 is outside the 14-round game"
    );
}

// ========================================================================
// Collection (round_start)
// ========================================================================

#[test]
fn a044_collects_one_food_per_scheduled_round_start() {
    let player = empty_player();
    let played = play_card(&player, "A044", 1);
    // Round 2 start: the first of the three scheduled rounds.
    let after = start_round(&played, 2);
    assert_eq!(after.supply.food, 1);
    assert!(!after.round_space_deliveries.contains_key(&2), "consumed");
    // Round 3 start: second round.
    let after = start_round(&after, 3);
    assert_eq!(after.supply.food, 2);
    // Round 4 start: third round.
    let after = start_round(&after, 4);
    assert_eq!(after.supply.food, 3);
    // Nothing remains, so a later round start grants nothing.
    let after = start_round(&after, 5);
    assert_eq!(after.supply.food, 3);
}

#[test]
fn a044_does_not_collect_before_its_scheduled_round() {
    let player = empty_player();
    let played = play_card(&player, "A044", 5);
    // Round 6 start: the first scheduled round is 6, so the collection fires
    // exactly once here.
    let after = start_round(&played, 6);
    assert_eq!(after.supply.food, 1);
    assert_eq!(scheduled_rounds(&after, "A044"), vec![7, 8]);
}

#[test]
fn a019_plows_one_field_at_the_scheduled_round_start() {
    let player = empty_player();
    let played = play_card(&player, "A019", 1);
    assert_eq!(played.fields(), 0);
    let (after, pending) = start_round_with_pending(&played, 6);
    assert_eq!(
        after.fields(),
        0,
        "A019 defers placement to the owner's RoundSpace choice (#2723)"
    );
    assert_eq!(after.supply.food, 0, "a field tile grants no food");
    assert!(
        pending.is_none(),
        "dispatch_start_round leaves action-bearing reservations for round_boundary"
    );
    let entries = after
        .round_space_deliveries
        .get(&6)
        .expect("the action-bearing A019 reservation stays queued for round_boundary");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A019");
    assert_eq!(entries[0].payload, RoundSpacePayload::FieldTile);
    assert_eq!(
        entries[0].action,
        Some(RoundSpaceAction::Plow { food_cost: 0 })
    );
}

#[test]
fn b020_plows_one_field_per_marked_round() {
    let player = empty_player();
    let played = play_card(&player, "B020", 1);
    assert_eq!(played.fields(), 0);
    for round in [8u8, 9, 10] {
        let (after, pending) = start_round_with_pending(&played, round);
        assert_eq!(
            after.fields(),
            0,
            "B020 defers placement to the owner's RoundSpace choice (#2610)"
        );
        assert!(
            pending.is_none(),
            "dispatch_start_round leaves action-bearing reservations for round_boundary"
        );
        let entries = after
            .round_space_deliveries
            .get(&round)
            .expect("the action-bearing B020 reservation stays queued for round_boundary");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].card_id, "B020");
        assert_eq!(entries[0].payload, RoundSpacePayload::FieldTile);
        assert_eq!(
            entries[0].action,
            Some(RoundSpaceAction::Plow { food_cost: 0 })
        );
    }
    let (after_11, pending_11) = start_round_with_pending(&played, 11);
    assert_eq!(after_11.fields(), 0, "nothing left to plow");
    assert!(pending_11.is_none());
    assert!(after_11.round_space_deliveries.get(&11).is_none());
}

#[test]
fn d043_collects_1_2_3_food_on_its_three_live_rounds() {
    let player = empty_player();
    let played = play_card(&player, "D043", 1);
    let after = start_round(&played, 3);
    assert_eq!(after.supply.food, 1, "round +2 pays the amount-1 payload");
    let after = start_round(&after, 4);
    assert_eq!(after.supply.food, 3);
    let after = start_round(&after, 5);
    assert_eq!(after.supply.food, 6);
    let after = start_round(&after, 6);
    assert_eq!(after.supply.food, 6, "the four-round schedule is exhausted");
}

#[test]
fn a047_collects_one_food_per_fence_built() {
    let mut player = empty_player();
    player.fences.insert((0, 0));
    player.fences.insert((0, 1));
    player.fences.insert((0, 2));
    let played = play_card(&player, "A047", 1);
    assert_eq!(scheduled_rounds(&played, "A047"), vec![2, 3, 4]);
    let after = start_round(&played, 2);
    assert_eq!(after.supply.food, 1);
    let after = start_round(&after, 3);
    assert_eq!(after.supply.food, 2);
    let after = start_round(&after, 4);
    assert_eq!(after.supply.food, 3);
}

// ========================================================================
// Per-card / per-player separation
// ========================================================================

#[test]
fn two_cards_on_the_same_round_stay_separate() {
    let set = chapter_set();
    let mut players = vec![empty_player(), Player::new(1, 0)];
    ensure_occupation_prerequisites(&mut players[0], "A044", &set);
    players[0].played_cards.push("A044".to_owned());
    players[0].played_cards.push("D043".to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    for id in ["A044", "D043"] {
        dispatch_play(
            &set,
            0,
            id,
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .expect("placement");
    }
    // Both cards scheduled round 2: A044 pays 1, D043's amount-0 payload
    // stores nothing.
    assert_eq!(scheduled_amount(&players[0], "A044", 2), Some(1));
    assert_eq!(scheduled_rounds(&players[0], "D043"), vec![3, 4, 5]);
    // Collecting A044 at round 2 must leave D043's later entries alone.
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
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
        2,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &revealed,
    )
    .expect("collection");
    assert_eq!(players[0].supply.food, 1, "A044's round-2 food");
    assert_eq!(scheduled_rounds(&players[0], "D043"), vec![3, 4, 5]);
}

#[test]
fn another_players_card_is_never_collected() {
    let set = chapter_set();
    let mut players = vec![empty_player(), Player::new(1, 0)];
    ensure_occupation_prerequisites(&mut players[0], "A044", &set);
    players[0].played_cards.push("A044".to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    dispatch_play(
        &set,
        0,
        "A044",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("placement");
    // Player 1 owns nothing, so its round start collects nothing and keeps
    // player 0's schedule intact.
    let mut players = vec![players[1].clone(), players[0].clone()];
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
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
        2,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &revealed,
    )
    .expect("collection");
    // The seat without the card never gains food itself, and the owner's
    // own round-2 delivery was collected by the owner (not by the other
    // seat), leaving its later rounds intact.
    assert_eq!(players[0].supply.food, 0, "the non-owner gains nothing");
    assert_eq!(
        scheduled_rounds(&players[1], "A044"),
        vec![3, 4],
        "the owner keeps its later scheduled rounds"
    );
    assert_eq!(players[1].supply.food, 1, "the owner collects its own food");
}

// ========================================================================
// State shape: schedule is public, per-card and save-safe
// ========================================================================

#[test]
fn schedule_entries_name_their_placing_card() {
    let player = empty_player();
    let after = play_card(&player, "A044", 1);
    let entry: &RoundSpaceDelivery = &after.round_space_deliveries[&2][0];
    assert_eq!(entry.card_id, "A044");
    assert_eq!(
        entry.payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
}

#[test]
fn a_player_who_never_played_a_card_has_no_schedule() {
    let player = empty_player();
    assert!(player.round_space_deliveries.is_empty());
}

#[test]
fn the_schedule_is_public_state_visible_in_the_observation() {
    // A044's food on the next round spaces is public information (round
    // spaces are public), so the schedule rides inside PublicState and is
    // projected to every observer unchanged.
    let set = chapter_set();
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = agricola_re_ai::Game::with_cards(config, set).expect("game");
    game.public.players[0].played_cards.push("A044".to_owned());
    let before = game.observation(0).expect("observation");
    assert!(before.public.players[0].round_space_deliveries.is_empty());
    // Simulate the placement the play would cause, then check the mirror.
    game.public.players[0].schedule_round_space_delivery(
        2,
        "A044",
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
    );
    let after = game.observation(0).expect("observation");
    assert_eq!(
        after.public.players[0].round_space_deliveries[&2][0].card_id,
        "A044"
    );
    // The opponent's observation carries the same public schedule.
    let other = game.observation(1).expect("observation");
    assert_eq!(
        other.public.players[0].round_space_deliveries[&2][0].payload,
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1
        }
    );
}

#[test]
fn a_cardless_game_serializes_identically() {
    // The schedule map is skipped while empty, so a game with no
    // round-space cards keeps byte-identical JSON: state_hash, integrity
    // hash and the card-set content hash are untouched.
    let config = Config {
        players: 2,
        seed: 11,
        additional_action_space_enabled: false,
    };
    let game = agricola_re_ai::Game::with_cards(config, CardSet::default()).expect("game");
    let json = game.save_json().expect("save");
    assert!(
        !json.contains("round_space_deliveries"),
        "an empty schedule must not appear in the save"
    );
    let loaded = agricola_re_ai::Game::load_json(&json).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
}
