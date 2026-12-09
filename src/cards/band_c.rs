//! C-deck band card definitions.
use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, ChoiceGainOption, CountKind,
    FeedingExchangeOption, HarvestFieldRule, PassiveRule, ScoreBonusRule,
};
use crate::model::{Animal, Crop, Good, Space};

/// C-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary, sourced from the BGA Agricola card
/// wiki (agricola.cloudfree.jp; card pages C076 p=3013, C106 p=2983,
/// C111 p=2978, cross-checked against the English list).
///
/// These are deliberately kept OUT of `verified_basic_card_set`: that preset is
/// the built-in A/B two-player pack (E/D/C-prefixed cards are filtered or never
/// added), so adding band cards here must not change its pool size, its
/// distribution digest, or any recorded replay hash.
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
        // C109 シュナップス蒸留者 (Schnapps Distiller): occupation, 2/3/4p;
        // in the feeding phase of each harvest, may convert 1 vegetable into
        // 5 food.
        card(
            "C109",
            occupation,
            vec![],
            vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Vegetable, 1)],
                    take_field_grain: false,
                    receive_food: 5,
                    receive_points: 0,
                    receive_animal: false,
                }],
            }],
        ),
        // C124 石材輸入業者 (Stone Importer): occupation, 2/3/4p; in the
        // breeding phase of the 1st/2nd/3rd/4th/5th/6th harvest (rounds
        // 4/7/9/11/13/14), may pay 2/2/3/3/4/1 food to buy 2 stone.
        card(
            "C124",
            occupation,
            vec![],
            vec![CardEffect::HarvestBreedingOptionalExchange {
                costs_by_round: vec![(4, 2), (7, 2), (9, 3), (11, 3), (13, 4), (14, 1)],
                cost_good: Good::Food,
                gain_good: Good::Stone,
                gain_amount: 2,
            }],
        ),
        // C126 発掘者 (Excavator): occupation, 2/3/4p; each time after using
        // Day Laborer, gain 1 wood and 1 clay, and optionally buy 1 stone for
        // 1 food.
        card(
            "C126",
            occupation,
            vec![],
            vec![CardEffect::AfterWorkerOptionalExchange {
                space: Space::DayLaborer,
                mandatory_goods: vec![(Good::Wood, 1), (Good::Clay, 1)],
                cost_good: Good::Food,
                cost_amount: 1,
                gain_good: Good::Stone,
                gain_amount: 1,
            }],
        ),
        // C127 愛人 (Lover): occupation, 3/4p; on play, immediately pay food
        // equal to the number of complete rounds left to play (14 - round) and
        // take a "Family Growth Even without Room" action.
        card(
            "C127",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayPayRemainingRoundsFoodForFamilyGrowthWithoutRoom,
            ],
        ),
        // C137 炭焼き (Charcoal Burner): occupation, 3/4p; each time any
        // player (including you) plays or builds a baking improvement, gain 1
        // wood and 1 food.
        card(
            "C137",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterAnyBakingImprovementGain {
                    gains: vec![(Good::Wood, 1), (Good::Food, 1)],
                },
            ],
        ),
        // C153 原型製作者 (Pattern Maker): occupation, 4p; each time another
        // player renovates, optionally exchange 2 wood for 1 grain, 1 food,
        // and 1 bonus point.
        card(
            "C153",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherRenovationOptionalExchange {
                    cost_good: Good::Wood,
                    cost_amount: 2,
                    gain_goods: vec![(Good::Grain, 1), (Good::Food, 1)],
                    gain_points: 1,
                },
            ],
        ),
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
        assert!(!can_play(&set, card, &p, 0));
        p.played_cards
            .extend(["occ1".to_string(), "occ2".to_string(), "occ3".to_string()]);
        assert!(can_play(&set, card, &p, 0));
        // 支払えなければ出せない。
        p.supply.wood = 2;
        assert!(!can_play(&set, card, &p, 0));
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
        play(&set, &mut hand, &mut p, "C106", CardKind::Occupation, 0).unwrap();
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
        play(&set, &mut hand, &mut p, "C111", CardKind::Occupation, 0).unwrap();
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
        play(&set, &mut hand, &mut p, "C116", CardKind::Occupation, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.played_cards, vec!["C116"]);
    }

    #[test]
    fn band_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in ["C076", "C106", "C111", "C116", "C017"] {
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
        assert!(!can_play(&set, card, &p, 0));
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
        assert!(can_play(&set, card, &p, 0));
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
        assert!(!can_play(&set, card, &p, 0));
        // One pasture → can play
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        assert!(can_play(&set, card, &p, 0));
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
    fn production_hands(focus: &str) -> Vec<Vec<String>> {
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

        // Deal the real band-C cards across the seats first (each exactly
        // once), then top every seat up to seven of each kind from the
        // generated dummy pool. Dummy ids are taken from the pool instead of
        // being hard-coded: main keeps adding band-C cards (C083/C147), which
        // shrinks the pool the top-up in `production_definitions` generates.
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
        vec![minors0, minors1]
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
            production_hands("C006"),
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
            production_hands("C006"),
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
        let hands = production_hands("C007");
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
        let hands = production_hands("C007");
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
            production_hands("C007"),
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
            production_hands("C007"),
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
            production_hands("C006"),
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
            production_hands("C006"),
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
            production_hands("C006"),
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
            production_hands("C031"),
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
            production_hands("C031"),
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
            production_hands("C033"),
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
            production_hands("C033"),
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

    fn occ_scenario_game_result(
        players: usize,
        seed: u64,
        target: &str,
    ) -> Result<(crate::model::Game, CardSet), String> {
        use crate::model::{Config, Game};

        let target_def = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == target)
            .expect("target card must exist in verified_band_c_cards");
        assert_eq!(target_def.kind, CardKind::Occupation);
        let mut definitions = vec![target_def];
        let mut hands: Vec<Vec<String>> = (0..players).map(|_| Vec::new()).collect();
        hands[0].push(target.to_owned());

        let mut filler_idx = 0usize;
        for (seat, hand) in hands.iter_mut().enumerate() {
            let need_occs = if seat == 0 { 6 } else { 7 };
            for _ in 0..need_occs {
                filler_idx += 1;
                let id = format!("F_OCC_{filler_idx}");
                definitions.push(CardDefinition {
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
                filler_idx += 1;
                let id = format!("F_MIN_{filler_idx}");
                definitions.push(CardDefinition {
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
        let set = CardSet { definitions };
        let mut game = Game::with_cards_and_hands(
            Config {
                seed,
                players,
                ..Config::default()
            },
            set.clone(),
            hands,
        )?;
        game.public.start_player = 0;
        game.public.active_player = 0;
        Ok((game, set))
    }

    fn occ_scenario_game(players: usize, seed: u64, target: &str) -> (crate::model::Game, CardSet) {
        occ_scenario_game_result(players, seed, target).unwrap()
    }

    #[test]
    fn c109_schnapps_distiller_harvest_feeding_exchange() {
        use crate::breeding::BreedingPlan;
        use crate::engine::{Action, Detail};
        use crate::harvest::FeedingPlan;
        use crate::model::Space;

        let (mut game, _set) = occ_scenario_game(2, 11, "C109");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C109".into(),
            },
        })
        .unwrap();
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "C109"));

        // Harvest round 4: 2 family members need 4 food. With 1 vegetable and 0 food,
        // c109_distill converts 1 vegetable -> 5 food, leaving 1 food and 0 begging.
        game.public.round = 4;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.vegetable = 1;
        game.public.players[1].supply.food = 4;
        let plan_use = FeedingPlan {
            c109_distill: true,
            ..FeedingPlan::default()
        };
        let bp = vec![
            BreedingPlan::simple(&game.public.players[0]),
            BreedingPlan::simple(&game.public.players[1]),
        ];
        game.harvest(&[plan_use.clone(), FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.players[0].begging, 0);

        // Declining keeps the vegetable untouched.
        game.public.players[0].supply.food = 4;
        game.public.players[0].supply.vegetable = 1;
        game.public.players[1].supply.food = 4;
        game.harvest(&[FeedingPlan::default(), FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(game.public.players[0].supply.food, 0);

        // With 0 vegetables, setting c109_distill is a safe no-op.
        game.public.players[0].supply.food = 4;
        game.public.players[0].supply.vegetable = 0;
        game.public.players[1].supply.food = 4;
        game.harvest(&[plan_use, FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].begging, 0);
    }

    #[test]
    fn c124_stone_importer_breeding_phase_scaled_purchase() {
        use crate::breeding::BreedingPlan;
        use crate::engine::{Action, Detail};
        use crate::harvest::FeedingPlan;
        use crate::model::Space;

        let (mut game, _set) = occ_scenario_game(2, 12, "C124");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .unwrap();

        let bp = vec![
            BreedingPlan::simple(&game.public.players[0]),
            BreedingPlan::simple(&game.public.players[1]),
        ];
        let buy_plan = FeedingPlan {
            c124_buy_stone: true,
            ..FeedingPlan::default()
        };

        // Check all 6 harvest rounds: (4->2, 7->2, 9->3, 11->3, 13->4, 14->1).
        for (round, expected_cost) in [(4u8, 2u32), (7, 2), (9, 3), (11, 3), (13, 4), (14, 1)] {
            game.public.round = round;
            game.public.players[0].supply.food = 4 + expected_cost + 1;
            game.public.players[0].supply.stone = 0;
            game.public.players[1].supply.food = 4;
            game.harvest(&[buy_plan.clone(), FeedingPlan::default()], &bp)
                .unwrap();
            assert_eq!(
                game.public.players[0].supply.stone, 2,
                "round {round} should grant 2 stone"
            );
            assert_eq!(
                game.public.players[0].supply.food, 1,
                "round {round} should charge {expected_cost} food after feeding"
            );
        }

        // Insufficient food after feeding: no stone bought, food untouched.
        game.public.round = 13; // needs 4 food
        game.public.players[0].supply.food = 4 + 3; // 3 left after feeding
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 4;
        game.harvest(&[buy_plan, FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.food, 3);

        // E058 breeding-phase skip: breeding phase is skipped, so C124 must NOT fire
        // (canonical printed text: "In the breeding phase...").
        game.public.round = 4;
        game.public.players[0].played_cards.push("E058".into());
        game.public.players[0].supply.food = 4 + 2;
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 4;
        let skip_breeding_plan = FeedingPlan {
            c124_buy_stone: true,
            e058_skip_field_and_breeding: true,
            ..FeedingPlan::default()
        };
        game.harvest(&[skip_breeding_plan, FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.stone, 0);
        // 6 + 1 (E058 food) - 4 (feeding) = 3 food remaining.
        assert_eq!(game.public.players[0].supply.food, 3);
    }

    #[test]
    fn c126_excavator_day_laborer_gain_and_optional_stone_buy() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::Space;
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let setup = || {
            let (mut game, _set) = occ_scenario_game(2, 13, "C126");
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C126".into(),
                },
            })
            .unwrap();
            // Advance P1's turn on Forest so P0 acts again on DayLaborer.
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            game
        };

        // Case 1: confirm optional 1 food -> 1 stone exchange.
        let mut game = setup();
        let food_before = game.public.players[0].supply.food;
        let wood_before = game.public.players[0].supply.wood;
        let clay_before = game.public.players[0].supply.clay;
        let stone_before = game.public.players[0].supply.stone;

        let transition = game
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        let pending = match transition {
            Transition::Paused(p) => p,
            other => panic!("expected C126 pending decision, got {other:?}"),
        };
        assert_eq!(pending.player, 0);
        assert!(matches!(
            pending.kind,
            PendingKind::Custom {
                ref source_card,
                ..
            } if source_card == "C126"
        ));
        // Mandatory +2 food (Day Laborer), +1 wood, +1 clay already applied.
        assert_eq!(game.public.players[0].supply.wood, wood_before + 1);
        assert_eq!(game.public.players[0].supply.clay, clay_before + 1);

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before + 2 - 1);
        assert_eq!(game.public.players[0].supply.stone, stone_before + 1);

        // Case 2: decline optional stone purchase.
        let mut game_decline = setup();
        let food_before = game_decline.public.players[0].supply.food;
        let stone_before = game_decline.public.players[0].supply.stone;
        let transition = game_decline
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        let _pending = match transition {
            Transition::Paused(p) => p,
            other => panic!("expected C126 pending decision, got {other:?}"),
        };
        game_decline
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .unwrap();
        assert_eq!(game_decline.public.players[0].supply.food, food_before + 2);
        assert_eq!(game_decline.public.players[0].supply.stone, stone_before);
    }

    #[test]
    fn c127_lover_pays_remaining_rounds_food_for_family_growth_without_room() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let play_c127 = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C127".into(),
            },
        };

        // 2-player game must reject C127 (MinimumPlayers(3)).
        assert!(occ_scenario_game_result(2, 14, "C127").is_err());

        // Round 10 -> 14 - 10 = 4 food required. 3 food must be rejected
        // (no begging card substitution!).
        let (mut game_low, _) = occ_scenario_game(3, 14, "C127");
        game_low.public.round = 10;
        game_low.public.players[0].supply.food = 3;
        assert!(game_low.apply(play_c127.clone()).is_err());
        assert_eq!(game_low.public.players[0].family, 2);
        assert_eq!(game_low.public.players[0].begging, 0);

        // Round 10 with exactly 4 food (first occupation on Lessons = 0 space fee):
        // pays 4 food and grows family 2 -> 3 without extra room.
        let (mut game_ok, _) = occ_scenario_game(3, 14, "C127");
        game_ok.public.round = 10;
        game_ok.public.players[0].supply.food = 4;
        game_ok.apply(play_c127.clone()).unwrap();
        assert_eq!(game_ok.public.players[0].supply.food, 0);
        assert_eq!(game_ok.public.players[0].family, 3);
        assert_eq!(game_ok.public.players[0].newborns, 1);
        assert_eq!(game_ok.public.players[0].rooms(), 2);

        // Round 14 -> 0 complete rounds left -> 0 food cost, grows family 2 -> 3.
        let (mut game_r14, _) = occ_scenario_game(3, 14, "C127");
        game_r14.public.round = 14;
        game_r14.public.players[0].supply.food = 0;
        game_r14.apply(play_c127.clone()).unwrap();
        assert_eq!(game_r14.public.players[0].family, 3);

        // Already at max family (5): pays food, family stays capped at 5.
        let (mut game_cap, _) = occ_scenario_game(3, 14, "C127");
        game_cap.public.round = 12; // 2 food
        game_cap.public.players[0].supply.food = 2;
        game_cap.public.players[0].family = 5;
        game_cap.apply(play_c127).unwrap();
        assert_eq!(game_cap.public.players[0].supply.food, 0);
        assert_eq!(game_cap.public.players[0].family, 5);
    }

    #[test]
    fn c153_pattern_maker_other_player_renovation_optional_exchange() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{House, RoundCard, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        // 3-player game must reject C153 (MinimumPlayers(4)).
        assert!(occ_scenario_game_result(3, 15, "C153").is_err());

        let setup_4p = |p0_wood: u32| {
            let (mut game, _set) = occ_scenario_game(4, 15, "C153");
            game.public.revealed.push(RoundCard::HouseRedevelopment);
            // P0 plays C153 on Lessons.
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C153".into(),
                },
            })
            .unwrap();
            game.public.players[0].supply.wood = p0_wood;
            game.public.players[0].supply.grain = 0;
            game.public.players[0].supply.food = 0;
            // Give P1 materials to renovate Wood -> Clay (2 rooms: 2 clay + 1 reed).
            game.public.players[1].supply.clay = 2;
            game.public.players[1].supply.reed = 1;
            game
        };

        let renovate_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        };

        // Case 1: P1 renovates -> P0 gets PendingKind::Custom and accepts.
        let mut game = setup_4p(2);
        let transition = game
            .apply_with_plans(renovate_action.clone(), None, None, &SimpleHarvestDetails)
            .unwrap();
        let pending = match transition {
            Transition::Paused(p) => p,
            other => panic!("expected C153 pending decision for P0, got {other:?}"),
        };
        assert_eq!(pending.player, 0);
        assert!(matches!(
            pending.kind,
            PendingKind::Custom {
                ref source_card,
                ..
            } if source_card == "C153"
        ));
        assert_eq!(game.public.players[1].house, House::Clay);

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.players[0].card_points, 1);

        // Case 2: P1 renovates -> P0 declines -> P0 unchanged.
        let mut game_decline = setup_4p(2);
        let transition = game_decline
            .apply_with_plans(renovate_action.clone(), None, None, &SimpleHarvestDetails)
            .unwrap();
        let _pending = match transition {
            Transition::Paused(p) => p,
            other => panic!("expected C153 pending decision for P0, got {other:?}"),
        };
        game_decline
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .unwrap();
        assert_eq!(game_decline.public.players[0].supply.wood, 2);
        assert_eq!(game_decline.public.players[0].supply.grain, 0);
        assert_eq!(game_decline.public.players[0].supply.food, 0);
        assert_eq!(game_decline.public.players[0].card_points, 0);

        // Case 3: P0 has < 2 wood -> P1 renovating does NOT pause.
        let mut game_no_wood = setup_4p(1);
        let transition = game_no_wood
            .apply_with_plans(renovate_action, None, None, &SimpleHarvestDetails)
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game_no_wood.public.players[0].card_points, 0);
    }

    #[test]
    fn c109_boundary_cap_same_harvest_non_owner_and_c108_skip() {
        use crate::breeding::BreedingPlan;
        use crate::engine::{Action, Detail};
        use crate::harvest::FeedingPlan;
        use crate::model::{Crop, Space, Tile};

        let (mut game, _set) = occ_scenario_game(2, 109, "C109");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C109".into(),
            },
        })
        .unwrap();

        let bp = vec![
            BreedingPlan::simple(&game.public.players[0]),
            BreedingPlan::simple(&game.public.players[1]),
        ];
        let use_c109 = FeedingPlan {
            c109_distill: true,
            ..FeedingPlan::default()
        };

        // 1) With 3 vegetables, only 1 is converted per harvest (2 remain).
        //    Non-owner (P1) setting c109_distill: true is a no-op.
        game.public.round = 4;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.vegetable = 3;
        game.public.players[1].supply.food = 4;
        game.public.players[1].supply.vegetable = 1;
        game.harvest(&[use_c109.clone(), use_c109.clone()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 2);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.players[1].supply.vegetable, 1);
        assert_eq!(game.public.players[1].supply.food, 0);

        // 2) Vegetable harvested in the same harvest's field phase can be
        //    distilled in that same harvest's feeding phase.
        game.public.round = 7;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.vegetable = 0;
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        game.public.players[1].supply.food = 4;
        game.harvest(&[use_c109.clone(), FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(game.public.players[0].begging, 0);

        // 3) C108 whole-harvest skip suppresses C109.
        game.public.round = 9;
        game.public.players[0].harvest_skip_pending = true;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.vegetable = 1;
        game.public.players[1].supply.food = 4;
        game.harvest(&[use_c109, FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(game.public.players[0].supply.food, 0);
    }

    #[test]
    fn c124_boundary_decline_non_owner_c108_skip_and_non_harvest_round() {
        use crate::breeding::BreedingPlan;
        use crate::engine::{Action, Detail};
        use crate::harvest::FeedingPlan;
        use crate::model::Space;

        let (mut game, _set) = occ_scenario_game(2, 124, "C124");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .unwrap();

        let bp = vec![
            BreedingPlan::simple(&game.public.players[0]),
            BreedingPlan::simple(&game.public.players[1]),
        ];
        let buy_plan = FeedingPlan {
            c124_buy_stone: true,
            ..FeedingPlan::default()
        };

        // 1) Owner declines (c124_buy_stone: false), non-owner requests it (no-op).
        game.public.round = 4;
        game.public.players[0].supply.food = 6;
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 6;
        game.public.players[1].supply.stone = 0;
        game.harvest(&[FeedingPlan::default(), buy_plan.clone()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(game.public.players[1].supply.stone, 0);
        assert_eq!(game.public.players[1].supply.food, 2);

        // 2) C108 whole-harvest skip suppresses C124.
        game.public.round = 4;
        game.public.players[0].harvest_skip_pending = true;
        game.public.players[0].supply.food = 6;
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 4;
        game.harvest(&[buy_plan.clone(), FeedingPlan::default()], &bp)
            .unwrap();
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.food, 6);

        // 3) Non-harvest round (e.g. round 5) cannot harvest and does not trigger C124.
        game.public.round = 5;
        game.public.players[0].supply.food = 10;
        game.public.players[0].supply.stone = 0;
        game.public.players[1].supply.food = 4;
        assert!(game
            .harvest(&[buy_plan, FeedingPlan::default()], &bp)
            .is_err());
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.food, 10);
    }

    #[test]
    fn c126_boundary_non_owner_other_space_choose_trigger_order_and_ai_apply() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::policy::apply_for_ai;

        // 1) Non-owner using DayLaborer and owner using Forest do NOT trigger C126.
        let (mut game, _set) = occ_scenario_game(2, 126, "C126");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C126".into(),
            },
        })
        .unwrap();
        let p0_wood = game.public.players[0].supply.wood;
        let p0_clay = game.public.players[0].supply.clay;
        // P1 uses DayLaborer: must not trigger P0's C126.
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
            .unwrap();
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(game.public.players[0].supply.wood, p0_wood);
        assert_eq!(game.public.players[0].supply.clay, p0_clay);
        // P0 uses Forest: must not trigger C126.
        let tr = game
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(game.public.players[0].supply.clay, p0_clay);

        // 2) One-shot Game::apply and policy::apply_for_ai must succeed without
        //    crashing on pause.
        let (mut game_oneshot, _set) = occ_scenario_game(2, 127, "C126");
        game_oneshot
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "C126".into(),
                },
            })
            .unwrap();
        game_oneshot
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let w_before = game_oneshot.public.players[0].supply.wood;
        let c_before = game_oneshot.public.players[0].supply.clay;
        apply_for_ai(
            &mut game_oneshot,
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            &SimpleHarvestDetails,
        )
        .unwrap();
        assert_eq!(game_oneshot.public.players[0].supply.wood, w_before + 1);
        assert_eq!(game_oneshot.public.players[0].supply.clay, c_before + 1);

        // 3) Simultaneous DayLaborer trigger (ChooseTriggerOrder) must resolve cleanly
        //    without returning Err("pending decision").
        let c126_def = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C126")
            .unwrap();
        let co_trigger = CardDefinition {
            id: "T_DL_CO".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: Space::DayLaborer,
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        };
        let mut defs = vec![c126_def, co_trigger];
        let mut hands = vec![vec!["C126".to_string(), "T_DL_CO".to_string()], vec![]];
        let mut idx = 0usize;
        for (seat, hand) in hands.iter_mut().enumerate() {
            let need_occ = if seat == 0 { 5 } else { 7 };
            for _ in 0..need_occ {
                idx += 1;
                let id = format!("F_O_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
            for _ in 0..7 {
                idx += 1;
                let id = format!("F_M_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
        }
        let mut game_cto = Game::with_cards_and_hands(
            Config {
                seed: 128,
                players: 2,
                ..Config::default()
            },
            CardSet { definitions: defs },
            hands,
        )
        .unwrap();
        game_cto.public.start_player = 0;
        game_cto.public.active_player = 0;
        // Move both C126 and T_DL_CO to played for P0.
        game_cto.cards.hands[0].retain(|c| c != "C126" && c != "T_DL_CO");
        game_cto.public.players[0].played_cards.push("C126".into());
        game_cto.public.players[0]
            .played_cards
            .push("T_DL_CO".into());
        let tr = game_cto
            .apply_with_plans(
                Action {
                    space: Space::DayLaborer,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        let pending = match tr {
            Transition::Paused(p) => p,
            other => panic!("expected ChooseTriggerOrder pause, got {other:?}"),
        };
        assert!(matches!(
            pending.kind,
            PendingKind::ChooseTriggerOrder { .. }
        ));
        let resume_tr = game_cto
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![0, 1],
            })
            .unwrap();
        assert!(matches!(resume_tr, Transition::Completed));
        assert_eq!(game_cto.public.players[0].supply.wood, 1);
        assert_eq!(game_cto.public.players[0].supply.clay, 1);
        assert_eq!(game_cto.public.players[0].supply.grain, 1);
    }

    #[test]
    fn c127_boundary_legality_hints_policy_fees_and_a003_b003_play() {
        use crate::cards::{can_play_in_round, verified_band_a_cards};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        // 1) available_spaces / detail_hints / can_play_in_round reject C127 when
        //    food < space_fee + (14 - round) (no begging substitution).
        let (mut game, set) = occ_scenario_game(3, 1270, "C127");
        // Leave ONLY C127 as an occupation in P0's hand so Lessons legality
        // depends solely on C127.
        game.cards.hands[0].retain(|id| {
            id == "C127"
                || set
                    .definition(id)
                    .is_some_and(|c| c.kind != CardKind::Occupation)
        });
        game.public.round = 10; // individual cost = 4
        game.public.players[0].supply.food = 3; // < 4
        let c127_def = set.definition("C127").unwrap();
        assert!(!can_play_in_round(
            &set,
            c127_def,
            &game.public.players[0],
            0,
            10
        ));
        assert!(!game.legal_spaces().contains(&Space::Lessons));
        assert!(game.detail_hints(Space::Lessons).occupations.is_empty());

        // With 4 food (1st occupation -> fee 0 + individual 4 = 4), Lessons & C127 are legal.
        game.public.players[0].supply.food = 4;
        assert!(can_play_in_round(
            &set,
            c127_def,
            &game.public.players[0],
            0,
            10
        ));
        assert!(game.legal_spaces().contains(&Space::Lessons));
        assert_eq!(
            game.detail_hints(Space::Lessons).occupations,
            vec!["C127".to_string()]
        );

        // 2) 2nd occupation: Lessons fee (1) + C127 individual cost (4) = 5;
        //    ExtraLessons (3p fee = 2) + 4 = 6.
        game.public.players[0].played_cards.push("F_OCC_1".into());
        game.public.players[0].supply.food = 4;
        assert!(!game.legal_spaces().contains(&Space::Lessons));
        assert!(!game.legal_spaces().contains(&Space::ExtraLessons));
        game.public.players[0].supply.food = 5;
        assert!(game.legal_spaces().contains(&Space::Lessons));
        assert!(!game.legal_spaces().contains(&Space::ExtraLessons));
        game.public.players[0].supply.food = 6;
        assert!(game.legal_spaces().contains(&Space::ExtraLessons));
        game.apply(Action {
            space: Space::ExtraLessons,
            detail: Detail::PlayOccupation {
                card_id: "C127".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].family, 3);

        // 3) A003 (Paper Knife) & B003 (Moonshine) playing C127 via
        //    apply_on_play_effects_in_round must charge 14 - round food and grow family.
        let a003 = verified_band_a_cards()
            .into_iter()
            .find(|c| c.id == "A003")
            .unwrap();
        let b003 = crate::cards::band_b::verified_b_onplay_simple_cards()
            .into_iter()
            .find(|c| c.id == "B003")
            .unwrap();
        let c127 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C127")
            .unwrap();

        let make_combo_game = |minor_card: CardDefinition| {
            let minor_id = minor_card.id.clone();
            let mut defs = vec![c127.clone(), minor_card];
            let mut hands = vec![vec!["C127".to_string(), minor_id.clone()], vec![], vec![]];
            let mut idx = 0usize;
            for (seat, hand) in hands.iter_mut().enumerate() {
                let need_occ = if seat == 0 { 6 } else { 7 };
                for _ in 0..need_occ {
                    idx += 1;
                    // Prefix Z_ so C127 sorts first when A003/B003 picks sorted[0].
                    let id = format!("Z_OCC_{idx}");
                    defs.push(CardDefinition {
                        id: id.clone(),
                        kind: CardKind::Occupation,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        post_play: crate::cards::PostPlayDestination::PlayedArea,
                        use_limit: None,
                    });
                    hand.push(id);
                }
                let need_min = if seat == 0 { 6 } else { 7 };
                for _ in 0..need_min {
                    idx += 1;
                    let id = format!("Z_MIN_{idx}");
                    defs.push(CardDefinition {
                        id: id.clone(),
                        kind: CardKind::MinorImprovement,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        post_play: crate::cards::PostPlayDestination::PlayedArea,
                        use_limit: None,
                    });
                    hand.push(id);
                }
            }
            let mut g = Game::with_cards_and_hands(
                Config {
                    seed: 1271,
                    players: 3,
                    ..Config::default()
                },
                CardSet { definitions: defs },
                hands,
            )
            .unwrap();
            g.public.start_player = 0;
            g.public.active_player = 0;
            g
        };

        // A003 in round 11 -> C127 costs 3 food and grows family 2 -> 3.
        let mut g_a003 = make_combo_game(a003);
        while g_a003.public.revealed.len() < 11 {
            let next = g_a003.hidden_round_deck.remove(0);
            g_a003.public.revealed.push(next);
        }
        g_a003.public.round = 11;
        g_a003.public.players[0].supply.food = 3;
        g_a003.public.players[0].supply.wood = 2; // cover any A003 cost
        g_a003.public.players[0].supply.clay = 2;
        g_a003.public.players[0].supply.stone = 2;
        g_a003
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A003".into(),
                },
            })
            .unwrap();
        assert!(g_a003.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "C127"));
        assert_eq!(g_a003.public.players[0].supply.food, 0);
        assert_eq!(g_a003.public.players[0].family, 3);
        assert_eq!(g_a003.public.players[0].newborns, 1);

        // B003 in round 12 -> B003 fee (2 food) + C127 individual cost (2 food) = 4 food.
        let mut g_b003 = make_combo_game(b003);
        while g_b003.public.revealed.len() < 12 {
            let next = g_b003.hidden_round_deck.remove(0);
            g_b003.public.revealed.push(next);
        }
        g_b003.public.round = 12;
        g_b003.public.players[0].supply.food = 4;
        g_b003.public.players[0].supply.grain = 2; // cover any B003 cost
        g_b003.public.players[0].supply.wood = 2;
        g_b003
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B003".into(),
                },
            })
            .unwrap();
        assert!(g_b003.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "C127"));
        assert_eq!(g_b003.public.players[0].supply.food, 0);
        assert_eq!(g_b003.public.players[0].family, 3);
    }

    #[test]
    fn c137_charcoal_burner_major_upgrade_minor_pending_and_non_triggers() {
        use crate::cards::PassiveRule;
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, Improvement, RoundCard, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        // 2-player game must reject C137 (MinimumPlayers(3)).
        assert!(occ_scenario_game_result(2, 137, "C137").is_err());

        // Build a 3-player game with C137, a baking minor improvement (PassiveRule::BakingImprovement),
        // a non-baking minor improvement, and a card that grants PendingKind::ImprovementAction.
        let c137_def = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C137")
            .unwrap();
        let baking_minor = CardDefinition {
            id: "T_BAKE_MIN".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::BakingImprovement,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        };
        assert!(baking_minor.is_baking_improvement());
        let plain_minor = CardDefinition {
            id: "T_PLAIN_MIN".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        };
        assert!(!plain_minor.is_baking_improvement());
        let imp_action_occ = CardDefinition {
            id: "T_IMP_ACT".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpaceImprovementAction {
                spaces: vec![Space::Forest],
                must_spend_stone: false,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
        };

        let mut defs = vec![c137_def, baking_minor, plain_minor, imp_action_occ];
        let mut hands = vec![
            vec!["C137".to_string()],
            vec![
                "T_BAKE_MIN".to_string(),
                "T_PLAIN_MIN".to_string(),
                "T_IMP_ACT".to_string(),
            ],
            vec![],
        ];
        let mut idx = 0usize;
        for hand in hands.iter_mut() {
            let have_occ = hand
                .iter()
                .filter(|id| {
                    defs.iter()
                        .any(|d| &d.id == *id && d.kind == CardKind::Occupation)
                })
                .count();
            let have_min = hand.len() - have_occ;
            for _ in have_occ..7 {
                idx += 1;
                let id = format!("F_O_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
            for _ in have_min..7 {
                idx += 1;
                let id = format!("F_M_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
        }
        let mut game = Game::with_cards_and_hands(
            Config {
                seed: 1370,
                players: 3,
                ..Config::default()
            },
            CardSet { definitions: defs },
            hands,
        )
        .unwrap();
        game.public.start_player = 0;
        game.public.active_player = 0;
        let all_cards: Vec<RoundCard> = game
            .public
            .revealed
            .drain(..)
            .chain(game.hidden_round_deck.drain(..))
            .collect();
        game.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::HouseRedevelopment];
        game.hidden_round_deck = all_cards
            .into_iter()
            .filter(|c| !game.public.revealed.contains(c))
            .collect();
        game.public.round = 2;

        // 1) While C137 is still in P0's hand (unplayed), building Fireplace2 does NOT trigger.
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.food = 0;
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.food, 0);

        // Put C137 into P0's played cards and reset used spaces for clean sub-checks.
        game.cards.hands[0].retain(|c| c != "C137");
        game.public.players[0].played_cards.push("C137".into());

        // 2) Self (P0) upgrades Fireplace2 -> Hearth4 (same improvements.len()!): triggers C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 0;
        game.public.workers_placed = vec![0; 3];
        let w0 = game.public.players[0].supply.wood;
        let f0 = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Hearth4,
                instant_bake: 0,
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, w0 + 1);
        assert_eq!(game.public.players[0].supply.food, f0 + 1);

        // 3) Other player (P1) builds non-baking Well: does NOT trigger C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 1;
        game.public.workers_placed = vec![0; 3];
        game.public.players[1].supply.wood = 1;
        game.public.players[1].supply.stone = 3;
        let w0 = game.public.players[0].supply.wood;
        let f0 = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, w0);
        assert_eq!(game.public.players[0].supply.food, f0);

        // 4) Other player (P1) plays a baking minor improvement: triggers C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 1;
        game.public.workers_placed = vec![0; 3];
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "T_BAKE_MIN".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, w0 + 1);
        assert_eq!(game.public.players[0].supply.food, f0 + 1);

        // 5) Other player (P1) plays a non-baking minor improvement: does NOT trigger C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 1;
        game.public.workers_placed = vec![0; 3];
        let w0 = game.public.players[0].supply.wood;
        let f0 = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "T_PLAIN_MIN".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, w0);
        assert_eq!(game.public.players[0].supply.food, f0);

        // 6) Other player (P1) builds a baking major via HouseRedevelopment bonus improvement: triggers C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 1;
        game.public.workers_placed = vec![0; 3];
        game.public.players[1].supply.clay = 5; // 2 for renovation + 3 for Fireplace3
        game.public.players[1].supply.reed = 1;
        let w0 = game.public.players[0].supply.wood;
        let f0 = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: Some(Improvement::Fireplace3),
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, w0 + 1);
        assert_eq!(game.public.players[0].supply.food, f0 + 1);

        // 7) Other player (P1) builds StoneOven via PendingKind::ImprovementAction: triggers C137.
        game.public.used.clear();
        game.public.space_occupants.clear();
        game.public.active_player = 1;
        game.public.workers_placed = vec![0; 3];
        game.cards.hands[1].retain(|c| c != "T_IMP_ACT");
        game.public.players[1].played_cards.push("T_IMP_ACT".into());
        game.public.players[1].supply.clay = 1;
        game.public.players[1].supply.stone = 3;
        let w0 = game.public.players[0].supply.wood;
        let f0 = game.public.players[0].supply.food;
        let tr = game
            .apply_with_plans(
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        let pending = match tr {
            Transition::Paused(p) => p,
            other => panic!("expected ImprovementAction pause, got {other:?}"),
        };
        let stone_oven_idx = match &pending.kind {
            PendingKind::ImprovementAction {
                available_improvements,
                ..
            } => available_improvements
                .iter()
                .position(|opt| opt.improvement_id == "StoneOven")
                .expect("StoneOven should be affordable"),
            other => panic!("unexpected pending kind: {other:?}"),
        };
        let resume_tr = game
            .resolve_pending_and_resume(PendingResolution::ImprovementAction {
                improvement_index: stone_oven_idx,
            })
            .unwrap();
        assert!(matches!(resume_tr, Transition::Completed));
        assert_eq!(game.public.players[0].supply.wood, w0 + 1);
        assert_eq!(game.public.players[0].supply.food, f0 + 1);
    }

    #[test]
    fn c153_boundary_self_renovation_cap_b016_second_pause_and_ai_apply() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game, House, RoundCard, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::policy::apply_for_ai;

        let renovate_action = Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        };

        // 1) Owner (P0) renovating does NOT trigger C153.
        let (mut game_self, _set) = occ_scenario_game(4, 1530, "C153");
        game_self
            .public
            .revealed
            .push(RoundCard::HouseRedevelopment);
        game_self.cards.hands[0].retain(|c| c != "C153");
        game_self.public.players[0].played_cards.push("C153".into());
        game_self.public.players[0].supply.wood = 4;
        game_self.public.players[0].supply.clay = 2;
        game_self.public.players[0].supply.reed = 1;
        let tr = game_self
            .apply_with_plans(renovate_action.clone(), None, None, &SimpleHarvestDetails)
            .unwrap();
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(game_self.public.players[0].house, House::Clay);
        assert_eq!(game_self.public.players[0].supply.wood, 4);
        assert_eq!(game_self.public.players[0].card_points, 0);

        // 2) With 4 wood, FarmRedevelopment (Clay -> Stone) only offers 1 exchange (2 wood left).
        let (mut game_cap, _set) = occ_scenario_game(4, 1531, "C153");
        game_cap.public.revealed.push(RoundCard::FarmRedevelopment);
        game_cap.cards.hands[0].retain(|c| c != "C153");
        game_cap.public.players[0].played_cards.push("C153".into());
        game_cap.public.players[0].supply.wood = 4;
        game_cap.public.players[0].supply.grain = 0;
        game_cap.public.players[0].supply.food = 0;
        game_cap.public.active_player = 1;
        game_cap.public.players[1].house = House::Clay;
        game_cap.public.players[1].supply.stone = 2;
        game_cap.public.players[1].supply.reed = 1;
        let tr = game_cap
            .apply_with_plans(
                Action {
                    space: Space::FarmRedevelopment,
                    detail: Detail::Renovate {
                        bonus_improvement: None,
                        instant_bake: 0,
                        pastures: vec![],
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(tr, Transition::Paused(_)));
        let res = game_cap
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": true }),
            })
            .unwrap();
        assert!(matches!(res, Transition::Completed));
        assert_eq!(game_cap.public.players[1].house, House::Stone);
        assert_eq!(game_cap.public.players[0].supply.wood, 2);
        assert_eq!(game_cap.public.players[0].supply.grain, 1);
        assert_eq!(game_cap.public.players[0].supply.food, 1);
        assert_eq!(game_cap.public.players[0].card_points, 1);

        // 3) One-shot Game::apply and policy::apply_for_ai succeed without error.
        let (mut game_ai, _set) = occ_scenario_game(4, 1532, "C153");
        game_ai.public.revealed.push(RoundCard::HouseRedevelopment);
        game_ai.cards.hands[0].retain(|c| c != "C153");
        game_ai.public.players[0].played_cards.push("C153".into());
        game_ai.public.players[0].supply.wood = 2;
        game_ai.public.active_player = 1;
        game_ai.public.players[1].supply.clay = 2;
        game_ai.public.players[1].supply.reed = 1;
        apply_for_ai(&mut game_ai, renovate_action.clone(), &SimpleHarvestDetails).unwrap();
        assert_eq!(game_ai.public.players[1].house, House::Clay);

        // 4) B016 (actor After-phase pause) + C153 (second pause in resume_post_work):
        //    must NOT drop Transition::Paused and must preserve C153 owner on pending.
        let c153 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C153")
            .unwrap();
        let b016 = crate::cards::presets::verified_round_and_harvest_cards()
            .into_iter()
            .find(|c| c.id == "B016")
            .unwrap();
        let mut defs = vec![c153, b016];
        let mut hands = vec![
            vec!["C153".to_string()],
            vec!["B016".to_string()],
            vec![],
            vec![],
        ];
        let mut idx = 0usize;
        for (seat, hand) in hands.iter_mut().enumerate() {
            let have_occ = usize::from(seat == 0);
            let have_min = usize::from(seat == 1);
            for _ in have_occ..7 {
                idx += 1;
                let id = format!("F_O_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
            for _ in have_min..7 {
                idx += 1;
                let id = format!("F_M_{idx}");
                defs.push(CardDefinition {
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                    use_limit: None,
                });
                hand.push(id);
            }
        }
        let mut g_chain = Game::with_cards_and_hands(
            Config {
                seed: 1533,
                players: 4,
                ..Config::default()
            },
            CardSet { definitions: defs },
            hands,
        )
        .unwrap();
        g_chain.public.revealed.push(RoundCard::HouseRedevelopment);
        g_chain.cards.hands[0].retain(|c| c != "C153");
        g_chain.public.players[0].played_cards.push("C153".into());
        g_chain.cards.hands[1].retain(|c| c != "B016");
        g_chain.public.players[1].played_cards.push("B016".into());
        g_chain.public.players[0].supply.wood = 2;
        g_chain.public.players[0].supply.grain = 0;
        g_chain.public.players[0].supply.food = 0;
        g_chain.public.players[1].supply.clay = 2;
        g_chain.public.players[1].supply.reed = 1;
        g_chain.public.start_player = 1;
        g_chain.public.active_player = 1;

        // First pause: B016 owned by P1 (actor).
        let tr1 = g_chain
            .apply_with_plans(renovate_action, None, None, &SimpleHarvestDetails)
            .unwrap();
        let p1 = match tr1 {
            Transition::Paused(p) => p,
            other => panic!("expected B016 pause, got {other:?}"),
        };
        assert_eq!(p1.player, 1);
        assert!(matches!(
            p1.kind,
            PendingKind::AfterRenovationBuildStable { .. }
        ));

        // Resolving B016 must pause a second time on C153 owned by P0 (non-actor)!
        let tr2 = g_chain
            .resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable {
                cell: None,
            })
            .unwrap();
        let p2 = match tr2 {
            Transition::Paused(p) => p,
            other => panic!("expected C153 second pause after B016, got {other:?}"),
        };
        assert_eq!(p2.player, 0);
        assert!(matches!(
            p2.kind,
            PendingKind::Custom {
                ref source_card,
                ..
            } if source_card == "C153"
        ));

        // Resolving C153 completes the renovation action cleanly with no leftover pending.
        let tr3 = g_chain
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": true }),
            })
            .unwrap();
        assert!(matches!(tr3, Transition::Completed));
        assert!(g_chain.pending.is_none());
        assert_eq!(g_chain.public.players[0].supply.wood, 0);
        assert_eq!(g_chain.public.players[0].supply.grain, 1);
        assert_eq!(g_chain.public.players[0].supply.food, 1);
        assert_eq!(g_chain.public.players[0].card_points, 1);
        assert_eq!(g_chain.public.players[1].house, House::Clay);
    }
}
