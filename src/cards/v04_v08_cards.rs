//! V08 (extended play costs) and V04 (cost substitution & exchanges) card definitions.
//!
//! Covers the 17 cards whose sole remaining blocker was the unified cost/exchange
//! engine (`crate::cost_exchange`):
//! - V08 (13): A004, A009, A020, A064, B036, C040, C044, D083, E002, E021, E030, E047, E048
//! - V04 (4):  C062, D088, D113, E106
//!
//! Kept out of `verified_basic_card_set` (same as `verified_band_*_cards`), and
//! registered into `default_registry()` / `card_set_full_catalog()`.

use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, HarvestFieldRule, PassiveRule,
    PostPlayDestination, RoundSpaceTargets,
};
use crate::cost_exchange::{
    CookingBakingModifier, CostExpr, CostModifier, CostScope, GainItem, LastUnitOverride,
    PaymentItem, QuantityExpr, QuantitySource, RateEntry, RateTable, RoundCostBand, SubstituteRule,
};
use crate::model::{Animal, Good, House, RoundSpacePayload, Space};

pub fn verified_v04_v08_cards() -> Vec<CardDefinition> {
    vec![
        // A004 幅木 (Baseboards): OR cost 2 food OR 1 grain; gain 1 wood per room,
        // plus 1 extra wood if rooms > family; pass to left neighbor.
        CardDefinition {
            use_limit: None,
            id: "A004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlayCost(CostExpr::OneOf(vec![
                    CostExpr::fixed_goods(&[(Good::Food, 2)]),
                    CostExpr::fixed_goods(&[(Good::Grain, 1)]),
                ])),
                CardEffect::OnPlayGainPerRoomWithExcessBonus {
                    good: Good::Wood,
                    per_room: 1,
                    excess_bonus: 1,
                },
            ],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // A009 子供の動物市場 (Young Animal Market): non-resource cost 1 sheep;
        // gain 1 cattle; pass to left neighbor.
        CardDefinition {
            use_limit: None,
            id: "A009".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlayCost(CostExpr::Item(PaymentItem::Animal {
                    animal: Animal::Sheep,
                    amount: 1,
                })),
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Cattle,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // A020 畝立て鋤 (Double-Turn Plow): round-dependent cost
        // (R1-3: 1 grain; R4-5: 1 grain + 1 food; R6+: unplayable); plow up to 2 fields.
        CardDefinition {
            use_limit: None,
            id: "A020".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlayCost(CostExpr::ByRound(vec![
                    RoundCostBand {
                        min_round: 1,
                        max_round: 3,
                        cost: CostExpr::fixed_goods(&[(Good::Grain, 1)]),
                    },
                    RoundCostBand {
                        min_round: 4,
                        max_round: 5,
                        cost: CostExpr::AllOf(vec![
                            CostExpr::fixed_goods(&[(Good::Grain, 1)]),
                            CostExpr::fixed_goods(&[(Good::Food, 1)]),
                        ]),
                    },
                ])),
                CardEffect::OnPlayPlowField {
                    fields: 2,
                    adjacent: true,
                    vegetable_only: false,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // A064 大麦製粉機 (Barley Mill): OR cost (1 wood + 4 clay) OR 2 stone, 1 pt;
        // each harvest field phase gain 1 food per harvested grain field.
        CardDefinition {
            use_limit: None,
            id: "A064".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::PlayCost(CostExpr::OneOf(vec![
                    CostExpr::AllOf(vec![
                        CostExpr::fixed_goods(&[(Good::Wood, 1)]),
                        CostExpr::fixed_goods(&[(Good::Clay, 4)]),
                    ]),
                    CostExpr::fixed_goods(&[(Good::Stone, 2)]),
                ])),
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B036 ガラスビン (Bottles): dynamic cost (1 clay + 1 food) per family member,
        // 4 pts; pass to left neighbor.
        CardDefinition {
            use_limit: None,
            id: "B036".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 4,
            effects: vec![CardEffect::PlayCost(CostExpr::AllOf(vec![
                CostExpr::Item(PaymentItem::Good {
                    good: Good::Clay,
                    amount: QuantityExpr::Source(QuantitySource::FamilyCount),
                }),
                CostExpr::Item(PaymentItem::Good {
                    good: Good::Food,
                    amount: QuantityExpr::Source(QuantitySource::FamilyCount),
                }),
            ]))],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C040 ズタ袋 (Canvas Sack): prereq 0 occupations; OR cost 1 grain OR 1 reed, 1 pt;
        // if paid grain -> +1 vegetable, if paid reed -> +4 wood.
        CardDefinition {
            use_limit: None,
            id: "C040".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::PlayCost(CostExpr::OneOf(vec![
                    CostExpr::fixed_goods(&[(Good::Grain, 1)]),
                    CostExpr::fixed_goods(&[(Good::Reed, 1)]),
                ])),
                CardEffect::OnPlayByCostOption {
                    options: vec![
                        vec![GainItem::Good {
                            good: Good::Vegetable,
                            amount: 1,
                        }],
                        vec![GainItem::Good {
                            good: Good::Wood,
                            amount: 4,
                        }],
                    ],
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C044 鶏小屋 (Chicken Coop): compound OR cost (2 wood OR 2 clay) + 1 reed, 1 pt;
        // place 1 food on each of the next 8 round spaces and collect at start of those rounds.
        CardDefinition {
            use_limit: None,
            id: "C044".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::PlayCost(CostExpr::AllOf(vec![
                    CostExpr::OneOf(vec![
                        CostExpr::fixed_goods(&[(Good::Wood, 2)]),
                        CostExpr::fixed_goods(&[(Good::Clay, 2)]),
                    ]),
                    CostExpr::fixed_goods(&[(Good::Reed, 1)]),
                ])),
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5, 6, 7, 8]),
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C062 調理場の拡張 (Cooking Hearth Extension): cost 2 clay; each harvest,
        // once per owned cooking improvement, double food from cooking 1 animal or vegetable.
        CardDefinition {
            use_limit: None,
            id: "C062".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2)],
            points: 0,
            effects: vec![CardEffect::CookingBakingModifier(
                CookingBakingModifier::CookingDoubleOncePerImprovement {
                    applicable_animals: true,
                    applicable_vegetable: true,
                },
            )],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D083 残飯 (Pigswill): OR cost 2 food OR 1 grain; after Fencing gain 1 wild boar.
        CardDefinition {
            use_limit: None,
            id: "D083".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlayCost(CostExpr::OneOf(vec![
                    CostExpr::fixed_goods(&[(Good::Food, 2)]),
                    CostExpr::fixed_goods(&[(Good::Grain, 1)]),
                ])),
                CardEffect::AfterWorkerGainAnimal {
                    space: Space::Fencing,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D088 石臼職人 (Millwright): occupation; on play +1 grain; passive substitute up to
        // 2 building resources with 1 grain each on fence/stable/room/renovation.
        CardDefinition {
            use_limit: None,
            id: "D088".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::CostModifier(CostModifier::Substitute(SubstituteRule {
                    scope: CostScope::FenceStableRoomRenovation,
                    from_goods: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
                    to_good: Good::Grain,
                    ratio_from: 1,
                    ratio_to: 1,
                    max_total: Some(2),
                    max_per_good_type: None,
                    once_per_build: false,
                })),
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D113 食料商人 (Food Merchant): occupation; harvest field phase, per grain harvested
        // may pay 3 food for 1 vegetable (last grain harvested from a field costs 2 food).
        CardDefinition {
            use_limit: None,
            id: "D113".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldRateTableExchange {
                table: RateTable {
                    rates: vec![RateEntry {
                        give: PaymentItem::Good {
                            good: Good::Food,
                            amount: QuantityExpr::Fixed(3),
                        },
                        receive: vec![GainItem::Good {
                            good: Good::Vegetable,
                            amount: 1,
                        }],
                        points: 0,
                    }],
                    shared_cap: Some(QuantityExpr::Source(QuantitySource::HarvestedGrainCount)),
                    max_distinct_types: None,
                    last_unit_override: Some(LastUnitOverride {
                        rate_index: 0,
                        override_give: PaymentItem::Good {
                            good: Good::Food,
                            amount: QuantityExpr::Fixed(2),
                        },
                        override_receive: vec![GainItem::Good {
                            good: Good::Vegetable,
                            amount: 1,
                        }],
                    }),
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E002 改築資材 (Renovation Materials): prereq wood house; cost 3 clay + 1 reed;
        // renovate from wood house to clay house for free; pass to left neighbor.
        CardDefinition {
            use_limit: None,
            id: "E002".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 3), (Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(House::Wood),
                },
                CardEffect::OnPlayRenovateFree { to: House::Clay },
            ],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // E021 羊皮の絨毯 (Sheep Rug): prereq >= 4 sheep; non-resource cost 1 sheep, 1 pt;
        // all Wish for Children spaces available even when occupied by another player.
        CardDefinition {
            use_limit: None,
            id: "E021".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Sheep,
                        number: 4,
                    },
                },
                CardEffect::PlayCost(CostExpr::Item(PaymentItem::Animal {
                    animal: Animal::Sheep,
                    amount: 1,
                })),
                CardEffect::Passive {
                    rule: PassiveRule::IgnoreWishForChildrenOccupation,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E030 子供のおもちゃ (Child's Toy): prereq family == 2 (adults only);
        // OR cost 1 wood OR 1 clay, 2 pts; newborns require 2 food in harvest feeding.
        CardDefinition {
            use_limit: None,
            id: "E030".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::FamilyExactAdultsOnly(2),
                },
                CardEffect::PlayCost(CostExpr::OneOf(vec![
                    CostExpr::fixed_goods(&[(Good::Wood, 1)]),
                    CostExpr::fixed_goods(&[(Good::Clay, 1)]),
                ])),
                CardEffect::Passive {
                    rule: PassiveRule::NewbornFoodCost(2),
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E047 樹液採取器 (Syrup Tap): cost 1 wood + 1 stone, 1 pt; whenever gaining wood
        // from an action space, place 1 food on the next round space and collect it then.
        CardDefinition {
            use_limit: None,
            id: "E047".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
            points: 1,
            effects: vec![
                CardEffect::AfterWoodGainScheduleFoodNextRound { amount: 1 },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E048 町役場 (Town Hall): cost 2 wood + 2 clay, 2 pts; harvest feeding phase
        // gain 1 food in a clay house or 2 food in a stone house.
        CardDefinition {
            use_limit: None,
            id: "E048".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2), (Good::Clay, 2)],
            points: 2,
            effects: vec![CardEffect::HarvestFeedingHouseBonus {
                clay_food: 1,
                stone_food: 2,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E106 急ぎの売り手 (Emergency Seller): occupation; on play, convert up to family
        // count building resources to food (wood/clay -> 2 food, reed/stone -> 3 food).
        CardDefinition {
            use_limit: None,
            id: "E106".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayRateTableExchange {
                table: RateTable {
                    rates: vec![
                        RateEntry {
                            give: PaymentItem::Good {
                                good: Good::Wood,
                                amount: QuantityExpr::Fixed(1),
                            },
                            receive: vec![GainItem::Good {
                                good: Good::Food,
                                amount: 2,
                            }],
                            points: 0,
                        },
                        RateEntry {
                            give: PaymentItem::Good {
                                good: Good::Clay,
                                amount: QuantityExpr::Fixed(1),
                            },
                            receive: vec![GainItem::Good {
                                good: Good::Food,
                                amount: 2,
                            }],
                            points: 0,
                        },
                        RateEntry {
                            give: PaymentItem::Good {
                                good: Good::Reed,
                                amount: QuantityExpr::Fixed(1),
                            },
                            receive: vec![GainItem::Good {
                                good: Good::Food,
                                amount: 3,
                            }],
                            points: 0,
                        },
                        RateEntry {
                            give: PaymentItem::Good {
                                good: Good::Stone,
                                amount: QuantityExpr::Fixed(1),
                            },
                            receive: vec![GainItem::Good {
                                good: Good::Food,
                                amount: 3,
                            }],
                            points: 0,
                        },
                    ],
                    shared_cap: Some(QuantityExpr::Source(QuantitySource::FamilyCount)),
                    max_distinct_types: None,
                    last_unit_override: None,
                },
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
    ]
}
