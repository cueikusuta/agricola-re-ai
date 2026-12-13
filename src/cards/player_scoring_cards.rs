//! Cards powered by the unified B6 player-targeting, cross-player aggregation,
//! and extended scoring foundation (`src/player_scoring.rs`).
//!
//! Registered into `default_registry()` via `src/registry.rs` (kept separate
//! from `verified_basic_card_set` so the 55-card M6 baseline and MCTS digest
//! remain unchanged).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ScoreBonusRule,
};
use crate::model::{Animal, Good, Space};
use crate::player_scoring::{
    CrossPlayerScoringBonus, PlayerChoiceOption, PlayerMetric, PlayerSelector, RoundingMode,
    ScoringFormula, TargetedGoodGrant, TriggerActorScope,
};

/// Single-tier remaining-rounds wood grant helper (3/6/9 -> 2/3/4 wood).
fn remaining_rounds_wood_3_6_9() -> Vec<CardEffect> {
    vec![
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 9,
            good: Good::Wood,
            amount: 4,
        },
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 6,
            good: Good::Wood,
            amount: 3,
        },
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 3,
            good: Good::Wood,
            amount: 2,
        },
    ]
}

/// Single-tier remaining-rounds wood grant helper (1/3/6/9 -> 1/2/3/4 wood).
fn remaining_rounds_wood_1_3_6_9() -> Vec<CardEffect> {
    vec![
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 9,
            good: Good::Wood,
            amount: 4,
        },
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 6,
            good: Good::Wood,
            amount: 3,
        },
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 3,
            good: Good::Wood,
            amount: 2,
        },
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds: 1,
            good: Good::Wood,
            amount: 1,
        },
    ]
}

