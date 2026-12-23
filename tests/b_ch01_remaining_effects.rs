//! Tests for the B-band ch01 remaining effects (B054 after_sow / B117
//! after_work_phase / B151 passive / B160 end_of_work_phase). The
//! on-play tests in `tests/ch02_b_onplay_gain.rs` use the same complete
//! definitions as the registry and these production-path tests.
//!
//! Spec authorities: data/bga-card-specs/{B054,B117,B151,B160}.json and
//! data/bga-card-tests/{B054,B117,B151,B160}.json (third-party BGA wiki card
//! pages recorded in each spec; NOT official Lookout text). The covered spec
//! case ids are B054-sow, B054-zero-stables, B117-work-phase,
//! B117-not-triggered, B151-passive, B151-not-triggered and B160-not-triggered.
//!
//! Engine-path tests drive the real production paths (`Game::apply` →
//! `execute_work` → the sow sites / `next_worker_or_round` dispatch sites),
//! so the new EventKind wiring (`AfterSow`, `WorkPhaseEnd`) is exercised end
//! to end, including the incremental validators.

use agricola_re_ai::card_events::{dispatch_after_sow, dispatch_work_phase_end};
use agricola_re_ai::cards::{card_set_for_game, update_card_points_on_play, CardSet};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, House, RoundCard, Space, Tile};
use std::collections::{BTreeMap, BTreeSet};

/// A real card instance move into `player`'s played area (hand or `undealt` →
/// played), keeping the one-zone-per-card invariant the committed apply path
/// validates (ch03 test pattern).
fn move_card_to_played_area(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

/// Build a game from the experimental pool (contains all four cards at the
/// right player counts) and make sure `owner` owns `card_id`.
fn game_with_card(players: usize, seed: u64, owner: usize, card_id: &str) -> Game {
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(players, true),
    )
    .expect("experimental-pool game setup");
    move_card_to_played_area(&mut game, owner, card_id);
    game
}

/// Apply one worker placement for the CURRENT active player; errors must be
/// explicit test failures.
fn place(game: &mut Game, space: Space, detail: Detail) {
    let actor = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("placement {space:?} by {actor}: {error}"));
}

/// Worker placements that never touch wood, clay, stone or grain, so the
/// B117/B160 condition supplies stay under test control. All four spaces are
/// BASE spaces, so the list never depends on the revealed round card.
fn neutral_spaces(players: usize) -> Vec<Space> {
    match players {
        2 => vec![
            Space::Fishing,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Farmland,
        ],
        // 4 players × 2 workers = 8 placements: Forest/ClayPit/ReedBank are
        // deliberately excluded from the "neutral" list by the callers that
        // need them for the B160 condition.
        _ => vec![
            Space::Fishing,
            Space::DayLaborer,
            Space::Farmland,
            Space::TravelingPlayers,
            Space::Copse,
            Space::Grove,
            Space::ResourceMarket,
            Space::Hollow,
        ],
    }
}

/// How many of this round's worker placements are still outstanding.
fn placements_left(game: &Game) -> u32 {
    let placed: u32 = game
        .public
        .workers_placed
        .iter()
        .copied()
        .map(u32::from)
        .sum();
    let quota: u32 = game.public.work_quota.iter().copied().map(u32::from).sum();
    quota - placed
}

/// Fill the round's work quota with the given space rotation. Spaces are used
/// once per round, so the caller supplies distinct spaces until the quota is
/// met (the last call lands on `next_worker_or_round`'s round transition).
fn fill_quota(game: &mut Game, mut spaces: Vec<Space>) {
    let round = game.public.round;
    while placements_left(game) > 0 && game.public.round == round {
        let space = spaces
            .pop()
            .expect("enough distinct spaces for the round quota");
        place(game, space, detail_for(space));
    }
    assert_eq!(
        game.public.round,
        round + 1,
        "the last placement must end the work phase"
    );
}

/// The detail a plain worker placement on `space` needs, so rotating spaces
/// never trips a detail-level rejection.
fn detail_for(space: Space) -> Detail {
    if space == Space::Farmland {
        // Farmland needs a plow detail; cell 2 is an empty farmyard cell
        // in the initial farm (cells 0/5 are rooms).
        Detail::Plow { cell: 2 }
    } else {
        Detail::None
    }
}

