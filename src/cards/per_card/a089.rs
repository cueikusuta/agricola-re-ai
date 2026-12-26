use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D133".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::HarvestFeeding,
                options: vec![SpendResourceOption {
                    costs: vec![
                        (Good::Wood, ResourceAmount::Fixed(1)),
                        (Good::Grain, ResourceAmount::Fixed(1)),
                    ],
                    gain_goods: vec![(Good::Food, ResourceAmount::Fixed(2))],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 1,
                }],
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}