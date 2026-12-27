// C162 森林所有者 (Forest Owner) - per-card definition (Issue #3722).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect in our own words (AGENTS.md rule 6: the verbatim printed
// text stays in the ledger transcription field, `data/bga-card-base-ledger.csv`
// row C162 `card_text`): the card itself becomes an action space every player
// may use. A different player who uses it takes three wood out of the general
// supply and the card's owner takes one wood out of the general supply; when
// the owner uses it, the owner takes four wood.
//
// Timing / conditions confirmed from these sources (all recorded in the PR
// body and in `data/bga-card-specs/C162.json` before this change):
// - Printed card text transcribed in the ledger row above (primary record).
// - Unofficial Agricola (Revised Edition) Compendium v4.1 (unofficial; entry
//   "Forest Owner C162", checked 2026-12-04):
//   https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1
//   It reads the card exactly like the printed text: "This card is an action
//   space for all. If another player uses it, they get 3 wood and must give
//   you 1 wood from the general supply. If you use it, you get 4 wood."
// - Third-party BGA Agricola card wiki (unofficial), Japanese card page
//   checked 2026-12-26: https://agricola.cloudfree.jp/?p=2927 - same effect,
//   no cost, no prerequisite, no printed points, occupation.
// - BGG thread 1981525 (unofficial forum, 2018-2024,
//   https://boardgamegeek.com/thread/1981525/a025-bassinet-question) rules
//   that the space C162 supplies is an ordinary non-accumulating action space
//   (it is named as a legal "first non-accumulating space" target), which is
//   why this implementation uses the ordinary worker-placement protocol
//   instead of a second, card-only placement path.
//
// No source states any exception to the printed numbers, so the amounts are
// taken literally. Whether the card's space exists in the round the card is
// played is not addressed by any source; it follows the ordinary reading that
// a played card's action space is available as soon as the card is in the
// played area, exactly like A039 礼拝所 / B042 森の宿屋.
//
// Mechanism: the job is done by the declarative card-hosted action-space
// foundation (`CardEffect::CardActionSpace` -> `card_action_space_ops`), which
// owns the identity ([`crate::model::Space::ForestOwner`]), the all-players
// access, the ordinary round occupancy and the atomic payment/reward. The
// owner-dependent reward is `CardSpaceEffect::OwnerUseOrVisitorShare`: owner
// use = 4 wood, visitor use = 3 wood to the actor plus 1 wood to the owner
// from the general supply (the owner's share never comes out of the
// visitor's supply). The space supplies no accumulation, so it is not an
// accumulation space for the wood-accumulation triggers.
//
// Eligibility: the ledger row records eligible_2/eligible_3/eligible_4 as
// no/no/yes, so this definition leads with `MinimumPlayers(4)`; the registry
// derives the deal pool from that guard and the ledger exclusion table.
//
// Sources for the spec/test contract: `data/bga-card-specs/C162.json` and
// `data/bga-card-tests/C162.json` (`C162-normal`).

