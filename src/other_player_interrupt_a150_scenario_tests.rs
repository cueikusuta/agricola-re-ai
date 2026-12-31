//! A150 舞台の裏方 (Stagehand) scenario tests for the implemented definition
//! on `main`.
//!
//! `src/cards/band_a.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: A150Stagehand }` effect; the
//! implemented handler is `a150_on_other_traveling_players` in
//! `src/other_player_interrupt_t3_ops.rs`. In my own words, the printed
//! effect is: whenever another player uses the accumulation space 小劇場
//! (Traveling Players), the owner may choose one of the Fencing, Build
//! Stables, or Build Rooms actions. The printed text itself stays in the
//! ledger transcription (`data/bga-card-base-ledger.csv`, AGENTS §6); the
//! structured contract is `data/bga-card-specs/A150.json`.
//!
//! The definition on `main` disagreed with that print text (trigger:
//! farmland; options: cultivation / fencing / build_stables), so this
//! change corrects the handler, the structured spec and the contract cases
//! to the print text first, then pins the scenarios below. The corrected
//! trigger space `TravelingPlayers` exists only on the 4-player board,
//! which matches the spec's eligibility 4=yes / 3=no / 2=no.
//!
//! `tests/` is a protected path in this change, so the scenarios live here
//! (placement precedent: A109 `src/card_events/a109_small_trader_scenario_tests.rs`,
//! A095 `src/card_events/a095_angler_scenario_tests.rs`).
//!
//! Live wiring (added with the A150 verification pass): `registry` now
//! classifies A150 as wired, so it is dealt into the 4-player pool;
//! `card_events::dispatch_after_worker_interrupt` opens the owner's branch
//! choice decision on another player's Traveling Players use (only branches
//! the owner can currently perform), `apply_a150_stagehand_offer` spawns
//! that ordinary action's own pending decision, and the granted fencing
//! branch resolves through the ordinary fencing builder. The tests below
//! pin the implemented definition, the trigger gates (met and not met), the
//! target-scope boundaries, the 2-wood payment, the per-use timing of the
//! handler, and the full-turn live dispatch/resume flow.

use crate::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, Player, Space, Tile, FARM_CELLS};
use crate::other_player_interrupt_t3_ops::{
    a150_on_other_traveling_players, A150ActionChoice, OtherPlayerInterruptCardKind,
};

const SPEC: &str = include_str!("../data/bga-card-specs/A150.json");

/// The real A150 definition from the band-A catalog.
fn a150() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A150")
        .expect("A150 must be defined in verified_band_a_cards")
}

/// A wooden-house owner with the two starting rooms (cells 0 and 5), two
/// food, and an empty purse.
fn stagehand_owner() -> Player {
    Player::new(0, 2)
}

fn stable_count(player: &Player) -> usize {
    player.farm.iter().filter(|cell| cell.stable).count()
}

fn room_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| cell.tile == Tile::Room)
        .count()
}

/// Runs the A150 handler for a trigger by `actor` (the owner sits at seat 0).
fn trigger_as(
    owner: &mut Player,
    actor: usize,
    space: Space,
    choice: A150ActionChoice,
) -> Result<A150ActionChoice, String> {
    a150_on_other_traveling_players(owner, actor, 0, space, choice)
}

/// Convenience for the usual case: another player (seat 1) uses 小劇場.
fn trigger(owner: &mut Player, choice: A150ActionChoice) -> Result<A150ActionChoice, String> {
    trigger_as(owner, 1, Space::TravelingPlayers, choice)
}

#[test]
fn a150_definition_matches_the_structured_spec() {
    let card = a150();
    assert_eq!(card.kind, CardKind::Occupation, "A150 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A150Stagehand,
        }],
        "exactly the Traveling-Players interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A150 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"], "traveling_players",
        "the printed trigger is the small-theater accumulation space, not farmland"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["predicate"],
        "other_player_only"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["options"],
        serde_json::json!([
            {"kind": "action", "action": "fencing"},
            {"kind": "action", "action": "build_stables"},
            {"kind": "action", "action": "build_rooms"},
        ]),
        "exactly the printed fencing / stable / room options"
    );
    assert!(
        spec["effects"][0]["optional"].as_bool().unwrap_or(false),
        "the interrupt is optional for the owner"
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
    // 小劇場 exists only on the 4-player board, and the ledger eligibility
    // matches it (4=yes / 3=no / 2=no); eligibility is pool metadata, not
    // a play prerequisite.
    assert_eq!(spec["bga"]["eligibility"]["2"], "no");
    assert_eq!(spec["bga"]["eligibility"]["3"], "no");
    assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
}

