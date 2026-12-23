//! D-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect, CardKind,
    CardRequirement, CountKind, FeedingExchangeOption, HarvestFieldRule, MajorCostOverrideMode,
    MajorViaMinorScope, PassiveRule, PlayCostAtom, PlayCostExpr, RoundFilter, ScoreBonusRule,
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
        // D090 鋤鍛冶 (Plow Maker, PR #809): occupation, no cost, 0 points.
        // Each time the owner uses Farmland or Cultivation, they may pay 1
        // food to plow 1 additional field. Spec:
        // data/bga-card-specs/D090.json (bga_checked, BGA wiki p=2831).
        card(
            "D090",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::AfterWorkerSpaceOptionalPlow {
                spaces: vec![Space::Farmland, Space::Cultivation],
                amount: 1,
                cost: Some((Good::Food, 1)),
                first_person_only: false,
            }],
        ),
        // D112 若い農夫 (Young Farmer, PR #809): occupation, no cost, 0
        // points. Each time the owner uses the Major Improvement space,
        // gain 1 grain and afterwards take a Sow action (granted-action
        // store, gated on `can_sow`). Spec: data/bga-card-specs/D112.json
        // (BGA wiki p=2809).
        card(
            "D112",
            CardKind::Occupation,
            vec![],
            vec![
                gain(Space::MajorImprovement, Good::Grain, 1),
                CardEffect::AfterWorkerSpaceGrantSowOnSpace {
                    space: Space::MajorImprovement,
                },
            ],
        ),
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
        // D079 Carrot Museum: minor improvement, cost 1 wood + 2 clay,
        // 2 points. The play window ends at round 8; the scaled gain fires
        // at the ends of rounds 8, 10 and 12 only (spec
        // data/bga-card-specs/D079.json).
        CardDefinition {
            use_limit: None,
            id: "D079".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 2)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(RoundFilter::range(1, 8)),
                },
                CardEffect::RoundEndGainFromVegetables {
                    rounds: RoundFilter::new(vec![8, 10, 12]),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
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
        // D075 樹木畑: one field with two independent wood planting slots.
        CardDefinition {
            use_limit: None,
            id: "D075".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 1,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D078 葦の池 (Reed Pond): place 1 reed on each of the next 3 round spaces.
        card(
            "D077",
            CardKind::MinorImprovement,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom {
                    house: House::Stone,
                    good: Good::Clay,
                    amount: 1,
                },
            ],
        ),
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
        // D020 折り返し鋤 (Turnwrest Plow): MinorImprovement, cost 3 Wood, prereq 2 Occupations, 0 VP.
        // On play: place 2 field tiles on this card. Each time the owner uses Farmland or
        // Cultivation, may plow up to 2 additional fields from the field tiles on this card.
        CardDefinition {
            use_limit: None,
            id: "D020".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 2 },
                CardEffect::AfterWorkerPlowExtraFromCard {
                    space: Space::Farmland,
                    max: 2,
                },
                CardEffect::AfterWorkerPlowExtraFromCard {
                    space: Space::Cultivation,
                    max: 2,
                },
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
        // D138 動物好き (Pet Lover): Occupation, free, 0 VP, 3+ players.
        // After using an animal accumulation space (Sheep/Pig/Cattle Market)
        // that holds exactly 1 animal, the owner may leave that animal on the
        // space and gain 3 food and 1 grain. The matching same-type animal
        // gain from general supply (V03 `same_good_as_taken`) is not yet
        // expressible with current engine vocabulary and remains tracked in
        // data/bga-card-specs/D138.json `review.unresolved_fields`.
        // Spec: data/bga-card-specs/D138.json (BGA wiki ?p=2783; Compendium
        // v4.1 p.41; BGA #75103 optional choice). Spec eligibility is 2:no, so
        // — like D141/D145/D147 — the TRAILING player-count prerequisite
        // restricts the whole card instead of hiding the gain: a leading run
        // over the effect would strip every effect at 2 players and make the
        // base band-D pool unprojectable (`CardSet::projected_for_players`
        // rejects a card left with no active effects), while the trailing
        // whole-card requirement survives projection and lets
        // `CardSet::validate` reject a raw 2-player set.
        CardDefinition {
            use_limit: None,
            id: "D138".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerAnimalSpaceLeaveOne {
                    card_id: "D138".to_owned(),
                    spaces: vec![Space::SheepMarket, Space::PigMarket, Space::CattleMarket],
                    gain_food: 3,
                    gain_grain: 1,
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
            ],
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
        // D031 貯蔵部屋 (Storeroom): cost 1 wood + 2 stone, 1 printed point;
        // at scoring gain 0.5 bonus point (rounded up) per grain+vegetable
        // pair, counting all crops in stock and on fields. The pair count and
        // ceiling arithmetic come from the B6 scoring foundation
        // (`player_targeting::storeroom_grain_vegetable_pair_bonus`).
        // Spec: data/bga-card-specs/D031.json.
        CardDefinition {
            use_limit: None,
            id: "D031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Stone, 2)],
            points: 1,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::GrainVegetablePairsHalfPoint,
            }],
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
        // D015 レンガの柱 (Clay Supports): minor improvement, cost 2 wood,
        // 0 points, no prerequisites. Each time a clay room is built the
        // owner may pay clay 2 + wood 1 + reed 1 instead of clay 5 + reed 2.
        // Spec: data/bga-card-specs/D015.json (`when_buying`, optional);
        // non-stacking with D121 per docs/rule-decisions.md (2026-12-06
        // batch). The charge site (`engine::construction`) consults
        // `played_cards`, like D121, so the passive handler is a no-op.
        card(
            "D015",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 2)],
            vec![CardEffect::Passive {
                rule: PassiveRule::ClaySupportsClayRoomCostOverride,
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
        // D131 職人技術奨励者 (Craftsmanship Promoter): occupation, no cost, 0 VP.
        // On play, gain 1 stone. The lower-row Major Improvements
        // (ClayOven, StoneOven, Joinery, Pottery, Basketry) may be built via
        // Minor Improvement action (Meeting Place). Spec: data/bga-card-specs/D131.json.
        // Contract: data/bga-card-tests/D131.json.
        // Source: 2016 Revised Lookout Official Rules p.169.
        card(
            "D131",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: PassiveRule::AllowMajorViaMinorScoped {
                        scope: MajorViaMinorScope::SupplyBoardBottomRow,
                        cost_override: None,
                        cost_mode: Some(MajorCostOverrideMode::Override),
                    },
                },
            ],
        ),
        // D025 魔女の踊り場 (Witch's Dance Floor, Dulcinaria deck): the 3-role
        // card — a sowable card-field, an occupation, and a no-effect Fireplace
        // major improvement. Cost 0, 0 VP. CardKind::MultiType carries the
        // identity; role counting stays fail-closed (BGG #2555413: at most one
        // role per single condition check) and the card stays out of the deal
        // pool until the multi-role foundation lands. The Lookout dev errata
        // (BGG #2592254) confirms it grants no Fireplace conversion/baking and
        // the printed text has no on-play plow, so the definition carries no
        // effects. Playable only via the minor-improvement action (channel gate
        // in play_cost.rs). Sources: docs/rule-decisions.md 2026-12-14
        // Lane-C Batch C0, data/bga-card-specs/D025.json.
        card("D025", CardKind::MultiType, vec![], vec![]),
        // D080 レンガハンマー (Brick Hammer): minor improvement, 0 points. The
        // printed play cost is a choice — 1 wood OR 1 food, with no separate
        // base resource cost (ledger `cost_alternative` 「1 木/1 飯」, BGA wiki
        // ?p=2841), so `cost` stays empty and `PlayCost` carries the whole
        // printed cost, the same shape as E030 子供のおもちゃ in
        // docs/rule-decisions.md. Every play path charges it: the first
        // affordable option is taken when the owner does not name one
        // (tests/d080_brick_hammer.rs, `D080-pay-food`). Effect: each time
        // an improvement the OWNER plays (minor) or builds (major) has at least
        // 2 clay in its PRINTED cost, the owner gains 1 stone afterwards
        // (`AfterImprovementGainIfPrintedCost`; printed-cost judgment per
        // Issue #2583, not what was paid per #2584). Sources:
        // data/bga-card-specs/D080.json, docs/rule-decisions.md (D080).
        card(
            "D080",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::PlayCost {
                    expr: PlayCostExpr::OneOf {
                        options: vec![
                            PlayCostExpr::Item {
                                item: PlayCostAtom::Good {
                                    good: Good::Wood,
                                    amount: 1,
                                },
                            },
                            PlayCostExpr::Item {
                                item: PlayCostAtom::Good {
                                    good: Good::Food,
                                    amount: 1,
                                },
                            },
                        ],
                    },
                },
                CardEffect::AfterImprovementGainIfPrintedCost {
                    good: Good::Stone,
                    amount: 1,
                    cost_good: Good::Clay,
                    cost_min_amount: 2,
                },
            ],
        ),
        // D128 建設の獅子 (Building Tycoon): occupation, no cost, 0 points. When another
        // player builds 1+ rooms, the owner may pay that player 1 food to immediately build
        // exactly 1 room at the normal cost. Handler: `d128_build_room` in
        // `src/other_player_interrupt_t3_ops.rs` (vocabulary: transfer_resource + room build on
        // other-player room construction, tracked as D128 in V12).
        CardDefinition {
            use_limit: None,
            id: "D128".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::D128BuildingTycoon,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D149 臨時労働者 (Casual Worker): occupation, no cost, 0 points. When another player
        // uses Quarry, the owner may gain 1 food or build 1 stable without paying wood
        // (exclusive choice). Handler: `d149_casual_worker` in
        // `src/other_player_interrupt_t3_ops.rs` (vocabulary: gain-or-free-stable on other
        // player's quarry use).
        CardDefinition {
            use_limit: None,
            id: "D149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::D149CasualWorker,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D161 キャベツ買い (Cabbage Buyer): occupation, no cost, 0 points. When any player
        // (including the owner) renovates and then builds an improvement, the owner may buy 1
        // vegetable for 3/2/1 food (none/small/major improvement). Handler:
        // `d161_buy_vegetable` in `src/other_player_interrupt_t3_ops.rs` (vocabulary:
        // buy_good_or_animal on renovate+improve, tracked as D161 in V04).
        CardDefinition {
            use_limit: None,
            id: "D161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::D161CabbageBuyer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D116 樹木検査人 (Tree Inspector): owner-only personal accumulation space (+1 wood per round);
        // all accumulated wood on the card is discarded when a Quarry is newly revealed.
        card("D116", CardKind::Occupation, vec![], vec![]),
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
        // D132 隠れ農夫 (Hide Farmer): 3+ players occupation, no cost, 0 VP.
        // At scoring the owner may pay 1 food per unused farm space, for any
        // number of their own unused spaces, and those spaces stop counting
        // as negative points (ledger card_text, agricola.cloudfree.jp ?p=2789;
        // spec data/bga-card-specs/D132.json). The exemption is never a
        // positive score: the committed payment record
        // (`Player::unused_space_food_exemptions`) reduces the cardless
        // `unused` category itself so C135 村長's zero-negative-points test
        // sees the exempted spaces. The owner decision runs at the round-14
        // EndOfHarvest window (`HarvestFollowUpAction::Custom(
        // "d132_unused_space_exemption")`) and commits through
        // `player_targeting::commit_unused_space_food_exemption`; declining
        // (the headless default) pays nothing. The EndGameBonus marker below
        // only declares the printed scoring hook — see the
        // `ScoreBonusRule::UnusedSpaceExemption` arm in cards/scoring.rs.
        // Contract: data/bga-card-tests/D132.json.
        // Source: 2016 Revised Lookout Appendix, scoring in detail (unused
        // farmyard spaces can only be negative; a card defining a space as
        // used overrides the default).
        CardDefinition {
            use_limit: None,
            id: "D132".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedSpaceExemption,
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
    ]
}

#[cfg(test)]
#[path = "band_d_tests.rs"]
mod band_d_tests;
