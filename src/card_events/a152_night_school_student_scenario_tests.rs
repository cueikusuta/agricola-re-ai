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
//! Round-start remains inert. The live decision belongs to the returning-home
//! ledger and precedes any harvest planning.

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
fn a152_definition_uses_the_printed_returning_home_timing() {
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
            CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { food_cost: 1 },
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
        "the card effect is a returning-home After effect"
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
    assert_eq!(
        spec["effects"][0]["steps"][0]["operation"],
        "spend_resource"
    );
    assert_eq!(spec["effects"][0]["steps"][0]["target"], "owner");
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "food");
    assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
    assert_eq!(spec["effects"][0]["steps"][1]["operation"], "grant_action");
    assert_eq!(spec["effects"][0]["steps"][1]["target"], "owner");
    assert_eq!(spec["effects"][0]["optional"], serde_json::json!(true));
    assert_eq!(spec["effects"][0]["frequency"], "every_round");
    assert_eq!(spec["effects"][0]["duration"], "permanent");
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
    assert_eq!(
        spec["review"]["test_case_ids"],
        serde_json::json!([
            "A152-normal",
            "A152-not-triggered",
            "A152-no-food",
            "A152-decline"
        ])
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
fn a152_is_dealt_only_in_the_standard_four_player_pool() {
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
        assert_eq!(pool.eligible().contains(&card_id), players == 4);
        let dealt = card_set_from_pool(&registry, &pool);
        assert_eq!(dealt.definition(CARD).is_some(), players == 4);
        assert_eq!(
            card_set_for_game(players, true).definition(CARD).is_some(),
            players == 4
        );
    }
}

fn night_school_work(game: &mut Game, space: Space, detail: Detail) -> Transition {
    game.apply_with_decisions(Action { space, detail })
        .unwrap_or_else(|err| panic!("{space:?}: {err}"))
}

fn night_school_final_action(game: &mut Game, second: Option<Space>) -> Action {
    for (seat, space) in [
        Space::DayLaborer,
        second.unwrap_or(Space::ClayPit),
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Fishing,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ]
    .into_iter()
    .enumerate()
    {
        let detail = if matches!(space, Space::Lessons | Space::ExtraLessons) {
            let id = if space == Space::ExtraLessons { 7 } else { 8 };
            Detail::PlayOccupation {
                card_id: occ_filler(id).id,
            }
        } else {
            Detail::None
        };
        if seat == 7 {
            return Action { space, detail };
        }
        assert!(matches!(
            night_school_work(game, space, detail),
            Transition::Completed
        ));
    }
    unreachable!()
}

fn night_school_round(game: &mut Game, second: Option<Space>) -> Transition {
    let action = night_school_final_action(game, second);
    game.apply_with_decisions(action)
        .expect("final normal worker")
}

fn answer_night_school(game: &mut Game, payload: serde_json::Value) -> Transition {
    game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom { payload })
        .expect("Night-School Student answer resumes")
}

