use crate::cards::{card_set_for_game, verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::Transition;

fn forced_hands(
    set: &CardSet,
    players: usize,
    seat0_occ_first: Option<&str>,
    seat0_minor_first: Option<&str>,
) -> Vec<Vec<String>> {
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
        let first_occ = if seat == 0 { seat0_occ_first } else { None };
        let first_minor = if seat == 0 { seat0_minor_first } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, first_minor);
        hands.push([occ, minor].concat());
    }
    hands
}

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut std::collections::BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_string());
        used.insert(id.to_string());
        // The forced first card must also LEAVE the shared pool, or a
        // later seat scans it again as "already used" and the joint pool
        // arithmetic (21 occupations for three seats) runs out one short.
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

fn two_player_game(hands: Vec<Vec<String>>) -> Game {
    let set = verified_basic_card_set(2).expect("verified card set");
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

fn place(game: &mut Game, player: usize, action: Action, why: &str) {
    game.public.active_player = player;
    assert_eq!(
        game.apply_with_plans(action, None, None, &SimpleHarvestDetails),
        Ok(Transition::Completed),
        "{why}"
    );
}

fn accumulated(game: &Game, space: Space) -> u32 {
    game.public.accumulations.get(&space).copied().unwrap_or(0)
}

fn play_b062_at_meeting_place(game: &mut Game) {
    game.public.players[0].supply.wood = 1; // B062 costs 1 wood
    place(
        game,
        0,
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B062".into(),
            },
        },
        "playing B062 at the Minor Improvement space must complete",
    );
}

#[test]
fn b062_other_players_farmland_worker_gives_food3() {
    let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
    let mut game = two_player_game(hands);
    // Destination: B062 moves from the hand into the owner's played area.
    play_b062_at_meeting_place(&mut game);
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&"B062".to_string()),
        "B062 must sit in the owner's played area"
    );
    assert!(
        !game.public.players[1]
            .played_cards
            .contains(&"B062".to_string()),
        "B062 must not leak to the other player"
    );
    let p0_food = game.public.players[0].supply.food;
    // Another player's family member stands on Farmland.
    place(
        &mut game,
        1,
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        },
        "P1's farmland placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.food, p0_food,
        "the farmland placement alone must not pay the B062 food"
    );
    // The owner then uses GrainSeeds: the official text pays food 3 NOW.
    place(
        &mut game,
        0,
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        "P0's grain seeds placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.food,
        p0_food + 3,
        "B062 must pay food 3 to the owner at the grain seeds placement"
    );
    assert_eq!(
        game.public.players[1].supply.food, 3,
        "the other player must receive nothing (recipient check)"
    );
}

#[test]
fn b062_unoccupied_farmland_pays_nothing() {
    let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
    let mut game = two_player_game(hands);
    play_b062_at_meeting_place(&mut game);
    let p0_food = game.public.players[0].supply.food;
    // Nobody stands on Farmland; P1 takes Forest instead.
    place(
        &mut game,
        1,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        "P1's forest placement must complete",
    );
    place(
        &mut game,
        0,
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        "P0's grain seeds placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.food, p0_food,
        "no farmland worker means no B062 food"
    );
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "the grain seeds action itself still pays its grain"
    );
}

#[test]
fn b062_own_farmland_worker_gives_food3() {
    let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
    let mut game = two_player_game(hands);
    // B062 sits in the owner's played area (played in an earlier round;
    // the play route itself is covered by the sibling tests here).
    game.public.players[0].played_cards.push("B062".into());
    // The owner's OWN family member stands on Farmland.
    place(
        &mut game,
        0,
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        },
        "P0's farmland placement must complete",
    );
    place(
        &mut game,
        1,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        "P1's day laborer placement must complete",
    );
    let p0_food = game.public.players[0].supply.food;
    place(
        &mut game,
        0,
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        "P0's grain seeds placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.food,
        p0_food + 3,
        "the owner's own farmland worker must satisfy the predicate too"
    );
}