/// Reveal `card` in the current round without breaking the revealed/deck
/// partition (the `RoundCard::ALL` multiset stays intact): the round's first
/// revealed card is swapped for `card`, which must still sit in the hidden
/// deck. The stage consistency of the swap is deliberately NOT enforced —
/// round cards only decide which action spaces the pool holds.
fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if game.public.revealed.contains(&card) {
        return;
    }
    let at = game
        .hidden_round_deck
        .iter()
        .position(|&hidden| hidden == card)
        .unwrap_or_else(|| panic!("{card:?} must still be in the hidden round deck"));
    let old = game.public.revealed[0];
    game.public.revealed[0] = card;
    game.hidden_round_deck[at] = old;
}

/// Round 1 with the GrainUtilization space revealed, so a Sow action is
/// available on the very first placement.
fn reveal_grain_utilization(game: &mut Game) {
    assert_eq!(game.public.round, 1, "test helper targets round 1");
    reveal_round_card(game, RoundCard::GrainUtilization);
}

/// Pin the round-1 turn rotation to `first` (the drawn start player is only
/// the announcement of who places first; re-announcing it here keeps the
/// placement scripts readable). The engine validates the rest of the state.
fn owner_places_first(game: &mut Game, first: usize) {
    assert_eq!(
        game.public.round, 1,
        "only the first round's order is pinned"
    );
    game.public.start_player = first;
    game.public.active_player = first;
}

/// B054-sow: three standing stables pay 3 food after one Sow resolves through
/// the real GrainUtilization action.
#[test]
fn b054_sow_grants_one_food_per_stable() {
    let mut game = game_with_card(2, 42, 0, "B054");
    reveal_grain_utilization(&mut game);
    // One plowed empty field + the grain to sow it.
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 1;
    for cell in [2, 3, 4] {
        game.public.players[0].farm[cell].stable = true;
    }
    let food_before = game.public.players[0].supply.food;
    let other_food = game.public.players[1].supply.food;

    place(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );

    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 3,
        "3 stables must pay 3 food after the sow"
    );
    assert_eq!(
        game.public.players[1].supply.food, other_food,
        "players without B054 never gain the per-stable food"
    );
    // The sow itself consumed the grain and planted the field.
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert!(game.pending.is_none(), "after-sow gains never pause");
    game.validate()
        .expect("engine invariants survive the after-sow dispatch");
}

/// B054-zero-stables: no stables on the farm means no food from the sow.
#[test]
fn b054_zero_stables_grants_nothing() {
    let mut game = game_with_card(2, 42, 0, "B054");
    reveal_grain_utilization(&mut game);
    game.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 1;
    let food_before = game.public.players[0].supply.food;

    place(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );

    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "zero stables must grant nothing"
    );
}

/// B054 boundary: an action that only BAKED (GrainUtilization allows sow or
/// bake) never resolved a Sow, so the per-stable trigger must stay silent.
#[test]
fn b054_bake_only_action_never_fires() {
    let mut game = game_with_card(2, 42, 0, "B054");
    reveal_grain_utilization(&mut game);
    for cell in [2, 3, 4] {
        game.public.players[0].farm[cell].stable = true;
    }
    // A fireplace is required for baking; grant one plus the grain.
    game.public.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    game.public.players[0].supply.grain = 2;
    let food_before = game.public.players[0].supply.food;

    place(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![],
            bake: 2,
        },
    );

    // Only the bake conversion (2 grain × rate 2) may touch food.
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 4,
        "bake-only action converts grain but never fires B054"
    );
}

/// B054 boundary: Cultivation's plow half is not a sow; the trigger needs at
/// least one planting. A plow-only Cultivation must stay silent.
#[test]
fn b054_cultivation_plow_only_never_fires() {
    let mut game = game_with_card(2, 42, 0, "B054");
    reveal_round_card(&mut game, RoundCard::Cultivation);
    for cell in [2, 3, 4] {
        game.public.players[0].farm[cell].stable = true;
    }
    let food_before = game.public.players[0].supply.food;
    assert!(
        game.available_spaces().contains(&Space::Cultivation),
        "the revealed round card puts Cultivation on the board"
    );

    // One Cultivation placement that only plows a field: no planting means no
    // Sow, so the per-stable trigger must stay silent.
    place(
        &mut game,
        Space::Cultivation,
        Detail::Cultivate {
            plow: Some(1),
            plantings: vec![],
        },
    );

    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "plow-only Cultivation is not a Sow"
    );
    assert!(game.pending.is_none());
    assert!(
        matches!(game.public.players[0].farm[1].tile, Tile::Field { .. }),
        "the plow half still ploughed the field"
    );
}

