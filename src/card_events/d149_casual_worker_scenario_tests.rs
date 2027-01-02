//! D149 臨時労働者 (Casual Worker) scenario tests for the implemented
//! definition on `main`.
//!
//! `src/cards/band_d.rs` registers the occupation with a single
//! `OtherPlayerInterruptCard { kind: D149CasualWorker }` effect; the
//! implemented handler is `d149_casual_worker` in
//! `src/other_player_interrupt_t3_ops.rs`.
//! In my own words, the printed effect is: each time another player uses the
//! accumulation space Quarry (石切り場), the owner may either gain 1 food or
//! build 1 stable without paying wood (exclusive choice).
//! The printed text itself stays in the ledger transcription
//! (`data/bga-card-base-ledger.csv`, AGENTS §6); the structured contract is
//! `data/bga-card-specs/D149.json`.
//!
//! `tests/` is a protected path in this change, so the scenarios live here.
//!
//! D149 is now wired into live after-worker dispatch (its own scan at the end
//! of the canonical optional tail, `dispatch_d149_casual_worker_offer`, and
//! `apply_d149_casual_worker_offer` for the owner's answer) and into the Web
//! owner offer. The ordinary deal pool stays HELD (`registry::
//! has_unwired_gameplay_effect` still excludes every OtherPlayerInterruptCard
//! kind outside the live-dispatch allowlist), so the live scenarios run on the
//! explicit-hand fixture in `crate::d149_test_fixture`: a real four-player
//! game where the owner played the real card on the round-one Lessons action
//! and another seat uses the round-five WesternQuarry. These tests pin the
//! implemented definition, the helper's trigger gate and stable legality, the
//! live owner decision (food / free stable on a named cell / decline), the
//! no-effect cases, and save/replay.

use crate::cards::{
    verified_band_d_cards, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use crate::model::{Good, Player, Space};
use crate::other_player_interrupt_t3_ops::{
    d149_casual_worker, d149_casual_worker_with_cell, d149_stable_sites, D149Choice,
    OtherPlayerInterruptCardKind,
};
use crate::pending::{PendingResolution, Transition};

const SPEC: &str = include_str!("../../data/bga-card-specs/D149.json");

/// The real D149 definition from the band-D catalog.
fn d149() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D149")
        .expect("D149 must be defined in verified_band_d_cards")
}

#[test]
fn d149_definition_matches_the_structured_spec() {
    let card = d149();
    assert_eq!(card.kind, CardKind::Occupation, "D149 is an occupation");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert_eq!(card.use_limit, None, "no printed use limit");
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D149CasualWorker,
        }],
        "exactly the Casual Worker interrupt effect, and nothing on play"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D149 specification JSON");
    assert_eq!(spec["identity"]["kind"], "occupation");
    assert_eq!(spec["identity"]["name_ja"], "臨時労働者");
    assert_eq!(spec["identity"]["name_en"], "Casual Worker");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["predicate"],
        "action_space_name"
    );
    assert_eq!(spec["effects"][0]["optional"], true);
    assert_eq!(spec["effects"][0]["decision_owner"], "owner");
}

#[test]
fn d149_choose_food_on_other_quarry() {
    // Seat 0 owns D149; seat 2 uses Quarry. The owner chooses food and gains
    // exactly 1 food.
    let mut owner = Player::new(0, 0);

    d149_casual_worker(&mut owner, 2, 0, Space::WesternQuarry, D149Choice::Food)
        .expect("gain 1 food on another player's Quarry");
    assert_eq!(owner.supply.get(Good::Food), 1, "owner gained 1 food");
}

#[test]
fn d149_choose_stable_builds_free_stable() {
    // Seat 0 owns D149; seat 2 uses Quarry. The owner chooses a stable and
    // builds 1 stable without paying wood.
    let mut owner = Player::new(0, 0);
    // Cell 1 is an empty farm cell (cells 0 and 5 are rooms).
    assert_eq!(owner.farm[1].tile, crate::model::Tile::Empty);
    assert!(!owner.farm[1].stable);

    d149_casual_worker(&mut owner, 2, 0, Space::EasternQuarry, D149Choice::Stable)
        .expect("build 1 stable without paying wood");
    assert!(owner.farm[1].stable, "1 stable built on an empty cell");
}

#[test]
fn d149_rejects_self_use_and_other_action() {
    let mut owner = Player::new(0, 0);

    // Self use never fires (printed text says 他のプレイヤー).
    assert!(
        d149_casual_worker(&mut owner, 0, 0, Space::WesternQuarry, D149Choice::Food).is_err(),
        "owner's own Quarry does not trigger"
    );
    // Wrong space never fires.
    assert!(
        d149_casual_worker(&mut owner, 2, 0, Space::DayLaborer, D149Choice::Food).is_err(),
        "Day Laborer does not trigger D149"
    );
    assert_eq!(
        owner.supply.get(Good::Food),
        0,
        "no gain on rejected trigger"
    );
    assert!(!owner.farm[1].stable, "no stable on rejected trigger");
}

