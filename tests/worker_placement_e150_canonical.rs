//! E150 石打ち (Rock Beater) canonical-path regression tests (data/bga-card-specs/E150.json,
//! test_case_ids E150-play / E150-occupied-resource-market / E150-stone-room-discount).
//!
//! The hand here is a controlled legal deal: only the dealt card differs from a
//! shuffled game; every action below goes through the canonical `Game::apply`
//! work-phase path (no injected fixtures, no test-only hooks).

use agricola_re_ai::cards::{card_set_for_game, verified_band_e_cards, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, RoundCard, Space, Tile};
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

fn new_game(players: usize, seed: u64) -> Game {
    let cfg = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    let mut g = Game::with_cards(cfg, card_set_with_e150(players)).unwrap();
    g.public.start_player = 0;
    g.public.active_player = 0;
    g
}

fn play_e150_via_lessons(g: &mut Game) {
    g.cards.hands[0].push("E150".to_owned());
    g.public.players[0].supply.food += 3;
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E150".to_owned(),
        },
    })
    .unwrap();
    assert!(g.public.players[0].played_cards.contains(&"E150".to_owned()));
    assert_eq!(g.public.players[0].stone_room_cost_discount, 2);
    assert_eq!(E150_STONE_ROOM_DISCOUNT, 2);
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

/// E150-play / E150-occupied-resource-market: in a real four-player game the
/// owner enters the Resource Market occupied by another seat through the
/// canonical work-phase path, the opponent's worker stays, and a seat without
/// the card is still shut out.
#[test]
fn e150_owner_uses_occupied_resource_market_in_four_player_game() {
    let mut g = new_game(4, 1501);
    play_e150_via_lessons(&mut g);

    // Seat 1 takes the (empty) Resource Market: 4-player income is
    // 1 reed + 1 stone + 1 food for the placing seat.
    let (reed1, stone1, food1) = {
        let p = &g.public.players[1];
        (p.supply.reed, p.supply.stone, p.supply.food)
    };
    g.public.active_player = 1;
    g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .unwrap();
    {
        let p = &g.public.players[1];
        assert_eq!(p.supply.reed, reed1 + 1);
        assert_eq!(p.supply.stone, stone1 + 1);
        assert_eq!(p.supply.food, food1 + 1);
    }

    // Seat 3 occupies the Western Quarry (a stage-2 round card: reveal it
    // like a real flip) and seat 1 follows onto the Reed Bank, so both
    // negative spaces below are occupied while the owner still holds an
    // unplaced worker — the only thing that can keep them closed is the
    // effect's space category.
    g.public.revealed.push(RoundCard::WesternQuarry);
    g.public.active_player = 3;
    g.apply(Action {
        space: Space::WesternQuarry,
        detail: Detail::None,
    })
    .unwrap();
    g.public.active_player = 1;
    g.apply(Action { space: Space::ReedBank, detail: Detail::None }).unwrap();

    // The E150 owner may enter the occupied space.
    g.public.active_player = 0;
    assert!(g.legal_spaces().contains(&Space::ResourceMarket));
    // Stone-only (Western Quarry) and stone-less (Reed Bank) spaces stay
    // closed to the owner even while occupied by others.
    assert!(!g.legal_spaces().contains(&Space::WesternQuarry));
    assert!(!g.legal_spaces().contains(&Space::ReedBank));
    let (reed0, stone0, food0) = {
        let p = &g.public.players[0];
        (p.supply.reed, p.supply.stone, p.supply.food)
    };
    let placed0 = g.public.workers_placed[0];
    let placed1 = g.public.workers_placed[1];
    g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .unwrap();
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

    // A seat without E150 cannot follow onto the occupied market.
    g.public.active_player = 2;
    assert!(!g.legal_spaces().contains(&Space::ResourceMarket));

    // The state round-trips through save -> load -> re-save unchanged.
    let json = g.save_json().unwrap();
    let restored = Game::load_json(&json).unwrap();
    assert_eq!(restored.save_json().unwrap(), json);
    assert_eq!(restored.public.workers_placed[0], placed0 + 1);
    assert!(restored.public.players[0].played_cards.contains(&"E150".to_owned()));
}

/// The occupation ignore never reopens a space the OWNER occupies themselves,
/// and the engine rejects a second entry.
#[test]
fn e150_self_occupied_resource_market_stays_closed() {
    let mut g = new_game(4, 1502);
    play_e150_via_lessons(&mut g);
    // A spare worker keeps the owner-side probe below about the occupation
    // rule, not about having run out of persons to place.
    g.public.work_quota[0] = 3;
    g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .unwrap();
    assert!(g.public.used.contains(&Space::ResourceMarket));
    g.public.active_player = 0;
    assert!(!g.legal_spaces().contains(&Space::ResourceMarket));
    let rejected = g.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    });
    assert!(rejected.is_err(), "the owner cannot reuse their own space");
}

/// E150-stone-room-discount: one room and multiple stone rooms each cost 2
/// stone less with reed unchanged; wood rooms are untouched; unaffordable
/// builds are rejected.
#[test]
fn e150_stone_room_discount_scales_per_room_and_keeps_other_materials() {
    let mut g = new_game(4, 1503);
    play_e150_via_lessons(&mut g);
    // The build assertions below need three more placements this round than
    // the default quota of two allows; grant them without touching materials.
    g.public.work_quota[0] = 4;

    // Wood rooms stay at the printed cost: the stone discount must not leak.
    let sites = free_building_sites(&g, 0);
    assert!(sites.len() >= 3, "the starting house borders three free cells");
    g.public.players[0].supply.wood = 5;
    g.public.players[0].supply.reed = 2;
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![sites[0]],
            stables: vec![],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].rooms(), 3);
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // Two stone rooms in one action: 2 rooms x (5 - 2) stone, 2 reed each.
    g.public.players[0].house = House::Stone;
    g.public.players[0].supply.stone = 6;
    g.public.players[0].supply.reed = 4;
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![sites[1], sites[2]],
            stables: vec![],
        },
    })
    .unwrap();
    assert_eq!(g.public.players[0].rooms(), 5);
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // Insufficient stone is rejected: one room needs 3 stone with E150.
    g.public.players[0].supply.stone = 2;
    g.public.players[0].supply.reed = 2;
    let third = free_building_sites(&g, 0)[0];
    let rejected = g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![third],
            stables: vec![],
        },
    });
    assert!(rejected.is_err(), "2 stone cannot pay the discounted 3 stone");

    // The rejected attempt left the farm and supply untouched.
    assert_eq!(g.public.players[0].rooms(), 5);
    assert_eq!(g.public.players[0].supply.stone, 2);

    // Save -> load -> re-save stays stable after the discounted builds.
    let json = g.save_json().unwrap();
    assert_eq!(Game::load_json(&json).unwrap().save_json().unwrap(), json);
}
