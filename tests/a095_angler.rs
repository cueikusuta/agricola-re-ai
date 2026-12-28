//! A095 釣り師 (Angler): each time the owner uses the Fishing accumulation
//! space while that space held AT MOST 2 food in its PRE-placement snapshot,
//! they get a "Major or Minor Improvement" action afterwards.
//!
//! Spec authorities: `data/bga-card-specs/A095.json` (cost none, no
//! prerequisite, 0 printed points, `after_worker_space` on `fishing`,
//! `accumulation_at_most{food,2}`, `grant_action{owner,
//! major_or_minor_improvement}`, `optional: false`, `snapshot: before_event`)
//! and `data/bga-card-tests/A095.json` (A095-normal 2 -> granted,
//! A095-not-triggered 3 -> 0, A095-boundary traveling players -> 0,
//! A095-before-after-snapshot 4/0 -> 0). The sources are the third-party BGA
//! card wiki pages recorded in that spec; they are not official Lookout
//! verification.
//!
//! Covers, in order:
//! - the definition (kind / cost / points / effect / public tag) against the
//!   spec, plus registry reachability;
//! - the trigger boundary (0/1/2 fire, 3 does not), the pre-placement snapshot
//!   (a 4-food pile the ordinary action empties must not fire), the space gate,
//!   owner-only grants, the missing-snapshot fail-closed rule, and the
//!   no-candidate case that resolves instead of pausing;
//! - the granted action through the real engine: playing a hand minor, buying
//!   a market major, the refusal to decline (spec `optional: false`), and an
//!   out-of-range candidate;
//! - the granted Minor threading the real `PublicState::card_accumulations`
//!   (issue #2121: an on-play card counter must not be dropped on resume);
//! - the headless one-shot path (`Game::apply` takes the deterministic default
//!   and records a real `pending_resolution` event) and save/load/replay
//!   around both the completed and the paused decision.

use agricola_re_ai::card_events::{dispatch_after_worker_with_previous, dispatch_play};
use agricola_re_ai::cards::{
    card_definition, card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect,
    CardKind, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Player, Space};
use agricola_re_ai::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};
use agricola_re_ai::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
use std::collections::{BTreeMap, BTreeSet};

/// The card that marks a payable hand minor in the dispatch-level tests.
const HAND_MINOR: &str = "TESTMINOR";

/// The real A095 definition from the band-A catalog.
fn a095() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A095")
        .expect("A095 must be defined in verified_band_a_cards")
}