/// Rebuild a completed game from its explicit hands and every recorded event.
fn assert_replay(game: &crate::model::Game) {
    let replay = crate::model::Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("D149 event log must replay from the explicit initial hands");
    assert_eq!(replay.state_hash(), game.state_hash());
}

/// The printed stable is free and may use any legal ordinary stable site: an
/// empty farmyard cell or a pasture cell. A 5th stable and a cell that already
/// holds one are refused, and the first-cell convenience path follows the same
/// legality.
#[test]
fn d149_stable_uses_canonical_legality_and_costs_no_wood() {
    use crate::model::{Pasture, Tile};

    let mut owner = Player::new(0, 0);
    owner.supply.gain(Good::Wood, 5);
    let sites = d149_stable_sites(&owner);
    assert!(!sites.is_empty(), "a fresh farm has legal stable sites");
    assert!(sites.iter().all(|cell| !owner.farm[*cell].stable));

    // A pasture cell is a legal ordinary stable site.
    owner.farm[2].tile = Tile::Pasture { id: 7 };
    owner.pastures.push(Pasture {
        id: 7,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    assert!(
        d149_stable_sites(&owner).contains(&2),
        "the printed card has no placement restriction, so a pasture cell qualifies"
    );

    d149_casual_worker_with_cell(
        &mut owner,
        2,
        0,
        Space::WesternQuarry,
        D149Choice::Stable,
        Some(2),
    )
    .expect("build the free stable on the pasture cell");
    assert!(owner.farm[2].stable, "the stable stands on the named cell");
    assert_eq!(
        owner.supply.get(Good::Wood),
        5,
        "the printed stable is free: no wood is paid"
    );

    // A forged / stale cell is refused atomically.
    let before = owner.clone();
    assert!(
        d149_casual_worker_with_cell(
            &mut owner,
            2,
            0,
            Space::WesternQuarry,
            D149Choice::Stable,
            Some(2),
        )
        .is_err(),
        "a cell that already holds a stable is not a legal site"
    );
    assert!(
        d149_casual_worker_with_cell(
            &mut owner,
            2,
            0,
            Space::WesternQuarry,
            D149Choice::Stable,
            Some(0),
        )
        .is_err(),
        "a room cell is not a legal stable site"
    );
    assert_eq!(owner.farm, before.farm, "refused builds change nothing");

    // Four stables already committed: the printed stable branch cannot run,
    // and the food branch still can.
    let mut full = Player::new(0, 0);
    let sites = d149_stable_sites(&full);
    for cell in sites.into_iter().take(4) {
        full.farm[cell].stable = true;
    }
    assert_eq!(full.stables_budget_used(), 4, "four stables are committed");
    assert!(
        d149_stable_sites(&full).is_empty(),
        "no stable remains in the personal supply"
    );
    assert!(
        d149_casual_worker_with_cell(
            &mut full,
            2,
            0,
            Space::WesternQuarry,
            D149Choice::Stable,
            None,
        )
        .is_err(),
        "the stable branch has no legal target"
    );
    d149_casual_worker(&mut full, 2, 0, Space::EasternQuarry, D149Choice::Food)
        .expect("the food branch stays available");
    assert_eq!(full.supply.get(Good::Food), 1);
}

#[test]
fn d149_live_other_seat_quarry_offers_food_stable_or_decline() {
    let (mut game, actor) = crate::d149_test_fixture::game_before_quarry(0);
    assert_eq!(actor, 1, "seat 1 acts against seat 0's card");
    let owner_food = game.public.players[0].supply.get(Good::Food);
    let owner_wood = game.public.players[0].supply.get(Good::Wood);
    let actor_supply = game.public.players[actor].supply.clone();
    let other_supplies: Vec<_> = game
        .public
        .players
        .iter()
        .map(|player| player.supply.clone())
        .collect();

    let transition = game
        .apply_with_decisions(crate::d149_test_fixture::quarry_action())
        .expect("another seat's Quarry use must pause for the D149 owner");
    let Transition::Paused(offer) = transition else {
        panic!("D149 did not open its owner decision");
    };
    assert_eq!(offer.player, 0, "the card owner decides");
    let (_, payload) = offer
        .d149_casual_worker_offer()
        .expect("D149 custom offer payload");
    assert_eq!(payload["type"], "d149_casual_worker");
    assert_eq!(payload["actor"], 1);
    assert_eq!(payload["space"], serde_json::json!(Space::WesternQuarry));
    assert!(
        offer.is_optional_tail_offer(),
        "D149 is part of the canonical optional tail"
    );

    // Paused saves reload with the same owner decision.
    let saved = game.save_json().expect("paused D149 save");
    let mut restored =
        crate::model::Game::load_json(&saved).expect("reload the paused D149 decision");
    assert!(restored
        .pending()
        .is_some_and(|pending| pending.d149_casual_worker_offer().is_some()));

    // Invalid receipts are refused atomically.
    let intact = restored.clone();
    for invalid in [
        serde_json::json!({"accept": true}),
        serde_json::json!({"accept": false, "choice": "food"}),
        serde_json::json!({"accept": true, "choice": "stable"}),
        serde_json::json!({"accept": true, "choice": "food", "cell": 1}),
        serde_json::json!({"accept": true, "choice": "stable", "cell": 99}),
        serde_json::json!({"accept": true, "choice": "cattle"}),
    ] {
        assert!(
            restored
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: invalid.clone()
                })
                .is_err(),
            "accepted invalid D149 receipt {invalid}"
        );
        assert_eq!(
            restored.state_hash(),
            intact.state_hash(),
            "refused receipt {invalid} must not mutate the game"
        );
    }

    // The printed food branch: the owner takes 1 food, nobody else changes.
    restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": true, "choice": "food"}),
        })
        .expect("accept the 1 food");
    let owner = &restored.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), owner_food + 1);
    assert_eq!(owner.supply.get(Good::Wood), owner_wood, "no wood moves");
    assert!(
        d149_stable_sites(owner).len() == sorted_sites(&intact, 0).len(),
        "the food branch builds no stable"
    );
    assert_eq!(
        restored.public.players[actor].supply, actor_supply,
        "the acting seat is untouched"
    );
    for (seat, supply) in other_supplies.iter().enumerate() {
        if seat == 0 {
            continue;
        }
        assert_eq!(
            &restored.public.players[seat].supply, supply,
            "seat {seat} is unaffected"
        );
    }
    assert!(
        restored.public.used.contains(&Space::WesternQuarry),
        "the trigger space is committed"
    );
    assert_eq!(
        restored.public.workers_placed[actor], 1,
        "the acting seat's placement completes"
    );
    assert!(
        !restored.has_pending(),
        "the same Quarry use must not re-offer D149"
    );
    assert_replay(&restored);
}

