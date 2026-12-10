//! C-deck band card definitions.
use super::{
    CardCounterTake, CardCounterWhen, CardDefinition, CardEffect, CardKind, CardRequirement,
    ChoiceGainOption, CountKind, FeedingExchangeOption, HarvestFieldRule, PassiveRule,
    PostPlayDestination, ScoreBonusRule, WorkerChoiceOption, WorkerChoiceReward,
};
use crate::model::{Animal, Crop, Good, OnPlayGrant, Space};

/// C-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary, sourced from the BGA Agricola card
/// wiki (agricola.cloudfree.jp; card pages C076 p=3013, C106 p=2983,
/// C111 p=2978, cross-checked against the English list).
///
/// These are deliberately kept OUT of `verified_basic_card_set`: that preset is
/// the built-in A/B two-player pack (E/D/C-prefixed cards are filtered or never
/// added), so adding band cards here must not change its pool size, its
/// distribution digest, or any recorded replay hash.
/// C032 張出便所 (Abort Oriel): unplayable while ANY player (the owner
/// included) has 5 or more cards in play (`MaxCardsInPlayAnyPlayer(5)`,
/// enforced by `cards_playable` / `handle_prerequisite`). 3 printed points,
/// no effect.
pub fn c032_abort_oriel() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C032".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 3,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MaxCardsInPlayAnyPlayer(5),
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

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
        // ===== Issue #595: card-on-counter cards =====
        // C075 薪 (Firewood): each round's homecoming places 1 wood on the
        // card (engine timing: next round start); before building a cooking
        // improvement, up to 4 wood moves to the stock (pre-payment hook).
        CardDefinition {
            use_limit: None,
            id: "C075".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::RoundStart,
                    good: Good::Wood,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::BeforeCookingImprovementBuilt,
                    good: Good::Wood,
                    take: CardCounterTake::UpTo(4),
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C115 種まき人 (Sower): each major improvement build stacks 1 reed
        // from the supply; the printed anytime-move is applied at each round
        // start (deterministic policy).
        CardDefinition {
            use_limit: None,
            id: "C115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::AfterMajorImprovementBuilt,
                    good: Good::Reed,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::RoundStart,
                    good: Good::Reed,
                    take: CardCounterTake::All,
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C120 農作業従事者 (Agricultural Labourer): 8 clay on the card; each
        // grain stocked takes 1 clay off the card.
        CardDefinition {
            use_limit: None,
            id: "C120".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlaceGoodsOnCard {
                    good: Good::Clay,
                    amount: 8,
                    from_supply: true,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::GrainStored,
                    good: Good::Clay,
                    take: CardCounterTake::Amount(1),
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C148 泥だらけの入居者 (Mud Wallower): each accumulation-space use
        // stacks 1 clay; at 4 clay the card force-exchanges for 1 boar kept
        // on the card (handler postcondition).
        CardDefinition {
            use_limit: None,
            id: "C148".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AddGoodsToCard {
                when: CardCounterWhen::AnyAccumulationSpace,
                good: Good::Clay,
                amount: 1,
                from_supply: true,
                point_per_unit_capped_by_rooms: false,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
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
        // start, if food stock >= current round number, gain 1 food.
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
        // C030 木骨の屋敷 (Half-Timbered House): cost 1 wood + 1 clay + 2 stone
        // + 1 reed; at end scoring, 1 bonus point per stone room. It shares
        // the stone_house_bonus exclusive group with D034; the scorer awards
        // only the higher candidate (C030 wins ties), never the sum.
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
        // cook 1 vegetable into 5 food (BGA spec C059). The end-game scoring
        // half (1 point at 5 vegetables, 2 at 6) is not yet wired to the
        // runtime scorer and is tracked as follow-up work.
        CardDefinition {
            use_limit: None,
            id: "C059".to_owned(),
            kind: minor,
            cost: vec![(Good::Stone, 2), (Good::Vegetable, 1)],
            points: 2,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Vegetable, 1)],
                    take_field_grain: false,
                    receive_food: 5,
                    receive_points: 0,
                    receive_animal: false,
                }],
            }],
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
        // C140 包装の達人 (Packaging Artist): occupation, no cost, 0 points.
        // On play gain 1 grain. Ongoing: each time the owner gains a "Minor
        // Improvement" action (MeetingPlace, or the MajorImprovement space
        // used with PlayMinor) they may take the Bake Bread action instead —
        // the engine offers it as `Detail::BakeBreadInsteadOfMinor` on those
        // spaces (ledger card_text + BGA agricola.cloudfree.jp ?p=2949).
        card(
            "C140",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::ReplaceMinorActionWithBakeBread,
                },
            ],
        ),
        // C008 植物性肥料 (Plant Fertilizer): minor improvement, free, 0 points,
        // no prerequisite; on play each field holding exactly 1 good receives
        // 1 more good of the same type; pass left (agricola.cloudfree.jp ?p=3081).
        card(
            "C008",
            minor,
            vec![],
            vec![
                CardEffect::OnPlayAddGoodToSingleGoodFields { amount: 1 },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // C014 わら葺き屋根 (Straw-Thatched Roof): minor improvement, free,
        // 1 printed point, prerequisite 3 grain fields; building rooms and
        // renovating no longer require reed (agricola.cloudfree.jp ?p=3075).
        CardDefinition {
            use_limit: None,
            id: "C014".to_owned(),
            kind: minor,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 3,
                    },
                },
                CardEffect::Passive {
                    rule: PassiveRule::RoomReedDiscount(2),
                },
                CardEffect::Passive {
                    rule: PassiveRule::RenovationReedDiscount(1),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C047 園芸用熊手 (Garden Claw): minor improvement, cost 1 wood,
        // 0 points, no prerequisite; on play place 1 food on each of the next
        // 3 * planted_fields remaining round spaces (capped at round 14),
        // gained at the start of those rounds (agricola.cloudfree.jp ?p=3042).
        card(
            "C047",
            minor,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::OnPlayPlaceFoodOnNextRoundSpacesPerPlantedField {
                    rounds_per_field: 3,
                    food_per_space: 1,
                },
            ],
        ),
        // C144 葦屋根の改装業者 (Reed Roof Renovator): occupation, free,
        // 0 points, 3+ players only; on play in a 3-player game immediately
        // gain 1 reed; whenever another player renovates, immediately gain
        // 1 reed (agricola.cloudfree.jp ?p=2945).
        card(
            "C144",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGainIfPlayerCount {
                    players: 3,
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::AfterOtherRenovationGain {
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        ),
        // C031 書斎 (Writing Chamber): minor improvement, cost 2 wood, 0 points,
        // no prerequisite; at scoring, bonus points equal to total negative
        // points up to 7 (agricola.cloudfree.jp ?p=3058).
        card(
            "C031",
            minor,
            vec![(Good::Wood, 2)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::NegativePointsTotalCapped(7),
            }],
        ),
        // C033 緑化計画 (Greening Plan): minor improvement, cost 3 food, 0
        // points, no prerequisite; at scoring, 1/2/3/5 bonus points for
        // 2/4/5/6+ empty plowed fields (agricola.cloudfree.jp ?p=3056).
        card(
            "C033",
            minor,
            vec![(Good::Food, 3)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::EmptyFieldsTiered,
            }],
        ),
        // C019 耕運鋤 (Swing Plow): minor improvement, 3 wood, 0 points,
        // prerequisite 3 occupations played (agricola.cloudfree.jp ?p=3070).
        // On play 4 field tiles are stacked ON the card; each Farmland use may
        // plow up to 2 of them onto the farm (optional, one card tile consumed
        // per plowed field).
        card(
            "C019",
            minor,
            vec![(Good::Wood, 3)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::CardFieldTiles { tiles: 4 },
                CardEffect::AfterWorkerPlowCardTiles {
                    spaces: vec![Space::Farmland],
                    max_per_use: 2,
                },
            ],
        ),
        // C041 農産店 (Farm Store): minor improvement, 2 wood + 2 clay, 0
        // points, no prerequisite (agricola.cloudfree.jp ?p=3048). After each
        // harvest's feeding phase the owner may pay 1 food for two DIFFERENT
        // resources (any printed pair of wood/clay/reed/stone) or for 1
        // vegetable. Optional, once per harvest.
        card(
            "C041",
            minor,
            vec![(Good::Wood, 2), (Good::Clay, 2)],
            vec![CardEffect::AfterFeedingOptionalExchange {
                give: vec![(Good::Food, 1)],
                receive_options: vec![
                    vec![Good::Wood, Good::Clay],
                    vec![Good::Wood, Good::Reed],
                    vec![Good::Wood, Good::Stone],
                    vec![Good::Clay, Good::Reed],
                    vec![Good::Clay, Good::Stone],
                    vec![Good::Reed, Good::Stone],
                    vec![Good::Vegetable],
                ],
            }],
        ),
        // C049 ビール屋台 (Beer Stall): minor improvement, 1 wood, 0 points, no
        // prerequisite (agricola.cloudfree.jp ?p=3040). During each harvest's
        // feeding phase the owner may exchange 1 grain for 5 food once per
        // empty stable that is NOT enclosed by fences. Optional.
        card(
            "C049",
            minor,
            vec![(Good::Wood, 1)],
            vec![CardEffect::HarvestFeedingGrainPerEmptyStable {
                grain: 1,
                food_per_stable: 5,
            }],
        ),
        c032_abort_oriel(),
        // C072 収穫祭計画 (Harvest Festival Planning): minor improvement,
        // cost 1 food, prerequisite 2 occupations; on play immediately
        // execute the harvest field phase for the owner, then gain a Major
        // or Minor Improvement action (BGA spec C072, p=3017).
        card(
            "C072",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayGrantAction {
                    grant: OnPlayGrant::MajorOrMinorImprovement,
                },
            ],
        ),
        // C074 私有林 (Private Forest): minor improvement, cost 2 food, 0 VP, req 1 occupation.
        // Place 1 wood on each remaining even-numbered round space.
        CardDefinition {
            id: "C074".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                    schedule: crate::cards::RoundSpaceSchedule::RemainingEven {
                        item: crate::model::RoundSpaceItem::Good {
                            good: Good::Wood,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C077 粘土補給 (Clay Supply): minor improvement, cost 1 food, 0 VP.
        // Place 1 clay on each of the next 3 round spaces.
        CardDefinition {
            id: "C077".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                schedule: crate::cards::RoundSpaceSchedule::NextRounds {
                    count: 3,
                    item: crate::model::RoundSpaceItem::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                },
                once_per_game: false,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C079 石車 (Stone Cart): minor improvement, cost 2 wood, 0 VP, req 2 occupations.
        // Place 1 stone on each remaining even-numbered round space.
        CardDefinition {
            id: "C079".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                    schedule: crate::cards::RoundSpaceSchedule::RemainingEven {
                        item: crate::model::RoundSpaceItem::Good {
                            good: Good::Stone,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C073 海藻肥料 (Seaweed Fertilizer): minor improvement, cost 2 food, 0 VP.
        // After taking an unconditional Sow action, gain 1 grain (from round 11
        // onward, you may take 1 vegetable instead of the grain).
        CardDefinition {
            id: "C073".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::AfterSowRoundThresholdChoiceGain {
                unconditional_only: true,
                default_good: Good::Grain,
                default_amount: 1,
                alt_from_round: 11,
                alt_good: Good::Vegetable,
                alt_amount: 1,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

/// Additional C-deck Day Laborer and harvest cards kept in a separate chapter
/// builder so existing tests tied to `verified_band_c_cards()` and the pinned
/// two-player preset `verified_basic_card_set(2)` remain untouched:
/// - C082 よろず屋 (Hardware Store, minor improvement, wood 1 + clay 1, 1 VP)
/// - C092 秋の母 (Autumn Mother, occupation, 0 VP)
/// - C107 パン職人 (Baker, occupation, 0 VP)
/// - C113 冬場の管理人 (Winter Caretaker, occupation, 0 VP)
/// - C138 家畜餌やり (Animal Feeder, 3+ player occupation, 0 VP)
pub fn verified_band_c_day_laborer_and_harvest_cards() -> Vec<CardDefinition> {
    let c092_growth = CardEffect::HarvestStartOptionalFamilyGrowth { food_cost: 3 };
    vec![
        // C082 よろず屋 (Hardware Store): cost 1 wood + 1 clay, 1 VP; after each
        // own use of Day Laborer, optionally pay 2 food total for 1 wood,
        // 1 clay, 1 reed, and 1 stone.
        CardDefinition {
            use_limit: None,
            id: "C082".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerOptionalBundleExchange {
                space: Space::DayLaborer,
                cost: vec![(Good::Food, 2)],
                gain: vec![
                    (Good::Wood, 1),
                    (Good::Clay, 1),
                    (Good::Reed, 1),
                    (Good::Stone, 1),
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C092 秋の母 (Autumn Mother): occupation, 0 VP; immediately before each
        // harvest (including harvest 1), if an empty room is available,
        // optionally pay 3 food to take a Family Growth action (newborn fed
        // 1 food in that same harvest).
        CardDefinition {
            use_limit: None,
            id: "C092".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![c092_growth],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C107 パン職人 (Baker): occupation, 0 VP; optionally take a Bake Bread
        // action when played and at the start of each harvest's feeding phase.
        CardDefinition {
            use_limit: None,
            id: "C107".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayOptionalBakeBread,
                CardEffect::HarvestFeedingOptionalBakeBread,
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C113 冬場の管理人 (Winter Caretaker): occupation, 0 VP; immediately
        // gain 1 grain on play, and at the end of each harvest optionally pay
        // 2 food to buy 1 vegetable.
        CardDefinition {
            use_limit: None,
            id: "C113".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterHarvestOptionalExchange {
                    cost_good: Good::Food,
                    cost_amount: 2,
                    gain_good: Good::Vegetable,
                    gain_amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // C138 家畜餌やり (Animal Feeder): 3+ player occupation, 0 VP; on each
        // own use of Day Laborer, choose 1 sheep or 1 grain, or instead pay
        // 1 food for 1 wild boar or 2 food for 1 cattle.
        CardDefinition {
            use_limit: None,
            id: "C138".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerChoiceExchange {
                    space: Space::DayLaborer,
                    options: vec![
                        WorkerChoiceOption {
                            cost: vec![],
                            gain: WorkerChoiceReward::Animal {
                                animal: Animal::Sheep,
                                amount: 1,
                                requires_capacity: false,
                            },
                        },
                        WorkerChoiceOption {
                            cost: vec![],
                            gain: WorkerChoiceReward::Good {
                                good: Good::Grain,
                                amount: 1,
                            },
                        },
                        WorkerChoiceOption {
                            cost: vec![(Good::Food, 1)],
                            gain: WorkerChoiceReward::Animal {
                                animal: Animal::Boar,
                                amount: 1,
                                requires_capacity: true,
                            },
                        },
                        WorkerChoiceOption {
                            cost: vec![(Good::Food, 2)],
                            gain: WorkerChoiceReward::Animal {
                                animal: Animal::Cattle,
                                amount: 1,
                                requires_capacity: true,
                            },
                        },
                    ],
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
    ]
}
#[cfg(test)]
mod verified_band_c_tests {
    use super::super::*;
    use crate::model::Pasture;

    fn set() -> CardSet {
        CardSet {
            definitions: verified_band_c_cards(),
        }
    }

    fn field(crop: Option<Crop>, remaining: u8) -> Tile {
        Tile::Field { crop, remaining }
    }

    #[test]
    fn c076_requires_three_occupations_and_costs_three_wood() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "occ1".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ2".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ3".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ]);
        let card = set.definition("C076").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3)]);
        assert_eq!(card.points, 0);
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        assert!(!can_play(&set, card, &p, 0, 0));
        p.played_cards
            .extend(["occ1".to_string(), "occ2".to_string(), "occ3".to_string()]);
        assert!(can_play(&set, card, &p, 0, 0));
        // 支払えなければ出せない。
        p.supply.wood = 2;
        assert!(!can_play(&set, card, &p, 0, 0));
    }

    #[test]
    fn c076_gains_two_wood_on_each_wood_accumulation_space() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("C076".into());
        after_worker(&set, &mut p, Space::Forest).unwrap();
        assert_eq!(p.supply.wood, 2);
        after_worker(&set, &mut p, Space::Copse).unwrap();
        assert_eq!(p.supply.wood, 4);
        after_worker(&set, &mut p, Space::Grove).unwrap();
        assert_eq!(p.supply.wood, 6);
        // 木材累積スペース以外では発動しない。
        after_worker(&set, &mut p, Space::ClayPit).unwrap();
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.wood, 6);
        assert_eq!(p.supply.clay, 0);
    }

    #[test]
    fn c106_gains_three_food_on_play_and_no_cost() {
        let set = set();
        let card = set.definition("C106").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C106".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C106", CardKind::Occupation, 0, 0).unwrap();
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.played_cards, vec!["C106"]);
    }

    #[test]
    fn c106_food_per_vegetable_harvested_in_field_phase() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("C106".into());
        // 野菜畑2（生育中）＋麦畑1 → 野菜2に対して食料2。
        p.farm[1].tile = field(Some(Crop::Vegetable), 2);
        p.farm[2].tile = field(Some(Crop::Vegetable), 1);
        p.farm[3].tile = field(Some(Crop::Grain), 3);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 2);
        // 野菜畑が空なら追加食料なし。
        let mut q = Player::new(0, 0);
        q.played_cards.push("C106".into());
        q.farm[1].tile = field(Some(Crop::Grain), 2);
        q.farm[2].tile = field(None, 0);
        harvest_field_rewards(&set, &mut q).unwrap();
        assert_eq!(q.supply.food, 0);
    }

    #[test]
    fn c111_has_no_cost_and_zero_points() {
        let set = set();
        let card = set.definition("C111").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C111".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C111", CardKind::Occupation, 0, 0).unwrap();
        assert_eq!(p.played_cards, vec!["C111"]);
    }

    #[test]
    fn c116_on_play_gains_one_wood_and_is_playable_without_cost() {
        let set = set();
        let card = set.definition("C116").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let mut hand = vec!["C116".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "C116", CardKind::Occupation, 0, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.played_cards, vec!["C116"]);
    }

    #[test]
    fn c030_has_printed_cost_and_end_game_bonus() {
        let set = set();
        let card = set.definition("C030").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(
            card.cost,
            vec![
                (Good::Wood, 1),
                (Good::Clay, 1),
                (Good::Stone, 2),
                (Good::Reed, 1),
            ]
        );
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::StoneRooms,
            }]
        );
    }

    #[test]
    fn c030_scores_one_point_per_stone_room_only_in_a_stone_house() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("C030".into());
        p.house = House::Stone;
        for cell in p.farm.iter_mut().skip(1).take(3) {
            cell.tile = Tile::Room;
        }
        assert_eq!(p.rooms(), 5);
        assert_eq!(end_game_bonus(&set, &p), 5);

        p.house = House::Clay;
        assert_eq!(end_game_bonus(&set, &p), 0);
        p.house = House::Wood;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn band_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in ["C076", "C106", "C111", "C116", "C017", "C030"] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn c006_costs_one_food_and_has_zero_points() {
        let set = set();
        let card = set.definition("C006").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn c006_requires_one_occupation_and_one_food() {
        let mut set = set();
        let card_id = "C006".to_string();
        // No occupation played → cannot play even with food
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        let card = set.definition(&card_id).unwrap();
        assert!(!can_play(&set, card, &p, 0, 0));
        // One occupation played → can play
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        let card = set.definition(&card_id).unwrap();
        assert!(can_play(&set, card, &p, 0, 0));
    }

    #[test]
    fn c006_places_stone_on_each_empty_field() {
        let mut set = set();
        let card_id = "C006".to_string();
        let mut p = Player::new(0, 0);
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        p.supply.food = 1;
        // 2 empty fields + 1 occupied field
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let mut hand = vec!["C006".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            &card_id,
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // Each empty field gets 1 stone
        assert_eq!(p.farm[0].field_stones, 1);
        assert_eq!(p.farm[1].field_stones, 1);
        // Occupied field gets no stone
        assert_eq!(p.farm[2].field_stones, 0);
    }

    #[test]
    fn c006_zero_empty_fields_places_no_stones() {
        let mut set = set();
        let card_id = "C006".to_string();
        let mut p = Player::new(0, 0);
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        p.supply.food = 1;
        // No empty fields
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // All fields occupied — no empty field to place stones on
        let mut hand = vec!["C006".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            &card_id,
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // No empty field means nothing placed
        assert_eq!(p.farm[2].field_stones, 0);
    }

    #[test]
    fn c006_stones_harvested_at_next_field_phase() {
        let set = set();
        let mut p = Player::new(0, 0);
        // 3 stones already on fields
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[0].field_stones = 3;
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].field_stones = 0;
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 0;
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.stone, 3);
        // Stones consumed after harvest
        assert_eq!(p.farm[0].field_stones, 0);
    }

    #[test]
    fn c007_costs_one_wood_and_has_zero_points() {
        let set = set();
        let card = set.definition("C007").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn c007_requires_one_pasture() {
        let set = set();
        let card = set.definition("C007").unwrap();
        // No pastures → cannot play
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        assert!(!can_play(&set, card, &p, 0, 0));
        // One pasture → can play
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        assert!(can_play(&set, card, &p, 0, 0));
    }

    #[test]
    fn c007_choice_gain_flat_three_food() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // First option (flat) applied: 3 food
        assert_eq!(p.supply.food, 3);
        // Sheep kept
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn c007_choice_gain_per_sheep() {
        // Custom card definition with per_sheep option first
        let mut set = set();
        set.definitions.retain(|c| c.id != "C007");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "C007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 1,
                            per_animal: Some(Animal::Sheep),
                        },
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 3,
                            per_animal: None,
                        },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![],
            animal: Some(Animal::Sheep),
            quantity: 4,
        });
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // per_sheep: 1 food per sheep × 4 sheep = 4 food
        assert_eq!(p.supply.food, 4);
        assert_eq!(p.animal_count(Animal::Sheep), 4);
    }

    #[test]
    fn c007_choice_gain_zero_sheep() {
        // Custom card definition with per_sheep option first
        let mut set = set();
        set.definitions.retain(|c| c.id != "C007");
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "C007".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCount(1),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 1,
                            per_animal: Some(Animal::Sheep),
                        },
                        ChoiceGainOption {
                            good: Good::Food,
                            amount: 3,
                            per_animal: None,
                        },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut p = Player::new(0, 0);
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        p.supply.wood = 1;
        // No sheep — zero-sheep case
        let mut hand = vec!["C007".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "C007",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // per_sheep: 1 food per sheep × 0 sheep = 0 food
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn c083_has_negative_three_points_and_no_cost() {
        let set = set();
        let card = set.definition("C083").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, -3);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Cattle,
                amount: 2,
            }]
        );
    }

    #[test]
    fn c147_has_zero_points_and_no_cost() {
        let set = set();
        let card = set.definition("C147").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::AfterWorkerGainAnimal {
                space: Space::CattleMarket,
                animal: Animal::Cattle,
                amount: 1,
            }]
        );
    }
    #[test]
    fn c072_costs_one_food_and_requires_two_occupations() {
        let mut set = set();
        let card = set.definition("C072").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        // 前提: 職業2枚。
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));
        // on_play の grant_action が付いている。
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGrantAction {
                grant: OnPlayGrant::MajorOrMinorImprovement
            }
        )));
        // 職業が足りなければ出せない。
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        assert!(!can_play(&set, card, &p, 0, 1));
        // 職業1枚でも出せない。
        p.played_cards.push("occ1".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        let card = set.definition("C072").unwrap();
        assert!(!can_play(&set, card, &p, 0, 1));
        // 職業2枚＋食料1で出せる。
        p.played_cards.push("occ2".into());
        set.definitions.extend([CardDefinition {
            use_limit: None,
            id: "occ2".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }]);
        let card = set.definition("C072").unwrap();
        assert!(can_play(&set, card, &p, 0, 1));
        // 食料がなければ出せない。
        p.supply.food = 0;
        assert!(!can_play(&set, card, &p, 0, 1));
    }

    #[test]
    fn c072_play_executes_field_phase_and_records_grant() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "occ1".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "occ2".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ]);
        let mut hand = vec!["C072".into()];
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        p.played_cards
            .extend(["occ1".to_string(), "occ2".to_string()]);
        // 収穫で得られる作物: 麦1（生育中1）→ 収穫フェイズ実行で食料+1、石2。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 2;
        play(
            &set,
            &mut hand,
            &mut p,
            "C072",
            CardKind::MinorImprovement,
            0,
            1,
        )
        .unwrap();
        // コスト1食料が引かれ、収穫で麦1が小麦1として入る（作物は作物で得る）。
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.grain, 1);
        // 畑の石が収穫され、供給に加算される。
        assert_eq!(p.supply.stone, 2);
        assert_eq!(p.farm[2].field_stones, 0);
        // 麦畑は収穫後空になっている。
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        // grant_action が記録されている。
        assert_eq!(p.pending_grants.len(), 1);
        assert_eq!(p.pending_grants[0].card_id, "C072");
        assert_eq!(
            p.pending_grants[0].grant,
            OnPlayGrant::MajorOrMinorImprovement
        );
    }

    #[test]
    fn c017_requires_exactly_three_fields() {
        let set = set();
        let card = set.definition("C017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(3)
            }
        )));
    }

    #[test]
    fn c017_fails_with_less_than_three_fields() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // Only 2 fields
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(result.is_err(), "C017 should fail with <3 fields");
    }

    #[test]
    fn c017_plows_non_adjacent_field_when_exactly_three() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // Exactly 3 fields at positions 1, 2, 3
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 4, "C017 should plow 1 additional field");
        // New field is placed at first available empty cell (position 4 is adjacent to 3)
        // adjacent=false means adjacency is NOT REQUIRED, not that it MUST be non-adjacent
        let new_field_pos = p
            .farm
            .iter()
            .enumerate()
            .find(|(i, c)| {
                ![1, 2, 3].contains(i)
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
        // First available cell is position 4 (adjacent to field at 3) - this is valid since adjacent=false
        assert_eq!(
            new_field_pos, 4,
            "C017 places field at first available empty cell"
        );
    }

    #[test]
    fn c017_fails_with_more_than_three_fields() {
        let set = set();
        let mut hand = vec!["C017".into()];
        let mut p = Player::new(0, 0);
        // 4 fields
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let result = play(
            &set,
            &mut hand,
            &mut p,
            "C017",
            CardKind::MinorImprovement,
            0,
            0,
        );
        assert!(result.is_err(), "C017 should fail with >3 fields");
    }

    /// Pad the verified band-C pool up to the validated deck size (7 cards
    /// of each kind per player) with inert dummy definitions so the contract
    /// cases can drive the production `Game::apply` path.
    fn production_definitions() -> Vec<CardDefinition> {
        // 2-player fixture: cards whose MinimumPlayers prerequisite exceeds the
        // two seats have no active effects here, so `projected_for_players`
        // would reject them (C142). Same convention as
        // `audit_p2_1_exhaustive_tests::all_registry_cards_driven_through_production_paths`.
        let mut definitions: Vec<CardDefinition> = verified_band_c_cards()
            .into_iter()
            .filter(|c| {
                !c.effects.iter().any(|e| {
                    matches!(
                        e,
                        CardEffect::Prerequisite {
                            rule: CardRequirement::MinimumPlayers(min)
                        } if *min > 2
                    )
                })
            })
            .collect();
        let minors = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .count();
        // 7 minors per seat; the fixture plays up to two seats' worth of the
        // verified pool, so pad to 14 (saturating: a larger verified pool needs
        // no padding at all).
        for i in 0..(14usize.saturating_sub(minors)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("M9X{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let occupations = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .count();
        for i in 0..(14usize.saturating_sub(occupations)) {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("O9X{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        definitions
    }

    /// Deal a deterministic, valid hand: seat 0 holds the band-C minors and
    /// occupations it needs (with `focus` injected over a dummy), seat 1
    /// holds dummies.
    fn production_hands(focus: &str) -> (Vec<Vec<String>>, Vec<String>) {
        let definitions = production_definitions();
        let band_minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id.starts_with('C'))
            .map(|c| c.id.clone())
            .collect();
        let band_occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id.starts_with('C'))
            .map(|c| c.id.clone())
            .collect();
        let dummy_minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id.starts_with("M9X"))
            .map(|c| c.id.clone())
            .collect();
        let dummy_occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id.starts_with("O9X"))
            .map(|c| c.id.clone())
            .collect();

        // Deal the real band-C cards across the seats (each exactly once),
        // filling seat 0 first so the focus card is always playable from that
        // seat, then top every seat up to seven of each kind from the generated
        // dummy pool. Dummy ids are taken from the pool instead of being
        // hard-coded, and `production_definitions` pads the pool to exactly the
        // two seats' capacity, so a greedy 7+7 fill consumes every card and
        // leaves nothing behind: the "each implemented card has exactly one
        // location" invariant the committed validation enforces.
        let mut minors0: Vec<String> = vec![focus.to_string()];
        let mut minors1: Vec<String> = Vec::new();
        let mut occs0: Vec<String> = Vec::new();
        let mut occs1: Vec<String> = Vec::new();
        let mut minors = band_minors.into_iter().filter(|id| id != focus);
        minors0.extend(minors.by_ref().take(6));
        minors1.extend(minors.take(7));
        assert!(
            minors1.len() <= 7,
            "band-C minor pool exceeds the two-seat deal (seat 1 would hold more than seven)"
        );
        let mut occs = band_occs.into_iter();
        occs0.extend(occs.by_ref().take(7));
        occs1.extend(occs.take(7));
        let mut dummy_minors = dummy_minors.into_iter();
        while minors0.len() < 7 {
            minors0.push(
                dummy_minors
                    .next()
                    .expect("dummy minor pool must top seat 0 up to seven"),
            );
        }
        while minors1.len() < 7 {
            minors1.push(
                dummy_minors
                    .next()
                    .expect("dummy minor pool must top seat 1 up to seven"),
            );
        }
        let mut dummy_occs = dummy_occs.into_iter();
        while occs0.len() < 7 {
            occs0.push(
                dummy_occs
                    .next()
                    .expect("dummy occupation pool must top seat 0 up to seven"),
            );
        }
        while occs1.len() < 7 {
            occs1.push(
                dummy_occs
                    .next()
                    .expect("dummy occupation pool must top seat 1 up to seven"),
            );
        }
        minors0.extend(occs0);
        minors1.extend(occs1);
        assert_eq!(
            minors0.len(),
            14,
            "seat 0 must hold seven minors + seven occupations"
        );
        assert_eq!(
            minors1.len(),
            14,
            "seat 1 must hold seven minors + seven occupations"
        );
        (vec![minors0, minors1], Vec::new())
    }

    #[test]
    fn c006_production_path_places_stones_and_passes_left() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        // band_c pool + a played occupation to satisfy the prerequisite.
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006").0,
        )
        .unwrap();
        let p = &mut game.public.players[0];
        // Prerequisite: one played occupation (from the dealt hand).
        let occ = game.cards.hands[0]
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .expect("seat 0 holds occupations");
        game.cards.hands[0].retain(|id| id != &occ);
        p.played_cards.push(occ.clone());
        p.supply.food = 1;
        // Contract case C006-normal setup: 2 empty fields + 1 occupied.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        game.validate_action(&action).unwrap();
        game.apply(action).unwrap();

        let owner = &game.public.players[0];
        // Contract: stones_on_fields == 2, occupied field got none.
        assert_eq!(owner.farm[0].field_stones, 1);
        assert_eq!(owner.farm[1].field_stones, 1);
        assert_eq!(owner.farm[2].field_stones, 0);
        // Cost paid: food 1 -> 0.
        assert_eq!(owner.supply.food, 0);
        // Contract: post_play destination = left_neighbor_hand. Two players:
        // the left neighbor of seat 0 is seat 1.
        assert!(
            !owner.played_cards.iter().any(|c| c == "C006"),
            "C006 must not stay in front of the owner"
        );
        assert!(
            game.cards.hands[1].iter().any(|c| c == "C006"),
            "C006 must be in the left neighbor's hand"
        );
        // The occupation stays in front of the owner.
        assert!(owner.played_cards.iter().any(|c| c == &occ));
    }

    #[test]
    fn c006_production_path_harvests_stones_at_field_phase() {
        use crate::model::{Config, Game};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006").0,
        )
        .unwrap();
        let p = &mut game.public.players[0];
        // Contract case C006-harvest setup: 3 stones standing on fields.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[0].field_stones = 3;
        let stone_before = p.supply.stone;
        game.public.round = 4; // a field-phase (harvest) round
        game.harvest_fields().unwrap();
        let p = &game.public.players[0];
        // Contract: owner_stone_delta == 3 and the fields are cleared.
        assert_eq!(p.supply.stone, stone_before + 3);
        assert_eq!(p.farm[0].field_stones, 0);
    }

    #[test]
    fn c007_production_path_choice_flat_and_per_sheep() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let hands = production_hands("C007").0;
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            hands,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            // Contract prerequisites: pasture_count == 1. Build legal fenced
            // pastures on non-adjacent cells 10 and 12.
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[12].tile = Tile::Pasture { id: 1 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.supply.wood = 1;
            // Contract case C007-flat setup: 1 sheep.
            p.pastures.push(Pasture {
                id: 1,
                cells: vec![12],
                animal: Some(Animal::Sheep),
                quantity: 1,
            });
            let mut fences = crate::model::pasture_border(&[10]);
            fences.extend(crate::model::pasture_border(&[12]));
            p.fences = fences;
        }
        // Plain PlayMinor must fail closed for the choice card.
        let plain = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C007".into(),
            },
        };
        assert!(game.apply(plain).is_err());

        // Choice index 0 = flat 3 food.
        let food_before = game.public.players[0].supply.food;
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 0,
            },
        };
        game.apply(action).unwrap();
        let owner = &game.public.players[0];
        // Contract C007-flat: food_delta == 3, sheep kept.
        assert_eq!(owner.supply.food, food_before + 3);
        assert_eq!(owner.animal_count(Animal::Sheep), 1);
        assert_eq!(owner.supply.wood, 0);
        // Post-play pass.
        assert!(!owner.played_cards.iter().any(|c| c == "C007"));
        assert!(game.cards.hands[1].iter().any(|c| c == "C007"));
    }

    #[test]
    fn c007_production_path_per_sheep_and_zero_sheep() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        // 4 sheep case: per_sheep option (index 1) grants 4 food.
        let hands = production_hands("C007").0;
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            hands,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            // One two-cell pasture: capacity 2 cells * 2 = 4 slots for the
            // 4 sheep, and pasture_count == 1 satisfies the prerequisite.
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[11].tile = Tile::Pasture { id: 0 };
            p.supply.wood = 1;
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10, 11],
                animal: Some(Animal::Sheep),
                quantity: 4,
            });
            p.fences = crate::model::pasture_border(&[10, 11]);
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 1,
            },
        };
        let food_before = game.public.players[0].supply.food;
        game.apply(action).unwrap();
        // Contract C007-per-sheep: food_delta == 4, sheep kept.
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);

        // Out-of-range option fails closed.
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C007").0,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.fences = crate::model::pasture_border(&[10]);
            p.supply.wood = 1;
        }
        let bad = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 2,
            },
        };
        assert!(game.apply(bad).is_err());

        // Contract C007-zero-sheep: per_sheep with 0 sheep -> 0 food (playable).
        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C007").0,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: None,
                quantity: 0,
            });
            p.fences = crate::model::pasture_border(&[10]);
            p.supply.wood = 1;
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: "C007".into(),
                option: 1,
            },
        };
        let food_before = game.public.players[0].supply.food;
        game.apply(action).unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before);
    }

    #[test]
    fn c006_zero_empty_fields_production_path_still_playable() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006").0,
        )
        .unwrap();
        {
            let p = &mut game.public.players[0];
            let occ = game.cards.hands[0]
                .iter()
                .find(|id| {
                    game.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation)
                })
                .cloned()
                .expect("seat 0 holds occupations");
            game.cards.hands[0].retain(|id| id != &occ);
            p.played_cards.push(occ);
            p.supply.food = 1;
            // Contract case C006-zero-empty: no empty fields (3 occupied).
            p.farm[0].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            p.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        // Contract: play_allowed with zero empty fields, stones_on_fields == 0.
        game.apply(action).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.farm[0].field_stones, 0);
        assert_eq!(owner.farm[1].field_stones, 0);
        assert_eq!(owner.farm[2].field_stones, 0);
        // Still consumed cost + passed left.
        assert_eq!(owner.supply.food, 0);
        assert!(!owner.played_cards.iter().any(|c| c == "C006"));
        assert!(game.cards.hands[1].iter().any(|c| c == "C006"));
    }

    #[test]
    fn c006_prerequisite_enforced_on_production_path() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals the Major Improvement space
                ..Config::default()
            },
            set,
            production_hands("C006").0,
        )
        .unwrap();
        game.public.players[0].supply.food = 1;
        // No occupation played: the contract's prerequisite must reject.
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        assert!(game.apply(action).is_err());
        // Also fails without the food cost.
        let mut game = Game::with_cards_and_hands(
            Config::default(),
            CardSet {
                definitions: production_definitions(),
            },
            production_hands("C006").0,
        )
        .unwrap();
        game.public.players[0].supply.wood = 1; // wrong good
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C006".into(),
            },
        };
        assert!(game.apply(action).is_err());
    }

    fn player_with_no_negative_categories() -> Player {
        let mut p = Player::new(0, 0);
        // Rooms are at indices 0 and 5. Fill all remaining 13 cells.
        for idx in [1, 2] {
            p.farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        for idx in [3, 4] {
            p.farm[idx].tile = Tile::Pasture { id: 0 };
        }
        for idx in [6, 7, 8, 9] {
            p.farm[idx].tile = Tile::Pasture { id: 1 };
        }
        for idx in [10, 11, 12, 13, 14] {
            p.farm[idx].tile = Tile::Pasture { id: 2 };
        }
        p.pastures = vec![
            Pasture {
                id: 0,
                cells: vec![3, 4],
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
            Pasture {
                id: 1,
                cells: vec![6, 7, 8, 9],
                animal: Some(Animal::Boar),
                quantity: 1,
            },
            Pasture {
                id: 2,
                cells: vec![10, 11, 12, 13, 14],
                animal: Some(Animal::Cattle),
                quantity: 1,
            },
        ];
        p.supply.grain = 1;
        p.supply.vegetable = 1;
        p
    }

    #[test]
    fn c031_scoring_negative_points_cap_and_no_negatives() {
        let set = CardSet {
            definitions: verified_band_c_cards(),
        };

        // C031-scoring-no-negatives: every category >= 0 -> bonus 0.
        let mut p = player_with_no_negative_categories();
        let initial = crate::score::score(&p);
        assert!(initial.categories.values().all(|&v| v >= 0));
        p.played_cards.push("C031".into());
        assert_eq!(end_game_bonus(&set, &p), 0);

        // C031-scoring-negative-points: veg(-1) + cattle(-1) + 2 unused(-2) = 4.
        p.supply.vegetable = 0;
        p.pastures[2].quantity = 0;
        p.pastures[2].animal = None;
        p.farm[13].tile = Tile::Empty;
        p.farm[14].tile = Tile::Empty;
        p.pastures[2].cells = vec![10, 11, 12];
        assert_eq!(end_game_bonus(&set, &p), 4);
        let base = crate::score::score(&p);
        let full = crate::score::score_with_cards(&p, &set);
        assert_eq!(full.categories.get("unused"), Some(&-2));
        assert_eq!(full.categories.get("card_bonus"), Some(&4));
        assert_eq!(full.total, base.total + 4);

        // Begging cards (-3 each) count: 4 + 3 = 7, then 4 + 6 = 10 -> capped at 7.
        p.begging = 1;
        assert_eq!(end_game_bonus(&set, &p), 7);
        p.begging = 2;
        assert_eq!(end_game_bonus(&set, &p), 7);

        // C031-scoring-cap-7 on starter board (20 negative pts -> capped at 7).
        let mut starter = Player::new(0, 2);
        starter.played_cards.push("C031".into());
        assert_eq!(end_game_bonus(&set, &starter), 7);
    }

    #[test]
    fn c031_counts_individual_negative_printed_card_points_without_positive_offset() {
        let mut defs = verified_band_c_cards();
        defs.push(CardDefinition {
            use_limit: None,
            id: "POS4".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 4,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let set = CardSet { definitions: defs };

        // C083 (-3 printed) + POS4 (+4 printed) yields net card_points = +1,
        // yet C031 must still count the -3 printed value from C083.
        let mut p = player_with_no_negative_categories();
        p.played_cards.push("C031".into());
        p.played_cards.push("C083".into());
        p.played_cards.push("POS4".into());
        p.card_points = 1;
        assert_eq!(end_game_bonus(&set, &p), 3);

        // Net negative mid-game bonus_points also counts, still capped at 7.
        p.bonus_points = -2;
        assert_eq!(end_game_bonus(&set, &p), 5);
        p.bonus_points = -6;
        assert_eq!(end_game_bonus(&set, &p), 7);

        let rule = ScoreBonusRule::NegativePointsTotalCapped(7);
        let json = serde_json::to_string(&rule).unwrap();
        assert_eq!(json, "{\"negative_points_total_capped\":7}");
        let decoded: ScoreBonusRule = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, rule);
    }

    #[test]
    fn c031_legal_play_on_production_path() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let play_c031 = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C031".into(),
            },
        };
        let mut game_low = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            production_hands("C031").0,
        )
        .unwrap();
        game_low.public.players[0].supply.wood = 1;
        assert!(game_low.apply(play_c031.clone()).is_err());

        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            production_hands("C031").0,
        )
        .unwrap();
        game.public.players[0].supply.wood = 2;
        game.apply(play_c031).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.card_points, 0);
        assert!(owner.played_cards.iter().any(|c| c == "C031"));
        let scored = crate::score::score_with_cards(owner, &set);
        assert_eq!(scored.categories.get("card_bonus"), Some(&7));
    }

    #[test]
    fn c033_empty_fields_tiered_boundaries_and_non_empty_exclusions() {
        let set = CardSet {
            definitions: verified_band_c_cards(),
        };
        let check = |empty_count: usize, expected: i32| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C033".into());
            let mut placed = 0usize;
            for cell in &mut p.farm {
                if matches!(cell.tile, Tile::Empty) && placed < empty_count {
                    cell.tile = Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                    placed += 1;
                }
            }
            assert_eq!(end_game_bonus(&set, &p), expected);
            let base = crate::score::score(&p);
            let full = crate::score::score_with_cards(&p, &set);
            assert_eq!(full.categories.get("card_bonus"), Some(&expected));
            assert_eq!(full.total, base.total + expected);
        };
        check(0, 0);
        check(1, 0);
        check(2, 1);
        check(3, 1);
        check(4, 2);
        check(5, 3);
        check(6, 5);
        check(7, 5);

        // Sown grain/vegetable fields and C006 stone fields do not count as empty.
        let mut p = Player::new(0, 0);
        p.played_cards.push("C033".into());
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[4].field_stones = 1;
        p.farm[6].tile = Tile::Pasture { id: 0 };
        // Only farm[1] is truly empty (1 < 2 -> 0 bonus pts).
        assert_eq!(end_game_bonus(&set, &p), 0);

        // Clearing the stone makes farm[4] empty (2 -> 1 bonus pt).
        p.farm[4].field_stones = 0;
        assert_eq!(end_game_bonus(&set, &p), 1);

        let rule = ScoreBonusRule::EmptyFieldsTiered;
        let json = serde_json::to_string(&rule).unwrap();
        assert_eq!(json, "\"empty_fields_tiered\"");
        let decoded: ScoreBonusRule = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, rule);
    }

    #[test]
    fn c033_legal_play_on_production_path() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let set = CardSet {
            definitions: production_definitions(),
        };
        let play_c033 = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "C033".into(),
            },
        };
        let mut game_low = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            production_hands("C033").0,
        )
        .unwrap();
        game_low.public.players[0].supply.food = 2;
        assert!(game_low.apply(play_c033.clone()).is_err());

        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 7,
                ..Config::default()
            },
            set.clone(),
            production_hands("C033").0,
        )
        .unwrap();
        game.public.players[0].supply.food = 3;
        game.public.players[0].farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.apply(play_c033).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.card_points, 0);
        assert!(owner.played_cards.iter().any(|c| c == "C033"));
        let scored = crate::score::score_with_cards(owner, &set);
        assert_eq!(scored.categories.get("card_bonus"), Some(&1));
    }
}

