//! A124 石材研磨師 (Knapper): before using an action space in rounds 5-7,
//! gain 1 stone.
//!
//! Exercises `card_events::dispatch_before_work_step` (the engine's pre-work
//! chain) and asserts the stone grant is round-gated ([5, 6, 7]) and scoped to
//! the card's owner. Mirrors `data/bga-card-tests/A124.json` (A124-normal /
//! A124-not-triggered).

use agricola_re_ai::card_events::dispatch_before_work_step;
use agricola_re_ai::cards::{
    verified_minor_worker_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Player, Space};
use agricola_re_ai::pending::BeforeWorkStage;
use std::collections::BTreeMap;

fn a124_card_set(players: usize) -> CardSet {
    let mut definitions = verified_minor_worker_cards(players);
    let needed = 7 * players;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let have = definitions.iter().filter(|c| c.kind == kind).count();
        for index in have..needed {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("A124_FILLER_{}_{index}", kind as u8),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

fn use_farmland(actor: usize, round: u8, players: &mut [Player], set: &CardSet) {
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    dispatch_before_work_step(
        set,
        actor,
        round,
        &Action {
            space: Space::Farmland,
            detail: Detail::None,
        },
        players,
        &mut event_budget,
        &mut card_uses,
        &card_use_limits,
        BeforeWorkStage::Actor,
        0,
    )
    .unwrap();
}

#[test]
fn a124_grants_stone_in_rounds_5_to_7() {
    let set = a124_card_set(2);
    eprintln!(
        "DEBUG: A124 def = {:?}",
        set.definition("A124").map(|c| format!("{:?}", c.effects))
    );
    for round in [5, 6, 7] {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A124".into());
        eprintln!(
            "DEBUG: round {} played_cards = {:?}, stone_before = {}",
            round, players[0].played_cards, players[0].supply.stone
        );
        use_farmland(0, round, &mut players, &set);
        eprintln!(
            "DEBUG: round {} stone_after = {}",
            round, players[0].supply.stone
        );
        assert_eq!(
            players[0].supply.stone, 1,
            "round {round} grants 1 stone to the owner"
        );
        assert_eq!(
            players[1].supply.stone, 0,
            "round {round}: other player gains nothing"
        );
    }
}

#[test]
fn a124_not_triggered_outside_rounds_5_to_7() {
    let set = a124_card_set(2);
    for round in [4, 8] {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A124".into());
        use_farmland(0, round, &mut players, &set);
        assert_eq!(players[0].supply.stone, 0, "round {round} grants nothing");
    }
    {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("A124".into());
        use_farmland(1, 5, &mut players, &set);
        assert_eq!(players[0].supply.stone, 0, "owner not acting gains nothing");
        assert_eq!(players[1].supply.stone, 0, "non-owner gains nothing");
    }
}
