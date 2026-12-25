// A164 Wood Worker - per-card definition (Issue #3580).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Occupation, no cost, 0 printed points. Each time the owner uses one of
// the wood accumulation spaces Forest / Copse / Grove, they may exchange
// 1 of the taken wood for 1 sheep; the exchanged wood stays on that
// accumulation space (BGA wiki A164 p=3261, the English list and the
// Unofficial Compendium v4.1 A164 entry; spec return_to:
// accumulation_space, data/bga-card-specs/A164.json). The 2016 Consul
// Dirigens eligibility rule makes A164 a 4-player card, so the effects
// are guarded by MinimumPlayers(4), the same pattern A161 uses. One row
// per space fixes the trigger set, the same shape B017 uses for the same
// three spaces. Migrated from src/cards/band_a.rs verified_band_a_cards
// (definition unchanged) so the per-card file is the single definition
// site; verified_band_a_cards keeps a moved-to note in its place.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Good, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A164".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerSpendAnimalExchange {
                space: Space::Forest,
                give: Good::Wood,
                give_amount: 1,
                animal: Animal::Sheep,
                animal_amount: 1,
            },
            CardEffect::AfterWorkerSpendAnimalExchange {
                space: Space::Copse,
                give: Good::Wood,
                give_amount: 1,
                animal: Animal::Sheep,
                animal_amount: 1,
            },
            CardEffect::AfterWorkerSpendAnimalExchange {
                space: Space::Grove,
                give: Good::Wood,
                give_amount: 1,
                animal: Animal::Sheep,
                animal_amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::model::{Animal, Good, Space};

    const CARD: &str = "A164";

    #[test]
    fn a164_definition_matches_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, "A164");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "A164 has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Copse,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Grove,
                    give: Good::Wood,
                    give_amount: 1,
                    animal: Animal::Sheep,
                    animal_amount: 1,
                },
            ] => {}
            other => panic!("unexpected A164 effects: {other:?}"),
        }
    }

    #[test]
    fn a164_joins_game_set_only_at_four_players() {
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
        let set = card_set_for_game(4, true);
        let card = set
            .definition(CARD)
            .expect("A164 must be in the 4-player pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
    }
}
