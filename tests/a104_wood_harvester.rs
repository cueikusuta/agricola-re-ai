//! A104 木材収穫者 (Wood Harvester): at each harvest field phase, 1 wood per
//! wood accumulation space (`Space::accumulation()` is `Good::Wood` —
//! Forest/Copse/Grove on the current board) holding exactly 2 wood, and 1
//! food per such space holding 3 or more. The counts come from the public
//! accumulation map threaded read-only into the harvest dispatcher; nothing
//! is consumed.
//!
//! The dispatcher cases pin the count boundaries (exactly-2 vs 3+, 0/1
//! silence) and the non-wood exclusion. The engine case plays A104 through
//! Lessons, reaches the round-4 harvest through `Game::apply` (the
//! production dispatcher path), and pins owner-only grants, non-consumption
//! of the accumulations, and save/load/replay without a double grant.

use agricola_re_ai::card_events::dispatch_harvest_field;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, wood_accumulation_space_counts, CardKind, CardSet,
    CardState,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use std::collections::{BTreeMap, BTreeSet};

fn set_with_a104() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A104")
            .collect(),
    }
}

/// Apply one ordinary logged action through the production engine entry point.
fn apply(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail })
        .expect("the filler placement must stay legal");
}

/// A legal plow cell for the currently active player, taken from the engine's
/// own detail hints so the filler never guesses an adjacency-invalid cell.
fn plow_cell(game: &Game) -> usize {
    game.detail_hints(Space::Farmland)
        .plow_cells
        .first()
        .copied()
        .expect("a legal plow cell must exist for the active player")
}