/// A filler card, so a set can satisfy `CardSet::validate`'s
/// seven-cards-per-kind-per-player floor without inventing a second real card.
/// Filler MINORS cost 1 wood: a player holding none (every engine test here)
/// therefore never gets one offered for the granted action, which keeps the
/// candidate list exactly what each test describes.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("A095_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: match kind {
            CardKind::Occupation => vec![],
            CardKind::MinorImprovement => vec![(Good::Wood, 1)],
            // Fillers are only built for the two deck kinds; MultiType (D025)
            // prints no goods cost.
            CardKind::MultiType => vec![],
        },
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A095 plus one cheap minor (`extra_minor`) plus filler, so the granted
/// action always has at least one hand minor it can pay for.
fn a095_set(extra_minor: Option<(&str, Vec<(Good, u32)>)>) -> CardSet {
    let mut definitions = vec![a095()];
    if let Some((id, cost)) = extra_minor {
        definitions.push(CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost,
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2).expect("the A095 test set must be valid");
    set
}

/// A095 plus a single 1-wood minor in seat 0's hand.
fn dispatcher_set() -> CardSet {
    a095_set(Some((HAND_MINOR, vec![(Good::Wood, 1)])))
}

/// The result of one after-worker dispatch.
struct Outcome {
    players: Vec<Player>,
    hands: Vec<Vec<String>>,
    pending: Option<PendingKind>,
}

/// Drive the production after-worker dispatcher for seat 0 on `space`, with the
/// PRE-placement accumulation snapshot the engine threads (accumulation spaces
/// pay out everything, so the post-action map starts empty).
fn dispatch(
    set: &CardSet,
    space: Space,
    pre_food: u32,
    played: &[&str],
    setup: impl FnOnce(&mut Player),
) -> Outcome {
    let mut cards = CardState {
        hands: vec![vec![HAND_MINOR.to_string()], vec![]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards = played.iter().map(|id| (*id).to_string()).collect();
    setup(&mut players[0]);
    let mut market = Improvement::ALL.to_vec();
    let mut well = BTreeMap::new();
    let mut well_schedule = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let pre_goods: BTreeMap<Space, u32> = if pre_food == 0 {
        BTreeMap::new()
    } else {
        BTreeMap::from([(space, pre_food)])
    };
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    // `allow_choose_trigger_order_pause = true` is the post-work chain contract
    // the engine uses for a committed action; a handler-raised decision pauses
    // through the same channel.
    dispatch_after_worker_with_previous(
        set,
        0,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        6,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        true,
        &mut well_schedule,
        None,
        Some(&pre_goods),
        None,
        1,
        Vec::new(),
    )
    .expect("the after-worker dispatch must succeed");
    Outcome {
        pending: pending.map(|decision| {
            assert_eq!(decision.player, 0, "the owner owns the decision");
            decision.kind
        }),
        players,
        hands: cards.hands,
    }
}

/// Dispatch for `space` with A095 in seat 0's played area and enough resources
/// that the granted action has candidates on both sides.
fn dispatch_with_a095(space: Space, pre_food: u32) -> Outcome {
    dispatch(&dispatcher_set(), space, pre_food, &["A095"], |player| {
        player.supply.wood = 5;
        player.supply.clay = 5;
    })
}

/// The offered candidate list of an A095 decision.
fn offered(outcome: &Outcome) -> (Vec<MajorOrMinorOption>, bool) {
    match outcome
        .pending
        .as_ref()
        .expect("a decision must be pending")
    {
        PendingKind::MajorOrMinorImprovementAction {
            source_card,
            options,
            trigger_space,
            declinable,
        } => {
            assert_eq!(source_card, "A095");
            assert_eq!(*trigger_space, Space::Fishing);
            (options.clone(), *declinable)
        }
        other => panic!("expected an A095 MajorOrMinorImprovementAction, got {other:?}"),
    }
}

// ---------------------------------------------------------------- definition

#[test]
fn a095_definition_matches_the_spec() {
    let card = a095();
    assert_eq!(card.kind, CardKind::Occupation, "A095 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert!(
        !card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
        "the printed prerequisite is none"
    );
    assert_eq!(
        card.effects,
        vec![
            CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                space: Space::Fishing,
                max_food: 2,
            }
        ],
        "exactly the printed Fishing / at-most-2 effect"
    );
    assert_eq!(
        card.effects[0].public_tag(),
        "after_worker_accumulation_at_most_grant_improvement_action"
    );
    // Eligibility: the spec says yes at 2/3/4, so no player-count guard.
    let set = a095_set(None);
    for players in [2usize, 3, 4] {
        let projected = set
            .projected_for_players(players)
            .unwrap_or_else(|error| panic!("A095 must project at {players} players: {error}"));
        assert_eq!(
            projected
                .definition("A095")
                .map(|card| card.effects.clone()),
            Some(card.effects.clone()),
            "projection must keep the effect at {players} players"
        );
    }
}

#[test]
fn a095_is_reachable_through_the_default_registry() {
    // A095 ships unverified, so it joins only the experimental pool.
    assert!(
        card_set_for_game(2, true).definition("A095").is_some(),
        "A095 must be reachable in the experimental 2-player pool"
    );
    assert!(
        card_set_for_game(2, false).definition("A095").is_none(),
        "an unverified band card must stay out of the official pool"
    );
    for players in [2usize, 3, 4] {
        let card = card_set_for_game(players, true)
            .definition("A095")
            .cloned()
            .unwrap_or_else(|| panic!("A095 must be dealt-eligible at {players} players"));
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
    }
}

// ------------------------------------------------------------ trigger boundary

#[test]
fn a095_fires_when_fishing_held_two_food_before_the_action() {
    // A095-normal: 2 food standing before the action -> the action is granted.
    let outcome = dispatch_with_a095(Space::Fishing, 2);
    let (options, declinable) = offered(&outcome);
    assert!(!options.is_empty(), "a legal candidate must be offered");
    assert!(
        !declinable,
        "the printed action is not optional (spec optional: false)"
    );
    assert!(
        options
            .iter()
            .any(|option| is_hand_minor(option, HAND_MINOR)),
        "the hand minor must be offered: {options:?}"
    );
    assert!(
        options
            .iter()
            .any(|option| matches!(option, MajorOrMinorOption::Major { .. })),
        "a payable market major must be offered: {options:?}"
    );
    // The decision is a pure bookkeeping object here: nothing is played yet.
    assert!(
        !outcome.players[0]
            .played_cards
            .iter()
            .any(|id| id == HAND_MINOR),
        "offering a minor must not play it"
    );
    assert_eq!(
        outcome.hands[0],
        vec![HAND_MINOR.to_string()],
        "the hand is untouched until resolution"
    );
}

#[test]
fn a095_zero_and_one_food_still_trigger() {
    // The printed condition is an upper bound, not equality: an empty pile and
    // a single food both satisfy "2 or less".
    for pre_food in [0u32, 1] {
        let outcome = dispatch_with_a095(Space::Fishing, pre_food);
        assert!(
            outcome.pending.is_some(),
            "{pre_food} food must still grant the action"
        );
    }
}

#[test]
fn a095_not_triggered_when_fishing_held_three_food() {
    // A095-not-triggered: 3 food standing -> nothing at all.
    let outcome = dispatch_with_a095(Space::Fishing, 3);
    assert!(
        outcome.pending.is_none(),
        "3 food must not grant the improvement action"
    );
}

#[test]
fn a095_uses_the_pre_placement_pile_not_the_emptied_space() {
    // A095-before-after-snapshot: a 4-food pile that the ordinary action empties
    // must NOT fire. The post-action map is empty either way, so firing here
    // would mean the condition read the wrong snapshot.
    let outcome = dispatch_with_a095(Space::Fishing, 4);
    assert!(
        outcome.pending.is_none(),
        "the emptied pile must not be re-read as 0 food"
    );
    // The mirror case: a 2-food pile that the action empties DOES fire.
    let outcome = dispatch_with_a095(Space::Fishing, 2);
    assert!(outcome.pending.is_some());
}

#[test]
fn a095_other_spaces_do_not_trigger() {
    for space in [
        Space::Forest,
        Space::MeetingPlace,
        Space::TravelingPlayers,
        Space::DayLaborer,
        Space::ReedBank,
    ] {
        // A095-boundary (traveling players) plus the other food spaces: only
        // Fishing qualifies.
        let outcome = dispatch_with_a095(space, 1);
        assert!(
            outcome.pending.is_none(),
            "A095 must not trigger on {space:?}"
        );
    }
}

#[test]
fn a095_is_owner_only() {
    // A095 sits in seat 1's played area while seat 0 uses Fishing: the actor
    // owns no A095, so no decision may appear.
    let mut cards = CardState {
        hands: vec![vec![HAND_MINOR.to_string()], vec![]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[1].played_cards = vec!["A095".to_string()];
    players[1].supply.wood = 5;
    let mut market = Improvement::ALL.to_vec();
    let mut well = BTreeMap::new();
    let mut well_schedule = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let pre_goods = BTreeMap::from([(Space::Fishing, 1)]);
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_worker_with_previous(
        &dispatcher_set(),
        0, // the actor does not own A095
        Space::Fishing,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        6,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        true,
        &mut well_schedule,
        None,
        Some(&pre_goods),
        None,
        1,
        Vec::new(),
    )
    .expect("dispatch must succeed");
    assert!(
        pending.is_none(),
        "only the card owner may be offered the granted action"
    );
}

#[test]
fn a095_missing_snapshot_fails_closed() {
    // A dispatch path that carries no pre-placement snapshot cannot judge the
    // printed condition, so the effect must grant nothing rather than guess 0.
    let mut cards = CardState {
        hands: vec![vec![HAND_MINOR.to_string()], vec![]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards = vec!["A095".to_string()];
    players[0].supply.wood = 5;
    let mut market = Improvement::ALL.to_vec();
    let mut well = BTreeMap::new();
    let mut well_schedule = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_worker_with_previous(
        &dispatcher_set(),
        0,
        Space::Fishing,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        6,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        true,
        &mut well_schedule,
        None,
        None, // no pre-placement snapshot
        None,
        1,
        Vec::new(),
    )
    .expect("dispatch must succeed");
    assert!(
        pending.is_none(),
        "without the pre-placement snapshot nothing may be granted"
    );
}

#[test]
fn a095_without_any_legal_candidate_does_not_pause() {
    // A mandatory action with no legal candidate has nothing to decide: the
    // effect resolves instead of forcing an unsatisfiable decision (the A023
    // precedent). No resources, so neither a market major nor the 1-wood hand
    // minor is payable.
    let outcome = dispatch(&dispatcher_set(), Space::Fishing, 2, &["A095"], |_| {});
    assert!(
        outcome.pending.is_none(),
        "an unsatisfiable mandatory action must resolve, not pause"
    );
}

// ------------------------------------------------- the granted action itself

/// The free hand minor of the engine-level game: no cost, no prerequisite and
/// no effects, so it is always a legal candidate for the granted action and
/// can never trigger anything of its own.
const FREE_MINOR: &str = "A095FREEMINOR";

/// A minimal, fully deterministic game set: A095, `FREE_MINOR` and filler
/// cards up to the seven-per-kind-per-seat floor. Keeping every other card out
/// means no second After trigger can turn A095's decision into a trigger-order
/// choice, so each test observes exactly A095's own behaviour.
fn game_set() -> CardSet {
    let mut definitions = vec![a095()];
    definitions.push(CardDefinition {
        use_limit: None,
        id: FREE_MINOR.to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    // 13 fillers of each kind: with A095 and FREE_MINOR that is exactly the
    // 14-per-kind floor `CardSet::validate` requires for two seats, so the
    // hands below can deal every card without stranding one.
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..13 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2).expect("the A095 game set must be valid");
    set
}

/// Starting hands over [`game_set`]: seven cards of each kind per seat, with
/// A095 and the free minor in seat 0 (both are free, so the Lessons play and
/// the granted action always have a legal candidate).
fn game_hands() -> Vec<Vec<String>> {
    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::MinorImprovement, index).id)
            .collect()
    };

    let mut seat0 = vec!["A095".to_string()];
    seat0.extend(occupations(0..6));
    seat0.push(FREE_MINOR.to_string());
    seat0.extend(minors(0..6));
    assert_eq!(
        seat0.len(),
        14,
        "seat 0 deals seven occupations and seven minors"
    );

    let mut seat1 = occupations(6..13);
    seat1.extend(minors(6..13));
    assert_eq!(
        seat1.len(),
        14,
        "seat 1 deals seven occupations and seven minors"
    );
    vec![seat0, seat1]
}

/// A real 2-player game where seat 0 is the start player and holds A095 plus
/// the free minor. Seat 0 then plays A095 at Lessons; every step is a logged
/// action, so the game saves, loads and replays exactly.
fn game_with_a095_played() -> Game {
    game_with_a095_played_with(|_| {})
}

/// Same, with a hook that may hand seat 0 extra resources AFTER A095 is played
/// (the granted-action selection tests need payable candidates). Callers that
/// use the hook must not save/load: the mutation is outside the event log.
fn game_with_a095_played_with(setup: impl FnOnce(&mut Game)) -> Game {
    let set = game_set();
    let hands = game_hands();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("the A095 game must set up");
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    assert_eq!(game.public.round, 1, "round 1 has the 1-food Fishing pile");
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing).copied(),
        Some(1),
        "round-1 Fishing holds exactly 1 food (at most 2 -> the effect fires)"
    );

    // Lessons is free with no occupation played yet, and A095 has no cost.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".to_string(),
        },
    })
    .expect("A095 must be playable at Lessons");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A095"),
        "A095 entered the played area"
    );
    assert!(
        game.pending.is_none(),
        "playing A095 itself raises no decision"
    );
    setup(&mut game);
    game
}