#[test]
fn a152_ordinary_round_then_harvest_can_pause_and_replay() {
    let mut game = game_4p();
    night_school_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    );
    for space in [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        assert!(matches!(
            night_school_work(&mut game, space, Detail::None),
            Transition::Completed
        ));
    }
    assert_eq!(game.public.round, 2);
    let mut no_food = game.clone();
    no_food.public.players[0].supply.food = 0;
    for space in [
        Space::ReedBank,
        Space::ClayPit,
        Space::Forest,
        Space::Fishing,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
    ] {
        assert!(matches!(
            night_school_work(&mut no_food, space, Detail::None),
            Transition::Completed
        ));
    }
    assert_eq!(no_food.public.round, 3);
    assert_eq!(no_food.public.players[0].supply.food, 0);

    // Lookout calls both board spaces Lessons. Another player on Extra Lessons suppresses it.
    let mut extra = game.clone();
    assert!(matches!(
        night_school_round(&mut extra, Some(Space::ExtraLessons)),
        Transition::Completed
    ));
    assert_eq!(extra.public.round, 3);

    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    let food = game.public.players[0].supply.food;
    let pending = game.pending().expect("owner gets the offer");
    assert_eq!(pending.player, 0);
    assert!(crate::returning_home::is_night_school_offer(pending));
    let state = game.state_hash();
    assert!(game
        .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"action": "choose_option", "index": 99}),
        })
        .is_err());
    assert_eq!(game.state_hash(), state);
    answer_night_school(&mut game, serde_json::json!({"action": "decline"}));
    assert_eq!(game.public.players[0].supply.food, food);

    assert!(matches!(
        night_school_round(&mut game, Some(Space::Lessons)),
        Transition::Completed
    ));
    assert_eq!(game.public.round, 4);

    let action = night_school_final_action(&mut game, None);
    let save = game.save_json().expect("save before the last worker");
    let mut replay_last = Game::load_json(&save).expect("rebuild the pre-return placement ledger");
    assert_eq!(
        game.public.returning_home,
        replay_last.public.returning_home
    );
    for game in [&mut game, &mut replay_last] {
        assert!(matches!(
            game.apply_with_decisions(action.clone()).unwrap(),
            Transition::Paused(_)
        ));
    }
    assert_eq!(
        game.public.returning_home,
        replay_last.public.returning_home
    );
    assert_eq!(game.pending(), replay_last.pending());
    assert_eq!(game.public.round, 4, "the harvest waits for the owner");
    let saved = game.save_json().expect("save before answering");
    let mut restored = Game::load_json(&saved).expect("replay an outstanding owner offer");
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.public.returning_home, game.public.returning_home);
    assert_eq!(restored.pending(), game.pending());
    let mut tampered: serde_json::Value = serde_json::from_str(&saved).unwrap();
    tampered["public"]["returning_home"]["placements"]
        .as_array_mut()
        .unwrap()
        .clear();
    assert!(Game::load_json(&tampered.to_string())
        .unwrap_err()
        .contains("Night-School Student"));
    let response =
        serde_json::json!({"action": "choose_option", "index": 0, "manual_harvest":true});
    answer_night_school(&mut restored, response.clone());
    answer_night_school(&mut game, response);
    assert_eq!(
        game.public.round, 4,
        "the human still chooses feeding and breeding"
    );
    assert!(game
        .pending()
        .is_some_and(crate::returning_home::is_night_school_harvest));
    assert_eq!(restored.state_hash(), game.state_hash());
    let stages = game
        .save_json()
        .expect("save between occupation and feeding");
    restored = Game::load_json(&stages).expect("replay the waiting harvest");
    assert!(restored
        .pending()
        .is_some_and(crate::returning_home::is_night_school_harvest));
    assert_eq!(restored.public.returning_home, game.public.returning_home);
    assert_eq!(restored.pending(), game.pending());
    let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
    let mut projected = game.search_clone();
    projected.pending = None;
    let fed = projected
        .project_harvest_after_final_work(Some(&feeding))
        .expect("project feeding");
    let breeding = fed
        .players
        .iter()
        .map(crate::breeding::BreedingPlan::simple)
        .collect::<Vec<_>>();
    let plans = serde_json::json!({"feeding":feeding, "breeding":breeding});
    answer_night_school(&mut restored, plans.clone());
    answer_night_school(&mut game, plans);
    assert_eq!(game.public.round, 5);
    assert!(game.public.players[0]
        .played_cards
        .contains(&occ_filler(1).id));
    assert_eq!(restored.state_hash(), game.state_hash());
    let saved = game.save_json().expect("save after the harvest");
    assert_eq!(
        Game::load_json(&saved)
            .expect("replay answer and harvest")
            .state_hash(),
        game.state_hash()
    );
}