/// Run the harvest-field dispatcher for player 0 in a harvest round with the
/// given public accumulation map — the same read-only threading the engine
/// uses (`harvest.rs` passes `&self.public.accumulations`).
fn dispatch(
    set: &CardSet,
    played_by: &[usize],
    accumulations: &BTreeMap<Space, u32>,
) -> Vec<Player> {
    let mut cards = CardState::default();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    for &owner in played_by {
        players[owner].played_cards.push("A104".to_string());
    }
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    dispatch_harvest_field(
        set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        4, // harvest round
        &used,
        accumulations,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .expect("dispatch_harvest_field must succeed");
    players
}

/// A104-normal: Forest=2, Copse=2 -> wood+2, food+0 (spec case A104-normal).
#[test]
fn a104_normal_forest2_copse2_gains_two_wood() {
    let set = set_with_a104();
    let accums = BTreeMap::from([(Space::Forest, 2), (Space::Copse, 2)]);
    let players = dispatch(&set, &[0], &accums);
    assert_eq!(
        players[0].supply.wood, 2,
        "each exactly-2 space pays 1 wood"
    );
    assert_eq!(players[0].supply.food, 0, "exactly-2 spaces pay no food");
}

/// A104-boundary: Forest=4 -> wood+0, food+1 (spec case A104-boundary).
#[test]
fn a104_boundary_forest4_gains_food_not_wood() {
    let set = set_with_a104();
    let accums = BTreeMap::from([(Space::Forest, 4)]);
    let players = dispatch(&set, &[0], &accums);
    assert_eq!(players[0].supply.wood, 0, "3+ spaces pay no wood");
    assert_eq!(players[0].supply.food, 1, "one 3+ space pays 1 food");
}

/// wood2/wood3 boundary and the non-wood exclusion: Forest=3 (food), Grove=2
/// (wood), Copse=1 (nothing); clay/reed/food/stone spaces at exactly 2 or 3+
/// never count.
#[test]
fn a104_boundary_wood2_vs_wood3_and_non_wood_spaces_excluded() {
    let set = set_with_a104();
    let accums = BTreeMap::from([
        (Space::Forest, 3),        // wood 3+ -> food
        (Space::Grove, 2),         // wood exactly 2 -> wood
        (Space::Copse, 1),         // wood 0/1 -> nothing
        (Space::ClayPit, 3),       // clay 3+ -> never counts
        (Space::ReedBank, 2),      // reed exactly 2 -> never counts
        (Space::Fishing, 5),       // food 3+ -> never counts
        (Space::Hollow, 4),        // clay 3+ (4p variant) -> never counts
        (Space::WesternQuarry, 2), // stone exactly 2 -> never counts
        (Space::EasternQuarry, 7), // stone 3+ -> never counts
    ]);
    let players = dispatch(&set, &[0], &accums);
    assert_eq!(
        players[0].supply.wood, 1,
        "only the exactly-2 wood space (Grove) pays wood"
    );
    assert_eq!(
        players[0].supply.food, 1,
        "only the 3+ wood space (Forest) pays food"
    );
}

/// A104-not-triggered: wood counts of 0-1 only give nothing (spec case
/// A104-not-triggered), including an empty map.
#[test]
fn a104_not_triggered_wood_0_or_1_gives_nothing() {
    let set = set_with_a104();
    for accums in [
        BTreeMap::from([(Space::Forest, 0), (Space::Copse, 1)]),
        BTreeMap::from([(Space::Grove, 1)]),
        BTreeMap::new(),
    ] {
        let players = dispatch(&set, &[0], &accums);
        assert_eq!(players[0].supply.wood, 0);
        assert_eq!(players[0].supply.food, 0);
    }
}

/// Only the card owner gains; other players are untouched.
#[test]
fn a104_owner_only_gains() {
    let set = set_with_a104();
    let accums = BTreeMap::from([(Space::Grove, 2), (Space::Forest, 3)]);
    let players = dispatch(&set, &[0], &accums);
    assert_eq!(players[0].supply.wood, 1);
    assert_eq!(players[0].supply.food, 1);
    assert_eq!(players[1].supply.wood, 0, "non-owner gains no wood");
    assert_eq!(players[1].supply.food, 0, "non-owner gains no food");
}

/// The count helper itself: exactly-2 vs 3+ over wood spaces only.
#[test]
fn wood_accumulation_space_counts_helper_boundaries() {
    let accums = BTreeMap::from([
        (Space::Forest, 2),
        (Space::Copse, 2),
        (Space::Grove, 3),
        (Space::ClayPit, 2), // non-wood exactly 2
        (Space::Fishing, 3), // non-wood 3+
    ]);
    let (exactly_two, three_or_more) = wood_accumulation_space_counts(&accums);
    assert_eq!(exactly_two, 2);
    assert_eq!(three_or_more, 1);
}

fn hands_with_a104_in_seat0(set: &CardSet, players: usize) -> Vec<Vec<String>> {
    let mut occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "A104")
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert!(occupations.len() + 1 >= 7 * players);
    assert!(minors.len() >= 7 * players);
    occupations.insert(0, "A104".to_string());

    let mut hands = vec![Vec::new(); players];
    let mut occ_cursor = 0;
    let mut minor_cursor = 0;
    for hand in &mut hands {
        hand.extend_from_slice(&occupations[occ_cursor..occ_cursor + 7]);
        occ_cursor += 7;
    }
    for hand in &mut hands {
        hand.extend_from_slice(&minors[minor_cursor..minor_cursor + 7]);
        minor_cursor += 7;
    }
    hands
}