#[test]
fn a150_fires_when_another_player_uses_traveling_players() {
    // Contract `A150-normal`: another player uses 小劇場 and the owner takes
    // the stable option, paying the normal 2 wood.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 2);

    let choice = trigger(&mut owner, A150ActionChoice::BuildStable(2))
        .expect("the interrupt must fire for another player's use");
    assert_eq!(choice, A150ActionChoice::BuildStable(2));
    assert!(owner.farm[2].stable, "the stable was placed on the cell");
    assert_eq!(stable_count(&owner), 1);
    assert_eq!(owner.supply.get(Good::Wood), 0, "2 wood were paid");
}

#[test]
fn a150_does_not_fire_when_the_owner_uses_traveling_players_itself() {
    // Contract `A150-not-triggered`: the printed trigger names other players.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 2);

    let result = trigger_as(
        &mut owner,
        0,
        Space::TravelingPlayers,
        A150ActionChoice::BuildStable(2),
    );
    assert!(result.is_err(), "the owner's own use must not trigger it");
    assert_eq!(stable_count(&owner), 0, "no stable was placed");
    assert_eq!(owner.supply.get(Good::Wood), 2, "nothing was paid");
}

#[test]
fn a150_does_not_fire_for_farmland_or_any_other_space() {
    // Contract `A150-farmland-no-longer-triggers`: farmland was the
    // mis-transcribed trigger this change removes; every space except
    // 小劇場 must leave the owner untouched.
    for space in [
        Space::Farmland,
        Space::Cultivation,
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
    ] {
        let mut owner = stagehand_owner();
        owner.supply.set(Good::Wood, 2);

        let result = trigger_as(&mut owner, 1, space, A150ActionChoice::BuildStable(2));
        assert!(result.is_err(), "{space:?} must not trigger the card");
        assert_eq!(stable_count(&owner), 0, "{space:?} built no stable");
        assert_eq!(owner.supply.get(Good::Wood), 2, "{space:?} paid nothing");
    }
}

#[test]
fn a150_grants_the_fencing_and_room_options_without_a_state_change() {
    // Contract `A150-printed-options-grant`: the fencing and room options
    // are granted as action choices; only the stable option resolves here,
    // so no resources move and no farm cell changes for those two.
    for choice in [A150ActionChoice::BuildFences, A150ActionChoice::BuildRoom] {
        let mut owner = stagehand_owner();
        owner.supply.set(Good::Wood, 2);

        let granted =
            trigger(&mut owner, choice).expect("both printed action choices must be grantable");
        assert_eq!(granted, choice, "the chosen action comes back granted");
        assert_eq!(owner.supply.get(Good::Wood), 2, "no payment for a grant");
        assert_eq!(stable_count(&owner), 0, "no stable appeared");
        assert_eq!(room_count(&owner), 2, "no room appeared");
    }
}

#[test]
fn a150_rejects_invalid_stable_targets_without_payment() {
    // Target-scope boundary: one past the farm, a room cell, and a cell
    // that already carries a stable are all invalid, and each refusal
    // happens before any payment.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 2);

    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(FARM_CELLS)).is_err(),
        "a cell past the farm is out of range"
    );
    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(0)).is_err(),
        "the starting room cell is not empty"
    );

    owner.farm[2].stable = true;
    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(2)).is_err(),
        "a cell that already carries a stable is invalid"
    );

    assert_eq!(
        stable_count(&owner),
        1,
        "only the pre-placed stable remains"
    );
    assert_eq!(owner.supply.get(Good::Wood), 2, "no payment was taken");
}