/// B054 boundary: the Cultivation space's sow half DOES fire the trigger —
/// the same space accepts a plow+planting detail, and that planting makes it
/// a Sow. A player can only use one action space per worker, so this is a
/// separate game from the plow-only case above.
#[test]
fn b054_cultivation_planting_fires_the_after_sow_gain() {
    let mut game = game_with_card(2, 42, 0, "B054");
    reveal_round_card(&mut game, RoundCard::Cultivation);
    for cell in [2, 3, 4] {
        game.public.players[0].farm[cell].stable = true;
    }
    game.public.players[0].supply.grain = 1;
    let food_before = game.public.players[0].supply.food;

    place(
        &mut game,
        Space::Cultivation,
        Detail::Cultivate {
            plow: Some(1),
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
        },
    );

    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 3,
        "the Cultivation sowing with 3 stables pays 3 food"
    );
    assert_eq!(
        game.public.players[0].supply.grain, 0,
        "the sow consumed the seed"
    );
    assert!(game.pending.is_none());
    game.validate()
        .expect("invariants survive the after-sow dispatch");
}

/// B117-work-phase: at the end of the work phase the owner with strictly more
/// stone than clay gains 1 wood — before the harvest, for the owner only.
#[test]
fn b117_work_phase_end_grants_wood_when_stone_exceeds_clay() {
    let mut game = game_with_card(2, 42, 0, "B117");
    game.public.players[0].supply.stone = 3;
    game.public.players[0].supply.clay = 2;
    let wood_before = game.public.players[0].supply.wood;
    let other_wood = game.public.players[1].supply.wood;

    fill_quota(&mut game, neutral_spaces(2));

    assert_eq!(
        game.public.round, 2,
        "the work phase must have ended and round 2 opened"
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 1,
        "stone 3 > clay 2 must pay 1 wood at the work-phase end"
    );
    assert_eq!(
        game.public.players[1].supply.wood, other_wood,
        "players without B117 never gain the wood"
    );
    game.validate().expect("invariants survive the round end");
}

/// B117-not-triggered: equal counts do not fire (the printed condition is
/// strict: MORE stone than clay).
#[test]
fn b117_equal_counts_do_not_grant() {
    let mut game = game_with_card(2, 42, 0, "B117");
    game.public.players[0].supply.stone = 2;
    game.public.players[0].supply.clay = 2;
    let wood_before = game.public.players[0].supply.wood;

    fill_quota(&mut game, neutral_spaces(2));

    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.wood, wood_before,
        "stone 2 == clay 2 must not fire B117"
    );
}

/// B117 boundary: fewer stone than clay must not fire either.
#[test]
fn b117_fewer_stone_than_clay_does_not_grant() {
    let mut game = game_with_card(2, 42, 0, "B117");
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.clay = 5;
    let wood_before = game.public.players[0].supply.wood;

    fill_quota(&mut game, neutral_spaces(2));

    assert_eq!(game.public.players[0].supply.wood, wood_before);
}

/// B151-passive: while the owner lives in the initial 2-room wooden house,
/// they may place a worker on Forest after another player already used it
/// this round (the base rule alone rejects this).
///
/// Round-1 turn order for 4 players is 0,1,2,3,0,1,2,3 (two workers each),
/// so the owner's second turn comes right after every other player used one
/// worker: the first other player to act occupies Forest, then the owner
/// re-enters it through the passive.
#[test]
fn b151_passive_lets_owner_enter_occupied_space() {
    let mut game = game_with_card(4, 42, 0, "B151");
    owner_places_first(&mut game, 0);
    // The initial farm is a 2-room wooden house: the printed condition holds.
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].rooms(), 2);

    // Round-1 rotation is start, start+1, …, start+3, start, … so the owner
    // (player 0) places Fishing on their first turn and the first other
    // player to act takes Forest. Whoever the drawn start player is, another
    // player occupies Forest before the owner's second turn arrives.
    let mut owner_turns = 0;
    let mut forest_holder = None;
    let mut fillers: Vec<Space> = vec![
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::ReedBank,
        Space::ClayPit,
        Space::Copse,
        Space::Grove,
    ]
    .into_iter()
    .rev()
    .collect();

    while placements_left(&game) > 0 && game.public.round == 1 {
        let actor = game.public.active_player;
        if actor == 0 {
            owner_turns += 1;
            if owner_turns == 1 {
                place(&mut game, Space::Fishing, Detail::None);
                continue;
            }
            // The owner's second worker enters the used Forest.
            let holder = forest_holder.expect("another player used Forest first");
            place(&mut game, Space::Forest, Detail::None);
            assert_eq!(
                game.public.round, 1,
                "the shared entry is an ordinary placement, not the round's last"
            );
            assert_eq!(
                game.public.space_occupants.get(&Space::Forest),
                Some(&2),
                "the B151 owner shares the occupied space"
            );
            assert_eq!(
                game.public.space_occupant_owner.get(&Space::Forest),
                Some(&holder),
                "the first Forest occupant stays the other player"
            );
            assert!(game.pending.is_none(), "a passive rule never pauses");
            continue;
        }
        let space = if forest_holder.is_none() {
            forest_holder = Some(actor);
            Space::Forest
        } else {
            fillers
                .pop()
                .expect("a distinct filler for the other players")
        };
        place(&mut game, space, detail_for(space));
    }

    assert_eq!(owner_turns, 2, "the owner placed both workers");
    assert_eq!(
        game.public.round, 2,
        "the round advanced after the shared entry"
    );
    // Forest's use is asserted inside the loop (before the round transition
    // clears `used`); the shared-entry occupant bookkeeping is the same state.
    game.validate()
        .expect("the shared entry must satisfy every placement invariant");
}

