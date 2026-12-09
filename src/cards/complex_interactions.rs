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

/// Second batch of complex other-player interaction and timing cards:
/// - A029 ビールベンチ (Ale-Benches, 2-4p minor improvement)
/// - C029 ビアテーブル (Beer Table, 2-4p minor improvement)
/// - A156 買い付け人 (Buyer, 4p occupation)
/// - A158 台所の芸術家 (Culinary Artist, 4p occupation)
/// - A159 海の指物師 (Joiner of the Sea, 4p occupation)
pub fn verified_complex_other_player_and_timing_cards_batch2(
    players: usize,
) -> Vec<CardDefinition> {
    let mut cards = Vec::new();

    if players >= 2 {
        // A029 ビールベンチ (Ale-Benches, 2-4p minor improvement, Req 2 Occs, Cost 1W, 0 VP):
        // In the returning home phase of each round, you can pay exactly 1 grain
        // from your supply to get 1 bonus point. If you do, each other player gets 1 food.
        cards.push(CardDefinition {
            use_limit: None,
            id: "A029".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::ReturningHomePayGrainForPointsAndOthersFood {
                    grain_cost: 1,
                    bonus_points: 1,
                    other_players_food: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // C029 ビアテーブル (Beer Table, 2-4p minor improvement, Req No Grain in Supply, Cost 2W, 0 VP):
        // At the end of the field phase of each harvest, you can pay 1 grain from
        // your supply to get 2 bonus points. If you do, each other player gets 1 food.
        cards.push(CardDefinition {
            use_limit: None,
            id: "C029".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumGood {
                        good: Good::Grain,
                        number: 0,
                    },
                },
                CardEffect::HarvestFieldEndPayGrainForPointsAndOthersFood {
                    grain_cost: 1,
                    bonus_points: 2,
                    other_players_food: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    if players >= 4 {
        // A156 買い付け人 (Buyer, 4p occupation, 0 VP):
        // Each time another player uses a reed, stone, sheep, or wild boar
        // accumulation space, you can pay them 1 food to get 1 good of the
        // respective type from the general supply.
        cards.push(CardDefinition {
            use_limit: None,
            id: "A156".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerAccumulationBuyFromSupply {
                    spaces: vec![
                        Space::ReedBank,
                        Space::WesternQuarry,
                        Space::EasternQuarry,
                        Space::SheepMarket,
                        Space::PigMarket,
                    ],
                    food_to_actor: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // A158 台所の芸術家 (Culinary Artist, 4p occupation, 0 VP):
        // Each time another player uses the "Traveling Players" accumulation
        // space, you can exchange your choice of 1 grain/sheep/vegetable for
        // 4/5/7 food.
        cards.push(CardDefinition {
            use_limit: None,
            id: "A158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerSpaceMultiChoiceToFood {
                    space: Space::TravelingPlayers,
                    grain_food: 4,
                    sheep_food: 5,
                    veg_food: 7,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });

        // A159 海の指物師 (Joiner of the Sea, 4p occupation, 0 VP):
        // Each time another player uses the "Fishing"/"Reed Bank" accumulation
        // space, you can give them 1 wood to get 2 food/3 food from the general supply.
        cards.push(CardDefinition {
            use_limit: None,
            id: "A159".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerSpaceGiftGoodForFood {
                    space_rewards: vec![(Space::Fishing, 2), (Space::ReedBank, 3)],
                    gift_good: Good::Wood,
                    gift_amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    cards
}
