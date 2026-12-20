//! D-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect, CardKind,
    CardRequirement, CountKind, FeedingExchangeOption, HarvestFieldRule, PassiveRule,
    ScoreBonusRule,
};
use crate::card_stack::CardStackToken;
use crate::model::{Animal, Good, House, Space};

/// D-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki;
/// D100 p=2821, D105 p=2816, D109 p=2812). Kept out of the A/B two-player
/// preset, same as [`verified_band_c_cards`].
pub fn verified_band_d_cards() -> Vec<CardDefinition> {
    fn card(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost,
            points: 0,
            effects,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        CardDefinition {
            use_limit: None,
            id: "D037".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 2,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::RemainingRoundsExceedUnusedFarmSpaces,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D099 Earthenware Potter: a real early play gates the final offer.
        card(
            "D099",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::HarvestFinalBonusExchange {
                rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule::d099_earthenware_potter(),
            }],
        ),
        // D052 Rolling Pin: the printed card requires 1 occupation and 1 wood.
        // Its food is gained during returning home, before feeding.
        card(
            "D052",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::ReturningHomeGainIf {
                    condition:
                        crate::returning_home::ReturningHomeGainCondition::OwnerSupplyExceeds {
                            good: Good::Clay,
                            than: Good::Wood,
                        },
                    good: Good::Food,
                    amount: 1,
                },
            ],
        ),
        // D057 卸売市場 (Wholesale Market): minor improvement, cost 1 wood + 2
        // vegetable, 3 pts, no prereq. Place 1 food on each remaining round
        // space; gain at those round starts. Source: agricola.cloudfree.jp ?p=2864.
        CardDefinition {
            use_limit: None,
            id: "D057".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Vegetable, 2)],
            points: 3,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Remaining,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D145 屋根点検者 (Roof Examiner): on play, gain 2/3/4/5 reed if owner
        // has 1/2/3/4+ major improvements in play. Spec eligibility is 2:no
        // (data/bga-card-specs/D145.json), so — like D141 — the trailing
        // player-count prerequisite restricts the whole card instead of
        // hiding either gain.
        card(
            "D145",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGainByMajorImprovementsThresholds {
                    good: Good::Reed,
                    tiers: vec![(1, 2), (2, 3), (3, 4), (4, 5)],
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
        ),
        // D078 葦の池 (Reed Pond): place 1 reed on each of the next 3 round spaces.
        // D078 葦の池 (Reed Pond): minor improvement, no cost, prereq 3
        // occupations, 0 pts. Place 1 reed on each of the next 3 round spaces;
        // gain at those round starts. Source: agricola.cloudfree.jp ?p=2843.
        CardDefinition {
            use_limit: None,
            id: "D078".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Reed,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D108 石工 (Stonecutter): once per harvest feeding phase, may convert
        // 1 stone into 3 food.
        CardDefinition {
            use_limit: None,
            id: "D108".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Stone, 1)],
                    take_field_grain: false,
                    receive_food: 3,
                    receive_points: 0,
                    receive_animal: false,
                }],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D047 教会墓地 (Churchyard): minor improvement, cost 1 stone + 1 reed,
        // prereq 10 cards in front (occupations + improvements), 1 pt. Place 2
        // food on each remaining round space; gain at those round starts.
        // Source: agricola.cloudfree.jp ?p=2874.
        CardDefinition {
            use_limit: None,
            id: "D047".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCardsInFront(10),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Remaining,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 2,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D120 粘土配達人 (Clay Deliveryman): place 1 clay on each of rounds 6..=14.
        CardDefinition {
            use_limit: None,
            id: "D120".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Absolute(vec![
                        6, 7, 8, 9, 10, 11, 12, 13, 14,
                    ]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D002 住居計画 (Dwelling Plan): pay 1 food, then optionally
        // renovate at normal cost before passing the card to the left.
        CardDefinition {
            use_limit: None,
            id: "D002".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayRenovate {
                cost: super::RenovateCost::Normal,
                optional: true,
                target_house: None,
            }],
            post_play: super::PostPlayDestination::LeftNeighborHand,
        },
        // D003 あぜの溝 (Furrows): optionally sow exactly one field at
        // normal cost and then give this traveling card to the left.
        CardDefinition {
            use_limit: None,
            id: "D003".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayFurrows],
            post_play: super::PostPlayDestination::LeftNeighborHand,
        },
        // D095 現場監督 (Site Manager): the immediate major purchase can
        // replace one of each building material by one food, on this grant only.
        card(
            "D095",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::OnPlaySiteManagerPurchase],
        ),
        // D049 本棚 (Bookshelf): the owner receives food before paying
        // for each occupation. The number of occupations is a prerequisite,
        // not a limit on subsequent uses.
        CardDefinition {
            use_limit: None,
            id: "D049".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCost(
                        crate::field_sow_occ_ops::BeforePayOccupationCostRule::d049_bookshelf(),
                    ),
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D066 陶磁器 (Potter Ceramics): cost 0, no prerequisite, 0 printed
        // points. Immediately before every Bake Bread action, the owner may
        // exchange exactly 1 clay for 1 grain, which can then fund the bake.
        // Spec: data/bga-card-specs/D066.json.
        card(
            "D066",
            CardKind::MinorImprovement,
            vec![],
            vec![CardEffect::BeforeBakeOptionalExchange {
                pay_good: Good::Clay,
                pay_amount: 1,
                gain_good: Good::Grain,
                gain_amount: 1,
            }],
        ),
        // D019 粉砕鋤 (Crusher Plow): MinorImprovement, cost 2 Wood, prereq 1 Occupation, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D019".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterClaySpacePlaceClayToPlow,
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D068 小さなかご (Small Basket): MinorImprovement, free, prereq 2 Occupations, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D068".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterReedBankExchangeReedForVegetable,
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D098 交渉使節 (Negotiating Envoy): Occupation, free, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D098".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::BeforeFinalHarvestCollectAllBoardGoods],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D101 菓子職人 (Confectioner): Occupation, free, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D101".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D123 改築準備: the material of each new room determines the
        // reward, not a change in the material of the existing house.
        // See data/bga-card-specs/D123.json and BGA card wiki p=2798.
        card(
            "D123",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::AfterRoomBuildGain {
                    house: House::Wood,
                    good: Good::Clay,
                    amount: 2,
                },
                CardEffect::AfterRoomBuildGain {
                    house: House::Clay,
                    good: Good::Stone,
                    amount: 2,
                },
            ],
        ),
        // D117 木の専門家 (Wood Expert): no cost, 0 points; on play gain 2 wood,
        // and whenever playing an improvement, one food may replace up to
        // two wood of its cost. Spec: data/bga-card-specs/D117.json.
        card(
            "D117",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::Passive {
                    rule: PassiveRule::WoodExpert,
                },
            ],
        ),
        // D100 君主 (Sovereign): no cost; at scoring, 1 bonus point per scoring
        // category that has reached its maximum of 4 points (fenced stables
        // included).
        card(
            "D100",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CategoriesAtMaxFour,
            }],
        ),
        // D105 彫刻家 (Sculptor): no cost; each use of a clay accumulation
        // space grants 1 food, each use of a stone accumulation space grants
        // 1 grain.
        card(
            "D105",
            CardKind::Occupation,
            vec![],
            vec![
                gain(Space::ClayPit, Good::Food, 1),
                gain(Space::WesternQuarry, Good::Grain, 1),
                gain(Space::EasternQuarry, Good::Grain, 1),
            ],
        ),
        // D109 種まきの達人 (Sow Master): no cost; on play gain 1 wood, and
        // each use of an action space that HAS the sow action grants 2 food.
        // The engine model gives sow only to GrainUtilization (sow/bake) and
        // Cultivation (plow/sow); GrainSeeds and VegetableSeeds are take-only
        // (`Detail::None` + 1 grain / 1 vegetable) and Farmland is plow-only,
        // so those three never fire. The trigger subject is the owner: this is
        // `AfterWorkerGain`, not `AfterAnyWorkerGain` (compare A050 / C141,
        // whose card text does name other players).
        // Spec: data/bga-card-specs/D109.json. Contract:
        // data/bga-card-tests/D109.json.
        card(
            "D109",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                gain(Space::GrainUtilization, Good::Food, 2),
                gain(Space::Cultivation, Good::Food, 2),
            ],
        ),
        // D110 養魚家 (Fish Farmer), spec D110: exclusive fishing tiers.
        card(
            "D110",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::AfterWorkerGainByOtherAccumulation {
                tiers: crate::vocab_ext_ops::AccumulationThresholdRule::d110_fish_farmer_rules(),
            }],
        ),
        // D005 Field Clay: requires a cultivated field, costs 1 food, and
        // gains 1 clay per cultivated field. This change leaves the existing
        // post-play behavior alone (printed pass-left is a separate gap).
        card(
            "D005",
            CardKind::MinorImprovement,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumSownFields(1),
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::SownFields,
                    good: Good::Clay,
                    amount: 1,
                },
            ],
        ),
        // D032 木のくまで (Wood Rake): cost 1 wood; at scoring, +2 points if at least
        // 7 goods stood in fields before the final harvest.
        card(
            "D032",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::FieldsGoodsBeforeFinalHarvest(7),
            }],
        ),
        // D034 豪華な宿泊所 (Luxurious Hostel): cost 1 wood + 2 clay; at scoring,
        // +4 points if stone rooms exceed family members.
        card(
            "D034",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1), (Good::Clay, 2)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::StoneRoomsExceedPeople,
            }],
        ),
        // D065 麦ふるい (Grain Sieve): cost 1 wood; during each harvest's field
        // phase, if the grain gained this field phase is at least 2, gain 1
        // more grain from the general supply (BGA spec D065, harvest_field_phase
        // with grain_harvested_at_least n=2 -> gain_resource grain 1).
        card(
            "D065",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                threshold: 2,
                good: Good::Grain,
                amount: 1,
            }],
        ),
        // D063 段地 (Lynchet): no cost, no points; during each harvest's field
        // phase, gain 1 food per harvested field tile orthogonally adjacent to
        // the house (BGA spec D063, per count("harvested_field_adjacent_house")).
        card(
            "D063",
            CardKind::MinorImprovement,
            vec![],
            vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::FieldsAdjacentToHouse,
                good: Good::Food,
                amount: 1,
            }],
        ),
        // D030 職人地区 (Artisan District): cost 1 stone, prerequisites 3
        // occupations, printed points 1; at scoring, 2/5/8 bonus points when
        // the owner has 3/4/5 major improvements from the supply board's bottom row
        // (2 or fewer -> no bonus).
        CardDefinition {
            use_limit: None,
            id: "D030".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MajorImprovementsBottomRowThresholds,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D038 搾乳台 (Milking Stool): cost 1 wood, prerequisites 2 occupations,
        // 0 printed points; in each harvest's field phase gain 1/2/3 food for
        // at least 1/3/5 cattle, and at scoring gain 1 bonus point per 2
        // cattle. Spec: data/bga-card-specs/D038.json.
        card(
            "D038",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::CattleThresholds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CattlePerTwo,
                },
            ],
        ),
        // D035 飼料部屋 (Fodder Chamber): cost 3 stone + 3 grain, printed
        // 2 points; at scoring, 1 bonus point per threshold number of own
        // livestock (2p: 7 animals/point, 3p: 5, 4p: 4). Each player-count
        // run is guarded by Minimum/MaximumPlayers so the game-entry
        // projection keeps exactly one end-game bonus per player count.
        CardDefinition {
            use_limit: None,
            id: "D035".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 3), (Good::Grain, 3)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumPlayers(2),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::LivestockThresholds(7),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumPlayers(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::LivestockThresholds(5),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::LivestockThresholds(4),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D012 搾乳所 (Milking Place): cost 1 grain, 1 printed point;
        // +1 food in the feeding phase of each harvest (BGA spec D012,
        // harvest_feeding gain). The printed passive "no animals in the
        // house" is not modeled (the engine has no house-animal state) and
        // is tracked as follow-up work.
        CardDefinition {
            use_limit: None,
            id: "D012".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Grain, 1)],
            points: 1,
            effects: vec![CardEffect::HarvestFeedingGain {
                good: Some(Good::Food),
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D062 ビールタップ (Beer Tap): cost 1 wood; +2 food on play; in
        // each feeding phase the owner may exchange exactly 2/3/4 grain for
        // 3/6/9 food (one shared choice, BGA spec D062).
        card(
            "D062",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 2)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 3)],
                            take_field_grain: false,
                            receive_food: 6,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 4)],
                            take_field_grain: false,
                            receive_food: 9,
                            receive_points: 0,
                            receive_animal: false,
                        },
                    ],
                },
            ],
        ),
        // D070 わら肥料 (Straw Manure): cost 0, prerequisite 2 fields, 0 points.
        // Before each harvest field phase begins, optionally pay 1 grain from
        // supply to choose up to 2 fields with vegetables and place 1 vegetable
        // on each (at most 1 per field; 1 field or decline allowed).
        // Executed plan-driven via `FeedingPlan::d070_fields` before
        // `harvest_fields`. Spec: data/bga-card-specs/D070.json.
        card(
            "D070",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::HarvestFieldOptionalAddCrop {
                    rule: crate::field_crop_batch3_ops::STRAW_FERTILIZER,
                },
            ],
        ),
        // D071 植え替え (Replanting): minor improvement, cost 0, 0 points.
        // After harvest field phase, on a field with 1 crop remaining, discard
        // that 1 crop and immediately sow a crop from supply. Spec:
        // data/bga-card-specs/D071.json.
        card(
            "D071",
            CardKind::MinorImprovement,
            vec![],
            vec![CardEffect::ReplantLastCropAfterHarvest],
        ),
        // D072 厩舎肥料 (Stable Fertilizer): minor improvement, cost 0,
        // prerequisite at most 1 occupation, 0 points. During harvest field
        // phase, harvest up to the number of unfenced stables additional crops
        // from distinct fields. Spec: data/bga-card-specs/D072.json.
        card(
            "D072",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(1),
                },
                CardEffect::StableFertilizerExtraHarvest,
            ],
        ),
        // D084 飼料ペレット (Feed Pellets): cost 0; +1 sheep on play
        // (placed into an existing pasture/stable); in each feeding phase
        // the owner may convert 1 vegetable into 1 animal of a type already
        // owned (BGA spec D084).
        card(
            "D084",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Sheep,
                    amount: 1,
                },
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 0,
                        receive_points: 0,
                        receive_animal: true,
                    }],
                },
            ],
        ),
        // D007 三つ又の矛 (Trident): cost 1 wood, printed points 0. On play in
        // round 3/6/9/12, gain 3/4/5/6 food (four exact-round table entries;
        // only the current round's row resolves). The card then passes to the
        // left neighbour's hand via CardEffect::PostPlayPassLeft; the shared
        // post-play helper treats the effect marker and the `post_play` field
        // as equivalent and moves the card once after the on-play effects.
        card(
            "D007",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::OnPlayGainIfRound {
                    round: 3,
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRound {
                    round: 6,
                    good: Good::Food,
                    amount: 4,
                },
                CardEffect::OnPlayGainIfRound {
                    round: 9,
                    good: Good::Food,
                    amount: 5,
                },
                CardEffect::OnPlayGainIfRound {
                    round: 12,
                    good: Good::Food,
                    amount: 6,
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // D126 畑の耕作者 (Field Cultivator): no cost, 0 points. On play,
        // stack wood, brick(clay), reed, stone, reed, brick, wood on this card
        // (bottom-to-top, so the LAST wood is the top). Each time the owner
        // harvests from a field tile, take the top good of the stack (LIFO).
        // Spec: data/bga-card-specs/D126.json.
        // Contract cases: data/bga-card-tests/D126.json
        // (D126-on-play-stack-goods, D126-harvest-field-take-good,
        // D126-harvest-order).
        // Sources agree on SEVEN goods in a palindromic order (wood, clay,
        // reed, stone, reed, clay, wood): the ledger `card_text`
        // transcription and the spec summary both list 7. The palindrome
        // makes the consumption order (wood, clay, reed, stone, reed, clay,
        // wood top-to-bottom) independent of the stacking-direction reading,
        // so no interpretation choice is needed here. Spec review note kept
        // in the PR body: a single harvest action that harvests the same
        // field more than once still takes only one top good per field
        // tile harvested.
        CardDefinition {
            use_limit: None,
            id: "D126".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::CardStackLoad {
                tokens: vec![
                    CardStackToken::Good(Good::Wood),
                    CardStackToken::Good(Good::Clay),
                    CardStackToken::Good(Good::Reed),
                    CardStackToken::Good(Good::Stone),
                    CardStackToken::Good(Good::Reed),
                    CardStackToken::Good(Good::Clay),
                    CardStackToken::Good(Good::Wood),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D140 大口たたき (Loudmouth): no cost, 0 points. Each time the owner
        // takes at least 4 building resources, or at least 4 animals, from an
        // accumulation space, gain 1 food (BGA wiki D140 p=2781 and the English
        // list). Two rows: the goods ledger for materials, the animal-market
        // ledger for livestock.
        CardDefinition {
            use_limit: None,
            id: "D140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerAccumulationCountGain {
                    matcher: AccumulationMatcher::BuildingMaterials,
                    mode: AccumulationCountMode::AtLeast,
                    tiers: vec![(4, vec![(Good::Food, 1)])],
                    bonus_same_good: 0,
                },
                CardEffect::AfterWorkerAccumulationCountGain {
                    matcher: AccumulationMatcher::Livestock,
                    mode: AccumulationCountMode::AtLeast,
                    tiers: vec![(4, vec![(Good::Food, 1)])],
                    bonus_same_good: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D143 木材裁断師 (Tree Cutter): no cost, 0 points. Each time the owner
        // uses an accumulation space holding at least 3 goods of the same
        // non-wood type, gain 1 wood; food counts as a good (BGA wiki D143
        // p=2778 and the English list). Livestock are not goods, so the
        // NonWoodGoods matcher covers clay/reed/stone/food only.
        CardDefinition {
            use_limit: None,
            id: "D143".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::NonWoodGoods,
                mode: AccumulationCountMode::AtLeast,
                tiers: vec![(3, vec![(Good::Wood, 1)])],
                bonus_same_good: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D146 荷物運搬人 (Porter): no cost, 0 points. Each time the owner takes
        // at least 4 of the same building resource from an accumulation space,
        // gain 1 more of that resource and 1 food (BGA wiki D146 p=2775 and the
        // English list). `bonus_same_good` grants the used space's own good.
        CardDefinition {
            use_limit: None,
            id: "D146".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::BuildingMaterials,
                mode: AccumulationCountMode::AtLeast,
                tiers: vec![(4, vec![(Good::Food, 1)])],
                bonus_same_good: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D164 ペット育成人 (Pet Grower): no cost, 0 points. Each time the owner
        // uses an animal accumulation space, if afterward the owner keeps no
        // animal at home, gain 1 sheep (BGA wiki D164 p=2757 and the English
        // list). Animals taken at that same market resolve before the
        // after-worker scan, so they count as "at home" for this check.
        // D165 猪追い (Pig Stalker): 4-player occupation, no cost, 0 points.
        // Each time the owner uses an animal accumulation space while occupying
        // an immediately above or below action space on the 2016 Revised board,
        // additionally gain 1 wild boar (at most 1 even if both are occupied).
        CardDefinition {
            use_limit: None,
            id: "D165".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAnimalMarketAdjacentGain {
                animal: Animal::Boar,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "D164".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
                    space: Space::SheepMarket,
                    animal: Animal::Sheep,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
                    space: Space::PigMarket,
                    animal: Animal::Sheep,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
                    space: Space::CattleMarket,
                    animal: Animal::Sheep,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D040 汚水溜め (Cesspit): minor improvement costing nothing, -1 printed
        // point, requiring 2 fields and 1 occupation. On play, place 1 brick
        // and 1 wild boar alternately on all remaining round spaces (from next
        // round through round 14, starting with brick), and collect each at its
        // round start. Stays in played_area (not a traveling card, Issue #715).
        CardDefinition {
            use_limit: None,
            id: "D040".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: -1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets((1..=13).collect()),
                    action: None,
                    from_supply: false,
                    payloads: (0..13)
                        .map(|index| {
                            if index % 2 == 0 {
                                crate::model::RoundSpacePayload::Good {
                                    good: Good::Clay,
                                    amount: 1,
                                }
                            } else {
                                crate::model::RoundSpacePayload::Animal {
                                    animal: Animal::Boar,
                                    amount: 1,
                                }
                            }
                        })
                        .collect(),
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D041 馬力船 (Horse-Drawn Boat): minor improvement costing 2 wood,
        // 0 printed points, requiring 3 occupations. On play, place 1 food and
        // 1 sheep alternately on all remaining round spaces (from next round
        // through round 14, starting with food), and collect each at its round
        // start. Stays in played_area (not a traveling card, Issue #715).
        CardDefinition {
            use_limit: None,
            id: "D041".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets((1..=13).collect()),
                    action: None,
                    from_supply: false,
                    payloads: (0..13)
                        .map(|index| {
                            if index % 2 == 0 {
                                crate::model::RoundSpacePayload::Good {
                                    good: Good::Food,
                                    amount: 1,
                                }
                            } else {
                                crate::model::RoundSpacePayload::Animal {
                                    animal: Animal::Sheep,
                                    amount: 1,
                                }
                            }
                        })
                        .collect(),
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D043 ウサギ小屋 (Hutch): minor improvement costing 1 wood and 1 reed,
        // 1 printed point, no prerequisites. On play, place 0, 1, 2 and 3 food
        // on the next 4 round spaces in that order and gain each one when its
        // round starts. Source: agricola.cloudfree.jp ?p=2878 (referenced by
        // data/bga-card-specs/D043.json): 「この先4ラウンドのスペースに食料を
        // 0、1、2、3の順で置く。これらのラウンドのはじめにその食料を得る。」
        // The planning document's card table (wood 1 / rounds=remaining)
        // disagrees with the spec JSON; the spec JSON is the source of truth
        // (recorded human decision, 2026-11-30).
        // Full literal instead of the local `card()` helper: that helper fixes
        // `points: 0`, while the ledger and the spec JSON both record the
        // printed 1 point (Issue #2128).
        CardDefinition {
            use_limit: None,
            id: "D043".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
                    action: None,
                    from_supply: false,
                    payloads: vec![
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 0,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 2,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 3,
                        },
                    ],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D046 ペレット圧縮機 (Pellet Press): minor improvement, cost 2 clay,
        // prereq 2 occupations, 0 VP. Once per round the owner may pay 1 reed
        // to place 1 food on each of the next 4 round spaces (clamped at round
        // 14) and gains each food when its round starts. V10 anytime free
        // action (docs/vocab-design/anytime-free-actions.md), frequency
        // once_per_round. Source: agricola.cloudfree.jp ?p=2875 (referenced by
        // data/bga-card-specs/D046.json): 「各ラウンド1回、葦1を支払ってよい。
        // そうしたなら、以降の4ラウンドのスペースにそれぞれ食料1を置く。
        // これらのラウンドのはじめにその食料を得る。」
        CardDefinition {
            use_limit: None,
            id: "D046".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Anytime(crate::cards::AnytimeSpec {
                    allowed_windows: vec![
                        crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                        crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                    ],
                    frequency: crate::cards::AnytimeFrequency::OncePerRound,
                    commit_boundary: crate::cards::CommitBoundary::HardCommitImmediate,
                    triggers_downstream: false,
                    action: crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                        cost: vec![(Good::Reed, 1)],
                        payload: crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
                        allow_batch_quantity: false,
                    },
                }),
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D147 罠づくり (Trap Builder): occupation, no cost, no printed
        // prerequisite, 0 printed points, 3-4 players only. Each time the
        // owner uses the Day Laborer action space, place food 1, food 1,
        // boar 1 on the next 3 round spaces in that order and gain each good
        // when its round starts. Repeat uses stack on the same future rounds;
        // placements past round 14 are dropped. Sources: BGA wiki
        // agricola.cloudfree.jp ?p=2774, Unofficial Compendium v4.1 (both
        // recorded in data/bga-card-specs/D147.json); the ledger `card_text`
        // transcription reads 「アクションスペース「日雇い労働者」を使用するたび、以降の3ラウンドの
        // スペースに食料1、食料1、猪1を順に置く。これらのラウンドのはじめに、その品物を
        // 得る。」 (AGENTS §6 ledger exception). The paired payload list keeps
        // the printed order per round, the E042 水路 pattern. Spec eligibility
        // is 2:no (ledger eligible_2=no), so — like D141/D145 — the trailing
        // player-count prerequisite restricts the whole card instead of
        // hiding any gain. Round-start collection routes boar through
        // auto_animal_plan/place_animals (pastures, stables, pet slot, then
        // official discard), the B041 Hauberg / C166 牛使い path.
        CardDefinition {
            use_limit: None,
            id: "D147".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::DayLaborer],
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    payloads: vec![
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Animal {
                            animal: Animal::Boar,
                            amount: 1,
                        },
                    ],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D017 ドリル鍬 (Drill Harrow): minor improvement, cost 1 wood, 0 VP, no prerequisite.
        // Each time before you take an unconditional "Sow" action, you can pay 3 food
        // to plow 1 field.
        CardDefinition {
            use_limit: None,
            id: "D017".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::BeforeUnconditionalSow,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 3)),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D089 厩番 (Stablehand): occupation, 0 VP, no prerequisite (2/3/4 players).
        // Each time you build 1 or more fences, you may also build 1 stable without paying wood.
        CardDefinition {
            use_limit: None,
            id: "D089".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterFenceBuildStable {
                amount: 1,
                wood_cost: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D042 教育手当 (Education Bonus): minor improvement, cost 1 food, 0 VP,
        // prerequisite 2 improvements. Non-retroactive: when you play your
        // 1st/2nd/3rd/4th/5th/6th occupation of the game, immediately gain
        // 1 grain / 1 clay / 1 reed / 1 stone / 1 vegetable / 1 plowed field.
        CardDefinition {
            use_limit: None,
            id: "D042".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumImprovements(2),
                },
                CardEffect::AfterOccupationPlayOrderReward {
                    rewards: vec![
                        crate::cards::OccupationOrderReward::Gain {
                            good: Good::Grain,
                            amount: 1,
                        },
                        crate::cards::OccupationOrderReward::Gain {
                            good: Good::Clay,
                            amount: 1,
                        },
                        crate::cards::OccupationOrderReward::Gain {
                            good: Good::Reed,
                            amount: 1,
                        },
                        crate::cards::OccupationOrderReward::Gain {
                            good: Good::Stone,
                            amount: 1,
                        },
                        crate::cards::OccupationOrderReward::Gain {
                            good: Good::Vegetable,
                            amount: 1,
                        },
                        crate::cards::OccupationOrderReward::PlowField { amount: 1 },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D055 新しい市場 (New Market): cost 1 wood + 1 clay, 1 printed point.
        // Each use of an action space card revealed in rounds 8-11 (stage 3
        // and stage 4: Vegetable Seeds, Pig Market, Cattle Market, Eastern
        // Quarry) grants 1 additional food (agricola.cloudfree.jp ?p=2866;
        // ledger card_text: ラウンド8～11のアクションスペースを使用するたび、
        // 追加で食料1). The round deck is shuffled within each stage, but
        // every stage-3/4 card is revealed in rounds 8-11, so the trigger set
        // is static; base accumulation spaces are not round cards and never
        // trigger.
        CardDefinition {
            use_limit: None,
            id: "D055".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
            points: 1,
            effects: vec![
                gain(Space::VegetableSeeds, Good::Food, 1),
                gain(Space::PigMarket, Good::Food, 1),
                gain(Space::CattleMarket, Good::Food, 1),
                gain(Space::EasternQuarry, Good::Food, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D056 屠畜場 (Fatstock Stretcher): cost 1 wood, 0 printed points, no
        // prerequisite. Whenever the owner converts a sheep or wild boar into
        // food using a cooking improvement (the bowl-icon fireplace / cooking
        // hearth set), gain 1 additional food per converted animal. The
        // engine's cooking conversion routes are the anytime cook
        // (`FreeAction::CookAnimal`), cooking while accommodating market or
        // card animals (`place_animals` with `plan.cook`), and the harvest
        // feeding slaughter (`feed_animals`); all three require a cooking
        // improvement, and the grant is applied at those sites via
        // `d_round_and_cooking_ops` (same engine-level pattern as D036), so
        // the printed definition carries no vocabulary effect. Discarding an
        // animal without a cooking improvement never triggers.
        CardDefinition {
            use_limit: None,
            id: "D056".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D141 種屋 (Seed Seller): no cost, 0 points. On play, gain 1 grain
        // D144 水辺の労働者 (Water Worker): no cost, 0 points. Each use of
        // 漁 (Fishing), 葦原 (Reed Bank), 日雇い労働者 (Day Laborer), or
        // the action space revealed in round 4 grants 1 additional reed
        // (agricola.cloudfree.jp ?p=2777; ledger card_text: 「漁」、「葦原」、
        // 「日雇い労働者」もしくは4ラウンド目のアクションスペースを使うたびに、
        // 追加で葦1). The round-4 slot holds one of the four stage-1 cards
        // (shuffled within the stage), so that row is the dynamic
        // AfterWorkerGainIfRevealedInRounds predicate. The spec JSON's
        // second row (`frequency: once_per_game`) contradicts the printed
        // たび (every use); the definition follows the original (spec audit
        // PR to follow separately).
        card(
            "D144",
            CardKind::Occupation,
            vec![],
            vec![
                gain(Space::Fishing, Good::Reed, 1),
                gain(Space::ReedBank, Good::Reed, 1),
                gain(Space::DayLaborer, Good::Reed, 1),
                CardEffect::AfterWorkerGainIfRevealedInRounds {
                    rounds: vec![4],
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        ),
        // immediately; each use of the Grain Seeds action space grants 1
        // additional grain (agricola.cloudfree.jp ?p=2780; ledger card_text:
        // …アクションスペース「小麦の種」を使用するたび、追加で小麦1). The
        // Both printed gains are unchanged. The trailing player-count
        // prerequisite restricts the whole card instead of hiding either gain.
        card(
            "D141",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                gain(Space::GrainSeeds, Good::Grain, 1),
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
        ),
        // D082 狩りの記念品 (Hunting Trophy): cost return/cook 1 boar, 1 VP;
        // -1 building resource on HouseRedevelopment improvements, -3 wood on FarmRedevelopment fences.
        CardDefinition {
            use_limit: None,
            id: "D082".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::HuntingTrophy,
            }],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D083 残飯 (Pigswill): minor improvement, 0 points. Cost is the OR
        // cost itself — BGA wiki (agricola.cloudfree.jp cardlist_587, the
        // ?p=2838 redirect) 基本情報 lists コスト「2 飯/1 小麦」 and 条件「ー」,
        // so there is no separate base resource cost; the ledger's base-cost
        // column stays `unknown` for the same reason (same shape as A004
        // 幅木). Each use of 柵の建設 (Fencing) grants 1 additional boar via
        // the shared after-worker animal-placement decision (identical shape
        // to C147 牛の飼育士; the gained boar is placed through the standard
        // AnimalPlan vocabulary: pastures, empty stables, pet slot, discard).
        card(
            "D083",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
                },
                CardEffect::AfterWorkerGainAnimal {
                    space: Space::Fencing,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
        ),
        // D088 石臼職人 (Millwright): on play +1 grain; substitute up to 2 building resources with 1 grain each.
        card(
            "D088",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: PassiveRule::Millwright,
                },
            ],
        ),
        // D121 左官 (Clay Plasterer): clay renovation costs 1 clay + 1 reed, clay room costs 3 clay + 2 reed.
        card(
            "D121",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::Passive {
                rule: PassiveRule::ClayPlasterer,
            }],
        ),
        // D091 鋤手 (Plowman): reserve a field after 4, 7, and 10 rounds.
        CardDefinition {
            id: "D091".to_owned(),
            kind: CardKind::Occupation,
            points: 0,
            cost: vec![],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets(vec![4, 7, 10]),
                payloads: vec![crate::model::RoundSpacePayload::FieldTile],
                action: Some(crate::model::RoundSpaceAction::Plow { food_cost: 1 }),
                from_supply: false,
            }],
        },
        // D092 児童相談員 (Child Ombudsman): from round 5 onward, after any own
        // worker action, if you have an empty room, you may grow your family at
        // the cost of -2 bonus points.
        CardDefinition {
            use_limit: None,
            id: "D092".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty {
                min_round: 5,
                bonus_point_delta: -2,
            }],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D006 珪化木 (Petrified Wood): cost 0, prereq 2 occupations; exchange up to 3 wood 1-for-1 for stone; pass left.
        card(
            "D006",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayExchangeUpTo {
                    give: Good::Wood,
                    receive: Good::Stone,
                    max_amount: 3,
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // D008 シダの胞子 (Fern Seeds): cost 0, prereq 1 empty field + 2 planted fields; gain 2 food + 1 grain, sow 1 grain immediately; pass left.
        card(
            "D008",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumEmptyFields(1),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumSownFields(2),
                },
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::OnPlaySowCrop {
                    crop: crate::model::Crop::Grain,
                    max_fields: 1,
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        card(
            "D029",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::UniqueSingleAnimalStables,
            }],
        ),
        // D033 避暑地の別荘 (Summer House): cost 3 wood + 1 stone, 0 points.
        // Prerequisite: currently living in a wood house.
        // End-game bonus: if living in a stone house, gain 2 bonus points per
        // unused farm space orthogonally adjacent to a room.
        card(
            "D033",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 3), (Good::Stone, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(crate::model::House::Wood),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedAdjacentToStoneHouse,
                },
            ],
        ),
        // D027 再教育 (Retraining): minor improvement costing 1 food, 1 printed
        // point, prerequisite 1 occupation. At the end of a turn in which you
        // renovate, you may exchange your Joinery for Pottery, or your Pottery
        // for Basketry (via `anytime_free_action_ops::apply_retraining_major_swap`).
        CardDefinition {
            use_limit: None,
            id: "D027".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 1,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D111 内装業者 (Interior Decorator): Occupation, no cost, 0 points.
        // Each time you renovate, place 1 food on each of the next 6 round
        // spaces and gain it at the start of those rounds.
        card(
            "D111",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
                    good: Good::Food,
                    amount: 1,
                    rounds: 6,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // D014 ハンマー破砕機 (Hammer Crusher): 1 wood, 0 VP, no prerequisites.
        // Immediately before renovating from Clay to Stone, gain 2 clay and 1 reed and may take a
        // Build Rooms action (modeled atomically in
        // `anytime_free_action_ops::apply_hammer_crusher_before_stone_renovation`).
        CardDefinition {
            use_limit: None,
            id: "D014".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D166 厩の乳搾り (Stable Milker): occupation, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D166".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterTurnMultipleStablesGainAnimal {
                min_stables: 2,
                animal: crate::model::Animal::Cattle,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D168 家畜の世話人 (Livestock Attendant): occupation, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "D168".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterStableOrdinalGain {
                good_rewards: vec![],
                animal_rewards: vec![
                    (2, crate::model::Animal::Cattle, 1),
                    (3, crate::model::Animal::Boar, 1),
                    (4, crate::model::Animal::Sheep, 1),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        card(
            "D125",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::AfterWorkerOptionalBuyBuildingResource {
                spaces: vec![
                    Space::Forest,
                    Space::Copse,
                    Space::Grove,
                    Space::ClayPit,
                    Space::Hollow,
                ],
                wood_clay_reed_food_cost: 1,
                stone_food_cost: 2,
            }],
        ),
        CardDefinition {
            use_limit: None,
            id: "D160".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerReactionCard {
                kind: crate::other_player_reactions::OtherPlayerReactionCardKind::D160Midwife,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D001 ジグザグ鍬 (Zigzag Plow): cost wood1, prereq 3 fields in an L-shape;
        // optionally plow 1 empty cell completing a 4-field S/Z zigzag. Pass left.
        card(
            "D001",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasLShapedFields(3),
                },
                CardEffect::OnPlayPlowZigzagField,
                CardEffect::PostPlayPassLeft,
            ],
        ),
    ]
}

/// Player-count-restricted D deck. D141 remains in the base band only.
pub fn verified_band_d_three_plus_player_cards() -> Vec<CardDefinition> {
    vec![
        CardDefinition {
            use_limit: None,
            id: "D152".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCost(
                        crate::field_sow_occ_ops::BeforePayOccupationCostRule::d152_patron(),
                    ),
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D154 煙突掃除人 (Chimney Sweep, 4+): stone renovation -2 stone, +1 VP per other player in stone house.
        CardDefinition {
            use_limit: None,
            id: "D154".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Passive {
                    rule: PassiveRule::ChimneySweep,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D163 旅する壁職人 (Journeyman Bricklayer): 4-player-only occupation,
        // no cost, 0 printed points. On play, immediately gain 2 stone. Each
        // time ANOTHER player renovates to a stone house, or builds a stone
        // room, the owner gains 1 stone (per room: the Revised edition wording
        // "builds a stone room" — docs/rule-decisions.md 2026-12-14 D162-D166
        // batch plan A, the same per-room unit AfterRoomBuildGain applies to
        // D123 改築準備's identical wording family). The owner's own
        // renovation/room build and clay renovations/wood rooms never fire.
        // Kept in the player-count-restricted deck (like D152/D154/D157): a
        // leading MinimumPlayers(4) run covers every effect, so a raw set that
        // still contains this card would be unprojectable at 2-3 players
        // (tests/d002_dwelling_plan.rs pushes verified_band_d_cards into
        // 3-4 player games). Spec: data/bga-card-specs/D163.json; contract:
        // data/bga-card-tests/D163.json.
        CardDefinition {
            use_limit: None,
            id: "D163".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 2,
                },
                CardEffect::AfterOtherPlayerRenovationToHouseGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1,
                },
                CardEffect::AfterOtherPlayerRoomBuildGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D127 稼ぎ頭 (Hardworking Man): 3+ players occupation.
        // Owner-only personal action space usable when every other player has strictly more rooms;
        // grants Day Laborer (+2 food, no Day Laborer combos) + optional Build Room + optional
        // Major Improvement (modeled in `anytime_free_action_ops::apply_hardworking_man_action`).
        CardDefinition {
            use_limit: None,
            id: "D127".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::HardworkingManPersonalSpace,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D135 園芸事務長 (Gardening Head Official): occupation, free,
        // 0 printed points, 3+ players only (spec eligibility 2:no / 3:yes /
        // 4:yes, agricola.cloudfree.jp ?p=2786). On play, the highest
        // 3/6/9+ complete-unstarted-round tier grants 2/3/4 wood
        // (`14 - current_round`, non-cumulative single tier; 0-2 unstarted
        // rounds grant nothing) through the shared C135/E136 bureaucrat
        // table with zero free fence spaces. At scoring, every player tied
        // for the most vegetables standing on fields receives 2 bonus points
        // (all seats compared, not only holders; vegetables in supply never
        // count; all-zero tie awards everyone — docs/rule-decisions.md D135,
        // Official Rules p.11, BGA #111957).
        CardDefinition {
            use_limit: None,
            id: "D135".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                    good: Good::Wood,
                    thresholds: vec![(3, 2), (6, 3), (9, 4)],
                    fence_spaces: 0,
                },
                CardEffect::AllPlayerEndGameBonus {
                    rule: super::AllPlayerScoreBonusRule::MostFieldVegetables(2),
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D136 家畜活動家 (Animal Activist): occupation, free, 0 printed points,
        // 3+ players only (spec eligibility 2:no / 3:yes / 4:yes, agricola.cloudfree.jp ?p=2785).
        // On play, the highest 3/6/9+ complete-unstarted-round tier grants
        // 2/3/4 wood (`14 - current_round`, non-cumulative single tier;
        // 0-2 unstarted rounds grant nothing) through the shared C135/E136
        // bureaucrat table with zero free fence spaces. At scoring, every
        // player tied for the most fenced stables (farm cells with a stable
        // on a pasture tile) receives 2 bonus points (all seats compared,
        // not only holders; all-zero tie awards everyone —
        // docs/rule-decisions.md D135/E136, Official Rules p.11, BGA #111957).
        CardDefinition {
            use_limit: None,
            id: "D136".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                    good: Good::Wood,
                    thresholds: vec![(3, 2), (6, 3), (9, 4)],
                    fence_spaces: 0,
                },
                CardEffect::AllPlayerEndGameBonus {
                    rule: super::AllPlayerScoreBonusRule::MostFencedStables(2),
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D157 pays only for a new fifth person after the occupation is played.
        CardDefinition {
            use_limit: None,
            id: "D157".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerFifthPersonGain {
                    good: Good::Food,
                    amount: 8,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SoleFivePeople,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D162 レンガ焼き (Clay Firer): 4-player occupation, no cost, 0 VP
        // (spec eligibility 2:no / 3:no / 4:yes, agricola.cloudfree.jp ?p=2759).
        // On play, immediately gain 2 clay (レンガ; the project vocabulary maps
        // レンガ to Good::Clay, see band_b B-bank comments). Afterwards the
        // owner may, unlimited times on their own turn (before or after work),
        // exchange 2 clay -> 1 stone or 3 clay -> 2 stone; chained conversions
        // are allowed (5 clay -> 3 stone). Wired through the shared V10
        // Anytime Exchange mechanism with allow_batch_quantity per the
        // normalized profile in docs/vocab-design/anytime-free-actions.md §5.3;
        // pure-domain mirror: d_stone_and_trigger_ops::apply_brick_burner_*.
        CardDefinition {
            use_limit: None,
            id: "D162".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 2,
                },
                CardEffect::Anytime(crate::cards::AnytimeSpec {
                    allowed_windows: vec![
                        crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                        crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                    ],
                    frequency: crate::cards::AnytimeFrequency::Unlimited,
                    commit_boundary: crate::cards::CommitBoundary::ReversibleUntilBarrier,
                    triggers_downstream: false,
                    action: crate::cards::AnytimeActionKind::Exchange {
                        rates: vec![
                            crate::cards::AnytimeExchangeRate {
                                cost: vec![(Good::Clay, 2)],
                                gain: vec![(Good::Stone, 1)],
                            },
                            crate::cards::AnytimeExchangeRate {
                                cost: vec![(Good::Clay, 3)],
                                gain: vec![(Good::Stone, 2)],
                            },
                        ],
                        allow_batch_quantity: true,
                    },
                }),
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D064 焼き菓子教室 (Baking Course): minor improvement, free, prereq 1 occupation, 0 VP.
        // At the end of each non-harvest round, take 1 Bake Bread action.
        CardDefinition {
            use_limit: None,
            id: "D064".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::NonHarvestRoundEndBakeBread,
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        // D167 純血種の育成者 (Pure Breeder): occupation (4p+), free, 0 VP.
        // On play: +1 wood. At the end of each non-harvest round, breed 1 eligible
        // animal type for free (not a breeding phase).
        CardDefinition {
            use_limit: None,
            id: "D167".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::SpecialBreed {
                    grain: 0,
                    allow_field_grain: false,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod verified_band_d_tests {
    use super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::Config;
    use crate::Game;

    fn set() -> CardSet {
        CardSet {
            definitions: verified_band_d_cards(),
        }
    }

    fn applied(id: &str, spaces: &[Space]) -> Player {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push(id.to_string());
        for &space in spaces {
            after_worker(&set, &mut p, space).unwrap();
        }
        p
    }

    /// Verify the printed prerequisite, gain, and cost against the JSON.
    /// The separately tracked pass-left divergence remains unchanged.
    #[test]
    fn d005_spec_matches_prerequisite_gain_and_cost() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("D005.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/D005.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("D005 spec is valid JSON");
        assert_eq!(spec["card_id"], "D005");

        // コスト: 飯1（印刷本文の費用）。
        assert_eq!(spec["play"]["cost"][0]["good"], "food");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["printed_points"], 0);

        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{
                "predicate": "cultivated_fields_at_least",
                "params": {"n": 1}
            }])
        );

        // 発動条件・対象範囲: すぐに、自分の栽培中の畑の数だけレンガ1を得る。
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        let steps = spec["effects"][0]["steps"]
            .as_array()
            .expect("on-play steps");
        assert_eq!(steps.len(), 1, "single on-play step");
        assert_eq!(steps[0]["operation"], "gain_resource");
        assert_eq!(steps[0]["target"], "owner");
        assert_eq!(steps[0]["params"]["good"], "clay");
        let amount = &steps[0]["params"]["amount"];
        assert_eq!(amount["op"], "per");
        assert_eq!(amount["args"][1], 1, "1 clay per field");
        assert_eq!(amount["args"][0]["op"], "count");
        assert_eq!(amount["args"][0]["args"][0], "sown_field");

        // post_play: 仕様は左隣の手札へ（既知の差 F-03/U-3、下で定義側を固定）。
        assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");

        let set = set();
        let card = set.definition("D005").expect("D005 is in the band D pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::SownFields,
                    good: Good::Clay,
                    amount: 1,
                }
            )),
            "on play: 1 clay per own sown field"
        );
        assert_eq!(card.effects.len(), 2);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumSownFields(1)
            }
        )));
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea,
            "unchanged known gap (audit F-03/U-3): the printed card passes left"
        );
    }

    /// D017 ドリル鍬 (Drill Harrow): minor improvement, 1 wood, 0 points,
    /// no prerequisite; before each unconditional Sow the owner may pay
    /// 3 food to plow 1 field. The interactive before-sow behaviour
    /// (accept/decline, repeatable, <3 food, bake-only) is covered by
    /// `tests/plow_field_foundation.rs`; this pins the printed definition.
    #[test]
    fn d017_definition_before_unconditional_sow_plow_for_three_food() {
        let set = set();
        let card = set.definition("D017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        assert!(matches!(
            &card.effects[0],
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::BeforeUnconditionalSow,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 3)),
            }
        ));
    }

    /// D056 屠畜場 (Fatstock Stretcher): minor improvement, 1 wood, 0 points,
    /// no prerequisite; the printed grant is applied at the engine
    /// cooking-conversion sites (anytime cook, market-take cooking, harvest
    /// feeding) via `d_round_and_cooking_ops`, so the definition carries no
    /// vocabulary effect (same engine-level pattern as D014). Behaviour is
    /// covered by tests/d056_slaughterhouse.rs.
    #[test]
    fn d056_definition_is_a_one_wood_minor_with_engine_level_grant() {
        let set = set();
        let card = set.definition("D056").expect("D056 registered in band D");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.is_empty());
        assert!(matches!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        ));
    }

    #[test]
    fn d105_food_per_clay_and_grain_per_stone_accumulations() {
        let p = applied(
            "D105",
            &[
                Space::ClayPit,
                Space::ClayPit,
                Space::WesternQuarry,
                Space::EasternQuarry,
                Space::Forest,
            ],
        );
        assert_eq!(p.supply.food, 2);
        assert_eq!(p.supply.grain, 2);
    }

    #[test]
    fn d109_wood_on_play_and_food_per_sow_space() {
        let set = set();
        let mut hand = vec!["D109".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D109", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        // Only Grain Utilization and Cultivation carry the sow action: 2 x 2.
        for space in [
            Space::GrainUtilization,
            Space::Cultivation,
            Space::Farmland,
            Space::GrainSeeds,
            Space::VegetableSeeds,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.food, 4, "two sow spaces -> 2 x 2 food");
    }

    /// Boundary both ways on the engine helper the production after-worker scan
    /// uses: Grain Utilization and Cultivation pay 2 food each, while the
    /// take-only Grain Seeds / Vegetable Seeds and the plow-only Farmland pay
    /// nothing (contract D109-sow-action-food / D109-cultivation-food and the
    /// three `*-no-food` cases).
    #[test]
    fn d109_sow_spaces_fire_but_take_and_plow_spaces_do_not() {
        let set = set();
        for (space, expected_food) in [
            (Space::GrainUtilization, 2),
            (Space::Cultivation, 2),
            (Space::GrainSeeds, 0),
            (Space::VegetableSeeds, 0),
            (Space::Farmland, 0),
            (Space::DayLaborer, 0),
        ] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D109".into());
            after_worker(&set, &mut p, space).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "{space:?} must grant {expected_food} food from D109"
            );
        }
    }

    /// The production dispatcher (`dispatch_after_worker`) must reach the same
    /// verdict as the helper: the effect fires for the owner's Grain
    /// Utilization and Cultivation uses, stays silent on Grain Seeds /
    /// Vegetable Seeds, and does not grant food when another player acts.
    #[test]
    fn d109_dispatcher_route_matches_the_helper_boundary() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use crate::pending::PendingDecision;
        use std::collections::{BTreeMap, BTreeSet};

        fn dispatch(set: &CardSet, owner: &Player, actor: usize, space: Space) -> (Player, Player) {
            let mut cards = CardState::default();
            let mut players = vec![owner.clone(), Player::new(1, 0)];
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well = BTreeMap::new();
            let mut event_budget = 64u32;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            let used_spaces = BTreeSet::new();
            let mut accumulations = BTreeMap::new();
            let animal_accumulations = BTreeMap::new();
            dispatch_after_worker(
                set,
                actor,
                space,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                0,
                &used_spaces,
                &mut accumulations,
                &animal_accumulations,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
                &mut BTreeMap::new(),
            )
            .expect("dispatch must succeed");
            (players[0].clone(), players[1].clone())
        }

        let set = set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("D109".into());
        let (owner_after, other_after) = dispatch(&set, &owner, 0, Space::GrainUtilization);
        assert_eq!(
            owner_after.supply.food, 2,
            "Grain Utilization carries the sow action"
        );
        assert_eq!(
            other_after.supply.food, 0,
            "only the card owner receives the D109 food"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::Cultivation).0.supply.food,
            2,
            "Cultivation carries the sow action"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::GrainSeeds).0.supply.food,
            0,
            "Grain Seeds is take-only and must not fire"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::VegetableSeeds)
                .0
                .supply
                .food,
            0,
            "Vegetable Seeds is take-only and must not fire"
        );
        let (owner_on_other_act, other_on_other_act) =
            dispatch(&set, &owner, 1, Space::GrainUtilization);
        assert_eq!(
            owner_on_other_act.supply.food, 0,
            "another player using Grain Utilization must not trigger D109 for the owner"
        );
        assert_eq!(
            other_on_other_act.supply.food, 0,
            "another player without D109 must not receive D109 food"
        );
    }

    #[test]
    fn d109_owner_receives_food_on_space_use_not_on_play() {
        let set = set();
        let mut hand = vec!["D109".to_string()];
        let mut owner_p = Player::new(0, 0);
        play(
            &set,
            &mut hand,
            &mut owner_p,
            "D109",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        assert!(
            !hand.iter().any(|c| c == "D109"),
            "D109 must leave the hand on play"
        );
        assert!(
            owner_p.played_cards.iter().any(|c| c == "D109"),
            "D109 must land in the played area"
        );
        assert_eq!(owner_p.supply.wood, 1);
        assert_eq!(
            owner_p.supply.food, 0,
            "D109 food must not be granted on play"
        );
        let mut other = Player::new(1, 0);
        after_worker(&set, &mut other, Space::GrainUtilization).unwrap();
        assert_eq!(
            other.supply.food, 0,
            "only the card owner receives the D109 food"
        );
        after_worker(&set, &mut owner_p, Space::GrainUtilization).unwrap();
        assert_eq!(owner_p.supply.food, 2);
    }

    #[test]
    // Index loops into `p.farm` mirror the farm-grid layout the test asserts on.
    #[allow(clippy::needless_range_loop)]
    fn d100_bonus_point_per_category_at_max_four() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D100".into());
        assert_eq!(end_game_bonus(&set, &p), 0);
        // fields 5 (=4 pts), pastures 4 (=4 pts), fenced stable x4 (=4 pts),
        // grain 8 (=4 pts) -> 4 categories.
        for cell in p.farm.iter_mut().skip(1).take(5) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        for i in 0..4 {
            p.pastures.push(crate::model::Pasture {
                id: i,
                cells: vec![10, 11],
                animal: None,
                quantity: 0,
            });
        }
        for (i, cell) in p.farm.iter_mut().enumerate().skip(10).take(4) {
            cell.stable = true;
            cell.tile = Tile::Pasture { id: (10 + i) as u8 };
        }
        for _ in 0..8 {
            p.supply.grain += 1;
        }
        assert_eq!(end_game_bonus(&set, &p), 4);
    }

    /// Test for D100 3-point boundary: categories at exactly 3 points should NOT
    /// count towards the bonus. This ensures a mutation of the threshold from 4 to 3
    /// would be detected.
    #[test]
    // Index loops into `p.farm` mirror the farm-grid layout the test asserts on.
    #[allow(clippy::needless_range_loop)]
    fn d100_three_point_categories_do_not_count() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D100".into());

        // Test fields boundary: 4 fields = 3 pts, 5 fields = 4 pts
        for cell in p.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        assert_eq!(
            end_game_bonus(&set, &p),
            0,
            "D100 should give 0 bonus with 4 fields (3 pts)"
        );
        p.farm[5].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert_eq!(
            end_game_bonus(&set, &p),
            1,
            "D100 should give 1 bonus with 5 fields (4 pts)"
        );

        // Reset and test pastures boundary: 3 pastures = 3 pts, 4 pastures = 4 pts
        let mut p2 = Player::new(0, 0);
        p2.played_cards.push("D100".into());
        for i in 0..3 {
            p2.pastures.push(crate::model::Pasture {
                id: i,
                cells: vec![(10 + i * 2) as usize, (11 + i * 2) as usize],
                animal: None,
                quantity: 0,
            });
        }
        assert_eq!(
            end_game_bonus(&set, &p2),
            0,
            "D100 should give 0 bonus with 3 pastures (3 pts)"
        );
        p2.pastures.push(crate::model::Pasture {
            id: 3,
            cells: vec![16, 17],
            animal: None,
            quantity: 0,
        });
        assert_eq!(
            end_game_bonus(&set, &p2),
            1,
            "D100 should give 1 bonus with 4 pastures (4 pts)"
        );

        // Reset and test grain boundary: 6 grain = 3 pts, 8 grain = 4 pts
        let mut p3 = Player::new(0, 0);
        p3.played_cards.push("D100".into());
        for _ in 0..6 {
            p3.supply.grain += 1;
        }
        assert_eq!(
            end_game_bonus(&set, &p3),
            0,
            "D100 should give 0 bonus with 6 grain (3 pts)"
        );
        p3.supply.grain += 2; // Now 8 grain = 4 pts
        assert_eq!(
            end_game_bonus(&set, &p3),
            1,
            "D100 should give 1 bonus with 8 grain (4 pts)"
        );

        // Reset and test fenced_stables boundary: 3 fenced stables = 3 pts, 4 = 4 pts
        let mut p4 = Player::new(0, 0);
        p4.played_cards.push("D100".into());
        for (i, cell) in p4.farm.iter_mut().enumerate().skip(10).take(3) {
            cell.stable = true;
            cell.tile = Tile::Pasture { id: (10 + i) as u8 };
        }
        assert_eq!(
            end_game_bonus(&set, &p4),
            0,
            "D100 should give 0 bonus with 3 fenced stables (3 pts)"
        );
        p4.farm[13].stable = true;
        p4.farm[13].tile = Tile::Pasture { id: 23 };
        assert_eq!(
            end_game_bonus(&set, &p4),
            1,
            "D100 should give 1 bonus with 4 fenced stables (4 pts)"
        );
    }

    #[test]
    fn d032_two_points_when_field_goods_snapshot_reaches_threshold() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D032".into());
        // No snapshot recorded (cardless or pre-harvest) -> no bonus.
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Boundary: 6 goods is below the printed threshold of 7.
        p.field_goods_before_final_harvest = Some(6);
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Exactly 7 -> +2.
        p.field_goods_before_final_harvest = Some(7);
        assert_eq!(end_game_bonus(&set, &p), 2);
        // 8 also qualifies.
        p.field_goods_before_final_harvest = Some(8);
        assert_eq!(end_game_bonus(&set, &p), 2);
        // Snapshot is set at the end of the final harvest field phase.
        let mut game_snapshot = Player::new(0, 0);
        game_snapshot.played_cards.push("D032".into());
        game_snapshot.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 7,
        };
        let goods: u32 = game_snapshot
            .farm
            .iter()
            .map(|cell| match cell.tile {
                Tile::Field {
                    crop: Some(_),
                    remaining,
                } => remaining as u32,
                _ => 0,
            })
            .sum();
        game_snapshot.field_goods_before_final_harvest = Some(goods);
        assert_eq!(end_game_bonus(&set, &game_snapshot), 2);
    }

    #[test]
    fn d032_snapshot_captured_before_final_harvest_decrement() {
        // Regression test for PR #378 P1: the D032 snapshot must record the
        // goods standing in fields *before* the final-harvest field phase
        // decrements them, not the reduced count afterwards.
        use crate::model::{Config, Game};

        // Build a cardless game, advance to round 14 (final harvest), and
        // stand 3 grain fields with 3 crops each = 9 goods before harvest.
        let mut game = Game::new(Config::default());
        game.public.round = 14;
        let p = &mut game.public.players[0];
        p.played_cards.push("D032".into());
        for cell in &mut p.farm[1..=3] {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            };
        }

        game.harvest_fields().unwrap();

        // Borrow ends here; re-borrow immutably for assertions.
        let p = &game.public.players[0];

        // Capture happened before the decrement: 3 + 3 + 3 = 9.
        assert_eq!(p.field_goods_before_final_harvest, Some(9));
        // The fields were consumed by the harvest (remaining now 2 each).
        assert!(p.farm[1..=3]
            .iter()
            .all(|cell| matches!(cell.tile, Tile::Field { remaining: 2, .. })));

        // End-game scoring awards +2 once the pre-harvest snapshot reaches 7.
        let d032_set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "D032".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::FieldsGoodsBeforeFinalHarvest(7),
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        assert_eq!(end_game_bonus(&d032_set, p), 2);
    }

    #[test]
    fn d032_final_harvest_counts_goods_on_owners_card_fields() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };
        use crate::model::{Config, Game};

        let card_set = set();
        for (round, farm_goods, expected_snapshot, expected_bonus) in
            [(13, 5, None, 0), (14, 4, Some(6), 0), (14, 5, Some(7), 2)]
        {
            let mut game = Game::new(Config::default());
            game.public.round = round;
            for (seat, player) in game.public.players.iter_mut().enumerate() {
                player.played_cards.push("D032".into());
                register_card_field(player, CardFieldSpec::vegetable_only("C070")).unwrap();
                resow_card_field_free(player, "C070", 0, CardFieldCrop::Vegetable).unwrap();
                if seat == 0 {
                    player.farm[2].tile = Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 3,
                    };
                    player.farm[3].tile = Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: farm_goods - 3,
                    };
                    // Stock is deliberately above the scoring threshold, but it is not standing in fields.
                    player.supply.grain = 10;
                }
            }

            game.harvest_fields().unwrap();

            let owner = &game.public.players[0];
            assert_eq!(owner.field_goods_before_final_harvest, expected_snapshot);
            assert_eq!(owner.total_card_field_goods(), 1);
            assert_eq!(end_game_bonus(&card_set, owner), expected_bonus);
            let other = &game.public.players[1];
            assert_eq!(
                other.field_goods_before_final_harvest,
                (round == 14).then_some(2)
            );
            assert_eq!(end_game_bonus(&card_set, other), 0);
        }
    }

    #[test]
    fn d032_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = set();
        let card = set.definition("D032").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("D032").is_none());
    }

    #[test]
    fn d034_four_points_only_when_stone_rooms_exceed_family() {
        let set = set();
        // Same room count as family -> 0 (boundary: rooms == family).
        let mut p = Player::new(0, 0);
        p.played_cards.push("D034".into());
        p.house = House::Stone;
        assert_eq!(p.family, 2);
        assert_eq!(p.rooms(), 2);
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Wood house with extra rooms never qualifies.
        p.farm[1].tile = Tile::Room;
        p.house = House::Wood;
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Stone house, rooms 3 > family 2 -> +4.
        p.house = House::Stone;
        assert_eq!(end_game_bonus(&set, &p), 4);
        // Larger family catches up: 3 stone rooms vs 3 family -> 0.
        p.family = 3;
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Rooms ahead again -> +4.
        p.farm[2].tile = Tile::Room;
        assert_eq!(end_game_bonus(&set, &p), 4);
    }

    #[test]
    fn d034_cost_is_wood_and_clay() {
        let set = set();
        let card = set.definition("D034").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Clay, 2)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn d030_thresholds_two_five_eight_for_three_four_five_bottom_row_majors() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // A top-row major does not advance any threshold.
        p.improvements.push(Improvement::Well);
        assert_eq!(end_game_bonus(&set, &p), 0);
        for (major, bonus) in [
            (Improvement::ClayOven, 0),
            (Improvement::StoneOven, 0),
            (Improvement::Joinery, 2),
            (Improvement::Pottery, 5),
            (Improvement::Basketry, 8),
        ] {
            p.improvements.push(major);
            assert_eq!(end_game_bonus(&set, &p), bonus, "after {major:?}");
        }
    }

    #[test]
    fn d030_less_than_three_bottom_row_majors_no_bonus() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // spec contract D030-less-than-three.
        p.improvements
            .extend([Improvement::Joinery, Improvement::Pottery]);
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn d030_bonus_counts_only_bottom_row_majors() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // 3 bottom-row majors -> +2; adding five non-bottom-row majors
        // must not raise the count or the bonus.
        p.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::Hearth4,
            Improvement::Hearth5,
            Improvement::Well,
        ]);
        assert_eq!(end_game_bonus(&set, &p), 2);
        // Two bottom-row majors mixed with others stays below the threshold.
        let mut q = Player::new(0, 0);
        q.played_cards.push("D030".into());
        q.improvements.extend([
            Improvement::Joinery,
            Improvement::Basketry,
            Improvement::Fireplace2,
            Improvement::Well,
        ]);
        assert_eq!(end_game_bonus(&set, &q), 0);
    }

    #[test]
    fn d030_cost_stone_one_three_occupations_and_printed_points_one() {
        let set = set();
        let card = set.definition("D030").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Stone, 1)]);
        // Printed points 1 live on the definition, separate from the
        // end-game bonus effect.
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3)
            }
        )));
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        // Two played occupations (D100/D105) cannot satisfy the 3-occupation
        // prerequisite even though the stone cost is affordable.
        p.played_cards.extend(["D100".into(), "D105".into()]);
        assert!(!can_play(&set, card, &p, 1, 0));
        // A third occupation (D109) opens the play.
        p.played_cards.push("D109".into());
        assert!(can_play(&set, card, &p, 1, 0));
        // Without the stone the cost alone blocks the play.
        p.supply.stone = 0;
        assert!(!can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn d030_printed_points_and_end_game_bonus_are_separate() {
        let set = set();
        let mut hand = vec!["D030".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        // Prerequisite unmet (2 occupations) -> play refuses.
        p.played_cards.extend(["D100".into(), "D105".into()]);
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D030",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        // With the third occupation the play succeeds and adds the printed
        // point immediately; the end-game bonus is still computed separately.
        p.played_cards.push("D109".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "D030",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.card_points, 1);
        assert_eq!(p.supply.stone, 0, "cost stone 1 was paid");
        // No bottom-row major -> no bonus on top of the printed point.
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Three bottom-row majors -> +2 on top of the printed point.
        p.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        assert_eq!(end_game_bonus(&set, &p), 2);
        assert_eq!(
            p.card_points, 1,
            "bonus never joins the card-points counter"
        );
    }

    // ---------------- D071 植え替え (Replanting): post-field replant ----------------

    /// D071 植え替え (Replanting): minor improvement, no cost, no
    /// prerequisite, printed points 0. The replant itself is plan-driven via
    /// `FeedingPlan::d071_replants` (see `src/harvest.rs` and
    /// `field_crop_batch3_ops::apply_d071_replanting`), so the definition
    /// carries the `ReplantLastCropAfterHarvest` vocabulary effect and no
    /// automatic on-play behaviour. Not a traveling card (Issue #715): the
    /// official appendix restricts the pass-left move to per-deck cards
    /// 001-009, so the post-play destination stays PlayedArea.
    #[test]
    fn d071_definition_replant_last_crop_after_harvest() {
        let set = set();
        let card = set.definition("D071").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        assert_eq!(card.effects[0], CardEffect::ReplantLastCropAfterHarvest);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn band_d_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "D100", "D105", "D109", "D032", "D034", "D038", "D065", "D030", "D007", "D071",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    // ---------------- D007 三つ又の矛 (Trident): round table + pass-left ----------------

    #[test]
    fn d007_definition_matches_the_bga_spec() {
        let set = set();
        let card = set.definition("D007").expect("D007 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        // The printed table is four exact-round entries plus the pass-left
        // zone-move metadata — no other effect shapes.
        let table: Vec<(u8, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::OnPlayGainIfRound {
                    round,
                    good,
                    amount,
                } => {
                    assert_eq!(*good, Good::Food, "D007 grants food only");
                    Some((*round, *amount))
                }
                CardEffect::PostPlayPassLeft => None,
                other => panic!("unexpected D007 effect: {other:?}"),
            })
            .collect();
        assert_eq!(table, vec![(3, 3), (6, 4), (9, 5), (12, 6)]);
        assert_eq!(
            card.effects
                .iter()
                .filter(|effect| matches!(effect, CardEffect::PostPlayPassLeft))
                .count(),
            1
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn d007_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D007"),
            "D007 must be registered from verified_band_d_cards"
        );
    }

    /// Build a game with D007 in `d007_seat`'s hand at `round`, with enough
    /// wood to pay its cost and zero food so the exact table grant is visible.
    fn d007_engine_game(round: u8, players: usize, d007_seat: usize) -> (Game, CardSet) {
        assert!((2..=4).contains(&players));
        assert!(d007_seat < players);
        let mut definitions = Vec::new();
        if players == 2 {
            // The A/B preset is the verified two-player pool. The band C/E
            // pools carry 3+/4+ player-count guard runs (C142, ...) that
            // cannot project at two players - a raw catalog holding them is
            // rejected by both `CardSet::validate` (PR #368) and the
            // game-entry projection - so the two-player game builds on the
            // preset plus the band-D pool, the same shape as
            // `d007_full_game_with_pass_left_replays_identically`.
            definitions.extend(
                verified_basic_card_set(2)
                    .expect("verified basic card set")
                    .definitions,
            );
            definitions.extend(verified_band_d_cards());
        } else {
            definitions.extend(verified_scoring_cards(players));
            definitions.extend(verified_minor_worker_cards(players));
            definitions.extend(
                verified_immediate_resource_cards()
                    .into_iter()
                    .filter(|c| !c.id.starts_with('E') && !c.id.starts_with('D')),
            );
            definitions.extend(verified_worker_bonus_cards(players));
            definitions.extend(
                verified_round_and_harvest_cards()
                    .into_iter()
                    .filter(|c| c.id != "A145" && c.id != "A157"),
            );
            definitions.extend(verified_passive_cards());
            definitions.extend(verified_simple_occupations(players));
            definitions.extend(verified_extra_simple_cards());
            definitions.extend(verified_band_c_cards());
            definitions.extend(verified_band_d_cards());
            definitions.extend(verified_band_e_cards());
        }
        // Drop cards whose MinimumPlayers prerequisite exceeds `players` (e.g.
        // 4-player-only cards such as C161 in a 3-player fixture), matching the
        // convention in `band_c::production_definitions`.
        definitions.retain(|c| {
            !c.effects.iter().any(|e| {
                matches!(
                    e,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(min)
                    } if usize::from(*min) > players
                )
            })
        });
        definitions.sort_by(|a, b| a.id.cmp(&b.id));
        definitions.dedup_by(|a, b| a.id == b.id);
        let set = CardSet { definitions };
        // The raw catalog carries player-count guard runs (D035, C142, ...),
        // and `CardSet::validate` by design rejects an unprojected set
        // (PR #368: 人数投影を全ゲーム入口で固定). Every game entry projects
        // exactly once — the same projection the game constructors run
        // internally — so the helper validates the projected set.
        let set = set
            .projected_for_players(players)
            .expect("card set projects for the player count");
        set.validate(players).expect("card set validates");
        let config = Config {
            players,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let probe = Game::with_cards(config.clone(), set.clone()).expect("probe deal");
        let mut hands = probe.cards.hands.clone();
        let d007_source = hands
            .iter()
            .position(|hand| hand.iter().any(|id| id == "D007"));
        let seat0_minor = hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|card| card.kind == CardKind::MinorImprovement)
            })
            .expect("seat 0 holds a minor improvement");
        // Keep the per-seat minor-improvement count stable while moving D007
        // first to seat 0, then to the requested owner.
        match d007_source {
            Some(0) => {}
            Some(seat) => {
                let displaced = hands[0].remove(seat0_minor);
                let at = hands[seat]
                    .iter()
                    .position(|id| id == "D007")
                    .expect("D007 sits in that seat");
                hands[seat][at] = displaced;
                hands[0].push("D007".into());
            }
            None => {
                hands[0].remove(seat0_minor);
                hands[0].push("D007".into());
            }
        }
        if d007_seat != 0 {
            let at0 = hands[0]
                .iter()
                .position(|id| id == "D007")
                .expect("D007 in seat 0");
            let minor_at_target = hands[d007_seat]
                .iter()
                .position(|id| {
                    set.definition(id)
                        .is_some_and(|card| card.kind == CardKind::MinorImprovement)
                })
                .expect("target seat holds a minor improvement");
            hands[0].remove(at0);
            let target_minor = hands[d007_seat].remove(minor_at_target);
            hands[d007_seat].push("D007".into());
            hands[0].push(target_minor);
        }
        let mut game =
            Game::with_cards_and_hands(config, set.clone(), hands).expect("explicit hands");
        while (game.public.revealed.len() as u8) < round {
            let card = game.hidden_round_deck.pop().expect("14 rounds only");
            game.public.revealed.push(card);
        }
        game.public.round = round;
        game.public.players[d007_seat].supply.set(Good::Wood, 1);
        game.public.players[d007_seat].supply.set(Good::Food, 0);
        (game, set)
    }

    fn play_d007_via_meeting_place(game: &mut Game) {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D007".into(),
            },
        })
        .expect("MeetingPlace + PlayMinor D007");
    }

    #[test]
    fn d007_round_table_grants_the_printed_food() {
        // Spec cases D007-normal (round 3) and D007-round12 (round 12) plus the
        // 6/9 rows of the same printed table.
        for (round, food) in [(3u8, 3u32), (6, 4), (9, 5), (12, 6)] {
            let (mut game, _set) = d007_engine_game(round, 2, 0);
            play_d007_via_meeting_place(&mut game);
            assert_eq!(
                game.public.players[0].supply.food, food,
                "round {round} must grant the printed food amount exactly once"
            );
            assert_eq!(game.public.players[0].card_points, 0);
        }
    }

    #[test]
    fn d007_grants_nothing_outside_the_table_rounds() {
        // Spec case D007-not-triggered (round 4) plus every other off-table round.
        for round in [1u8, 2, 4, 5, 7, 8, 10, 11] {
            let (mut game, _set) = d007_engine_game(round, 2, 0);
            play_d007_via_meeting_place(&mut game);
            assert_eq!(
                game.public.players[0].supply.food, 0,
                "round {round} is outside the 3/6/9/12 table"
            );
        }
    }

    #[test]
    fn d007_passes_left_once_and_leaves_no_played_trace() {
        let (mut game, _set) = d007_engine_game(3, 2, 0);
        play_d007_via_meeting_place(&mut game);
        assert_eq!(
            game.cards.hands[1]
                .iter()
                .filter(|id| id.as_str() == "D007")
                .count(),
            1,
            "D007 must move to the left neighbour's hand"
        );
        assert!(!game.cards.hands[0].iter().any(|id| id == "D007"));
        assert!(
            !game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D007"),
            "a pass-left card must not stay in played_area"
        );
        // The receiving neighbour can play it once from the new hand. In a
        // two-player game left wraps back to player 0.
        game.public.active_player = 1;
        game.public.players[1].supply.set(Good::Wood, 1);
        game.public.players[1].supply.set(Good::Food, 0);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "D007".into(),
            },
        })
        .expect("MajorImprovement + PlayMinor D007 from the received hand");
        assert_eq!(game.public.players[1].supply.food, 3);
        assert!(game.cards.hands[0].iter().any(|id| id == "D007"));
        assert!(!game.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "D007"));
    }

    #[test]
    fn d007_does_not_refire_on_subsequent_actions() {
        let (mut game, _set) = d007_engine_game(3, 2, 0);
        play_d007_via_meeting_place(&mut game);
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("DayLaborer");
        assert_eq!(
            game.public.players[0].supply.food, 5,
            "3 from D007 + 2 from DayLaborer, and nothing more"
        );
    }

    #[test]
    fn d007_full_game_with_pass_left_replays_identically() {
        let mut set = verified_basic_card_set(2).expect("verified basic card set");
        set.definitions.push(
            verified_band_d_cards()
                .into_iter()
                .find(|card| card.id == "D007")
                .expect("D007 in band D"),
        );
        let config = Config {
            players: 2,
            seed: 22,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config.clone(), set.clone()).expect("game");
        crate::policy::play_to_end(
            &mut game,
            &crate::evaluation::EvaluationPolicy,
            &crate::policy::SimpleDetails,
        )
        .expect("play to end");
        assert!(game.public.finished, "the pool game must finish");
        game.validate()
            .expect("in-game invariants hold across a pass-left");
        let replay = Game::replay_with_cards(config, set, &game.log.events)
            .expect("replay the recorded log");
        assert_eq!(
            replay.state_hash(),
            game.state_hash(),
            "the pass-left move and the round-table gain must replay identically"
        );
    }

    #[test]
    fn d007_passes_left_3p_non_wrap() {
        let owner = 1;
        let players = 3;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_3p_wrap() {
        let owner = 0;
        let players = 3;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_4p_non_wrap() {
        let owner = 3;
        let players = 4;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_4p_wrap() {
        let owner = 0;
        let players = 4;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    fn assert_d007_moved_once_to(game: &Game, owner: usize, left: usize, players: usize) {
        let count_in = |seat: usize| {
            game.cards.hands[seat]
                .iter()
                .filter(|id| id.as_str() == "D007")
                .count()
        };
        assert_eq!(
            count_in(left),
            1,
            "D007 must move to left neighbour (p+1)%n = {left} exactly once"
        );
        assert!(
            !game.cards.hands[owner].iter().any(|id| id == "D007"),
            "D007 must not remain in owner's hand"
        );
        assert!(
            !game.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "D007"),
            "a pass-left card must not stay in played_area"
        );
        for (seat, hand) in game.cards.hands.iter().enumerate().take(players) {
            if seat != left {
                assert!(
                    !hand.iter().any(|id| id == "D007"),
                    "D007 must not be misdelivered to seat {seat}"
                );
            }
        }
        game.validate()
            .expect("in-game invariants must hold across pass-left");
    }

    /// D065 spec parity (data/bga-card-specs/D065.json): cost wood 1, printed
    /// points 0, no prerequisites; the single harvest effect carries the
    /// printed threshold 2 and gain grain 1.
    #[test]
    fn d065_cost_and_effect_params_match_the_spec() {
        let card = set()
            .definition("D065")
            .expect("D065 in the band D pool")
            .clone();
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "D065 prints no prerequisites"
        );
        assert!(matches!(
            card.effects.as_slice(),
            [CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                threshold: 2,
                good: Good::Grain,
                amount: 1,
            }]
        ));
        assert_eq!(
            card.effects[0].public_tag(),
            "harvest_field_gain_if_grain_harvested_at_least"
        );
    }

    /// D065 麦ふるい dispatcher contract (D065-normal / D065-boundary): the
    /// pre-harvest count is growing grain FIELDS (remaining >= 1), one grain
    /// per field — a single field with two remaining crops is still one field
    /// and yields one grain, so the printed "at least 2 grain" is NOT met.
    #[test]
    fn d065_grants_extra_grain_only_when_two_fields_are_sown_with_grain() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = set();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("D065".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // D065-boundary: one growing grain field with 2 remaining crops yields
        // exactly one grain this phase, so the threshold of 2 is not met.
        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.grain, 0,
            "one growing grain field must not reach the printed threshold of 2"
        );

        // D065-normal: the second field makes this phase yield 2 grain, so the
        // card adds exactly 1 more (the dispatcher grants only the card bonus;
        // the field yield itself happens in harvest_fields afterwards).
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.grain, 1, "two fields -> exactly +1 grain");
    }

    /// The legacy `harvest_field_rewards` differential path keeps the same
    /// pre-harvest equivalence: it also runs before crops are taken.
    #[test]
    fn d065_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D065".into());
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.grain, 0, "one field is below the threshold");
        p.farm[4].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.grain, 1, "two fields -> exactly +1 grain");
    }

    #[test]
    fn d055_cost_points_and_effect_params_match_spec() {
        let card_set = set();
        let card = card_set
            .definitions
            .iter()
            .find(|c| c.id == "D055")
            .expect("D055");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Clay, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::VegetableSeeds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::PigMarket,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::CattleMarket,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::EasternQuarry,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );

        let mut p = Player::new(0, 0);
        assert!(!can_play(&card_set, card, &p, 1, 0));
        p.supply.wood = 1;
        assert!(!can_play(&card_set, card, &p, 1, 0));
        p.supply.clay = 1;
        assert!(can_play(&card_set, card, &p, 1, 0));
    }

    fn d055_engine_game() -> Game {
        use crate::model::{Config, Game, RoundCard};

        let mut card_set = verified_basic_card_set(2).expect("verified basic card set");
        card_set.definitions.push(
            verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == "D055")
                .expect("D055 in band D"),
        );
        let card_set = card_set
            .projected_for_players(2)
            .expect("projected 2p card set");

        let occs: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .take(14)
            .collect();
        let minors: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "D055")
            .map(|c| c.id.clone())
            .take(13)
            .collect();
        assert_eq!(occs.len(), 14);
        assert_eq!(minors.len(), 13);

        let mut hand0 = Vec::with_capacity(14);
        hand0.extend(occs[0..7].iter().cloned());
        hand0.push("D055".to_owned());
        hand0.extend(minors[0..6].iter().cloned());

        let mut hand1 = Vec::with_capacity(14);
        hand1.extend(occs[7..14].iter().cloned());
        hand1.extend(minors[6..13].iter().cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            card_set,
            vec![hand0, hand1],
            0,
        )
        .expect("explicit 7+7 hands");

        for round_card in [
            RoundCard::MajorImprovement,
            RoundCard::Fencing,
            RoundCard::GrainUtilization,
            RoundCard::SheepMarket,
            RoundCard::FamilyGrowthWithRoom,
            RoundCard::HouseRedevelopment,
            RoundCard::WesternQuarry,
            RoundCard::VegetableSeeds,
            RoundCard::PigMarket,
            RoundCard::CattleMarket,
            RoundCard::EasternQuarry,
        ] {
            if !game.public.revealed.contains(&round_card) {
                game.public.revealed.push(round_card);
            }
        }
        game.public.round = 11;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Food, 0);
        game
    }

    #[test]
    fn d055_grants_one_food_on_each_round_8_to_11_space() {
        use crate::engine::AnimalPlan;

        let mut game = d055_engine_game();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D055".into(),
            },
        })
        .expect("play D055 via MeetingPlace");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D055"));
        assert_eq!(game.public.players[0].card_points, 1);
        // MeetingPlace grants no food in Revised Edition; D055 must not trigger on it.
        assert_eq!(game.public.players[0].supply.food, 0);

        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        game.public
            .animal_accumulations
            .insert(Space::CattleMarket, 1);
        game.public.accumulations.insert(Space::EasternQuarry, 1);

        for (space, detail) in [
            (Space::VegetableSeeds, Detail::None),
            (
                Space::PigMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Boar, 1)),
            ),
            (
                Space::CattleMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, 1)),
            ),
            (Space::EasternQuarry, Detail::None),
        ] {
            game.public.workers_placed[0] = 0;
            game.public.active_player = 0;
            let before = game.public.players[0].supply.food;
            game.apply(Action { space, detail })
                .expect("owner uses round 8-11 space");
            assert_eq!(
                game.public.players[0].supply.food,
                before + 1,
                "D055 must grant 1 additional food when owner uses {space:?}"
            );
        }
    }

    #[test]
    fn d055_does_not_trigger_outside_rounds_8_to_11_or_for_opponent() {
        use crate::engine::AnimalPlan;

        let mut game = d055_engine_game();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D055".into(),
            },
        })
        .expect("play D055 via MeetingPlace");

        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        game.public.accumulations.insert(Space::WesternQuarry, 1);
        game.public.accumulations.insert(Space::Forest, 1);

        for (space, detail) in [
            (Space::Forest, Detail::None),
            (
                Space::SheepMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
            ),
            (Space::WesternQuarry, Detail::None),
        ] {
            game.public.workers_placed[0] = 0;
            game.public.active_player = 0;
            let before = game.public.players[0].supply.food;
            game.apply(Action { space, detail })
                .expect("owner uses non-R8-11 space");
            assert_eq!(
                game.public.players[0].supply.food, before,
                "D055 must not grant food on non-R8-11 space {space:?}"
            );
        }

        // Opponent using a round 8-11 space must not grant food to either player.
        let owner_before = game.public.players[0].supply.food;
        let opp_before = game.public.players[1].supply.food;
        game.public.workers_placed[1] = 0;
        game.public.active_player = 1;
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("opponent uses VegetableSeeds");
        assert_eq!(game.public.players[0].supply.food, owner_before);
        assert_eq!(game.public.players[1].supply.food, opp_before);
    }

    #[test]
    fn d040_prerequisites_points_and_alternating_schedule() {
        use crate::card_events::{dispatch_play, dispatch_start_round};
        use crate::model::{Improvement, Pasture, RoundCard, RoundSpacePayload};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = set();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "OCC1".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        let def = set
            .definition("D040")
            .expect("D040 must be registered")
            .clone();
        assert_eq!(def.points, -1);
        assert!(def.cost.is_empty());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        // Prerequisite checks: 2 fields + 1 occupation.
        let mut p_fail_fields = Player::new(0, 0);
        p_fail_fields.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p_fail_fields.played_cards.push("OCC1".into());
        assert!(!prerequisites_met(&set, &def, &p_fail_fields, 10));

        let mut p_fail_occ = Player::new(0, 0);
        p_fail_occ.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p_fail_occ.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(!prerequisites_met(&set, &def, &p_fail_occ, 10));

        let mut p = p_fail_occ;
        p.played_cards.push("OCC1".into());
        assert!(prerequisites_met(&set, &def, &p, 10));
        assert!(can_play(&set, &def, &p, 10, 0));

        // Add pasture capacity for 2 boars.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: None,
            quantity: 0,
        });
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };

        // Play in round 10 -> schedules R11(Clay 1), R12(Boar 1), R13(Clay 1), R14(Boar 1).
        p.played_cards.push("D040".into());
        let mut players = vec![p, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market: Vec<Improvement> = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_play(
            &set,
            0,
            "D040",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            10,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();

        let scheduled: Vec<(u8, RoundSpacePayload)> = players[0]
            .round_space_deliveries
            .iter()
            .flat_map(|(r, entries)| entries.iter().map(move |e| (*r, e.payload)))
            .collect();
        assert_eq!(
            scheduled,
            vec![
                (
                    11,
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1
                    }
                ),
                (
                    12,
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1
                    }
                ),
                (
                    13,
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1
                    }
                ),
                (
                    14,
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1
                    }
                ),
            ]
        );

        let mut accumulations = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let revealed = vec![RoundCard::MajorImprovement];
        for round in 11..=14 {
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut market,
                &mut well,
                round,
                &used,
                &mut accumulations,
                &mut budget,
                &mut uses,
                &mut uses_game,
                &limits,
                &mut pending,
                &revealed,
            )
            .unwrap();
        }
        assert_eq!(players[0].supply.clay, 2);
        assert_eq!(players[0].animal_count(Animal::Boar), 2);
        assert!(players[0].round_space_deliveries.is_empty());

        // Playing in round 14 schedules nothing.
        let mut last_round_players = vec![Player::new(0, 0), Player::new(1, 0)];
        last_round_players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        last_round_players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        last_round_players[0].played_cards.push("OCC1".into());
        last_round_players[0].played_cards.push("D040".into());
        dispatch_play(
            &set,
            0,
            "D040",
            0,
            &mut cards,
            &mut last_round_players,
            &mut market,
            &mut well,
            14,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
        assert!(last_round_players[0].round_space_deliveries.is_empty());
    }

    #[test]
    fn d041_prerequisites_cost_and_alternating_schedule() {
        use crate::card_events::{dispatch_play, dispatch_start_round};
        use crate::model::{Improvement, Pasture, RoundCard, RoundSpacePayload};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = set();
        for id in ["OCC1", "OCC2", "OCC3"] {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let def = set
            .definition("D041")
            .expect("D041 must be registered")
            .clone();
        assert_eq!(def.points, 0);
        assert_eq!(def.cost, vec![(Good::Wood, 2)]);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        // Prerequisite and cost checks: 3 occupations and 2 wood.
        let mut p = Player::new(0, 0);
        p.played_cards.push("OCC1".into());
        p.played_cards.push("OCC2".into());
        assert!(!prerequisites_met(&set, &def, &p, 10));
        p.played_cards.push("OCC3".into());
        assert!(prerequisites_met(&set, &def, &p, 10));
        assert!(!can_play(&set, &def, &p, 10, 0));
        p.supply.wood = 2;
        assert!(can_play(&set, &def, &p, 10, 0));

        // Add pasture capacity for 2 sheep.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: None,
            quantity: 0,
        });
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };

        // Play in round 10 -> schedules R11(Food 1), R12(Sheep 1), R13(Food 1), R14(Sheep 1).
        p.played_cards.push("D041".into());
        let mut players = vec![p, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market: Vec<Improvement> = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_play(
            &set,
            0,
            "D041",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            10,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();

        let scheduled: Vec<(u8, RoundSpacePayload)> = players[0]
            .round_space_deliveries
            .iter()
            .flat_map(|(r, entries)| entries.iter().map(move |e| (*r, e.payload)))
            .collect();
        assert_eq!(
            scheduled,
            vec![
                (
                    11,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1
                    }
                ),
                (
                    12,
                    RoundSpacePayload::Animal {
                        animal: Animal::Sheep,
                        amount: 1
                    }
                ),
                (
                    13,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1
                    }
                ),
                (
                    14,
                    RoundSpacePayload::Animal {
                        animal: Animal::Sheep,
                        amount: 1
                    }
                ),
            ]
        );

        let mut accumulations = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let revealed = vec![RoundCard::MajorImprovement];
        for round in 11..=14 {
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut market,
                &mut well,
                round,
                &used,
                &mut accumulations,
                &mut budget,
                &mut uses,
                &mut uses_game,
                &limits,
                &mut pending,
                &revealed,
            )
            .unwrap();
        }
        assert_eq!(players[0].supply.food, 2);
        assert_eq!(players[0].animal_count(Animal::Sheep), 2);
        assert!(players[0].round_space_deliveries.is_empty());

        // Playing in round 14 schedules nothing.
        let mut last_round_players = vec![Player::new(0, 0), Player::new(1, 0)];
        last_round_players[0].played_cards.push("OCC1".into());
        last_round_players[0].played_cards.push("OCC2".into());
        last_round_players[0].played_cards.push("OCC3".into());
        last_round_players[0].played_cards.push("D041".into());
        dispatch_play(
            &set,
            0,
            "D041",
            0,
            &mut cards,
            &mut last_round_players,
            &mut market,
            &mut well,
            14,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
        assert!(last_round_players[0].round_space_deliveries.is_empty());
    }

    #[test]
    fn d141_definition_has_grain_seeds_trigger() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let card = set.definition("D141").expect("D141 missing from band_d");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(matches!(
            card.effects.last(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerGain {
                space: Space::GrainSeeds,
                good: Good::Grain,
                amount: 1
            }
        )));
    }

    #[test]
    fn d141_grants_grain_on_play_and_only_on_grain_seeds_space() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let mut hand = vec!["D141".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D141", CardKind::Occupation, 1, 0)
            .expect("D141 should be playable");
        assert_eq!(p.supply.grain, 1, "D141 grants 1 grain on play");

        for space in [
            Space::GrainSeeds,
            Space::GrainUtilization,
            Space::Cultivation,
            Space::VegetableSeeds,
            Space::DayLaborer,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(
            p.supply.grain, 2,
            "D141 grants +1 grain only on GrainSeeds (not Sow/Cultivation)"
        );
    }

    // ---------------- D038 搾乳台 (Milking Stool) ----------------

    #[test]
    fn d038_definition_matches_bga_spec() {
        let set = set();
        let card = set.definition("D038").expect("D038 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::CattleThresholds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CattlePerTwo,
                },
            ]
        );
    }

    #[test]
    fn d038_legal_play_requires_two_occupations() {
        let set = set();
        let mut hand = vec!["D038".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;

        // 0 occupations -> refused.
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 1 occupation -> still refused.
        p.played_cards.push("D100".into());
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations -> succeeds and pays 1 wood.
        p.played_cards.push("D105".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.wood, 0);
        assert!(p.played_cards.iter().any(|id| id == "D038"));
    }

    #[test]
    fn d038_dispatcher_harvest_field_cattle_thresholds() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = set();
        let cases = [(0u32, 0u32), (1, 1), (2, 1), (3, 2), (4, 2), (5, 3), (6, 3)];
        for (cattle, expected_food) in cases {
            let mut cards = CardState::default();
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("D038".into());
            if cattle > 0 {
                players[0].pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = 100;
            let mut card_uses = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;

            dispatch_harvest_field(
                &set,
                0,
                &mut cards,
                &mut players,
                &mut vec![],
                &mut BTreeMap::new(),
                4,
                &used_spaces,
                &BTreeMap::new(),
                &mut event_budget,
                &mut card_uses,
                &card_use_limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                players[0].supply.food, expected_food,
                "dispatcher harvest food mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d038_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = set();
        for (cattle, expected_food) in [(0u32, 0u32), (1, 1), (3, 2), (5, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D038".into());
            if cattle > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            harvest_field_rewards(&set, &mut p).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "legacy harvest food mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d038_end_game_bonus_one_point_per_two_cattle() {
        let set = set();
        for (cattle, expected_bonus) in
            [(0u32, 0i32), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2), (6, 3)]
        {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D038".into());
            if cattle > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            assert_eq!(
                end_game_bonus(&set, &p),
                expected_bonus,
                "end-game bonus mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d098_transactor_collects_only_building_resources_before_final_harvest() {
        let mut set = verified_basic_card_set(2).unwrap();
        for def in verified_band_d_cards() {
            if def.id == "D098" && set.definition("D098").is_none() {
                set.definitions.push(def);
            }
        }
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && c.id != "D098");
            for hand in &mut hands {
                for _ in 0..7 {
                    if let Some(c) = cards.next() {
                        hand.push(c.id.clone());
                    }
                }
            }
        }
        hands[0][0] = "D098".to_owned();
        let mut game = crate::model::Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].played_cards.push("D098".into());
        for p in &mut game.public.players {
            p.supply.food = 20;
        }
        game.public.accumulations.clear();
        game.public.accumulations.insert(Space::Forest, 3);
        game.public.accumulations.insert(Space::ClayPit, 2);
        game.public.accumulations.insert(Space::Fishing, 4);
        crate::accum_hetero_ops::place_good_on_space(
            &mut game.public,
            2,
            Space::GrainUtilization,
            Good::Stone,
            2,
            crate::accum_hetero_ops::ItemSource::GeneralSupply,
        )
        .unwrap();
        crate::accum_hetero_ops::place_good_on_space(
            &mut game.public,
            2,
            Space::GrainUtilization,
            Good::Grain,
            1,
            crate::accum_hetero_ops::ItemSource::GeneralSupply,
        )
        .unwrap();
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 2);

        let feeding = vec![
            crate::harvest::FeedingPlan::default(),
            crate::harvest::FeedingPlan::default(),
        ];
        let breeding = vec![
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
                e090_plows: 0,
            },
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
                e090_plows: 0,
            },
        ];

        // Round 4 harvest: D098 must NOT collect board goods yet.
        game.public.round = 4;
        game.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            true,
        )
        .unwrap();
        assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&3));
        assert_eq!(game.public.accumulations.get(&Space::ClayPit), Some(&2));
        assert_eq!(
            crate::accum_hetero_ops::good_on_space(
                &game.public,
                2,
                Space::GrainUtilization,
                Good::Grain
            ),
            1
        );

        let wood_before = game.public.players[0].supply.wood;
        let clay_before = game.public.players[0].supply.clay;
        let grain_before = game.public.players[0].supply.grain;
        let stone_before = game.public.players[0].supply.stone;

        // Overflow cannot partially remove goods from either board store.
        let mut saturated = game.search_clone();
        saturated.public.round = 14;
        saturated.public.players[0].supply.stone = u32::MAX;
        assert!(saturated
            .run_harvest_from_stage(
                crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
                &feeding,
                &breeding,
                None,
                true,
            )
            .is_err());
        assert_eq!(saturated.public.accumulations, game.public.accumulations);
        assert_eq!(
            saturated.public.space_extra_goods,
            game.public.space_extra_goods
        );
        assert_eq!(saturated.public.players[0].supply.wood, wood_before);
        assert_eq!(saturated.public.players[0].supply.stone, u32::MAX);

        // Both native and added building resources are taken; the grain,
        // fishing food, and animals remain on the board.
        game.public.round = 14;
        game.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            true,
        )
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, wood_before + 3);
        assert_eq!(game.public.players[0].supply.clay, clay_before + 2);
        assert_eq!(game.public.players[0].supply.grain, grain_before);
        assert_eq!(game.public.players[0].supply.stone, stone_before + 2);
        assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&4));
        assert_eq!(
            game.public.space_extra_goods[&Space::GrainUtilization],
            std::collections::BTreeMap::from([(Good::Grain, 1)])
        );
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            Some(&2)
        );
    }

    #[test]
    fn d092_child_ombudsman_offers_family_growth_from_round_5_for_minus_2_points() {
        let mut set = verified_basic_card_set(2).expect("basic card set");
        for c in verified_band_d_cards() {
            if c.id == "D092" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].to_vec());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].to_vec());
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 92,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .expect("init game");
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 5;
        game.public.players[0].played_cards.push("D092".into());
        // Add a 3rd room so seat 0 has an empty room (family = 2, rooms = 3).
        game.public.players[0].farm[1].tile = crate::model::Tile::Room;

        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless D092 declines growth");
        assert!(headless.pending.is_none());
        assert_eq!(headless.public.players[0].family, 2);
        assert_eq!(headless.public.players[0].bonus_points, 0);

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("DayLaborer pauses for D092");
        assert!(
            game.pending.is_some(),
            "D092 should pause with a pending decision"
        );

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("resolve D092 confirmed");
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].bonus_points, -2);
    }

    #[test]
    fn d092_child_ombudsman_does_not_trigger_before_round_5() {
        let mut set = verified_basic_card_set(2).expect("basic card set");
        for c in verified_band_d_cards() {
            if c.id == "D092" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].to_vec());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].to_vec());
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 93,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .expect("init game");
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 4;
        game.public.players[0].played_cards.push("D092".into());
        game.public.players[0].farm[1].tile = crate::model::Tile::Room;

        game.apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("DayLaborer completes without D092 before round 5");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].bonus_points, 0);
    }

    #[test]
    fn d078_d047_d120_on_play_round_space_deliveries() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["D078", "D047", "D120"] {
            let def = verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "D078" | "D047" | "D120"));
        for i in 0..6 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_MI_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        for i in 0..3 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && !c.id.starts_with("TEST_"));
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.cards.undealt.retain(|id| !id.starts_with("TEST_"));
        game.public.players[0].played_cards.extend(
            [
                "TEST_MI_0",
                "TEST_MI_1",
                "TEST_MI_2",
                "TEST_MI_3",
                "TEST_MI_4",
                "TEST_MI_5",
                "TEST_OCC_0",
                "TEST_OCC_1",
                "TEST_OCC_2",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.reed = 1;
        let food_before = game.public.players[0].supply.food;
        game.public.players[0].supply.food += 1;

        // Round 1: seat 0 plays D078 (free, +1 reed on R2..=R4) via MeetingPlace,
        // and D120 (+1 clay on R6..=R14) via Lessons.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D078".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D120".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2 start: D078 delivers +1 reed (was 1 -> 2), D120 has not started yet (0 clay).
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.reed, 2);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Round 2: seat 0 plays D047 (costs 1 stone + 1 reed, places 2 food on R3..=R14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D047".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::DayLaborer, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        // Round 3 start: D078 delivers +1 reed (2-1+1=2), D047 delivers +2 food (+2 from DayLaborer = +4).
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.reed, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
    }

    #[test]
    fn d127_reachable_through_three_plus_registry() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let def = set
            .definition("D127")
            .expect("D127 must be in verified_band_d_three_plus_player_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
    }

    #[test]
    fn d127_hardworking_man_action_space_condition_and_combined_action() {
        use crate::anytime_free_action_ops::{
            apply_hardworking_man_action, hardworking_man_condition_met, HardworkingManError,
            RenovationHouseMaterial,
        };
        use crate::model::Supply;

        assert!(hardworking_man_condition_met(2, &[3, 4]));
        assert!(!hardworking_man_condition_met(2, &[2, 4]));
        assert!(!hardworking_man_condition_met(3, &[3, 3]));

        // Condition met: take Day Laborer (+2 food, no combos) + 1 Wood Room + Major Improvement (2 Clay).
        let mut supply = Supply::default();
        supply.set(Good::Wood, 5);
        supply.set(Good::Reed, 2);
        supply.set(Good::Clay, 2);
        let out = apply_hardworking_man_action(
            &mut supply,
            3,
            true,
            2,
            &[3, 4],
            RenovationHouseMaterial::Wood,
            1,
            Some(&[(Good::Clay, 2)]),
            false,
        )
        .expect("D127 combined action should succeed when all others have more rooms");
        assert_eq!(out.food_gained, 2);
        assert!(!out.triggers_day_laborer_combos);
        assert_eq!(out.rooms_built, 1);
        assert!(out.major_improvement_acquired);
        assert_eq!(supply.get(Good::Food), 2);
        assert_eq!(supply.get(Good::Wood), 0);
        assert_eq!(supply.get(Good::Reed), 0);
        assert_eq!(supply.get(Good::Clay), 0);

        // Rejects non-owner, 2-player, equal room counts, and minor improvements.
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                2,
                true,
                2,
                &[3],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::InsufficientPlayerCount)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                false,
                2,
                &[3, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::OwnerOnlySpace)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                true,
                2,
                &[2, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::RoomCountConditionNotMet)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                true,
                2,
                &[3, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                true,
            ),
            Err(HardworkingManError::MinorImprovementForbidden)
        );
    }

    #[test]
    fn d157_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D157"),
            "D157 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d033_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D033"),
            "D033 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d027_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D027"),
            "D027 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d111_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D111"),
            "D111 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d157_sole_five_people_cross_player_scoring() {
        let defs = verified_band_d_three_plus_player_cards();
        let mut p0 = Player::new(0, 0);
        let mut p1 = Player::new(1, 0);
        let mut p2 = Player::new(2, 0);
        p0.played_cards.push("D157".into());
        p0.family = 5;
        p1.family = 4;
        p2.family = 3;
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(
                &[p0.clone(), p1.clone(), p2.clone()],
                &defs
            ),
            vec![3, 0, 0]
        );
        // Another player also has 5 family members -> no bonus.
        p1.family = 5;
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(&[p0, p1, p2], &defs),
            vec![0, 0, 0]
        );
    }

    #[test]
    fn d033_summer_house_stone_house_adjacent_unused_bonus() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D033".into());
        // Default rooms at 0 (0,0) and 5 (0,1): orthogonal unused neighbors are 1, 6, 10 (3 cells).
        p.house = crate::model::House::Wood;
        assert_eq!(end_game_bonus(&set, &p), 0);
        p.house = crate::model::House::Clay;
        assert_eq!(end_game_bonus(&set, &p), 0);
        p.house = crate::model::House::Stone;
        assert_eq!(end_game_bonus(&set, &p), 6);

        // Stables and fields are not unused spaces.
        p.farm[1].stable = true;
        assert_eq!(end_game_bonus(&set, &p), 4);
        p.farm[6].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(end_game_bonus(&set, &p), 2);
    }

    #[test]
    fn d027_retraining_major_swap_roundtrip() {
        use crate::anytime_free_action_ops::{apply_retraining_major_swap, RetrainingSwap};
        use crate::model::Improvement;

        let mut owned = vec![Improvement::Joinery];
        let mut market = vec![Improvement::Pottery, Improvement::Basketry];
        apply_retraining_major_swap(&mut owned, &mut market, RetrainingSwap::JoineryToPottery)
            .unwrap();
        assert_eq!(owned, vec![Improvement::Pottery]);
        assert!(market.contains(&Improvement::Joinery));
        assert!(!market.contains(&Improvement::Pottery));

        apply_retraining_major_swap(&mut owned, &mut market, RetrainingSwap::PotteryToBasketry)
            .unwrap();
        assert_eq!(owned, vec![Improvement::Basketry]);
        assert!(market.contains(&Improvement::Pottery));

        // Fails if source improvement is not owned.
        assert!(apply_retraining_major_swap(
            &mut owned,
            &mut market,
            RetrainingSwap::JoineryToPottery
        )
        .is_err());
    }

    #[test]
    fn d111_has_repeating_renovation_round_space_placement() {
        let set = set();
        let def = set.definition("D111").expect("D111 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
                good: Good::Food,
                amount: 1,
                rounds: 6,
            }
        )));
        assert!(def
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::StartRoundCollectOwnRoundSpace)));
    }

    #[test]
    fn d014_reachable_through_the_default_registry() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let def = set
            .definition("D014")
            .expect("D014 must be in verified_band_d_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert_eq!(def.points, 0);
    }

    #[test]
    fn d014_hammer_crusher_pre_stone_renovation_and_optional_room_build() {
        use crate::anytime_free_action_ops::{
            apply_hammer_crusher_before_stone_renovation, RenovationError, RenovationHouseMaterial,
        };
        use crate::model::Supply;

        // Without extra room build: +2 clay and +1 reed gained before stone renovation pays the 1 reed cost.
        let mut supply = Supply::default();
        supply.set(Good::Stone, 2);
        let out = apply_hammer_crusher_before_stone_renovation(
            &mut supply,
            RenovationHouseMaterial::Clay,
            2,
            0,
        )
        .expect("Clay -> Stone without room build should succeed");
        assert_eq!(out.rooms_built, 0);
        assert_eq!(out.final_rooms, 2);
        assert_eq!(out.house, RenovationHouseMaterial::Stone);
        assert_eq!(supply.get(Good::Clay), 2);
        assert_eq!(supply.get(Good::Reed), 0);
        assert_eq!(supply.get(Good::Stone), 0);

        // With 1 extra clay room built before renovation: +2 clay and +1 reed help pay both room & renovation.
        let mut supply_with_room = Supply::default();
        supply_with_room.set(Good::Clay, 3);
        supply_with_room.set(Good::Reed, 2);
        supply_with_room.set(Good::Stone, 3);
        let out = apply_hammer_crusher_before_stone_renovation(
            &mut supply_with_room,
            RenovationHouseMaterial::Clay,
            2,
            1,
        )
        .expect("Clay -> Stone with 1 extra room should succeed");
        assert_eq!(out.rooms_built, 1);
        assert_eq!(out.final_rooms, 3);
        assert_eq!(supply_with_room.get(Good::Clay), 0);
        assert_eq!(supply_with_room.get(Good::Reed), 0);
        assert_eq!(supply_with_room.get(Good::Stone), 0);

        // Rejects non-Clay source house and preserves supply atomically on insufficient Stone.
        let mut wood_supply = Supply::default();
        wood_supply.set(Good::Stone, 2);
        assert_eq!(
            apply_hammer_crusher_before_stone_renovation(
                &mut wood_supply,
                RenovationHouseMaterial::Wood,
                2,
                0,
            ),
            Err(RenovationError::InvalidSourceMaterial(
                RenovationHouseMaterial::Wood
            ))
        );
        assert_eq!(wood_supply.get(Good::Clay), 0);

        let mut short_stone = Supply::default();
        short_stone.set(Good::Clay, 3);
        short_stone.set(Good::Reed, 2);
        short_stone.set(Good::Stone, 2);
        assert_eq!(
            apply_hammer_crusher_before_stone_renovation(
                &mut short_stone,
                RenovationHouseMaterial::Clay,
                2,
                1,
            ),
            Err(RenovationError::InsufficientResource {
                good: Good::Stone,
                required: 3,
                available: 2,
            })
        );
        assert_eq!(short_stone.get(Good::Clay), 3);
        assert_eq!(short_stone.get(Good::Reed), 2);
        assert_eq!(short_stone.get(Good::Stone), 2);
    }

    // D123 改築準備 (Renovation Preparer): dispatcher-level pin ported from
    // PR #1441 and renamed to main's `AfterRoomBuildGain` vocabulary
    // (main #1570 superseded #1441's duplicate `AfterBuildRoomGain`).
    // End-to-end coverage (A149 extra builds, rollback, replay) lives in
    // `tests/d123_renovation_prep.rs`; this pins the definition and the
    // per-material room-delta gains directly at the clay-construction
    // dispatcher.
    #[test]
    fn d123_definition_and_dispatcher_room_material_gains() {
        use std::collections::BTreeMap;

        let set = set();
        let def = set
            .definitions
            .iter()
            .find(|c| c.id == "D123")
            .expect("D123 must be in verified_band_d_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::AfterRoomBuildGain {
                    house: House::Wood,
                    good: Good::Clay,
                    amount: 2,
                },
                CardEffect::AfterRoomBuildGain {
                    house: House::Clay,
                    good: Good::Stone,
                    amount: 2,
                },
            ]
        );

        let run_dispatch = |prev: &Player, after: Player| -> Player {
            let mut players = vec![after];
            let mut cards = CardState::default();
            let mut market = vec![];
            let mut delayed_well = BTreeMap::new();
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;
            crate::card_events::dispatch_after_clay_construction(
                &set,
                0,
                prev,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                &used_spaces,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
            )
            .unwrap();
            players.remove(0)
        };

        // 1 wood room built -> +2 clay, 0 stone.
        let mut prev_wood = Player::new(0, 0);
        prev_wood.played_cards.push("D123".into());
        let mut after_wood = prev_wood.clone();
        after_wood.farm[1].tile = Tile::Room;
        let out_wood = run_dispatch(&prev_wood, after_wood);
        assert_eq!(out_wood.supply.clay, 2);
        assert_eq!(out_wood.supply.stone, 0);

        // 2 clay rooms built -> 0 clay, +4 stone.
        let mut prev_clay = Player::new(0, 0);
        prev_clay.house = House::Clay;
        prev_clay.played_cards.push("D123".into());
        let mut after_clay = prev_clay.clone();
        after_clay.farm[1].tile = Tile::Room;
        after_clay.farm[2].tile = Tile::Room;
        let out_clay = run_dispatch(&prev_clay, after_clay);
        assert_eq!(out_clay.supply.clay, 0);
        assert_eq!(out_clay.supply.stone, 4);

        // 1 stone room built -> no gain.
        let mut prev_stone = Player::new(0, 0);
        prev_stone.house = House::Stone;
        prev_stone.played_cards.push("D123".into());
        let mut after_stone = prev_stone.clone();
        after_stone.farm[1].tile = Tile::Room;
        let out_stone = run_dispatch(&prev_stone, after_stone);
        assert_eq!(out_stone.supply.clay, 0);
        assert_eq!(out_stone.supply.stone, 0);

        // Renovation Wood -> Clay with no new rooms -> no gain.
        let mut after_reno = prev_wood.clone();
        after_reno.house = House::Clay;
        let out_reno = run_dispatch(&prev_wood, after_reno);
        assert_eq!(out_reno.supply.clay, 0);
        assert_eq!(out_reno.supply.stone, 0);
    }

    // D163 旅する壁職人 (Journeyman Bricklayer): definition pin and the
    // contract cases of data/bga-card-tests/D163.json driven through the
    // clay-construction dispatcher (the site both `engine::renovate` and the
    // Build Rooms action reach). These pins cover the five contract ids plus
    // the per-room unit for a two-stone-room action.
    #[test]
    fn d163_definition_and_other_player_stone_construction_gains() {
        use std::collections::BTreeMap;

        // D163 lives in the player-count-restricted deck (a leading
        // MinimumPlayers(4) run covers every effect, so it must not sit in
        // `verified_band_d_cards`, which 3-player raw-set fixtures project).
        let set = CardSet {
            definitions: verified_band_d_cards()
                .into_iter()
                .chain(verified_band_d_three_plus_player_cards())
                .collect(),
        };
        let def = set
            .definitions
            .iter()
            .find(|c| c.id == "D163")
            .expect("D163 must be in verified_band_d_three_plus_player_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 2
                },
                CardEffect::AfterOtherPlayerRenovationToHouseGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1
                },
                CardEffect::AfterOtherPlayerRoomBuildGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1
                },
            ]
        );

        // Contract D163-on-play-stone: playing D163 grants 2 stone.
        let mut hand = vec!["D163".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D163", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.stone, 2);
        assert_eq!(p.played_cards, vec!["D163"]);

        // Seat 0 owns D163; seat 1 is the acting player (seat 2 pads the
        // table so the other-player scan has a third seat to skip).
        fn run_clay_construction(
            set: &CardSet,
            owner: &Player,
            prev_actor: &Player,
            after_actor: Player,
        ) -> Vec<Player> {
            let mut players = vec![owner.clone(), after_actor, Player::new(2, 0)];
            let mut cards = CardState::default();
            let mut market = vec![];
            let mut delayed_well = BTreeMap::new();
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;
            crate::card_events::dispatch_after_clay_construction(
                set,
                1,
                prev_actor,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                &used_spaces,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
            )
            .unwrap();
            players
        }

        let owner = {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D163".into());
            p
        };

        // Contract D163-other-player-stone-action: another player renovates
        // clay -> stone and the owner gains 1 stone. (A direct wood -> stone
        // renovation fires the same way; the gate is the post-action house.)
        let mut prev_clay = Player::new(1, 0);
        prev_clay.house = House::Clay;
        let mut after_stone = prev_clay.clone();
        after_stone.house = House::Stone;
        let players = run_clay_construction(&set, &owner, &prev_clay, after_stone);
        assert_eq!(players[0].supply.stone, 1);

        // Contract D163-other-player-clay-renovation-no-trigger: wood -> clay
        // fires nothing (the printed target is the stone house).
        let prev_wood = Player::new(1, 0);
        let mut after_clay = prev_wood.clone();
        after_clay.house = House::Clay;
        let players = run_clay_construction(&set, &owner, &prev_wood, after_clay);
        assert_eq!(players[0].supply.stone, 0);

        // Contract D163-other-player-stone-room: another player already in a
        // stone house builds one stone room; 1 stone per room.
        let mut prev_stone = Player::new(1, 0);
        prev_stone.house = House::Stone;
        let mut after_room = prev_stone.clone();
        after_room.farm[1].tile = Tile::Room;
        let players = run_clay_construction(&set, &owner, &prev_stone, after_room);
        assert_eq!(players[0].supply.stone, 1);

        // The printed "builds a stone room" is per room: a two-room action
        // pays twice (docs/rule-decisions.md 2026-12-14 D162-D166 plan A).
        let mut after_two_rooms = prev_stone.clone();
        after_two_rooms.farm[1].tile = Tile::Room;
        after_two_rooms.farm[2].tile = Tile::Room;
        let players = run_clay_construction(&set, &owner, &prev_stone, after_two_rooms);
        assert_eq!(players[0].supply.stone, 2);

        // Contract D163-own-stone-renovation-no-trigger: the owner's own
        // renovation never fires (seat 0 acts while D163 sits on seat 0).
        let mut owner_clay = owner.clone();
        owner_clay.house = House::Clay;
        let mut owner_stone = owner_clay.clone();
        owner_stone.house = House::Stone;
        let mut players = vec![owner_stone, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market = vec![];
        let mut delayed_well = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_after_clay_construction(
            &set,
            0,
            &owner_clay,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut delayed_well,
            1,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(players[0].supply.stone, 0);
    }

    #[test]
    fn d125_forest_trader_offers_optional_building_resource_purchase() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let d125 = verified_band_d_cards()
            .into_iter()
            .find(|c| c.id == "D125")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = d125;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["D125".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "D125")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 125,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, 5);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D125".into(),
            },
        })
        .expect("playing D125 succeeds");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        let food_before = game.public.players[0].supply.get(Good::Food);
        let stone_before = game.public.players[0].supply.get(Good::Stone);
        game.apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("Forest triggers D125 optional building resource buy");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "good": "stone" }),
        })
        .expect("buying 1 stone for 2 food via D125 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 2
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            stone_before + 1
        );
    }

    #[test]
    fn d057_wholesale_market_and_d108_stonecutter_engine_and_feeding() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["D057", "D108"] {
            let def = verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "D057" | "D108"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let d108 = set.definition("D108").unwrap();
        assert!(d108.effects.iter().any(|e| matches!(
            e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Stone, 1)]
                    && options[0].receive_food == 3
        )));
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.vegetable = 2;
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 plays D057 (costs 1 wood + 2 veg, places 1 food on R2..=R14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D057".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::ReedBank, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
    }

    #[test]
    fn d145_roof_examiner_major_improvement_threshold_tiers() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        let all_majors = [
            Improvement::Fireplace2,
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::Joinery,
            Improvement::Pottery,
        ];
        // Spec eligibility is "2": "no", so the dealing pool must drop D145 at
        // two players and keep it at three, where the trailing
        // MinimumPlayers(3) guard passes (data/bga-card-specs/D145.json).
        let pool_2p = crate::cards::card_set_for_game(2, true);
        assert!(
            pool_2p.definition("D145").is_none(),
            "D145 must be dropped from the two-player pool"
        );
        let set = crate::cards::card_set_for_game(3, true);
        assert!(
            set.definition("D145").is_some(),
            "D145 must stay in the three-player pool"
        );
        let mut hands = vec![vec!["D145".into()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != "D145" && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let occupied = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(available.by_ref().take(7 - occupied).map(|c| c.id.clone()));
            }
        }
        for (major_count, expected_reed) in [(0usize, 0u32), (1, 2), (2, 3), (3, 4), (4, 5), (5, 5)]
        {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    seed: 0,
                    additional_action_space_enabled: false,
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            game.public.players[0].improvements = all_majors[..major_count].to_vec();
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D145".into(),
                },
            })
            .unwrap();
            assert_eq!(
                game.public.players[0].supply.reed, expected_reed,
                "D145 reed mismatch for {major_count} major improvements"
            );
        }
    }

    // --- D083 残飯 (Pigswill) --------------------------------------------

    /// Printed definition: minor improvement with no base cost — the OR cost
    /// (2 food / 1 grain) rides on `OnPlayPayAlternativeCost` — 0 points, the
    /// Fencing after-worker boar grant, played-area destination.
    #[test]
    fn d083_definition_alternative_cost_and_fencing_boar() {
        let set = set();
        let card = set.definition("D083").expect("D083 defined");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
                },
                CardEffect::AfterWorkerGainAnimal {
                    space: Space::Fencing,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ]
        );
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    /// The production after-worker dispatcher: the owner's Fencing use must
    /// pause on the shared animal-placement decision (boar, 1) while every
    /// other space and every other actor's use stays silent. The boar is not
    /// a supply good, so the owner state itself is unchanged until the
    /// placement decision is resolved.
    #[test]
    fn d083_owner_fencing_use_offers_boar_placement() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use crate::pending::{PendingDecision, PendingKind};
        use std::collections::{BTreeMap, BTreeSet};

        fn dispatch(
            set: &CardSet,
            owner: &Player,
            actor: usize,
            space: Space,
        ) -> (Player, Option<PendingDecision>) {
            let mut cards = CardState::default();
            let mut players = vec![owner.clone(), Player::new(1, 0)];
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well = BTreeMap::new();
            let mut event_budget = 64u32;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            let used_spaces = BTreeSet::new();
            let mut accumulations = BTreeMap::new();
            let animal_accumulations = BTreeMap::new();
            dispatch_after_worker(
                set,
                actor,
                space,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                0,
                &used_spaces,
                &mut accumulations,
                &animal_accumulations,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
                &mut BTreeMap::new(),
            )
            .expect("dispatch must succeed");
            (players[0].clone(), pending)
        }

        let set = set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("D083".into());

        let (owner_after, pending) = dispatch(&set, &owner, 0, Space::Fencing);
        assert!(matches!(
            &pending
                .expect("the owner's Fencing use must pause for placement")
                .kind,
            PendingKind::ChooseAnimalPlacement {
                animal: Animal::Boar,
                amount: 1,
                ..
            }
        ));
        assert_eq!(
            owner_after.supply, owner.supply,
            "the gained boar is not a supply good"
        );

        let (_, other_space_pending) = dispatch(&set, &owner, 0, Space::Forest);
        assert!(
            other_space_pending.is_none(),
            "only the Fencing space triggers D083"
        );
        let (_, other_actor_pending) = dispatch(&set, &owner, 1, Space::Fencing);
        assert!(
            other_actor_pending.is_none(),
            "another player's Fencing use must not trigger the owner's D083"
        );
    }

    /// Two-player engine game with one `D083` in seat 0's minor slot (same
    /// recipe as `d055_engine_game`).
    fn d083_engine_game() -> Game {
        let mut card_set = verified_basic_card_set(2).expect("verified basic card set");
        card_set.definitions.push(
            verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == "D083")
                .expect("D083 in band D"),
        );
        let card_set = card_set
            .projected_for_players(2)
            .expect("projected 2p card set");

        let occs: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .take(14)
            .collect();
        let minors: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "D083")
            .map(|c| c.id.clone())
            .take(13)
            .collect();
        assert_eq!(occs.len(), 14);
        assert_eq!(minors.len(), 13);

        let mut hand0 = Vec::with_capacity(14);
        hand0.extend(occs[0..7].iter().cloned());
        hand0.push("D083".to_owned());
        hand0.extend(minors[0..6].iter().cloned());

        let hand1: Vec<String> = occs[7..14]
            .iter()
            .chain(minors[6..13].iter())
            .cloned()
            .collect();

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            card_set,
            vec![hand0, hand1],
            0,
        )
        .expect("explicit 7+7 hands")
    }

    /// Play path: the plain `PlayMinor` detail is rejected because the OR
    /// cost demands a choice; each chosen option pays exactly its own goods,
    /// and D083 stays in the played area (ongoing card, not a pass-left
    /// one-shot).
    #[test]
    fn d083_play_pays_chosen_alternative_cost_and_stays_in_played_area() {
        let mut game = d083_engine_game();
        game.public.players[0].supply.set(Good::Food, 3);
        game.public.players[0].supply.set(Good::Grain, 1);

        let rejected = game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D083".into(),
            },
        });
        assert!(
            rejected.is_err(),
            "the OR cost requires the PlayMinorChoice detail"
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "D083".into(),
                option: 0,
            },
        })
        .expect("play D083 with 2 food");
        assert_eq!(game.public.players[0].supply.food, 1, "2 food paid");
        assert_eq!(game.public.players[0].supply.grain, 1, "grain untouched");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D083"));
        assert!(
            !game.cards.hands[1].iter().any(|id| id == "D083"),
            "D083 is an ongoing card and must not pass left"
        );

        // Return the card to the hand and replay it with the grain option.
        game.cards.hands[0].push("D083".to_owned());
        game.public.players[0]
            .played_cards
            .retain(|id| id != "D083");
        game.public.used.remove(&Space::MeetingPlace);
        game.public.workers_placed[0] = 0;
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "D083".into(),
                option: 1,
            },
        })
        .expect("play D083 with 1 grain");
        assert_eq!(game.public.players[0].supply.grain, 0, "1 grain paid");
        assert_eq!(game.public.players[0].supply.food, 1, "food untouched");
    }

    /// Full chain on the real work path: play D083, use 柵の建設 (Fencing) to
    /// build a pasture — the use pauses on the boar-placement decision and
    /// the owner's plan places the gained boar in that new pasture.
    #[test]
    fn d083_fencing_use_pauses_and_places_gained_boar_in_new_pasture() {
        use crate::engine::AnimalPlan;
        use crate::model::RoundCard;
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut game = d083_engine_game();
        game.public.players[0].supply.set(Good::Food, 3);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "D083".into(),
                option: 0,
            },
        })
        .expect("play D083 with 2 food");

        // Re-use the round for the Fencing placement; reveal Fencing in case
        // the shuffled stage-1 deck has not revealed it in round 1 yet.
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            game.public.revealed.push(RoundCard::Fencing);
        }
        game.public.workers_placed[0] = 0;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Wood, 8);

        let Transition::Paused(pending) = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6]],
                },
            })
            .expect("Fencing placement")
        else {
            panic!("D083 must pause for the boar placement decision");
        };
        assert!(matches!(
            &pending.kind,
            PendingKind::ChooseAnimalPlacement {
                animal: Animal::Boar,
                amount: 1,
                ..
            }
        ));

        game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
            plan: AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![(0, 1)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            },
        })
        .expect("place the gained boar");
        assert_eq!(game.public.players[0].pastures.len(), 1);
        assert_eq!(
            game.public.players[0].pastures[0].animal,
            Some(Animal::Boar)
        );
        assert_eq!(game.public.players[0].pastures[0].quantity, 1);
    }

    // ---------------- D135 園芸事務長 (Gardening Head Official) ----------------

    /// Plays `id` through the production dispatch path
    /// (`play_validate_pay` + zone move + `dispatch_play`) at `round`,
    /// writing the resulting state back into `player`.
    fn d135_play_via_dispatch(
        set: &CardSet,
        player: &mut Player,
        id: &str,
        kind: CardKind,
        round: u8,
    ) {
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec![id.to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                id,
                kind,
                round,
                0,
            )
            .expect("play_validate_pay D135");
            crate::card_zones::play_from_hand(&mut ctx, 0, id).expect("play_from_hand D135");
            crate::card_events::dispatch_play(
                set,
                0,
                id,
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                kind == CardKind::MinorImprovement,
            )
            .expect("dispatch_play D135");
        }
        assert!(
            pending.is_none(),
            "{id} must not create a pending decision at play time"
        );
        *player = players[0].clone();
    }

    /// Puts `count` vegetables on the player's fields as planted tokens
    /// (printed body: 「畑の上にある野菜」; supply vegetables are separate).
    fn d135_player_with_field_vegetables(id: usize, count: u8) -> Player {
        let mut player = Player::new(id, 0);
        if count > 0 {
            player.farm[1].tile = crate::model::Tile::Field {
                crop: Some(crate::model::Crop::Vegetable),
                remaining: count,
            };
        }
        player
    }

    /// Printed body: occupation, free, 0 points, 3+ players; on play the
    /// single highest 3/6/9+ unstarted-round tier grants 2/3/4 wood and
    /// nothing else (no fences, no cumulative tiers).
    #[test]
    fn d135_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let card = set.definition("D135").expect("D135 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
            }));
        assert!(card.effects.contains(&CardEffect::AllPlayerEndGameBonus {
            rule: crate::cards::AllPlayerScoreBonusRule::MostFieldVegetables(2),
        }));

        // unstarted = 14 - round: 9+ -> 4 wood, 6-8 -> 3, 3-5 -> 2, 0-2 -> 0.
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 0),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            d135_play_via_dispatch(&set, &mut player, "D135", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "D135 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "D135 must not build a pasture");
        }
    }

    /// Printed body: 「得点計算時、畑の上にある野菜が最も多いプレイヤーは
    /// ボーナス2点を得る」 — every seat is compared (not only holders) and
    /// only vegetables standing on fields count, never supply vegetables.
    #[test]
    fn d135_scoring_awards_most_field_vegetables_across_all_seats() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut holder = d135_player_with_field_vegetables(0, 1);
        holder.played_cards.push("D135".to_owned());
        let non_holder_most = d135_player_with_field_vegetables(1, 3);
        let mut supply_only = d135_player_with_field_vegetables(2, 0);
        supply_only.supply.vegetable = 5; // Harvested vegetables never count.

        let players = vec![holder, non_holder_most, supply_only];
        let bonuses = crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &players);
        assert_eq!(
            bonuses,
            vec![0, 2, 0],
            "only the seat with most vegetables on fields scores, holder or not"
        );

        // The same award must arrive in standings' card_bonus category.
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let standings = crate::score::standings_with_cards(&players, &set);
        assert_eq!(standings.scores[1].categories["card_bonus"], 2);
        assert_eq!(standings.scores[0].categories["card_bonus"], 0);
        assert_eq!(standings.scores[2].categories["card_bonus"], 0);
    }

    /// Ties award every tied seat and an all-zero board awards everyone,
    /// matching the project decision for the D135/D136/E136 "most" family
    /// (docs/rule-decisions.md, Official Rules p.11, BGA #111957). Without
    /// any D135 in play nothing is awarded.
    #[test]
    fn d135_scoring_tie_and_all_zero_award_every_tied_seat() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut tied_a = d135_player_with_field_vegetables(0, 2);
        tied_a.played_cards.push("D135".to_owned());
        let tied_b = d135_player_with_field_vegetables(1, 2);
        let behind = d135_player_with_field_vegetables(2, 1);
        let tie = vec![tied_a, tied_b, behind];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &tie),
            vec![2, 2, 0]
        );

        let mut zero_holder = d135_player_with_field_vegetables(0, 0);
        zero_holder.played_cards.push("D135".to_owned());
        let all_zero = vec![
            zero_holder,
            d135_player_with_field_vegetables(1, 0),
            d135_player_with_field_vegetables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &all_zero),
            vec![2, 2, 2],
            "an all-zero tie awards every seat, as with E136's most-pastures rule"
        );

        let no_card = vec![
            d135_player_with_field_vegetables(0, 3),
            d135_player_with_field_vegetables(1, 1),
            d135_player_with_field_vegetables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &no_card),
            vec![0, 0, 0],
            "no award while no seat has D135 in play"
        );
    }

    // ---------------- D162 レンガ焼き (Clay Firer) ----------------

    fn d162_set() -> CardSet {
        CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        }
    }

    /// Printed definition: 4-player-only occupation, no cost, 0 points, on-play
    /// 2 clay and the V10 anytime multi-rate exchange profile from
    /// docs/vocab-design/anytime-free-actions.md §5.3.
    #[test]
    fn d162_definition_matches_bga_spec() {
        let set = d162_set();
        let card = set.definition("D162").expect("D162 implemented");
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2
            }
        )));
        let anytime = card
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::Anytime(spec) => Some(spec),
                _ => None,
            })
            .expect("D162 carries a V10 anytime exchange");
        assert_eq!(
            anytime.allowed_windows,
            vec![
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
            ]
        );
        assert_eq!(anytime.frequency, crate::cards::AnytimeFrequency::Unlimited);
        assert_eq!(
            anytime.commit_boundary,
            crate::cards::CommitBoundary::ReversibleUntilBarrier
        );
        assert!(!anytime.triggers_downstream);
        match &anytime.action {
            crate::cards::AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                assert_eq!(rates.len(), 2);
                assert_eq!(
                    rates[0],
                    crate::cards::AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 2)],
                        gain: vec![(Good::Stone, 1)],
                    }
                );
                assert_eq!(
                    rates[1],
                    crate::cards::AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 3)],
                        gain: vec![(Good::Stone, 2)],
                    }
                );
                assert!(*allow_batch_quantity);
            }
            other => panic!("unexpected anytime action: {other:?}"),
        }
    }

    /// Contract case D162-on-play-clay: playing D162 immediately grants 2 clay.
    #[test]
    fn d162_grants_two_clay_on_play() {
        let set = d162_set();
        let mut hand = vec!["D162".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D162", CardKind::Occupation, 1, 0)
            .expect("D162 should be playable");
        assert_eq!(p.supply.clay, 2, "playing D162 immediately grants 2 clay");
        assert!(p.played_cards.iter().any(|id| id == "D162"));
    }

    /// Minimal engine fixture for the V10 anytime exchange: D162 in play for
    /// the active player, PAD hands so every seat drafts 7/7 like the
    /// `tests/v10_anytime_free_actions_foundation.rs` harness.
    fn d162_engine_game(seed: u64, players: usize) -> Game {
        let mut defs = verified_band_d_three_plus_player_cards();
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
        let mut pad_idx = 0usize;
        for hand in &mut hands {
            for _ in 0..7 {
                let id = format!("PAD_OCC_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
            for _ in 0..7 {
                let id = format!("PAD_MIN_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
        // D162 stays outside the 7/7 draft hands: `give_played_d162` moves it
        // from the undealt pool straight into the owner's played area, exactly
        // like the v10 foundation harness.
        let set = CardSet { definitions: defs };
        let config = Config {
            players,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("create game with custom card set")
    }

    fn give_played_d162(game: &mut Game, player: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D162");
        }
        game.cards.undealt.retain(|id| id != "D162");
        if !game.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D162")
        {
            game.public.players[player]
                .played_cards
                .push("D162".to_owned());
        }
    }

    fn d162_exchange_move() -> crate::engine::FreeAction {
        crate::engine::FreeAction::CardAnytime {
            card_id: "D162".into(),
            effect_index: 2,
            payload: crate::engine::AnytimePayload::RateMix(vec![(0, 1)]),
        }
    }

    /// Contract cases D162-clay-to-stone-exchange (2->1) and
    /// D162-exchange-3-clay-to-2-stone (3->2) through the real V10 engine path.
    #[test]
    fn d162_anytime_exchanges_two_and_three_clay() {
        // With 2 clay only the 2->1 rate is affordable; with 3 clay both
        // rates are offered (2->1 and 3->2).
        for (clay, affordable_rates, rate, expected_stone) in
            [(2u32, 1usize, 0usize, 1u32), (3, 2, 1, 2)]
        {
            let mut game = d162_engine_game(seed_for_case(clay), 4);
            let p = game.public.active_player;
            give_played_d162(&mut game, p);
            game.public.players[p].supply.clay = clay;

            let legal = game.legal_anytime_actions(p);
            let matching = legal
                .iter()
                .filter(|free| {
                    matches!(
                        free,
                        crate::engine::FreeAction::CardAnytime { card_id, .. } if card_id == "D162"
                    )
                })
                .count();
            assert_eq!(
                matching, affordable_rates,
                "{affordable_rates} D162 exchange rate(s) must be affordable with {clay} clay"
            );

            let free = crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(rate as u8, 1)]),
            };
            game.apply_free(p, free).expect("exchange must succeed");
            assert_eq!(game.public.players[p].supply.clay, 0);
            assert_eq!(
                game.public.players[p].supply.stone, expected_stone,
                "{clay} clay must exchange for {expected_stone} stone"
            );
        }
    }

    fn seed_for_case(clay: u32) -> u64 {
        100 + u64::from(clay)
    }

    /// Contract case D162-exchange-chained-5-clay: conversions have no
    /// per-round cap, so 5 clay becomes 3 stone (3->2 then 2->1); the same
    /// outcome is also reachable as one batched rate mix because
    /// allow_batch_quantity is true.
    #[test]
    fn d162_chained_exchanges_convert_five_clay_into_three_stone() {
        let mut game = d162_engine_game(200, 4);
        let p = game.public.active_player;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 5;

        // Chained: 3 clay -> 2 stone, then 2 clay -> 1 stone.
        game.apply_free(
            p,
            crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(1, 1)]),
            },
        )
        .expect("3->2 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 2);
        assert_eq!(game.public.players[p].supply.stone, 2);

        game.apply_free(p, d162_exchange_move())
            .expect("2->1 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 0);
        assert_eq!(game.public.players[p].supply.stone, 3);

        // Batched one-shot equivalent: 5 clay -> 3 stone in a single free
        // action (rate mix of both tiers).
        let mut game = d162_engine_game(201, 4);
        let p = game.public.active_player;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 5;
        game.apply_free(
            p,
            crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(0, 1), (1, 1)]),
            },
        )
        .expect("batched 5->3 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 0);
        assert_eq!(game.public.players[p].supply.stone, 3);
    }

    /// Contract case D162-insufficient-clay (scope legal_play): with fewer
    /// than 2 clay no exchange is offered and a hand-crafted submission is
    /// rejected with full rollback.
    #[test]
    fn d162_insufficient_clay_is_rejected_and_rolled_back() {
        let mut game = d162_engine_game(300, 4);
        let p = game.public.active_player;
        let other = 1;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 1;

        assert!(
            game.legal_anytime_actions(p).iter().all(|free| {
                !matches!(
                    free,
                    crate::engine::FreeAction::CardAnytime { card_id, .. }
                        if card_id == "D162"
                )
            }),
            "no D162 exchange may be offered with 1 clay"
        );

        let hash_before = game.state_hash();
        assert!(game.apply_free(p, d162_exchange_move()).is_err());
        assert_eq!(game.public.players[p].supply.clay, 1);
        assert_eq!(game.public.players[p].supply.stone, 0);
        assert_eq!(
            game.state_hash(),
            hash_before,
            "failed exchange must roll back"
        );

        // Only the owner may use the card: another player gains nothing.
        game.public.players[other].supply.clay = 2;
        assert!(
            game.legal_anytime_actions(other).is_empty(),
            "the exchange belongs to the D162 owner only"
        );
    }

    // ---------------- D046 ペレット圧縮機 (Pellet Press) ----------------

    fn d046_set() -> CardSet {
        CardSet {
            definitions: verified_band_d_cards(),
        }
    }

    /// Printed definition vs `data/bga-card-specs/D046.json` + the ledger card
    /// text (1-card split from PR #708: 印刷本文どおりに発動条件・対象範囲・
    /// コストを固定する). Cost 2 clay, prerequisite 職業2 (2 occupations),
    /// 0 printed points, played_area, once-per-round reed payment placing
    /// 1 food on each of the next 4 round spaces with round-start collection.
    #[test]
    fn d046_definition_matches_printed_card_text() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("D046.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/D046.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("D046 spec is valid JSON");

        // コスト: レンガ2、勝利点0、前提「職業2」。
        assert_eq!(spec["play"]["cost"][0]["good"], "clay");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"][0]["params"]["note"], "職業2");

        let set = d046_set();
        let card = set.definition("D046").expect("D046 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));

        // 発動条件: 各ラウンド1回まで、葦1を支払ってよい（V10 anytime）。
        let anytime = card
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::Anytime(spec) => Some(spec),
                _ => None,
            })
            .expect("D046 carries a V10 anytime placement");
        assert_eq!(
            anytime.allowed_windows,
            vec![
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
            ]
        );
        assert_eq!(
            anytime.frequency,
            crate::cards::AnytimeFrequency::OncePerRound
        );
        assert_eq!(
            anytime.commit_boundary,
            crate::cards::CommitBoundary::HardCommitImmediate
        );
        assert!(!anytime.triggers_downstream);

        // 対象範囲: 以降の4ラウンドのスペースに食料1ずつ。
        match &anytime.action {
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                cost,
                payload,
                targets,
                allow_batch_quantity,
            } => {
                assert_eq!(*cost, vec![(Good::Reed, 1)]);
                assert_eq!(
                    *payload,
                    crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }
                );
                assert_eq!(
                    *targets,
                    crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4])
                );
                assert!(!allow_batch_quantity);
            }
            other => panic!("unexpected anytime action: {other:?}"),
        }

        // これらのラウンドのはじめにその食料を得る。
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::StartRoundCollectOwnRoundSpace)));
    }

    /// Occupation fixture for the printed prerequisite: `occupation_count`
    /// resolves each played id through the set, so the set must actually
    /// contain the Occupation cards the test plays.
    fn d046_set_with_occupations() -> CardSet {
        let mut definitions = d046_set().definitions;
        for id in ["PAD_OCC_0", "PAD_OCC_1"] {
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        CardSet { definitions }
    }

    /// Contract case D046-cost-prereq (data/bga-card-tests/D046.json):
    /// legal play needs 2 occupations and 2 clay.
    #[test]
    fn d046_cost_prereq_gates_legal_play() {
        let set = d046_set_with_occupations();
        let card = set.definition("D046").expect("D046 implemented");
        let mut p = Player::new(0, 0);

        // 0 occupations -> refused even with the clay.
        p.supply.clay = 2;
        assert!(!can_play(&set, card, &p, 1, 0), "needs 2 occupations");

        // 1 occupation -> still refused.
        p.played_cards.push("PAD_OCC_0".into());
        assert!(!can_play(&set, card, &p, 1, 0), "1 occupation is not 2");

        // 2 occupations but no clay -> refused.
        p.played_cards.push("PAD_OCC_1".into());
        p.supply.clay = 0;
        assert!(!can_play(&set, card, &p, 1, 0), "needs 2 clay");

        // 2 occupations + 2 clay -> playable.
        p.supply.clay = 2;
        assert!(
            can_play(&set, card, &p, 1, 0),
            "printed cost and prereq met"
        );
    }

    /// Minimal engine fixture for the V10 once-per-round placement: only D046
    /// plus PAD hands (7/7 per seat), like the foundation harness in
    /// `tests/v10_anytime_free_actions_foundation.rs`.
    fn d046_engine_game(seed: u64) -> Game {
        let mut defs = vec![d046_set()
            .definition("D046")
            .expect("D046 implemented")
            .clone()];
        let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
        let mut pad_idx = 0usize;
        for hand in &mut hands {
            for _ in 0..7 {
                let id = format!("PAD_OCC_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
            for _ in 0..7 {
                let id = format!("PAD_MIN_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
        let set = CardSet { definitions: defs };
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("create game with custom card set")
    }

    fn give_played_d046(game: &mut Game, player: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D046");
        }
        game.cards.undealt.retain(|id| id != "D046");
        if !game.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D046")
        {
            game.public.players[player]
                .played_cards
                .push("D046".to_owned());
        }
    }

    fn d046_anytime_move() -> crate::engine::FreeAction {
        crate::engine::FreeAction::CardAnytime {
            card_id: "D046".into(),
            effect_index: 1,
            payload: crate::engine::AnytimePayload::Simple,
        }
    }

    /// Advance the fixture through real round boundaries: `apply_free`
    /// validates `revealed.len() == round`, so a direct `public.round`
    /// write would be rejected with "round/revealed count mismatch".
    fn d046_advance_to_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            game.start_round().expect("round start must succeed");
        }
    }

    /// 印刷本文: pay 1 reed once per round to place 1 food on each of the
    /// next 4 round spaces through the real V10 engine path.
    #[test]
    fn d046_pays_one_reed_and_places_food_on_next_four_rounds() {
        let mut game = d046_engine_game(4601);
        let p = game.public.active_player;
        give_played_d046(&mut game, p);
        // Mid-game round: rounds 8..=11 remain ahead of round 14's clamp.
        d046_advance_to_round(&mut game, 7);
        game.public.players[p].supply.reed = 1;
        let round = game.public.round;

        assert!(
            game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "D046 placement must be offered with 1 reed"
        );
        game.apply_free(p, d046_anytime_move())
            .expect("D046 placement must succeed");
        assert_eq!(game.public.players[p].supply.reed, 0, "1 reed paid");

        let deliveries = &game.public.players[p].round_space_deliveries;
        for offset in 1..=4u8 {
            let target = round + offset;
            if target > 14 {
                continue;
            }
            let entries = deliveries
                .get(&target)
                .unwrap_or_else(|| panic!("food must be scheduled for round {target}"));
            assert!(
                entries.iter().any(|delivery| {
                    delivery.card_id == "D046"
                        && delivery.action.is_none()
                        && delivery.payload
                            == crate::model::RoundSpacePayload::Good {
                                good: Good::Food,
                                amount: 1,
                            }
                }),
                "round {target} must hold D046's food"
            );
        }
    }

    /// Gate cases: without reed the action is neither offered nor applicable
    /// (failed use rolls back), other players never see it, and round 14 has
    /// no future round space left to place on.
    #[test]
    fn d046_requires_reed_owner_and_a_future_round_space() {
        let mut game = d046_engine_game(4602);
        let p = game.public.active_player;
        let other = 1 - p;
        give_played_d046(&mut game, p);
        // Mid-game round so the reed and owner gates are the only blockers;
        // the round-14 target gate is exercised at the end of the test.
        d046_advance_to_round(&mut game, 7);

        // No reed -> not offered; a hand-crafted use is rejected and rolls back.
        game.public.players[p].supply.reed = 0;
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "no D046 placement without reed"
        );
        let hash_before = game.state_hash();
        assert!(game.apply_free(p, d046_anytime_move()).is_err());
        assert_eq!(game.state_hash(), hash_before, "failed use must roll back");

        // Another player never gets the offer, even with reed in stock.
        game.public.players[p].supply.reed = 1;
        game.public.players[other].supply.reed = 1;
        assert!(
            !game
                .legal_anytime_actions(other)
                .contains(&d046_anytime_move()),
            "the placement belongs to the D046 owner only"
        );

        // Round 14: no future round space remains, so no offer.
        d046_advance_to_round(&mut game, 14);
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "no target rounds remain in round 14"
        );
    }

    /// 各ラウンド1回: one use per round, the placed food is gained at the
    /// round start, and the next round opens a fresh use (card_uses reset).
    #[test]
    fn d046_once_per_round_collects_food_at_round_start() {
        let mut game = d046_engine_game(4603);
        let p = game.public.active_player;
        give_played_d046(&mut game, p);
        // Mid-game round: the first use schedules rounds 8..=11 so the round
        // start of round 8 must deliver exactly one food.
        d046_advance_to_round(&mut game, 7);
        game.public.players[p].supply.reed = 2;
        let food_before = game.public.players[p].supply.food;

        game.apply_free(p, d046_anytime_move())
            .expect("first use in the round");
        assert_eq!(game.public.players[p].supply.reed, 1, "1 reed paid");

        // 各ラウンド1回: no second offer, and a hand-crafted use is rejected.
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "second use in the same round must not be offered"
        );
        assert!(game.apply_free(p, d046_anytime_move()).is_err());

        // Round start: gain the food this card scheduled for the new round.
        let opened_round = game.public.round + 1;
        game.start_round().expect("round start must succeed");
        assert_eq!(game.public.round, opened_round);
        assert_eq!(
            game.public.players[p].supply.food,
            food_before + 1,
            "the round-start dispatch gains the placed food"
        );
        assert!(
            !game.public.players[p]
                .round_space_deliveries
                .get(&opened_round)
                .is_some_and(|entries| entries.iter().any(|d| d.card_id == "D046")),
            "D046's delivery for the opened round is consumed"
        );

        // The per-round ledger reset re-opens the once-per-round window and a
        // second use accumulates on the overlapping future rounds.
        assert!(
            game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "the next round offers D046 again"
        );
        game.apply_free(p, d046_anytime_move())
            .expect("second use in the next round");
        assert_eq!(game.public.players[p].supply.reed, 0, "second reed paid");
        let overlap = opened_round + 1;
        let d046_entries = game.public.players[p]
            .round_space_deliveries
            .get(&overlap)
            .map(|entries| {
                entries
                    .iter()
                    .filter(|delivery| delivery.card_id == "D046")
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(
            d046_entries, 2,
            "overlapping rounds accumulate one food per use"
        );
    }
    // ---------------- D136 家畜活動家 (Animal Activist) ----------------

    /// Puts `count` fenced stables into the player's farm as stable cells
    /// standing on pasture tiles (same definition as the `fenced_stables`
    /// scoring category; unfenced stables on Empty cells never count).
    fn d136_player_with_fenced_stables(id: usize, count: usize) -> Player {
        let mut player = Player::new(id, 0);
        for i in 0..count {
            let cell = 1 + i;
            player.farm[cell].tile = crate::model::Tile::Pasture { id: 0 };
            player.farm[cell].stable = true;
        }
        player
    }

    /// Printed body: occupation, free, 0 points, 3+ players; on play the
    /// single highest 3/6/9+ unstarted-round tier grants 2/3/4 wood and
    /// nothing else (no fences, no cumulative tiers), and at scoring the
    /// player(s) with the most fenced stables each receive 2 bonus points.
    #[test]
    fn d136_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let card = set.definition("D136").expect("D136 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
            }));
        assert!(card.effects.contains(&CardEffect::AllPlayerEndGameBonus {
            rule: crate::cards::AllPlayerScoreBonusRule::MostFencedStables(2),
        }));

        // unstarted = 14 - round: 9+ -> 4 wood, 6-8 -> 3, 3-5 -> 2, 0-2 -> 0.
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 0),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            d135_play_via_dispatch(&set, &mut player, "D136", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "D136 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "D136 must not build a pasture");
        }
    }

    /// Printed body: 「得点計算時、柵内厩が最多のプレイヤーはボーナス2点を得る」
    /// — every seat is compared (not only holders) and only farm cells with a
    /// stable on a pasture tile count.
    #[test]
    fn d136_scoring_awards_most_fenced_stables_across_all_seats() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut holder = d136_player_with_fenced_stables(0, 1);
        holder.played_cards.push("D136".to_owned());
        let non_holder_most = d136_player_with_fenced_stables(1, 3);
        let mut zero_fenced = d136_player_with_fenced_stables(2, 0);
        zero_fenced.supply.vegetable = 5; // Supply vegetables never count.

        let players = vec![holder, non_holder_most, zero_fenced];
        let bonuses = crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &players);
        assert_eq!(
            bonuses,
            vec![0, 2, 0],
            "only the seat with most fenced stables scores, holder or not"
        );

        // The same award must arrive in standings' card_bonus category.
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let standings = crate::score::standings_with_cards(&players, &set);
        assert_eq!(standings.scores[1].categories["card_bonus"], 2);
        assert_eq!(standings.scores[0].categories["card_bonus"], 0);
        assert_eq!(standings.scores[2].categories["card_bonus"], 0);
    }

    /// Ties award every tied seat and an all-zero board awards everyone,
    /// matching the project decision for the D135/D136/E136 "most" family
    /// (docs/rule-decisions.md, Official Rules p.11, BGA #111957). Without
    /// any D136 in play nothing is awarded.
    #[test]
    fn d136_scoring_tie_and_all_zero_award_every_tied_seat() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut tied_a = d136_player_with_fenced_stables(0, 2);
        tied_a.played_cards.push("D136".to_owned());
        let tied_b = d136_player_with_fenced_stables(1, 2);
        let behind = d136_player_with_fenced_stables(2, 1);
        let tie = vec![tied_a, tied_b, behind];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &tie),
            vec![2, 2, 0]
        );

        let mut zero_holder = d136_player_with_fenced_stables(0, 0);
        zero_holder.played_cards.push("D136".to_owned());
        let all_zero = vec![
            zero_holder,
            d136_player_with_fenced_stables(1, 0),
            d136_player_with_fenced_stables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &all_zero),
            vec![2, 2, 2],
            "an all-zero tie awards every seat, as with E136's most-pastures rule"
        );

        let no_card = vec![
            d136_player_with_fenced_stables(0, 3),
            d136_player_with_fenced_stables(1, 1),
            d136_player_with_fenced_stables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &no_card),
            vec![0, 0, 0],
            "no award while no seat has D136 in play"
        );
    }
}
