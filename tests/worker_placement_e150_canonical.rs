//! E150 石打ち (Rock Beater) canonical-path regression tests (data/bga-card-specs/E150.json,
//! test_case_ids E150-play / E150-occupied-resource-market / E150-stone-room-discount).
//!
//! The scenario games deal E150 to seat 0 through the canonical explicit-hands
//! constructor, so every action below goes through the canonical `Game::apply`
//! work-phase path on pure engine play (no injected fixtures, no test-only
//! hooks) and the save -> load -> re-save replay is exact. Every seat places
//! exactly two persons per round (`work_quota == family == 2`); the round
//! boundary fires inside the apply that fills the last slot. The room-cost
//! test follows the established `t_e1000f0d` convention: direct state setup
//! for the materials/house, real applies for every build, and no replay assert
//! (a replay of the log cannot reproduce directly-set state).

use agricola_re_ai::cards::{card_set_for_game, verified_band_e_cards, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space, Tile};
use agricola_re_ai::worker_placement_ops::E150_STONE_ROOM_DISCOUNT;

fn card_set_with_e150(players: usize) -> CardSet {
    let target_ids = ["E150"];
    let mut defs = card_set_for_game(players, true).definitions;
    let existing: std::collections::HashSet<String> = defs.iter().map(|c| c.id.clone()).collect();
    defs.extend(
        verified_band_e_cards()
            .into_iter()
            .filter(|c| target_ids.contains(&c.id.as_str()) && !existing.contains(&c.id)),
    );
    CardSet { definitions: defs }
}

