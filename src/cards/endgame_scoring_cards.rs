//! Unimplemented endgame scoring cards (11 cards):
//! - 2+ players: `B039` Loom, `D029` Muck Rake, `D033` Summer House
//! - 3+ players: `A136` Drudgery Reeve, `B133` Village Peasant, `C133` Soldier, `C135` Constable
//! - 4 players:  `D154` Chimney Sweep, `D157` Party Organizer, `E154` Margrave, `E159` Old Miser

use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, HarvestFieldRule, PassiveRule,
    PostPlayDestination, ScoreBonusRule,
};
use crate::model::{Animal, Good, House};

/// Returns the verified endgame-scoring card definitions eligible for `players` players.
/// Kept out of `verified_basic_card_set` to preserve the M6 2-player pool and MCTS digest.
pub fn verified_endgame_scoring_cards(players: usize) -> Vec<CardDefinition> {
    let mut cards = vec![
        // B039 機織り機 (Loom): Minor Improvement, 1 VP, Req: 2 Occupations, Cost: 2 wood.
        // Field phase: 1/4/7+ sheep -> 1/2/3 food. Scoring: +1 bonus point per 3 sheep.
        CardDefinition {
            use_limit: None,
            id: "B039".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::AnimalCountThresholds {
                        animal: Animal::Sheep,
                        thresholds: [1, 4, 7],
                        amounts: [1, 2, 3],
                    },
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SheepTriplets,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D029 畜糞用くまで (Muck Rake): Minor Improvement, 0 VP, Cost: 1 wood.
        // Scoring: +1 bonus point for each animal species (sheep, boar, cattle) kept in
        // exactly 1 unfenced stable (max 3 points).
        CardDefinition {
            use_limit: None,
            id: "D029".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::SpeciesInSingleUnfencedStable,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D033 避暑地の別荘 (Summer House): Minor Improvement, 0 VP, Req: Wood house,
        // Cost: 3 wood + 1 stone. Scoring: if living in a stone house, +2 bonus points per
        // unused farmyard space orthogonally adjacent to a room.
        CardDefinition {
            use_limit: None,
            id: "D033".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3), (Good::Stone, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactHouse(House::Wood),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedSpacesAdjacentToRoomInStoneHouse,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
    ];

    if players >= 3 {
        cards.extend([
            // A136 監督官 (Drudgery Reeve): Occupation, 0 VP, 3+ players.
            // On play: 3/6/9 complete rounds remaining -> 2/3/4 wood (single tier).
            // Scoring (all players): 1+/2+/3+ of each building resource -> 1/3/5 bonus points.
            CardDefinition {
                use_limit: None,
                id: "A136".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::OnPlayGainByRemainingRounds {
                        good: Good::Wood,
                        rows: vec![(3, 2), (6, 3), (9, 4)],
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::AllBuildingResourcesThresholds,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
            // B133 村の農婦 (Village Peasant): Occupation, 0 VP, 3+ players.
            // Start of scoring: gain vegetables equal to min(majors, minors, occupations).
            CardDefinition {
                use_limit: None,
                id: "B133".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::StartOfScoringVegetablesByMinCardTriplet,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            // C133 兵士 (Soldier): Occupation, 0 VP, 3+ players.
            // Scoring: +1 bonus point per stone+wood pair in supply; resources scored here
            // cannot score elsewhere (optimal allocation against Joinery).
            CardDefinition {
                use_limit: None,
                id: "C133".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::WoodStonePairs,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            // C135 村長 (Constable): Occupation, 0 VP, 3+ players.
            // On play: 1/3/6/9 complete rounds remaining -> 1/2/3/4 wood (single tier).
            // Scoring (all players): each player with zero negative points gets +3 bonus points.
            CardDefinition {
                use_limit: None,
                id: "C135".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::OnPlayGainByRemainingRounds {
                        good: Good::Wood,
                        rows: vec![(1, 1), (3, 2), (6, 3), (9, 4)],
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::NoNegativePointsAllPlayers,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]);
    }

    if players >= 4 {
        cards.extend([
            // D154 煙突掃除人 (Chimney Sweep): Occupation, 0 VP, 4 players.
            // Passive: renovating to stone costs 2 stone less.
            // Scoring: +1 bonus point per OTHER player living in a stone house.
            CardDefinition {
                use_limit: None,
                id: "D154".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::Passive {
                        rule: PassiveRule::StoneRenovationDiscount(2),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::OtherPlayersInStoneHouse,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
            // D157 パーティー主催者 (Party Organizer): Occupation, 0 VP, 4 players.
            // Trigger: once per game, when the next other player reaches 5 people (not
            // retroactive), gain 8 food. Scoring: +3 bonus points if ONLY owner has 5 people.
            CardDefinition {
                use_limit: None,
                id: "D157".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::AfterOtherPlayerReachesFivePeople {
                        good: Good::Food,
                        amount: 8,
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::SoleFivePeople,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
            // E154 辺境伯 (Margrave): Occupation, 0 VP, 4 players.
            // Once already living in a stone house: +2 food each time any player renovates.
            // Scoring: if owner lives in a stone house, +1 bonus point per player in wood/clay.
            CardDefinition {
                use_limit: None,
                id: "E154".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::AfterAnyRenovationIfStoneHouse {
                        good: Good::Food,
                        amount: 2,
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::WoodOrClayHousePlayersIfStoneHouse,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
            // E159 老いた守銭奴 (Old Miser): Occupation, 0 VP, 4 players.
            // Passive: each family member requires 1 less food in feeding phase.
            // Scoring: family members worth 2 points each instead of 3.
            CardDefinition {
                use_limit: None,
                id: "E159".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::Passive {
                        rule: PassiveRule::FeedingDiscountPerPerson(1),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::FamilyWorthTwoInsteadOfThree,
                    },
                ],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]);
    }

    cards
}
