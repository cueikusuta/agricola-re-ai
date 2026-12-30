//! C089 厩の親方 (Stable Master) — normal-path verification (Issue #3509).
//!
//! This file fixes the two owner decisions the printed card text names:
//!
//! 1. 「このカードを出したとき、すぐに木材1で厩ちょうど1つを建設できる」 —
//!    the play offers one paid stable the owner accepts (choosing the site) or
//!    declines. Exactly one wood, exactly one stable; no stable and no wood on
//!    a decline or when the owner cannot pay.
//! 2. 「あなたの柵で囲まれていない厩ちょうど1つは1種類の家畜3頭まで飼育できる」
//!    — the owner picks which unfenced stable by putting the extra animal
//!    there; the other unfenced stables keep the base capacity.
//!
//! The on-play cases start from a normal deal (a CardSet dealt by seed) and
//! reach the play through the ordinary work phase: Forest for the wood, then
//! Lessons in the same round (the occupation fee is 1 food for a player with
//! no occupation in play). Every expectation goes through the ordinary engine
//! entry points (`Game::apply` / `Game::apply_with_decisions` /
//! `Game::resolve_pending_and_resume`) and the save →
//! reload → replay contract, never through a card-only test hook.
//!
//! The capacity cases seed the farm directly (the existing per-card fixture
//! pattern) because the rule under test is the capacity, not reachability; the
//! real-browser path is covered by `tests/e2e/c089-stable-master.test.cjs`.
//!
//! The printed card text (`data/bga-card-base-ledger.csv` row C089) is the
//! primary source. The unresolved interactions (E012 stacking, fixed vs live
//! chosen stable) stay recorded in `data/bga-card-specs/C089.json`
//! `review.unresolved_fields`; these tests do not decide them.

use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Pasture, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "C089";

fn config(seed: u64) -> Config {
    Config {
        players: 2,
        seed,
        additional_action_space_enabled: true,
    }
}

/// The first seed whose normal 2-player deal puts C089 in seat 0's hand. The
/// search runs once per test binary; every test then starts from that ordinary
/// deal, so the whole game replays from its seed (no hand edits).
fn c089_seed() -> u64 {
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SEED.get_or_init(|| {
        for seed in 1..=600u64 {
            let game = Game::with_cards(config(seed), card_set_for_game(2, true))
                .expect("the implemented pool deals a legal 2-player game");
            if game.cards.hands[0].iter().any(|id| id == CARD) {
                return seed;
            }
        }
        panic!("no seed deals {CARD} to seat 0");
    })
}

fn c089_game() -> Game {
    Game::with_cards(config(c089_seed()), card_set_for_game(2, true))
        .expect("the implemented pool deals a legal 2-player game")
}

/// The ordinary round-1 prelude: seat 0 takes Forest for the wood and seat 1
/// takes Day Laborer, so seat 0's second worker can play the occupation.
fn wood_prelude(game: &mut Game) {
    assert_eq!(game.public.active_player, 0, "seat 0 opens the game");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest is available in round 1");
    if game.public.active_player == 1 {
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 takes Day Laborer");
    }
    assert_eq!(game.public.active_player, 0);
}

fn lessons_action() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_string(),
        },
    }
}

/// Play C089 through the interactive path, which must surface the owner's
/// accept/decline choice.
fn play_c089_with_decisions(game: &mut Game) -> Transition {
    game.apply_with_decisions(lessons_action())
        .expect("playing C089 resolves through the ordinary Lessons path")
}

/// The same play on the one-shot path (`Game::apply`), which resolves the
/// optional build with its documented legal default.
fn play_c089_headless(game: &mut Game) {
    game.apply(lessons_action())
        .expect("the one-shot path resolves the paid build with its legal default");
}

fn round_trip(game: &Game) -> Game {
    let saved = game.save_json().expect("the game serialises");
    let reloaded = Game::load_json(&saved).expect("the save replays");
    assert_eq!(
        reloaded.state_hash(),
        game.state_hash(),
        "save → reload → replay must reproduce the same state"
    );
    reloaded
}

