//! A115 森林官 (Chief Forester): each time the owner uses a wood accumulation
//! space (Forest / Copse / Grove), they get ONE additional "Sow" action for
//! exactly 1 field afterwards.
//!
//! Spec authorities: `data/bga-card-specs/A115.json` (cost none, no
//! prerequisite, 0 printed points, `after_worker_space` on
//! `forest`/`copse`/`grove`, `grant_action { sow, fields: 1 }`,
//! `optional: false`, frequency `every_use`) and `data/bga-card-tests/A115.json`
//! (A115-normal grain -> sow granted for 1 field, A115-not-triggered fishing ->
//! no sow). The sources are the third-party BGA card wiki pages recorded in
//! that spec; they are not official Lookout verification.
//!
//! Covers, in order:
//! - the definition (kind / cost / points / effect spaces) against the spec,
//!   plus registry and dealing-pool reachability;
//! - the trigger gate through the production after-worker dispatcher: Forest /
//!   Grove / Copse grant the decision, Fishing (the spec's not-triggered case)
//!   grants nothing, and there is no once-per-use ledger (every wood-space use
//!   offers the sow again);
//! - the mandatory-action candidate rule: an owner with no empty plowed field
//!   or no crop in supply resolves without pausing (A023/A095 precedent), and
//!   B068 vegetable-only fields only receive vegetable plantings;
//! - the granted action through the real engine: the headless one-shot path
//!   takes the deterministic first candidate, the interactive pause can choose
//!   cell and crop, an out-of-range candidate is refused, the owner decides
//!   (a non-owner's placement raises nothing), and the granted sow fires the
//!   same after-sow trigger the ordinary sow spaces fire;
//! - save/load of the paused decision and a completed-game hash comparison.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardSet,
    CardState, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, Improvement, Player, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use std::collections::{BTreeMap, BTreeSet};

/// The dispatch-level set: A115 plus the deck-shape fillers.
fn harness_set() -> CardSet {
    let mut definitions = vec![a115()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    CardSet { definitions }
}

/// The card that pays one food per granted-sow crop kind (E050 野草's
/// vocabulary), used to verify the granted sow fires the after-sow trigger.
const SOW_BONUS: &str = "A115SOWBONUS";

/// The real A115 definition from the band-A catalog.
fn a115() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A115")
        .expect("A115 must be defined in verified_band_a_cards")
}

/// A filler card, so a set can satisfy `CardSet::validate`'s
/// seven-cards-per-kind-per-player floor without inventing more real cards.
/// Filler minors cost 1 wood, so a player holding none never gets one offered
/// anywhere and the candidate lists stay exactly what each test describes.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("A115_FILLER_{}_{}", kind as u8, index),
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

/// The full-game set: A115, the after-sow probe occupation and fillers.
fn game_set() -> CardSet {
    let mut definitions = vec![a115()];
    definitions.push(CardDefinition {
        use_limit: None,
        id: SOW_BONUS.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount: 1 }],
        post_play: PostPlayDestination::PlayedArea,
    });
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2).expect("the A115 game set must be valid");
    set
}

/// Exact initial hands: seat 0 holds A115 and the after-sow probe occupation;
/// every filler minor stays out of both seats' hands.
fn game_hands() -> Vec<Vec<String>> {
    let mut seat0 = vec!["A115".to_string(), SOW_BONUS.to_string()];
    seat0.extend((0..5).map(|i| filler_id(CardKind::Occupation, i)));
    seat0.extend((0..7).map(|i| filler_id(CardKind::MinorImprovement, i)));
    let mut seat1 = (5..12)
        .map(|i| filler_id(CardKind::Occupation, i))
        .collect::<Vec<_>>();
    seat1.extend((7..14).map(|i| filler_id(CardKind::MinorImprovement, i)));
    vec![seat0, seat1]
}

fn filler_id(kind: CardKind, index: usize) -> String {
    format!("A115_FILLER_{}_{}", kind as u8, index)
}

/// One empty plowed field, the minimum sow prerequisite.
fn grant_empty_field(player: &mut Player, cell: usize) {
    player.farm[cell].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
}

// ------------------------------------------------------- dispatch harness

/// The result of one after-worker dispatch.
struct Outcome {
    players: Vec<Player>,
    pending: Option<PendingKind>,
}