fn night_school_game_with(real_cards: &[(usize, &str)]) -> Game {
    let mut set = game_set_4p();
    let mut hands = game_hands_4p();
    let standard = card_set_for_game(4, true);
    for &(index, id) in real_cards {
        set.definitions.retain(|def| def.id != occ_filler(index).id);
        set.definitions
            .push(standard.definition(id).expect("real occupation").clone());
        hands[0][index] = id.into();
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 152,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("four-player Night-School fixture with real nested occupations")
}

#[test]
fn a152_can_resume_paper_maker_then_site_manager() {
    let mut game = night_school_game_with(&[(1, "B109"), (2, "D095")]);
    for space in [
        Space::Lessons,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::ExtraLessons,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        let detail = match space {
            Space::Lessons => Detail::PlayOccupation {
                card_id: "A152".into(),
            },
            Space::ExtraLessons => Detail::PlayOccupation {
                card_id: "B109".into(),
            },
            _ => Detail::None,
        };
        assert!(matches!(
            night_school_work(&mut game, space, detail),
            Transition::Completed
        ));
    }
    assert_eq!(game.public.round, 2);
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::ResourceMarket,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
    ] {
        night_school_work(&mut game, space, Detail::None);
    }
    let offer = game.pending().expect("Night-School Student");
    let chosen = crate::returning_home::night_school_choices(offer)
        .expect("legal owner occupations")
        .iter()
        .position(|choice| choice.card_id == "D095")
        .expect("Site Manager is a legal occupation");
    let step = answer_night_school(
        &mut game,
        serde_json::json!({"action":"choose_option","index":chosen}),
    );
    assert!(matches!(step, Transition::Paused(_)));
    assert!(game
        .pending()
        .is_some_and(crate::returning_home::is_night_school_paper_maker));
    answer_night_school(&mut game, serde_json::json!({"confirmed":false}));
    let options = crate::returning_home::night_school_site_manager(
        game.pending().expect("Site Manager after Paper Maker"),
    )
    .expect("a legal major purchase");
    let index = options
        .iter()
        .position(|option| option.improvement == Improvement::Joinery)
        .expect("Joinery payable with the normal Site Manager rule");
    let mut copy = Game::load_json(&game.save_json().expect("save during nested offer"))
        .expect("replay nested Site Manager offer");
    let response = serde_json::json!({"option":index,"baking":[]});
    answer_night_school(&mut copy, response.clone());
    answer_night_school(&mut game, response);
    assert_eq!(game.public.round, 3);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Joinery));
    assert_eq!(copy.state_hash(), game.state_hash());
}