/// Cards implemented on top of the B6 (V12 + V06) foundation:
/// - `B035` 装蹄刀 (Hook Knife): player-count sheep threshold -> +2 bonus points
/// - `B136` 執事 (House Steward): remaining rounds wood + all-tied-most rooms -> +3 bonus points
/// - `C134` 牛の王子 (Cow Prince): +1 bonus point per farmyard space holding >= 1 cattle
/// - `C136` 牧場長 (Ranch Provost): remaining rounds wood + all-tied-most single-pasture capacity -> +3 bonus points
/// - `D031` 貯蔵部屋 (Storeroom): 0.5 bonus point (rounded up) per grain+vegetable pair (supply + fields)
/// - `D132` 隠れ農夫 (Hide Farmer): pay 1 food per unused farm space at scoring to negate its -1 VP penalty
/// - `D135` 園芸事務長 (Gardening Head Official): remaining rounds wood + all-tied-most vegetables on fields -> +2 bonus points
/// - `D136` 家畜活動家 (Animal Activist): remaining rounds wood + all-tied-most fenced stables -> +2 bonus points
/// - `E135` ピクルス作り (Pickler): remaining rounds wood + all-tied-most total vegetables -> +2 bonus points
/// - `E160` 海藻集め (Kelp Gatherer): when another player uses Fishing, acting player gains 1 food and owner gains 1 vegetable
/// - `E167` 酪農家 (Dairy Crier): on play, each player (in turn order) chooses 2 sheep or 2 food; owner also gains 1 cattle
pub fn verified_player_scoring_cards() -> Vec<CardDefinition> {
    let mut b136_effects = vec![CardEffect::Prerequisite {
        rule: CardRequirement::MinimumPlayers(3),
    }];
    b136_effects.extend(remaining_rounds_wood_1_3_6_9());
    b136_effects.push(CardEffect::EndGameBonus {
        rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
            target: PlayerSelector::AllTiedMost {
                metric: PlayerMetric::Rooms,
                require_positive: true,
            },
            formula: ScoringFormula::Flat { points: 3 },
        }),
    });

    let mut c136_effects = vec![CardEffect::Prerequisite {
        rule: CardRequirement::MinimumPlayers(3),
    }];
    c136_effects.extend(remaining_rounds_wood_3_6_9());
    c136_effects.push(CardEffect::EndGameBonus {
        rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
            target: PlayerSelector::AllTiedMost {
                metric: PlayerMetric::MaxSinglePastureCapacity,
                require_positive: true,
            },
            formula: ScoringFormula::Flat { points: 3 },
        }),
    });

    let mut d135_effects = vec![CardEffect::Prerequisite {
        rule: CardRequirement::MinimumPlayers(3),
    }];
    d135_effects.extend(remaining_rounds_wood_3_6_9());
    d135_effects.push(CardEffect::EndGameBonus {
        rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
            target: PlayerSelector::AllTiedMost {
                metric: PlayerMetric::VegetablesOnFields,
                require_positive: true,
            },
            formula: ScoringFormula::Flat { points: 2 },
        }),
    });

    let mut d136_effects = vec![CardEffect::Prerequisite {
        rule: CardRequirement::MinimumPlayers(3),
    }];
    d136_effects.extend(remaining_rounds_wood_3_6_9());
    d136_effects.push(CardEffect::EndGameBonus {
        rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
            target: PlayerSelector::AllTiedMost {
                metric: PlayerMetric::FencedStables,
                require_positive: true,
            },
            formula: ScoringFormula::Flat { points: 2 },
        }),
    });

    let mut e135_effects = remaining_rounds_wood_3_6_9();
    e135_effects.push(CardEffect::EndGameBonus {
        rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
            target: PlayerSelector::AllTiedMost {
                metric: PlayerMetric::TotalVegetables,
                require_positive: true,
            },
            formula: ScoringFormula::Flat { points: 2 },
        }),
    });

    vec![
        // B035 装蹄刀 (Hook Knife): cost 1 wood, 0 VP; at scoring, +2 bonus points
        // if sheep >= threshold (1p:9, 2p:8, 3p:7, 4p:6, 5p:5, 6p:5).
        CardDefinition {
            use_limit: None,
            id: "B035".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
                    target: PlayerSelector::Owner,
                    formula: ScoringFormula::PlayerCountThresholdBonus {
                        metric: PlayerMetric::AnimalCount(Animal::Sheep),
                        thresholds_1_to_6: [9, 8, 7, 6, 5, 5],
                        points: 2,
                    },
                }),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B136 執事 (House Steward): 3+ players; on play wood 1/2/3/4 for 1/3/6/9
        // complete rounds left; at scoring, each player tied for most rooms gets +3.
        CardDefinition {
            use_limit: None,
            id: "B136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: b136_effects,
            post_play: PostPlayDestination::PlayedArea,
        },
        // C134 牛の王子 (Cow Prince): 3+ players; at scoring, +1 bonus point per
        // farmyard space (including rooms) holding at least 1 cattle.
        CardDefinition {
            use_limit: None,
            id: "C134".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
                        target: PlayerSelector::Owner,
                        formula: ScoringFormula::PerMetric {
                            metric: PlayerMetric::FarmSpacesWithCattle,
                            multiplier: 1,
                            divisor: 1,
                            rounding: RoundingMode::Floor,
                            cap: None,
                        },
                    }),
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C136 牧場長 (Ranch Provost): 3+ players; on play wood 2/3/4 for 3/6/9
        // complete rounds left; at scoring, each player tied for highest single-pasture
        // capacity gets +3.
        CardDefinition {
            use_limit: None,
            id: "C136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: c136_effects,
            post_play: PostPlayDestination::PlayedArea,
        },
        // D031 貯蔵部屋 (Storeroom): cost 1 wood + 2 stone, 1 VP; at scoring,
        // 0.5 bonus point (rounded up) per grain+vegetable pair (supply + fields).
        CardDefinition {
            use_limit: None,
            id: "D031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Stone, 2)],
            points: 1,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
                    target: PlayerSelector::Owner,
                    formula: ScoringFormula::PerMetric {
                        metric: PlayerMetric::GrainVegetablePairs,
                        multiplier: 1,
                        divisor: 2,
                        rounding: RoundingMode::Ceil,
                        cap: None,
                    },
                }),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D132 隠れ農夫 (Hide Farmer): 3+ players; at scoring, pay 1 food per unused
        // farmyard space to negate its -1 VP penalty (never yields positive VP).
        CardDefinition {
            use_limit: None,
            id: "D132".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CrossPlayerBonus(CrossPlayerScoringBonus {
                        target: PlayerSelector::Owner,
                        formula: ScoringFormula::NegateUnusedSpacePenaltyWithFood {
                            food_per_space: 1,
                        },
                    }),
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D135 園芸事務長 (Gardening Head Official): 3+ players; on play wood 2/3/4
        // for 3/6/9 complete rounds left; at scoring, each player tied for most
        // vegetables on fields gets +2.
        CardDefinition {
            use_limit: None,
            id: "D135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: d135_effects,
            post_play: PostPlayDestination::PlayedArea,
        },
        // D136 家畜活動家 (Animal Activist): 3+ players; on play wood 2/3/4 for
        // 3/6/9 complete rounds left; at scoring, each player tied for most
        // fenced stables gets +2.
        CardDefinition {
            use_limit: None,
            id: "D136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: d136_effects,
            post_play: PostPlayDestination::PlayedArea,
        },
        // E135 ピクルス作り (Pickler): on play wood 2/3/4 for 3/6/9 complete rounds
        // left; at scoring, each player tied for most total vegetables gets +2.
        CardDefinition {
            use_limit: None,
            id: "E135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: e135_effects,
            post_play: PostPlayDestination::PlayedArea,
        },
        // E160 海藻集め (Kelp Gatherer): whenever another player uses Fishing,
        // that acting player gains 1 extra food and the card owner gains 1 vegetable.
        CardDefinition {
            use_limit: None,
            id: "E160".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerTargetedGain {
                space: Space::Fishing,
                actor_scope: TriggerActorScope::OtherPlayerOnly,
                grants: vec![
                    TargetedGoodGrant {
                        target: PlayerSelector::ActingPlayer,
                        good: Good::Food,
                        amount: 1,
                    },
                    TargetedGoodGrant {
                        target: PlayerSelector::Owner,
                        good: Good::Vegetable,
                        amount: 1,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E167 酪農家 (Dairy Crier): on play, each player (including owner, in turn order
        // from active player) chooses 2 sheep or 2 food; owner also gains 1 cattle.
        CardDefinition {
            use_limit: None,
            id: "E167".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayAffectedPlayerChoice {
                target: PlayerSelector::AllPlayers,
                options: vec![
                    PlayerChoiceOption::GainGood {
                        good: Good::Food,
                        amount: 2,
                    },
                    PlayerChoiceOption::GainAnimal {
                        animal: Animal::Sheep,
                        amount: 2,
                    },
                ],
                owner_extra_animal: Some((Animal::Cattle, 1)),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
    ]
}