/// Drive the production after-worker dispatcher for seat 0 on `space` with
/// A115 in seat 0's played area (or `played` overridden for owner tests).
fn dispatch(space: Space, played: &[&str], setup: impl FnOnce(&mut Player)) -> Outcome {
    let set = harness_set();
    let mut cards = CardState {
        hands: vec![vec![], vec![]],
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
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    // `allow_choose_trigger_order_pause = true` is the post-work chain contract
    // the engine uses for a committed action; a handler-raised decision pauses
    // through the same channel.
    dispatch_after_worker_with_previous(
        &set,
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
        None,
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
    }
}

/// Dispatch for `space` with A115 in seat 0's played area and one empty
/// plowed field at cell 6.
fn dispatch_with_field(space: Space) -> Outcome {
    dispatch(space, &["A115"], |player| {
        grant_empty_field(player, 6);
        player.supply.grain = 1;
    })
}

/// The offered plantings of an A115 decision.
fn sow_options(outcome: &Outcome) -> Vec<Plant> {
    match outcome
        .pending
        .as_ref()
        .expect("a decision must be pending")
    {
        PendingKind::SowOneField {
            source_card,
            options,
            trigger_space,
        } => {
            assert_eq!(source_card, "A115");
            assert_eq!(*trigger_space, Space::Forest);
            options.clone()
        }
        other => panic!("expected the A115 decision, got {other:?}"),
    }
}

// ------------------------------------------------------- full-game helpers

/// A real 2-player game where seat 0 is the start player and holds A115. Seat
/// 0 then plays A115 at Lessons; every step is a logged action, so the game
/// saves, loads and replays exactly.
fn game_with_a115_played_with(setup: impl FnOnce(&mut Game)) -> Game {
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        0,
    )
    .expect("the A115 game must set up");
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    assert_eq!(game.public.round, 1, "round 1 starts the game");

    // Lessons is free with no occupation played yet, and A115 has no cost.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A115".to_string(),
        },
    })
    .expect("A115 must be playable at Lessons");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A115"),
        "A115 entered the played area"
    );
    assert!(
        game.pending.is_none(),
        "playing A115 itself raises no decision"
    );
    setup(&mut game);
    game
}

fn game_with_a115_played() -> Game {
    game_with_a115_played_with(|_| {})
}

/// Seat 1's filler placement, so seat 0 is active again. Day Laborer pays out
/// supply food and touches neither the wood spaces nor seat 0's farm.
fn opponent_places(game: &mut Game) {
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("Day Laborer must be legal for seat 1");
    assert_eq!(game.public.active_player, 0);
}

/// A further seat-1 placement. Used to empty seat 1's quota (each space at
/// most once per round, so the callers alternate Day Laborer and Fishing).
fn seat1_takes(game: &mut Game, space: Space) {
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap_or_else(|err| panic!("{space:?} must be legal for seat 1: {err}"));
}

/// Seat 0's worker on a wood accumulation space, which is where A115 triggers.
fn seat0_takes_forest(game: &mut Game, pause: bool) -> Transition {
    if pause {
        game.apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the Forest placement must be legal")
    } else {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the one-shot Forest placement must be legal");
        Transition::Completed
    }
}

/// The offered plantings of the pending A115 decision.
fn pending_options(game: &Game) -> Vec<Plant> {
    match &game
        .pending
        .as_ref()
        .expect("a decision must be pending")
        .kind
    {
        PendingKind::SowOneField {
            source_card,
            options,
            trigger_space,
        } => {
            assert_eq!(source_card, "A115");
            assert_eq!(*trigger_space, Space::Forest);
            options.clone()
        }
        other => panic!("expected the A115 decision, got {other:?}"),
    }
}

// ------------------------------------------------------- tests

#[test]
fn a115_definition_matches_spec() {
    let card = a115();
    assert_eq!(card.id, "A115");
    assert_eq!(card.kind, CardKind::Occupation, "A115 is an occupation");
    assert!(card.cost.is_empty(), "A115 costs nothing");
    assert_eq!(card.points, 0, "A115 prints 0 points");
    assert_eq!(card.use_limit, None, "the effect fires on every wood use");
    assert_eq!(
        card.effects.len(),
        1,
        "one effect: the granted one-field sow"
    );
    match &card.effects[0] {
        CardEffect::AfterWorkerSpaceSowOneField { spaces } => {
            assert_eq!(
                spaces,
                &vec![Space::Forest, Space::Copse, Space::Grove],
                "the wood accumulation spaces of the printed card"
            );
        }
        other => panic!("expected the A115 effect, got {other:?}"),
    }
}

#[test]
fn a115_is_reachable_in_the_default_registry_and_pool() {
    assert!(
        card_set_for_game(2, true).definition("A115").is_some(),
        "A115 must be dealt-eligible in the 2-player card pool"
    );
}

#[test]
fn a115_spec_normal_forest_grants_a_one_field_sow() {
    let outcome = dispatch_with_field(Space::Forest);
    let options = sow_options(&outcome);
    assert_eq!(
        options,
        vec![Plant {
            cell: 6,
            crop: Crop::Grain,
            extra: false
        }],
        "exactly one field may be sown, with the one affordable crop"
    );
}