/// A real four-player game with E150 in seat 0's dealt hand. `start_seat`
/// chooses who begins; every seat holds two family members (quota 2), so the
/// seat's two turns per round below follow from it.
fn e150_game(seed: u64, start_seat: usize) -> Game {
    let players = 4;
    let cards = card_set_with_e150(players);
    let mut hands = vec![vec![]; players];
    hands[0].push("E150".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E150");
        for (player, hand) in hands.iter_mut().enumerate() {
            let reserved = usize::from(player == 0 && kind == CardKind::Occupation);
            hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        cards,
        hands,
        start_seat,
    )
    .unwrap()
}

/// Spaces the scenarios never claim; a filler turn consumes the first one
/// that is still unused and legal for the current active player.
const FILLERS: [Space; 9] = [
    Space::Forest,
    Space::ClayPit,
    Space::Fishing,
    Space::DayLaborer,
    Space::GrainSeeds,
    Space::Copse,
    Space::Grove,
    Space::Hollow,
    Space::TravelingPlayers,
];

fn place_filler(g: &mut Game) {
    for space in FILLERS {
        if g.public.used.contains(&space) {
            continue;
        }
        let action = Action {
            space,
            detail: Detail::None,
        };
        if g.validate_action(&action).is_ok() {
            g.apply(action).unwrap();
            return;
        }
    }
    panic!("no unused filler space for the active player");
}

/// Drive pure engine play until `seat` is active, then take the space there.
fn seat_takes(g: &mut Game, seat: usize, space: Space, detail: Detail) {
    let mut guard = 0;
    while g.public.active_player != seat {
        assert!(guard < 24, "the turn never reached seat {seat}");
        guard += 1;
        place_filler(g);
    }
    let action = Action { space, detail };
    if let Err(reason) = g.validate_action(&action) {
        let p = &g.public.players[seat];
        panic!(
            "seat {seat} cannot take {space:?}: {reason} (round {}, active {}, \
             placed {:?}, quota {:?}, supply {:?})",
            g.public.round,
            g.public.active_player,
            g.public.workers_placed,
            g.public.work_quota,
            p.supply,
        );
    }
    g.apply(action).unwrap();
}

/// Empty, stable-free farm cells adjacent to an existing room, in ascending
/// cell order — the same sites the engine's build validator accepts.
fn free_building_sites(g: &Game, player: usize) -> Vec<usize> {
    let farm = &g.public.players[player].farm;
    (0..15)
        .filter(|&i| {
            if !matches!(farm[i].tile, Tile::Empty) || farm[i].stable {
                return false;
            }
            let (row, col) = (i / 5, i % 5);
            [
                (row < 2).then_some(i + 5),
                (row > 0).then_some(i - 5),
                (col < 4).then_some(i + 1),
                (col > 0).then_some(i - 1),
            ]
            .into_iter()
            .flatten()
            .any(|j| matches!(farm[j].tile, Tile::Room))
        })
        .collect()
}

/// E150-play / E150-occupied-resource-market: in a real four-player game
/// another seat actually places on the Resource Market first, then the owner's
/// legal choice appears and settles through the canonical work-phase path.
/// Everything stays on pure engine play, and the owner's entry deliberately
/// leaves one seat short of quota, so the round (and its `used` record) is
/// still live when the state round-trips.
#[test]
fn e150_owner_uses_occupied_resource_market_in_four_player_game() {
    // Seat 2 starts, so seat 0's second turn (turn 7) is not the round's last
    // placement and the round does not end inside the owner's entry.
    let mut g = e150_game(1501, 2);

    // Turn 1: seat 2 occupies the Reed Bank — a stone-less space. E150 must
    // never open it, and its occupant is a real opponent person.
    seat_takes(&mut g, 2, Space::ReedBank, Detail::None);
    seat_takes(&mut g, 3, Space::Forest, Detail::None);

    // Turn 3: the owner plays E150 through the canonical Lessons path.
    seat_takes(
        &mut g,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E150".to_owned(),
        },
    );
    assert!(g.public.players[0].played_cards.contains(&"E150".to_owned()));
    assert_eq!(g.public.players[0].stone_room_cost_discount, 2);
    assert_eq!(E150_STONE_ROOM_DISCOUNT, 2);

    // Turn 4: seat 1 takes the Resource Market; the 4-player income for the
    // placing seat is 1 reed + 1 stone + 1 food.
    let (reed1, stone1, food1) = {
        let p = &g.public.players[1];
        (p.supply.reed, p.supply.stone, p.supply.food)
    };
    seat_takes(&mut g, 1, Space::ResourceMarket, Detail::None);
    {
        let p = &g.public.players[1];
        assert_eq!(p.supply.reed, reed1 + 1);
        assert_eq!(p.supply.stone, stone1 + 1);
        assert_eq!(p.supply.food, food1 + 1);
    }

    seat_takes(&mut g, 2, Space::Fishing, Detail::None);
    seat_takes(&mut g, 3, Space::DayLaborer, Detail::None);

    // Turn 7: the owner's decision point — the market is occupied by seat 1,
    // the stone-less Reed Bank by seat 1 as well, and round 1 has no
    // stone-only space at all (the quarry round cards stay unrevealed; the
    // stone-only exclusion itself is pinned by the worker_placement_ops unit
    // matrix). The owner's legal choice must be exactly the market.
    assert!(g.legal_spaces().contains(&Space::ResourceMarket));
    assert!(!g.legal_spaces().contains(&Space::ReedBank));
    assert!(!g.legal_spaces().contains(&Space::WesternQuarry));
    let (reed0, stone0, food0) = {
        let p = &g.public.players[0];
        (p.supply.reed, p.supply.stone, p.supply.food)
    };
    let placed0 = g.public.workers_placed[0];
    let placed1 = g.public.workers_placed[1];
    assert_eq!(placed0, 1, "the owner has placed only the Lessons person");
    seat_takes(&mut g, 0, Space::ResourceMarket, Detail::None);
    {
        let p = &g.public.players[0];
        assert_eq!(p.supply.reed, reed0 + 1);
        assert_eq!(p.supply.stone, stone0 + 1);
        assert_eq!(p.supply.food, food0 + 1);
    }
    assert!(g.public.used.contains(&Space::ResourceMarket));
    assert_eq!(g.public.workers_placed[0], placed0 + 1);
    assert_eq!(
        g.public.workers_placed[1], placed1,
        "the opponent keeps their worker"
    );
    let occupants = g.public.space_occupancy_ledger.occupants_of(Space::ResourceMarket);
    assert!(occupants.iter().any(|tok| tok.player == 1));
    assert!(occupants.iter().any(|tok| tok.player == 0));

    // The next seat in turn order holds no E150 and is shut out; seat 1 still
    // holds an unplaced person, so the round is live and `used` intact.
    assert_eq!(g.public.active_player, 1);
    assert!(!g.legal_spaces().contains(&Space::ResourceMarket));

    // The pure-play state round-trips through save -> load -> re-save exactly.
    let json = g.save_json().unwrap();
    let restored = Game::load_json(&json).unwrap();
    assert_eq!(restored.save_json().unwrap(), json);
    assert_eq!(restored.public.workers_placed[0], placed0 + 1);
    assert!(restored.public.players[0].played_cards.contains(&"E150".to_owned()));
}