#[test]
fn b062_other_players_grain_seeds_placement_pays_owner_nothing() {
    // Trigger separation (recipient / firing point): B062 fires only when
    // the OWNER takes GrainSeeds. Another player taking GrainSeeds while
    // a family member stands on Farmland (here the owner's own, in round
    // 2) must pay nobody; the taker only receives the action's own grain.
    let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, None, Some("B062"));
    let mut game = two_player_game(hands);
    play_b062_at_meeting_place(&mut game);
    // Round 1: P1 stands on Farmland, then the round rolls over (workers
    // return, used spaces clear).
    place(
        &mut game,
        1,
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        },
        "P1's farmland placement must complete",
    );
    game.start_round().expect("round start must succeed");
    // Round 2: the OWNER's family member stands on Farmland.
    place(
        &mut game,
        0,
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        },
        "P0's farmland placement must complete",
    );
    let p0_food = game.public.players[0].supply.food;
    let p1_food = game.public.players[1].supply.food;
    let p0_grain = game.public.players[0].supply.grain;
    let p1_grain = game.public.players[1].supply.grain;
    place(
        &mut game,
        1,
        Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        },
        "P1's grain seeds placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.food, p0_food,
        "the owner must not be paid by another player's grain seeds placement"
    );
    assert_eq!(
        game.public.players[1].supply.food, p1_food,
        "P1 holds no B062 and gains no B062 food"
    );
    // Measured on seed 1 with these forced hands: the round-2 grain-seeds
    // schedule pays 1 grain to the taker.
    assert_eq!(
        game.public.players[1].supply.grain,
        p1_grain + 1,
        "the grain seeds action pays its accumulated grain to the taker"
    );
    assert_eq!(
        game.public.players[0].supply.grain, p0_grain,
        "the owner receives no grain from another player's placement"
    );
}

#[test]
fn b121_forest_always_pays_and_claypit_does_not_at_two_players() {
    let hands = forced_hands(&verified_basic_card_set(2).unwrap(), 2, Some("B121"), None);
    let mut game = two_player_game(hands);
    // Destination: B121 is played as a free occupation at Lessons.
    place(
        &mut game,
        0,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B121".into(),
            },
        },
        "playing B121 at Lessons must complete",
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&"B121".to_string()),
        "B121 must sit in the owner's played area"
    );
    place(
        &mut game,
        1,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        "P1's day laborer placement must complete",
    );
    // ClayPit at 2 players: exactly the accumulated clay, no B121 bonus.
    let clay_before = game.public.players[0].supply.clay;
    let accumulated_clay = accumulated(&game, Space::ClayPit);
    place(
        &mut game,
        0,
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        "P0's clay pit placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before + accumulated_clay,
        "B121 must not fire on ClayPit at 2 players"
    );
    assert_eq!(
        game.public.players[1].supply.clay, 0,
        "the other player must receive nothing (recipient check)"
    );
    // Round 2: Forest still pays the always-on clay 1.
    game.start_round().expect("round start must succeed");
    let clay_before_forest = game.public.players[0].supply.clay;
    let accumulated_wood = accumulated(&game, Space::Forest);
    place(
        &mut game,
        0,
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        "P0's forest placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.wood, accumulated_wood,
        "the forest action itself pays only the accumulated wood"
    );
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before_forest + 1,
        "B121 must fire on Forest at 2 players too"
    );
}

#[test]
fn b121_claypit_pays_clay1_at_three_players() {
    // Three seats need 21 occupations + 21 minors, but the official game
    // pool for 3 players holds fewer, so pad with inert filler cards
    // (same pattern as the engine's A025 sharing test). The experimental
    // pool carries the registry's merged 3-player B121 definition
    // (Forest/ReedBank + ClayPit behind MinimumPlayers(3)).
    let mut set = card_set_for_game(3, true);
    let mut filler = 0usize;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        while set.definitions.iter().filter(|c| c.kind == kind).count() < 21 {
            filler += 1;
            set.definitions.push(crate::cards::CardDefinition {
                use_limit: None,
                id: format!("filler_{filler}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
    }
    let hands = forced_hands(&set, 3, Some("B121"), None);
    let mut game = Game::with_cards_and_hands(
        Config {
            players: 3,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("3p game creation must succeed");
    place(
        &mut game,
        0,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B121".into(),
            },
        },
        "playing B121 at Lessons must complete",
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&"B121".to_string()),
        "B121 must sit in the owner's played area"
    );
    place(
        &mut game,
        1,
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        "P1's day laborer placement must complete",
    );
    place(
        &mut game,
        2,
        Action {
            space: Space::Fishing,
            detail: Detail::None,
        },
        "P2's fishing placement must complete",
    );
    // ClayPit at 3 players: the accumulated clay PLUS the B121 clay 1.
    let clay_before = game.public.players[0].supply.clay;
    let accumulated_clay = accumulated(&game, Space::ClayPit);
    place(
        &mut game,
        0,
        Action {
            space: Space::ClayPit,
            detail: Detail::None,
        },
        "P0's clay pit placement must complete",
    );
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before + accumulated_clay + 1,
        "B121 must fire on ClayPit at 3 players"
    );
    assert_eq!(
        game.public.players[1].supply.clay, 0,
        "P1 must receive nothing (recipient check)"
    );
    assert_eq!(
        game.public.players[2].supply.clay, 0,
        "P2 must receive nothing (recipient check)"
    );
}