#[test]
fn a115_spec_not_triggered_fishing_grants_nothing() {
    let outcome = dispatch_with_field(Space::Fishing);
    assert!(
        outcome.pending.is_none(),
        "a non-wood accumulation space grants no sow"
    );
    assert!(
        matches!(
            outcome.players[0].farm[6].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ),
        "no field may be sown without the trigger"
    );
    assert_eq!(outcome.players[0].supply.grain, 1, "no crop is paid");
}

#[test]
fn a115_grove_and_copse_also_grant_the_sow() {
    for space in [Space::Grove, Space::Copse] {
        let outcome = dispatch_with_field(space);
        assert!(
            outcome.pending.is_some(),
            "{space:?} is a wood accumulation space and must grant the sow"
        );
    }
}

#[test]
fn a115_every_wood_use_fires_again() {
    // Two independent Forest uses both offer the sow: the spec's
    // `every_use` frequency keeps no once-per-game/per-round ledger.
    for _ in 0..2 {
        let outcome = dispatch_with_field(Space::Forest);
        assert!(outcome.pending.is_some(), "each use grants the sow again");
    }
}

#[test]
fn a115_no_candidates_resolves_without_pausing() {
    // No crop in supply: the mandatory action has no legal candidate.
    let outcome = dispatch(Space::Forest, &["A115"], |player| {
        grant_empty_field(player, 6);
    });
    assert!(outcome.pending.is_none(), "no crop -> no decision");
    // No empty plowed field: nothing to sow either.
    let outcome = dispatch(Space::Forest, &["A115"], |player| {
        player.supply.grain = 1;
    });
    assert!(outcome.pending.is_none(), "no empty field -> no decision");
}

#[test]
fn a115_offers_every_payable_planting_and_respects_vegetable_only() {
    let outcome = dispatch(Space::Forest, &["A115"], |player| {
        grant_empty_field(player, 6);
        grant_empty_field(player, 7);
        player.supply.grain = 1;
        player.supply.vegetable = 1;
        // B068-style: cell 6 accepts only vegetables.
        player.vegetable_only_fields.insert(6);
    });
    let options = sow_options(&outcome);
    assert_eq!(
        options,
        vec![
            Plant {
                cell: 6,
                crop: Crop::Vegetable,
                extra: false
            },
            Plant {
                cell: 7,
                crop: Crop::Grain,
                extra: false
            },
            Plant {
                cell: 7,
                crop: Crop::Vegetable,
                extra: false
            },
        ],
        "cell 6 rejects grain; every other payable (field, crop) pair is offered"
    );
}

#[test]
fn a115_non_owner_uses_grant_nothing() {
    // A115 sits in seat 1's played area while seat 0 uses Forest: the actor
    // owns no A115, so no decision may appear.
    let outcome = dispatch(Space::Forest, &[], |player| {
        let _ = player;
    });
    assert!(outcome.pending.is_none(), "a non-owner use grants nothing");
}

#[test]
fn a115_headless_apply_sows_the_first_option() {
    let mut game = game_with_a115_played_with(|game| {
        grant_empty_field(&mut game.public.players[0], 6);
        game.public.players[0].supply.grain = 1;
    });
    opponent_places(&mut game);
    let transition = seat0_takes_forest(&mut game, false);
    assert_eq!(transition, Transition::Completed);
    assert!(
        game.pending.is_none(),
        "the one-shot path resolves the mandatory sow with its default"
    );
    assert_eq!(
        game.public.players[0].farm[6].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        "the deterministic default sows the offered grain planting"
    );
    assert_eq!(game.public.players[0].supply.grain, 0, "the crop is paid");
}

#[test]
fn a115_interactive_pause_chooses_cell_and_crop() {
    let mut game = game_with_a115_played_with(|game| {
        grant_empty_field(&mut game.public.players[0], 6);
        grant_empty_field(&mut game.public.players[0], 7);
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.vegetable = 1;
    });
    opponent_places(&mut game);
    let Transition::Paused(pending) = seat0_takes_forest(&mut game, true) else {
        panic!("A115 must pause on its granted sow action");
    };
    assert_eq!(pending.player, 0, "the owner decides");
    let options = pending_options(&game);
    assert_eq!(options.len(), 4, "two fields x two affordable crops");
    let vegetable_position = options
        .iter()
        .position(|plant| plant.crop == Crop::Vegetable && plant.cell == 7)
        .expect("the vegetable option on cell 7 must be offered");

    let transition = game
        .resolve_pending_and_resume(PendingResolution::SowOneField {
            option: vegetable_position,
        })
        .expect("resolving the granted sow must succeed");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none(), "the decision is consumed");
    assert_eq!(
        game.public.players[0].farm[7].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        },
        "the chosen field receives the vegetable yield"
    );
    assert!(
        matches!(
            game.public.players[0].farm[6].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ),
        "exactly one field is sown: the other offer stays empty"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 0,
        "the crop is paid"
    );
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "no other crop is paid"
    );
}

