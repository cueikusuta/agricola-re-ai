use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement};
use crate::model::Good;

/// A034 剪定ばさみ (Loppers). The optional fence payment comes from the
/// remaining stock, not the pasture borders (shared `fences_paid` ledger).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A034".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::AfterFenceBuildExchange {
                wood_amount: 1,
                fence_amount: 1,
                food_amount: 2,
                points: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::{all_per_card_definitions, verified_band_a_cards};

    #[test]
    fn a034_is_collected_and_registered_once() {
        for pool in [all_per_card_definitions(), verified_band_a_cards()] {
            assert_eq!(pool.iter().filter(|card| card.id == "A034").count(), 1);
        }
    }
}
