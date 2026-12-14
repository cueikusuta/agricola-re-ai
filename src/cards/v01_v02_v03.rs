//! Cards implemented via the unified B1 (V01 + V02 + V03) event, condition,
//! and space-reference foundation.
//!
//! Each card here had ONLY V01/V02/V03 blockers in
//! `docs/needs-resolution-vocabulary-gap-summary.md`, was not already
//! implemented on `main`, and was not touched by any active open PR.

use super::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::event_foundation::{
    CompareOp, ConditionExpr, CountSource, EventAction, EventRuleSpec, EventTiming, QuantityExpr,
    SpaceSelector, TriggerActorScope, TriggerFrequency,
};
use crate::model::{Animal, Good, House, Space};

fn rule(spec: EventRuleSpec) -> CardEffect {
    CardEffect::EventRule(Box::new(spec))
}

/// All 25 cards unlocked by the unified V01 + V02 + V03 foundation.
pub fn verified_v01_v02_v03_cards() -> Vec<CardDefinition> {
    vec![
        // B004 薪の山 (Wood Pile): gain 1 wood per own person standing on an accumulation space.
        CardDefinition {
            use_limit: None,
            id: "B004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::OnPlay,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerPlay,
                condition: ConditionExpr::Always,
                action: EventAction::GainResource {
                    good: Good::Wood,
                    amount: QuantityExpr::Count(CountSource::OwnPersonsOnSpaces(
                        SpaceSelector::AnyAccumulation,
                    )),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B052 成育農場 (Growing Farm): cost 2 clay + 1 reed, 2 VP; prereq pasture spaces >= completed rounds;
        // on play gain food equal to current round.
        CardDefinition {
            use_limit: None,
            id: "B052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2), (Good::Reed, 1)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureSpacesAtLeastCompletedRounds,
                },
                rule(EventRuleSpec {
                    timing: EventTiming::OnPlay,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerPlay,
                    condition: ConditionExpr::Always,
                    action: EventAction::GainResource {
                        good: Good::Food,
                        amount: QuantityExpr::Count(CountSource::CurrentRound),
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B124 整地人 (Trimmer): once per work phase, when building fences that enclose >=1 new pasture space, gain 2 stone.
        CardDefinition {
            use_limit: None,
            id: "B124".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterFenceBuild,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerWorkPhase,
                condition: ConditionExpr::NewPastureCreated { min_spaces: 1 },
                action: EventAction::GainResource {
                    good: Good::Stone,
                    amount: QuantityExpr::Const(2),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B140 農場労働者 (Farmyard Worker): at end of work phase, if >=1 good was newly placed on farmyard, gain 2 food.
        CardDefinition {
            use_limit: None,
            id: "B140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterWorkPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerRound,
                condition: ConditionExpr::Compare {
                    left: QuantityExpr::Count(CountSource::FarmyardGoodsPlacedThisPhase),
                    op: CompareOp::Gte,
                    right: QuantityExpr::Const(1),
                },
                action: EventAction::GainResource {
                    good: Good::Food,
                    amount: QuantityExpr::Const(2),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C020 もぐら鋤 (Mole Plow): cost 3 wood + 1 food, playable round >= 9;
        // after using Farmland or Cultivation, plow 1 additional field.
        CardDefinition {
            use_limit: None,
            id: "C020".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3), (Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumRound(9),
                },
                rule(EventRuleSpec {
                    timing: EventTiming::AfterWorkerSpace,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::WorkerSpaceMatches(SpaceSelector::AnyOf(vec![
                        Space::Farmland,
                        Space::Cultivation,
                    ])),
                    action: EventAction::PlowField { amount: 1 },
                    optional: true,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C053 三つ足やかん (Gypsy's Crock): cost 2 clay, 1 VP;
        // after cooking conversion of exactly 2 goods at once, gain 1 extra food.
        CardDefinition {
            use_limit: None,
            id: "C053".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2)],
            points: 1,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterCookingConversion,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::Compare {
                    left: QuantityExpr::Count(CountSource::EventCookingGoodsConverted),
                    op: CompareOp::Eq,
                    right: QuantityExpr::Const(2),
                },
                action: EventAction::GainResource {
                    good: Good::Food,
                    amount: QuantityExpr::Const(1),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C071 液体肥料 (Slurry): in harvest breeding phase, if >=2 animal types bred, may sow empty fields.
        CardDefinition {
            use_limit: None,
            id: "C071".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::HarvestBreedingPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerHarvest,
                condition: ConditionExpr::Compare {
                    left: QuantityExpr::Count(CountSource::EventAnimalTypesBred),
                    op: CompareOp::Gte,
                    right: QuantityExpr::Const(2),
                },
                action: EventAction::SowEmptyFields {
                    max_fields: QuantityExpr::Count(CountSource::EmptyFields),
                },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C100 使用人頭 (Butler): if played in round <= 11 and at end scoring rooms > family members, +4 points.
        CardDefinition {
            use_limit: None,
            id: "C100".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::EndScoring,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerGame,
                condition: ConditionExpr::And(vec![
                    ConditionExpr::Compare {
                        left: QuantityExpr::Count(CountSource::CardPlayedRound),
                        op: CompareOp::Lte,
                        right: QuantityExpr::Const(11),
                    },
                    ConditionExpr::Compare {
                        left: QuantityExpr::Count(CountSource::Rooms),
                        op: CompareOp::Gt,
                        right: QuantityExpr::Count(CountSource::FamilyMembers),
                    },
                ]),
                action: EventAction::GainPoints {
                    amount: QuantityExpr::Const(4),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C110 自家醸造師 (Home Brewer): after each harvest's field phase, once per harvest may turn 1 grain into 3 food.
        CardDefinition {
            use_limit: None,
            id: "C110".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterFieldPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerHarvest,
                condition: ConditionExpr::Always,
                action: EventAction::OptionalExchange {
                    give_good: Some(Good::Grain),
                    give_animal: None,
                    give_amount: 1,
                    receive_good: Some(Good::Food),
                    receive_amount: 3,
                    receive_points: 0,
                    place_paid_on_space: false,
                },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C145 森林評論家 (Forest Reviewer): whenever any player uses Grove or Forest while the other is occupied, gain 1 reed.
        CardDefinition {
            use_limit: None,
            id: "C145".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterWorkerSpace,
                actor_scope: TriggerActorScope::AnyPlayer,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::And(vec![
                    ConditionExpr::WorkerSpaceMatches(SpaceSelector::AnyOf(vec![
                        Space::Grove,
                        Space::Forest,
                    ])),
                    ConditionExpr::OtherOfPairOccupied(Space::Grove, Space::Forest),
                ]),
                action: EventAction::GainResource {
                    good: Good::Reed,
                    amount: QuantityExpr::Const(1),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C149 資材再生業者 (Resource Recycler): whenever another player renovates to stone,
        // if owner lives in a clay house, may pay 2 food to build 1 clay room.
        CardDefinition {
            use_limit: None,
            id: "C149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterRenovation,
                actor_scope: TriggerActorScope::OtherPlayerOnly,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::And(vec![
                    ConditionExpr::RenovationTargetIs(House::Stone),
                    ConditionExpr::HouseIs(House::Clay),
                ]),
                action: EventAction::OptionalBuildClayRoomForFood { food_cost: 2 },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D076 生活保護 (Social Benefits): cost 1 reed, prereq <= 1 occupation, passes left;
        // after each harvest's feeding phase, if food == 0, gain 1 wood and 1 clay.
        CardDefinition {
            use_limit: None,
            id: "D076".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(1),
                },
                CardEffect::PostPlayPassLeft,
                rule(EventRuleSpec {
                    timing: EventTiming::HarvestFeedingEnd,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerHarvest,
                    condition: ConditionExpr::Compare {
                        left: QuantityExpr::Count(CountSource::Resource(Good::Food)),
                        op: CompareOp::Eq,
                        right: QuantityExpr::Const(0),
                    },
                    action: EventAction::Sequence(vec![
                        EventAction::GainResource {
                            good: Good::Wood,
                            amount: QuantityExpr::Const(1),
                        },
                        EventAction::GainResource {
                            good: Good::Clay,
                            amount: QuantityExpr::Const(1),
                        },
                    ]),
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // D077 再生レンガ (Recycled Brick): cost 1 food, prereq >= 3 occupations, passes left;
        // whenever any player renovates to stone, gain 1 clay per renovated room.
        CardDefinition {
            use_limit: None,
            id: "D077".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::PostPlayPassLeft,
                rule(EventRuleSpec {
                    timing: EventTiming::AfterRenovation,
                    actor_scope: TriggerActorScope::AnyPlayer,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::RenovationTargetIs(House::Stone),
                    action: EventAction::GainResource {
                        good: Good::Clay,
                        amount: QuantityExpr::Count(CountSource::EventRoomsRenovated),
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // D098 交渉使節 (Transactor): just before final harvest (round 14), take all building resources on board accumulations.
        CardDefinition {
            use_limit: None,
            id: "D098".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::BeforeFinalHarvest,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerGame,
                condition: ConditionExpr::Always,
                action: EventAction::TakeAllFromAccumulations {
                    selector: SpaceSelector::AnyBuildingResourceAccumulation,
                    goods: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D101 菓子職人 (Sugar Baker): after using Grain Utilization, may pay 1 food (placed on that space) for 1 point.
        CardDefinition {
            use_limit: None,
            id: "D101".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterWorkerSpace,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::WorkerSpaceMatches(SpaceSelector::Exact(
                    Space::GrainUtilization,
                )),
                action: EventAction::OptionalExchange {
                    give_good: Some(Good::Food),
                    give_animal: None,
                    give_amount: 1,
                    receive_good: None,
                    receive_amount: 0,
                    receive_points: 1,
                    place_paid_on_space: true,
                },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D110 養魚家 (Fish Farmer): when using Reed Bank (Fishing>=1), Clay Pit (Fishing>=2),
        // or Forest (Fishing>=3), gain 2 food.
        CardDefinition {
            use_limit: None,
            id: "D110".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                rule(EventRuleSpec {
                    timing: EventTiming::AfterWorkerSpace,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::And(vec![
                        ConditionExpr::WorkerSpaceMatches(SpaceSelector::Exact(Space::ReedBank)),
                        ConditionExpr::Compare {
                            left: QuantityExpr::Count(CountSource::AccumulationAmount {
                                selector: SpaceSelector::Exact(Space::Fishing),
                                good: Some(Good::Food),
                            }),
                            op: CompareOp::Gte,
                            right: QuantityExpr::Const(1),
                        },
                    ]),
                    action: EventAction::GainResource {
                        good: Good::Food,
                        amount: QuantityExpr::Const(2),
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::AfterWorkerSpace,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::And(vec![
                        ConditionExpr::WorkerSpaceMatches(SpaceSelector::Exact(Space::ClayPit)),
                        ConditionExpr::Compare {
                            left: QuantityExpr::Count(CountSource::AccumulationAmount {
                                selector: SpaceSelector::Exact(Space::Fishing),
                                good: Some(Good::Food),
                            }),
                            op: CompareOp::Gte,
                            right: QuantityExpr::Const(2),
                        },
                    ]),
                    action: EventAction::GainResource {
                        good: Good::Food,
                        amount: QuantityExpr::Const(2),
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::AfterWorkerSpace,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::And(vec![
                        ConditionExpr::WorkerSpaceMatches(SpaceSelector::Exact(Space::Forest)),
                        ConditionExpr::Compare {
                            left: QuantityExpr::Count(CountSource::AccumulationAmount {
                                selector: SpaceSelector::Exact(Space::Fishing),
                                good: Some(Good::Food),
                            }),
                            op: CompareOp::Gte,
                            right: QuantityExpr::Const(3),
                        },
                    ]),
                    action: EventAction::GainResource {
                        good: Good::Food,
                        amount: QuantityExpr::Const(2),
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D115 飼い葉の栽培人 (Fodder Planter): during harvest breeding phase, per baby animal gained may sow 1 empty field.
        CardDefinition {
            use_limit: None,
            id: "D115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::HarvestBreedingPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerHarvest,
                condition: ConditionExpr::Compare {
                    left: QuantityExpr::Count(CountSource::EventBabyAnimalsGained),
                    op: CompareOp::Gte,
                    right: QuantityExpr::Const(1),
                },
                action: EventAction::SowEmptyFields {
                    max_fields: QuantityExpr::Count(CountSource::EventBabyAnimalsGained),
                },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D142 じゃがいも植え (Potato Planter): at end of work phase, if owner occupies Clay Pit and Reed Bank is free
        // (or vice versa), gain 1 vegetable.
        CardDefinition {
            use_limit: None,
            id: "D142".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterWorkPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerRound,
                condition: ConditionExpr::Or(vec![
                    ConditionExpr::And(vec![
                        ConditionExpr::SpaceOccupied {
                            selector: SpaceSelector::Exact(Space::ClayPit),
                            by_owner: Some(true),
                        },
                        ConditionExpr::Not(Box::new(ConditionExpr::SpaceOccupied {
                            selector: SpaceSelector::Exact(Space::ReedBank),
                            by_owner: None,
                        })),
                    ]),
                    ConditionExpr::And(vec![
                        ConditionExpr::SpaceOccupied {
                            selector: SpaceSelector::Exact(Space::ReedBank),
                            by_owner: Some(true),
                        },
                        ConditionExpr::Not(Box::new(ConditionExpr::SpaceOccupied {
                            selector: SpaceSelector::Exact(Space::ClayPit),
                            by_owner: None,
                        })),
                    ]),
                ]),
                action: EventAction::GainResource {
                    good: Good::Vegetable,
                    amount: QuantityExpr::Const(1),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E053 ボアスピア (Boar Spear): cost 1 wood + 1 stone, 1 VP;
        // whenever gaining a wild boar outside harvest breeding, may convert 1 boar to 4 food.
        CardDefinition {
            use_limit: None,
            id: "E053".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
            points: 1,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterGoodGain,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::And(vec![
                    ConditionExpr::EventAnimalIs(Animal::Boar),
                    ConditionExpr::EventNotFromHarvestBreeding,
                ]),
                action: EventAction::OptionalExchange {
                    give_good: None,
                    give_animal: Some(Animal::Boar),
                    give_amount: 1,
                    receive_good: Some(Good::Food),
                    receive_amount: 4,
                    receive_points: 0,
                    place_paid_on_space: false,
                },
                optional: true,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E065 お布施袋 (Almsbag): prereq 0 occupations; on play gain floor(completed_rounds / 2) grain.
        CardDefinition {
            use_limit: None,
            id: "E065".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                rule(EventRuleSpec {
                    timing: EventTiming::OnPlay,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerPlay,
                    condition: ConditionExpr::Always,
                    action: EventAction::GainResource {
                        good: Good::Grain,
                        amount: QuantityExpr::FloorDiv(
                            Box::new(QuantityExpr::Count(CountSource::CompletedRounds)),
                            2,
                        ),
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E105 開拓者 (Pioneer): on play and before each use of the most recently revealed round space,
        // gain 1 building resource of choice and 1 food.
        CardDefinition {
            use_limit: None,
            id: "E105".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                rule(EventRuleSpec {
                    timing: EventTiming::OnPlay,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerPlay,
                    condition: ConditionExpr::Always,
                    action: EventAction::GainChoiceBuildingResource {
                        amount: 1,
                        also_food: 1,
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::BeforeWorkerPlacement,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::Unlimited,
                    condition: ConditionExpr::WorkerSpaceMatches(
                        SpaceSelector::MostRecentlyRevealedRoundSpace,
                    ),
                    action: EventAction::GainChoiceBuildingResource {
                        amount: 1,
                        also_food: 1,
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E114 物置小屋作り (Shed Builder): 1st/2nd stable built -> 1 grain each; 3rd/4th -> 1 vegetable each.
        CardDefinition {
            use_limit: None,
            id: "E114".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                rule(EventRuleSpec {
                    timing: EventTiming::AfterStableConstruction,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerGame,
                    condition: ConditionExpr::StableOrdinalBuilt {
                        values: vec![1],
                        is_last: false,
                    },
                    action: EventAction::GainResource {
                        good: Good::Grain,
                        amount: QuantityExpr::Const(1),
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::AfterStableConstruction,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerGame,
                    condition: ConditionExpr::StableOrdinalBuilt {
                        values: vec![2],
                        is_last: false,
                    },
                    action: EventAction::GainResource {
                        good: Good::Grain,
                        amount: QuantityExpr::Const(1),
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::AfterStableConstruction,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerGame,
                    condition: ConditionExpr::StableOrdinalBuilt {
                        values: vec![3],
                        is_last: false,
                    },
                    action: EventAction::GainResource {
                        good: Good::Vegetable,
                        amount: QuantityExpr::Const(1),
                    },
                    optional: false,
                }),
                rule(EventRuleSpec {
                    timing: EventTiming::AfterStableConstruction,
                    actor_scope: TriggerActorScope::OwnerOnly,
                    frequency: TriggerFrequency::OncePerGame,
                    condition: ConditionExpr::StableOrdinalBuilt {
                        values: vec![4],
                        is_last: false,
                    },
                    action: EventAction::GainResource {
                        good: Good::Vegetable,
                        amount: QuantityExpr::Const(1),
                    },
                    optional: false,
                }),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E157 使用権利人 (Usufructuary): if this is owner's 1st occupation, gain min(7, all other occupations in play) food.
        CardDefinition {
            use_limit: None,
            id: "E157".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::OnPlay,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerPlay,
                condition: ConditionExpr::Compare {
                    left: QuantityExpr::Count(CountSource::Occupations),
                    op: CompareOp::Eq,
                    right: QuantityExpr::Const(1),
                },
                action: EventAction::GainResource {
                    good: Good::Food,
                    amount: QuantityExpr::Min(
                        Box::new(QuantityExpr::Count(
                            CountSource::AllOccupationsInPlayExcludingSelf,
                        )),
                        Box::new(QuantityExpr::Const(7)),
                    ),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E158 石材保管人 (Stone Custodian): at end of each work phase, gain 1 food per stone accumulation space holding stone.
        CardDefinition {
            use_limit: None,
            id: "E158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterWorkPhase,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::OncePerRound,
                condition: ConditionExpr::Always,
                action: EventAction::GainResource {
                    good: Good::Food,
                    amount: QuantityExpr::Count(CountSource::SpacesWithGoodsCount {
                        selector: SpaceSelector::AnyStoneAccumulation,
                        good: Some(Good::Stone),
                        min_amount: 1,
                    }),
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E163 女パトロン (Patroness): each occupation played from hand after this card grants 1 building resource of choice.
        CardDefinition {
            use_limit: None,
            id: "E163".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![rule(EventRuleSpec {
                timing: EventTiming::AfterOccupation,
                actor_scope: TriggerActorScope::OwnerOnly,
                frequency: TriggerFrequency::Unlimited,
                condition: ConditionExpr::OccupationPlayedFromHand {
                    after_this_card: true,
                },
                action: EventAction::GainChoiceBuildingResource {
                    amount: 1,
                    also_food: 0,
                },
                optional: false,
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
    ]
}
