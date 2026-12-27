//! C117 補助作業員 (Legworker) scenario tests driven through the real engine
//! placement path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/C117.json`): 自分の人物がすでに置かれているアクションスペースと
//! 辺を共有するアクションスペースを使うたび、木材1を得る。Cost: none. Printed points: 0.
//!
//! The card sets `orthogonal_adjacent_wood` when played (Passive
//! OrthogonalAdjacentWood) and the after-worker dispatcher grants 1 wood when
//! the newly used space is orthogonally adjacent (edge-sharing, no diagonals)
//! to another space the same player already occupies this round.

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::Transition;

const CARD: &str = "C117";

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

fn game_with_c117_in_seat0_hand() -> Game {
    let set = verified_basic_card_set(2).expect("verified card set");
    let hands = forced_hands(&set, 2);
    let mut game = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 117,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed");
    for player in &mut game.public.players {
        player.supply.food = 20;
    }
    game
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

/// Round 1: seat 0 plays C117 at the Meeting Place, both seats finish their
/// round-1 placements, and the harvest brings the game to round 2.
fn game_in_round_two_with_c117_played() -> Game {
    let mut game = game_with_c117_in_seat0_hand();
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
        "playing C117 from hand must complete"
    );
    assert!(game.public.players[0]
        .played_cards
        .contains(&CARD.to_string()));
    assert!(game.public.players[0].orthogonal_adjacent_wood);
    place(&mut game, 1, Space::Fishing, "seat 1 round-1 filler");
    place(&mut game, 0, Space::ReedBank, "seat 0 round-1 filler");
    place(&mut game, 1, Space::Forest, "seat 1 round-1 filler");
    assert_eq!(game.public.round, 2, "the harvest starts round 2");
    game
}

#[test]
fn c117_orthogonal_neighbours_share_an_edge_only() {
    let clay = crate::model::action_board_orthogonal_neighbors(Space::ClayPit, 2, false);
    assert!(
        clay.contains(&Space::DayLaborer),
        "Clay Pit shares an edge with Day Labourer"
    );
    assert!(
        clay.contains(&Space::Forest),
        "Clay Pit shares an edge with Forest"
    );
    let forest = crate::model::action_board_orthogonal_neighbors(Space::Forest, 2, false);
    assert!(forest.contains(&Space::ClayPit));
    assert!(
        !forest.contains(&Space::DayLaborer),
        "Forest and Day Labourer are only diagonal, so no trigger"
    );
}

#[test]
fn c117_gains_one_wood_for_a_space_adjacent_to_own_worker() {
    let mut game = game_in_round_two_with_c117_played();
    place(
        &mut game,
        0,
        Space::DayLaborer,
        "seat 0 Day Labourer must complete",
    );
    place(&mut game, 1, Space::GrainSeeds, "seat 1 round-2 filler");
    let wood_before = game.public.players[0].supply.wood;
    place(
        &mut game,
        0,
        Space::ClayPit,
        "seat 0 Clay Pit must complete",
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 1,
        "Clay Pit is adjacent to the owner's Day Labourer worker"
    );
}

#[test]
fn c117_does_not_trigger_on_a_diagonal_or_foreign_worker() {
    let mut game = game_in_round_two_with_c117_played();
    place(&mut game, 0, Space::Forest, "seat 0 Forest must complete");
    place(&mut game, 1, Space::GrainSeeds, "seat 1 round-2 filler");
    let wood_before = game.public.players[0].supply.wood;
    place(
        &mut game,
        0,
        Space::DayLaborer,
        "seat 0 Day Labourer must complete",
    );
    assert_eq!(
        game.public.players[0].supply.wood, wood_before,
        "Forest is only diagonal to Day Labourer, so C117 grants nothing"
    );

    let mut other = game_in_round_two_with_c117_played();
    place(
        &mut other,
        1,
        Space::DayLaborer,
        "seat 1 Day Labourer must complete",
    );
    let other_wood_before = other.public.players[1].supply.wood;
    place(&mut other, 0, Space::GrainSeeds, "seat 0 round-2 filler");
    place(
        &mut other,
        1,
        Space::ClayPit,
        "seat 1 Clay Pit must complete",
    );
    assert_eq!(
        other.public.players[1].supply.wood, other_wood_before,
        "seat 1 does not own C117, so their adjacent placements grant nothing"
    );
}