fn stable_cells(game: &Game) -> Vec<usize> {
    game.public
        .players
        .first()
        .expect("seat 0")
        .farm
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.stable)
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn c089_play_offers_exactly_one_paid_stable_to_the_owner() {
    let mut game = c089_game();
    wood_prelude(&mut game);
    let wood_before = game.public.players[0].supply.wood;
    assert_eq!(wood_before, 3, "Forest gives 3 wood in a 2-player game");
    let Transition::Paused(offer) = play_c089_with_decisions(&mut game) else {
        panic!("the printed optional build must be offered to the owner");
    };
    assert_eq!(offer.player, 0, "the card owner answers the offer");
    let PendingKind::BuildStable {
        source_card,
        valid_sites,
        wood_cost,
        ..
    } = &offer.kind
    else {
        panic!("expected the typed BuildStable decision, got {:?}", offer.kind);
    };
    assert_eq!(source_card, CARD);
    assert_eq!(*wood_cost, 1, "the printed build costs exactly 1 wood");
    assert!(!valid_sites.is_empty(), "the offer only lists legal sites");
    // The play itself already committed: the card is in play and the passive is
    // latched even if the owner declines the build.
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == CARD));
    assert!(owner.c089_stable_master, "the passive latches on play");
    assert_eq!(
        owner.supply.wood, wood_before,
        "nothing is paid until the owner answers"
    );
    assert!(stable_cells(&game).is_empty(), "no stable is built yet");
    assert!(game.pending.is_some());
    game.validate().expect("the paused state is consistent");

    let reloaded = round_trip(&game);
    assert_eq!(
        reloaded.pending.as_ref().map(|pending| pending.kind.clone()),
        Some(offer.kind.clone()),
        "the pending offer survives save and reload"
    );
}

#[test]
fn c089_declining_the_paid_stable_spends_nothing_and_builds_nothing() {
    let mut game = c089_game();
    wood_prelude(&mut game);
    let wood_before = game.public.players[0].supply.wood;
    let Transition::Paused(_) = play_c089_with_decisions(&mut game) else {
        panic!("the paid build must be offered");
    };
    let mut declined = round_trip(&game);
    declined
        .resolve_pending_and_resume(PendingResolution::BuildStable { site_index: None })
        .expect("declining the optional build resolves");
    let owner = &declined.public.players[0];
    assert_eq!(owner.supply.wood, wood_before, "a decline pays no wood");
    assert!(stable_cells(&declined).is_empty(), "a decline builds no stable");
    assert!(owner.played_cards.iter().any(|id| id == CARD));
    assert!(owner.c089_stable_master);
    assert!(declined.pending.is_none());
    declined.validate().expect("the declined state is consistent");
    round_trip(&declined);
}

#[test]
fn c089_accepting_the_paid_stable_pays_one_wood_and_builds_exactly_one() {
    let mut game = c089_game();
    wood_prelude(&mut game);
    let wood_before = game.public.players[0].supply.wood;
    let Transition::Paused(offer) = play_c089_with_decisions(&mut game) else {
        panic!("the paid build must be offered");
    };
    let PendingKind::BuildStable { valid_sites, .. } = &offer.kind else {
        panic!("expected BuildStable");
    };
    let chosen = valid_sites[0];
    let mut accepted = round_trip(&game);
    accepted
        .resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("accepting the build resolves");
    let owner = &accepted.public.players[0];
    assert_eq!(
        owner.supply.wood,
        wood_before - 1,
        "exactly 1 wood is paid"
    );
    assert_eq!(
        stable_cells(&accepted),
        vec![chosen],
        "exactly one stable stands on the site the owner chose"
    );
    assert!(accepted.pending.is_none());
    accepted.validate().expect("the accepted state is consistent");
    round_trip(&accepted);

    // The chosen stable is the one C089 enhances.
    assert_eq!(owner.c089_chosen_stable_cell(), Some(chosen));
    assert_eq!(owner.unfenced_stable_cell_capacity(chosen), 3);
}

#[test]
fn c089_without_one_wood_the_play_succeeds_without_an_offer() {
    let mut game = c089_game();
    // Play on the first worker without taking Forest, so the owner cannot pay
    // the printed 1 wood at all.
    let transition = play_c089_with_decisions(&mut game);
    assert!(
        matches!(transition, Transition::Completed),
        "an unaffordable optional build never pauses the play"
    );
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.wood, 0, "a normal start holds no wood");
    assert!(
        stable_cells(&game).is_empty(),
        "an unaffordable build builds no stable"
    );
    assert!(owner.played_cards.iter().any(|id| id == CARD));
    assert!(owner.c089_stable_master, "the passive latches without the build");
    assert!(
        game.pending.is_none(),
        "an unaffordable optional build never pauses the play"
    );
    game.validate().expect("state remains consistent");
    round_trip(&game);
}

#[test]
fn c089_headless_default_commits_the_paid_build_once() {
    // `Game::apply` (CPU / simulator / replay one-shot path) resolves the offer
    // with the documented legal default: accept the first offered site.
    let mut game = c089_game();
    wood_prelude(&mut game);
    play_c089_headless(&mut game);
    let owner = &game.public.players[0];
    assert_eq!(
        owner.supply.wood, 2,
        "Forest gives 3 wood and the default build pays 1"
    );
    assert_eq!(stable_cells(&game).len(), 1, "exactly one stable");
    assert!(game.pending.is_none());
    game.validate().expect("state remains consistent");
    round_trip(&game);
}

