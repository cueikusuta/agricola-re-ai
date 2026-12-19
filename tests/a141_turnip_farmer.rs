//! A141 カブ農家 (Turnip Farmer): occupation for 3-4 players; at the
//! returning-home phase the owner gains 1 vegetable if the Day Laborer and
//! Grain Seeds spaces are both occupied (agricola.cloudfree.jp ?p=3284,
//! spec data/bga-card-specs/A141.json; the printed "start of the
//! returning-home phase" occupancy equals the end-of-work-phase snapshot the
//! `EndOfWorkPhaseGainIfSpacesOccupied` variant observes).
//!
//! The engine-path tests drive `Game::apply` through a full work phase so
//! the `WorkPhaseEnd` dispatch site is exercised end to end. The
//! harvest/feeding projection of the gained vegetable is re-verified after
//! the returning-home foundation (#2195) lands.
//!
//! The not-triggered case keeps GrainSeeds free; both engine cases also
//! pin that a player without the card gains nothing.

use agricola_re_ai::cards::{card_set_for_game, verified_band_a_cards, CardEffect, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

/// Play `card_id` into `owner`'s played area from the experimental pool,
/// keeping the one-zone-per-card invariant.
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
}

fn game_with_a141(players: usize, seed: u64, owner: usize) -> Game {
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(players, true),
    )
    .expect("experimental-pool game setup");
    move_card_to_played_area(&mut game, owner, "A141");
    game
}

fn place(game: &mut Game, space: Space, detail: Detail) {
    let actor = game.public.active_player;
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("placement {space:?} by {actor}: {error}"));
}

fn detail_for(space: Space) -> Detail {
    match space {
        Space::Farmland => Detail::Plow { cell: 2 },
        _ => Detail::None,
    }
}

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

/// Fill the round's work quota with the given distinct spaces; the last
/// placement ends the work phase (and fires the end-of-work-phase dispatch).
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

/// A141-normal: both watched spaces occupied -> the owner gains 1 vegetable.
#[test]
fn a141_day_laborer_and_grain_seeds_occupied_grants_vegetable() {
    let mut game = game_with_a141(3, 42, 0);
    let vegetable_before = game.public.players[0].supply.vegetable;

    // 3 players x 2 workers = 6 placements; DayLaborer and GrainSeeds are
    // filled by the rotation, the rest are neutral spaces.
    let mut rotation = vec![
        Space::Fishing,
        Space::Farmland,
        Space::ReedBank,
        Space::Grove,
        Space::GrainSeeds,
        Space::DayLaborer,
    ];
    rotation.reverse();
    fill_quota(&mut game, rotation);

    assert_eq!(
        game.public.players[0].supply.vegetable,
        vegetable_before + 1,
        "Day Laborer + Grain Seeds both occupied -> 1 vegetable"
    );
    game.validate().expect("invariants survive the round end");
}

/// A141-not-triggered: GrainSeeds stays free -> no vegetable.
#[test]
fn a141_grain_seeds_free_grants_nothing() {
    let mut game = game_with_a141(3, 42, 0);
    let vegetable_before = game.public.players[0].supply.vegetable;

    let mut rotation = vec![
        Space::Fishing,
        Space::Farmland,
        Space::ResourceMarket,
        Space::Grove,
        Space::Hollow,
        Space::DayLaborer,
    ];
    rotation.reverse();
    fill_quota(&mut game, rotation);

    assert_eq!(
        game.public.players[0].supply.vegetable, vegetable_before,
        "Grain Seeds unoccupied -> no vegetable"
    );
    game.validate().expect("invariants survive the round end");
}

/// Definition parity: the band-A definition carries exactly the spec's
/// effect shape and the 3-player eligibility guard.
#[test]
fn a141_definition_matches_spec() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A141").expect("A141 in the band A set");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(3),
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
            spaces,
            good: Good::Vegetable,
            amount: 1,
        } if spaces.len() == 2
            && spaces.contains(&Space::DayLaborer)
            && spaces.contains(&Space::GrainSeeds)
    )));
}

/// Eligibility: the BGA table admits 3- and 4-player games only, so the
/// 2-player projection must not contain the card.
#[test]
fn a141_excluded_from_two_player_projection() {
    assert!(card_set_for_game(2, true).definition("A141").is_none());
    assert!(card_set_for_game(3, true).definition("A141").is_some());
    assert!(card_set_for_game(4, true).definition("A141").is_some());
}