/// Seat 1's filler placement, so seat 0 is active again for Fishing.
fn opponent_places(game: &mut Game) {
    assert_eq!(game.public.active_player, 1);
    // Grain Seeds rather than Day Laborer: it pays no food, so the placed food
    // is unambiguously Fishing's pile and the Fishing assertion stays exact.
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("Grain Seeds must be legal for seat 1");
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing).copied(),
        Some(1),
        "Fishing still stands at 1 food once seat 0 is active again"
    );
}

/// Seat 0's second worker on Fishing, which is where A095 triggers.
fn seat0_takes_fishing(game: &mut Game, pause: bool) -> Transition {
    if pause {
        game.apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("the Fishing placement must be legal")
    } else {
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("the one-shot Fishing placement must be legal");
        Transition::Completed
    }
}

/// Whether `option` is the hand minor `card_id`.
fn is_hand_minor(option: &MajorOrMinorOption, card_id: &str) -> bool {
    matches!(
        option,
        MajorOrMinorOption::Minor { card_id: offered, .. } if offered.as_str() == card_id
    )
}

/// The offered options of the pending A095 decision.
fn pending_options(game: &Game) -> &[MajorOrMinorOption] {
    match &game
        .pending
        .as_ref()
        .expect("a decision must be pending")
        .kind
    {
        PendingKind::MajorOrMinorImprovementAction {
            source_card,
            options,
            trigger_space,
            ..
        } => {
            assert_eq!(source_card, "A095");
            assert_eq!(*trigger_space, Space::Fishing);
            options
        }
        other => panic!("expected the A095 decision, got {other:?}"),
    }
}