#[test]
fn a152_uses_paper_maker_to_fund_occupation_and_can_decline_without_stalling() {
    let mut game = night_school_game_with(&[(1, "B109"), (2, "A116")]);
    for space in [
        Space::Lessons,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::ExtraLessons,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        let detail = match space {
            Space::Lessons => Detail::PlayOccupation {
                card_id: "A152".into(),
            },
            Space::ExtraLessons => Detail::PlayOccupation {
                card_id: "B109".into(),
            },
            _ => Detail::None,
        };
        assert!(matches!(
            night_school_work(&mut game, space, detail),
            Transition::Completed
        ));
    }
    assert_eq!(game.public.round, 2);
    // Forest supplies three wood, then an actual two-wood stable leaves
    // exactly one. No mutation of supply, round, public state or log.
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::FarmExpansion,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
    ] {
        let detail = if space == Space::FarmExpansion {
            Detail::Build {
                rooms: vec![],
                stables: vec![4],
            }
        } else {
            Detail::None
        };
        night_school_work(&mut game, space, detail);
    }
    if game.pending().is_some() {
        answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
    }
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.players[0].supply.wood, 1);
    // Owner works clay/reed only; the real R4 harvest consumes the remaining
    // starting food. Other seats use the wood/grain/food spaces.
    for round in 3..=5 {
        assert_eq!(game.public.round, round);
        for space in [
            Space::ClayPit,
            Space::GrainSeeds,
            Space::Forest,
            Space::Fishing,
            Space::ReedBank,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
        ] {
            night_school_work(&mut game, space, Detail::None);
        }
        if round < 5 && game.pending().is_some() {
            answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
        }
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.wood, 1);
    let offer = game.pending().expect("fundable A152 offer");
    assert!(crate::returning_home::is_night_school_offer(offer));
    let index = crate::returning_home::night_school_choices(offer)
        .expect("occupation options")
        .iter()
        .position(|choice| choice.card_id == "A116")
        .expect("Paper Maker can fund the one-food occupation");
    let parent_save = game.save_json().unwrap();
    let mut restored = Game::load_json(&parent_save).unwrap();
    let choose = serde_json::json!({"action":"choose_option","index":index});
    answer_night_school(&mut game, choose.clone());
    answer_night_school(&mut restored, choose);
    assert_eq!(restored.state_hash(), game.state_hash());
    let child = game.pending().expect("Paper Maker before occupation play");
    assert!(crate::returning_home::is_night_school_paper_maker(child));
    assert!(!game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A116"));
    let child_save = game.save_json().unwrap();
    for confirmed in [true, false] {
        let mut branch = Game::load_json(&child_save).unwrap();
        answer_night_school(&mut branch, serde_json::json!({"confirmed":confirmed}));
        assert_eq!(branch.public.round, 6);
        assert!(branch.pending().is_none());
        let owner = &branch.public.players[0];
        assert_eq!(owner.supply.wood, u32::from(!confirmed));
        assert_eq!(owner.supply.food, u32::from(confirmed));
        assert_eq!(owner.played_cards.iter().any(|id| id == "A116"), confirmed);
        assert_eq!(
            branch.cards.hands[0].iter().any(|id| id == "A116"),
            !confirmed
        );
        let saved = branch.save_json().unwrap();
        assert_eq!(
            Game::load_json(&saved).unwrap().state_hash(),
            branch.state_hash()
        );
    }
}

#[test]
fn a152_can_play_cube_cutter_before_the_same_harvest_feeding() {
    use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
    use crate::pending::{PendingKind, PendingResolution};

    let mut game = night_school_game_with(&[(1, "C098")]);
    night_school_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    );
    for space in [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        assert!(matches!(
            night_school_work(&mut game, space, Detail::None),
            Transition::Completed
        ));
    }
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    let mut started_earlier = game.clone();
    let early_choice =
        crate::returning_home::night_school_choices(started_earlier.pending().unwrap())
            .unwrap()
            .iter()
            .position(|choice| choice.card_id == "C098")
            .unwrap();
    answer_night_school(
        &mut started_earlier,
        serde_json::json!({"action":"choose_option","index":early_choice}),
    );
    answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
    for branch in [&mut game, &mut started_earlier] {
        assert!(matches!(
            night_school_round(branch, None),
            Transition::Paused(_)
        ));
        answer_night_school(branch, serde_json::json!({"action":"decline"}));
        assert_eq!(branch.public.round, 4);
    }
    assert!(matches!(
        night_school_round(&mut started_earlier, None),
        Transition::Paused(_)
    ));
    answer_night_school(
        &mut started_earlier,
        serde_json::json!({"action":"decline","manual_harvest":true}),
    );
    assert!(matches!(started_earlier.pending().map(|p| &p.kind),
        Some(PendingKind::HarvestDecisionWindow(window)) if window.offer.card_id == "C098"));
    assert_eq!(game.public.round, 4);
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    let index = crate::returning_home::night_school_choices(game.pending().unwrap())
        .unwrap()
        .iter()
        .position(|choice| choice.card_id == "C098")
        .unwrap();
    answer_night_school(
        &mut game,
        serde_json::json!({
            "action":"choose_option", "index":index, "manual_harvest":true
        }),
    );
    let pending = game
        .pending()
        .expect("the existing pre-feeding harvest card offer");
    assert!(
        matches!(&pending.kind, PendingKind::HarvestDecisionWindow(window)
        if window.offer.card_id == "C098")
    );
    assert_eq!(pending.context["night_school_field_choices"], true);
    let save = game.save_json().expect("save the existing C098 offer");
    let rebuilt = Game::load_json(&save).expect("replay the existing C098 offer");
    assert_eq!(rebuilt.pending(), game.pending());
    for choice in [
        HarvestDecisionChoice::Accept,
        HarvestDecisionChoice::Decline,
    ] {
        let mut branch = game.clone();
        branch
            .resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans { choice })
            .unwrap();
        assert!(matches!(
            branch.pending().map(|pending| &pending.kind),
            Some(PendingKind::HarvestFeedingPlans)
        ));
        branch
            .resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
                plans: vec![crate::harvest::FeedingPlan::default(); 4],
            })
            .unwrap();
        let plans = branch
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        branch
            .resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans { plans })
            .unwrap();
        assert_eq!(branch.public.round, 5);
        let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
        assert_eq!(replay.state_hash(), branch.state_hash());
    }
}

