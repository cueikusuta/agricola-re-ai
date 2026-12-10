//! A161 菜園の世話人 (Patch Caretaker): same-good accumulation-space trigger.
//!
//! The ledger/spec contract says one vegetable per use of an accumulation
//! space when the owner has already taken the same kind of goods earlier in
//! this work phase. These focused dispatcher tests pin resource-kind matching,
//! the phase boundary represented by the `used` snapshot, and the four-player
//! eligibility guard.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn a161_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A161")
        .expect("A161 is in the implemented A-deck band")
}

fn a161_set() -> CardSet {
    CardSet {
        definitions: vec![a161_card()],
    }
}

fn dispatch(use_space: Space, used_before: &[Space], owner: usize, actor: usize) -> Vec<Player> {
    dispatch_with_owner_history(use_space, used_before, used_before, owner, actor)
}

fn dispatch_with_owner_history(
    use_space: Space,
    globally_used_before: &[Space],
    owner_used_before: &[Space],
    owner: usize,
    actor: usize,
) -> Vec<Player> {
    let set = a161_set();
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut players = (0..4).map(|id| Player::new(id, 0)).collect::<Vec<_>>();
    players[owner].played_cards.push("A161".to_owned());
    players[owner]
        .work_phase_used_spaces
        .extend(owner_used_before.iter().copied());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animals = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = globally_used_before
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();

    dispatch_after_worker(
        &set,
        actor,
        use_space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut accumulations,
        &animals,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut BTreeMap::new(),
    )
    .expect("A161 dispatcher succeeds");
    players
}

#[test]
fn a161_definition_matches_cost_points_and_player_eligibility() {
    let card = a161_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "no printed cost");
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4),
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
            good: Good::Vegetable,
            amount: 1,
        }
    )));

    assert!(card_set_for_game(2, true).definition("A161").is_none());
    assert!(card_set_for_game(3, true).definition("A161").is_none());
    assert!(card_set_for_game(4, true).definition("A161").is_some());
}

#[test]
fn a161_same_good_used_at_a_different_accumulation_grants_one_vegetable() {
    // Forest and Copse both accumulate wood; the second wood space grants
    // exactly one vegetable, rather than one per matching prior space.
    let players = dispatch(Space::Copse, &[Space::Forest], 0, 0);
    assert_eq!(players[0].supply.vegetable, 1);
    assert_eq!(players[0].supply.grain, 0);
    assert_eq!(players[0].supply.food, 0);
}

#[test]
fn a161_different_good_and_no_prior_accumulation_do_not_trigger() {
    let different_good = dispatch(Space::ClayPit, &[Space::Forest], 0, 0);
    assert_eq!(different_good[0].supply.vegetable, 0);

    let none_before = dispatch(Space::ClayPit, &[], 0, 0);
    assert_eq!(none_before[0].supply.vegetable, 0);
}

#[test]
fn a161_requires_owner_history_and_only_benefits_its_owner() {
    // GrainSeeds has a fixed grain reward, not a goods accumulation; a prior
    // wood accumulation therefore cannot make it trigger.
    let non_accumulation = dispatch(Space::GrainSeeds, &[Space::Forest], 0, 0);
    assert_eq!(non_accumulation[0].supply.vegetable, 0);

    // Global use by an opponent is not the owner's prior use of a same-good
    // accumulation space.
    let opponent_used_first =
        dispatch_with_owner_history(Space::Copse, &[Space::Forest], &[], 0, 0);
    assert_eq!(opponent_used_first[0].supply.vegetable, 0);

    let other_player_acts = dispatch(Space::Copse, &[Space::Forest], 0, 1);
    assert_eq!(other_player_acts[0].supply.vegetable, 0);
    assert_eq!(other_player_acts[1].supply.vegetable, 0);
}