#[test]
fn a095_granted_action_plays_a_hand_minor() {
    let mut game = game_with_a095_played();
    opponent_places(&mut game);
    let transition = seat0_takes_fishing(&mut game, true);
    let Transition::Paused(pending) = transition else {
        panic!("A095 must pause on its granted improvement action: {transition:?}");
    };
    assert_eq!(pending.player, 0, "the owner decides");
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, FREE_MINOR))
        .expect("the free hand minor must be offered");

    let points_before = game.public.players[0].card_points;
    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none(), "the decision is consumed");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == FREE_MINOR),
        "the chosen minor must move to the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == FREE_MINOR),
        "the chosen minor must leave the hand"
    );
    assert_eq!(
        game.public.players[0].card_points, points_before,
        "the free minor prints 0 points, so the card score is unchanged"
    );
    assert!(
        game.public.used.contains(&Space::Fishing),
        "the underlying placement still completes"
    );
    game.validate().expect("the resolved game must stay valid");
}

/// Issue #2121: the granted Minor must thread the REAL
/// `PublicState::card_accumulations`.
///
/// The resume path used to call the base `dispatch_play`, which builds a
/// throwaway accumulation map and drops it on return, so a minor whose on-play
/// effect places a counter on itself (`OnPlayPlaceOnCard`, the B021 干し草小屋
/// family) lost that placement even though every other card-play path threads
/// `public.card_accumulations`. Fixed-seed regression: seat 0's granted action
/// plays a free counter minor and the counter must land in the public map.
#[test]
fn a095_granted_action_minor_keeps_card_accumulations() {
    const COUNTER_MINOR: &str = "A095COUNTERMINOR";

    let mut definitions = vec![
        a095(),
        CardDefinition {
            use_limit: None,
            id: COUNTER_MINOR.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayPlaceOnCard {
                good: Good::Food,
                amount: 4,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
    ];
    // Same shape as `game_set`: A095 plus one free minor plus 13 fillers of
    // each kind is exactly the 14-per-kind floor `CardSet::validate` needs.
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..13 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2)
        .expect("the counter-minor game set must be valid");

    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::MinorImprovement, index).id)
            .collect()
    };
    let mut seat0 = vec!["A095".to_string()];
    seat0.extend(occupations(0..6));
    seat0.push(COUNTER_MINOR.to_string());
    seat0.extend(minors(0..6));
    assert_eq!(
        seat0.len(),
        14,
        "seat 0 deals seven occupations and seven minors"
    );
    let mut seat1 = occupations(6..13);
    seat1.extend(minors(6..13));
    assert_eq!(
        seat1.len(),
        14,
        "seat 1 deals seven occupations and seven minors"
    );

    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1],
        0,
    )
    .expect("the counter-minor game must set up");
    assert_eq!(game.public.round, 1, "round 1 has the 1-food Fishing pile");

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".to_string(),
        },
    })
    .expect("A095 must be playable at Lessons");
    opponent_places(&mut game);

    let transition = seat0_takes_fishing(&mut game, true);
    let Transition::Paused(pending) = transition else {
        panic!("A095 must pause on its granted improvement action: {transition:?}");
    };
    assert_eq!(pending.player, 0, "the owner decides");
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, COUNTER_MINOR))
        .expect("the free counter minor must be offered");
    assert!(
        !game
            .public
            .card_accumulations
            .get(&0)
            .is_some_and(|by_card| by_card.contains_key(COUNTER_MINOR)),
        "no counter exists on the granted minor before the decision resolves"
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none(), "the decision is consumed");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == COUNTER_MINOR),
        "the chosen minor must move to the played area"
    );
    assert_eq!(
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|by_card| by_card.get(COUNTER_MINOR))
            .and_then(|by_good| by_good.get(&Good::Food)),
        Some(&4),
        "the on-play counter must land in the REAL public card_accumulations (#2121)"
    );
    game.validate().expect("the resolved game must stay valid");
}