/// B151-not-triggered: the condition is live — a 3-room wooden house (or any
/// non-2-room house) closes the used spaces again and the placement is
/// rejected by the same apply gate.
#[test]
fn b151_three_rooms_close_occupied_spaces_again() {
    let mut game = game_with_card(4, 42, 0, "B151");
    owner_places_first(&mut game, 0);
    // A third room: the printed condition stops holding.
    game.public.players[0].farm[1].tile = Tile::Room;
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].rooms(), 3);

    // Another player occupies Forest first.
    place(&mut game, Space::Fishing, Detail::None); // player 0, worker 1
    place(&mut game, Space::Forest, Detail::None); // player 1 takes Forest
    place(&mut game, Space::DayLaborer, Detail::None); // player 2
    place(&mut game, Space::GrainSeeds, Detail::None); // player 3
    assert_eq!(
        game.public.space_occupants.get(&Space::Forest),
        Some(&1),
        "player 1 holds Forest alone"
    );

    // Player 0's second worker is now refused the used Forest, exactly as the
    // base rule demands — the B151 passive needs the 2-room wooden house.
    let error = game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    });
    assert!(
        error.is_err(),
        "with 3 rooms the occupied Forest must stay closed for B151's owner: {error:?}"
    );
    // The rejected action must not touch the state.
    assert_eq!(
        game.public.space_occupants.get(&Space::Forest),
        Some(&1),
        "the rejected placement leaves Forest to its single occupant"
    );

    // Finish the round elsewhere to keep the game valid.
    fill_quota(
        &mut game,
        vec![Space::ReedBank, Space::ClayPit, Space::Copse, Space::Grove],
    );
    assert_eq!(game.public.round, 2);
    game.validate().expect("state stays valid after rejections");
}

/// B151 boundary: the Meeting Place exception. Even while the 2-room wooden
/// house holds, a used Meeting Place never becomes enterable — the printed
/// rule names it as the single exception.
#[test]
fn b151_never_opens_the_used_meeting_place() {
    let mut game = game_with_card(4, 42, 0, "B151");
    owner_places_first(&mut game, 0);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert_eq!(game.public.players[0].rooms(), 2);

    place(&mut game, Space::Fishing, Detail::None); // player 0, worker 1
    place(&mut game, Space::MeetingPlace, Detail::None); // player 1 uses it
    place(&mut game, Space::DayLaborer, Detail::None); // player 2
    place(&mut game, Space::GrainSeeds, Detail::None); // player 3
    assert!(game.public.used.contains(&Space::MeetingPlace));

    let error = game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::None,
    });
    assert!(
        error.is_err(),
        "the used Meeting Place stays closed even for B151's owner: {error:?}"
    );

    fill_quota(
        &mut game,
        vec![Space::ReedBank, Space::ClayPit, Space::Copse, Space::Grove],
    );
    game.validate().expect("state stays valid after rejections");
}