fn sorted_sites(game: &crate::model::Game, seat: usize) -> Vec<usize> {
    d149_stable_sites(&game.public.players[seat])
}

#[test]
fn d149_live_free_stable_lands_on_the_named_cell() {
    let (mut game, _actor) = crate::d149_test_fixture::game_before_quarry(0);
    let owner_wood = game.public.players[0].supply.get(Good::Wood);
    let owner_food = game.public.players[0].supply.get(Good::Food);
    let cells = d149_stable_sites(&game.public.players[0]);
    let cell = *cells.last().expect("a legal stable cell exists");

    game.apply_with_decisions(crate::d149_test_fixture::quarry_action())
        .expect("open the D149 owner decision");
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept": true, "choice": "stable", "cell": cell}),
    })
    .expect("build the printed free stable");

    let owner = &game.public.players[0];
    assert!(owner.farm[cell].stable, "the stable uses the chosen cell");
    assert_eq!(
        owner.supply.get(Good::Wood),
        owner_wood,
        "the printed stable costs no wood"
    );
    assert_eq!(owner.supply.get(Good::Food), owner_food, "no food instead");
    assert!(!game.has_pending());
    assert_replay(&game);
}

#[test]
fn d149_live_decline_is_a_no_op_and_a_cpu_owner_declines() {
    let (mut game, _actor) = crate::d149_test_fixture::game_before_quarry(0);
    game.apply_with_decisions(crate::d149_test_fixture::quarry_action())
        .expect("open the D149 owner decision");
    let before = game.clone();
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"accept": false}),
    })
    .expect("decline the printed may");
    assert_eq!(
        game.public.players[0].supply,
        before.public.players[0].supply
    );
    assert_eq!(game.public.players[0].farm, before.public.players[0].farm);
    assert!(!game.has_pending());
    assert_replay(&game);

    // A CPU-owned card has a deterministic decline on the one-shot path and
    // never stalls the acting seat.
    let (mut cpu_game, _actor) = crate::d149_test_fixture::game_before_quarry(1);
    let owner_before = cpu_game.public.players[1].clone();
    cpu_game
        .apply(crate::d149_test_fixture::quarry_action())
        .expect("headless D149 decline");
    assert!(!cpu_game.has_pending());
    assert_eq!(cpu_game.public.players[1].supply, owner_before.supply);
    assert_eq!(cpu_game.public.players[1].farm, owner_before.farm);
    assert_replay(&cpu_game);
}

#[test]
fn d149_does_not_fire_on_other_spaces_or_the_owners_own_quarry_use() {
    // The same turn has a legal non-trigger action: only the Quarry fires.
    let (game, _actor) = crate::d149_test_fixture::game_before_quarry(0);
    let (step, _) = game
        .probe_action(&crate::d149_test_fixture::non_trigger_action())
        .expect("Day Laborer is legal on this turn");
    assert!(
        !matches!(&step, Transition::Paused(offer) if offer.d149_casual_worker_offer().is_some()),
        "Day Laborer does not trigger D149"
    );

    // The acting seat owns the card: its own Quarry use must not fire it.
    let (mut own, actor) = crate::d149_test_fixture::game_before_own_quarry(0);
    assert!(own.public.players[actor]
        .played_cards
        .iter()
        .any(|id| id == "D149"));
    own.apply(crate::d149_test_fixture::quarry_action())
        .expect("own Quarry use completes without a decision");
    assert!(!own.has_pending(), "自席の石切り場では発動しない");
    assert_replay(&own);
}
