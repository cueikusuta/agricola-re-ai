//! E114 物置小屋作り (Shed Builder) — canonical-deal acceptance verification.
//!
//! Every scenario starts from the real `card_set_for_game(2, true)` dealing pool and
//! the normal `Game::with_cards` seed deal, then drives only ordinary `Game::apply`
//! actions (Lessons / Forest / FarmExpansion / neutral idle spaces). No card is
//! injected into a hand or played area, and no resource is written directly into a
//! supply: the card must be dealt, played, and paid for through the normal game flow.

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space, Tile};

/// Deal from the canonical implemented pool until E114 is in seat 0's starting hand.
fn canonical_deal_with_e114(start_seed: u64) -> Game {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition("E114").is_some(),
        "E114 must be in the canonical implemented dealing pool"
    );
    for seed in start_seed..start_seed + 400 {
        let game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set.clone(),
        )
        .expect("canonical 2p deal");
        if game.cards.hands[0].iter().any(|id| id == "E114") {
            return game;
        }
    }
    panic!("no canonical seed in {start_seed}..{} dealt E114 to seat 0", start_seed + 400);
}

/// Neutral, never grain/vegetable-producing idle actions for seat 1.
fn idle_space(game: &Game) -> Space {
    [
        Space::DayLaborer,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
    ]
    .into_iter()
    .find(|space| !game.public.used.contains(space))
    .expect("at least one neutral idle space must remain legal")
}

/// Advance seat 1 with ordinary neutral actions until seat 0 is active.
fn reach_seat0(game: &mut Game) {
    for _ in 0..20 {
        assert!(
            game.pending.is_none(),
            "unexpected pending decision while advancing to seat 0"
        );
        if game.public.active_player == 0 {
            return;
        }
        let idle = idle_space(game);
        game.apply(Action {
            space: idle,
            detail: Detail::None,
        })
        .expect("seat 1 neutral idle action");
    }
    panic!("did not reach seat 0's turn");
}

/// Advance seat 1 with ordinary actions until seat 0 is active, then apply `detail`.
fn seat0_act(game: &mut Game, space: Space, detail: Detail) {
    reach_seat0(game);
    game.apply(Action { space, detail })
        .expect("seat 0 canonical action");
}

/// Advance seat 1 with ordinary actions until seat 1 is active, then apply `detail`.
fn seat1_act(game: &mut Game, space: Space, detail: Detail) {
    for _ in 0..20 {
        assert!(
            game.pending.is_none(),
            "unexpected pending decision while advancing to seat 1"
        );
        if game.public.active_player == 1 {
            game.apply(Action { space, detail })
                .expect("seat 1 canonical action");
            return;
        }
        let idle = idle_space(game);
        game.apply(Action {
            space: idle,
            detail: Detail::None,
        })
        .expect("seat 0 neutral idle action");
    }
    panic!("did not reach seat 1's turn");
}

fn free_stable_cells(game: &Game, seat: usize, count: usize) -> Vec<usize> {
    let cells: Vec<usize> = game.public.players[seat]
        .farm
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.tile == Tile::Empty && !cell.stable)
        .map(|(index, _)| index)
        .take(count)
        .collect();
    assert_eq!(cells.len(), count, "farm must have enough free stable spaces");
    cells
}

fn build_stables(game: &mut Game, seat: usize, cells: Vec<usize>) {
    let action = Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: cells.clone(),
        },
    };
    if seat == 0 {
        seat0_act(game, action.space, action.detail);
    } else {
        seat1_act(game, action.space, action.detail);
    }
    for cell in cells {
        assert!(game.public.players[seat].farm[cell].stable);
    }
}

fn assert_save_replay(game: &Game) {
    let expected = game.state_hash();
    let saved = game.save_json().expect("save_json");
    let loaded = Game::load_json(&saved).expect("load_json");
    assert_eq!(loaded.state_hash(), expected, "save/load must preserve state");
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(
        replayed.state_hash(),
        expected,
        "event replay must reproduce the same state"
    );
    assert_eq!(
        replayed.public.players[0].supply.grain,
        game.public.players[0].supply.grain,
        "replay must not double-grant grain"
    );
    assert_eq!(
        replayed.public.players[0].supply.vegetable,
        game.public.players[0].supply.vegetable,
        "replay must not double-grant vegetables"
    );
}

