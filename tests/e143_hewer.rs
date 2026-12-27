//! E143 Hewer - Issue #3736 production-path scenarios.
//! Ledger card_text: from round 3 onward, at the end of the work phase,
//! if every clay accumulation space on the board is unoccupied, gain
//! 1 stone and 1 food. These tests drive the real production path
//! (Game::apply -> placement -> next_worker_or_round ->
//! dispatch_work_phase_end), so the round gate and the clay-space
//! emptiness gate are exercised end to end, plus a dispatcher-level
//! pin for the same gates.
//! Spec authority: data/bga-card-specs/E143.json (BGA wiki card page
//! and Unofficial Compendium v4.1 recorded there; third-party sources,
//! NOT official Lookout text). Covered spec case id: E143-play; the
//! remaining cases pin the round/occupancy gates the printed text
//! states.

use agricola_re_ai::card_events::dispatch_work_phase_end;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, Tile};
use std::collections::{BTreeMap, BTreeSet};

/// Move E143 into owner's played area, keeping the one-zone-per-card
/// invariant the committed apply path validates.
fn move_card_to_played_area(game: &mut Game, owner: usize) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == "E143") {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == "E143") {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "E143 must exist in the card state");
    game.public.players[owner].played_cards.push("E143".to_string());
}

fn game_with_card(owner: usize) -> Game {
    let mut game = Game::with_cards(
        Config { players: 2, seed: 3736, additional_action_space_enabled: false },
        card_set_for_game(2, true),
    )
    .expect("E143 scenario game setup");
    move_card_to_played_area(&mut game, owner);
    game
}

fn place(game: &mut Game, space: Space) {
    let detail = if space == Space::Farmland {
        // The current player plows the first empty farm cell (adjacency
        // holds because earlier fields are neighbouring cells 2, 3, ...).
        let cell = game.public.players[game.public.active_player]
            .farm
            .iter()
            .position(|c| matches!(c.tile, Tile::Empty) && !c.stable)
            .expect("the farm always has another empty cell");
        Detail::Plow { cell }
    } else {
        Detail::None
    };
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("placement {:?}: {}", space, error));
}

/// Placements left in the current round's work quota.
fn placements_left(game: &Game) -> u32 {
    let placed: u32 = game.public.workers_placed.iter().copied().map(u32::from).sum();
    let quota: u32 = game.public.work_quota.iter().copied().map(u32::from).sum();
    quota - placed
}

/// Fill the rest of the current round's quota, asserting the round ends.
fn fill_quota(game: &mut Game, mut spaces: Vec<Space>) {
    let round = game.public.round;
    while placements_left(game) > 0 && game.public.round == round {
        let space = spaces.pop().expect("enough distinct spaces for the quota");
        place(game, space);
    }
    assert_eq!(game.public.round, round + 1, "the round must advance");
}

/// Neutral rotation that never touches ClayPit and never grants stone
/// or food, so round 1-2 ends below the printed round-3 gate with
/// every clay space unoccupied and stone/food deltas isolate E143.
fn neutral_rotation() -> Vec<Space> {
    vec![Space::Forest, Space::ReedBank, Space::Farmland, Space::GrainSeeds]
}

/// Advance to the start of round 3, asserting E143 never pays in rounds
/// 1-2 even though ClayPit stayed unoccupied the whole time.
fn advance_to_round_3(game: &mut Game) {
    for _ in 0..2 {
        let stone_before = game.public.players[0].supply.stone;
        let food_before = game.public.players[0].supply.food;
        let finished_round = game.public.round;
        fill_quota(game, neutral_rotation());
        assert_eq!(game.public.players[0].supply.stone, stone_before,
            "E143 must not pay stone in round {}", finished_round);
        assert_eq!(game.public.players[0].supply.food, food_before,
            "E143 must not pay food in round {}", finished_round);
    }
    assert_eq!(game.public.round, 3);
}

/// Round 3+, every clay accumulation space (ClayPit alone at 2 players)
/// unoccupied at the work-phase end -> +1 stone and +1 food for the
/// owner only.
#[test]
fn e143_pays_stone_and_food_from_round_3_when_clay_spaces_empty() {
    let mut game = game_with_card(0);
    advance_to_round_3(&mut game);
    let stone_before = game.public.players[0].supply.stone;
    let food_before = game.public.players[0].supply.food;
    let other_stone = game.public.players[1].supply.stone;
    let other_food = game.public.players[1].supply.food;
    fill_quota(&mut game, neutral_rotation());
    assert_eq!(game.public.players[0].supply.stone, stone_before + 1,
        "round 3+ with ClayPit unoccupied pays 1 stone");
    assert_eq!(game.public.players[0].supply.food, food_before + 1,
        "round 3+ with ClayPit unoccupied pays 1 food");
    assert_eq!(game.public.players[1].supply.stone, other_stone);
    assert_eq!(game.public.players[1].supply.food, other_food);
    assert!(game.pending.is_none(), "unconditional gains never pause");
    game.validate().expect("invariants survive the E143 gain");
}

/// Round 3+ but ClayPit occupied this round -> no gain at all.
#[test]
fn e143_does_not_pay_when_a_clay_space_is_occupied() {
    let mut game = game_with_card(0);
    advance_to_round_3(&mut game);
    let stone_before = game.public.players[0].supply.stone;
    let food_before = game.public.players[0].supply.food;
    fill_quota(&mut game, vec![Space::ClayPit, Space::Forest, Space::Farmland, Space::GrainSeeds]);
    assert_eq!(game.public.players[0].supply.stone, stone_before,
        "ClayPit occupied must not pay the stone");
    assert_eq!(game.public.players[0].supply.food, food_before,
        "ClayPit occupied must not pay the food");
    game.validate().expect("invariants survive the blocked round");
}

/// Dispatcher-level pin: round 2 never pays, round 3 with an empty used
/// set pays both goods, and a used ClayPit blocks them.
#[test]
fn dispatch_work_phase_end_applies_e143_round_and_occupancy_gates() {
    let set = card_set_for_game(2, true);
    let base_players = vec![
        { let mut p = agricola_re_ai::model::Player::new(0, 0); p.played_cards.push("E143".to_owned()); p },
        agricola_re_ai::model::Player::new(1, 0),
    ];
    let run = |round: u8, used: &BTreeSet<Space>| {
        let mut players = base_players.clone();
        let mut cards = agricola_re_ai::cards::CardState { discarded: Default::default(), hands: vec![vec![], vec![]], undealt: vec![] };
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        dispatch_work_phase_end(&set, &mut cards, &mut players, &mut market, &mut well, round, used, &mut budget, &mut uses, &mut uses_game, &limits, &mut pending).expect("work-phase-end dispatch");
        assert!(pending.is_none());
        (players[0].supply.stone, players[0].supply.food)
    };
    assert_eq!(run(2, &BTreeSet::new()), (0, 0), "round 2 is below the gate");
    assert_eq!(run(3, &BTreeSet::new()), (1, 1), "round 3 empty pays stone 1 + food 1");
    let mut occupied = BTreeSet::new();
    occupied.insert(Space::ClayPit);
    assert_eq!(run(3, &occupied), (0, 0), "an occupied ClayPit blocks the gain");
}