#[test]
fn a150_pays_exactly_two_wood_and_refuses_a_short_payment() {
    // Contract `A150-insufficient-wood`: one wood short, the whole build is
    // refused before placement, so nothing is consumed.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 1);
    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(2)).is_err(),
        "1 wood cannot pay for a stable"
    );
    assert_eq!(stable_count(&owner), 0, "no stable was placed");
    assert_eq!(owner.supply.get(Good::Wood), 1, "the wood was not consumed");

    // Zero wood: the same refusal.
    owner.supply.set(Good::Wood, 0);
    assert!(trigger(&mut owner, A150ActionChoice::BuildStable(2)).is_err());
    assert_eq!(stable_count(&owner), 0);

    // Exactly two wood: paid in full.
    owner.supply.set(Good::Wood, 2);
    trigger(&mut owner, A150ActionChoice::BuildStable(2)).expect("exactly 2 wood must be accepted");
    assert_eq!(stable_count(&owner), 1);
    assert_eq!(owner.supply.get(Good::Wood), 0, "the full price was paid");
}

#[test]
fn a150_fires_on_each_later_use_paying_at_that_moment() {
    // Contract `A150-every-use-repeat`: the printed frequency has no
    // once-per-game cap; each of the owner's later uses pays its own 2 wood.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 4);

    trigger(&mut owner, A150ActionChoice::BuildStable(1)).expect("the first use builds a stable");
    assert_eq!(owner.supply.get(Good::Wood), 2, "the first use paid 2 wood");

    trigger(&mut owner, A150ActionChoice::BuildStable(2))
        .expect("the second use builds another stable");
    assert_eq!(
        owner.supply.get(Good::Wood),
        0,
        "the second use paid 2 wood"
    );
    assert_eq!(stable_count(&owner), 2, "each use adds exactly one stable");
}

#[test]
fn a150_evaluates_the_target_against_the_state_at_each_trigger() {
    // Contract `A150-state-at-each-use`: snapshot after_event - each trigger
    // sees the farm as of that use, so the cell filled by the first stable
    // is refused by the second attempt without consuming wood, and a fresh
    // cell still works.
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 4);

    trigger(&mut owner, A150ActionChoice::BuildStable(2)).expect("the first use claims cell 2");
    assert!(owner.farm[2].stable);

    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(2)).is_err(),
        "cell 2 is occupied as of the second use"
    );
    assert_eq!(stable_count(&owner), 1, "the refusal placed nothing");
    assert_eq!(owner.supply.get(Good::Wood), 2, "the refused attempt paid");

    trigger(&mut owner, A150ActionChoice::BuildStable(3))
        .expect("a fresh cell still works on the second use");
    assert_eq!(stable_count(&owner), 2);
    assert_eq!(owner.supply.get(Good::Wood), 0, "only two successes paid");
}

#[test]
fn a150_stable_option_accepts_a_pasture_cell_but_not_a_fifth_stable() {
    // The printed option is the ordinary Build Stables action, so a stable
    // may stand on a pasture cell (the previous Empty-only check wrongly
    // rejected it), while the 4-stable personal budget still caps the
    // builds (the previous check wrongly allowed a fifth).
    let mut owner = stagehand_owner();
    owner.supply.set(Good::Wood, 4);
    owner.farm[2].tile = Tile::Pasture { id: 0 };

    trigger(&mut owner, A150ActionChoice::BuildStable(2))
        .expect("a stable on a pasture cell is the ordinary Build Stables site");
    assert!(owner.farm[2].stable, "the pasture cell carries the stable");
    assert_eq!(owner.supply.get(Good::Wood), 2, "the build paid 2 wood");

    // Exhaust the personal stable budget, then a further build must refuse
    // before payment even though empty cells remain.
    owner.supply.set(Good::Wood, 2);
    for cell in [1usize, 3, 4] {
        owner.farm[cell].stable = true;
    }
    assert_eq!(stable_count(&owner), 4);
    assert!(
        trigger(&mut owner, A150ActionChoice::BuildStable(6)).is_err(),
        "a fifth stable exceeds the 4-stable personal budget"
    );
    assert_eq!(owner.supply.get(Good::Wood), 2, "the refusal paid nothing");
}