/// B160-not-triggered: two of the three watched spaces occupied is not
/// enough — no grain at the work-phase end.
#[test]
fn b160_not_triggered_when_one_watched_space_stays_free() {
    let mut game = game_with_card(4, 42, 0, "B160");
    // Forest + ClayPit get used by the rotation below; ReedBank stays free.
    let mut rotation = vec![
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Farmland,
        Space::Copse,
        Space::Grove,
    ];
    rotation.reverse();
    let grain_before = game.public.players[0].supply.grain;

    fill_quota(&mut game, rotation);

    assert_eq!(game.public.round, 2, "the round must advance normally");
    assert_eq!(
        game.public.players[0].supply.grain, grain_before,
        "Forest+ClayPit without ReedField must not pay B160's grain"
    );
    game.validate().expect("invariants survive the round end");
}

/// B160 trigger: Forest, Clay Pit and Reed Field ALL occupied at the work
/// phase end pay the owner 1 grain.
#[test]
fn b160_all_three_watched_spaces_occupied_grants_grain() {
    let mut game = game_with_card(4, 42, 0, "B160");
    // First three placements occupy Forest / ClayPit / ReedBank (by whoever
    // is active); the rest of the quota uses spaces that grant no grain.
    let mut rotation = vec![
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::Farmland,
        Space::Copse,
        Space::Grove,
    ];
    rotation.reverse();
    let grain_before = game.public.players[0].supply.grain;

    fill_quota(&mut game, rotation);

    assert_eq!(
        game.public.players[0].supply.grain,
        grain_before + 1,
        "Forest + Clay Pit + Reed Field all occupied -> 1 grain at the work-phase end"
    );
    game.validate().expect("invariants survive the round end");
}

#[test]
fn b160_closes_b021_before_feeding_and_notifies_godmother_once() {
    use agricola_re_ai::cards::CardKind;
    use Space::*;

    let set = card_set_for_game(4, true);
    let deal = |kind, preferred: &[&str]| -> Vec<String> {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .collect();
        for (i, &id) in preferred.iter().enumerate() {
            let index = ids.iter().position(|c| c == id).unwrap();
            ids.swap(i, index);
        }
        ids
    };
    let occupations = deal(CardKind::Occupation, &["B160", "E113"]);
    let minors = deal(CardKind::MinorImprovement, &["B021"]);
    let hands: Vec<Vec<_>> = (0..4)
        .map(|seat| {
            let i = 7 * seat;
            occupations[i..i + 7]
                .iter()
                .chain(&minors[i..i + 7])
                .cloned()
                .collect()
        })
        .collect();
    let config = Config {
        players: 4,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();

    let count = |g: &Game| {
        g.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B021"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or_default()
    };
    let occupy = |g: &mut Game, spaces: &[Space]| {
        for space in spaces {
            place(g, *space, Detail::None);
        }
    };
    place(
        &mut game,
        Lessons,
        Detail::PlayOccupation {
            card_id: "B160".into(),
        },
    );
    occupy(
        &mut game,
        &[ClayPit, ReedBank, Fishing, Forest, DayLaborer, Copse, Grove],
    );
    assert_eq!(game.public.round, 2);
    place(
        &mut game,
        MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    occupy(
        &mut game,
        &[ClayPit, ReedBank, Fishing, GrainSeeds, Forest, Copse, Grove],
    );
    assert_eq!(
        count(&game),
        2,
        "seed collection and B160 at end of work each count once"
    );

    place(
        &mut game,
        Lessons,
        Detail::PlayOccupation {
            card_id: "E113".into(),
        },
    );
    occupy(
        &mut game,
        &[ClayPit, ReedBank, Fishing, Forest, DayLaborer, Copse, Grove],
    );
    assert_eq!(game.public.round, 4);
    assert_eq!(count(&game), 1);
    assert_eq!(game.public.players[0].family, 2);

    let save = game.save_json().unwrap();
    for pays in [false, true] {
        let mut branch = Game::load_json(&save).unwrap();
        let watched = if pays { ReedBank } else { Hollow };
        occupy(
            &mut branch,
            &[
                Forest,
                ClayPit,
                watched,
                Fishing,
                DayLaborer,
                Copse,
                Grove,
                TravelingPlayers,
            ],
        );
        assert_eq!(branch.public.round, 5);
        assert_eq!(count(&branch), u32::from(!pays));
        assert_eq!(branch.public.players[0].family, 2 + u8::from(pays));
        assert_eq!(
            branch.public.players[0].supply.vegetable,
            u32::from(pays),
            "Godmother's vegetable must survive ordinary feeding and be given exactly once"
        );
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.public);
    }
}

/// B151/B160's MinimumPlayers(4) guard also gates their residual effects: in
/// a projected 2/3-player set the cards (and their residual effects) are
/// gone, so no set can ever dispatch them there.
#[test]
fn b151_and_b160_residual_effects_project_with_the_player_guard() {
    for players in [2usize, 3] {
        let set = card_set_for_game(players, true);
        for id in ["B151", "B160"] {
            assert!(
                set.definition(id).is_none(),
                "{id} must stay out of the projected {players}-player set"
            );
        }
    }
    let set = card_set_for_game(4, true);
    for id in ["B151", "B160"] {
        let card = set
            .definition(id)
            .unwrap_or_else(|| panic!("{id} must be in the 4-player set"));
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                agricola_re_ai::cards::CardEffect::Passive { .. }
            ) || matches!(
                effect,
                agricola_re_ai::cards::CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
            )),
            "{id} must carry its residual effect in the 4-player set"
        );
    }
}

