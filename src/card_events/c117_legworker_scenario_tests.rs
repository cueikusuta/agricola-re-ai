//! C117 補助作業員 (Legworker) scenario tests driven through the real engine
//! placement path (`CardKind::Occupation` via `Space::Lessons`).
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/C117.json`): すでに自分の人物が置いてあるアクションスペースに
//! 縦横方向に隣接するアクションスペースを使うたび、木材1を得る。Cost: none. Printed points: 0.
//!
//! Uses the existing `BoardLayout::revised_2016` coordinates (base board plus
//! revealed round cards, including base/round-card seams) without introducing
//! a new shared geometry model. The V11 predicate and full `board_geometry`
//! spec holds remain unresolved (`needs_resolution`).

use std::collections::{BTreeMap, BTreeSet};

use crate::cards::{
    new_mechanism_card_definitions, verified_basic_card_set, CardEffect, CardKind, CardSet,
    PassiveRule,
};
use crate::engine::{Action, AnimalPlan, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::harvest_window_and_adjacency::{AdjacencyAxis, BoardLayout};
use crate::model::{Animal, Config, Game, RoundCard, Space};
use crate::pending::Transition;

const CARD: &str = "C117";

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut BTreeSet<String>,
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
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..players {
        let first_occ = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, None);
        hands.push([occ, minor].concat());
    }
    hands
}

fn card_set_with_c117() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            new_mechanism_card_definitions(2)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    set
}

fn round_order(game: &Game) -> Vec<RoundCard> {
    let mut order = game.public.revealed.clone();
    order.extend(game.hidden_round_deck.iter().rev().copied());
    order
}

fn game_with_c117_and_rounds<F>(predicate: F) -> Game
where
    F: Fn(&[RoundCard]) -> bool,
{
    let set = card_set_with_c117();
    let hands = forced_hands(&set, 2);
    for seed in 1u64..=400 {
        let game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set.clone(),
            hands.clone(),
            0,
        )
        .expect("game creation must succeed");
        let order = round_order(&game);
        if predicate(&order) {
            return game;
        }
    }
    panic!("no seed matched requested round order within 1..=400");
}

fn place_detail(game: &mut Game, player: usize, space: Space, detail: Detail, why: &str) {
    assert_eq!(game.public.active_player, player, "{why}: active player");
    assert_eq!(
        game.apply_with_plans(Action { space, detail }, None, None, &SimpleHarvestDetails),
        Ok(Transition::Completed),
        "{why}"
    );
}

fn place(game: &mut Game, player: usize, space: Space, why: &str) {
    place_detail(game, player, space, Detail::None, why);
}

fn play_c117(game: &mut Game, why: &str) {
    place_detail(
        game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: CARD.into(),
        },
        why,
    );
    assert!(game.public.players[0]
        .played_cards
        .contains(&CARD.to_string()));
    assert!(
        game.public.players[0].orthogonal_adjacent_wood,
        "playing C117 sets the passive flag"
    );
}

fn take_one_sheep_to_pet(game: &mut Game, player: usize, why: &str) {
    let quantity = game.public.animal_accumulations[&Space::SheepMarket];
    assert_eq!(
        quantity, 1,
        "{why}: expected 1 sheep on newly revealed market"
    );
    place_detail(
        game,
        player,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }),
        why,
    );
}

fn assert_save_replay_exact(game: &Game, why: &str) {
    let saved = game.save_json().expect("save_json must succeed");
    let loaded = Game::load_json(&saved).expect("load_json must replay cleanly");
    assert_eq!(loaded.state_hash(), game.state_hash(), "{why}: state_hash");
    assert_eq!(
        loaded.integrity_hash(),
        game.integrity_hash(),
        "{why}: integrity_hash"
    );
    assert_eq!(
        loaded.public.players[0].supply.wood, game.public.players[0].supply.wood,
        "{why}: seat 0 wood"
    );
}

#[test]
fn c117_is_occupation_and_matches_spec_for_all_player_counts() {
    for players in [2, 3, 4] {
        let def = new_mechanism_card_definitions(players)
            .into_iter()
            .find(|card| card.id == CARD)
            .unwrap_or_else(|| panic!("C117 missing at {players}p"));
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::OrthogonalAdjacentWood,
            }]
        );
    }
}

#[test]
fn c117_revised_layout_checks_base_seams_and_excludes_self_and_diagonals() {
    let revealed = [
        Space::SheepMarket,
        Space::Fencing,
        Space::MajorImprovement,
        Space::GrainUtilization,
        Space::FamilyGrowthWithRoom,
    ];
    let layout = BoardLayout::revised_2016(2, &revealed);

    // Base board edges and base -> Stage 1 seam edges.
    let lessons = layout.adjacent_spaces(Space::Lessons, AdjacencyAxis::Orthogonal);
    assert!(lessons.contains(&Space::FarmExpansion));
    assert!(lessons.contains(&Space::DayLaborer));
    assert!(lessons.contains(&Space::SheepMarket));
    assert!(!lessons.contains(&Space::Lessons));
    assert!(!lessons.contains(&Space::MeetingPlace));

    let forest = layout.adjacent_spaces(Space::Forest, AdjacencyAxis::Orthogonal);
    assert!(forest.contains(&Space::DayLaborer));
    assert!(forest.contains(&Space::GrainSeeds));
    assert!(forest.contains(&Space::ClayPit));
    assert!(forest.contains(&Space::MajorImprovement));
    assert!(!forest.contains(&Space::MeetingPlace));
    assert!(!forest.contains(&Space::Farmland));

    // Stage 1 -> Stage 2 seam edge.
    let r1 = layout.adjacent_spaces(Space::SheepMarket, AdjacencyAxis::Orthogonal);
    assert!(r1.contains(&Space::Lessons));
    assert!(r1.contains(&Space::Fencing));
    assert!(r1.contains(&Space::FamilyGrowthWithRoom));
    assert!(!r1.contains(&Space::SheepMarket));
}

#[test]
fn c117_seam_and_base_orthogonal_edges_grant_one_wood_and_replay() {
    let mut game =
        game_with_c117_and_rounds(|order| order.first() == Some(&RoundCard::SheepMarket));
    // Round 1: seat 0 plays C117 at Lessons (2,0), then takes R1 SheepMarket (3,0)
    // across the base-board / Stage-1 seam.
    play_c117(&mut game, "seat 0 plays C117 at Lessons");
    assert_eq!(game.public.players[0].supply.wood, 0);
    place(&mut game, 1, Space::Fishing, "seat 1 filler");
    take_one_sheep_to_pet(&mut game, 0, "seat 0 R1 SheepMarket across seam");
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "Lessons (2,0) and R1 SheepMarket (3,0) share an edge across the seam"
    );
    place(&mut game, 1, Space::ReedBank, "seat 1 filler");
    assert_save_replay_exact(&game, "after seam trigger");

    // Round 2: DayLaborer (2,1) -> Forest (2,2) grants +1 wood on top of accumulation.
    assert_eq!(game.public.round, 2);
    place(&mut game, 0, Space::DayLaborer, "seat 0 DayLaborer");
    assert_eq!(game.public.players[0].supply.wood, 1);
    place(&mut game, 1, Space::Fishing, "seat 1 filler");
    let wood_before = game.public.players[0].supply.wood;
    let forest_acc = game.public.accumulations[&Space::Forest];
    place(
        &mut game,
        0,
        Space::Forest,
        "seat 0 Forest adjacent to DayLaborer",
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + forest_acc + 1,
        "Forest (2,2) shares an edge with DayLaborer (2,1)"
    );
    place(&mut game, 1, Space::ClayPit, "seat 1 filler");
    assert_save_replay_exact(&game, "after base orthogonal trigger");
}

#[test]
fn c117_does_not_trigger_on_self_play_diagonal_other_seat_or_same_space() {
    // 1. Playing C117 on Lessons (2,0) while already occupying adjacent DayLaborer (2,1)
    // must not trigger on the play placement itself.
    let mut self_play =
        game_with_c117_and_rounds(|order| order.first() == Some(&RoundCard::SheepMarket));
    place(&mut self_play, 0, Space::DayLaborer, "seat 0 DayLaborer");
    place(&mut self_play, 1, Space::Fishing, "seat 1 filler");
    play_c117(&mut self_play, "seat 0 plays C117 at adjacent Lessons");
    assert_eq!(
        self_play.public.players[0].supply.wood, 0,
        "C117 must not fire on the Lessons placement that played it"
    );
    place(&mut self_play, 1, Space::ReedBank, "seat 1 filler");

    // 2. Round 2: diagonal-only own workers (GrainSeeds (1,2) -> DayLaborer (2,1))
    // grant 0 wood; seat 1 using adjacent spaces without owning C117 grants 0 wood.
    assert_eq!(self_play.public.round, 2);
    place(&mut self_play, 0, Space::GrainSeeds, "seat 0 GrainSeeds");
    place_detail(
        &mut self_play,
        1,
        Space::Farmland,
        Detail::Plow { cell: 1 },
        "seat 1 Farmland",
    );
    place(
        &mut self_play,
        0,
        Space::DayLaborer,
        "seat 0 DayLaborer diagonal",
    );
    assert_eq!(
        self_play.public.players[0].supply.wood, 0,
        "GrainSeeds (1,2) is only diagonal to DayLaborer (2,1)"
    );
    place(
        &mut self_play,
        1,
        Space::ClayPit,
        "seat 1 ClayPit adjacent to own Farmland",
    );
    assert_eq!(
        self_play.public.players[1].supply.wood, 0,
        "seat 1 does not own C117"
    );

    // 3. Another seat's adjacent worker never triggers C117 for the owner.
    let mut foreign =
        game_with_c117_and_rounds(|order| order.first() == Some(&RoundCard::SheepMarket));
    play_c117(&mut foreign, "seat 0 plays C117");
    place(
        &mut foreign,
        1,
        Space::MeetingPlace,
        "seat 1 takes start player",
    );
    place(&mut foreign, 0, Space::Fishing, "seat 0 Fishing");
    place(&mut foreign, 1, Space::ReedBank, "seat 1 ReedBank");
    assert_eq!(foreign.public.round, 2);
    place(&mut foreign, 1, Space::ClayPit, "seat 1 ClayPit");
    place(
        &mut foreign,
        0,
        Space::ReedBank,
        "seat 0 ReedBank next to seat 1 ClayPit",
    );
    assert_eq!(
        foreign.public.players[0].supply.wood, 0,
        "seat 1's ClayPit worker must not satisfy seat 0's C117"
    );

    // 4. Same-space occupancy never triggers C117 in the after-worker dispatcher.
    let mut game = foreign.clone();
    let mut used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    used_by_player[0].insert(Space::DayLaborer);
    let wood_before = game.public.players[0].supply.wood;
    let previous = game.public.players[0].clone();
    let mut event_budget = 64u32;
    let mut space_extra_goods = BTreeMap::new();
    let mut pending = None;
    let res = crate::card_events::dispatch_after_worker_with_board_spaces_and_accumulations_from(
        game.card_set.card_set(),
        0,
        Space::DayLaborer,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.card_accumulations,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        game.public.start_player,
        &game.public.used,
        &used_by_player,
        Some(&game.public.round_placement_history),
        game.config.players,
        game.config.additional_action_space_enabled,
        &mut game.public.accumulations,
        &mut game.public.animal_accumulations,
        &mut space_extra_goods,
        &mut event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut pending,
        false,
        &mut game.public.well_food_schedule,
        Some(previous),
        None,
        None,
        2,
        false,
        false,
        game.public.revealed.clone(),
        &mut game.public.card_stacks,
        None,
    );
    assert_eq!(res, Ok(Transition::Completed));
    assert_eq!(
        game.public.players[0].supply.wood, wood_before,
        "same-space occupancy must not trigger C117"
    );
}

#[test]
fn c117_multiple_adjacent_own_workers_grant_only_one_wood() {
    let mut game = game_with_c117_and_rounds(|order| {
        order.first() == Some(&RoundCard::SheepMarket)
            && order.get(4) == Some(&RoundCard::FamilyGrowthWithRoom)
    });

    // R1: gather wood + reed (non-adjacent spaces).
    place(&mut game, 0, Space::Forest, "R1 s0 Forest");
    place(&mut game, 1, Space::Fishing, "R1 s1 Fishing");
    place(&mut game, 0, Space::ReedBank, "R1 s0 ReedBank");
    place(&mut game, 1, Space::ClayPit, "R1 s1 ClayPit");

    // R2: play C117 at Lessons, gather 3 more wood at non-adjacent Forest.
    assert_eq!(game.public.round, 2);
    play_c117(&mut game, "R2 s0 plays C117");
    place(&mut game, 1, Space::Fishing, "R2 s1 Fishing");
    place(&mut game, 0, Space::Forest, "R2 s0 Forest");
    place(&mut game, 1, Space::ClayPit, "R2 s1 ClayPit");

    // R3: gather reed (2 accumulated), build 1 room at cell 1 (costs 5 wood + 2 reed).
    assert_eq!(game.public.round, 3);
    place(&mut game, 0, Space::ReedBank, "R3 s0 ReedBank");
    place(&mut game, 1, Space::Fishing, "R3 s1 Fishing");
    place_detail(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
        "R3 s0 builds room at cell 1",
    );
    place(&mut game, 1, Space::ClayPit, "R3 s1 ClayPit");

    // R4: take DayLaborer then diagonal GrainSeeds (no C117 bonus), pass Harvest 1.
    assert_eq!(game.public.round, 4);
    place(&mut game, 0, Space::DayLaborer, "R4 s0 DayLaborer");
    place(&mut game, 1, Space::Fishing, "R4 s1 Fishing");
    let wood_r4 = game.public.players[0].supply.wood;
    place(&mut game, 0, Space::GrainSeeds, "R4 s0 GrainSeeds diagonal");
    assert_eq!(game.public.players[0].supply.wood, wood_r4);
    place(&mut game, 1, Space::ClayPit, "R4 s1 ClayPit");

    // R5: grow family to 3 workers using the newly revealed R5 card.
    assert_eq!(game.public.round, 5);
    place(
        &mut game,
        0,
        Space::FamilyGrowthWithRoom,
        "R5 s0 FamilyGrowthWithRoom",
    );
    place(&mut game, 1, Space::Fishing, "R5 s1 Fishing");
    place(&mut game, 0, Space::DayLaborer, "R5 s0 DayLaborer");
    place(&mut game, 1, Space::ClayPit, "R5 s1 ClayPit");
    assert_eq!(game.public.players[0].family, 3);

    // R6: MeetingPlace (1,1) and Forest (2,2) are diagonal to each other, then
    // DayLaborer (2,1) is orthogonally adjacent to BOTH — must grant only +1 wood.
    assert_eq!(game.public.round, 6);
    place(&mut game, 0, Space::MeetingPlace, "R6 s0 MeetingPlace");
    place(&mut game, 1, Space::Fishing, "R6 s1 Fishing");
    let before_forest = game.public.players[0].supply.wood;
    let forest_acc = game.public.accumulations[&Space::Forest];
    place(
        &mut game,
        0,
        Space::Forest,
        "R6 s0 Forest diagonal to MeetingPlace",
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        before_forest + forest_acc,
        "Forest (2,2) is diagonal to MeetingPlace (1,1)"
    );
    place(&mut game, 1, Space::ClayPit, "R6 s1 ClayPit");

    let before_double = game.public.players[0].supply.wood;
    place(
        &mut game,
        0,
        Space::DayLaborer,
        "R6 s0 DayLaborer adjacent to MeetingPlace and Forest",
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        before_double + 1,
        "two adjacent own workers must still grant only 1 wood"
    );
    assert_save_replay_exact(&game, "after multi-adjacent cap");
}