#[test]
fn a152_headless_chain_declines_after_b060_on_the_final_worker() {
    use crate::engine::RecordedAction;
    use crate::pending::PendingResolution;
    use serde_json::json;

    let mut set = game_set_4p();
    let mut hands = game_hands_4p();
    let standard = card_set_for_game(4, true);
    set.definitions.retain(|def| def.id != min_filler(0).id);
    set.definitions
        .push(standard.definition("B060").expect("real B060").clone());
    hands[0][7] = "B060".into();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 152,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("ordinary setup with A152 and B060");
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A152".into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::Forest, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B060".into(),
            },
        ),
        (Space::GrainSeeds, Detail::None),
        (Space::Copse, Detail::None),
        (Space::Grove, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for space in [
        Space::GrainSeeds,
        Space::MeetingPlace,
        Space::ClayPit,
        Space::ReedBank,
        Space::DayLaborer,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    struct ExplicitPolicy {
        feeding: std::cell::Cell<usize>,
        breeding: std::cell::Cell<usize>,
    }
    impl crate::harvest::HarvestDetailPolicy for ExplicitPolicy {
        fn plan_feeding(&self, _: &crate::model::Observation) -> crate::harvest::FeedingPlan {
            self.feeding.set(self.feeding.get() + 1);
            crate::harvest::FeedingPlan {
                preserve_pairs_first: false,
                ..Default::default()
            }
        }

        fn plan_breeding(&self, obs: &crate::model::Observation) -> crate::breeding::BreedingPlan {
            self.breeding.set(self.breeding.get() + 1);
            crate::breeding::BreedingPlan::simple(&obs.public.players[obs.player_id])
        }
    }
    let policy = ExplicitPolicy {
        feeding: 0.into(),
        breeding: 0.into(),
    };
    for round in [3, 4] {
        assert_eq!(game.public.round, round);
        assert_eq!(game.public.start_player, 1);
        for space in [
            Space::ClayPit,
            Space::ReedBank,
            Space::DayLaborer,
            Space::Forest,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0].supply.grain > 0);
        let action = Action {
            space: Space::Fishing,
            detail: Detail::None,
        };
        let mut interactive = game.clone();
        let step = interactive.apply_with_decisions(action.clone()).unwrap();
        assert!(matches!(step, Transition::Paused(pending) if pending.is_b060_fishing_offer()));
        let step = interactive
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed":false}),
            })
            .unwrap();
        assert!(matches!(step, Transition::Paused(pending)
            if crate::returning_home::is_night_school_offer(&pending)));
        interactive
            .resolve_pending_and_resume(crate::returning_home::night_school_decline())
            .unwrap();
        let mut web = game.clone();
        let step = web
            .apply_web_round_boundary(action.clone(), &crate::harvest::SimpleHarvestDetails)
            .expect("Web preserves the owner's decision after B060's automatic decline");
        assert!(matches!(step, Transition::Paused(pending)
            if crate::returning_home::is_night_school_offer(&pending)));
        let before = game.log.events.len();
        if round == 4 {
            game.apply_with_harvest_policy(action, &policy)
                .expect("preserve the caller's harvest policy");
            assert_eq!((policy.feeding.get(), policy.breeding.get()), (4, 4));
        } else {
            game.apply(action)
                .expect("one-shot caller must drain both defaults");
        }
        assert!(!game.has_pending());
        assert_eq!(game.public.round, round + 1);
        assert_eq!(game.state_hash(), interactive.state_hash());
        let replies = game.log.events[before..]
            .iter()
            .filter_map(|event| {
                match serde_json::from_value::<RecordedAction>(event.payload.clone()).unwrap() {
                    RecordedAction::PendingResolution {
                        resolution: PendingResolution::Custom { payload },
                        ..
                    } => Some(payload),
                    _ => None,
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(replies.len(), 2);
        assert_eq!(replies[0], json!({"confirmed":false}));
        assert_eq!(replies[1]["action"], "decline");
        if round == 4 {
            let feeding = replies[1]["feeding"]
                .as_array()
                .expect("record the caller's feeding plans");
            assert_eq!(feeding.len(), 4);
            assert!(feeding
                .iter()
                .all(|plan| plan["preserve_pairs_first"] == false));
            assert_eq!(replies[1]["breeding"].as_array().unwrap().len(), 4);
        }
        let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.public.returning_home, game.public.returning_home);
        assert_eq!(restored.pending(), game.pending());
    }
}

