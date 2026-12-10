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
use crate::model::{Animal, Good, Space};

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

/// Second batch of complex multiplayer and timing cards (printed 2016 Lookout /
/// BGA verified):
/// - C038 キリスト教 (Christianity, 2-4p minor improvement, 2 VP, prereq: exactly 1 sheep)
/// - B075 木工作業場 (Wood Workshop, 2-4p minor improvement, 0 VP, cost: 1 clay, prereq: 1 occ)
/// - B109 紙すき (Paper Maker, 2-4p occupation, 0 VP)
/// - D017 ドリル鍬 (Drill Harrow, 2-4p minor improvement, 0 VP, cost: 1 wood)
/// - B158 森林地区管理 (District Manager, 4p occupation, 0 VP)
pub fn verified_complex_timing_and_multiplayer_batch2_cards(players: usize) -> Vec<CardDefinition> {
    let mut cards = Vec::new();

    if players >= 2 {
        // C038 キリスト教 (Christianity, 2-4p minor improvement, 2 VP):
        // Prerequisite: Exactly 1 sheep. Cost: none.
        // When you play this card, all other players get 1 food each.
        cards.push(CardDefinition {
            use_limit: None,
            id: "C038".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactAnimals {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::OnPlayAllOtherPlayersGain {
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // B075 木工作業場 (Wood Workshop, 2-4p minor improvement, 0 VP):
        // Prerequisite: 1 occupation. Cost: 1 clay.
        // Each time before you play or build an improvement, you get 1 wood
        // (usable to pay for that improvement).
        cards.push(CardDefinition {
            use_limit: None,
            id: "B075".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::BeforePlayImprovementGain {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // B109 紙すき (Paper Maker, 2-4p occupation, 0 VP):
        // Immediately before playing each occupation after this one, you can pay
        // 1 wood total to get 1 food for each occupation you have in front of you.
        cards.push(CardDefinition {
            use_limit: None,
            id: "B109".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::BeforePlayOccupationOptionalExchange {
                pay_good: Good::Wood,
                pay_amount: 1,
                gain_good: Good::Food,
                gain_per_occupation: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        });

        // D017 ドリル鍬 (Drill Harrow, 2-4p minor improvement, 0 VP):
        // Cost: 1 wood.
        // Each time before you take an unconditional "Sow" action, you can pay
        // 3 food to plow 1 field.
        cards.push(CardDefinition {
            use_limit: None,
            id: "D017".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::BeforeUnconditionalSowOptionalPlow {
                pay_good: Good::Food,
                pay_amount: 3,
            }],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    if players >= 4 {
        // B158 森林地区管理 (District Manager, 4p occupation, 0 VP):
        // At the end of each work phase, if you used both the "Forest" and
        // "Grove" accumulation spaces, you get 5 food.
        cards.push(CardDefinition {
            use_limit: None,
            id: "B158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::WorkPhaseEndSpacesUsedGain {
                    spaces: vec![Space::Forest, Space::Grove],
                    good: Good::Food,
                    amount: 5,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    cards
}
