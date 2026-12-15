//! Tests for D167 純血種の育成者 (Pure Breeder): on-play wood and the
//! end-of-non-harvest-round special birth.
//!
//! D167 costs nothing and prints 0 VP, 4 players only. On play the owner
//! gains 1 wood. At the end of each round WITHOUT a harvest (the printed
//! 「収穫のないラウンドの終わり」 homecoming boundary = the engine's
//! end-of-work-phase site, which `engine::next_worker_or_round` dispatches
//! BEFORE the harvest would start and which on non-harvest rounds is the
//! round end), the owner breeds exactly ONE species: the owner keeps 2+ of
//! it and a destination (same-species pasture with room, empty pasture with
//! room, empty unfenced stable, or the house pet slot) can hold the newborn.
//!
//! The birth is NOT a breeding phase: it resolves through the shared
//! special-breed helper `crate::breeding::breed_one_species_of_pair` from the
//! end-of-work-phase site, so harvest-end triggers (`EventKind::
//! AfterHarvestComplete`, e.g. A145 綱作り) never fire for it and the
//! harvest's own breeding plan is untouched. A newborn is still an animal
//! acquisition, so the A153/B154 after-animal-acquisition bonus
//! re-evaluates after the birth — the same contract the harvest's breeding
//! births follow.
//!
//! Spec: data/bga-card-specs/D167.json, test cases D167-on-play-wood and
//! D167-non-harvest-round-breeding.

use agricola_re_ai::card_events::dispatch_work_phase_end;
use agricola_re_ai::cards::{
    play, verified_band_a_cards, verified_band_b_cards, verified_band_d_four_player_cards,
    verified_basic_card_set, CardEffect, CardKind, CardRequirement, CardSet,
};
use agricola_re_ai::model::{Animal, Good, Pasture, Player, Tile};
use agricola_re_ai::pending::PendingDecision;
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

/// The D167 definition alone (registry row, no sibling cards). D167 lives
/// in the four-player band-D pool (outside `verified_band_d_cards`, like
/// D141, so that pool stays projectable whole at two players).
fn d167_set() -> CardSet {
    CardSet {
        definitions: verified_band_d_four_player_cards()
            .into_iter()
            .filter(|card| card.id == "D167")
            .collect(),
    }
}

/// D167 plus A145 綱作り (Ropemaker), whose "end of each harvest" reed gain
/// pins the not-a-breeding-phase contract.
fn d167_with_a145_set() -> CardSet {
    let mut defs: Vec<_> = verified_band_d_four_player_cards()
        .into_iter()
        .filter(|card| card.id == "D167")
        .collect();
    defs.extend(
        verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A145"),
    );
    CardSet { definitions: defs }
}

/// D167 plus B154 羊持ち (Sheep Keeper), whose after-acquisition bonus pins
/// the newborn-is-an-acquisition contract.
fn d167_with_b154_set() -> CardSet {
    let mut defs: Vec<_> = verified_band_d_four_player_cards()
        .into_iter()
        .filter(|card| card.id == "D167")
        .collect();
    defs.extend(
        verified_band_b_cards()
            .into_iter()
            .filter(|card| card.id == "B154"),
    );
    CardSet { definitions: defs }
}

/// A player holding D167 with one `cells.len()`-cell pasture (capacity
/// `2 * cells.len()`) holding `n` of `species`.
fn player_with_herd(species: Animal, n: u32, cells: Vec<usize>, pasture_id: u8) -> Player {
    let mut p = Player::new(0, 0);
    p.played_cards.push("D167".into());
    for &cell in &cells {
        p.farm[cell].tile = Tile::Pasture { id: pasture_id };
    }
    p.pastures.push(Pasture {
        id: pasture_id,
        cells,
        animal: Some(species),
        quantity: n,
    });
    p
}

/// Run the end-of-work-phase dispatch (`EventKind::WorkPhaseEnd`, the
/// engine's end-of-round boundary) for a single-player board at `round`.
/// Other dispatch storages stay at their neutral defaults, matching the
/// engine's `dispatch_work_phase_end` call in `next_worker_or_round`.
fn run_work_phase_end(set: &CardSet, p: &mut Player, round: u8) {
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut players = [std::mem::replace(p, Player::new(0, 0))];
    let used_spaces = BTreeSet::new();
    let mut event_budget = 100;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let transition = dispatch_work_phase_end(
        set,
        &mut cards,
        &mut players,
        &mut vec![],
        &mut BTreeMap::new(),
        round,
        &used_spaces,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
    )
    .expect("work-phase-end dispatch");
    let _ = transition;
    *p = players.into_iter().next().expect("one player");
}

