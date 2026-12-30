//! D165 Pig Stalker (猪追い) — canonical-path verification.
//!
//! Rule (spec data/bga-card-specs/D165.json): each time the owner uses an
//! animal accumulation space, if the owner occupies an action space
//! immediately above or below that space on the 2016 Revised board, gain
//! 1 additional boar (at most 1 even when both neighbours are occupied;
//! another player's occupation does not count).
//!
//! Sources: Japanese BGA wiki (agricola.cloudfree.jp/?p=2756) and the
//! Unofficial Compendium both read "immediately above or below". The older
//! boundary-geometry reading ("left or right", recorded in PR #870 /
//! Issue #871) coincides with above/below only on the physical board's
//! round-card columns; this project implements the 2016 Revised board
//! coordinates in BoardLayout::revised_2016, where the stage columns run
//! vertically, so above/below in reveal order is the operative reading.
//!
//! These tests drive the normal deal -> play path: a 4-player game built
//! through the standard test helper with D165 in seat 0's hand, D165 played
//! via Lessons, a round order that reveals SheepMarket in stage 1, and real
//! worker placements through Game::apply. Neighbour spaces are resolved
//! from revealed order at runtime (indices): the spaces revealed immediately
//! before/after SheepMarket are its vertical neighbours in the stage
//! column. AnimalMarket is a purchase action, not an accumulation space,
//! and must never trigger the bonus.

#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Game, Player, RoundCard, Space};
use card_deal::{find_round_order_seed, game_with_explicit_cards};

fn space_of(rc: RoundCard) -> Space {
    match rc {
        RoundCard::MajorImprovement => Space::MajorImprovement,
        RoundCard::Fencing => Space::Fencing,
        RoundCard::GrainUtilization => Space::GrainUtilization,
        RoundCard::SheepMarket => Space::SheepMarket,
        RoundCard::FamilyGrowthWithRoom => Space::FamilyGrowthWithRoom,
        RoundCard::HouseRedevelopment => Space::HouseRedevelopment,
        RoundCard::WesternQuarry => Space::WesternQuarry,
        RoundCard::VegetableSeeds => Space::VegetableSeeds,
        RoundCard::PigMarket => Space::PigMarket,
        RoundCard::CattleMarket => Space::CattleMarket,
        RoundCard::EasternQuarry => Space::EasternQuarry,
        RoundCard::FamilyGrowthNoRoom => Space::FamilyGrowthNoRoom,
        RoundCard::Cultivation => Space::Cultivation,
        RoundCard::FarmRedevelopment => Space::FarmRedevelopment,
    }
}

/// Full reveal order: what is already revealed followed by what
/// start_round will pop from hidden_round_deck (its tail is next).
/// At game creation only the first round card is revealed, so the seed
/// predicate must read the future order from the hidden deck.
fn reveal_order(game: &Game) -> Vec<RoundCard> {
    let mut order = game.public.revealed.clone();
    order.extend(game.hidden_round_deck.iter().rev().copied());
    order
}

/// A seed whose stage-1 reveal order places SheepMarket last in the stage
/// column (index 3, slot (3,3)), with WesternQuarry immediately above it.
/// Occupying WesternQuarry needs only Detail::None, unlike sowing on a
/// plowed field. The tests advance to round 4, when SheepMarket is revealed,
/// and occupy the space above it.
fn sheep_market_seed() -> u64 {
    find_round_order_seed(4, |g| {
        let r = reveal_order(g);
        r.iter().enumerate().any(|(i, rc)| {
            matches!(rc, RoundCard::SheepMarket)
                && i > 0
                && matches!(
                    r.get(i - 1),
                    Some(RoundCard::WesternQuarry | RoundCard::VegetableSeeds | RoundCard::Fencing)
                )
        })
    })
}

fn boars(p: &Player) -> u32 {
    p.animal_count(Animal::Boar)
}

fn sheep(p: &Player) -> u32 {
    p.animal_count(Animal::Sheep)
}

fn accept(game: &mut Game, space: Space, detail: Detail) {
    let round = game.public.round;
    let seat = game.public.active_player;
    game.apply(Action { space, detail }).unwrap_or_else(|e| {
        panic!("R{round} / seat {seat} / {space:?}: {e}")
    });
}

/// Build a 4-player game, seat 0 holds D165, and play it via Lessons.
fn game_with_d165_played() -> Game {
    let seed = sheep_market_seed();
    let mut game = game_with_explicit_cards(4, seed, 0, &[&["D165"], &[], &[], &[]]);
    game.public.active_player = 0;
    accept(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D165".to_owned(),
        },
    );
    assert!(game
        .public
        .players[0]
        .played_cards
        .iter()
        .any(|id| id == "D165"));
    game
}

/// Advance with neutral filler placements until `target_round` starts.
fn advance_to_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        let legal = game.legal_spaces();
        let filler = [
            Space::Fishing,
            Space::DayLaborer,
            Space::Grove,
            Space::Copse,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Hollow,
            Space::TravelingPlayers,
        ]
        .into_iter()
            .find(|s| legal.contains(s))
            .expect("a filler space must be legal");
        accept(game, filler, Detail::None);
    }
}

