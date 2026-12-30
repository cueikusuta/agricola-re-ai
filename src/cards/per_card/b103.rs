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
// B103 is an Occupation (data/bga-card-specs/B103.json identity.kind,
// data/bga-card-base-ledger.csv row B103, src/cards/band_b.rs verified
// definition). It is played through the Occupation action, not at the
// Meeting Place as a minor improvement.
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
        kind: CardKind::Occupation,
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
    use crate::model::{Config, Game, Good, RoundCard, Space};

    #[test]
    fn b103_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B103");
        assert_eq!(definition.kind, CardKind::Occupation);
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

    /// Fresh card-enabled 2-player game where seat 0 is the active player and
    /// no card has been played yet. Callers that need B103's ownership push it
    /// into `played_cards` themselves: that is the hash-visible ownership fact
    /// `engine::work::b103_owner` gates the decline grant on, and
    /// `apply_b103_decline` re-derives the registered rule from it.
    fn b103_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition("B103").is_some());
        let mut occupations = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone());
        let mut minors = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone());
        let mut hands = vec![Vec::new(), Vec::new()];
        for hand in &mut hands {
            for _ in 0..7 {
                hand.push(occupations.next().expect("occupation for dealt hands"));
            }
            for _ in 0..7 {
                hand.push(minors.next().expect("minor improvement for dealt hands"));
            }
        }
        let game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2698,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("card-enabled 2-player game");
        assert_eq!(game.public.active_player, 0, "seat 0 starts");
        game
    }

    /// Contract `B103-minor` (data/bga-card-tests/B103.json): declining the
    /// Meeting Place (Minor-only) improvement action grants 1 food.
    ///
    /// B103 is pre-seated into `played_cards` (mirroring a real play) rather
    /// than being played at the Meeting Place itself: playing it there would
    /// consume the Meeting Place for the round, making a subsequent decline of
    /// the same space illegal (`engine.rs` rejects already-used spaces).
    #[test]
    fn b103_decline_minor_gains_food() {
        let mut game = b103_game();
        game.public.players[0].played_cards.push("B103".to_owned());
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
        let mut game = b103_game();
        game.public.players[0].played_cards.push("B103".to_owned());
        // Major Improvement is a round-card space (RoundCard::MajorImprovement,
        // stage 1), not one of the nine base board spaces: it enters
        // `space_pool()`/`available_spaces()` only through `public.revealed`
        // (the engine reveals it via `Game::start_round`). Reveal it as the
        // round-1 card, keeping Game::validate's invariants (revealed.len()
        // == round and the exact revealed/hidden partition of the 14 round
        // cards) — the d150/a072/E130 fixture pattern. The decline itself
        // pays nothing, so no supply is needed.
        if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
            game.public.revealed.push(RoundCard::MajorImprovement);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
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
    /// grants no B103 decline compensation. A twin game without B103 isolates
    /// Forest's own accumulation grant from B103's (absent) contribution.
    #[test]
    fn b103_not_triggered_on_forest() {
        let mut with_b103 = b103_game();
        with_b103.public.players[0]
            .played_cards
            .push("B103".to_owned());
        let mut without_b103 = b103_game();

        let food_before = with_b103.public.players[0].supply.food;
        let veg_before = with_b103.public.players[0].supply.vegetable;
        let base_food = without_b103.public.players[0].supply.food;
        let base_veg = without_b103.public.players[0].supply.vegetable;

        with_b103
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("using Forest must be legal");
        without_b103
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("using Forest must be legal");

        assert_eq!(
            with_b103.public.players[0].supply.food - food_before,
            without_b103.public.players[0].supply.food - base_food,
            "Forest grant should not differ with B103 played"
        );
        assert_eq!(
            with_b103.public.players[0].supply.vegetable - veg_before,
            without_b103.public.players[0].supply.vegetable - base_veg,
            "B103 grants no vegetable on Forest"
        );
    }
}