#[test]
fn a095_granted_action_buys_a_market_major() {
    // Enough clay for every Fireplace/Hearth, so market majors are offered.
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.clay = 10;
    });
    opponent_places(&mut game);
    let Transition::Paused(_) = seat0_takes_fishing(&mut game, true) else {
        panic!("A095 must pause");
    };
    let position = pending_options(&game)
        .iter()
        .position(|option| matches!(option, MajorOrMinorOption::Major { .. }))
        .expect("a payable market major must be offered");
    let (improvement_id, expected_cost) = match &pending_options(&game)[position] {
        MajorOrMinorOption::Major {
            improvement_id,
            cost,
        } => (improvement_id.clone(), cost.clone()),
        _ => unreachable!("position is a major"),
    };
    let market_before = game.public.improvement_market.clone();
    let clay_before = game.public.players[0].supply.clay;

    game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
        option: Some(position),
    })
    .expect("buying the offered major must succeed");

    let item = *Improvement::ALL
        .iter()
        .find(|improvement| improvement.id() == improvement_id.as_str())
        .expect("the offered id must name a real major");
    assert!(
        game.public.players[0].improvements.contains(&item),
        "the chosen major must enter the owner's play area"
    );
    assert!(
        !game.public.improvement_market.contains(&item),
        "the chosen major must leave the market"
    );
    assert_eq!(
        game.public.improvement_market.len(),
        market_before.len() - 1,
        "exactly one market entry leaves"
    );
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before - expected_cost.get(&Good::Clay).copied().unwrap_or(0),
        "the shown (discounted) cost is what the grant pays"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .all(|id| id != FREE_MINOR),
        "a major purchase plays no hand card"
    );
    game.validate().expect("the resolved game must stay valid");
}

