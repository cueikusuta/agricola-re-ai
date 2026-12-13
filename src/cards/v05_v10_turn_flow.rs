//! Target cards implemented on top of the B5 turn-flow (V05) and anytime
//! free-action window (V10) foundation:
//!
//! - `A071` 掘り返しシャベル (Clearing Spade)
//! - `B024` 投げ縄 (Lasso)
//! - `C018` 回転鋤 (Roll-Over Plow)
//! - `C057` 生野菜 (Crudite)
//! - `C069` 区画整理 (Land Consolidation)
//! - `C094` 厩掃除人 (Stable Cleaner)
//! - `C108` 居候 (Layabout)
//! - `C140` 包装の達人 (Packaging Artist; 3+ players)
//! - `E115` 種の下僕 (Seed Servant)
//!
//! These cards are registered into `default_registry()` /
//! `builtin_implemented_cards()` and deliberately kept OUT of
//! `verified_basic_card_set` so 2-player preset hashes and MCTS digests
//! remain unchanged.

use super::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};
use crate::turn_flow::{
    ActionKind, ActionWindow, CardFreeActionKind, ConsecutivePlacementConstraint,
    FreeActionFrequency, GrantedActionKind, SkippablePhase,
};

pub fn v05_v10_turn_flow_cards(players: usize) -> Vec<CardDefinition> {
    let mut cards = vec![
        // A071 掘り返しシャベル (Clearing Spade): minor, 1 wood, 0 pts.
        // At any time, move 1 crop from a field with 2+ crops to an empty field.
        CardDefinition {
            use_limit: None,
            id: "A071".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AnytimeFreeAction {
                window: ActionWindow::Anytime,
                frequency: FreeActionFrequency::Unlimited,
                kind: CardFreeActionKind::MoveCrop {
                    min_source_crops: 2,
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B024 投げ縄 (Lasso): minor, 1 reed, 0 pts, passes left.
        // Place 2 family members consecutively; at least 1 on Sheep/Pig/Cattle Market.
        CardDefinition {
            use_limit: None,
            id: "B024".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![CardEffect::ConsecutivePlacement {
                count: 2,
                constraint: ConsecutivePlacementConstraint::AtLeastOneLivestockMarket,
            }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // C018 回転鋤 (Roll-Over Plow): minor, 2 wood, 0 pts.
        // At any time with 3+ cultivated fields, discard all goods on one field and plow 1 field.
        CardDefinition {
            use_limit: None,
            id: "C018".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![CardEffect::AnytimeFreeAction {
                window: ActionWindow::Anytime,
                frequency: FreeActionFrequency::Unlimited,
                kind: CardFreeActionKind::DiscardFieldAndPlow {
                    min_cultivated_fields: 3,
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C057 生野菜 (Crudite): minor, free, 0 pts.
        // On play: may buy 1 vegetable for 3 food.
        // Anytime: discard top vegetable from a field with 2+ vegetables for 4 food.
        CardDefinition {
            use_limit: None,
            id: "C057".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayOptionalExchange {
                    give_good: Good::Food,
                    give_amount: 3,
                    receive_good: Good::Vegetable,
                    receive_amount: 1,
                },
                CardEffect::AnytimeFreeAction {
                    window: ActionWindow::Anytime,
                    frequency: FreeActionFrequency::Unlimited,
                    kind: CardFreeActionKind::DiscardStackedVegetableForFood {
                        min_stack: 2,
                        food: 4,
                    },
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C069 区画整理 (Land Consolidation): minor, free, 0 pts.
        // Anytime: replace 3 grain in one field with 1 vegetable in that same field.
        CardDefinition {
            use_limit: None,
            id: "C069".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AnytimeFreeAction {
                window: ActionWindow::Anytime,
                frequency: FreeActionFrequency::Unlimited,
                kind: CardFreeActionKind::ReplaceFieldGrainWithVegetable {
                    grain_cost: 3,
                    vegetable_gain: 1,
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C094 厩掃除人 (Stable Cleaner): occupation, 0 pts.
        // Anytime: build stables without placing a person at 1 wood + 1 food each.
        CardDefinition {
            use_limit: None,
            id: "C094".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AnytimeFreeAction {
                window: ActionWindow::Anytime,
                frequency: FreeActionFrequency::Unlimited,
                kind: CardFreeActionKind::BuildStablesWithoutPerson {
                    wood_per_stable: 1,
                    food_per_stable: 1,
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C108 居候 (Layabout): occupation, 0 pts.
        // On play: skip the entire next harvest (field, feeding, breeding).
        CardDefinition {
            use_limit: None,
            id: "C108".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlaySkipPhase {
                phase: SkippablePhase::NextHarvest,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E115 種の下僕 (Seed Servant): occupation, 0 pts.
        // After Grain Seeds -> optional Bake Bread; after Vegetable Seeds -> optional Sow.
        CardDefinition {
            use_limit: None,
            id: "E115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::GrantActionAfterSpace {
                    spaces: vec![Space::GrainSeeds],
                    action: GrantedActionKind::BakeBread,
                    optional: true,
                },
                CardEffect::GrantActionAfterSpace {
                    spaces: vec![Space::VegetableSeeds],
                    action: GrantedActionKind::Sow,
                    optional: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
    ];

    // C140 包装の達人 (Packaging Artist): 3+ player occupation, 0 pts.
    // On play: gain 1 grain. May take Bake Bread instead of Minor Improvement action.
    if players >= 3 {
        cards.push(CardDefinition {
            use_limit: None,
            id: "C140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::ReplaceAction {
                    from: ActionKind::MinorImprovement,
                    to: ActionKind::BakeBread,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        });
    }

    cards
}
