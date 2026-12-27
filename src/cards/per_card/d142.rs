// D142 Potato Planter (Issue #3728) - per-card definition.
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Ledger card_text (data/bga-card-base-ledger.csv row D142): at the end of
// the work phase, if the owner occupies either Clay Pit or Reed Bank and
// the other is unoccupied, gain 1 vegetable. Occupation, no cost, 0 points,
// 3+ players only (spec eligibility "2": "no"), played area.
// Spec: data/bga-card-specs/D142.json (cross-checked 2026-12-14 against the
// BGA wiki card page, the English list page, and the Lookout 2016 Appendix;
// official rules semantics recorded there treat the two spaces as mutually
// exclusive and the other space must be unoccupied by any player).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D142.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D142".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone {
                spaces: vec![Space::ClayPit, Space::ReedBank],
                good: Good::Vegetable,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Good, Space};

    const CARD: &str = "D142";

    #[test]
    fn d142_definition_matches_the_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "D142 has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.contains(&CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone {
            spaces: vec![Space::ClayPit, Space::ReedBank],
            good: Good::Vegetable,
            amount: 1,
        }));
    }

    #[test]
    fn d142_joins_the_game_card_set() {
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("D142 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = crate::cards::card_set_for_game(players, true);
            let present = set.definition(CARD).is_some();
            assert_eq!(present, players >= 3, "3+ players only, got {players}p present={present}");
        }
    }
}