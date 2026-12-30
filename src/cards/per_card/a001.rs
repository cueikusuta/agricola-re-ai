// A001 Shelter. The on-play dispatcher offers the optional stable site.
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, StablePlacementScope};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A001".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayBuildStable {
            amount: 1,
            wood_cost: 0,
            scope: StablePlacementScope::OneCellPasture { pasture_size: 1 },
        }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelter_keeps_its_chapter_slot_and_passes_left() {
        let chapter = crate::cards::verified_build_stable_cards();
        let shelter = &chapter[0];
        assert_eq!(shelter.id, "A001");
        assert_eq!(shelter.kind, CardKind::MinorImprovement);
        assert!(shelter.cost.is_empty());
        assert_eq!(shelter.points, 0);
        assert_eq!(shelter.post_play, PostPlayDestination::LeftNeighborHand);
        let generated = crate::cards::all_per_card_definitions();
        let mut matches = generated.iter().filter(|card| card.id == "A001");
        assert_eq!(matches.next(), Some(shelter));
        assert!(matches.next().is_none());
        assert!(crate::cards::verified_band_a_cards()
            .iter()
            .all(|card| card.id != "A001"));
    }
}
