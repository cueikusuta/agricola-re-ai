//! A152 夜学生 (Night-School Student) scenario tests through the real game
//! engine. `tests/` is a protected path in this change, so the module lives
//! next to the other card scenario suites (`a109`, `a095`, `a103`).
//!
//! Printed rule (ledger `data/bga-card-base-ledger.csv` row A152; the
//! returning-home interpretation is recorded in `docs/rule-decisions.md`): in
//! each returning-home phase where no player returns a person from the
//! Lessons action space, the owner may pay 1 food as the occupation cost to
//! play one occupation. The structured contract is
//! `data/bga-card-specs/A152.json`.
//!
//! Engine state on this base: the definition is registered through
//! `verified_round_start_cards()`, but the effect stays dormant. The
//! `StartRoundPlayOccupationIfLessonsUnderused` handler is an intentional
//! no-op and `effect_condition_holds` returns `false` for it, because a
//! round-start `PendingDecision` has no resolution window and the engine has
//! no round-start hand-card choice channel. `CardPool::new` excludes the card
//! from every deal pool for the same reason. These tests pin that dormancy,
//! the 4-player-only guard, and the absence of any pending decision, event
//! budget use or state change, so wiring the live mechanism later cannot
//! silently regress the boundaries fixed here.
//!
//! Note that the spec contract cases (`A152-normal` / `A152-not-triggered`)
//! describe the intended printed effect, which the engine does not apply yet;
//! the tests here therefore assert the dormant behaviour of the live path
//! rather than the contract outcomes.

use crate::card_effect_meta;
use crate::card_events::{dispatch_start_round, TriggerPhase};
use crate::card_pool::{Eligibility, ReviewStatus};
use crate::cards::{
    card_set_for_game, verified_round_start_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, CardState, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Improvement, Player, Space};
use crate::pending::{PendingDecision, Transition};
use crate::registry::{build_default_registry, card_set_from_pool, CardPool};
use std::collections::{BTreeMap, BTreeSet};

const CARD: &str = "A152";
const SPEC: &str = include_str!("../../data/bga-card-specs/A152.json");

fn a152() -> CardDefinition {
    verified_round_start_cards()
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("A152 must be defined in verified_round_start_cards")
}

fn set_with_a152() -> CardSet {
    CardSet {
        definitions: vec![a152()],
    }
}

fn occ_filler(index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("A152_FILLER_OCC_{index}"),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn min_filler(index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("A152_FILLER_MIN_{index}"),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A152 plus 27 filler occupations (indices 1..=27) and 28 filler minor
/// improvements: the four-seat seven-cards-per-kind floor is 28 cards of each
/// kind, and the occupation side reaches it with A152 included.
fn game_set_4p() -> CardSet {
    let mut definitions = vec![a152()];
    for index in 1..28 {
        definitions.push(occ_filler(index));
    }
    for index in 0..28 {
        definitions.push(min_filler(index));
    }
    let set = CardSet { definitions };
    set.validate(4)
        .expect("the four-player A152 scenario set must be valid");
    set
}

/// Starting hands over [`game_set_4p`]: A152 fills one of seat 0's seven
/// occupations, occupation fillers 1..=27 cover the other 27 occupation
/// slots, and the 28 minor fillers are all dealt. Every card is dealt once.
fn game_hands_4p() -> Vec<Vec<String>> {
    let mut hands = Vec::new();
    for seat in 0..4 {
        let mut hand: Vec<String> = if seat == 0 {
            // A152 takes one of seat 0's seven occupations, so seat 0 needs
            // the six occupation fillers 1..=6.
            let mut occs = vec![CARD.to_string()];
            occs.extend((1..7).map(|index| occ_filler(index).id));
            occs
        } else {
            // Seats 1..=3 take the remaining fillers 7..=27, seven each.
            (seat * 7..seat * 7 + 7)
                .map(|index| occ_filler(index).id)
                .collect()
        };
        let range = (seat * 7)..(seat * 7 + 7);
        hand.extend(range.map(|index| min_filler(index).id));
        assert_eq!(hand.len(), 14, "seat {seat} deals seven of each kind");
        hands.push(hand);
    }
    hands
}

fn game_4p() -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 152,
            additional_action_space_enabled: false,
        },
        game_set_4p(),
        game_hands_4p(),
        0,
    )
    .expect("the four-player A152 scenario game must set up")
}

/// Outcome of one `dispatch_start_round` call over an A152-only card set.
struct DispatchOutcome {
    transition: Transition,
    before: Vec<Player>,
    after: Vec<Player>,
    pending: Option<PendingDecision>,
    budget: u32,
    cards: CardState,
}