// --- Live dispatch / resume flow -------------------------------------------
//
// A150 is wired into live after-worker dispatch: another player's use of
// Traveling Players opens the owner's branch choice, accepting a branch
// spawns that ordinary action's own pending decision, and declining (or
// having no performable branch) leaves the actor's chain to finish alone.
// The harness mirrors the A156 live-dispatch scenario test: a minimal
// basic set plus the verified A150 definition, the card pushed onto the
// owner's played cards, and the acting seat made active, then a legal
// Traveling Players action through `apply_with_decisions`.

fn a150_live_game() -> crate::model::Game {
    let mut set = crate::cards::verified_basic_card_set(4).expect("4-player basic set");
    if set.definition("A150").is_none() {
        set.definitions.push(a150());
    }
    let mut game = crate::model::Game::with_cards(
        crate::model::Config {
            players: 4,
            seed: 150,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("A150 live game setup");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A150");
    }
    game.cards.undealt.retain(|id| id != "A150");
    game.public.players[0].played_cards.push("A150".to_owned());
    game
}

/// Seat 1 (the actor) uses Traveling Players; seat 0 owns A150 with the
/// given wood/reed purse. Returns the game paused at the A150 offer (or
/// completed when no offer opens).
fn a150_live_actor_uses_traveling_players(
    game: &mut crate::model::Game,
    wood: u32,
    reed: u32,
) -> crate::pending::Transition {
    game.public.players[0].supply.set(Good::Wood, wood);
    game.public.players[0].supply.set(Good::Reed, reed);
    game.public.active_player = 1;
    game.apply_with_decisions(crate::engine::Action {
        space: Space::TravelingPlayers,
        detail: crate::engine::Detail::None,
    })
    .expect("seat 1 uses Traveling Players")
}

#[test]
fn a150_is_dealt_into_the_four_player_pool_only() {
    use crate::cards::card_set_for_game;
    assert!(
        a150().id == "A150",
        "the printed definition stays registered"
    );
    for players in 2usize..=4 {
        assert_eq!(
            card_set_for_game(players, true)
                .definition("A150")
                .is_some(),
            players == 4,
            "A150 deal eligibility at {players} players (small theater is 4-player only)"
        );
    }
}

#[test]
fn a150_live_decline_changes_nothing_and_resumes_the_actor() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut game = a150_live_game();
    let transition = a150_live_actor_uses_traveling_players(&mut game, 10, 5);
    let Transition::Paused(decision) = transition else {
        panic!("expected the A150 offer, got {transition:?}");
    };
    assert_eq!(decision.player, 0, "the A150 owner decides");
    assert!(matches!(
        &decision.kind,
        PendingKind::Custom { source_card, payload }
            if source_card == "A150" && payload["type"] == "a150_stagehand"
    ));
    let options = decision.a150_stagehand_offer().unwrap()["options"]
        .as_array()
        .expect("offered options")
        .clone();
    for expected in ["fencing", "build_stables", "build_rooms"] {
        assert!(
            options.iter().any(|option| option == expected),
            "the {expected} branch must be offered with wood 10 / reed 5, got {options:?}"
        );
    }
    let owner_before = (
        game.public.players[0].supply.get(Good::Wood),
        game.public.players[0].supply.get(Good::Clay),
        game.public.players[0].supply.get(Good::Reed),
        game.public.players[0].supply.get(Good::Stone),
        game.public.players[0].supply.get(Good::Food),
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "decline"}),
        })
        .expect("declining the A150 grant succeeds");
    assert!(
        matches!(transition, Transition::Completed),
        "the actor's chain completes after the decline, got {transition:?}"
    );
    let owner_after = (
        game.public.players[0].supply.get(Good::Wood),
        game.public.players[0].supply.get(Good::Clay),
        game.public.players[0].supply.get(Good::Reed),
        game.public.players[0].supply.get(Good::Stone),
        game.public.players[0].supply.get(Good::Food),
    );
    assert_eq!(owner_after, owner_before, "decline pays nothing");
    assert_eq!(
        stable_count(&game.public.players[0]),
        0,
        "decline builds no stable"
    );
    assert_eq!(
        room_count(&game.public.players[0]),
        2,
        "decline builds no room"
    );
    assert!(
        game.public.players[0].fences.is_empty(),
        "decline builds no fences"
    );
}

