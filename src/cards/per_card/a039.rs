// A039 礼拝所 (Chapel) - representative card-hosted action space (Issue #3085).
// Plain line comments only: build.rs includes this file inside a generated
// module, where inner doc comments (`//!`) are rejected.

use crate::card_action_space_ops::{
    CardSpaceEffect, NonOwnerToll, SpaceAccess, SpaceAvailability,
};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A039 Chapel.
///
/// Chapel remains in the owner's played area and is an action space available
/// to every player. The acting player gains three bonus points. A non-owner
/// must pay one grain to the owner before using it; the owner pays no toll.
/// The source of truth for these semantics is the card's reviewed shared-space
/// note (the older structured effect JSON has conflicting owner/actor targets).
///
/// Scope decision for Issue #3085: this mechanism covers card-space identity,
/// all-player/owner access, ordinary round occupancy, and atomic payment to the
/// owner. B042's three-way exchange choice and D051's relocation window are
/// separate follow-up mechanisms, not hidden behavior of this declaration.
///
/// D051 follow-up timing (decided here, not implemented in this issue): after
/// all work-phase end triggers and immediately before ordinary return-home
/// collection, each worker on Archway may move once to a genuinely unoccupied
/// action space and use that space's action. Occupancy-ignoring effects do not
/// make an occupied target eligible, and the moved worker gets no second move.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A039".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 3), (Good::Clay, 2)],
        points: 3,
        effects: vec![CardEffect::CardActionSpace {
            space: Space::Chapel,
            access: SpaceAccess::AllPlayers,
            availability: SpaceAvailability::Always,
            non_owner_toll: Some(NonOwnerToll {
                good: Good::Grain,
                amount: 1,
            }),
            effect: CardSpaceEffect::BonusPoints(3),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_action_space_ops::{
        CardSpaceEffect, NonOwnerToll, SpaceAccess, SpaceAvailability,
    };
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Good, Space};

    #[test]
    fn a039_definition_declares_the_shared_chapel_space() {
        let card = card_definition();
        assert_eq!(card.id, "A039");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3), (Good::Clay, 2)]);
        assert_eq!(card.points, 3);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::CardActionSpace {
                space: Space::Chapel,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: Some(NonOwnerToll {
                    good: Good::Grain,
                    amount: 1,
                }),
                effect: CardSpaceEffect::BonusPoints(3),
            }]
        );
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == "A039").count(), 1);
    }
}