use crate::card_action_space_ops::{CardSpaceEffect, SpaceAccess, SpaceAvailability};
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for C162 森林所有者 (Forest Owner).
///
/// Occupation, no cost, no prerequisite beyond the four-player pool
/// guard, 0 printed points, stays in the played area. The single gameplay
/// effect is the declarative card-hosted action space: every player may place
/// a worker on [`Space::ForestOwner`] once per round, the owner collects four
/// wood and any other player collects three wood while the owner collects one
/// wood from the general supply.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C162".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::CardActionSpace {
                space: Space::ForestOwner,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: None,
                effect: CardSpaceEffect::OwnerUseOrVisitorShare {
                    owner_use: vec![(Good::Wood, 4)],
                    visitor_use: vec![(Good::Wood, 3)],
                    owner_share: vec![(Good::Wood, 1)],
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_action_space_ops::{CardSpaceEffect, SpaceAccess, SpaceAvailability};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::registry::build_default_registry;

    const CARD: &str = "C162";

    /// Seat C162 in seat 0's hand with the fixed 7 occupations + 7 minor
    /// improvements per seat that the four-player deal pool requires.
    fn c162_game() -> Game {
        let set = card_set_for_game(4, true);
        assert!(
            set.definition(CARD).is_some(),
            "C162 must be in the 4-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD)
                .map(|card| card.id.clone())
                .collect();
            deck.sort();
            let mut deck = deck.into_iter();
            for hand in hands.iter_mut() {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3722,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("C162 four-player game setup")
    }

    fn play_c162(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("C162 is a free first occupation on Lessons");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "C162 entered the played area"
        );
        assert_eq!(
            game.public.card_action_spaces.space_for_card(CARD),
            Some(Space::ForestOwner)
        );
        assert!(!game.has_pending(), "playing C162 opens no decision");
    }

    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn use_forest_owner() -> Action {
        plain(Space::ForestOwner)
    }

    /// Advance through real logged worker placements until `round` opens,
    /// following the D023 idiom: every placement is a detail-free board space
    /// on a seat-specific list, so the log stays replayable.
    fn advance_to_round(game: &mut Game, round: u8) {
        let seat_spaces: &[&[Space]] = &[
            &[Space::DayLaborer, Space::Fishing],
            &[Space::Forest, Space::ClayPit],
            &[Space::Grove, Space::Hollow],
            &[Space::Copse, Space::TravelingPlayers],
        ];
        while game.public.round < round {
            let seat = game.public.active_player;
            let space = seat_spaces[seat]
                .iter()
                .copied()
                .find(|space| game.available_spaces().contains(space))
                .unwrap_or_else(|| {
                    panic!(
                        "no simple space open for seat {seat} in round {}",
                        game.public.round
                    )
                });
            game.apply(plain(space))
                .unwrap_or_else(|e| panic!("advance via {space:?}: {e}"));
        }
        assert_eq!(game.public.round, round);
    }

    #[test]
    fn c162_definition_and_deal_pool() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no occupation cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::CardActionSpace {
                    space: Space::ForestOwner,
                    access: SpaceAccess::AllPlayers,
                    availability: SpaceAvailability::Always,
                    non_owner_toll: None,
                    effect: CardSpaceEffect::OwnerUseOrVisitorShare {
                        owner_use: vec![(Good::Wood, 4)],
                        visitor_use: vec![(Good::Wood, 3)],
                        owner_share: vec![(Good::Wood, 1)],
                    },
                },
            ]
        );

        // Registered exactly once through the build.rs per-card collector.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let registry = build_default_registry().expect("default registry must build");
        assert!(registry.card_id(CARD).is_some(), "present in the registry");

        // The ledger row records eligible_2/eligible_3/eligible_4 = no/no/yes.
        assert!(
            card_set_for_game(4, true).definition(CARD).is_some(),
            "dealt at 4 players"
        );
        assert!(
            card_set_for_game(3, true).definition(CARD).is_none(),
            "not dealt at 3 players"
        );
        assert!(
            card_set_for_game(2, true).definition(CARD).is_none(),
            "not dealt at 2 players"
        );
    }

    #[test]
    fn c162_space_does_not_exist_before_the_card_is_played() {
        let mut game = c162_game();
        assert_eq!(game.public.active_player, 0);
        assert!(!game.available_spaces().contains(&Space::ForestOwner));
        assert!(!game.legal_spaces().contains(&Space::ForestOwner));
        assert!(game.public.card_action_spaces.get(CARD).is_none());

        let before = game.clone();
        assert!(game.apply(use_forest_owner()).is_err());
        assert_eq!(game.public, before.public);
        assert_eq!(game.state_hash(), before.state_hash());
    }

    #[test]
    fn c162_owner_use_takes_four_wood_and_blocks_the_rest_of_the_round() {
        let mut game = c162_game();
        play_c162(&mut game);
        assert_eq!(game.public.active_player, 1);
        let owner_wood = game.public.players[0].supply.wood;

        // Seats 1-3 take their first turn, then the owner's second person uses
        // the card's own space in the same round.
        for space in [Space::DayLaborer, Space::Fishing, Space::ReedBank] {
            game.apply(plain(space)).expect("ordinary turn before the card");
        }
        assert_eq!(game.public.active_player, 0);
        assert!(game.available_spaces().contains(&Space::ForestOwner));
        assert!(game.legal_spaces().contains(&Space::ForestOwner));

        game.apply(use_forest_owner())
            .expect("owner uses the Forest Owner space");
        assert_eq!(
            game.public.players[0].supply.wood, owner_wood + 4,
            "the owner takes four wood"
        );
        assert_eq!(game.public.players[1].supply.wood, 0, "no visitor share");
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            Some(0)
        );
        assert!(game.public.used.contains(&Space::ForestOwner));
        assert_eq!(
            game.public.space_occupants.get(&Space::ForestOwner),
            Some(&1)
        );
        game.validate().expect("valid owner placement");

        // Another player cannot use the occupied space this round.
        game.apply(plain(Space::Grove)).expect("seat 1 turn");
        assert_eq!(game.public.active_player, 2);
        assert!(!game.available_spaces().contains(&Space::ForestOwner));
        let before = game.clone();
        assert!(game.apply(use_forest_owner()).is_err());
        assert_eq!(game.public, before.public);

        // The space is free again in the next round.
        game.apply(plain(Space::Hollow)).expect("seat 2 turn");
        game.apply(plain(Space::Copse)).expect("seat 3 turn");
        assert_eq!(game.public.round, 2);
        assert!(!game.public.used.contains(&Space::ForestOwner));
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            None
        );
        assert!(game.available_spaces().contains(&Space::ForestOwner));
        game.validate().expect("valid state after the round boundary");
    }

    #[test]
    fn c162_visitor_use_takes_three_wood_and_gives_the_owner_one() {
        let mut game = c162_game();
        play_c162(&mut game);
        assert_eq!(game.public.active_player, 1);
        let owner_wood = game.public.players[0].supply.wood;
        let visitor_wood = game.public.players[1].supply.wood;

        game.apply(use_forest_owner())
            .expect("seat 1 uses the Forest Owner space");
        assert_eq!(
            game.public.players[1].supply.wood,
            visitor_wood + 3,
            "the visitor takes three wood from the general supply"
        );
        assert_eq!(
            game.public.players[0].supply.wood,
            owner_wood + 1,
            "the owner takes one wood from the general supply"
        );
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            Some(1)
        );
        assert_eq!(
            game.public.space_occupants.get(&Space::ForestOwner),
            Some(&1)
        );
        game.validate().expect("valid visitor placement");

        // Save/load and log replay reproduce the visitor placement exactly.
        let saved = game.save_json().expect("save the C162 game");
        let restored = Game::load_json(&saved).expect("reload the C162 game");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.public, game.public);
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            game.log.card_set.card_set().clone(),
            game.log.initial_hands.clone(),
            Some(0),
            &game.log.events,
        )
        .expect("replay the C162 log");
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.state_hash(), game.state_hash());
    }

    #[test]
    fn c162_space_reopens_in_a_later_round_for_another_player() {
        let mut game = c162_game();
        play_c162(&mut game);
        advance_to_round(&mut game, 2);
        assert_eq!(game.public.active_player, 0);
        assert!(game.available_spaces().contains(&Space::ForestOwner));

        // The owner leaves the space untouched; the next seat uses it.
        game.apply(plain(Space::DayLaborer))
            .expect("owner's first turn in round 2");
        assert_eq!(game.public.active_player, 1);
        let owner_before = game.public.players[0].supply.wood;
        let visitor_before = game.public.players[1].supply.wood;
        game.apply(use_forest_owner())
            .expect("visitor use in round 2");
        assert_eq!(game.public.players[1].supply.wood, visitor_before + 3);
        assert_eq!(game.public.players[0].supply.wood, owner_before + 1);
        game.validate().expect("valid round-2 visitor placement");
    }
}
