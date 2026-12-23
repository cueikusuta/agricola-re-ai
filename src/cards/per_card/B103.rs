// B103 畑の取引人 (Field Merchant) - per-card definition (Issue #2698).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/B103.json; cross-checked against
// data/bga-card-base-ledger.csv):
//   On play: gain 1 wood and 1 reed.
//   When the owner declines a Minor Improvement action (Meeting Place),
//   gain 1 food. When they decline a Major-or-Minor Improvement action
//   (Major Improvement), gain 1 vegetable.
//
// Cost: none. No prerequisite. 0 printed points. Post-play: played area.
//
// The decline compensation is NOT a CardEffect on this definition. It is
// wired in src/engine/work.rs:
//   - Meeting Place with Detail::None when the seat owns B103 ->
//     ImprovementActionTier::MinorOnly (1 food)
//   - Major Improvement with Detail::None when the seat owns B103 ->
//     ImprovementActionTier::MajorOrMinor (1 vegetable)
// and the rule is registered by
// card_special_ops::register_played_card_special_ops for "B103" when the
// card enters the played area. `apply_b103_decline` re-derives the rule
// idempotently from hash-visible ownership (`played_cards`).
//
// Sources:
//   - data/bga-card-specs/B103.json (BGA wiki card page, agricola.cloudfree.jp
//     ?p=3154; cost/prerequisite/points/effect; checked 2026-11-09)
//   - The printed B103 text is not bundled (AGENTS.md #6); the spec JSON is
//     the operating authority for the on-play gain and the tiered decline
//     compensation (Minor-only -> 1 food, Major-or-Minor -> 1 vegetable).
//   - Agreeing open-source reference implementations model the same printed
//     text as a tiered skip-improvement compensation (Minor slot and
//     Major-or-Minor slot distinguished).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B103 畑の取引人 (Field Merchant).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B103".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::OnPlayGain {
                good: Good::Reed,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    #[test]
    fn b103_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B103");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "the ledger cost is none");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1
                },
                CardEffect::OnPlayGain {
                    good: Good::Reed,
                    amount: 1
                },
            ]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn b103_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; B103 reaches
        // the default pool through all_per_card_definitions() (verified_band_a_cards
        // chains it, the registry registers it once).
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B103"));
        assert!(card_set_for_game(2, true).definition("B103").is_some());
    }

    /// Builds a 2-player game where seat 0 has played B103 at the Meeting
    /// Place (firing its on-play gain: 1 wood, 1 reed) and seat 0 is the
    /// actor again (seat 1 took an inert Day Laborer action in between).
    fn b103_owner_turn() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition("B103").is_some());

        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B103")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        assert!(occupations.len() >= 14 && minors.len() >= 13);

        let mut seat0_hand = vec!["B103".to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2698,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");

        // Play B103 at the Meeting Place: on-play grants 1 wood and 1 reed.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B103".to_string(),
            },
        })
        .expect("B103 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B103"),
            "B103 entered the played area"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 1,
            "on-play grants 1 wood"
        );
        assert_eq!(
            game.public.players[0].supply.reed, 1,
            "on-play grants 1 reed"
        );
        assert!(!game.has_pending(), "playing B103 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");

        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Contract `B103-normal` (data/bga-card-tests/B103.json): playing B103
    /// grants 1 wood and 1 reed.
    #[test]
    fn b103_on_play_gains_wood_and_reed() {
        let _game = b103_owner_turn(); // the gain is asserted inside the fixture
    }

    /// Contract `B103-minor`: declining the Meeting Place (Minor-only)
    /// improvement action grants 1 food.
    #[test]
    fn b103_decline_minor_gains_food() {
        let mut game = b103_owner_turn();
        let food_before = game.public.players[0].supply.food;

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .expect("declining the Minor Improvement action must be legal");

        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 1,
            "declining a Minor Improvement slot grants 1 food"
        );
    }

    /// Contract `B103-major`: declining the Major Improvement
    /// (Major-or-Minor) action grants 1 vegetable.
    #[test]
    fn b103_decline_major_gains_vegetable() {
        let mut game = b103_owner_turn();
        // Make the Major Improvement space legal: seat 0 holds an affordable
        // minor improvement, so `minor_affordable` holds. Give 1 wood to fund
        // a 1-wood minor; the decline itself pays nothing.
        game.public.players[0].supply.wood = 1;
        assert!(
            game.available_spaces().contains(&Space::MajorImprovement),
            "Major Improvement must be usable for the decline test"
        );

        let vegetable_before = game.public.players[0].supply.vegetable;

        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::None,
        })
        .expect("declining the Major Improvement action must be legal");

        assert_eq!(
            game.public.players[0].supply.vegetable,
            vegetable_before + 1,
            "declining a Major-or-Minor Improvement slot grants 1 vegetable"
        );
    }

    /// Contract `B103-not-triggered`: using a non-improvement space (Forest)
    /// does not grant decline compensation.
    #[test]
    fn b103_not_triggered_on_forest() {
        let mut game = b103_owner_turn();
        let food_before = game.public.players[0].supply.food;
        let vegetable_before = game.public.players[0].supply.vegetable;

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("using Forest must be legal");

        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "Forest use does not grant food"
        );
        assert_eq!(
            game.public.players[0].supply.vegetable, vegetable_before,
            "Forest use does not grant vegetable"
        );
    }
}