#[cfg(test)]
mod band_c_day_laborer_and_harvest_e2e_tests {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{
        pasture_border, Animal, Config, Game, Good, Improvement, Pasture, Space, Tile,
    };
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::validation::check_replay;
    use serde_json::json;

    fn hands_with_seat0(
        players: usize,
        occ_seed: &[&str],
        minor_seed: &[&str],
    ) -> Vec<Vec<String>> {
        let set = card_set_for_game(players, true);
        let mut occ_pool: Vec<String> = Vec::new();
        for &s in occ_seed {
            occ_pool.push(s.to_owned());
        }
        let mut minor_pool: Vec<String> = Vec::new();
        for &s in minor_seed {
            minor_pool.push(s.to_owned());
        }
        for c in &set.definitions {
            let id = c.id.as_str();
            if c.kind == CardKind::Occupation && !occ_seed.contains(&id) {
                occ_pool.push(c.id.clone());
            } else if c.kind == CardKind::MinorImprovement && !minor_seed.contains(&id) {
                minor_pool.push(c.id.clone());
            }
        }

        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(occ_pool[seat * 7..(seat + 1) * 7].iter().cloned());
            hand.extend(minor_pool[seat * 7..(seat + 1) * 7].iter().cloned());
        }
        hands
    }

    fn game_with_seed(players: usize, occ_seed: &[&str], minor_seed: &[&str]) -> Game {
        let set = card_set_for_game(players, true);
        let hands = hands_with_seat0(players, occ_seed, minor_seed);
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 42,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("seeded game builds")
    }

    fn play_c082(game: &mut Game) {
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .expect("play C082");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 filler turn");
    }

    fn play_c138(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C138".into(),
            },
        })
        .expect("play C138");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 1 filler turn");
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("seat 2 filler turn");
    }

    fn add_pasture(game: &mut Game, seat: usize, id: u8, cells: &[usize]) {
        let p = &mut game.public.players[seat];
        for &c in cells {
            p.farm[c].tile = Tile::Pasture { id };
        }
        p.fences.extend(pasture_border(cells));
        p.pastures.push(Pasture {
            id,
            cells: cells.to_vec(),
            animal: None,
            quantity: 0,
        });
    }

    fn grant_improvement(game: &mut Game, seat: usize, imp: Improvement) {
        game.public.improvement_market.retain(|&x| x != imp);
        game.public.players[seat].improvements.push(imp);
    }

    #[test]
    fn c082_day_laborer_confirm_spends_day_laborer_food_and_replays() {
        let mut game = game_with_seed(2, &[], &["C082"]);
        play_c082(&mut game);
        // Seat 0 enters Day Laborer with 0 food; Day Laborer yields +2 food,
        // so C082 triggers immediately afterward and may spend that 2 food.
        game.public.players[0].supply.food = 0;
        let pre_snapshot = game.clone();
        // One-shot `apply` refuses to guess the owner's custom choice.
        assert!(game
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .is_err());
        assert_eq!(game.state_hash(), pre_snapshot.state_hash());

        let tr = game
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("DayLaborer pauses for C082");
        let Transition::Paused(pending) = tr else {
            panic!("expected pause for C082");
        };
        let PendingKind::Custom { source_card, .. } = &pending.kind else {
            panic!("expected Custom pending kind for C082");
        };
        assert_eq!(source_card, "C082");
        assert_eq!(game.public.players[0].supply.food, 2);

        // Missing `confirmed` boolean is rejected without clearing pending.
        let bad = PendingResolution::Custom {
            payload: json!({ "invalid": true }),
        };
        assert!(game.resolve_pending_and_resume(bad).is_err());
        assert!(game.pending.is_some());

        let done = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": true }),
            })
            .expect("confirm C082");
        assert_eq!(done, Transition::Completed);
        let s = &game.public.players[0].supply;
        assert_eq!(s.food, 0);
        assert_eq!(s.wood, 1);
        assert_eq!(s.clay, 1);
        assert_eq!(s.reed, 1);
        assert_eq!(s.stone, 1);
        assert_eq!(game.public.players[0].card_points, 1);
        game.validate().expect("valid state after C082 confirm");
    }

    #[test]
    fn c082_day_laborer_confirm_and_decline_replay_from_turn_zero() {
        for confirmed in [true, false] {
            let mut game = game_with_seed(2, &[], &["C082"]);
            // Round 1: seat 0 earns wood (Forest) and clay (ClayPit) legally.
            for space in [
                Space::Forest,
                Space::Fishing,
                Space::ClayPit,
                Space::ReedBank,
            ] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .expect("round 1 filler");
            }
            // Round 2: seat 0 plays C082 (cost 1 wood, 1 clay), then uses DayLaborer.
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C082".into(),
                },
            })
            .expect("play C082");
            game.apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("seat 1 turn");
            let wood_before = game.public.players[0].supply.wood;
            let clay_before = game.public.players[0].supply.clay;
            let food_before = game.public.players[0].supply.food;

            let tr = game
                .apply_with_plans(
                    Action {
                        space: Space::DayLaborer,
                        detail: Detail::None,
                    },
                    None,
                    None,
                    &SimpleHarvestDetails,
                )
                .expect("DayLaborer pauses for C082");
            assert!(matches!(tr, Transition::Paused(_)));

            let done = game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: json!({ "confirmed": confirmed }),
                })
                .expect("resolve C082");
            assert_eq!(done, Transition::Completed);
            let s = &game.public.players[0].supply;
            if confirmed {
                assert_eq!(s.food, food_before);
                assert_eq!(s.wood, wood_before + 1);
                assert_eq!(s.clay, clay_before + 1);
                assert_eq!(s.reed, 1);
                assert_eq!(s.stone, 1);
            } else {
                assert_eq!(s.food, food_before + 2);
                assert_eq!(s.wood, wood_before);
                assert_eq!(s.clay, clay_before);
                assert_eq!(s.reed, 0);
                assert_eq!(s.stone, 0);
            }
            check_replay(&game).expect("replay and save/load match for C082");
        }
    }

    #[test]
    fn c082_non_owner_and_other_space_do_not_pause() {
        let mut game = game_with_seed(2, &[], &["C082"]);
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .expect("play C082");
        // Seat 1 (non-owner) uses Day Laborer -> must not pause or trigger C082.
        let tr1 = game
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("non-owner DayLaborer completes");
        assert_eq!(tr1, Transition::Completed);
        // Seat 0 uses Forest (not Day Laborer) -> must not pause.
        let tr0 = game
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("owner Forest completes");
        assert_eq!(tr0, Transition::Completed);
    }

    #[test]
    fn c138_day_laborer_all_four_choices_and_capacity_enforcement() {
        // Option 0: 1 sheep (auto-placed into pet slot when empty).
        let mut g_sheep = game_with_seed(3, &["C138"], &[]);
        play_c138(&mut g_sheep);
        g_sheep.public.players[0].supply.food = 0;
        let tr = g_sheep
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("C138 pauses");
        assert!(matches!(tr, Transition::Paused(_)));
        let done = g_sheep
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 0 }),
            })
            .expect("choose sheep");
        assert_eq!(done, Transition::Completed);
        assert_eq!(g_sheep.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(g_sheep.public.players[0].supply.food, 2);

        // Option 1: 1 grain (rejects extraneous animal_plan, preserves pending).
        let mut g_grain = game_with_seed(3, &["C138"], &[]);
        g_grain.record_events = true;
        play_c138(&mut g_grain);
        g_grain
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("C138 pauses");
        let bad_plan = AnimalPlan::discard_all(Animal::Sheep, 1);
        assert!(g_grain
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 1, "animal_plan": bad_plan }),
            })
            .is_err());
        assert!(g_grain.pending.is_some());
        g_grain
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 1 }),
            })
            .expect("choose grain");
        assert_eq!(g_grain.public.players[0].supply.grain, 1);
        check_replay(&g_grain).expect("replay matches for C138 grain");

        // Option 2: buy 1 wild boar for 1 food (using Day Laborer's 2 food).
        let mut g_boar = game_with_seed(3, &["C138"], &[]);
        play_c138(&mut g_boar);
        add_pasture(&mut g_boar, 0, 1, &[3]);
        g_boar.public.players[0].supply.food = 0;
        g_boar
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("C138 pauses");
        let boar_plan = AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![(1, 1)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
        };
        g_boar
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 2, "animal_plan": boar_plan }),
            })
            .expect("buy boar");
        assert_eq!(g_boar.public.players[0].animal_count(Animal::Boar), 1);
        assert_eq!(g_boar.public.players[0].supply.food, 1);

        // Option 3: buy 1 cattle for 2 food (spending all of Day Laborer's 2 food).
        // With pet slot occupied and no pasture/cooking, purchase is rejected
        // atomically without consuming food or clearing pending.
        let mut g_cattle = game_with_seed(3, &["C138"], &[]);
        play_c138(&mut g_cattle);
        g_cattle.public.players[0].pet = Some(Animal::Sheep);
        g_cattle.public.players[0].supply.food = 0;
        g_cattle
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .expect("C138 pauses");
        assert!(g_cattle
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 3 }),
            })
            .is_err());
        assert_eq!(g_cattle.public.players[0].supply.food, 2);
        assert!(g_cattle.pending.is_some());
        // With a Hearth4, owner can still buy cattle and cook it immediately.
        grant_improvement(&mut g_cattle, 0, Improvement::Hearth4);
        let refreshed_hash = g_cattle.state_hash();
        g_cattle.pending.as_mut().unwrap().state_hash_before = refreshed_hash;
        let cook_plan = AnimalPlan {
            animal: Animal::Cattle,
            to_pastures: vec![],
            to_stables: vec![],
            pet: false,
            cook: 1,
            discard: 0,
        };
        g_cattle
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "option": 3, "animal_plan": cook_plan }),
            })
            .expect("buy and immediately cook cattle");
        assert_eq!(g_cattle.public.players[0].animal_count(Animal::Cattle), 0);
        // 2 (Day Laborer) - 2 (buy cattle) + 4 (Hearth4 cook cattle) = 4 food.
        assert_eq!(g_cattle.public.players[0].supply.food, 4);
        assert_eq!(g_cattle.public.players[0].supply.get(Good::Grain), 0);
        g_cattle.validate().expect("valid state after C138 cook");
    }
}