/// Dispatcher-level pin for the EventKind wiring: `dispatch_after_sow` pays
/// per stable and nothing else; a supply B054 shape check pins the variant
/// fields against the spec.
#[test]
fn dispatch_after_sow_pays_exactly_amount_times_stables() {
    let set = card_set_for_game(2, true);
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        undealt: vec![],
    };
    let mut players = vec![
        agricola_re_ai::model::Player::new(0, 0),
        agricola_re_ai::model::Player::new(1, 0),
    ];
    players[0].played_cards.push("B054".to_owned());
    for cell in [2, 3] {
        players[0].farm[cell].stable = true;
    }
    players[0].supply.food = 5;

    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_after_sow(
        &set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
    )
    .expect("after-sow dispatch");

    assert_eq!(players[0].supply.food, 7, "2 stables -> +2 food");
    assert!(pending.is_none(), "unconditional gains never pause");
}

/// Dispatcher-level pin for `dispatch_work_phase_end`: B117 fires on the
/// strict inequality for the owner only, and B160 needs every watched space
/// in the round's used set.
#[test]
fn dispatch_work_phase_end_applies_b117_and_b160_conditions() {
    let set = card_set_for_game(4, true);
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![], vec![], vec![]],
        undealt: vec![],
    };
    let mut players = (0..4)
        .map(|id| agricola_re_ai::model::Player::new(id, 0))
        .collect::<Vec<_>>();
    players[0].played_cards.push("B117".to_owned());
    players[1].played_cards.push("B160".to_owned());
    players[0].supply.stone = 3;
    players[0].supply.clay = 2;

    let mut used = BTreeSet::new();
    used.insert(Space::Forest);
    used.insert(Space::ClayPit);
    used.insert(Space::ReedBank);

    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_work_phase_end(
        &set,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &used,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
    )
    .expect("work-phase-end dispatch");

    assert_eq!(
        players[0].supply.wood, 1,
        "B117: stone 3 > clay 2 -> wood 1"
    );
    assert_eq!(
        players[1].supply.grain, 1,
        "B160: all three watched spaces used -> grain 1"
    );
    assert_eq!(players[2].supply.wood + players[2].supply.grain, 0);
    assert_eq!(players[3].supply.wood + players[3].supply.grain, 0);
    assert!(pending.is_none());
}

/// Definition parity: the registry-backed band definitions carry the residual
/// effects exactly as the spec JSONs describe them.
#[test]
fn band_b_definitions_carry_the_residual_effect_shapes() {
    use agricola_re_ai::cards::verified_band_b_cards;
    use agricola_re_ai::cards::{CardEffect, PassiveRule};
    let set = CardSet {
        definitions: verified_band_b_cards(),
    };

    let b054 = set.definition("B054").expect("B054 in the band set");
    assert!(b054.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterSowGainPerStable {
            good: Good::Food,
            amount: 1,
        }
    )));

    let b117 = set.definition("B117").expect("B117 in the band set");
    assert!(b117.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good: Good::Stone,
            than: Good::Clay,
            gain: Good::Wood,
            amount: 1,
        }
    )));

    let b151 = set.definition("B151").expect("B151 in the band set");
    assert!(b151.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Passive {
            rule: PassiveRule::IgnoreOccupationExceptMeetingPlace,
        }
    )));

    let b160 = set.definition("B160").expect("B160 in the band set");
    assert!(b160.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
            spaces,
            good: Good::Grain,
            amount: 1,
        } if spaces.len() == 3
            && spaces.contains(&Space::Forest)
            && spaces.contains(&Space::ClayPit)
            && spaces.contains(&Space::ReedBank)
    )));
}