#[test]
fn a150_live_stable_branch_pays_two_wood_through_the_ordinary_decision() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut game = a150_live_game();
    let transition = a150_live_actor_uses_traveling_players(&mut game, 10, 0);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the A150 offer opens"
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_stables"}),
        })
        .expect("accepting the stable branch succeeds");
    let Transition::Paused(child) = transition else {
        panic!("expected the spawned BuildStable decision, got {transition:?}");
    };
    assert_eq!(child.player, 0, "the owner answers the stable decision");
    let PendingKind::BuildStable {
        source_card,
        valid_sites,
        wood_cost,
        ..
    } = &child.kind
    else {
        panic!("expected a BuildStable decision, got {:?}", child.kind);
    };
    assert_eq!(source_card, "A150");
    assert_eq!(
        *wood_cost, 2,
        "the printed option is the normal stable price"
    );
    let target = valid_sites[0];

    let transition = game
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("building the stable succeeds");
    assert!(
        matches!(transition, Transition::Completed),
        "the actor's chain completes after the stable, got {transition:?}"
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        8,
        "exactly 2 wood was paid"
    );
    assert!(
        game.public.players[0].farm[target].stable,
        "the stable stands at the chosen cell"
    );
    assert_eq!(stable_count(&game.public.players[0]), 1);
}

#[test]
fn a150_live_room_branch_builds_at_the_ordinary_room_price() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut game = a150_live_game();
    let transition = a150_live_actor_uses_traveling_players(&mut game, 10, 5);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the A150 offer opens"
    );
    let quote = crate::engine::room_quote(&game.public.players[0], 0, game.card_set.card_set())
        .expect("the owner can quote a room");
    let quote = serde_json::to_value(quote).expect("the room quote serializes");
    assert_eq!(
        quote["ordinary"], true,
        "the ordinary room payment is affordable"
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_rooms"}),
        })
        .expect("accepting the room branch succeeds");
    let Transition::Paused(child) = transition else {
        panic!("expected the spawned BuildRooms decision, got {transition:?}");
    };
    assert_eq!(child.player, 0, "the owner answers the room decision");
    let PendingKind::BuildRooms {
        source_card,
        valid_sites,
        reed_discount_per_room,
        ..
    } = &child.kind
    else {
        panic!("expected a BuildRooms decision, got {:?}", child.kind);
    };
    assert_eq!(source_card, "A150");
    assert_eq!(
        *reed_discount_per_room, 0,
        "no reed discount on the printed option"
    );
    let target = valid_sites[0];

    let transition = game
        .resolve_pending_and_resume(PendingResolution::BuildRooms {
            sites: vec![target],
        })
        .expect("building the room succeeds");
    assert!(
        matches!(transition, Transition::Completed),
        "the actor's chain completes after the room, got {transition:?}"
    );
    assert_eq!(
        room_count(&game.public.players[0]),
        3,
        "exactly one room was built"
    );
    assert_eq!(
        game.public.players[0].farm[target].tile,
        Tile::Room,
        "the room stands at the chosen cell"
    );
    let owner = &game.public.players[0];
    let amount = quote["amount"].as_u64().expect("quote amount") as u32;
    assert_eq!(
        owner.supply.get(Good::Wood),
        10 - if quote["material"] == serde_json::to_value(Good::Wood).unwrap() {
            amount
        } else {
            0
        },
        "the room material was charged at the ordinary quote"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        5 - quote["reed"].as_u64().expect("quote reed") as u32,
        "the room reed was charged at the ordinary quote"
    );
}

