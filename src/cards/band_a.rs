//! A-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect, CardKind,
    CardRequirement, FeedingExchangeOption, HarvestFieldRule, ScoreBonusRule,
};
use crate::model::{Animal, Good, Improvement, Space};

/// A-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki; A099 p=3326,
/// A101 p=3324, A106 p=3319, A117 p=3308, A155 p=3270). Kept out of the A/B two-player
/// preset, same as the C/D/E band pools.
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
        // A161 菜園の世話人 (Patch Caretaker): each time the owner uses an
        // accumulation space, gain 1 vegetable if they already used an
        // accumulation space for the same good earlier this work phase. The
        // 2016 Consul Dirigens eligibility rule makes A161 a 4-player card;
        // cost, prerequisite, and printed points are none/none/0.
        CardDefinition {
            use_limit: None,
            id: "A161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A065 ペレット種子 (Seed Pellets): before each unconditional sow action,
        // gain 1 grain. Minor improvement, 0 points.
        CardDefinition {
            use_limit: None,
            id: "A065".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterSowGain {
                good: Good::Grain,
                amount: 1,
            }],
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
        // A069 大温室 (Large Greenhouse): cost 2 wood, requires 2 occupations,
        // and awards no printed points. On play, schedule one vegetable at
        // offsets +4/+7/+9; the shared round-space collector pays each live
        // marker at its round start, while rounds beyond 14 are discarded.
        CardDefinition {
            use_limit: None,
            id: "A069".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![4, 7, 9]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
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
        // A134 満載畜産家 (Full Farmer): on play gain 1 wood and 1 clay; at the
        // end of the game score 1 point per pasture filled to capacity. Only
        // printed for 3/4 players (spec eligibility "2": "no"), so the
        // trailing MinimumPlayers(3) prerequisite makes this a whole-card
        // requirement that the player-count projection drops at 2 players.
        // Printed points stay 0; the scoring bonus is read from the live final
        // state and never cached into card_points.
        CardDefinition {
            use_limit: None,
            id: "A134".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::FullPastures,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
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
        // A006 納屋 (Storage Barn): minor improvement, no cost, no
        // prerequisite, 0 points. On play, gain 1 of the good paired with each
        // major improvement already built in front of the owner — Well→stone,
        // Joinery→wood, Pottery→clay, Basketmaker's Workshop→reed (printed
        // text anchor in data/bga-card-base-ledger.csv: 「大きい進歩の井戸、
        // 家具製作所、製陶所、カゴ製作所のいずれかがあれば、すぐに石材、木材、
        // レンガ、葦の対応する1つをそれぞれ得る。このカードはあなたの前に置かず、
        // 左隣のプレイヤーの手札に入れる。」; BGA wiki ?p=3419). Each owned
        // pair grants exactly 1 of its good, unowned pairs and other
        // improvements (fireplaces, ovens) grant nothing; the effect is
        // mandatory (spec `optional: false`). The card does not stay in front
        // of the owner: after play it passes to the left neighbour's hand
        // (spec `post_play.destination = "left_neighbor_hand"`, expressed as
        // `post_play: LeftNeighborHand` — the B002/B008-style mechanism that
        // `dispatch_play` resolves). Spec: data/bga-card-specs/A006.json,
        // test contract: data/bga-card-tests/A006.json.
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
        // A107 待ち構え (Catcher): no cost, no prerequisites, 0 bonus points.
        // Each time the owner's 1st/2nd/3rd person of the round is placed on a
        // building-material accumulation space that held EXACTLY 5/4/3 goods
        // before the action took them, gain 1 food (BGA wiki A107 p=3318,
        // cross-checked on the English list). The ordinal travels in
        // `DispatchContext::worker_ordinal` and the pre-placement count in
        // `previous_accumulations`, both threaded by the engine's post-work
        // chain; a dispatch path without them grants nothing.
        CardDefinition {
            use_limit: None,
            id: "A107".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOrdinalAccumulationGain {
                matcher: AccumulationMatcher::BuildingMaterials,
                tiers: vec![
                    (Some(5), vec![(Good::Food, 1)]),
                    (Some(4), vec![(Good::Food, 1)]),
                    (Some(3), vec![(Good::Food, 1)]),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A146 倉庫管理係 (Storehouse Steward): no cost, 0 points. Each time the
        // owner takes EXACTLY 2/3/4/5 food from a food accumulation space, gain
        // 1 stone/reed/clay/wood; 6 or more food grants nothing (BGA wiki A146
        // p=3279 and the English list: "from a food accumulation space"). The
        // pre-placement count equals the amount taken because accumulation
        // spaces pay out everything.
        CardDefinition {
            use_limit: None,
            id: "A146".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::Food,
                mode: AccumulationCountMode::Exact,
                tiers: vec![
                    (2, vec![(Good::Stone, 1)]),
                    (3, vec![(Good::Reed, 1)]),
                    (4, vec![(Good::Clay, 1)]),
                    (5, vec![(Good::Wood, 1)]),
                ],
                bonus_same_good: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A149 塗装美術家 (House Artist): a 4-player occupation with no cost,
        // printed prerequisite, or points. After the owner uses Traveling
        // Players, grant a Build Rooms action with one less reed per room.
        CardDefinition {
            use_limit: None,
            id: "A149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpaceBuildRooms {
                    space: Space::TravelingPlayers,
                    reed_discount_per_room: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A163 熟練建築家 (Building Expert): no cost, 0 points. Each time the
        // owner uses the 「資材市場」 (Resource Market) action space with their
        // 1st/2nd/3rd/4th/5th person, gain 1 wood/clay/reed/stone/stone (BGA
        // wiki A163 p=3262 and the English list). The base ledger and the wiki
        // agree the space is 資材市場 = `Space::ResourceMarket` (the spec JSON's
        // `traveling_players` id is corrected in this PR: 小劇場, not 資材市場,
        // is the engine's `TravelingPlayers`). The Resource Market pays no
        // accumulation, so the tier carries no pre-count condition.
        CardDefinition {
            use_limit: None,
            id: "A163".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOrdinalAccumulationGain {
                matcher: AccumulationMatcher::Space(Space::ResourceMarket),
                tiers: vec![
                    (None, vec![(Good::Wood, 1)]),
                    (None, vec![(Good::Clay, 1)]),
                    (None, vec![(Good::Reed, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                    (None, vec![(Good::Stone, 1)]),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A019 手押し鋤 (Handplow): minor improvement costing 1 wood, 0 points,
        // no prerequisites. On play, place a field tile on the round space
        // five rounds ahead (current round + 5) and take it to plow when that
        // round starts. Source: agricola.cloudfree.jp ?p=3406 (BGA card page
        // referenced by data/bga-card-specs/A019.json): 「現在のラウンドに5を足し、
        // そのラウンドスペースに畑タイルを1枚置く。そのラウンドのはじめにその畑を
        // 自分の農場に置ける。」 The card table of the planning document
        // (wood 1 / rounds=remaining) disagrees with the spec JSON; the spec
        // JSON is the source of truth (recorded human decision, 2026-11-30).
        CardDefinition {
            use_limit: None,
            id: "A019".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![5]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::FieldTile],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A044 池の小屋 (Pond Hut): minor improvement costing 1 wood, 1 printed
        // point, no prerequisites (the source page's 条件 column reads "ちょうど
        // 職業2" while spec JSON records prerequisites: [] — tracked as a
        // spec-side gap, the spec JSON stays the source of truth). On play,
        // place 1 food on each of the next 3 round spaces and gain it when
        // each of those rounds starts. Source: agricola.cloudfree.jp ?p=3381.
        CardDefinition {
            use_limit: None,
            id: "A044".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A047 格子垣 (Trellises): minor improvement costing 1 wood, 0 points,
        // no prerequisites. On play, place 1 food on each of the next round
        // spaces up to the number of fences the owner has ALREADY built (the
        // count is read at play time) and gain each one when its round
        // starts. Source: agricola.cloudfree.jp ?p=3378.
        CardDefinition {
            use_limit: None,
            id: "A047".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::PerFenceBuilt,
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // A084 穀物飼料 (Silage): minor improvement, cost 0, prerequisite 2 fields,
        // 0 points. At the end of each round WITHOUT a harvest, the owner may
        // pay 1 grain (from the supply OR from grain standing in the fields)
        // to breed exactly one eligible species (1 offspring). This is not a
        // breeding phase. The engine resolves the printed "may" greedily: it
        // fires whenever the owner can pay and has at least one breedable species
        // (>=2 animals and room for one more); species are picked in the fixed
        // order sheep -> boar -> cattle. Spec: data/bga-card-specs/A084.json.
        CardDefinition {
            use_limit: None,
            id: "A084".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::SpecialBreed {
                    grain: 1,
                    allow_field_grain: true,
                },
            ],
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
            1,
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
        for id in [
            "A099", "A101", "A106", "A117", "A140", "A155", "A065", "A002", "A006", "A069",
        ] {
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
            can_play(&set, card, &p, 1, 0),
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
            1,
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
            1,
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
            1,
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
            1,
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
            1,
        )
        .unwrap();
        // Still fixed 1 grain + 1 vegetable
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);
    }
    /// Run one completed worker action through the engine's after-worker scan
    /// (the firing point the sow effects are wired to), with the sow payload
    /// the engine would extract for sow spaces.
    fn dispatch_sow_action(
        set: &CardSet,
        p: &mut Player,
        space: Space,
        sow_detail: Option<crate::engine::Detail>,
    ) {
        use crate::pending::PendingDecision;
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0] = std::mem::replace(p, Player::new(0, 0));
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        crate::card_events::dispatch_after_worker(
            set,
            0,
            space,
            sow_detail,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            1,
            0,
            &std::collections::BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &std::collections::BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        *p = std::mem::replace(&mut players[0], Player::new(0, 0));
    }

    fn sow(plantings: Vec<(usize, Crop)>) -> Option<crate::engine::Detail> {
        Some(crate::engine::Detail::Sow {
            plantings: plantings
                .into_iter()
                .map(|(cell, crop)| crate::engine::Plant { cell, crop })
                .collect(),
            bake: 0,
        })
    }

    /// A065 ペレット種子 (Seed Pellets): before each unconditional sow action,
    /// gain 1 grain. The engine fires it from the after-worker scan of sow
    /// spaces when the sow detail confirms an unconditional sow (no bake),
    /// which is the spec-equivalent realization documented in the PR body.
    #[test]
    fn a065_grain_per_unconditional_sow() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A065".into());
        p.supply.grain = 2;
        p.supply.vegetable = 2;
        // Sow 1 grain on GrainSeeds: unconditional sow -> 1 grain
        dispatch_sow_action(&set, &mut p, Space::GrainSeeds, sow(vec![(1, Crop::Grain)]));
        assert_eq!(p.supply.grain, 3); // 2 + 1
                                       // Sow 1 vegetable on VegetableSeeds: unconditional sow -> 1 grain
        dispatch_sow_action(
            &set,
            &mut p,
            Space::VegetableSeeds,
            sow(vec![(2, Crop::Vegetable)]),
        );
        assert_eq!(p.supply.grain, 4); // 3 + 1
                                       // Verify card definition
        let card = set.definition("A065").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        matches!(
            card.effects[0],
            CardEffect::AfterSowGain {
                good: Good::Grain,
                amount: 1
            }
        );
    }

    /// 境界: each unconditional sow action grants the grain again (every_use),
    /// regardless of the crop type sown.
    #[test]
    fn a065_fires_on_each_unconditional_sow_action() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A065".into());
        dispatch_sow_action(&set, &mut p, Space::GrainSeeds, sow(vec![(1, Crop::Grain)]));
        dispatch_sow_action(
            &set,
            &mut p,
            Space::VegetableSeeds,
            sow(vec![(2, Crop::Vegetable)]),
        );
        dispatch_sow_action(
            &set,
            &mut p,
            Space::Cultivation,
            Some(crate::engine::Detail::Cultivate {
                plow: Some(5),
                plantings: vec![crate::engine::Plant {
                    cell: 6,
                    crop: Crop::Vegetable,
                }],
            }),
        );
        assert_eq!(p.supply.grain, 3);
    }

    /// 不発: a GrainUtilization action that bakes (sow + bake, or bake-only)
    /// is NOT an unconditional sow, so A065 must not fire.
    #[test]
    fn a065_not_triggered_by_sow_with_bake() {
        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("A065".into());
        // Sow with a bake component on GrainUtilization -> conditional, no fire
        dispatch_sow_action(
            &set,
            &mut p,
            Space::GrainUtilization,
            Some(crate::engine::Detail::Sow {
                plantings: vec![crate::engine::Plant {
                    cell: 1,
                    crop: Crop::Grain,
                }],
                bake: 1,
            }),
        );
        // Bake-only GrainUtilization action -> no sow at all, no fire
        dispatch_sow_action(
            &set,
            &mut p,
            Space::GrainUtilization,
            Some(crate::engine::Detail::Sow {
                plantings: vec![],
                bake: 2,
            }),
        );
        // Non-sow actions never fire either
        dispatch_sow_action(&set, &mut p, Space::Forest, None);
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.grain, 0);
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
}

/// A084 穀物飼料 (Silage): minor improvement, cost 0, prerequisite 2 fields,
/// 0 points. At the end of each non-harvest round, the owner may pay 1 grain
/// (from supply or field) to breed exactly one eligible species.
/// Tests mirror the C084 test suite but with allow_field_grain = true.
#[cfg(test)]
mod a084_silage_tests {
    use super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{pasture_border, Animal, Config, Crop, Game, Pasture, Space, Tile};
    use crate::registry::build_default_registry;

    fn a084_set() -> CardSet {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.extend(
            verified_band_a_cards()
                .into_iter()
                .filter(|c| c.id == "A084"),
        );
        set
    }

    fn game_with_a084() -> Game {
        let config = Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, a084_set()).expect("game setup");
        // Teleport A084 into player 0's played area.
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A084");
        }
        game.cards.undealt.retain(|id| id != "A084");
        game.public.players[0].played_cards.push("A084".to_owned());
        // Player 0 is the active player; player 1 has already placed all workers,
        // so player 0's next action ends round 1 (a non-harvest round).
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        game.public.players[0].supply.food = 10;
        game.public.players[1].supply.food = 10;
        game
    }

    fn add_pasture(
        game: &mut Game,
        player: usize,
        id: u8,
        cells: Vec<usize>,
        animal: Animal,
        qty: u32,
    ) {
        for &cell in &cells {
            game.public.players[player].farm[cell].tile = Tile::Pasture { id };
        }
        game.public.players[player]
            .fences
            .extend(pasture_border(&cells));
        game.public.players[player].pastures.push(Pasture {
            id,
            cells,
            animal: Some(animal),
            quantity: qty,
        });
    }

    fn place_day_laborer() -> Action {
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        }
    }

    #[test]
    fn a084_definition_matches_the_spec() {
        let set = a084_set();
        let card = set.definition("A084").expect("A084 must be in band a");
        assert_eq!(card.kind, crate::cards::CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);

        let registry = build_default_registry().expect("default registry builds");
        let registered = registry
            .get_by_external("A084")
            .expect("A084 must be reachable through the default registry");
        assert_eq!(registered.to_card_definition(), card.clone());

        // Eligible at 2, 3 and 4 players.
        for players in [2usize, 3, 4] {
            assert!(crate::cards::card_set_for_game(players, true)
                .definition("A084")
                .is_some());
        }
    }

    #[test]
    fn a084_requires_two_fields_to_play() {
        let set = a084_set();
        let card = set.definition("A084").unwrap();
        // 0 fields -> cannot play
        let player = crate::model::Player::new(0, 10);
        assert!(!can_play(&set, card, &player, 1, 0), "A084 needs 2 fields");
        // 1 field -> cannot play
        let mut player = crate::model::Player::new(0, 10);
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(!can_play(&set, card, &player, 1, 0), "A084 needs 2 fields");
        // 2 fields -> can play
        let mut player = crate::model::Player::new(0, 10);
        player.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(
            can_play(&set, card, &player, 1, 0),
            "2 fields: A084 is playable"
        );
    }

    #[test]
    fn a084_breeds_one_grain_for_one_offspring_at_non_harvest_round_end() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.round, 2, "round advanced past round 1");
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            3,
            "one offspring joins the flock at round end"
        );
        assert_eq!(game.public.players[0].supply.grain, 0, "1 grain paid");
    }

    #[test]
    fn a084_does_not_fire_in_harvest_rounds() {
        let mut game = game_with_a084();
        // Advance to round 4, the first harvest round. Round-start dispatches
        // fire along the way; A084 must not breed on any of them.
        while game.public.round < 4 {
            game.start_round().expect("round start succeeds");
        }
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer())
            .expect("harvest round applies");

        // The harvest's own breeding phase breeds the 2 sheep into 3; A084 must
        // not add a second offspring nor charge grain on top.
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].supply.grain, 1, "A084 must not fire");
    }

    #[test]
    fn a084_does_nothing_without_grain() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 0;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_can_pay_from_a_field() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Cattle, 2);
        game.public.players[0].supply.grain = 0;
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            3,
            "field grain pays for A084"
        );
        assert_eq!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the field's grain is consumed"
        );
    }

    #[test]
    fn a084_breeds_cattle_when_sheep_have_no_room() {
        let mut game = game_with_a084();
        // One-cell sheep pasture at full capacity (2 sheep, capacity 2) ...
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        // ... and a cattle pasture with room.
        add_pasture(&mut game, 0, 1, vec![13, 14], Animal::Cattle, 2);
        // The pet slot is occupied, so the sheep have nowhere to go and the
        // single eligible species is cattle.
        game.public.players[0].pet = Some(Animal::Boar);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_does_nothing_without_room_for_anyone() {
        let mut game = game_with_a084();
        // One-cell sheep pasture at full capacity, no stables, no other species
        // with room, and the pet slot occupied: nothing can breed.
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        game.public.players[0].pet = Some(Animal::Boar);
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(
            game.public.players[0].supply.grain, 1,
            "grain is not paid when nothing breeds"
        );
    }

    #[test]
    fn a084_bred_offspring_can_come_from_a_free_stable() {
        let mut game = game_with_a084();
        // Full one-cell sheep pasture; no second pasture; a free stable in the farm.
        add_pasture(&mut game, 0, 0, vec![12], Animal::Sheep, 2);
        game.public.players[0].farm[7].stable = true;
        assert!(game.public.players[0].farm[7].stable_animal.is_none());
        game.public.players[0].supply.grain = 1;

        game.apply(place_day_laborer()).expect("action applies");

        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(
            game.public.players[0].farm[7].stable_animal,
            Some(Animal::Sheep)
        );
        assert_eq!(game.public.players[0].supply.grain, 0);
    }

    #[test]
    fn a084_fires_again_at_the_next_non_harvest_round_end() {
        let mut game = game_with_a084();
        add_pasture(&mut game, 0, 0, vec![12, 13], Animal::Sheep, 2);
        game.public.players[0].supply.grain = 2;

        game.apply(place_day_laborer()).expect("round 1 applies");
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);

        // Round 2 is also a non-harvest round; seat the players the same way.
        game.public.active_player = 0;
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] = game.public.work_quota[0] - 1;
        game.apply(place_day_laborer()).expect("round 2 applies");

        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);
        assert_eq!(game.public.players[0].supply.grain, 0);
    }
}