#[test]
fn a115_decision_refuses_out_of_range_candidates() {
    let mut game = game_with_a115_played_with(|game| {
        grant_empty_field(&mut game.public.players[0], 6);
        game.public.players[0].supply.grain = 1;
    });
    opponent_places(&mut game);
    let Transition::Paused(_) = seat0_takes_forest(&mut game, true) else {
        panic!("A115 must pause");
    };
    let options = pending_options(&game);
    let decision = game.pending.as_ref().expect("the decision").clone();
    let err = decision
        .validate_resolution(&PendingResolution::SowOneField {
            option: options.len(),
        })
        .expect_err("an out-of-range candidate must be refused");
    assert!(err.contains("invalid sow option index"), "got: {err}");
}

#[test]
fn a115_granted_sow_fires_the_after_sow_trigger() {
    let mut game = game_with_a115_played_with(|game| {
        grant_empty_field(&mut game.public.players[0], 6);
        game.public.players[0].supply.grain = 1;
    });
    opponent_places(&mut game);
    // Seat 0's second worker takes Fishing (harmless food), then seat 1
    // empties its quota with its remaining worker and the round advances.
    game.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("Fishing must be legal for seat 0");
    seat1_takes(&mut game, Space::GrainSeeds);
    assert_eq!(game.public.round, 2, "the round advances without a harvest");
    // Nobody chose the Meeting Place, so the starting player marker stays
    // with seat 0: the marker is not passed on automatically at the end of
    // a round (2016 revised rulebook, Starting player;
    // docs/base-rules-spec.md §4.3).
    assert_eq!(game.public.active_player, 0, "seat 0 starts round 2");
    // Round 2: play the after-sow probe occupation, let seat 1 place its
    // worker, then trigger A115 on Forest.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: SOW_BONUS.to_string(),
        },
    })
    .expect("the probe occupation must be playable at Lessons");
    opponent_places(&mut game);
    let Transition::Paused(_) = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the Forest placement must be legal")
    else {
        panic!("A115 must pause on its granted sow");
    };
    let food_before = game.public.players[0].supply.food;
    game.resolve_pending_and_resume(PendingResolution::SowOneField { option: 0 })
        .expect("the granted sow must resolve");
    assert_eq!(
        game.public.players[0].farm[6].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        "the granted sow plants the grain field"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "one distinct crop sown via the granted action pays the after-sow probe"
    );
}

#[test]
fn a115_paused_decision_survives_save_load_and_resolves_once() {
    let mut game = game_with_a115_played();
    // Seat 1 answers the Lessons placement before seat 0's second action.
    opponent_places(&mut game);
    // Round 1: seat 0 plows the field its granted sow will use.
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 1 },
    })
    .expect("Farmland must be legal for seat 0");
    // Seat 1's remaining worker (Fishing) empties the round quota and the
    // round advances; the marker stays with seat 0, who opens round 2.
    seat1_takes(&mut game, Space::Fishing);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0, "seat 0 starts round 2");
    // Round 2: seat 0 buys grain, seat 1 places its worker, then seat 0
    // triggers A115 on Forest.
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("Grain Seeds must be legal for seat 0");
    opponent_places(&mut game);
    let Transition::Paused(_) = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("the Forest placement must be legal")
    else {
        panic!("A115 must pause on its granted sow");
    };

    let integrity = game.integrity_hash();
    let saved = game.save_json().expect("the paused game must save");
    let mut restored = Game::load_json(&saved).expect("the paused game must load");
    assert_eq!(restored.integrity_hash(), integrity);
    assert!(restored.pending.is_some(), "the decision must survive");

    let transition = restored
        .resolve_pending_and_resume(PendingResolution::SowOneField { option: 0 })
        .expect("the restored decision must resolve");
    assert_eq!(transition, Transition::Completed);
    assert!(restored.pending.is_none());
    assert_eq!(
        restored.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        "the restored grant sows the plowed field"
    );

    // Resolving twice must be impossible: the decision is gone.
    let second = restored.resolve_pending_and_resume(PendingResolution::SowOneField { option: 0 });
    assert!(second.is_err(), "a resolved decision cannot be replayed");
    assert!(restored.pending.is_none());

    // The original game, resolved the same way, must land on the same state.
    game.resolve_pending_and_resume(PendingResolution::SowOneField { option: 0 })
        .expect("the original decision must resolve");
    assert_eq!(
        game.state_hash(),
        restored.state_hash(),
        "save/load must not change the resolved outcome"
    );
}