/// One full engine scenario on the production dispatcher path: play A104 in
/// round 1, take Forest in round 1 and (when the board has one) a second wood
/// space in round 2, then reach the round-4 harvest leaving every wood space
/// untouched in round 4. Every placement is an ordinary logged action, so the
/// save and the replay share the exact same public accumulation history.
///
/// A family of 2 places 2 workers per seat per round; every non-special
/// placement rotates through a non-wood filler pool (Farmland plows a fresh
/// cell each time), so round 4 keeps every wood accumulation space untouched.
///
/// Expected A104 counts are computed from the live snapshot right before the
/// last round-4 placement, so one body covers every board:
/// - 2p additional OFF: only Forest exists (9 wood at the field phase -> food).
/// - 2p additional ON: Copse taken in r2 holds exactly 2 wood at r4 -> wood.
/// - 3p: Forest(9) + Grove(4) both pay food.
/// - 4p: Forest(9) + Grove(4) + Copse(4) all pay food.
///
/// Owner-only grants, non-consumption of the accumulations, and
/// save/load/replay without a double grant are pinned on exact deltas.
fn run_engine_round4_harvest(players: usize, additional: bool, seed: u64) {
    let set = card_set_for_game(players, true);
    let hands = hands_with_a104_in_seat0(&set, players);
    let config = Config {
        seed,
        additional_action_space_enabled: additional,
        players,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("valid explicit A104 game");

    // Non-wood filler pool; round 4 needs at most 2*players fillers and the
    // pool always covers that. Farmland carries a placeholder detail — the
    // filler gives it a fresh plow cell each time (cells 2.. are free; the
    // two starting rooms sit at 0/1).
    let mut pool: Vec<(Space, Detail)> = vec![
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::MeetingPlace, Detail::None),
        (Space::Farmland, Detail::None), // detail replaced per use
    ];
    if players == 4 {
        pool.push((Space::TravelingPlayers, Detail::None));
    }
    let mut cursor = 0usize;
    let second_wood = if players >= 3 {
        Some(Space::Grove)
    } else if additional {
        Some(Space::Copse)
    } else {
        None
    };

    for round in 1..=4u8 {
        let mut used_this_round: BTreeSet<Space> = BTreeSet::new();
        for seat in 0..players {
            for slot in 0..2usize {
                let is_final = round == 4 && seat == players - 1 && slot == 1;
                if round == 1 && seat == 0 && slot == 0 {
                    used_this_round.insert(Space::Lessons);
                    apply(
                        &mut game,
                        Space::Lessons,
                        Detail::PlayOccupation {
                            card_id: "A104".to_string(),
                        },
                    );
                    assert!(game.public.players[0]
                        .played_cards
                        .iter()
                        .any(|id| id == "A104"));
                    continue;
                }
                if round == 1 && seat == 1 && slot == 0 {
                    used_this_round.insert(Space::Forest);
                    apply(&mut game, Space::Forest, Detail::None);
                    continue;
                }
                if round == 2 && seat == 1 && slot == 0 {
                    if let Some(wood) = second_wood {
                        used_this_round.insert(wood);
                        apply(&mut game, wood, Detail::None);
                        continue;
                    }
                }
                // Filler: next unused non-wood pool space.
                let (space, _) = loop {
                    let (space, _) = pool[cursor % pool.len()];
                    cursor += 1;
                    if used_this_round.contains(&space) {
                        continue;
                    }
                    break (space, ());
                };
                used_this_round.insert(space);
                if is_final {
                    // Round 4 (harvest round): snapshot before the final
                    // placement, which fires the harvest through the
                    // production dispatcher path.
                    assert_eq!(game.public.round, 4, "round 4 is the first harvest");
                    let accums_before = game.public.accumulations.clone();
                    let (exp_wood, exp_food) = wood_accumulation_space_counts(&accums_before);
                    assert!(
                        exp_food >= 1,
                        "Forest refills 3/round and must hold 3+ wood at the field phase"
                    );
                    if players == 2 && additional {
                        assert_eq!(
                            exp_wood, 1,
                            "Copse taken in r2 must hold exactly 2 wood at r4"
                        );
                    }
                    let wood0 = game.public.players[0].supply.wood;
                    let food0 = game.public.players[0].supply.food;
                    let wood1 = game.public.players[1].supply.wood;
                    let food1 = game.public.players[1].supply.food;
                    if space == Space::Farmland {
                        // The final placement: the harvest fires through the
                        // production dispatcher path right after this action,
                        // so the plow cell comes from the engine's own legal
                        // detail hints for the active player.
                        let cell = plow_cell(&game);
                        apply(&mut game, space, Detail::Plow { cell });
                    } else {
                        let detail = pool
                            .iter()
                            .find(|(s, _)| *s == space)
                            .map(|(_, d)| d.clone())
                            .expect("pool detail");
                        apply(&mut game, space, detail);
                    }

                    // A104 granted the owner exactly the snapshot counts —
                    // once (a double grant would double these deltas) — and
                    // feeding then consumed min(2 per member, available)
                    // food.
                    let p0 = &game.public.players[0];
                    assert_eq!(
                        p0.supply.wood,
                        wood0 + exp_wood,
                        "A104 wood grant must equal the exactly-2 count, granted once"
                    );
                    let owed0 = 2 * (p0.family - p0.newborns) as u32 + p0.newborns as u32;
                    let eaten0 = owed0.min(food0.saturating_add(exp_food));
                    assert_eq!(
                        p0.supply.food,
                        food0 + exp_food - eaten0,
                        "owner food = pre + A104 food - feeding (the grant can feed the family)"
                    );

                    // Seat 1 owns no A104: only feeding changed their food,
                    // wood untouched.
                    let p1 = &game.public.players[1];
                    assert_eq!(
                        p1.supply.wood, wood1,
                        "A104 must not grant wood to non-owners"
                    );
                    let owed1 = 2 * (p1.family - p1.newborns) as u32 + p1.newborns as u32;
                    let eaten1 = owed1.min(food1);
                    assert_eq!(
                        p1.supply.food,
                        food1 - eaten1,
                        "A104 must not grant food to non-owners"
                    );

                    // A104 reads the accumulations without consuming them:
                    // every wood entry the field phase saw survived the
                    // harvest and only grew by the round-5 refill (the field
                    // phase itself refills nothing and A104 removes nothing).
                    for (space, before) in accums_before.iter() {
                        if let Some((Good::Wood, refill)) = space.accumulation() {
                            assert_eq!(
                                game.public.accumulations.get(space).copied(),
                                Some(before + refill),
                                "{space:?} must not be consumed by A104 (pre {before} + refill {refill})"
                            );
                        }
                    }

                    // Save/load and logged-action replay land on the
                    // identical state.
                    let final_hash = game.state_hash();
                    let loaded = Game::load_json(&game.save_json().expect("save")).expect("load");
                    assert_eq!(loaded.state_hash(), final_hash);
                    let replayed = Game::replay_with_setup_and_start_player(
                        loaded.config.clone(),
                        (*loaded.card_set).clone(),
                        loaded.log.initial_hands.clone(),
                        loaded.log.initial_start_player_override,
                        &loaded.log.events,
                    )
                    .expect("logged actions replay");
                    assert_eq!(replayed.state_hash(), final_hash);
                    assert_eq!(replayed.public, loaded.public);
                    assert_eq!(
                        replayed.public.players[0].supply.wood,
                        wood0 + exp_wood,
                        "replay must not double-grant A104"
                    );
                    return;
                }
                if space == Space::Farmland {
                    let cell = plow_cell(&game);
                    apply(&mut game, space, Detail::Plow { cell });
                } else {
                    let detail = pool
                        .iter()
                        .find(|(s, _)| *s == space)
                        .map(|(_, d)| d.clone())
                        .expect("pool detail");
                    apply(&mut game, space, detail);
                }
            }
        }
    }
    panic!("round-4 harvest must complete inside the placement loop");
}

#[test]
fn a104_engine_two_players_additional_off() {
    run_engine_round4_harvest(2, false, 0xC104);
}

#[test]
fn a104_engine_two_players_additional_on() {
    run_engine_round4_harvest(2, true, 0xBEEF01);
}

#[test]
fn a104_engine_three_players_additional_off() {
    run_engine_round4_harvest(3, false, 0xC0FFEE);
}

#[test]
fn a104_engine_four_players_additional_off() {
    run_engine_round4_harvest(4, false, 0xDEADBEEF);
}