#[test]
fn a150_live_fencing_branch_builds_through_the_ordinary_builder() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut game = a150_live_game();
    let transition = a150_live_actor_uses_traveling_players(&mut game, 10, 0);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the A150 offer opens"
    );
    let hints = crate::model::Game::fence_hints_for_payer(&game.public.players[0]);
    assert!(
        !hints.proposals.is_empty(),
        "a fence proposal exists with 10 wood"
    );
    let proposal = hints
        .proposals
        .iter()
        .find(|proposal| proposal.occupancy.is_none())
        .expect("a plain new-pasture proposal exists")
        .clone();

    let transition = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "fencing"}),
        })
        .expect("accepting the fencing branch succeeds");
    let Transition::Paused(child) = transition else {
        panic!("expected the spawned granted Build Fences decision, got {transition:?}");
    };
    assert_eq!(child.player, 0, "the owner answers the fencing decision");
    assert!(
        matches!(&child.kind, PendingKind::GrantedAction { source_card, action, optional, .. }
            if source_card == "A150"
                && *action == crate::turn_flow_ops::GrantedActionKind::BuildFences
                && *optional),
        "the fencing branch is the optional granted Build Fences action, got {:?}",
        child.kind
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(crate::engine::Detail::Fence {
                pastures: proposal.pastures.clone(),
            }),
        })
        .expect("building the fences succeeds");
    assert!(
        matches!(transition, Transition::Completed),
        "the actor's chain completes after the fences, got {transition:?}"
    );
    let owner = &game.public.players[0];
    assert!(!owner.fences.is_empty(), "the pasture fences were built");
    assert!(
        owner
            .farm
            .iter()
            .any(|cell| matches!(cell.tile, Tile::Pasture { .. })),
        "a pasture tile appeared"
    );
    assert_eq!(
        owner.supply.get(Good::Wood),
        10 - proposal.cost_wood,
        "the fences were charged at the hinted ordinary price"
    );
}

#[test]
fn a150_live_does_not_fire_when_the_owner_uses_traveling_players() {
    use crate::pending::Transition;

    let mut game = a150_live_game();
    game.public.players[0].supply.set(Good::Wood, 10);
    game.public.active_player = 0;
    let transition = game
        .apply_with_decisions(crate::engine::Action {
            space: Space::TravelingPlayers,
            detail: crate::engine::Detail::None,
        })
        .expect("the owner uses Traveling Players");
    assert!(
        !matches!(&transition, Transition::Paused(decision)
            if decision.a150_stagehand_offer().is_some()),
        "the owner's own use must not open the A150 offer, got {transition:?}"
    );
}

#[test]
fn a150_live_opens_no_offer_without_a_performable_branch() {
    use crate::pending::Transition;

    let mut game = a150_live_game();
    // No wood and no reed: no fence proposal, no affordable stable, and no
    // affordable room, so the printed "may" resolves without a decision.
    let transition = a150_live_actor_uses_traveling_players(&mut game, 0, 0);
    assert!(
        matches!(transition, Transition::Completed),
        "no performable branch means no offer, got {transition:?}"
    );
    assert!(game.pending().is_none(), "nothing is left pending");
}

#[test]
fn a150_live_rejects_an_unoffered_branch_and_keeps_the_offer() {
    use crate::pending::{PendingResolution, Transition};

    let mut game = a150_live_game();
    // Wood 2 affords fences and a stable, but no room (5 wood + 2 reed), so
    // the room branch is not offered and must be refused atomically.
    let transition = a150_live_actor_uses_traveling_players(&mut game, 2, 0);
    let Transition::Paused(decision) = transition else {
        panic!("expected the A150 offer, got {transition:?}");
    };
    let options: Vec<String> =
        serde_json::from_value(decision.a150_stagehand_offer().unwrap()["options"].clone())
            .expect("offered options");
    assert!(
        !options.iter().any(|option| option == "build_rooms"),
        "the room branch is not performable with wood 2 / reed 0, got {options:?}"
    );

    let refused = game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"choice": "build_rooms"}),
    });
    assert!(refused.is_err(), "an unoffered branch must be refused");
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        2,
        "the refusal charged nothing"
    );
    assert!(
        game.pending()
            .is_some_and(|pending| pending.a150_stagehand_offer().is_some()),
        "the offer survives the refused answer"
    );

    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"choice": "decline"}),
    })
    .expect("declining after the refusal still succeeds");
}