// ---------------------------------------------------------------------------
// D167-on-play-wood
// ---------------------------------------------------------------------------

#[test]
fn d167_on_play_grants_one_wood() {
    let set = d167_set();
    let mut hand = vec!["D167".to_string()];
    let mut p = Player::new(0, 0);
    play(&set, &mut hand, &mut p, "D167", CardKind::Occupation, 1, 0).expect("D167 plays for free");
    assert_eq!(
        p.supply.wood, 1,
        "the printed on-play gain is exactly 1 wood"
    );
    assert!(p.played_cards.iter().any(|id| id == "D167"));
}

// ---------------------------------------------------------------------------
// D167-non-harvest-round-breeding
// ---------------------------------------------------------------------------

#[test]
fn d167_breeds_one_newborn_at_end_of_a_non_harvest_round() {
    // Round 1 is a non-harvest round; a 2-cell pasture (capacity 4) holding
    // 2 sheep qualifies (kept pair + room).
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 2, vec![2, 3], 0);
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        3,
        "one newborn joins the kept pair at the round end"
    );
}

#[test]
fn d167_breeds_exactly_one_species_per_round() {
    // Sheep and boar both qualify (pairs + room), yet only ONE newborn
    // appears: the printed 「ちょうど1種」 is exactly one species.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 2, vec![2, 3], 0);
    for &cell in &[6, 7] {
        p.farm[cell].tile = Tile::Pasture { id: 1 };
    }
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![6, 7],
        animal: Some(Animal::Boar),
        quantity: 2,
    });
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        3,
        "the first qualifying species in the fixed order breeds"
    );
    assert_eq!(
        p.animal_count(Animal::Boar),
        2,
        "the second qualifying species must NOT breed in the same round"
    );
}

#[test]
fn d167_does_not_fire_at_the_end_of_harvest_rounds() {
    // R4 is a harvest round: its end belongs to the harvest's own breeding
    // phase, never to D167.
    let set = d167_set();
    for round in [4u8, 7, 9, 11, 13, 14] {
        let mut p = player_with_herd(Animal::Sheep, 2, vec![2, 3], 0);
        run_work_phase_end(&set, &mut p, round);
        assert_eq!(
            p.animal_count(Animal::Sheep),
            2,
            "round {round} ends a harvest; D167 must not breed"
        );
    }
}

#[test]
fn d167_requires_a_breeding_pair() {
    // One sheep is below the normal breeding condition of 2+ of a species.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 1, vec![2, 3], 0);
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        1,
        "a single animal of a species never breeds"
    );
}

#[test]
fn d167_requires_room_for_the_newborn() {
    // Pasture full to capacity, no unfenced stable, house slot occupied by a
    // boar (so the sheep head count stays pasture-only): the normal breeding
    // condition has no room, so nothing is born.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 4, vec![2, 3], 0);
    p.pet = Some(Animal::Boar);
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        4,
        "no pasture room, no stable, no free house slot -> no birth"
    );
    assert_eq!(p.pet, Some(Animal::Boar), "the house slot is untouched");
}

#[test]
fn d167_newborn_can_go_into_the_house_slot() {
    // Pasture full to capacity with no stable, but the house slot is free:
    // the house is a legal newborn destination under the normal breeding
    // conditions, so the birth happens into the house.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 4, vec![2, 3], 0);
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(p.animal_count(Animal::Sheep), 5);
    assert_eq!(p.pet, Some(Animal::Sheep), "the newborn went home");
}

#[test]
fn d167_newborn_can_go_into_an_empty_unfenced_stable() {
    // Pasture full, but an empty unfenced stable cell can hold the newborn.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 4, vec![2, 3], 0);
    p.farm[14].stable = true;
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(p.animal_count(Animal::Sheep), 5);
    assert_eq!(p.farm[14].stable_animal, Some(Animal::Sheep));
}

// ---------------------------------------------------------------------------
// NOT a breeding phase
// ---------------------------------------------------------------------------

#[test]
fn d167_birth_does_not_fire_harvest_end_triggers() {
    // A145 綱作り gains 1 reed at the END OF EACH HARVEST. D167's birth
    // happens at the end of a NON-harvest round through the end-of-work-phase
    // site, so A145 must never pay for it: the birth is not a breeding phase
    // and not a harvest end.
    let set = d167_with_a145_set();
    let mut p = player_with_herd(Animal::Sheep, 2, vec![2, 3], 0);
    p.played_cards.push("A145".into());
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        3,
        "the D167 birth itself still happened"
    );
    assert_eq!(
        p.supply.reed, 0,
        "A145's end-of-harvest trigger must not fire for the D167 birth"
    );
}

