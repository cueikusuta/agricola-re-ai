// A122 鍋パン作り (Pan Baker) - per-card definition (Issue #3223).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A122 鍋パン作り (Pan Baker).
///
/// Occupation, no cost, no prerequisite, 0 printed points (ledger row A122,
/// data/bga-card-base-ledger.csv; ledger card_text: each use of the action
/// space 「穀物活用」 additionally gains レンガ2と木材1).
/// data/bga-card-specs/A122.json (`review.status` `bga_checked`,
/// `unresolved_fields` empty; basis: the Japanese printed card face recorded
/// there on 2026-12-18) reads the printed 「レンガ」 as the clay resource
/// (`good: "clay"` amount 2 alongside `good: "wood"` amount 1) and records
/// the payout as ONE mandatory bundle per Grain Utilization use, whether the
/// use sows, bakes, or both; other spaces and other players' actions do not
/// trigger it.
///
/// The printed bundle is expressed with the existing reusable
/// `CardEffect::AfterWorkerGainBundle` (B040 醸造所の池 shape: one printed
/// payout of several goods, not two orderable effects). The dispatcher's
/// After phase scans the actor's own played cards only, so the effect fires
/// exactly when the OWNER places a worker on Grain Utilization, on every such
/// use, in addition to the space's own sow/bake resolution. No engine change
/// is needed.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A122".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerGainBundle {
            spaces: vec![Space::GrainUtilization],
            goods: vec![(Good::Clay, 2), (Good::Wood, 1)],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};

    const CARD: &str = "A122";

    #[test]
    fn a122_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the ledger cost is none");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerGainBundle {
                spaces: vec![Space::GrainUtilization],
                goods: vec![(Good::Clay, 2), (Good::Wood, 1)],
            }],
            "one mandatory bundle (2 clay + 1 wood) per Grain Utilization use"
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn a122_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the default pool through all_per_card_definitions()
        // (the same chain every other per-card file rides) at every ledger
        // eligible count (eligible_2/3/4 = yes).
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == CARD));
        assert!(card_set_for_game(2, true).definition(CARD).is_some());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
    }

    /// A 2-player full-catalog game where seat 0 has played the free A122 at
    /// the round-1 Lessons space and is the active player again (the
    /// per-card fixture pattern). Every behavior test below plays through
    /// the production dispatcher.
    fn a122_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition(CARD).is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` requires every seat to hold exactly seven occupations
        // and seven minor improvements; A122 itself is one of seat 0's seven
        // occupations.
        assert!(occupations.len() >= 13 && minors.len() >= 14);
        let mut seat0_hand = vec![CARD.to_string()];
        seat0_hand.extend(occupations.iter().take(6).cloned());
        seat0_hand.extend(minors.iter().take(7).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(6).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3223,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("A122 must be playable at the round-1 Lessons space");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "A122 entered the played area"
        );
        assert!(!game.has_pending(), "playing A122 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        // Seat 1 takes an inert action so seat 0 becomes the actor again
        // (each seat still holds its second round-1 worker).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Grain Utilization is a round space; pin it into the CURRENT round's
    /// revealed slot so the space is placeable in the fixture's early round.
    /// Overwriting the slot (instead of pushing a duplicate, the band-B
    /// fixture pattern) keeps the `revealed.len() == round` count and the
    /// per-stage reveal-order invariants intact: Grain Utilization is a
    /// stage-1 card, so it replaces another stage-1 card.
    fn reveal_grain_utilization(game: &mut Game) {
        let slot = game.public.round as usize - 1;
        if game.public.revealed.get(slot) == Some(&RoundCard::GrainUtilization) {
            return;
        }
        // Swap with the hidden deck so every round card still appears
        // exactly once across `revealed` + `hidden_round_deck`.
        if let Some(position) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::GrainUtilization)
        {
            let displaced = game.public.revealed[slot];
            game.hidden_round_deck[position] = displaced;
            game.public.revealed[slot] = RoundCard::GrainUtilization;
        }
    }

    /// Contract `A122-normal` (data/bga-card-tests/A122.json): the owner's
    /// Grain Utilization use pays the printed bundle of 2 clay + 1 wood in
    /// addition to the space's own sow resolution (contract setup: clay 0,
    /// wood 0). The printed 「使うたび」 pays again on the next round's use.
    #[test]
    fn a122_normal_gains_the_printed_bundle_per_grain_utilization_use() {
        let mut game = a122_game();
        reveal_grain_utilization(&mut game);
        // Contract setup (clay 0, wood 0) plus a field and grain so the sow
        // half of Grain Utilization is legal.
        {
            let owner = &mut game.public.players[0];
            owner.supply.clay = 0;
            owner.supply.wood = 0;
            owner.supply.grain = 2;
            // Cells 1 and 2 are free (the starting rooms sit at 0 and 5) and
            // orthogonally adjacent, so the two sow targets keep the farm's
            // field-connectivity invariant.
            owner.farm[1].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            owner.farm[2].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }

        // The printed payout is mandatory: the use completes without any
        // decision opening.
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 2, "the printed 2 clay (レンガ) per use");
        assert_eq!(owner.supply.wood, 1, "the printed 1 wood per use");
        assert!(
            matches!(
                owner.farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            "the sow half resolved as usual"
        );
        assert_eq!(owner.supply.grain, 1, "one grain was planted");
        assert!(!game.has_pending());

        // The payout is per use, not once per game: the next round's use
        // pays the same bundle again. Seat 1 finishes round 1 on the Fishing
        // accumulation space (Day Laborer is single-use per round).
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 2, "round 1 completed without a harvest");
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .unwrap();
        assert!(!game.has_pending());
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 4, "the second use pays 2 clay again");
        assert_eq!(owner.supply.wood, 2, "the second use pays 1 wood again");
    }

    /// Contract `A122-not-triggered` (data/bga-card-tests/A122.json): a use
    /// of another action space (Forest) grants no clay.
    #[test]
    fn a122_not_triggered_by_other_spaces() {
        let mut game = a122_game();
        game.public.players[0].supply.clay = 0;
        let wood_before = game.public.players[0].supply.wood;

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest is a legal 2-player accumulation space");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "Forest is not 穀物活用");
        assert!(
            owner.supply.wood > wood_before,
            "only the space's own wood accumulation, no printed bundle"
        );
        assert!(!game.has_pending());
    }

    /// The spec's recorded boundary: other players' Grain Utilization uses
    /// do not pay the owner's A122 (the After phase scans the actor's own
    /// played cards only).
    #[test]
    fn a122_other_players_use_does_not_trigger() {
        let mut game = a122_game();
        reveal_grain_utilization(&mut game);
        // Seat 1 needs its own field and grain for a legal sow use.
        {
            let seat1 = &mut game.public.players[1];
            seat1.supply.grain = 1;
            seat1.farm[1].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        // Seat 0 still owes the round's second placement; take the inert
        // Forest accumulation first so the turn passes to seat 1. The
        // captured baselines are taken after that move.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        let owner_clay = game.public.players[0].supply.clay;
        let owner_wood = game.public.players[0].supply.wood;
        let seat1_clay = game.public.players[1].supply.clay;

        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        })
        .unwrap();

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.clay, owner_clay,
            "seat 1's use is not the owner's use"
        );
        assert_eq!(owner.supply.wood, owner_wood);
        assert_eq!(
            game.public.players[1].supply.clay, seat1_clay,
            "A122 is not in seat 1's played area"
        );
    }
}