/// Play C089 and hand the owner a second unfenced stable plus a 1-cell sheep
/// pasture, so the choice of *which* unfenced stable holds three is testable.
/// Only the derived board state is seeded directly (a rule fixture): the
/// card, the wood payment and the first stable come from the ordinary play,
/// and the fixtures below reuse the same assertions `validate()` enforces on
/// states reached through `AnimalMarket`.
fn c089_with_two_stables() -> (Game, usize, usize) {
    let mut game = c089_game();
    wood_prelude(&mut game);
    play_c089_headless(&mut game);
    let first = stable_cells(&game)
        .first()
        .copied()
        .expect("the on-play default builds one stable");
    let second = (0..15)
        .find(|&cell| {
            cell != 7
                && cell != first
                && !game.public.players[0].farm[cell].stable
                && matches!(game.public.players[0].farm[cell].tile, Tile::Empty)
        })
        .expect("an empty farmyard cell remains");
    assert_ne!(first, 7, "the pasture cell stays free of the built stable");
    {
        let owner = &mut game.public.players[0];
        owner.farm[second].stable = true;
        // One sheep in each unfenced stable, one in the pasture at cell 7.
        owner.farm[first].stable_animal = Some(Animal::Sheep);
        owner.farm[second].stable_animal = Some(Animal::Sheep);
        owner.farm[7].tile = Tile::Pasture { id: 0 };
        owner.farm[7].stable = false;
        owner.pastures = vec![Pasture {
            id: 0,
            cells: vec![7],
            animal: Some(Animal::Sheep),
            quantity: 1,
        }];
        owner.fences = agricola_re_ai::model::pasture_border(&[7]);
    }
    game.validate().expect("the fixture is a legal farm");
    (game, first, second)
}

#[test]
fn c089_owner_chooses_which_unfenced_stable_holds_three() {
    let (mut game, first, second) = c089_with_two_stables();
    {
        let owner = &game.public.players[0];
        assert!(owner.c089_stable_master);
        assert_eq!(
            owner.c089_enhanced_stable_cell(),
            None,
            "no stable uses the enhancement until an extra animal lands there"
        );
        // Either unfenced stable may become the enhanced one, so both report the
        // enhanced capacity while the choice is still open.
        assert_eq!(owner.unfenced_stable_cell_capacity(first), 3);
        assert_eq!(owner.unfenced_stable_cell_capacity(second), 3);
    }
    // The owner decides by where the extra animals go: the second stable now
    // holds three sheep (`stable_extra` counts the animals beyond the first)
    // while the first keeps one.
    game.public.players[0].farm[second].stable_extra = 2;
    game.validate()
        .expect("one unfenced stable holding three is consistent");
    let owner = &game.public.players[0];
    assert_eq!(owner.farm[second].stable_animal, Some(Animal::Sheep));
    assert_eq!(1 + owner.farm[second].stable_extra, 3);
    assert_eq!(owner.c089_enhanced_stable_cell(), Some(second));
    assert_eq!(owner.c089_chosen_stable_cell(), Some(second));
    assert_eq!(
        owner.unfenced_stable_cell_capacity(second),
        3,
        "the chosen stable holds three"
    );
    assert_eq!(
        owner.unfenced_stable_cell_capacity(first),
        1,
        "no other stable holds more than the base capacity"
    );
    assert_eq!(
        owner.farm[first].stable_extra, 0,
        "the other unfenced stable keeps exactly one animal"
    );
}

#[test]
fn c089_a_second_enhanced_stable_is_rejected() {
    let (mut game, first, second) = c089_with_two_stables();
    // Two unfenced stables may not both use the enhancement.
    {
        let owner = &mut game.public.players[0];
        owner.farm[first].stable_extra = 1;
        owner.farm[second].stable_extra = 1;
    }
    assert!(
        game.validate().is_err(),
        "only one unfenced stable may hold extra animals"
    );
}

#[test]
fn c089_four_animals_in_the_enhanced_stable_are_rejected() {
    let (mut game, first, _second) = c089_with_two_stables();
    {
        let owner = &mut game.public.players[0];
        owner.farm[first].stable_animal = Some(Animal::Sheep);
        owner.farm[first].stable_extra = 2;
    }
    game.validate()
        .expect("three animals in one unfenced stable is legal");
    game.public.players[0].farm[first].stable_extra = 3;
    assert!(
        game.validate().is_err(),
        "1 + stable_extra = 4 exceeds the capacity 3"
    );
}
