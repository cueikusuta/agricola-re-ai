// E143 炭鉱夫 (Hewer) - per-card definition (Issue #3736).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, 0 printed points, no prerequisite, stays in the
// played area (ledger row E143 card_text; data/bga-card-specs/E143.json).
//
// Printed meaning (paraphrased from the ledger card_text, the in-repo
// primary transcription): from round 3 onward, at the end of the work
// phase, if every clay accumulation space on the board is unoccupied,
// gain 1 stone and 1 food.
//
// Mechanism: one `EndOfWorkPhaseGainIfSpacesUnoccupied` effect with
// `spaces` = the active clay accumulation spaces for the card's player
// counts and `min_round` = 3, fired from the `EventKind::WorkPhaseEnd`
// dispatcher (the B160 occupied counterpart). The active set mirrors
// `crate::work_phase_end_triggers::active_clay_accumulation_spaces`:
// ClayPit alone in 1-2 player games, ClayPit + Hollow in 3+ player
// games (the spec JSON's `clay_accumulation_space` category, checked
// against the BGA wiki card page and the Unofficial Compendium v4.1
// recorded in data/bga-card-specs/E143.json; official Lookout text was
// not independently re-verified in this pass, see the spec notes).
//
// The 2-player game set projects per-card definitions by player count;
// listing both spaces here keeps the definition identical at every
// count, and the WorkPhaseEnd condition scan reads the round's used
// set, so a Hollow that is not on the 2-player board can never appear
// in `used_spaces` and never block the gain there.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for E143 Hewer.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E143".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied {
            spaces: vec![Space::ClayPit, Space::Hollow],
            min_round: 3,
            gains: vec![(Good::Stone, 1), (Good::Food, 1)],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, PostPlayDestination};
    use crate::model::Space;

    const CARD: &str = "E143";

    #[test]
    fn e143_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "E143 has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied {
                spaces: vec![Space::ClayPit, Space::Hollow],
                min_round: 3,
                gains: vec![
                    (crate::model::Good::Stone, 1),
                    (crate::model::Good::Food, 1),
                ],
            }],
            "one work-phase-end gain gated on round 3+ and empty clay spaces"
        );
    }

    #[test]
    fn e143_joins_the_game_card_set() {
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E143 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = crate::cards::card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E143 must join the game card set");
            assert_eq!(card.effects, card_definition().effects);
        }
    }
}
