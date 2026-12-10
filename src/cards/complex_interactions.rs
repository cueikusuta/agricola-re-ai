//! Complex other-player interaction and pre-work timing occupations:
//! - A128 岸辺の建築士 (Riparian Builder, 3-4p occupation, 0 VP)
//! - A132 居酒屋の店主 (Publican, 3-4p occupation, 0 VP)
//! - B159 農家の大将 (Lieutenant General, 4p occupation, 0 VP)
//! - C112 脱穀者 (Thresher, 2-4p occupation, 0 VP)
//! - C152 人形使い (Puppeteer, 4p occupation, 0 VP)
//!
//! Kept in a dedicated player-count-aware builder so `verified_basic_card_set(2)`
//! and existing band-specific tests remain untouched while `CardRegistry`
//! records exact per-player-count eligibility (`eligible_at_2/3/4`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

pub fn verified_complex_other_player_and_timing_cards(players: usize) -> Vec<CardDefinition> {
    let mut cards = Vec::new();

    // C112 脱穀者 (Thresher, 2-4p occupation, 0 VP):
    // Immediately before each time you use Grain Utilization, Farmland, or
    // Cultivation, you may pay 1 food to gain 1 grain.
    if players >= 2 {
        cards.push(CardDefinition {
            use_limit: None,
            id: "C112".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::BeforeWorkerSpaceOptionalExchange {
                spaces: vec![Space::GrainUtilization, Space::Farmland, Space::Cultivation],
                pay_good: Good::Food,
                pay_amount: 1,
                gain_good: Good::Grain,
                gain_amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    if players >= 3 {
        // A128 岸辺の建築士 (Riparian Builder, 3-4p occupation, 0 VP):
        // Each time another player uses the Reed Bank accumulation space,
        // you may build 1 room (discount of 1 clay for clay room / 2 stone for stone room).
        cards.push(CardDefinition {
            use_limit: None,
            id: "A128".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterOtherPlayerWorkerBuildRoomDiscount {
                    space: Space::ReedBank,
                    clay_discount: 1,
                    stone_discount: 2,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // A132 居酒屋の店主 (Publican, 3-4p occupation, 0 VP):
        // Each time before another player takes an unconditional Sow action,
        // you may give them 1 grain from your supply to gain 1 bonus point.
        cards.push(CardDefinition {
            use_limit: None,
            id: "A132".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::BeforeOtherPlayerSowGiftForPoints {
                    good: Good::Grain,
                    amount: 1,
                    bonus_points: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    if players >= 4 {
        // B159 農家の大将 (Lieutenant General, 4p occupation, 0 VP):
        // For each field tile another player places next to an existing field tile,
        // you gain 1 food from the general supply (in round 14, 1 grain instead).
        cards.push(CardDefinition {
            use_limit: None,
            id: "B159".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerAdjacentFieldGain {
                    default_good: Good::Food,
                    round_14_good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // C152 人形使い (Puppeteer, 4p occupation, 0 VP):
        // Each time another player uses the Traveling Players accumulation space,
        // you may pay them 1 food to immediately play an occupation at 0 occupation cost.
        cards.push(CardDefinition {
            use_limit: None,
            id: "C152".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerWorkerPayToPlayFreeOccupation {
                    space: Space::TravelingPlayers,
                    food_to_actor: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    cards
}
