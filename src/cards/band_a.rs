//! A-deck band card definitions.
use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, FeedingExchangeOption, HarvestFieldRule,
    RoundEndCondition, RoundSpacePlacementTrigger, RoundSpaceSchedule, ScoreBonusRule,
};
use crate::cards::CountKind;
use crate::model::Improvement;
use crate::model::{Animal, Good, Space};

/// A-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki; A099 p=3326,
/// A101 p=3324, A106 p=3319, A117 p=3308, A155 p=3270). Kept out of the A/B two-player
/// preset, same as the C/D/E band pools.
/// A020 畝立て鋤 (Double-Turn Plow): playable only through round 5 (the
/// printed cost schedule covers rounds 1-5; BGA wiki condition column
/// 「ラウンド3(5)かその前に出す」), paying grain 1 through round 3 and
/// grain 1 + food 1 in rounds 4-5 (`DynamicCost::RoundScaled`), then
/// plowing up to 2 fields. `adjacent: true` — a plowed field touches the
/// existing farm layout (no printed exception, unlike C017).
pub fn a020_double_turn_plow() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A020".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::DynamicCost(crate::cards::DynamicCost::RoundScaled {
                base: vec![(Good::Grain, 1)],
                extra_from_round: 4,
                extra: vec![(Good::Food, 1)],
            }),
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundAtMost(5),
            },
            CardEffect::OnPlayPlowField {
                fields: 2,
                adjacent: true,
                vegetable_only: false,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// A054 信用貸し (Credit): gain 5 food on play; at the end of each round
/// that does not end with a harvest, pay 1 food or take a begging marker
/// (`RoundEndPayOrBegging`, deterministic pay-else-begging). Printed
/// prerequisite: at most 3 occupations played.
pub fn a054_credit() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A054".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(3),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            },
            CardEffect::RoundEndPayOrBegging {
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

pub fn verified_band_a_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        // A099 放牧人 (Fellow Grazer): 2 bonus points per pasture covering at
        // least 3 farm cells at scoring time.
        CardDefinition {
            use_limit: None,
            id: "A099".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::LargePastures,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A126 熟練職人 (Master Workman): immediately before using an action
        // space in rounds 1-4, gain 1 of a round-specific resource
        // (1=wood, 2=clay, 3=reed, 4=stone). One `BeforeWorkerSpaceGain`
        // effect per round reuses the existing pre-action gain foundation.
        CardDefinition {
            use_limit: None,
            id: "A126".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::BeforeWorkerSpaceGain {
                    rounds: vec![1],
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::BeforeWorkerSpaceGain {
                    rounds: vec![2],
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::BeforeWorkerSpaceGain {
                    rounds: vec![3],
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::BeforeWorkerSpaceGain {
                    rounds: vec![4],
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A101 調理器具商 (Cookery Outfitter): 1 bonus point per cooking
        // improvement at scoring time.
        CardDefinition {
            use_limit: None,
            id: "A101".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CookingImprovements,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A104 木材収穫者 (Wood Harvester): each harvest field phase, 1 wood
        // per wood accumulation space (Space::accumulation() is Good::Wood:
        // Forest/Copse/Grove) holding exactly 2 wood, and 1 food per such
        // space holding 3 or more. The counts come from the public
        // accumulation map threaded read-only into the harvest dispatcher;
        // nothing is consumed. Spec: data/bga-card-specs/A104.json
        // (wood_accumulation_spaces_with_exactly_2 / ..._at_least_3),
        // cost/prereq none, 0 points.
        CardDefinition {
            use_limit: None,
            id: "A104".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::WoodAccumExactlyTwo,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::WoodAccumThreeOrMore,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A106 液肥散布人 (Slurry Spreader): per field whose last grain is
        // harvested this field phase 2 food, per field whose last vegetable
        // is harvested 1 food.
        CardDefinition {
            use_limit: None,
            id: "A106".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::LastGrainTaken,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::LastVegetableTaken,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A112 大鎌使い (Scythe Worker): gain 1 grain when playing this card;
        // in each field phase gain 1 extra grain per growing grain field (the
        // dispatcher runs before crops are removed, so the count equals the
        // grain the fields yield this phase). Spec: data/bga-card-specs/
        // A112.json (on_play grain 1 + harvest_field_phase grain per grain
        // field), cost/prereq none, 0 points.
        CardDefinition {
            use_limit: None,
            id: "A112".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::GrainFieldsGrowing,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A117 木材調達人 (Wood Carrier): 1 wood per improvement already in
        // front of the owner when playing this card.
        CardDefinition {
            use_limit: None,
            id: "A117".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerImprovementPlayed {
                good: Good::Wood,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A155 奇術師 (Conjurer): after worker placed on traveling_players,
        // gain 1 wood and 1 grain. Only available at 4 players.
        a020_double_turn_plow(),
        a054_credit(),
        CardDefinition {
            use_limit: None,
            id: "A155".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                gain(Space::TravelingPlayers, Good::Wood, 1),
                gain(Space::TravelingPlayers, Good::Grain, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A109 小商人 (Small Trader): when an improvement is played from hand
        // via a Major or Minor Improvement action, gain 3 food.
        CardDefinition {
            use_limit: None,
            id: "A109".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterImprovementPlayedGain {
                good: Good::Food,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A153 豚持ち (Pig Owner): after any animal acquisition, if the owner
        // has at least 5 wild boars, +3 bonus points. Once per game.
        // Spec eligibility (data/bga-card-specs/A153.json) is 4 players only;
        // encoded as `MinimumPlayers(4)`, the same pattern A155/A143 use.
        CardDefinition {
            use_limit: None,
            id: "A153".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterAnimalAcquisitionBonusPoints {
                    animal: Animal::Boar,
                    threshold: 5,
                    points: 3,
                    food: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A008 食材かご (Food Basket): cost 1 reed; prerequisites 2 occupations and
        // 2 improvements in front; on play gain 1 grain and 1 vegetable.
        CardDefinition {
            use_limit: None,
            id: "A008".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumImprovements(2),
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A140 ショベル運搬人 (Shovel Bearer): after using ClayPit, food equal
        // to the clay left on Hollow; after using Hollow, food equal to the
        // clay left on ClayPit (the printed card pays the OTHER accumulation's
        // clay count; agricola.cloudfree.jp ?p=3285). The amount is dynamic,
        // read from the public accumulations at resolution time. Only
        // available at 3+ players.
        CardDefinition {
            use_limit: None,
            id: "A140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerGainOtherAccumulationFood {
                    space: Space::ClayPit,
                    good: Good::Food,
                },
                CardEffect::AfterWorkerGainOtherAccumulationFood {
                    space: Space::Hollow,
                    good: Good::Food,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A135 家畜官 (Animal Reeve): on play, gain wood based on remaining
        // rounds (1->1, 3->2, 6->3, 9->4); at scoring, 1/3/5 points for
        // 2+/3+/4+ of EACH animal type (sheep, boar, cattle). Only available
        // at 3+ players (MinimumPlayers(3) guard).
        CardDefinition {
            use_limit: None,
            id: "A135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 1,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 3,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 6,
                    good: Good::Wood,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 9,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::AllAnimalThresholds,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A066 餌皿 (Feeding Dish): cost 1 wood, no prerequisites, 0 points.
        // After using a sheep/pig/cattle market while already keeping that
        // animal type, gain 1 grain. Snapshot is after_event: animals taken
        // at that same market count. One variant per market fixes the
        // space→animal mapping; the effect targets the card owner only.
        CardDefinition {
            use_limit: None,
            id: "A066".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::SheepMarket,
                    animal: Animal::Sheep,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::PigMarket,
                    animal: Animal::Boar,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainIfOwnsAnimal {
                    space: Space::CattleMarket,
                    animal: Animal::Cattle,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A052 手投げ斧 (Throwing Axe): cost 1 wood, no prerequisites, 0 points.
        // After using a wood accumulation space (Forest/Copse/Grove) while the
        // Pig Market holds at least 1 boar, gain 2 food. One effect per space
        // fixes the space gate; the handler reads the animal-market ledger
        // (pig_market) threaded through DispatchContext by the after-worker
        // dispatcher. Available at all player counts.
        CardDefinition {
            use_limit: None,
            id: "A052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Forest,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Copse,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                    space: Space::Grove,
                    accumulation: Space::PigMarket,
                    min: 1,
                    good: Good::Food,
                    amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A068 アスパラガスの贈り物 (Asparagus Gift): no cost, no bonus points.
        // Play precondition: at least one empty (plowed, unplanted, stoneless)
        // field. Each time the owner builds a number of fences equal to or
        // greater than the current round, gain 1 vegetable. The printed
        // number is the count built by that fence-building action (not the
        // standing fence total), and the trigger is the fence build itself:
        // Fencing and FarmRedevelopment fence building both fire
        // (spec data/bga-card-specs/A068.json).
        CardDefinition {
            use_limit: None,
            id: "A068".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumEmptyFields(1),
                },
                CardEffect::AfterWorkerGainIfFencesAtLeastRound {
                    space: Space::Fencing,
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A062 樽詰ビール (Beer Keg): cost 1 wood, 0 printed points; in each
        // feeding phase the owner may exchange 1/2/3 grain for 3 food and
        // 0/1/2 bonus points (BGA spec A062, harvest_feeding optional exchange).
        CardDefinition {
            use_limit: None,
            id: "A062".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 2)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 1,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Grain, 3)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 2,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A002 移動耕作 (Shifting Cultivation): minor improvement, 2 food, no
        // prerequisite, 0 points; on play plow 1 field (adjacency as with the
        // Farmland action). agricola.cloudfree.jp ?p=3423: "すぐに畑を1つ耕す。
        // このカードはあなたの前に置かずに、あなたの左隣のプレイヤーの手札に
        // 入れる。" The spec's post_play destination (left_neighbor_hand) has
        // no engine counterpart in this chapter — the engine keeps played
        // cards in the played area, so only the plow effect applies here.
        CardDefinition {
            use_limit: None,
            id: "A002".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayPlowField {
                fields: 1,
                adjacent: true,
                vegetable_only: false,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A091 焼畑農家 (Slash-and-Burn Farmer): after using a wood accumulation
        // space (Forest, Copse), may pay 3 food to plow 1 field
        // (agricola.cloudfree.jp; spec A091, bga_checked).
        CardDefinition {
            use_limit: None,
            id: "A091".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpaceOptionalPlow {
                spaces: vec![Space::Forest, Space::Copse],
                amount: 1,
                cost: Some((Good::Food, 3)),
                requires_occupied_space: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A003 ペーパーナイフ (Paper Knife): minor improvement, 1 wood, 0 points;
        // pick up to 3 random occupations from hand and play 1 free; pass left.
        // agricola.cloudfree.jp ?p=3422
        CardDefinition {
            use_limit: None,
            id: "A003".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayPickAndPlayOccupation { sample_size: 3 }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A006 納屋 (Storage Barn): minor improvement, 0 cost, 0 points;
        // for each owned Well/Joinery/Pottery/Basketmaker's Workshop gain 1
        // stone/wood/clay/reed; pass left. agricola.cloudfree.jp ?p=3419
        CardDefinition {
            use_limit: None,
            id: "A006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerMatchingImprovement {
                pairs: vec![
                    (Improvement::Well, Good::Stone),
                    (Improvement::Joinery, Good::Wood),
                    (Improvement::Pottery, Good::Clay),
                    (Improvement::Basketry, Good::Reed),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A007 園芸用ナイフ (Gardener's Knife): minor improvement, 1 wood, 0 points;
        // gain 1 food per grain field and 1 grain per vegetable field; pass left.
        // agricola.cloudfree.jp ?p=3418
        CardDefinition {
            use_limit: None,
            id: "A007".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::GrainFields,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::VegetableFields,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // A031 担保 (Debt Security): minor improvement, cost 2 food, 0 points,
        // no prerequisite; at scoring, 1 bonus point per major improvement
        // owned, capped at unused farmyard spaces (agricola.cloudfree.jp ?p=3394).
        CardDefinition {
            use_limit: None,
            id: "A031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::MajorImprovementsCappedByUnusedFarmyardSpaces,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A168 動物訓練士 (Animal Teacher) — 4p occupation:
        // Immediately after each time you use a "Lessons" action space (on
        // turns after this card was played), you may buy 1 sheep/wild boar/cattle
        // for 0/1/2 food.
        CardDefinition {
            use_limit: None,
            id: "A168".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::SpendResource {
                trigger: crate::cards::SpendTrigger::AfterWorkerSpaces {
                    spaces: vec![Space::Lessons, Space::ExtraLessons],
                },
                optional: true,
                options: vec![
                    crate::cards::SpendOption {
                        costs: vec![],
                        reward: crate::cards::SpendReward::Animal {
                            animal: Animal::Sheep,
                            amount: 1,
                            requires_capacity: false,
                        },
                    },
                    crate::cards::SpendOption {
                        costs: vec![crate::cards::ResourceSpend {
                            good: Good::Food,
                            amount: 1,
                            destination: crate::cards::SpendDestination::Supply,
                        }],
                        reward: crate::cards::SpendReward::Animal {
                            animal: Animal::Boar,
                            amount: 1,
                            requires_capacity: false,
                        },
                    },
                    crate::cards::SpendOption {
                        costs: vec![crate::cards::ResourceSpend {
                            good: Good::Food,
                            amount: 2,
                            destination: crate::cards::SpendDestination::Supply,
                        }],
                        reward: crate::cards::SpendReward::Animal {
                            animal: Animal::Cattle,
                            amount: 1,
                            requires_capacity: false,
                        },
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A047 格子垣 (Trellises): minor improvement, cost 1 wood, 0 VP, no prerequisite.
        // Immediately place 1 food on each of the next round spaces, up to the number
        // of fences you have built (capped at round 14).
        CardDefinition {
            id: "A047".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                schedule: crate::cards::RoundSpaceSchedule::DynamicNextRounds {
                    count: crate::cards::RoundSpaceCountSource::Fences,
                    item: crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                },
                once_per_game: false,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A045 防火用水池 (Fire Protection Pond): after the owner's first
        // renovation, place 1 food on each of the next 6 round spaces. The
        // renovation trigger is shared with A120; once_per_game prevents a
        // second renovation from scheduling the goods again.
        CardDefinition {
            id: "A045".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: RoundSpacePlacementTrigger::AfterRenovation,
                schedule: RoundSpaceSchedule::NextRounds {
                    count: 6,
                    item: crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                },
                once_per_game: true,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A120 粘土の小屋職人 (Clay Hut Builder): after the owner's first
        // renovation, place 2 clay on each of the next 5 round spaces and
        // collect them at those round starts.
        CardDefinition {
            id: "A120".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            // The scheduled delivery itself grants the clay at each target
            // round start, so no separate round-start gain is registered (that
            // would double-grant).
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: RoundSpacePlacementTrigger::AfterRenovation,
                schedule: RoundSpaceSchedule::NextRounds {
                    count: 5,
                    item: crate::model::RoundSpaceItem::Good {
                        good: Good::Clay,
                        amount: 2,
                    },
                },
                once_per_game: true,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A141 カブ農家 (Turnip Farmer): at the start of the returning-home
        // phase, gain 1 vegetable if both Day Laborer and Grain Seeds were
        // occupied this round. The engine resolves this at round end while the
        // round's occupancy is still recorded.
        CardDefinition {
            id: "A141".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::RoundEndGain {
                good: Good::Vegetable,
                amount: 1,
                condition: RoundEndCondition::SpacesOccupied {
                    spaces: vec![Space::DayLaborer, Space::GrainSeeds],
                },
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A014 大工の金槌 (Carpenter's Hammer): minor improvement, cost 1 wood, 0 VP.
        // Each time you build at least 2 wood/clay/stone rooms at once, get a
        // total discount of 2 reed plus 2 wood / 3 clay / 4 stone.
        CardDefinition {
            id: "A014".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: crate::cards::PassiveRule::MultiRoomBuildDiscount(
                    crate::cards::MultiRoomBuildDiscount {
                        min_rooms: 2,
                        reed_discount: 2,
                        wood_discount: 2,
                        clay_discount: 3,
                        stone_discount: 4,
                    },
                ),
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A093 ベッド造り (Bed Maker): occupation, 0 VP.
        // Each time you add rooms to your house, you may pay 1 wood and 1 grain
        // to immediately take a room-requiring Family Growth action (at most once
        // per room-building event, BGA bug #98124).
        CardDefinition {
            id: "A093".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterRoomConstructionFamilyGrowth {
                cost: vec![(Good::Wood, 1), (Good::Grain, 1)],
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A111 壁装飾人 (Wall Builder): occupation, 0 VP.
        // Each time you build at least 1 room, place 1 food on each of the next
        // 4 round spaces; collect all placed food at each marked round start.
        CardDefinition {
            id: "A111".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: RoundSpacePlacementTrigger::AfterRoomConstruction,
                schedule: RoundSpaceSchedule::NextRounds {
                    count: 4,
                    item: crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                },
                once_per_game: false,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod verified_band_a_tests {
    use super::super::*;
    use crate::model::{Improvement, Pasture};

    #[test]
    fn a099_two_points_per_large_pasture() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A099".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 2マス牧場は対象外。
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![1, 2],
            animal: None,
            quantity: 0,
        });
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 3マス以上の牧場1つにつき2点。
        p.pastures[0].cells.push(3);
        assert_eq!(end_game_bonus(&set, &p), 2);
        p.pastures.push(Pasture {
            id: 2,
            cells: vec![10, 11, 12, 13],
            animal: None,
            quantity: 0,
        });
        assert_eq!(end_game_bonus(&set, &p), 4);
    }

    #[test]
    fn a101_one_point_per_cooking_improvement() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A101".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        // かまど系は対象、窯やその他は対象外。
        p.improvements.push(Improvement::Fireplace2);
        p.improvements.push(Improvement::Hearth4);
        p.improvements.push(Improvement::ClayOven);
        p.improvements.push(Improvement::Well);
        assert_eq!(end_game_bonus(&set, &p), 2);
    }

    #[test]
    fn a106_food_per_last_crop_harvested() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A106".into());
        // 最後の1つを収穫する畑がない場合は得ない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        // 最後の小麦1畑→2、最後の野菜1畑→1。
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 3);
        // 残り1の小麦/野菜が無くなれば発動しない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn a117_wood_per_improvement_in_front() {
        let mut set = CardSet {
            definitions: verified_band_a_cards(),
        };
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor1".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 5;
        assert_eq!(improvement_count_in_front(&set, &p), 0);
        p.played_cards.push("minor1".into());
        p.improvements.push(Improvement::Well);
        assert_eq!(improvement_count_in_front(&set, &p), 2);
        play(
            &set,
            &mut vec!["A117".into()],
            &mut p,
            "A117",
            CardKind::Occupation,
            0,
            0,
        )
        .unwrap();
        // 進歩2つにつき木2。
        assert_eq!(p.supply.wood, 7);
        // A117自体（職業）はカウントされない。
        p.played_cards.push("A117".into());
        assert_eq!(improvement_count_in_front(&set, &p), 2);
    }

    #[test]
    fn band_a_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in ["A099", "A101", "A106", "A117", "A140", "A155", "A002"] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn a155_gains_wood_and_grain_on_traveling_players() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A155".into());
        after_worker(&set, &mut p, Space::TravelingPlayers).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 0);
        // Multiple uses accumulate.
        after_worker(&set, &mut p, Space::TravelingPlayers).unwrap();
        assert_eq!(p.supply.wood, 2);
        assert_eq!(p.supply.grain, 2);
    }

    #[test]
    fn a155_not_triggered_by_other_spaces() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A155".into());
        after_worker(&set, &mut p, Space::Forest).unwrap();
        after_worker(&set, &mut p, Space::ClayPit).unwrap();
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.grain, 0);
    }

    #[test]
    fn a155_requires_four_players() {
        // Card has MinimumPlayers(4) prerequisite.
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let card = set.definition("A155").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                }
            )
        });
        assert!(
            has_min_players,
            "A155 should have MinimumPlayers(4) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 0, 0),
            "A155 should be playable via can_play"
        );
    }

    #[test]
    fn a008_grain_vegetable_fixed_with_prereqs() {
        let mut set = CardSet {
            definitions: verified_band_a_cards(),
        };
        // Add a dummy minor improvement for counting
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "minor1".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        // Test 1: prerequisite fails with 0 occupations
        let mut p = Player::new(0, 5); // 5 food for reed cost
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well); // 1 base improvement
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1, // reed cost
            0,
        );
        assert!(result.is_err(), "Should fail with 0 occupations");

        // Test 2: prerequisite fails with 1 occupation
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.played_cards.push("A117".into()); // 1 occupation
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            0,
        );
        assert!(result.is_err(), "Should fail with 1 occupation");

        // Test 3: prerequisite fails with 2 occupations but <2 improvements
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well); // only 1 improvement (base)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into()); // 2 occupations
        assert_eq!(improvement_count_in_front(&set, &p), 1); // base only
        let result = play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            0,
        );
        assert!(
            result.is_err(),
            "Should fail with 2 occupations but <2 improvements"
        );

        // Test 4: prerequisite passes with 2 occupations and 2 improvements (base + 1 minor)
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.improvements.push(Improvement::Fireplace2); // 2 improvements (base + 1 minor)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into()); // 2 occupations
        assert_eq!(improvement_count_in_front(&set, &p), 2);
        play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // Fixed 1 grain + 1 vegetable regardless of improvement count
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);

        // Test 5: with more improvements, still fixed 1 grain + 1 vegetable
        p = Player::new(0, 5);
        p.supply.reed = 1;
        p.improvements.push(Improvement::Well);
        p.improvements.push(Improvement::Fireplace2);
        p.improvements.push(Improvement::Hearth4); // 3 improvements (base + 2 minors)
        p.played_cards.push("A117".into());
        p.played_cards.push("A101".into());
        assert_eq!(improvement_count_in_front(&set, &p), 3);
        play(
            &set,
            &mut vec!["A008".into()],
            &mut p,
            "A008",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        // Still fixed 1 grain + 1 vegetable
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);
    }

    #[test]
    fn a002_plows_one_field_adjacent_required() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2); // 2 food for cost
                                       // No fields yet, should plow first field (cell 1)
        play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 1, "A002 should plow 1 field");
        // Field should be adjacent to existing (first field is always valid)
        assert!(matches!(
            p.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
        // Cost paid
        assert_eq!(p.supply.food, 0);
        // Card moved to played
        assert_eq!(p.played_cards, vec!["A002"]);
    }

    #[test]
    fn a002_adjacent_enforced_no_isolated_field() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2);
        // Pre-place a field at cell 5 (isolated)
        p.farm[5].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        // Play A002 - should plow adjacent to cell 5 (cell 4 or 6)
        play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 2);
        // New field must be adjacent to cell 5
        let new_field_pos = p
            .farm
            .iter()
            .enumerate()
            .find(|(i, c)| {
                *i != 5
                    && matches!(
                        c.tile,
                        Tile::Field {
                            crop: None,
                            remaining: 0
                        }
                    )
            })
            .map(|(i, _)| i)
            .expect("new field should exist");
        assert!(
            matches!(new_field_pos, 4 | 6),
            "A002 new field must be adjacent to existing field"
        );
    }

    #[test]
    fn a002_fails_when_no_empty_adjacent_cell() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut hand = vec!["A002".into()];
        let mut p = Player::new(0, 2);
        // Fill all cells adjacent to any possible field position
        // Simpler: just fill all 15 farm cells with non-field content
        for cell in &mut p.farm[1..] {
            cell.tile = Tile::Pasture { id: 0 };
        }
        // Now no empty cell exists for plowing
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "A002",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(
            result.is_err(),
            "A002 should fail when no empty cell available"
        );
    }

    #[test]
    fn a031_normal_and_capped_by_unused_farmyard_spaces() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let fill_to_unused = |p: &mut Player, target_unused: usize| {
            // Starter farm has rooms at indices 0 and 5 (13 empty cells).
            let mut empty_seen = 0usize;
            for cell in &mut p.farm {
                if matches!(cell.tile, Tile::Empty) {
                    if empty_seen < target_unused {
                        empty_seen += 1;
                    } else {
                        cell.tile = Tile::Field {
                            crop: None,
                            remaining: 0,
                        };
                    }
                }
            }
        };

        // A031-normal: 3 major improvements, 5 unused spaces -> +3 bonus pts.
        let mut p = Player::new(0, 0);
        p.played_cards.push("A031".into());
        p.improvements.push(Improvement::Fireplace2);
        p.improvements.push(Improvement::ClayOven);
        p.improvements.push(Improvement::Well);
        fill_to_unused(&mut p, 5);
        assert_eq!(end_game_bonus(&set, &p), 3);
        let base = crate::score::score(&p);
        let full = crate::score::score_with_cards(&p, &set);
        assert_eq!(full.categories.get("card_bonus"), Some(&3));
        assert_eq!(full.total, base.total + 3);

        // A031-capped: 5 major improvements, 2 unused spaces -> +2 bonus pts.
        let mut p_cap = Player::new(0, 0);
        p_cap.played_cards.push("A031".into());
        p_cap.improvements.push(Improvement::Fireplace2);
        p_cap.improvements.push(Improvement::Hearth4);
        p_cap.improvements.push(Improvement::ClayOven);
        p_cap.improvements.push(Improvement::StoneOven);
        p_cap.improvements.push(Improvement::Well);
        fill_to_unused(&mut p_cap, 2);
        assert_eq!(end_game_bonus(&set, &p_cap), 2);

        // Unfenced stable on an empty cell counts as used, reducing the cap.
        let first_empty = p_cap
            .farm
            .iter()
            .position(|c| matches!(c.tile, Tile::Empty) && !c.stable)
            .unwrap();
        p_cap.farm[first_empty].stable = true;
        assert_eq!(end_game_bonus(&set, &p_cap), 1);

        // Zero major improvements (even with minor improvements played) -> 0.
        let mut p_zero_maj = Player::new(0, 0);
        p_zero_maj.played_cards.push("A031".into());
        p_zero_maj.played_cards.push("A062".into());
        assert_eq!(end_game_bonus(&set, &p_zero_maj), 0);

        // Zero unused spaces -> 0.
        let mut p_full = Player::new(0, 0);
        p_full.played_cards.push("A031".into());
        p_full.improvements = vec![Improvement::Fireplace2, Improvement::Well];
        fill_to_unused(&mut p_full, 0);
        assert_eq!(end_game_bonus(&set, &p_full), 0);
    }

    #[test]
    fn a031_legal_play_on_production_path_and_serde_roundtrip() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let rule = ScoreBonusRule::MajorImprovementsCappedByUnusedFarmyardSpaces;
        let json = serde_json::to_string(&rule).unwrap();
        let expected_json = "\"major_improvements_capped_by_unused_farmyard_spaces\"";
        assert_eq!(json, expected_json);
        let decoded: ScoreBonusRule = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, rule);

        let a031 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A031")
            .expect("A031 must exist in verified_band_a_cards");
        let mut defs = vec![a031];
        let mut hand0 = vec!["A031".to_owned()];
        let mut hand1 = Vec::new();
        for i in 0..13 {
            let id = format!("M8X{i}");
            defs.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if hand0.len() < 7 {
                hand0.push(id);
            } else {
                hand1.push(id);
            }
        }
        for i in 0..14 {
            let id = format!("O8X{i}");
            defs.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                hand0.push(id);
            } else {
                hand1.push(id);
            }
        }
        let set = CardSet { definitions: defs };
        let hands = vec![hand0, hand1];

        // Cost check: 1 food must be rejected.
        let mut game_low = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            hands.clone(),
        )
        .unwrap();
        game_low.public.players[0].supply.food = 1;
        let play_a031 = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A031".into(),
            },
        };
        assert!(game_low.apply(play_a031.clone()).is_err());

        // Succeeds with 2 food and scores major improvements capped by unused.
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            hands,
        )
        .unwrap();
        game.public.players[0].supply.food = 2;
        game.public.players[0].improvements = vec![Improvement::Well, Improvement::Joinery];
        game.apply(play_a031).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.card_points, 0);
        assert!(owner.played_cards.iter().any(|c| c == "A031"));
        let scored = crate::score::score_with_cards(owner, &set);
        assert_eq!(scored.categories.get("card_bonus"), Some(&2));
    }
}