fn dispatch_a152(
    players_count: usize,
    owner: usize,
    food: u32,
    used_spaces: &BTreeSet<Space>,
) -> DispatchOutcome {
    let set = set_with_a152();
    let mut cards = CardState::default();
    let mut players: Vec<Player> = (0..players_count).map(|id| Player::new(id, 0)).collect();
    players[owner].played_cards.push(CARD.to_string());
    players[owner].supply.set(Good::Food, food);
    let before = players.clone();
    let mut market: Vec<Improvement> = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 100u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let transition = dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut delayed_well,
        2,
        used_spaces,
        &mut accumulations,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .expect("dispatch_start_round must succeed");
    DispatchOutcome {
        transition,
        before,
        after: players,
        pending,
        budget,
        cards,
    }
}

#[test]
fn a152_definition_and_spec_record_dormant_round_start() {
    let card = a152();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "A152 has no printed play cost");
    assert_eq!(card.points, 0, "A152 prints 0 victory points");
    assert!(card.use_limit.is_none(), "A152 has no per-round use limit");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::StartRoundPlayOccupationIfLessonsUnderused { food_cost: 1 },
        ]
    );
    assert_eq!(
        card_effect_meta::meta(&card.effects[0]).phase,
        TriggerPhase::Replace,
        "the four-player requirement is a Replace-phase prerequisite, not a trigger"
    );
    assert_eq!(
        card_effect_meta::meta(&card.effects[1]).phase,
        TriggerPhase::After,
        "the card effect is dispatched in the round-start After scan"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A152 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "夜学生");
    assert_eq!(spec["identity"]["name_en"], "Night-School Student");
    assert_eq!(spec["bga"]["eligibility"]["2"], "no");
    assert_eq!(spec["bga"]["eligibility"]["3"], "no");
    assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "returning_home_phase");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "lessons_returned_count"
    );
    assert_eq!(spec["effects"][0]["conditions"][0]["params"]["equals"], 0);
    assert_eq!(
        spec["effects"][0]["steps"][0]["operation"],
        "spend_resource"
    );
    assert_eq!(spec["effects"][0]["steps"][0]["target"], "owner");
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "food");
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
    assert_eq!(spec["effects"][0]["steps"][1]["operation"], "grant_action");
    assert_eq!(spec["effects"][0]["steps"][1]["target"], "owner");
    assert_eq!(
        spec["effects"][0]["steps"][1]["params"]["action"],
        "play_occupation_from_hand"
    );
    assert_eq!(spec["effects"][0]["optional"], serde_json::json!(true));
    assert_eq!(spec["effects"][0]["frequency"], "every_round");
    assert_eq!(spec["effects"][0]["duration"], "permanent");
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
    assert_eq!(spec["review"]["status"], "needs_resolution");
    assert_eq!(
        spec["review"]["test_case_ids"],
        serde_json::json!(["A152-normal", "A152-not-triggered"])
    );
}

#[test]
fn a152_player_count_guard_rejects_two_and_three_players() {
    let set = set_with_a152();
    for players in [2usize, 3] {
        let projection_error = set
            .projected_for_players(players)
            .expect_err("A152 has no active effect below four players");
        assert!(
            projection_error.contains("A152") && projection_error.contains("no active effects at"),
            "unexpected projection error at {players} players: {projection_error}"
        );
        let validation_error = set
            .validate(players)
            .expect_err("an unprojected A152 set must be rejected below four players");
        assert!(
            validation_error.contains("A152")
                && validation_error
                    .contains("carries an effect guarded for a different player count"),
            "unexpected validation error at {players} players: {validation_error}"
        );
    }

    let projected = set
        .projected_for_players(4)
        .expect("A152 keeps both effects at four players");
    assert_eq!(projected.definitions.len(), 1);
    assert_eq!(projected.definitions[0].effects, a152().effects);

    let registry = build_default_registry().expect("registry build failed");
    let registered = registry
        .get_by_external(CARD)
        .expect("A152 must stay registered in the default registry");
    assert_eq!(registered.review.eligibility_at(2), Some(Eligibility::No));
    assert_eq!(registered.review.eligibility_at(3), Some(Eligibility::No));
    assert_eq!(registered.review.eligibility_at(4), Some(Eligibility::Yes));
}

