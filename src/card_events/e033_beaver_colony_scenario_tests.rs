//! E033 ビーバーの巣 (Beaver Colony) scenario tests driven through the real
//! engine placement path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/E033.json`): 厩のある牧場1つに家畜を飼えない。アクション
//! スペースから葦を得るたび、ボーナス点1。Cost: none. Printed points: 1.
//!
//! Playing the card sets `must_have_empty_stable_pasture` (Passive
//! DisableOneStablePasture) and the after-worker dispatcher awards 1 bonus
//! point when the owner takes reed from an action space (`AfterWorkerBonusPoints`
//! for Reed Bank).

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::Transition;

const CARD: &str = "E033";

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
        let first_minor = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, None);
        let minor = take_seven(&mut minors, &mut used, first_minor);
        hands.push([occ, minor].concat());
    }
    hands
}

fn game_with_e033_in_seat0_hand() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    // The built-in two-player pool carries only A/B new-mechanism cards, so
    // E033 is added from the shared definition list.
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
            seed: 33,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

fn place(game: &mut Game, player: usize, space: Space, why: &str) {
    game.public.active_player = player;
    assert_eq!(
        game.apply_with_plans(
            Action {
                space,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "{why}"
    );
}

/// Seat 0 plays E033 from hand at the Meeting Place; seat 1 takes one filler
/// placement, so seat 0 is active again with the passive flag set.
fn game_with_e033_played() -> Game {
    let mut game = game_with_e033_in_seat0_hand();
    game.public.active_player = 0;
    assert_eq!(
        game.apply_with_plans(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "playing E033 from hand must complete"
    );
    assert!(game.public.players[0]
        .played_cards
        .contains(&CARD.to_string()));
    assert!(
        game.public.players[0].must_have_empty_stable_pasture,
        "playing E033 sets the empty-stable-pasture restriction"
    );
    place(&mut game, 1, Space::Fishing, "seat 1 filler");
    game
}

#[test]
fn e033_reed_from_an_action_space_awards_one_bonus_point() {
    let mut game = game_with_e033_played();
    let before = game.public.players[0].bonus_points;
    place(
        &mut game,
        0,
        Space::ReedBank,
        "seat 0 Reed Bank must complete",
    );
    assert_eq!(
        game.public.players[0].bonus_points,
        before + 1,
        "taking reed from Reed Bank awards 1 bonus point"
    );
}

#[test]
fn e033_other_spaces_award_nothing() {
    let mut game = game_with_e033_played();
    let before = game.public.players[0].bonus_points;
    place(&mut game, 0, Space::Forest, "seat 0 Forest must complete");
    assert_eq!(
        game.public.players[0].bonus_points, before,
        "Forest grants wood, not reed, so no bonus point is awarded"
    );
}