/// The occupation ignore never reopens a space the OWNER occupies themselves,
/// and the engine rejects a second entry. Pure engine play across the round
/// boundary: the owner occupies the market with their round-2 first person and
/// probes with their second, while the round stays live.
#[test]
fn e150_self_occupied_resource_market_stays_closed() {
    let mut g = e150_game(1502, 2);
    // Round 1: the owner plays E150; the other seats spend their quotas so the
    // round boundary fires and round 2 begins with a fresh board.
    seat_takes(&mut g, 2, Space::Forest, Detail::None);
    seat_takes(&mut g, 3, Space::ClayPit, Detail::None);
    seat_takes(
        &mut g,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E150".to_owned(),
        },
    );
    assert_eq!(g.public.players[0].stone_room_cost_discount, 2);
    seat_takes(&mut g, 1, Space::DayLaborer, Detail::None);
    seat_takes(&mut g, 2, Space::Fishing, Detail::None);
    seat_takes(&mut g, 3, Space::GrainSeeds, Detail::None);
    seat_takes(&mut g, 0, Space::Copse, Detail::None);
    seat_takes(&mut g, 1, Space::Grove, Detail::None);
    assert_eq!(g.public.round, 2, "the round boundary fired inside turn 8");

    // Round 2: the owner occupies the Resource Market with their own person.
    seat_takes(&mut g, 2, Space::Hollow, Detail::None);
    seat_takes(&mut g, 3, Space::TravelingPlayers, Detail::None);
    seat_takes(&mut g, 0, Space::ResourceMarket, Detail::None);
    assert!(g.public.used.contains(&Space::ResourceMarket));

    // The remaining seats spend their first placements so the turn returns to
    // the owner, who still holds one unplaced person: the closed probe below
    // is about the self-occupation rule, not about running out of workers.
    seat_takes(&mut g, 1, Space::Forest, Detail::None);
    seat_takes(&mut g, 2, Space::ClayPit, Detail::None);
    seat_takes(&mut g, 3, Space::Fishing, Detail::None);
    assert_eq!(g.public.active_player, 0);
    assert!(!g.legal_spaces().contains(&Space::ResourceMarket));
    let rejected = g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    });
    assert!(rejected.is_err(), "the owner cannot reuse their own space");

    // The pure-play state round-trips through save -> load -> re-save exactly.
    let json = g.save_json().unwrap();
    let restored = Game::load_json(&json).unwrap();
    assert_eq!(restored.save_json().unwrap(), json);
    assert!(restored.public.used.contains(&Space::ResourceMarket));
    assert!(restored.public.players[0].played_cards.contains(&"E150".to_owned()));
}

/// E150-stone-room-discount: one room and multiple stone rooms each cost 2
/// stone less with reed unchanged; wood rooms are untouched; unaffordable
/// builds are rejected. Direct state setup for materials/house per the
/// established t_e1000f0d convention (no replay assert).
#[test]
fn e150_stone_room_discount_scales_per_room_and_keeps_other_materials() {
    let mut g = e150_game(1503, 0);
    // Round 1, turn 1: the owner plays E150 through the canonical Lessons path.
    seat_takes(
        &mut g,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E150".to_owned(),
        },
    );
    assert!(g.public.players[0].played_cards.contains(&"E150".to_owned()));
    assert_eq!(g.public.players[0].stone_room_cost_discount, 2);
    assert_eq!(E150_STONE_ROOM_DISCOUNT, 2);

    // Round 1, turn 5: the wood room stays at the printed cost — the stone
    // discount must not leak into wooden houses.
    let sites = free_building_sites(&g, 0);
    assert!(sites.len() >= 3, "the starting house borders three free cells");
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.reed = 2;
    seat_takes(
        &mut g,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![sites[0]],
            stables: vec![],
        },
    );
    assert_eq!(g.public.players[0].rooms(), 3);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // The opponents spend their quotas; the round boundary fires inside the
    // last placement and round 2 begins with a fresh board.
    seat_takes(&mut g, 1, Space::Forest, Detail::None);
    seat_takes(&mut g, 2, Space::ClayPit, Detail::None);
    seat_takes(&mut g, 3, Space::Fishing, Detail::None);
    seat_takes(&mut g, 1, Space::DayLaborer, Detail::None);
    seat_takes(&mut g, 2, Space::GrainSeeds, Detail::None);
    seat_takes(&mut g, 3, Space::Copse, Detail::None);
    assert_eq!(g.public.round, 2, "the round boundary fired inside turn 8");

    // Round 2, turn 1: two stone rooms in one action — 2 rooms x (5 - 2)
    // stone, 2 reed each — through the same canonical apply path.
    g.public.players[0].house = House::Stone;
    g.public.players[0].supply.stone = 6;
    g.public.players[0].supply.reed = 4;
    seat_takes(
        &mut g,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![sites[1], sites[2]],
            stables: vec![],
        },
    );
    assert_eq!(g.public.players[0].rooms(), 5);
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // Round 2, turn 5: insufficient stone is rejected — one room needs 3
    // stone with E150.
    g.public.players[0].supply.stone = 2;
    g.public.players[0].supply.reed = 2;
    let third = free_building_sites(&g, 0)[0];
    seat_takes_failing_build(&mut g, third);

    // The rejected attempt left the farm and supply untouched.
    assert_eq!(g.public.players[0].rooms(), 5);
    assert_eq!(g.public.players[0].supply.stone, 2);
}

/// Drive the turn to `seat 0` and assert that the unaffordable room build is
/// rejected by the canonical path without mutating the game.
fn seat_takes_failing_build(g: &mut Game, site: usize) {
    let mut guard = 0;
    while g.public.active_player != 0 {
        assert!(guard < 24, "the turn never reached seat 0");
        guard += 1;
        place_filler(g);
    }
    let action = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![site],
            stables: vec![],
        },
    };
    let rejected = g.apply(action);
    assert!(rejected.is_err(), "2 stone cannot pay the discounted 3 stone");
}