#[test]
fn d167_birth_leaves_the_harvest_breeding_plan_untouched() {
    // The harvest's own breeding (BreedingPlan::simple) is plan-driven and
    // independent: the D167 helper runs outside `Game::harvest`, so a
    // qualifying species still breeds once per harvest AND once per
    // non-harvest round end — the two sites share no state. A player with a
    // kept pair gets exactly one D167 newborn per non-harvest round end, and
    // the harvest breeding would produce its own births separately.
    let set = d167_set();
    let mut p = player_with_herd(Animal::Sheep, 2, vec![2, 3], 0);
    // Two consecutive non-harvest round ends -> two separate births.
    run_work_phase_end(&set, &mut p, 1);
    run_work_phase_end(&set, &mut p, 2);
    assert_eq!(
        p.animal_count(Animal::Sheep),
        4,
        "one newborn per non-harvest round end (rounds 1 and 2)"
    );
}

// ---------------------------------------------------------------------------
// Newborn is an animal acquisition (A153/B154 contract)
// ---------------------------------------------------------------------------

#[test]
fn d167_birth_reevaluates_after_animal_acquisition_bonuses() {
    // B154 羊持ち: after any animal acquisition, 7+ sheep -> +3 points and
    // +2 food, once per game. The D167 birth is an acquisition (the same
    // contract the harvest's breeding births follow), so it triggers B154.
    // The bonus points live on `animal_acquisition_bonus_points`, separate
    // from the printed `card_points` counter.
    let set = d167_with_b154_set();
    let mut p = player_with_herd(Animal::Sheep, 7, vec![2, 3, 4, 5], 0);
    p.played_cards.push("B154".into());
    run_work_phase_end(&set, &mut p, 1);
    assert_eq!(p.animal_count(Animal::Sheep), 8);
    assert_eq!(
        p.animal_acquisition_bonus_points, 3,
        "B154's +3 points fire after the D167 birth"
    );
    assert_eq!(
        p.supply.food, 2,
        "B154's +2 food fires after the D167 birth"
    );
    assert_eq!(
        p.card_points, 0,
        "acquisition bonuses never join the card-points counter"
    );
}

#[test]
fn d167_birth_with_bonus_awards_only_once_per_game() {
    // B154 tracks its award on the player, so a second D167 birth in a later
    // round must not award again.
    let set = d167_with_b154_set();
    let mut p = player_with_herd(Animal::Sheep, 7, vec![2, 3, 4, 5], 0);
    p.played_cards.push("B154".into());
    run_work_phase_end(&set, &mut p, 1);
    run_work_phase_end(&set, &mut p, 2);
    assert_eq!(p.animal_count(Animal::Sheep), 9);
    assert_eq!(
        p.animal_acquisition_bonus_points, 3,
        "B154 awards once per game even across two D167 births"
    );
    assert_eq!(p.supply.food, 2);
}

// ---------------------------------------------------------------------------
// Definition / registry shape
// ---------------------------------------------------------------------------

#[test]
fn d167_definition_matches_the_spec() {
    let set = d167_set();
    let card = set.definition("D167").expect("D167 implemented");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![], "D167 has no printed cost");
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.as_slice(),
        [
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            },
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 1
            },
            CardEffect::AfterWorkPhaseBreedOneAnimal,
        ]
    ));
    assert_eq!(
        card.effects[2].public_tag(),
        "after_work_phase_breed_one_animal"
    );
}

#[test]
fn d167_is_reachable_through_the_default_registry() {
    let registry = build_default_registry().expect("default registry");
    assert!(
        registry.iter().any(|c| c.external_id == "D167"),
        "D167 must be registered from verified_band_d_four_player_cards"
    );
}

#[test]
fn d167_is_four_player_only() {
    // Spec eligibility (2=no, 3=no, 4=yes). The MinimumPlayers(4) guard
    // projects the effects away below 4 players, and a projected set carrying
    // a card with no active effects is REJECTED by design (PR #368), so a
    // pool containing D167 cannot project below 4 players at all — the same
    // fail-closed eligibility the other band-D cards use. The A/B two-player
    // preset never carries the card.
    let preset = verified_basic_card_set(2).unwrap();
    assert!(preset.definition("D167").is_none());
    for players in [2usize, 3] {
        let error = d167_set()
            .projected_for_players(players)
            .expect_err("D167 must not project below 4 players");
        assert!(
            error.contains("D167"),
            "the projection error must name D167: {error}"
        );
    }
    let set = d167_set()
        .projected_for_players(4)
        .expect("D167 projects at 4 players");
    let card = set.definition("D167").expect("D167 survives at 4 players");
    assert!(
        !card.effects.is_empty(),
        "D167 keeps its effects at 4 players"
    );
}
