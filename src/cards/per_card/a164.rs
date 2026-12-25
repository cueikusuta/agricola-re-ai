use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;
use crate::returning_home::OtherPlayerFilter;

/// Card definition for A164 柴刈り
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A164".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(0),
            },
            CardEffect::AfterWorkerOptionalTakeBuildingResource {
                min_building_resources: 1,
                grant_to_others: Some((OtherPlayerFilter::AllOthers, Good::Sheep, 1)),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, verified_basic_card_set, CardEffect, CardKind, CardRequirement,
        PostPlayDestination,
    };
    use crate::engine::Action;
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "A164";

    #[test]
    fn a164_definition_matches_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, "A164");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "A164 has no play cost");
        assert_eq!(definition.points, 0);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite { rule: CardRequirement::MinimumOccupations(_) }, CardEffect::AfterWorkerOptionalTakeBuildingResource { min_building_resources, grant_to_others }] => {
                assert_eq!(*min_building_resources, 1);
                assert_eq!(grant_to_others.unwrap().1, Good::Sheep);
                assert_eq!(grant_to_others.unwrap().2, 1);
            }
            other => panic!("unexpected A164 effects: {other:?}"),
        }
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn a164_joins_game_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("A164 must be in the per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }
}