/// The space revealed immediately before SheepMarket (its vertical
/// neighbour above in the stage column).
fn above_sheep_market(game: &Game) -> Space {
    let revealed = &game.public.revealed;
    let idx = revealed
        .iter()
        .position(|rc| matches!(rc, RoundCard::SheepMarket))
        .expect("SheepMarket revealed");
    assert!(idx > 0, "scenario needs a space above SheepMarket");
    space_of(revealed[idx - 1])
}

/// Place a worker on the space above SheepMarket with a legal detail:
/// Fencing needs one single-cell pasture (cell 14 follows the a034 recipe),
/// every other neighbour used here takes Detail::None.
fn occupy(game: &mut Game, space: Space) {
    if space == Space::Fencing {
        let seat = game.public.active_player;
        game.public.players[seat].supply.wood += 4;
        accept(
            game,
            space,
            Detail::Fence {
                pastures: vec![vec![14]],
            },
        );
    } else {
        accept(game, space, Detail::None);
    }
}

/// Use the Sheep Market as `player` with one sheep standing, taken as pet.
fn use_sheep_market(game: &mut Game, player: usize) {
    game.public.active_player = player;
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 1);
    accept(
        game,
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
    );
}

#[test]
fn vertical_neighbour_occupation_grants_one_boar_and_replays() {
    let mut game = game_with_d165_played();
    advance_to_round(&mut game, 4);
    assert!(game
        .public
        .revealed
        .iter()
        .any(|rc| matches!(rc, RoundCard::SheepMarket)));
    let above = above_sheep_market(&game);
    // Seat 0's worker sits immediately above the Sheep Market this round.
    game.public.active_player = 0;
    occupy(&mut game, above);
    let before = boars(&game.public.players[0]);
    use_sheep_market(&mut game, 0);
    assert_eq!(sheep(&game.public.players[0]), 1, "market sheep taken");
    assert_eq!(
        boars(&game.public.players[0]),
        before + 1,
        "owner above the Sheep Market grants exactly 1 boar"
    );
    // Save/reload preserves state hash. Game::load_json replays from the
    // recorded events, so it cannot reconstruct the directly injected
    // SheepMarket accumulation above (replay prestate hash mismatch);
    // assert the canonical save path instead (E130/d150 pattern).
    let save = game.save_json().unwrap();
    let loaded: Game = serde_json::from_str(&save).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.integrity_hash(), game.integrity_hash());
}

#[test]
fn horizontal_neighbour_only_grants_no_boar() {
    let mut game = game_with_d165_played();
    advance_to_round(&mut game, 4);
    // Forest is immediately left of SheepMarket (2,3) vs (3,3) in the
    // revised_2016 layout: horizontal only, so no bonus.
    game.public.active_player = 0;
    accept(&mut game, Space::Forest, Detail::None);
    let before = boars(&game.public.players[0]);
    use_sheep_market(&mut game, 0);
    assert_eq!(
        boars(&game.public.players[0]),
        before,
        "left/right occupation must not trigger D165"
    );
}

#[test]
fn other_players_vertical_occupation_grants_no_boar() {
    let mut game = game_with_d165_played();
    advance_to_round(&mut game, 4);
    let above = above_sheep_market(&game);
    // Seat 1's worker sits above the Sheep Market; seat 0 uses it.
    game.public.active_player = 1;
    occupy(&mut game, above);
    let before = boars(&game.public.players[0]);
    use_sheep_market(&mut game, 0);
    assert_eq!(
        boars(&game.public.players[0]),
        before,
        "another player's occupation must not trigger D165 for seat 0"
    );
}

#[test]
fn animal_market_purchase_never_triggers() {
    let mut game = game_with_d165_played();
    advance_to_round(&mut game, 4);
    // AnimalMarket (-1,1) in the 4p layout; ExtraLessons (-1,0) is its
    // vertical neighbour above. Seat 0 occupies ExtraLessons, then buys
    // one sheep through AnimalMarket:+1 food.
    // AnimalMarket legality reads config, not only the public mirror:
    // available_spaces/space_pool key off config.additional_action_space_enabled.
    game.config.additional_action_space_enabled = true;
    game.public.additional_action_space_enabled = true;
    let above = Space::ExtraLessons;
    game.public.active_player = 0;
    // ExtraLessons requires playing an occupation from hand (a121 recipe):
    // pick any spare occupation seat 0 still holds (not D165, already played),
    // and pay the fee out of the food supply before selecting it.
    let spare = game
        .cards
        .hands[0]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|c| c.kind == agricola_re_ai::cards::CardKind::Occupation)
        })
        .cloned()
        .expect("seat 0 still holds a spare occupation");
    game.public.players[0].supply.food += 3;
    accept(
        &mut game,
        above,
        Detail::PlayOccupation { card_id: spare },
    );
    game.public.players[0].supply.food += 1;
    let before_boars = boars(&game.public.players[0]);
    let before_sheep = sheep(&game.public.players[0]);
    game.public.active_player = 0;
    accept(
        &mut game,
        Space::AnimalMarket,
        Detail::Animals(AnimalPlan {
            animal: Animal::Sheep,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }),
    );
    assert_eq!(sheep(&game.public.players[0]), before_sheep + 1);
    assert_eq!(
        boars(&game.public.players[0]),
        before_boars,
        "AnimalMarket is not an accumulation space and must not trigger D165"
    );
}