#[test]
fn a152_cpu_cube_cutter_preserves_the_humans_feeding_turn() {
    use crate::pending::PendingKind;

    let mut set = game_set_4p();
    let mut hands = game_hands_4p();
    let standard = card_set_for_game(4, true);
    set.definitions.retain(|def| def.id != occ_filler(7).id);
    set.definitions
        .push(standard.definition("C098").unwrap().clone());
    hands[1][0] = "C098".into();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 152,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A152".into(),
            },
        ),
        (
            Space::ExtraLessons,
            Detail::PlayOccupation {
                card_id: "C098".into(),
            },
        ),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Copse, Detail::None),
        (Space::Grove, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    for _ in 2..4 {
        assert!(matches!(
            night_school_round(&mut game, None),
            Transition::Paused(_)
        ));
        answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
    }
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    answer_night_school(
        &mut game,
        serde_json::json!({"action":"decline","manual_harvest":true}),
    );
    let offer = game.pending().unwrap();
    assert_eq!(offer.player, 1);
    assert!(
        matches!(&offer.kind, PendingKind::HarvestDecisionWindow(window) if window.offer.card_id == "C098")
    );
    assert!(game.decline_night_school_cpu_field_choices().unwrap());
    assert!(!game.decline_night_school_cpu_field_choices().unwrap());
    let feeding = game.pending().unwrap();
    assert_eq!(feeding.player, 0);
    assert!(matches!(feeding.kind, PendingKind::HarvestFeedingPlans));
    assert_eq!(game.public.round, 4);
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.pending(), game.pending());
    assert_eq!(restored.public.returning_home, game.public.returning_home);
}