#[test]
fn a095_mandatory_action_cannot_be_declined() {
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.clay = 10;
    });
    opponent_places(&mut game);
    seat0_takes_fishing(&mut game, true);
    assert!(game.pending.is_some());

    let error = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None,
        })
        .expect_err("the printed action is not optional (spec optional: false)");
    assert!(
        error.contains("must be taken"),
        "the refusal must explain that the action is mandatory: {error}"
    );
    assert!(
        game.pending.is_some(),
        "a refused decline must leave the decision resolvable"
    );
    game.validate()
        .expect("the refused decline must not change the state");
}

#[test]
fn a095_out_of_range_candidate_is_refused() {
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.clay = 10;
    });
    opponent_places(&mut game);
    seat0_takes_fishing(&mut game, true);
    let count = pending_options(&game).len();

    let error = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(count),
        })
        .expect_err("an index past the offered list must be refused");
    assert!(
        error.contains("invalid major-or-minor"),
        "the refusal must name the candidate list: {error}"
    );
    assert!(
        game.pending.is_some(),
        "the refused index must leave the decision resolvable"
    );
}

// -------------------------------------------------------------- headless path

#[test]
fn a095_headless_apply_takes_the_first_candidate_and_records_it() {
    // The one-shot `apply` cannot represent a pause, so it resolves A095's
    // actionable decision with the deterministic default inside the same
    // transaction and records a real `pending_resolution` event, so replay stays
    // exact. With no resources the ONLY payable candidate is FREE_MINOR: the
    // market majors all cost clay and every filler minor in hand costs 1 wood.
    let mut game = game_with_a095_played();
    opponent_places(&mut game);
    let hand_before = game.cards.hands[0].clone();
    let played_before = game.public.players[0].played_cards.clone();
    let before = game.state_hash();
    seat0_takes_fishing(&mut game, false);

    assert!(game.pending.is_none(), "nothing may stay pending");
    // Exactly one hand card left the hand, and that same card is the one that
    // joined the played area: the deterministic default played one candidate.
    let played_now = &game.public.players[0].played_cards;
    let new_cards: Vec<&String> = played_now
        .iter()
        .filter(|id| !played_before.iter().any(|old| old == *id))
        .collect();
    assert_eq!(
        new_cards.len(),
        1,
        "the headless default must play exactly one candidate"
    );
    assert!(
        !game.cards.hands[0].contains(new_cards[0]),
        "the played card must have left the hand"
    );
    assert!(
        hand_before.contains(new_cards[0]),
        "the played card must be the offered hand card"
    );
    let resolutions = game
        .log
        .events
        .iter()
        .filter(|event| event.kind == "pending_resolution")
        .count();
    assert_eq!(
        resolutions, 1,
        "the default must be recorded as one pending_resolution event"
    );
    assert_ne!(before, game.state_hash());
    game.validate().expect("the one-shot result must be valid");

    // Save/load replays the whole chain internally; the explicit replay must
    // land on the identical state.
    let original_hash = game.state_hash();
    let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
    assert_eq!(loaded.state_hash(), original_hash);
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("the recorded log must replay");
    assert_eq!(
        replayed.state_hash(),
        original_hash,
        "replay must reproduce the headless default exactly"
    );
    assert_eq!(replayed.public, loaded.public);
}

