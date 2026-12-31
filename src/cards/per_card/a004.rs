use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// A004 幅木 (Baseboards).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A004".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
            },
            CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople,
        ],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}