#[test]
fn a152_dispatch_start_round_stays_dormant_for_every_condition_split() {
    let scenarios: [(&str, usize, usize, u32, BTreeSet<Space>); 8] = [
        (
            "4 players, owner 0, Lessons used, 1 food",
            4,
            0,
            1,
            BTreeSet::from([Space::Lessons]),
        ),
        (
            "4 players, owner 0, Lessons unused (Forest only)",
            4,
            0,
            1,
            BTreeSet::from([Space::Forest]),
        ),
        (
            "4 players, owner 0, no used space",
            4,
            0,
            1,
            BTreeSet::new(),
        ),
        (
            "4 players, non-owner 2, Lessons used",
            4,
            2,
            1,
            BTreeSet::from([Space::Lessons]),
        ),
        (
            "4 players, owner 0, Lessons used, 0 food",
            4,
            0,
            0,
            BTreeSet::from([Space::Lessons]),
        ),
        (
            "4 players, owner 0, Lessons used with other spaces, 5 food",
            4,
            0,
            5,
            BTreeSet::from([Space::Forest, Space::ClayPit, Space::Lessons]),
        ),
        (
            "3 players raw dispatch with A152 present",
            3,
            0,
            1,
            BTreeSet::from([Space::Lessons]),
        ),
        (
            "2 players raw dispatch with A152 present",
            2,
            0,
            1,
            BTreeSet::from([Space::Lessons]),
        ),
    ];
    for (label, players_count, owner, food, used_spaces) in scenarios {
        let outcome = dispatch_a152(players_count, owner, food, &used_spaces);
        assert_eq!(
            outcome.transition,
            Transition::Completed,
            "{label}: a dormant handler must complete the round-start dispatch"
        );
        assert!(
            outcome.pending.is_none(),
            "{label}: A152 must not raise a pending decision"
        );
        assert_eq!(
            outcome.after, outcome.before,
            "{label}: A152 must not change any player state"
        );
        assert_eq!(
            outcome.after[owner].supply.food, food,
            "{label}: the 1-food occupation cost must not be paid while the effect is dormant"
        );
        assert_eq!(
            outcome.after[owner].played_cards,
            vec![CARD.to_string()],
            "{label}: no occupation may be played by the dormant effect"
        );
        assert_eq!(
            outcome.budget, 100,
            "{label}: a dormant effect consumes no event budget"
        );
        assert_eq!(
            outcome.cards,
            CardState::default(),
            "{label}: no hand card may move during the dormant dispatch"
        );
    }
}

#[test]
fn a152_game_start_round_stays_dormant_in_four_player_game() {
    let mut game = game_4p();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    game.public.players[0].supply.set(Good::Food, 5);

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_string(),
        },
    })
    .expect("A152 must be playable as the free first occupation at four players");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(
        game.public.players[0].supply.food, 5,
        "playing A152 itself pays no food and triggers no effect"
    );
    assert!(!game.has_pending());

    // `Game::start_round` clears `public.used` before it dispatches the
    // round-start triggers, so the dispatcher receives an empty used-space
    // set. That alone already hides a raw Lessons use; on top of it, the
    // A152 handler is dormant, so every round start must be a no-op.
    for round in 2..=4 {
        let food_before: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|player| player.supply.food)
            .collect();
        let played_before = game.public.players[0].played_cards.len();
        game.start_round()
            .unwrap_or_else(|error| panic!("advance to round {round} must succeed: {error}"));
        assert_eq!(game.public.round, round);
        assert!(
            !game.has_pending(),
            "round {round}: A152 must not create a pending decision"
        );
        let food_after: Vec<u32> = game
            .public
            .players
            .iter()
            .map(|player| player.supply.food)
            .collect();
        assert_eq!(
            food_after, food_before,
            "round {round}: the dormant effect must not spend or grant food"
        );
        assert_eq!(
            game.public.players[0].played_cards.len(),
            played_before,
            "round {round}: the dormant effect must not play a hand occupation"
        );
        game.validate()
            .unwrap_or_else(|error| panic!("round {round} must stay valid: {error}"));
    }
}

#[test]
fn a152_is_registered_but_excluded_from_every_deal_pool() {
    let registry = build_default_registry().expect("registry build failed");
    let registered = registry
        .get_by_external(CARD)
        .expect("A152 must stay in the default registry");
    assert_eq!(registered.kind, CardKind::Occupation);
    assert!(registered.cost.is_empty());
    assert_eq!(registered.points, 0);
    assert_eq!(registered.effects, a152().effects);
    assert_eq!(
        registered.review.review_status,
        ReviewStatus::Unverified,
        "the registry review stays unverified"
    );
    let card_id = registry
        .card_id(CARD)
        .expect("A152 must have a registry CardId");
    for players in 2..=4 {
        let pool = CardPool::new(&registry, players);
        assert!(
            !pool.eligible().contains(&card_id),
            "{players} players: A152 must stay out of the deal pool while its effect is dormant"
        );
        let dealt = card_set_from_pool(&registry, &pool);
        assert!(
            dealt.definition(CARD).is_none(),
            "{players} players: the pool-derived set must not contain A152"
        );
        assert!(
            card_set_for_game(players, true).definition(CARD).is_none(),
            "{players} players: card_set_for_game must not deal A152"
        );
    }
}
