//! A163 熟練建築家 (Building Expert) scenario tests for the printed
//! Resource Market trigger, worker-ordinal tiers, owner scope, and timing.
//!
//! These tests drive the production after-worker dispatcher. The protected
//! `tests/` tree is intentionally unchanged.

use super::dispatch_after_worker_with_previous;
use crate::cards::{
    verified_band_a_cards, AccumulationMatcher, CardEffect, CardSet, CardState, PostPlayDestination,
};
use crate::model::{Good, Player, Space};
use crate::pending::Transition;
use std::collections::{BTreeMap, BTreeSet};

fn players_with_card(player_count: usize, card_owner: Option<usize>) -> Vec<Player> {
    let mut players: Vec<Player> = (0..player_count).map(|seat| Player::new(seat, 0)).collect();
    if let Some(owner) = card_owner {
        players[owner].played_cards.push("A163".to_owned());
    }
    players
}

fn after_worker(players: &mut [Player], actor: usize, space: Space, ordinal: u8) {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let mut cards = CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule = BTreeMap::new();

    let transition = dispatch_after_worker_with_previous(
        &set,
        actor,
        space,
        None,
        &mut cards,
        players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_schedule,
        None,
        None,
        None,
        ordinal,
        Vec::new(),
    )
    .expect("A163 after-worker dispatch must resolve");
    assert!(matches!(transition, Transition::Completed));
    assert!(pending.is_none(), "A163 has no decision to pause for");
}

fn a163() -> crate::cards::CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|definition| definition.id == "A163")
        .expect("A163 must be defined in verified_band_a_cards")
}

#[test]
fn a163_definition_matches_free_printed_effect() {
    let definition = a163();
    assert!(definition.cost.is_empty(), "A163 is free to play");
    assert_eq!(definition.points, 0);
    assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(definition.effects.len(), 1);
    match &definition.effects[0] {
        CardEffect::AfterWorkerOrdinalAccumulationGain { matcher, tiers } => {
            assert_eq!(*matcher, AccumulationMatcher::Space(Space::ResourceMarket));
            assert_eq!(
                tiers.as_slice(),
                &[
                    (None, vec![(Good::Wood, 1)]),
                    (None, vec![(Good::Clay, 1)]),
                    (None, vec![(Good::Reed, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                ]
            );
        }
        other => panic!("unexpected A163 effect: {other:?}"),
    }
}

#[test]
fn a163_resource_market_ordinal_tiers_and_every_use() {
    for (ordinal, good) in [
        (1, Good::Wood),
        (2, Good::Clay),
        (3, Good::Reed),
        (4, Good::Stone),
        (5, Good::Stone),
    ] {
        let mut players = players_with_card(1, Some(0));
        after_worker(&mut players, 0, Space::ResourceMarket, ordinal);
        assert_eq!(players[0].supply.get(good), 1, "ordinal {ordinal}");
    }

    let mut players = players_with_card(1, Some(0));
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    assert_eq!(players[0].supply.wood, 2, "the effect applies on every use");
}

#[test]
fn a163_wrong_space_missing_card_and_out_of_range_ordinal_do_not_trigger() {
    let mut players = players_with_card(1, Some(0));
    after_worker(&mut players, 0, Space::Forest, 2);
    after_worker(&mut players, 0, Space::ResourceMarket, 6);
    assert_eq!(players[0].supply.wood, 0);
    assert_eq!(players[0].supply.clay, 0);
    assert_eq!(players[0].supply.reed, 0);
    assert_eq!(players[0].supply.stone, 0);

    let mut players = players_with_card(1, None);
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    assert_eq!(players[0].supply.wood, 0, "an unplayed card cannot trigger");

    let mut players = players_with_card(1, Some(0));
    after_worker(&mut players, 0, Space::ResourceMarket, 0);
    assert_eq!(
        players[0].supply.wood, 0,
        "ordinal zero has no printed tier"
    );
}

#[test]
fn a163_triggers_only_for_its_owner_and_only_after_it_is_played() {
    let mut players = players_with_card(2, Some(1));
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    assert_eq!(players[0].supply.wood, 0);
    assert_eq!(
        players[1].supply.wood, 0,
        "another player's action is not owned"
    );

    after_worker(&mut players, 1, Space::ResourceMarket, 2);
    assert_eq!(
        players[1].supply.clay, 1,
        "the owner gets the 2nd-person tier"
    );

    let mut players = players_with_card(1, None);
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    assert_eq!(
        players[0].supply.wood, 0,
        "no reward before the card is played"
    );
    players[0].played_cards.push("A163".to_owned());
    after_worker(&mut players, 0, Space::ResourceMarket, 2);
    assert_eq!(
        players[0].supply.wood, 0,
        "the earlier action is not replayed"
    );
    assert_eq!(players[0].supply.clay, 1, "later qualifying use triggers");
}

#[test]
fn a163_bonus_does_not_pay_a_cost_or_consume_other_goods() {
    let mut players = players_with_card(1, Some(0));
    players[0].supply.wood = 4;
    players[0].supply.clay = 3;
    players[0].supply.reed = 2;
    players[0].supply.stone = 1;
    after_worker(&mut players, 0, Space::ResourceMarket, 1);
    assert_eq!(players[0].supply.wood, 5);
    assert_eq!(players[0].supply.clay, 3);
    assert_eq!(players[0].supply.reed, 2);
    assert_eq!(players[0].supply.stone, 1);
}