#[test]
fn e114_canonical_deal_play_then_ordinal_1_2_grain_and_3_4_vegetable() {
    let mut game = canonical_deal_with_e114(1);
    let cells = free_stable_cells(&game, 0, 4);

    // Own occupation play is free at Lessons (first occupation costs no food).
    seat0_act(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E114".to_string(),
        },
    );
    assert!(game.public.players[0].played_cards.iter().any(|id| id == "E114"));
    assert_eq!(game.public.players[0].supply.grain, 0, "playing E114 grants nothing");
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // Gather 3 wood from the ordinary Forest accumulation space (starting wood is 2).
    seat0_act(&mut game, Space::Forest, Detail::None);
    let wood_before = game.public.players[0].supply.wood;
    assert!(wood_before >= 4, "canonical Forest accumulation must fund stables");

    // 1st stable -> 1 grain.
    build_stables(&mut game, 0, vec![cells[0]]);
    assert_eq!(game.public.players[0].occupied_stables(), 1);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    assert_eq!(game.public.players[1].supply.grain, 0, "other seat unaffected");
    assert_eq!(game.public.players[1].supply.vegetable, 0);

    // 2nd stable -> 1 grain.
    build_stables(&mut game, 0, vec![cells[1]]);
    assert_eq!(game.public.players[0].occupied_stables(), 2);
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // Refill wood, then build 3rd and 4th stables in ONE action -> 2 vegetables.
    seat0_act(&mut game, Space::Forest, Detail::None);
    build_stables(&mut game, 0, vec![cells[2], cells[3]]);
    assert_eq!(game.public.players[0].occupied_stables(), 4);
    assert_eq!(game.public.players[0].supply.grain, 2, "3rd/4th grant no grain");
    assert_eq!(game.public.players[0].supply.vegetable, 2, "3rd/4th grant 1 veg each");
    assert_eq!(game.public.players[1].supply.grain, 0, "other seat unaffected");
    assert_eq!(game.public.players[1].supply.vegetable, 0);

    assert_save_replay(&game);
}

#[test]
fn e114_preexisting_two_stables_are_not_retroactive_and_third_grants_vegetable() {
    let mut game = canonical_deal_with_e114(7);
    let cells = free_stable_cells(&game, 0, 4);

    // Build 1st and 2nd stables BEFORE playing E114: no E114 gain.
    seat0_act(&mut game, Space::Forest, Detail::None);
    build_stables(&mut game, 0, vec![cells[0], cells[1]]);
    assert_eq!(game.public.players[0].occupied_stables(), 2);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 0);
    assert!(!game.public.players[0].played_cards.iter().any(|id| id == "E114"));

    // Play E114 with 2 stables already present: still no retroactive grain.
    seat0_act(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E114".to_string(),
        },
    );
    assert_eq!(game.public.players[0].supply.grain, 0, "no retroactive grain");
    assert_eq!(game.public.players[0].supply.vegetable, 0, "no retroactive vegetable");

    // Next build is the 3rd stable (pre-existing stables count toward the ordinal).
    seat0_act(&mut game, Space::Forest, Detail::None);
    build_stables(&mut game, 0, vec![cells[2], cells[3]]);
    assert_eq!(game.public.players[0].occupied_stables(), 4);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 2, "3rd & 4th -> 2 veg");
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(game.public.players[1].supply.vegetable, 0);

    assert_save_replay(&game);
}

#[test]
fn e114_other_seat_and_failed_construction_do_not_grant() {
    let mut game = canonical_deal_with_e114(13);
    let p0_cells = free_stable_cells(&game, 0, 2);
    let p1_cells = free_stable_cells(&game, 1, 2);

    // Seat 0 plays E114, then builds its 1st stable (+1 grain, wood now 0).
    seat0_act(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E114".to_string(),
        },
    );
    build_stables(&mut game, 0, vec![p0_cells[0]]);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.wood, 0, "2 starting wood spent");

    // Failed construction (insufficient wood) must not pay E114 again.
    reach_seat0(&mut game);
    let before = game.state_hash();
    let failed = game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![p0_cells[1]],
        },
    });
    assert!(failed.is_err(), "building without wood must be rejected");
    assert_eq!(game.state_hash(), before, "failed build must not mutate state");
    assert_eq!(game.public.players[0].occupied_stables(), 1);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // Seat 1 has no E114: its own stable builds must not grant anything to either seat.
    seat1_act(&mut game, Space::Forest, Detail::None);
    build_stables(&mut game, 1, vec![p1_cells[0], p1_cells[1]]);
    assert_eq!(game.public.players[1].occupied_stables(), 2);
    assert_eq!(game.public.players[1].supply.grain, 0);
    assert_eq!(game.public.players[1].supply.vegetable, 0);
    assert_eq!(game.public.players[0].supply.grain, 1, "owner's reward unchanged");
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    assert_save_replay(&game);
}