#[test]
fn a152_resolves_beer_table_and_cube_cutter_in_both_seat_orders_before_feeding() {
    use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
    use crate::pending::{PendingKind, PendingResolution};

    for cube_cutter_first in [false, true] {
        let standard = card_set_for_game(4, true);
        let mut set = game_set_4p();
        let mut hands = game_hands_4p();
        set.definitions
            .retain(|def| def.id != occ_filler(7).id && def.id != min_filler(0).id);
        set.definitions
            .push(standard.definition("C098").unwrap().clone());
        set.definitions
            .push(standard.definition("C029").unwrap().clone());
        hands[1][0] = "C098".into();
        hands[0][7] = "C029".into();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 152,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (space, detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A152".into(),
                },
            ),
            (
                Space::ExtraLessons,
                Detail::PlayOccupation {
                    card_id: "C098".into(),
                },
            ),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Copse, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        for (space, detail) in [
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "C029".into(),
                },
            ),
            (Space::ClayPit, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Copse, Detail::None),
            (Space::Grove, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        for space in [
            Space::DayLaborer,
            if cube_cutter_first {
                Space::MeetingPlace
            } else {
                Space::ClayPit
            },
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::Copse,
            Space::Grove,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(
            game.public.start_player,
            if cube_cutter_first { 1 } else { 0 }
        );
        assert!(matches!(
            night_school_round(&mut game, None),
            Transition::Paused(_)
        ));
        answer_night_school(
            &mut game,
            serde_json::json!({"action":"decline","manual_harvest":true}),
        );

        let expected = if cube_cutter_first {
            ["C098", "C029"]
        } else {
            ["C029", "C098"]
        };
        let food_before = game.public.players[1].supply.food;
        let point_before = game.public.players[0].bonus_points;
        let mut last_id = 0;
        for expected_card in expected {
            let pending = game.pending().expect("field bonus precedes feeding");
            assert_eq!(
                crate::returning_home::night_school_field_bonus(pending),
                Some(expected_card)
            );
            assert!(pending.id > last_id);
            last_id = pending.id;
            let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
            assert_eq!(restored.pending(), game.pending());
            if expected_card == "C098" {
                assert!(game.decline_night_school_cpu_field_choices().unwrap());
            } else {
                game.resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans {
                    choice: HarvestDecisionChoice::Accept,
                })
                .unwrap();
            }
            assert_eq!(
                game.public.round, 4,
                "neither field answer should advance the round"
            );
        }
        let feeding = game.pending().unwrap();
        assert_eq!(feeding.player, 0);
        assert!(matches!(feeding.kind, PendingKind::HarvestFeedingPlans));
        assert_eq!(game.public.players[0].bonus_points, point_before + 2);
        assert_eq!(game.public.players[1].supply.food, food_before + 1);
        game.resolve_pending_and_resume(PendingResolution::HarvestFeedingPlans {
            plans: vec![crate::harvest::FeedingPlan::default(); 4],
        })
        .unwrap();
        let plans = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        game.resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans { plans })
            .unwrap();
        assert_eq!(game.public.round, 5);
        let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(game.state_hash(), replay.state_hash());
        assert_eq!(game.public.returning_home, replay.public.returning_home);
        assert_eq!(game.pending(), replay.pending());
    }
}

#[test]
fn a152_manual_harvest_uses_the_existing_c124_web_default_after_breeding() {
    use crate::pending::{PendingKind, PendingResolution};

    let mut game = night_school_game_with(&[(1, "C124")]);
    night_school_work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    );
    for space in [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::Forest,
        Space::Copse,
        Space::Grove,
    ] {
        assert!(matches!(
            night_school_work(&mut game, space, Detail::None),
            Transition::Completed
        ));
    }
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    let index = crate::returning_home::night_school_choices(game.pending().unwrap())
        .unwrap()
        .iter()
        .position(|choice| choice.card_id == "C124")
        .unwrap();
    answer_night_school(
        &mut game,
        serde_json::json!({"action":"choose_option","index":index}),
    );
    assert_eq!(game.public.round, 3);
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
    assert!(matches!(
        night_school_round(&mut game, None),
        Transition::Paused(_)
    ));
    answer_night_school(
        &mut game,
        serde_json::json!({"action":"decline","manual_harvest":true}),
    );
    assert!(game
        .pending()
        .is_some_and(crate::returning_home::is_night_school_harvest));
    let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
    let mut projected = game.search_clone();
    projected.pending = None;
    let fed = projected
        .project_harvest_after_final_work(Some(&feeding))
        .unwrap();
    let breeding: Vec<_> = fed
        .players
        .iter()
        .map(crate::breeding::BreedingPlan::simple)
        .collect();
    let stone = game.public.players[0].supply.stone;
    let step = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"feeding":feeding,"breeding":breeding}),
        })
        .unwrap();
    assert!(matches!(&step, Transition::Paused(pending)
        if matches!(&pending.kind, PendingKind::HarvestDecisionWindow(window)
            if window.offer.card_id == "C124")));
    crate::web::finish_web_followups(&mut game, step).unwrap();
    assert_eq!(game.public.round, 5);
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.stone, stone);
    let replayed = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(game.state_hash(), replayed.state_hash());
    assert_eq!(game.public.returning_home, replayed.public.returning_home);
    assert_eq!(game.pending(), replayed.pending());
}

