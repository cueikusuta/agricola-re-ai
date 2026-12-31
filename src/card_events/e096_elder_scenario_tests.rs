//! E096 長老 (Elder) scenario tests driven through the real engine occupation
//! play path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/E096.json`): ラウンド1の労働フェイズ開始時、人物を置かずにこの
//! カードを出すことができる。Cost: none. Printed points: 0.
//!
//! The definition carries `CardEffect::FreePlayRoundOneLaborStart`. The
//! free-play timing at the start of round 1's work phase is not expressible in
//! the current action vocabulary, so the card behaves as an ordinary
//! occupation: it moves to the played area, costs nothing and grants nothing
//! else. These tests pin that behaviour.

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::Transition;

const CARD: &str = "E096";

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut std::collections::BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_string());
        used.insert(id.to_string());
        if let Some(pos) = pool.iter().position(|c| c == id) {
            pool.remove(pos);
        }
    }
    let mut index = 0;
    while out.len() < 7 {
        assert!(index < pool.len(), "card pool ran out of cards");
        let id = pool[index].clone();
        index += 1;
        if used.contains(&id) {
            continue;
        }
        out.push(id.clone());
        used.insert(id);
    }
    *pool = pool[index..].to_vec();
    out
}

fn forced_hands(set: &CardSet, players: usize) -> Vec<Vec<String>> {
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..players {
        let first_occ = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, None);
        hands.push([occ, minor].concat());
    }
    hands
}

fn game_with_e096_in_seat0_hand() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    // The built-in two-player pool carries only A/B new-mechanism cards, so
    // E096 is added from the shared definition list.
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            crate::cards::new_mechanism_card_definitions(2)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let hands = forced_hands(&set, 2);
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 96,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

#[test]
fn e096_plays_at_lessons_and_grants_nothing_else() {
    let mut game = game_with_e096_in_seat0_hand();
    let before = game.public.players[0].supply.clone();
    game.public.active_player = 0;
    assert_eq!(
        game.apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "E096 must be playable as an occupation at Lessons"
    );
    let owner = &game.public.players[0];
    assert!(
        owner.played_cards.iter().any(|id| id == CARD),
        "E096 enters the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == CARD),
        "E096 leaves the hand"
    );
    assert_eq!(owner.supply.food, before.food, "no food changes hands");
    assert_eq!(owner.supply.wood, before.wood);
    assert_eq!(owner.supply.grain, before.grain);
    assert_eq!(
        owner.card_points, 0,
        "E096 has no printed or immediate points"
    );
    assert!(game.pending.is_none(), "E096 opens no decision");
}

/// E096-not-round1: the card's `FreePlayRoundOneLaborStart` is a no-op marker;
/// from round 2 onward the card plays as an ordinary occupation with no
/// special timing or free re-fire. This pins the spec test case
/// `E096-not-round1` (round 2, normal occupation play, person placed).
#[test]
fn e096_round2_plays_as_ordinary_occupation_with_no_refire() {
    let mut game = game_with_e096_in_seat0_hand();
    // Advance to round 2 to confirm no round-1-only behaviour leaks.
    game.public.round = 2;
    let before = game.public.players[0].supply.clone();
    game.public.active_player = 0;
    assert_eq!(
        game.apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "E096 must be playable as an ordinary occupation in round 2"
    );
    let owner = &game.public.players[0];
    assert!(
        owner.played_cards.iter().any(|id| id == CARD),
        "E096 enters the played area in round 2"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == CARD),
        "E096 leaves the hand in round 2"
    );
    assert_eq!(owner.supply.food, before.food, "no food changes in round 2");
    assert_eq!(owner.supply.wood, before.wood);
    assert_eq!(owner.supply.grain, before.grain);
    assert_eq!(
        owner.card_points, 0,
        "E096 grants no points in round 2"
    );
    assert!(
        game.pending.is_none(),
        "E096 opens no decision in round 2"
    );
}
