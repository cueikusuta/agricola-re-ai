pub fn verified_band_c_cards() -> Vec<CardDefinition> {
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
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        // C145 森林評論家 (Forest Reviewer), 3+: reed on the first use
        // of the second of the Grove/Forest accumulation spaces.
        card(
            "C145",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterAnyWorkerWoodlandPairGain {
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        ),
        // C043 農舎 (Farm Building): each time you build a major improvement,
        // place 1 food on each of the next 3 round spaces.
        CardDefinition {
            use_limit: None,
            id: "C043".to_owned(),
            kind: minor,
            cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
                    good: Good::Food,
                    amount: 1,
                    rounds: 3,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C045 シチュー (Stew): each time you use Day Laborer, place 1 food on
        // each of the next 4 round spaces.
        card(
            "C045",
            minor,
            vec![(Good::Clay, 1)],
            vec![
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    space: Space::DayLaborer,
                    good: Good::Food,
                    amount: 1,
                    rounds: 4,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C026 脱穀棒: gain 2 food on play; Farmland and Cultivation
        // each grant an additional Bake Bread action.
        card(
            "C026",
            minor,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerSpaceBakeBread {
                    spaces: vec![Space::Farmland, Space::Cultivation],
                },
            ],
        ),
        // C030 木骨の屋敷 (Half-Timbered House): cost 1 wood + 1 clay + 2 stone + 1 reed;
        // at scoring, +1 bonus point per stone room (exclusive `stone_house_bonus`).
        card(
            "C030",
            minor,
            vec![
                (Good::Wood, 1),
                (Good::Clay, 1),
                (Good::Stone, 2),
                (Good::Reed, 1),
            ],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::StoneRooms,
            }],
        ),
        // C061 ビールジョッキ (Beer Stein): cost 1 clay, no prerequisite,
        // 0 printed points. Once after each Bake Bread action, the owner may
        // exchange exactly 1 remaining grain for 2 food and 1 bonus point.
        // Spec: data/bga-card-specs/C061.json.
        card(
            "C061",
            minor,
            vec![(Good::Clay, 1)],
            vec![CardEffect::AfterBakeBreadOptionalExchange {
                give: Good::Grain,
                give_amount: 1,
                receive: Good::Food,
                receive_amount: 2,
                bonus_points: 1,
            }],
        ),
        // C074 私有林 (Private Forest): minor improvement, cost 2 food,
        // prerequisite 1 occupation; on play, place 1 wood on every remaining
        // even-numbered round space and collect it at each such round start.
        card(
            "C074",
            minor,
            vec![(Good::Food, 2)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::RemainingEven,
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C076 木材荷車 (Wood Cart): cost 3 wood, prerequisite 3 occupations
        // played; each use of a wood accumulation space (森林/小森/林) grants
        // 2 extra wood.
        card(
            "C076",
            minor,
            vec![(Good::Wood, 3)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Forest,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Copse,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Grove,
                    good: Good::Wood,
                    amount: 2,
                },
            ],
        ),
        // C077 粘土補給 (Clay Supply): minor improvement, cost 1 food, no
        // prerequisite; on play, place 1 clay on each of the next 3 round
        // spaces and collect it at each such round start.
        card(
            "C077",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C078 ヒキガエル (Reed-Hatted Toad): minor improvement, cost 1 food,
        // no prerequisite; on play, place 1 reed on round spaces +5/+7/+9/+11/+13
        // (past 14 discarded) and collect it at each such round start.
        card(
            "C078",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![5, 7, 9, 11, 13]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Reed,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C079 石車 (Stone Cart): minor improvement, cost 2 wood,
        // prerequisite 2 occupations; on play, place 1 stone on every
        // remaining even-numbered round space and collect it at each such
        // round start.
        card(
            "C079",
            minor,
            vec![(Good::Wood, 2)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::RemainingEven,
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Stone,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C098 サイコロ彫り (Cube Cutter): take one wood on play. In each
        // harvest field phase, its owner may trade one wood and one food
        // for one earned bonus point.
        card(
            "C098",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::HarvestFieldBonusExchange {
                    rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule::c098_cube_cutter(),
                },
            ],
        ),
        // C106 じゃがいも収穫者 (Potato Harvester): no cost; on play gain
        // 3 food, and in each harvest field phase gain 1 extra food per
        // vegetable taken from the fields.
        card(
            "C106",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::VegetablesHarvested,
                    good: Good::Food,
                    amount: 1,
                },
            ],
        ),
        // C111 小動物飼育員 (Small Animal Breeder): no cost; at each round
        // start, if food stock >= current round number, gain 1 food. The
        // judgement reads the food stock BEFORE the round's well food
        // distribution lands (official text: "Before the start of each
        // round"); Game::start_round grants the delayed well after the
        // round-start dispatch, pinned by tests/c111_well_food_timing.rs.
        card(
            "C111",
            occupation,
            vec![],
            vec![CardEffect::StartRoundGainIfFoodAtLeastRound {
                good: Good::Food,
                amount: 1,
            }],
        ),
        // C116 調度品職人 (Furniture Maker): no cost; on play gain 1 wood, and
        // each later occupation play grants 1 wood per food paid as that
        // occupation's occupation cost (the Lessons/ExtraLessons fee; the
        // occupation's printed individual cost never counts).
        card(
            "C116",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::AfterOccupationGainPerFoodCost {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        ),
        // C068 書棚 (Bookcase): cost 2 wood, prerequisite 1 occupation;
        // each time an occupation is played after this, gain 1 vegetable.
        card(
            "C068",
            minor,
            vec![(Good::Wood, 2)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterOccupationGain {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
        ),
        // C004 筆記板 (Slate Board): cost 1 food; on play gain 1 wood per occupation played.
        card(
            "C004",
            minor,
            vec![(Good::Food, 1)],
            vec![CardEffect::OnPlayGainPerCount {
                count_kind: CountKind::Occupations,
                good: Good::Wood,
                amount: 1,
            }],
        ),
        // C005 改修 (Renovation): cost 1 food; on play gain 1 clay per clay room + 1 clay per improvement.
        card(
            "C005",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::ClayRooms,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::Improvements,
                    good: Good::Clay,
                    amount: 1,
                },
            ],
        ),
        // C083 若牛 (Early Cattle): minor improvement, -3 points, on play gain 2 cattle.
        CardDefinition {
            use_limit: None,
            id: "C083".to_owned(),
            kind: minor,
            cost: vec![],
            points: -3,
            effects: vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Cattle,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C108 居候 (Layabout): occupation, cost 0, 0 points. On play, arm a
        // one-shot skip of the player's next harvest (field, feeding, and
        // breeding phases). Spec: data/bga-card-specs/C108.json.
        card(
            "C108",
            occupation,
            vec![],
            vec![CardEffect::SkipNextHarvest],
        ),
        // C084 ライ麦飼料 (Perennial Rye): minor improvement, cost 1 food,
        // prerequisite 2 occupations, 0 points. At the end of each round
        // WITHOUT a harvest, the owner may pay 1 grain (from the supply —
        // unlike A084 穀物飼料 the field grain cannot be used) to breed
        // exactly one eligible species (1 offspring). This is not a breeding
        // phase. The engine resolves the printed "may" greedily: it fires
        // whenever the owner can pay and has at least one breedable species
        // (>=2 animals and room for one more); species are picked in the
        // fixed order sheep -> boar -> cattle. The card text lives in
        // data/bga-card-specs/C084.json.
        card(
            "C084",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::SpecialBreed {
                    grain: 1,
                    allow_field_grain: false,
                },
            ],
        ),
        // C147 牛の飼育士 (Cowherd): occupation, 0 points, each time owner uses CattleMarket gain 1 cattle.
        card(
            "C147",
            occupation,
            vec![],
            vec![CardEffect::AfterWorkerGainAnimal {
                space: Space::CattleMarket,
                animal: Animal::Cattle,
                amount: 1,
            }],
        ),
        // C142 てき屋 (Market Crier): each time the owner uses GrainSeeds, the
        // owner may take 1 grain + 1 vegetable as a bundle; if taken, every
        // other player gains 1 grain. Opt-in as a whole, decided by the owner.
        // Band C card: eligible at 3+ players only (MinimumPlayers(3)),
        // deliberately NOT in verified_basic_card_set.
        card(
            "C142",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalBundleGain {
                    space: Space::GrainSeeds,
                    owner_goods: vec![(Good::Grain, 1), (Good::Vegetable, 1)],
                    others_good: Good::Grain,
                    others_amount: 1,
                },
            ],
        ),
        // C055 アトリエ (Studio): cost 1 clay and 1 reed, 1 printed point; in
        // each feeding phase the owner may convert exactly 1 wood or clay
        // into 2 food, or 1 stone into 3 food (BGA spec C055,
        // harvest_feeding optional exchange).
        CardDefinition {
            use_limit: None,
            id: "C055".to_owned(),
            kind: minor,
            cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Wood, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Clay, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Stone, 1)],
                        take_field_grain: false,
                        receive_food: 3,
                        receive_points: 0,
                        receive_animal: false,
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C059 シュナップス蒸留所 (Schnapps Distillery): cost 2 stone and 1
        // vegetable, 2 printed points; in each feeding phase the owner may
        // cook 1 vegetable into 5 food (BGA spec C059). At end scoring, 1
        // bonus point for the 5th vegetable and 1 more for the 6th
        // (VegetablesFifthSixth; BGA spec C059 end_scoring threshold_table).
        CardDefinition {
            use_limit: None,
            id: "C059".to_owned(),
            kind: minor,
            cost: vec![(Good::Stone, 2), (Good::Vegetable, 1)],
            points: 2,
            effects: vec![
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 5,
                        receive_points: 0,
                        receive_animal: false,
                    }],
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::VegetablesFifthSixth,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C063 クラフトビール醸造所 (Craft Brewery): cost 2 wood and 1 clay;
        // in each feeding phase the owner may brew 1 grain from supply and 1
        // grain from a standing grain field into 4 food and 2 points
        // (BGA spec C063).
        CardDefinition {
            use_limit: None,
            id: "C063".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 2), (Good::Clay, 1)],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Grain, 1)],
                    take_field_grain: true,
                    receive_food: 4,
                    receive_points: 2,
                    receive_animal: false,
                }],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C118 木材集め (Wood Collector): occupation, no cost/prerequisite; on
        // play, place 1 wood on each of the next 5 round spaces (past 14
        // discarded) and collect it at each such round start.
        card(
            "C118",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C006 石取り作業 (Stone Clearing): cost food1, prerequisite 1 occupation
        // played; on play place 1 stone on each empty field, harvested at next
        // field phase (fields count as cultivated until then). Pass left.
        card(
            "C006",
            CardKind::MinorImprovement,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayAddStoneToEmptyFields {
                    good: Good::Stone,
                    amount: 1,
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // C007 刈り鋏 (Blade Shears): cost wood1, prerequisite 1 pasture; on
        // play the owner chooses: gain 3 food, or gain 1 food per sheep.
        // Pass left.
        card(
            "C007",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 3,
                            per_animal: None,
                        },
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 1,
                            per_animal: Some(Animal::Sheep),
                        },
                    ],
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // C017 新しい畑 (Newly-Plowed Field): minor improvement, free, 0
        // points, prerequisite exactly 3 field tiles; on play plow 1 field
        // that need NOT be adjacent to another field
        // (agricola.cloudfree.jp ?p=3072).
        card(
            "C017",
            minor,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ExactFieldCount(3),
                },
                CardEffect::OnPlayPlowField {
                    fields: 1,
                    adjacent: false,
                    vegetable_only: false,
                },
            ],
        ),
        // C058 木彫 (Woodcraft): cost 1 occupation played, 0 points. Each time
        // the owner uses a wood accumulation space, if immediately afterward
        // the owner's own supply holds at most 5 wood, gain 1 food (BGA wiki
        // C058 p=3031 and the English list). The check reads the owner's stock
        // AFTER the core action resolved, which is why it is a post-action
        // judgement inside the handler.
        CardDefinition {
            use_limit: None,
            id: "C058".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterWorkerGainIfStockAtMost {
                    matcher: AccumulationMatcher::Wood,
                    good: Good::Wood,
                    max: 5,
                    gains: vec![(Good::Food, 1)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C161 芋掘り (Potato Digger): 4-player-only occupation, no cost,
        // 0 points. On play, if the owner has at least 2/4/5 empty (unplanted,
        // stone-free) field tiles, immediately gain 1/2/3 vegetables (single
        // highest matching tier, non-cumulative). Spec:
        // data/bga-card-specs/C161.json; BGA wiki ?p=2928.
        CardDefinition {
            use_limit: None,
            id: "C161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGainByEmptyFields {
                    good: Good::Vegetable,
                    tiers: vec![(2, 1), (4, 2), (5, 3)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C136 牧場長 (Ranch Provost): occupation, free, 0 printed points, 3+
        // players only (Consul Dirigens number range: eligible_2 = no,
        // agricola.cloudfree.jp ?p=2953). On play, the printed wood table
        // (3/6/9 remaining rounds -> 2/3/4 wood) is three
        // `OnPlayGainIfRemainingRounds` rows; exactly one row can match the
        // owner's remaining-rounds count, so one play grants at most one wood
        // amount. At final scoring, every player tied for the highest
        // single-pasture livestock capacity gains 3 bonus points; that rule
        // compares the whole player table and is resolved by
        // `highest_capacity_cross_player_bonuses`.
        CardDefinition {
            use_limit: None,
            id: "C136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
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
                    rule: ScoreBonusRule::HighestAnimalCapacity,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C020 もぐら鋤 (Mole Plow): minor improvement, cost 3 wood + 1 food,
        // 0 points, playable in round 9 or later. Each time you use Farmland or
        // Cultivation, optionally plow 1 additional field. Spec:
        // data/bga-card-specs/C020.json; BGA wiki ?p=3069.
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
                CardEffect::PlowField {
                    trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces {
                        spaces: vec![Space::Farmland, Space::Cultivation],
                    },
                    amount: 1,
                    optional: true,
                    once_per_game: false,
                    cost: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C121 陶土こね (Clay Kneader): no cost, 0 points. On play, gain 1 wood
        // and 2 clay immediately; each use of the Grain Seeds or Vegetable
        // Seeds action space grants 1 clay (agricola.cloudfree.jp ?p=2968;
        // ledger card_text: …アクションスペース「小麦の種」か「野菜の種」を
        // 使用するたび、レンガ1を得る). The spec JSON's per-use "wood" row
        // contradicts the original text; the ledger transcription and the
        // wiki page both print clay, so the definition follows the original
        // (spec audit PR to follow separately).
        CardDefinition {
            use_limit: None,
            id: "C121".to_owned(),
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
                    amount: 2,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::GrainSeeds,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::VegetableSeeds,
                    good: Good::Clay,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C143 石買い付け人 (Stone Buyer): 3-4p occupation, no cost, 0 points.
        // On play, may immediately pay 1 food for exactly 2 stone. Starting
        // from the next round, once per round may pay 2 food to buy 1 stone.
        CardDefinition {
            use_limit: None,
            id: "C143".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayExchangeGain {
                    give: Good::Food,
                    give_amount: 1,
                    receive: Good::Stone,
                    receive_amount: 2,
                },
                CardEffect::StartRoundChooseExchange {
                    options: vec![super::StartRoundExchangeOption {
                        give: vec![(Good::Food, 2)],
                        give_animals: vec![],
                        receive: vec![(Good::Stone, 1)],
                        receive_animals: vec![],
                    }],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C056 給餌柵 (Feeding Fence): minor improvement, cost 1 wood, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "C056".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterStableBuiltGainFood {
                    amount: 1,
                    last_stable_amount: 3,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::BuildStableAlternateCost {
                        good: Good::Clay,
                        amount: 1,
                        once_per_build: true,
                    },
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C038 キリスト教 (Christianity): minor improvement, free, 2 points;
        // playable only when the owner has exactly 1 sheep (MinimumAnimals +
        // AnimalCountLess compose the exact-count predicate); on play each
        // other player gains 1 food.
        CardDefinition {
            use_limit: None,
            id: "C038".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Sheep,
                        number: 2,
                    },
                },
                CardEffect::OnPlayGainEachOtherPlayer {
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C123 フリーメイソン (Freemason): as long as you live in a 2-room clay
        // house, gain 2 clay at the start of each work phase; as long as you
        // live in a 2-room stone house, gain 2 stone at the start of each work
        // phase (agricola.cloudfree.jp ?p=2966, Unofficial Compendium v4.1).
        card(
            "C123",
            occupation,
            vec![],
            vec![
                CardEffect::WorkPhaseStartGain {
                    good: Good::Clay,
                    amount: 2,
                    house: Some(House::Clay),
                    rooms: Some(2),
                },
                CardEffect::WorkPhaseStartGain {
                    good: Good::Stone,
                    amount: 2,
                    house: Some(House::Stone),
                    rooms: Some(2),
                },
            ],
        ),
    ]
}