#[test]
fn a152_round_fourteen_answer_preserves_the_final_manual_harvest_and_replay() {
    use crate::pending::PendingResolution;

    for accept in [false, true] {
        let mut game = game_4p();
        night_school_work(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        );
        for space in [
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::Forest,
            Space::Copse,
            Space::Grove,
        ] {
            night_school_work(&mut game, space, Detail::None);
        }
        for round in 2..=13 {
            assert_eq!(game.public.round, round);
            assert!(matches!(
                night_school_round(&mut game, None),
                Transition::Paused(_)
            ));
            answer_night_school(&mut game, serde_json::json!({"action":"decline"}));
        }
        assert_eq!(game.public.round, 14);
        let last_work = night_school_final_action(&mut game, None);
        let before = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(before.public.returning_home, game.public.returning_home);
        assert!(matches!(
            game.apply_with_decisions(last_work).unwrap(),
            Transition::Paused(_)
        ));
        let awaiting = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(awaiting.pending(), game.pending());
        assert_eq!(awaiting.public.returning_home, game.public.returning_home);
        let card = occ_filler(1).id;
        let index = crate::returning_home::night_school_choices(game.pending().unwrap())
            .unwrap()
            .iter()
            .position(|choice| choice.card_id == card)
            .unwrap();
        let food = game.public.players[0].supply.food;
        let answer = if accept {
            serde_json::json!({"action":"choose_option","index":index,"manual_harvest":true})
        } else {
            serde_json::json!({"action":"decline","manual_harvest":true})
        };
        answer_night_school(&mut game, answer);
        assert_eq!(game.public.players[0].supply.food, food - u32::from(accept));
        assert_eq!(game.public.players[0].played_cards.contains(&card), accept);
        assert!(!game.public.finished);
        assert!(game
            .pending()
            .is_some_and(crate::returning_home::is_night_school_harvest));

        let awaiting_feeding = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(awaiting_feeding.pending(), game.pending());
        assert_eq!(
            awaiting_feeding.public.returning_home,
            game.public.returning_home
        );
        let feeding = vec![crate::harvest::FeedingPlan::default(); 4];
        let mut projected = game.search_clone();
        projected.pending = None;
        let fed = projected
            .project_harvest_after_final_work(Some(&feeding))
            .unwrap();
        let breeding: Vec<_> = fed
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        let step = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"feeding":feeding,"breeding":breeding}),
            })
            .unwrap();
        crate::web::finish_web_followups(&mut game, step).unwrap();
        assert!(game.public.finished);
        assert_eq!(game.public.round, 14);
        assert!(!game.has_pending());
        let replayed = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(replayed.state_hash(), game.state_hash());
        assert_eq!(replayed.public.returning_home, game.public.returning_home);
        assert_eq!(replayed.pending(), game.pending());
    }
}

#[test]
fn a152_keeps_its_saved_effect_identifier() {
    let saved = serde_json::json!({
        "StartRoundPlayOccupationIfLessonsUnderused": {"food_cost": 1}
    });
    let effect: CardEffect = serde_json::from_value(saved.clone()).unwrap();
    assert!(matches!(
        &effect,
        CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { food_cost: 1 }
    ));
    assert_eq!(serde_json::to_value(effect).unwrap(), saved);
}