#[test]
fn a095_paused_decision_survives_save_load_and_resolves_once() {
    let mut game = game_with_a095_played();
    opponent_places(&mut game);
    let Transition::Paused(_) = seat0_takes_fishing(&mut game, true) else {
        panic!("A095 must pause");
    };
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, FREE_MINOR))
        .expect("the free hand minor must be offered");

    let integrity = game.integrity_hash();
    let saved = game.save_json().expect("the paused game must save");
    let mut restored = Game::load_json(&saved).expect("the paused game must load");
    assert_eq!(restored.integrity_hash(), integrity);
    assert!(restored.pending.is_some(), "the decision must survive");

    let transition = restored
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("the restored decision must resolve");
    assert_eq!(transition, Transition::Completed);
    assert!(restored.pending.is_none());
    assert!(
        restored.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == FREE_MINOR),
        "the restored grant plays the chosen minor"
    );

    // Resolving twice must be impossible: the decision is gone.
    let second =
        restored.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        });
    assert!(second.is_err(), "a resolved decision cannot be replayed");
    assert!(restored.pending.is_none());
}

/// Issue #4152: E064 played through A095's granted "Major or Minor
/// Improvement" action must still open its printed on-play bake. The action
/// recorded for the grant is the Fishing placement itself, not a minor
/// purchase, so the offer has to be identified by the replay cursor's played
/// card with the trigger space carried as a label. The opened offer survives
/// a save/reload and resolves exactly once.
#[test]
fn a095_granted_e064_opens_the_on_play_bake_and_survives_save_load() {
    const OVEN: &str = "E064";

    let mut definitions = vec![a095(), card_definition(OVEN).expect("E064 definition")];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..13 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2)
        .expect("the E064 grant game set must be valid");

    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::MinorImprovement, index).id)
            .collect()
    };
    let mut seat0 = vec!["A095".to_string()];
    seat0.extend(occupations(0..6));
    seat0.push(OVEN.to_string());
    seat0.extend(minors(0..6));
    assert_eq!(seat0.len(), 14, "seat 0 deals seven occupations and seven minors");
    let mut seat1 = occupations(6..13);
    seat1.extend(minors(6..13));
    assert_eq!(seat1.len(), 14, "seat 1 deals seven occupations and seven minors");

    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1],
        0,
    )
    .expect("the E064 grant game must set up");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".to_string(),
        },
    })
    .expect("A095 must be playable at Lessons");
    // Hand-rigged resources for the granted action (outside the event log, so
    // the canonical save path below is a serde round-trip, the E130 pattern):
    // 2 clay to pay E064 and 1 grain so the on-play bake can open.
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.grain = 1;
    opponent_places(&mut game);

    let Transition::Paused(_) = seat0_takes_fishing(&mut game, true) else {
        panic!("A095 must pause on its granted improvement action");
    };
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, OVEN))
        .expect("the granted action must offer the E064 hand minor");

    let saved = game.save_json().expect("the paused grant must save");
    let mut restored = serde_json::from_str::<Game>(&saved).expect("the paused grant must reload");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.integrity_hash(), game.integrity_hash());

    restored
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");

    // The grant played E064 through the canonical minor-play path, and the
    // AfterCardPlay scan opened the printed on-play bake of the new oven.
    let bake = restored
        .pending()
        .expect("E064's on-play bake must open after the grant resolves");
    assert!(matches!(
        &bake.kind,
        PendingKind::GrantedAction {
            source_card,
            action,
            trigger_space,
            optional,
        } if source_card == OVEN
            && *action == agricola_re_ai::turn_flow_ops::GrantedActionKind::BakeBread
            && *trigger_space == Space::Fishing
            && *optional
    ), "expected E064's optional Fishing-triggered bake grant, got {:?}", bake.kind);
    assert_eq!(bake.context["minor_oven_on_play"], serde_json::json!(true));
    assert!(restored
        .public
        .players[0]
        .played_cards
        .iter()
        .any(|id| id == OVEN));
    assert_eq!(restored.public.players[0].supply.clay, 0, "the grant paid E064's 2 clay");

    // The paused bake survives another save/reload and resolves once on the
    // restored game: 1 grain through the SimpleOven slot yields 3 food.
    let saved = restored.save_json().expect("the paused bake must save");
    let mut restored = serde_json::from_str::<Game>(&saved).expect("the paused bake must reload");
    let food_before = restored.public.players[0].supply.food;
    let grain_before = restored.public.players[0].supply.grain;
    restored
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                    grain: 1,
                }],
            }),
        })
        .expect("the on-play bake must resolve on the restored game");
    assert!(restored.pending.is_none(), "the bake decision is consumed");
    assert_eq!(restored.public.players[0].supply.grain, grain_before - 1);
    assert_eq!(
        restored.public.players[0].supply.food,
        food_before + 3,
        "the SimpleOven slot bakes 1 grain into 3 food"
    );
    restored.validate().expect("the resolved game must stay valid");
}

// ------------------------------------------------------- wiring / dispatch_play

#[test]
fn a095_playing_the_card_itself_grants_nothing() {
    // A095 is an occupation whose only effect is the after-worker trigger: its
    // own play must not grant an improvement or raise a decision.
    let set = a095_set(None);
    let mut cards = CardState {
        hands: vec![vec!["A095".to_string()], vec![]],
        undealt: vec![],
        discarded: BTreeMap::new(),
    };
    let mut players = vec![Player::new(0, 3), Player::new(1, 3)];
    let mut market = Improvement::ALL.to_vec();
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64;
    let mut pending = None;
    // A095 prints no cost and no prerequisite, so the engine's own validate+pay
    // step has nothing to do here: the canonical zone move plus the play
    // dispatcher are the whole observable play chain this test needs.
    let card_id = cards.hands[0].first().cloned().expect("seat 0 holds A095");
    agricola_re_ai::card_zones::hand_to_played(&mut cards.hands[0], &mut players[0], &card_id)
        .expect("the zone move must succeed");
    dispatch_play(
        &set,
        0,
        &card_id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .expect("playing A095 must succeed");
    assert!(pending.is_none(), "the play itself raises no decision");
    assert!(
        players[0].improvements.is_empty(),
        "no improvement is bought"
    );
    assert!(
        players[0].played_cards.iter().any(|id| id == "A095"),
        "the zone move put A095 into the played area"
    );
    // `dispatch_play` owns the printed-points bookkeeping; 0 is the printed
    // value, so the card score stays at 0.
    assert_eq!(players[0].card_points, 0, "0 printed points");
}
