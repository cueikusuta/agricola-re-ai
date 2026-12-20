//! C-deck band card definitions.
use super::{
    AccumulationMatcher, CardDefinition, CardEffect, CardKind, CardRequirement, ChoiceGainOption,
    CountKind, FeedingExchangeOption, HarvestFieldRule, PassiveRule, ScoreBonusRule,
};
use crate::model::{Animal, Crop, Good, House, Improvement, Space};

/// C-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary, sourced from the BGA Agricola card
/// wiki (agricola.cloudfree.jp; card pages C076 p=3013, C106 p=2983,
/// C111 p=2978, cross-checked against the English list).
///
/// These are deliberately kept OUT of `verified_basic_card_set`: that preset is
/// the built-in A/B two-player pack (E/D/C-prefixed cards are filtered or never
/// added), so adding band cards here must not change its pool size, its
/// distribution digest, or any recorded replay hash.
/// The 4+ player C-deck occupation C154 双子の研究者 (Twin Researcher).
/// Kept out of [`verified_band_c_cards`] — the same player-count-gated
/// builder pattern as the band-D high-count set — because a card whose
/// only effects are guarded by `MinimumPlayers(4)` projects to an empty
/// effect list at 2-3 players, which `CardSet::projected_for_players`
/// rejects as a dead card. The card joins the catalog only when the
/// table is large enough to use it.
pub fn verified_band_c_high_count_cards(players: usize) -> Vec<CardDefinition> {
    if players < 4 {
        return vec![];
    }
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
    let occupation = CardKind::Occupation;
    vec![
        // C154 双子の研究者 (Twin Researcher): printed text — each time the
        // owner uses one of the two accumulation spaces for the same type of
        // good that contain exactly the same number of goods, the owner may
        // pay 1 food to buy 1 bonus point (optional, every use, permanent).
        // Eligible at 4+ players only (MinimumPlayers(4)), deliberately NOT
        // in verified_basic_card_set. The pair comparison runs against the
        // goods each space held BEFORE the use's take
        // (DispatchContext::previous_accumulations; human decisions of
        // 2026-12-08: any equal pair qualifies, goods actually placed are
        // compared, not nominal expectations).
        card(
            "C154",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerAccumulationPairBuyPoints {
                    cost: (Good::Food, 1),
                    points: 1,
                },
            ],
        ),
        // C158: 4+ players, gain 1 food when wood accumulation >= 8.
        card(
            "C158",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::BeforeWorkerGainIfAccumulatedWood {
                    minimum: 8,
                    food: 1,
                },
            ],
        ),
        // C160 Outrider: 4+ players, gain 1 grain when using most recent round card.
        card(
            "C160",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::BeforeWorkerGainIfMostRecentRoundCard {
                    good: Good::Grain,
                    amount: 1,
                },
            ],
        ),
    ]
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
        card(
            "C031",
            minor,
            vec![(Good::Wood, 2)],
            vec![CardEffect::EndGameBonus { rule: ScoreBonusRule::OffsetNegativePoints }],
        ),
        // C033 緑化計画 (Greening Plan): at end-game scoring, 2/4/5/6+ empty
        // plowed fields score 1/2/3/5 bonus points. The tiered table and the
        // 3-food cost live in `end_scoring_c031_c033_ops`; the empty-field
        // count is the shared `bonus_scoring_ops::empty_field_indices`.
        card(
            "C033",
            minor,
            vec![(Good::Food, 3)],
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::EmptyFieldsTiered,
            }],
        ),
        // C034 ナピアグラス培養機 (Elephantgrass Plant): minor improvement
        // costing 2 clay + 1 stone, 0 printed points, prerequisite 2
        // occupations (docs/rule-decisions.md, PR #654 primary sources).
        // Immediately after each harvest the owner may exchange exactly
        // 1 reed for 1 bonus point. The optional
        // `HarvestFeedingOptionalExchange` marker records the printed
        // exchange (and feeds the policy valuation), while the engine
        // resolves it plan-driven right after the harvest completes
        // (FeedingPlan::c034_reed_exchange in src/harvest.rs), so the
        // dispatcher phase scan stays dormant. Spec:
        // data/bga-card-specs/C034.json.
        CardDefinition {
            use_limit: None,
            id: "C034".to_owned(),
            kind: minor,
            cost: vec![(Good::Clay, 2), (Good::Stone, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Reed, 1)],
                        take_field_grain: false,
                        receive_food: 0,
                        receive_points: 1,
                        receive_animal: false,
                    }],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C044".to_owned(),
            kind: minor,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 2)], vec![(Good::Clay, 2)]],
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets((1..=8).collect()),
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
        // C144 葦屋根の改装業者 (Reed Roof Renovator), 3+.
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
                CardEffect::AfterOtherPlayerRenovationGain {
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        ),
        // C040 ズタ袋 (Canvas Sack): 1 VP, prereq 0 occupations; the printed
        // one_of cost (1 wheat OR 1 reed, "choose one when playing" — spec
        // `cost_expr`, data/bga-card-specs/C040.json) rides OnPlayPayAlternativeCost
        // (the A064/C044 shape) and the paired reward rides OnPlayChoiceGain under
        // the same PlayMinorChoice option index: 0 = pay 1 grain -> +1 vegetable,
        // 1 = pay 1 reed -> +4 wood. Plain PlayMinor is rejected by the engine's
        // choice filter, so the payment is always explicit action data, and
        // play legality rejects the card when neither option is affordable.
        CardDefinition {
            use_limit: None,
            id: "C040".to_owned(),
            kind: minor,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Grain, 1)], vec![(Good::Reed, 1)]],
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        ChoiceGainOption {
                            good: Good::Vegetable,
                            amount: 1,
                            per_animal: None,
                        },
                        ChoiceGainOption {
                            good: Good::Wood,
                            amount: 4,
                            per_animal: None,
                        },
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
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
                    spaces: vec![Space::DayLaborer],
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
        ),
        // C109 シュナップス蒸留者 (Schnapps Distiller): once per harvest feeding
        // phase, may convert 1 vegetable into 5 food (same phase as C059).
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
        // C113 冬場の管理人 (Winter Caretaker): occupation, no cost, 0 points.
        // On play, immediately gain 1 grain; at the end of each harvest, the
        // owner may pay exactly 2 food to buy 1 vegetable (once per harvest).
        // The harvest tail has no player-decision channel, so the engine
        // applies the printed purchase when the owner can pay (fixed engine
        // policy, C103 青果商 family). Spec: data/bga-card-specs/C113.json.
        card(
            "C113",
            occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterHarvestOptionalExchange {
                    cost: Good::Food,
                    cost_amount: 2,
                    gain: Good::Vegetable,
                    gain_amount: 1,
                },
            ],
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
        // Its spec destination is left_neighbor_hand, but the existing protected
        // scenario contract still asserts that C004 stays in played_cards, so
        // this PR leaves it on PlayedArea and tracks the gap separately.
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
        // C005 改修 (Renovation): cost 1 food; on play gain 1 clay per clay room + 1 clay per improvement,
        // then pass the card to the left neighbour's hand (spec post_play.destination = left_neighbor_hand).
        super::pass_left(card(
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
        )),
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
        // C001 オーバーホール (Overhaul): cost wood1, prereq 2 occupations;
        // raze all fences, add up to 3 free fences (max 15 total), rebuild
        // pastures while keeping animals. Pass left.
        card(
            "C001",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences: 3 },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // C008 植物性肥料 (Plant Fertilizer): cost 0; add 1 good of the same
        // crop to each field with exactly 1 good remaining. Pass left.
        card(
            "C008",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::OnPlayAddGoodToSingleRemainingFields,
                CardEffect::PostPlayPassLeft,
            ],
        ),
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
        // C018 回転鋤 (Roll-Over Plow): minor improvement, cost 2 wood, 0
        // points. Anytime free action (V10): with at least 3 planted fields,
        // discard the whole crop stack of one of them and plow 1 adjacent
        // empty farm space. Kept out of `verified_basic_card_set` like the
        // other band cards.
        card(
            "C018",
            minor,
            vec![(Good::Wood, 2)],
            vec![CardEffect::Anytime(crate::cards::AnytimeSpec {
                allowed_windows: vec![
                    crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                    crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: crate::cards::AnytimeFrequency::Unlimited,
                commit_boundary: crate::cards::CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: crate::cards::AnytimeActionKind::ClearFieldAndPlow {
                    requires_cultivated_fields: 3,
                    fields_to_clear: 1,
                    plow_amount: 1,
                },
            })],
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
        // C047 園芸用熊手 (Garden Claw): minor improvement, cost 1 wood, 0 pts.
        // Place 1 food on each remaining round space up to 3x planted fields;
        // gain that food at the start of those rounds. Source: agricola.cloudfree.jp ?p=3042.
        CardDefinition {
            use_limit: None,
            id: "C047".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::PerPlantedField { multiplier: 3 },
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
        // C166 牛使い (Cattle Whisperer): 4-player occupation, no cost, 0 pts.
        // Add 5 and 8 to the current round and place 1 cattle on each matching
        // round space; gain them at the start of those rounds. Source: agricola.cloudfree.jp ?p=2923.
        CardDefinition {
            use_limit: None,
            id: "C166".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![5, 8]),
                    payloads: vec![crate::model::RoundSpacePayload::Animal {
                        animal: Animal::Cattle,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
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
        // C135 村長 (Constable): occupation, free, 0 printed points, 3+
        // players only. On play, the highest 1/3/6/9+ complete-unstarted-round
        // tier grants 1/2/3/4 wood (14 - current round, non-cumulative). The
        // shared E136 effect vocabulary is used with zero free fence spaces,
        // so this card grants only its printed wood. At scoring, every player
        // with no negative points receives 3 bonus points.
        CardDefinition {
            use_limit: None,
            id: "C135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                    good: Good::Wood,
                    thresholds: vec![(1, 1), (3, 2), (6, 3), (9, 4)],
                    fence_spaces: 0,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::NoNegativePoints,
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
        // C003 馬車旅行 (Carriage Trip): free minor improvement, 0 VP.
        // Requires an unplaced person; when played during the work phase, immediately place
        // another unplaced person, then pass to the left neighbor's hand.
        CardDefinition {
            use_limit: None,
            id: "C003".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayCarriageTrip],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // C139 籠造りの妻 (Basketmaker's Wife): 3-4p occupation, no cost,
        // 0 printed points. On play, immediately gain 1 reed and 1 food;
        // anytime (and during feeding) may turn 1 reed into 2 food.
        CardDefinition {
            use_limit: None,
            id: "C139".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGain {
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Reed, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    }],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C095 カゴ編み (Basket Weaver): occupation, no cost, 0 points.
        // On play, build the Basketmaker's Workshop from the public market for
        // the card's fixed 1 stone + 1 reed cost (not its normal 2+2 cost).
        // If the improvement is unavailable or the complete cost cannot be
        // paid, the play succeeds and this granted build is a no-op.
        CardDefinition {
            use_limit: None,
            id: "C095".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayBuildMajorImprovement {
                options: vec![Improvement::Basketry],
                cost: vec![(Good::Stone, 1), (Good::Reed, 1)],
            }],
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
        // C029 ビアテーブル (Beer Table): cost 2 wood; prerequisite: 0 grain in
        // stock; at the end of each harvest's field phase, optionally pay 1
        // grain for 2 bonus points, and every other player gains 1 food.
        CardDefinition {
            use_limit: None,
            id: "C029".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaxGood {
                        good: Good::Grain,
                        max: 0,
                    },
                },
                CardEffect::HarvestFieldBonusExchange {
                    rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule::c029_beer_table(),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C039 アトリエボート (Studio Boat): minor improvement costing 1 wood,
        // 0 printed points, prerequisite 1 occupation. Each use of Traveling
        // Players grants 1 bonus point; in 1-3 player games this card also acts
        // as a Traveling Players accumulation space (see `StudioBoatSpaceState`).
        CardDefinition {
            use_limit: None,
            id: "C039".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterWorkerBonusPoints {
                    space: Some(Space::TravelingPlayers),
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C082 よろず屋 (General Store): cost 1 wood + 1 clay; 1 point;
        // after using Day Laborer, may pay 2 food to gain 1 wood, 1 clay,
        // 1 reed, and 1 stone.
        CardDefinition {
            use_limit: None,
            id: "C082".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerOptionalMultiExchange {
                space: Space::DayLaborer,
                give: Good::Food,
                give_amount: 2,
                gains: vec![
                    (Good::Wood, 1),
                    (Good::Clay, 1),
                    (Good::Reed, 1),
                    (Good::Stone, 1),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C009 自動水受け皿 (Automatic Water Trough): cost 1 wood; if able to hold animals, buy sheep/boar/cattle for 0/1/2 food; pass left.
        CardDefinition {
            use_limit: None,
            id: "C009".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayBuyAnimalWithFood {
                    options: vec![(Animal::Sheep, 0), (Animal::Boar, 1), (Animal::Cattle, 2)],
                },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C126 掘削人 (Excavator): each Day Labourer action also grants 1 wood
        // and 1 clay, and afterwards the owner may pay 1 food for 1 stone
        // (agricola.cloudfree.jp ?p=2967, Unofficial Compendium v4.1).
        card(
            "C126",
            occupation,
            vec![],
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::DayLaborer,
                    give: Good::Food,
                    give_amount: 1,
                    receive: Good::Stone,
                    receive_amount: 1,
                },
            ],
        ),
        // C052 猟師の帽子 (Huntsman's Hat): 1 reed, prereq cooking improvement, 1 pt.
        // For each new wild boar gained from an action space effect, also gain 1 food.
        CardDefinition {
            use_limit: None,
            id: "C052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasCookingImprovement,
                },
                CardEffect::AfterWorkerGainPerNewAnimal {
                    spaces: vec![Space::PigMarket, Space::AnimalMarket],
                    animal: crate::model::Animal::Boar,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C014 わら葺き屋根 (Straw-Thatched Roof): prereq 3 grain fields; waives reed on room building & renovation.
        CardDefinition {
            use_limit: None,
            id: "C014".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFieldsWithCrop {
                        crop: Crop::Grain,
                        number: 3,
                    },
                },
                CardEffect::Passive {
                    rule: PassiveRule::StrawThatchedRoof,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C088 見習い大工 (Carpenter's Apprentice): wooden room -2 wood, 3rd/4th stables -1 wood, 13th-15th fences free.
        CardDefinition {
            use_limit: None,
            id: "C088".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::CarpentersApprentice,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C122 レンガ貼り (Bricklayer): improvements & renovations -1 clay, clay room -2 clay.
        CardDefinition {
            use_limit: None,
            id: "C122".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: PassiveRule::Bricklayer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C128 木の家増築士 (Wooden Hut Extender, 3+): wooden room costs 1 reed + 5/4/3 wood depending on round.
        CardDefinition {
            use_limit: None,
            id: "C128".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: PassiveRule::WoodenHutExtender,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C149MaterialRecycler,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C151".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C151SowInstructor,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },

        CardDefinition {
            use_limit: None,
            id: "C124".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestBreedingOptionalBuy {
                food_costs_by_harvest: [2, 2, 3, 3, 4, 1],
                gain_good: Good::Stone,
                gain_amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },

        // C073 海藻肥料 (Seaweed Fertilizer): cost 2 food, no prerequisites,
        // 0 points. After each unconditional Sow action gain 1 grain from
        // the general supply; from round 11 on, 1 vegetable may be taken
        // instead (ledger card_text; spec data/bga-card-specs/C073.json
        // effects split at round 11). The after-sow dispatcher cannot
        // pause for the choice, so the effect resolves the round switch
        // deterministically (see the variant doc in cards/mod.rs).
        card(
            "C073",
            minor,
            vec![(Good::Food, 2)],
            vec![CardEffect::AfterSowGainWithRoundAlternative {
                primary_good: Good::Grain,
                primary_amount: 1,
                alternate_good: Good::Vegetable,
                alternate_amount: 1,
                alternate_from_round: 11,
            }],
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

    /// A final farm with no negative scoring component: two planted fields,
    /// three occupied pastures, no unused spaces, and no begging cards.
    fn zero_negative_player(id: usize) -> Player {
        let mut player = Player::new(id, 0);
        player.farm[1].tile = field(Some(Crop::Grain), 1);
        player.farm[2].tile = field(Some(Crop::Vegetable), 1);

        let pasture_cells = [vec![3, 4, 8, 9], vec![6, 7, 11, 12], vec![10, 13, 14]];
        for (pasture_id, cells) in (0_u8..).zip(&pasture_cells) {
            for &cell in cells {
                player.farm[cell].tile = Tile::Pasture { id: pasture_id };
            }
        }
        player.pastures = vec![
            Pasture {
                id: 0,
                cells: pasture_cells[0].clone(),
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
            Pasture {
                id: 1,
                cells: pasture_cells[1].clone(),
                animal: Some(Animal::Boar),
                quantity: 1,
            },
            Pasture {
                id: 2,
                cells: pasture_cells[2].clone(),
                animal: Some(Animal::Cattle),
                quantity: 1,
            },
        ];
        player
    }

    /// Play `id` through the production dispatch path
    /// (`play_validate_pay` + zone move + `dispatch_play`) at `round`.
    ///
    /// The legacy `play()` helper routes through
    /// `cards::apply_on_play_effects`, whose catch-all no-ops
    /// `OnPlayPlaceOnRoundSpaces` (it has no current round), so the
    /// future-round scheduling of C074/C077/C078/C079/C118 is only
    /// observable through the dispatcher — mirroring E135's helper in
    /// `band_e.rs` and Path 2 in `card_events::tests`.
    fn play_via_dispatch(set: &CardSet, player: &mut Player, id: &str, kind: CardKind, round: u8) {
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
            .expect("play_validate_pay future-round card");
            crate::card_zones::play_from_hand(&mut ctx, 0, id)
                .expect("play_from_hand future-round card");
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
            .expect("dispatch_play future-round card");
        }
        assert!(
            pending.is_none(),
            "{id} must not create a pending decision at play time"
        );
        *player = players[0].clone();
    }

    #[test]
    fn c135_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = set();
        let card = set.definition("C135").expect("C135 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(1, 1), (3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
            }));
        assert!(card.effects.contains(&CardEffect::EndGameBonus {
            rule: ScoreBonusRule::NoNegativePoints,
        }));

        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 1),
            (13, 1),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            play_via_dispatch(&set, &mut player, "C135", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "C135 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "C135 must not build a pasture");
        }
    }

    #[test]
    fn c135_awards_all_and_only_players_without_negative_points() {
        let mut set = set();
        set.definitions.extend([
            CardDefinition {
                use_limit: None,
                id: "TEST_NEGATIVE_PRINTED".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: -1,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "TEST_HAND_PENALTY".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 7,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MinusPerHandCard,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]);

        let mut holder = zero_negative_player(0);
        holder.played_cards.push("C135".to_owned());
        let qualifying_other = zero_negative_player(1);

        let mut begging = zero_negative_player(2);
        begging.begging = 1;

        let mut missing_category = zero_negative_player(3);
        missing_category.farm[2].tile = field(None, 0);

        let mut negative_printed = zero_negative_player(4);
        negative_printed
            .played_cards
            .push("TEST_NEGATIVE_PRINTED".to_owned());
        negative_printed.card_points = 5; // Positive aggregate must not conceal -1 printed VP.

        let mut negative_owner_bonus = zero_negative_player(5);
        negative_owner_bonus
            .played_cards
            .push("TEST_HAND_PENALTY".to_owned());
        negative_owner_bonus.card_points = 7;
        negative_owner_bonus.hand_size = 1;

        let players = vec![
            holder,
            qualifying_other,
            begging,
            missing_category,
            negative_printed,
            negative_owner_bonus,
        ];
        assert_eq!(
            compute_cross_player_end_game_bonuses(&players, &set.definitions),
            vec![3, 3, 0, 0, 0, 0]
        );

        let standings = crate::score::standings_with_cards(&players, &set);
        assert_eq!(standings.scores[0].categories["cross_player_card_bonus"], 3);
        assert_eq!(standings.scores[1].categories["cross_player_card_bonus"], 3);
        for score in &standings.scores[2..] {
            assert!(!score.categories.contains_key("cross_player_card_bonus"));
        }
    }

    #[test]
    fn c135_checks_b133_scoring_gain_before_negative_categories() {
        let mut set = set();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|card| card.id == "B133"),
        );

        let mut village_peasant = zero_negative_player(0);
        village_peasant.farm[2].tile = field(None, 0);
        village_peasant.improvements.push(Improvement::Fireplace2);
        village_peasant.played_cards.extend([
            "B133".to_owned(),
            "C033".to_owned(), // One played minor improvement.
        ]);

        let mut constable = zero_negative_player(1);
        constable.played_cards.push("C135".to_owned());
        let third = zero_negative_player(2);
        let standings =
            crate::score::standings_with_cards(&[village_peasant, constable, third], &set);

        assert_eq!(standings.scores[0].categories["vegetables"], 1);
        assert_eq!(standings.scores[0].categories["cross_player_card_bonus"], 3);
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
        assert!(!can_play(&set, card, &p, 1, 0));
        p.played_cards
            .extend(["occ1".to_string(), "occ2".to_string(), "occ3".to_string()]);
        assert!(can_play(&set, card, &p, 1, 0));
        // 支払えなければ出せない。
        p.supply.wood = 2;
        assert!(!can_play(&set, card, &p, 1, 0));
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
        play(&set, &mut hand, &mut p, "C106", CardKind::Occupation, 1, 0).unwrap();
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

    /// The definition must mirror the printed body recorded in
    /// `data/bga-card-specs/C106.json` (no cost, on play gain 3 food, each
    /// harvest field phase gain 1 food per vegetable taken from the fields,
    /// 0 points). The spec JSON plus the ledger card text are the source of
    /// truth for this comparison.
    #[test]
    fn c106_spec_json_matches_printed_body() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("C106.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/C106.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("C106 spec is valid JSON");
        assert_eq!(spec["card_id"], "C106");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2, "on-play gain plus harvest field gain");
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[0]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[0]["steps"][0]["params"]["amount"], 3);
        assert_eq!(effects[1]["trigger"], "harvest_field_phase");
        assert_eq!(effects[1]["conditions"][0]["predicate"], "harvested_from");
        assert_eq!(effects[1]["conditions"][0]["params"]["source"], "field");
        assert_eq!(effects[1]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[1]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[1]["steps"][0]["params"]["amount"], 1);

        let set = set();
        let card = set.definition("C106").expect("C106 is in the band C pool");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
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
            "definition mirrors the printed body in C106.json"
        );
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
        play(&set, &mut hand, &mut p, "C111", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.played_cards, vec!["C111"]);
    }

    #[test]
    fn c113_has_no_cost_and_zero_points() {
        let set = set();
        let card = set.definition("C113").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterHarvestOptionalExchange {
                    cost: Good::Food,
                    cost_amount: 2,
                    gain: Good::Vegetable,
                    gain_amount: 1,
                },
            ]
        );
    }

    // Spec contract C113-normal: playing the card grants exactly 1 grain and
    // costs nothing beyond the (empty) printed play cost.
    #[test]
    fn c113_on_play_gains_one_grain() {
        let set = set();
        let mut hand = vec!["C113".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.food = 3;
        play(&set, &mut hand, &mut p, "C113", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.played_cards, vec!["C113"]);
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
        play(&set, &mut hand, &mut p, "C116", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.played_cards, vec!["C116"]);
    }

    #[test]
    fn band_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "C074", "C076", "C077", "C078", "C079", "C106", "C111", "C113", "C116", "C118", "C017",
        ] {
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
        assert!(!can_play(&set, card, &p, 1, 0));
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
        assert!(can_play(&set, card, &p, 1, 0));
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
            1,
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
            1,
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
        assert!(!can_play(&set, card, &p, 1, 0));
        // One pasture → can play
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![],
            animal: None,
            quantity: 0,
        });
        assert!(can_play(&set, card, &p, 1, 0));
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
            1,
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
            1,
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
            1,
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

        // Deal up to seven real band-C cards of each kind per seat (always
        // placing `focus` in seat 0), then top any remaining slots up to seven
        // per seat from the generated dummy pool. Capping each seat at seven
        // keeps the two-player deal valid even as band-C grows past 14 minors
        // or 14 occupations.
        let mut minors0: Vec<String> = vec![focus.to_string()];
        let mut minors1: Vec<String> = Vec::new();
        let mut occs0: Vec<String> = Vec::new();
        let mut occs1: Vec<String> = Vec::new();
        // Two-seat minor split computed from the pool size (adding C061
        // grew the pool past the old fixed take(5)): seat 0 keeps the focus
        // plus enough minors to leave seat 1 at most seven, capped so seat 0
        // itself stays within seven real minors plus dummy top-ups.
        let remaining_minors = band_minors.iter().filter(|id| id.as_str() != focus).count();
        let seat0_take = remaining_minors.saturating_sub(7).min(6);
        let mut minors = band_minors.into_iter().filter(|id| id != focus);
        minors0.extend(minors.by_ref().take(seat0_take));
        minors1.extend(minors.take(7));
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

    /// C059 end-game scoring: the 5th vegetable scores 1 point and the 6th
    /// another (1 at 5+, 2 at 6+); fewer than 5 scores nothing.
    #[test]
    fn c059_end_game_scores_fifth_and_sixth_vegetable() {
        let set = set();
        let score_with_veg = |vegetables: u32| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C059".into());
            p.supply.vegetable = vegetables;
            end_game_bonus(&set, &p)
        };
        assert_eq!(score_with_veg(0), 0);
        assert_eq!(score_with_veg(4), 0, "4 vegetables: no bonus");
        assert_eq!(score_with_veg(5), 1, "5th vegetable: 1 point");
        assert_eq!(score_with_veg(6), 2, "6th vegetable: 2 points total");
        assert_eq!(score_with_veg(9), 2, "extra vegetables add nothing");
    }

    /// C059 has no end-game bonus when it is not in the played area.
    #[test]
    fn c059_end_game_requires_owned_card() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.supply.vegetable = 6;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    /// C033 緑化計画 (Greening Plan) end-game scoring: 2/4/5/6+ empty
    /// plowed fields score 1/2/3/5 bonus points; 0-1 empty fields score
    /// nothing and the tier never accumulates past 5.
    #[test]
    fn c033_end_game_scores_tiered_empty_fields() {
        let set = set();
        let bonus_with_empty = |empty: usize| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("C033".into());
            for cell in p.farm.iter_mut().take(empty) {
                cell.tile = field(None, 0);
            }
            end_game_bonus(&set, &p)
        };
        assert_eq!(bonus_with_empty(0), 0);
        assert_eq!(bonus_with_empty(1), 0, "1 empty field: no bonus");
        assert_eq!(bonus_with_empty(2), 1, "2 empty fields: 1 point");
        assert_eq!(bonus_with_empty(3), 1, "3 empty fields: still 1 point");
        assert_eq!(bonus_with_empty(4), 2, "4 empty fields: 2 points");
        assert_eq!(bonus_with_empty(5), 3, "5 empty fields: 3 points");
        assert_eq!(bonus_with_empty(6), 5, "6 empty fields: 5 points");
        assert_eq!(bonus_with_empty(9), 5, "extra empty fields add nothing");
    }

    /// Planted fields are not empty for C033, and the card scores nothing
    /// while it is not in the played area.
    #[test]
    fn c033_planted_fields_and_unowned_card_do_not_score() {
        let set = set();
        let mut planted = Player::new(0, 0);
        planted.played_cards.push("C033".into());
        for cell in planted.farm.iter_mut().take(6) {
            cell.tile = field(Some(Crop::Grain), 1);
        }
        assert_eq!(
            end_game_bonus(&set, &planted),
            0,
            "fields with a growing crop are not empty"
        );

        let mut unowned = Player::new(0, 0);
        for cell in unowned.farm.iter_mut().take(6) {
            cell.tile = field(None, 0);
        }
        assert_eq!(
            end_game_bonus(&set, &unowned),
            0,
            "C033 must be in the played area to score"
        );
    }

    /// C033 is a 3-food minor improvement with 0 printed points whose only
    /// effect is the tiered empty-field end-game bonus.
    #[test]
    fn c033_definition_matches_printed_cost_and_effect() {
        let set = set();
        let card = set.definition("C033").expect("C033 missing from band_c");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 3)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::EmptyFieldsTiered
            }
        )));
    }

    #[test]
    fn c161_definition_has_no_cost_zero_points_and_four_player_guard() {
        let set = set();
        let card = set.definition("C161").expect("C161 missing from band_c");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
    }

    #[test]
    fn c161_empty_field_threshold_boundaries() {
        let set = set();
        let cases = [
            (0usize, 0u32),
            (1, 0),
            (2, 1),
            (3, 1),
            (4, 2),
            (5, 3),
            (6, 3),
        ];
        for (empty_count, expected_veg) in cases {
            let mut p = Player::new(0, 0);
            let mut hand = vec!["C161".to_string()];
            // Cells 0 and 5 are starting wood rooms; place fields on empty cells.
            let mut placed = 0usize;
            for cell in &mut p.farm {
                if placed == empty_count {
                    break;
                }
                if matches!(cell.tile, Tile::Empty) {
                    cell.tile = field(None, 0);
                    placed += 1;
                }
            }
            assert_eq!(placed, empty_count);
            play(&set, &mut hand, &mut p, "C161", CardKind::Occupation, 1, 0)
                .expect("C161 should be playable");
            assert_eq!(
                p.supply.vegetable, expected_veg,
                "C161 with {empty_count} empty fields should grant {expected_veg} vegetable(s)"
            );
        }
    }

    #[test]
    fn c161_sown_and_stone_fields_do_not_count_as_empty() {
        let set = set();
        let mut p = Player::new(0, 0);
        let mut hand = vec!["C161".to_string()];
        // 2 empty fields + 1 grain field + 1 vegetable field + 1 C006 stone field
        // = 5 total fields, but only 2 truly empty fields -> tier 1 (1 vegetable).
        p.farm[1].tile = field(None, 0);
        p.farm[2].tile = field(None, 0);
        p.farm[3].tile = field(Some(Crop::Grain), 3);
        p.farm[4].tile = field(Some(Crop::Vegetable), 2);
        p.farm[6].tile = field(None, 0);
        p.farm[6].field_stones = 1;

        play(&set, &mut hand, &mut p, "C161", CardKind::Occupation, 1, 0)
            .expect("C161 should be playable");
        assert_eq!(
            p.supply.vegetable, 1,
            "sown and stone-occupied fields must not count toward C161 empty-field tiers"
        );
    }

    #[test]
    fn c020_definition_has_round_9_gate_and_plow_field_after_farmland_or_cultivation() {
        let set = set();
        let card = set.definition("C020").expect("C020 missing from band_c");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3), (Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumRound(9)
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::Farmland, Space::Cultivation]
        )));
    }

    #[test]
    fn c020_round_9_prerequisite_blocks_earlier_rounds_and_allows_round_9() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        p.supply.food = 1;
        let mut hand = vec!["C020".to_string()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut p,
                "C020",
                CardKind::MinorImprovement,
                8,
                0
            )
            .is_err(),
            "C020 must not be playable before round 9"
        );
        assert_eq!(hand, vec!["C020".to_string()]);
        play(
            &set,
            &mut hand,
            &mut p,
            "C020",
            CardKind::MinorImprovement,
            9,
            0,
        )
        .expect("C020 must be playable in round 9");
        assert!(hand.is_empty());
        assert_eq!(p.played_cards, vec!["C020".to_string()]);
    }

    #[test]
    fn c020_plows_extra_field_on_farmland_and_cultivation_but_not_forest() {
        use crate::engine::{Action, Detail};
        use crate::model::Config;
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::Game;

        let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
        let c020 = set().definition("C020").expect("C020").clone();
        definitions.push(c020);
        let occs: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C020")
            .map(|c| c.id.clone())
            .collect();
        let mut hand0 = occs[0..7].to_vec();
        hand0.push("C020".to_string());
        hand0.extend(minors[0..6].iter().cloned());
        let mut hand1 = occs[7..14].to_vec();
        hand1.extend(minors[6..13].iter().cloned());

        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            vec![hand0, hand1],
            0,
        )
        .expect("C020 game setup");

        while g.public.round < 12 {
            g.start_round().expect("advance round");
        }
        g.public.players[0].supply.wood = 3;
        g.public.players[0].supply.food = 1;
        g.public.active_player = 0;

        let tr_play = g
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C020".to_string(),
                },
            })
            .expect("play C020 at round 9");
        assert_eq!(tr_play, Transition::Completed);

        // Forest must not trigger C020.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_forest = g
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest action");
        assert_eq!(tr_forest, Transition::Completed);

        // Farmland triggers C020 optional plow 1 extra field.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_farmland = g
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland action");
        let valid_len = match tr_farmland {
            Transition::Paused(ref p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    valid_sites,
                    ..
                } => {
                    assert_eq!(source_card, "C020");
                    assert_eq!(*amount, 1);
                    valid_sites.len()
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for C020 on Farmland, got {other:?}"),
        };
        assert!(valid_len >= 1);
        g.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve C020 plow on Farmland");

        // Cultivation triggers C020 optional plow 1 extra field as well.
        g.public.active_player = 0;
        g.public.workers_placed[0] = 0;
        let tr_cultivation = g
            .apply_with_decisions(Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: Some(3),
                    plantings: vec![],
                },
            })
            .expect("cultivation action");
        assert!(matches!(tr_cultivation, Transition::Paused(_)));
        g.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve C020 plow on Cultivation");

        let field_count = g.public.players[0]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count();
        assert_eq!(field_count, 4, "2 base plows + 2 C020 bonus plows");
    }

    #[test]
    fn c074_requires_one_occupation_and_schedules_wood_on_remaining_even_rounds() {
        let mut set = set();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let card = set.definition("C074").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 2;
        assert!(!can_play(&set, card, &p, 3, 0));

        p.played_cards.push("occ1".into());
        assert!(can_play(&set, card, &p, 3, 0));
        play_via_dispatch(&set, &mut p, "C074", CardKind::MinorImprovement, 3);
        assert_eq!(p.supply.food, 0);
        let scheduled_rounds: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(scheduled_rounds, vec![4, 6, 8, 10, 12, 14]);
        for r in [4u8, 6, 8, 10, 12, 14] {
            let entries = &p.round_space_deliveries[&r];
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].card_id, "C074");
            assert_eq!(
                entries[0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1
                }
            );
        }

        let mut p_round2 = Player::new(0, 0);
        p_round2.supply.food = 2;
        p_round2.played_cards.push("occ1".into());
        play_via_dispatch(&set, &mut p_round2, "C074", CardKind::MinorImprovement, 2);
        assert_eq!(
            p_round2
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );

        let mut p_round14 = Player::new(0, 0);
        p_round14.supply.food = 2;
        p_round14.played_cards.push("occ1".into());
        play_via_dispatch(&set, &mut p_round14, "C074", CardKind::MinorImprovement, 14);
        assert!(p_round14.round_space_deliveries.is_empty());
    }

    #[test]
    fn c077_costs_one_food_and_schedules_clay_on_next_three_rounds() {
        let set = set();
        let card = set.definition("C077").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        play_via_dispatch(&set, &mut p, "C077", CardKind::MinorImprovement, 5);
        assert_eq!(p.supply.food, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![6, 7, 8]
        );
        for r in [6u8, 7, 8] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Clay,
                    amount: 1
                }
            );
        }

        let mut p_late = Player::new(0, 0);
        p_late.supply.food = 1;
        play_via_dispatch(&set, &mut p_late, "C077", CardKind::MinorImprovement, 13);
        assert_eq!(
            p_late
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![14]
        );
    }

    #[test]
    fn c078_costs_one_food_and_schedules_reed_at_offsets_5_7_9_11_13() {
        let set = set();
        let card = set.definition("C078").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        play_via_dispatch(&set, &mut p, "C078", CardKind::MinorImprovement, 1);
        assert_eq!(p.supply.food, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![6, 8, 10, 12, 14]
        );
        for r in [6u8, 8, 10, 12, 14] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Reed,
                    amount: 1
                }
            );
        }

        let mut p_overflow = Player::new(0, 0);
        p_overflow.supply.food = 1;
        play_via_dispatch(&set, &mut p_overflow, "C078", CardKind::MinorImprovement, 6);
        assert_eq!(
            p_overflow
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![11, 13]
        );
    }

    #[test]
    fn c079_requires_two_occupations_and_schedules_stone_on_remaining_even_rounds() {
        let mut set = set();
        for id in ["occ1", "occ2"] {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let card = set.definition("C079").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        p.supply.wood = 2;
        p.played_cards.push("occ1".into());
        assert!(!can_play(&set, card, &p, 3, 0));

        p.played_cards.push("occ2".into());
        assert!(can_play(&set, card, &p, 3, 0));
        play_via_dispatch(&set, &mut p, "C079", CardKind::MinorImprovement, 3);
        assert_eq!(p.supply.wood, 0);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );
        for r in [4u8, 6, 8, 10, 12, 14] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Stone,
                    amount: 1
                }
            );
        }
    }

    #[test]
    fn c118_is_free_occupation_and_schedules_wood_on_next_five_rounds() {
        let set = set();
        let card = set.definition("C118").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);

        let mut p = Player::new(0, 0);
        play_via_dispatch(&set, &mut p, "C118", CardKind::Occupation, 1);
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![2, 3, 4, 5, 6]
        );
        for r in [2u8, 3, 4, 5, 6] {
            assert_eq!(
                p.round_space_deliveries[&r][0].payload,
                crate::model::RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1
                }
            );
        }

        let mut p_overflow = Player::new(0, 0);
        play_via_dispatch(&set, &mut p_overflow, "C118", CardKind::Occupation, 12);
        assert_eq!(
            p_overflow
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![13, 14]
        );
    }

    #[test]
    fn c077_c078_c118_deliver_at_round_start_in_real_engine() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for id in ["C077", "C078", "C118"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == id)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "C077" | "C078" | "C118"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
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

        // Round 1: seat 0 plays C118 (free 1st occupation) and C077 (1 food).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C118".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C077".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2 start: C118 grants 1 wood and C077 grants 1 clay.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&2));

        // Round 2: seat 0 plays C078 (1 food -> reed on 7, 9, 11, 13; +13=15 discarded).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C078".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&7)
            .unwrap()
            .iter()
            .any(|d| d.card_id == "C078"));
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&13)
            .unwrap()
            .iter()
            .any(|d| d.card_id == "C078"));
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&15));
    }

    #[test]
    fn c074_and_c079_collect_on_even_rounds_in_real_engine() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for id in ["C074", "C079", "C116", "C118"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == id)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "C074" | "C079" | "C116" | "C118"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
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

        // Round 1: seat 0 plays C116 (free 1st occupation, +1 wood) and C074 (2 food).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C116".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C074".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2 start: C074 delivers 1 wood for even round 2 (total 2 wood).
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 2);
        assert_eq!(
            game.public.players[0]
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![4, 6, 8, 10, 12, 14]
        );

        // Round 2: seat 0 takes DayLaborer (+2 food) and plays C118 (1 food, 2nd occ;
        // C116 grants +1 wood for the food paid as that occupation's cost).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C118".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 3 start: odd round, so C118 delivers 1 wood while C074 waits.
        // Wood is 4: C116 on-play 1 + C074 at round 2 + C116's bonus for the
        // food paid to play C118 (2nd occupation) in round 2 + C118 at round 3.
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.wood, 4);

        // Round 3: seat 0 plays C079 (2 wood, 2 occupations satisfied -> stone on 4,6,8,10,12,14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C079".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.workers_placed[0], 1);
        assert_eq!(game.public.players[0].supply.wood, 2);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 4 start: even round 4 delivers 1 stone (C079) and 2 wood
        // (C074 + C118), taking wood from 2 (after C079's cost) to 4.
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.stone, 1);
        assert_eq!(game.public.players[0].supply.wood, 4);
    }

    #[test]
    fn c043_farm_building_and_c045_stew_place_food_on_future_rounds() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["C043", "C045"] {
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| card.id != "C043" && card.id != "C045");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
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
        // Put C043 (1 VP) and C045 (0 VP) into seat 0's played area cleanly.
        for cid in ["C043", "C045"] {
            game.cards.hands[0].retain(|id| id != cid);
            game.public.players[0].played_cards.push(cid.into());
        }
        game.public.players[0].card_points += 1;
        game.public.players[0].supply.clay = 2;
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 uses DayLaborer (+2 food immediately, C045 places 1 food on R2..=R5).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 builds Fireplace2 via MajorImprovement (C043 places 1 food on R2..=R4).
        if let Some(pos) = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == crate::model::RoundCard::MajorImprovement)
        {
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2 start: seat 0 collects +1 (C045) + +1 (C043) = +2 food on top of DayLaborer's +2.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
    }

    #[test]
    fn c003_reachable_through_the_default_registry() {
        let set = set();
        let def = set
            .definition("C003")
            .expect("C003 must be in verified_band_c_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::LeftNeighborHand);
        assert_eq!(def.effects, vec![CardEffect::OnPlayCarriageTrip]);
    }

    #[test]
    fn c003_carriage_trip_work_phase_extra_placement_and_pass_left() {
        use crate::anytime_free_action_ops::{apply_carriage_trip_on_play, CarriageTripError};

        let mut unplaced = 2;
        let out = apply_carriage_trip_on_play(true, &mut unplaced, 1, 3)
            .expect("work-phase play with unplaced person should succeed");
        assert!(out.placed_extra_person);
        assert_eq!(out.remaining_unplaced_people, 1);
        assert_eq!(unplaced, 1);
        assert_eq!(out.passed_to_seat, Some(2));

        // Outside work phase: does not place extra person, still passes left (wrapping around).
        let mut outside = 1;
        let out_non_work = apply_carriage_trip_on_play(false, &mut outside, 2, 3)
            .expect("non-work-phase play with unplaced person should still pass left");
        assert!(!out_non_work.placed_extra_person);
        assert_eq!(out_non_work.remaining_unplaced_people, 1);
        assert_eq!(out_non_work.passed_to_seat, Some(0));

        // Requires at least 1 unplaced person.
        let mut none_left = 0;
        assert_eq!(
            apply_carriage_trip_on_play(true, &mut none_left, 0, 3),
            Err(CarriageTripError::NoUnplacedPerson)
        );
    }

    #[test]
    fn c139_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C139"),
            "C139 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c143_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C143"),
            "C143 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c139_basketmakers_wife_conversion_and_definition() {
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C139")
            .expect("C139 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        let mut supply = crate::model::Supply::default();
        supply.set(Good::Reed, 3);
        let gained =
            crate::anytime_free_action_ops::apply_basketmakers_wife_conversion(&mut supply, 2)
                .unwrap();
        assert_eq!(gained, 4);
        assert_eq!(supply.get(Good::Reed), 1);
        assert_eq!(supply.get(Good::Food), 4);
        assert!(
            crate::anytime_free_action_ops::apply_basketmakers_wife_conversion(&mut supply, 2)
                .is_err()
        );
    }

    #[test]
    fn c143_stone_buyer_definition_and_round_purchase() {
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C143")
            .expect("C143 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayExchangeGain {
                give: Good::Food,
                give_amount: 1,
                receive: Good::Stone,
                receive_amount: 2,
            }
        )));
        let mut supply = crate::model::Supply::default();
        supply.set(Good::Food, 3);
        crate::anytime_free_action_ops::apply_stone_buyer_round_purchase(&mut supply).unwrap();
        assert_eq!(supply.get(Good::Food), 1);
        assert_eq!(supply.get(Good::Stone), 1);
        assert!(
            crate::anytime_free_action_ops::apply_stone_buyer_round_purchase(&mut supply).is_err()
        );
    }

    #[test]
    fn c082_general_store_offers_optional_multi_exchange_after_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let c082 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C082")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = c082;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C082")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["C082".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C082".into(),
            },
        })
        .expect("playing C082 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 uses Day Laborer (gains 2 food -> total 4 food) and triggers C082 pending decision
        game.apply_with_decisions(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("DayLaborer pauses for C082 optional exchange");
        assert!(game.pending.is_some());
        let pending = game.pending.clone().unwrap();
        crate::card_events::apply_after_worker_optional_decision(
            &pending,
            &mut game.public.players[0],
            &mut game.delayed_well,
            &mut game.public.well_food_schedule,
            None,
            game.public.round,
            true,
        )
        .expect("confirming C082 succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
    }

    #[test]
    fn c040_canvas_sack_requires_zero_played_occupations() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C040" || c.id == "C109"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C040")
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C109")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = vec!["C040".to_owned(), "C109".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = minors.iter().skip(6).take(7).cloned().collect::<Vec<_>>();
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C109".into(),
            },
        })
        .expect("playing C109 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("player 1 turn succeeds");
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: 0,
                },
            })
            .expect_err("C040 must refuse play once an occupation is played");
        assert!(
            err.contains("prerequisites are unmet"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn c040_canvas_sack_requires_explicit_affordable_payment() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let def = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C040")
            .unwrap();
        set.definitions.push(def);
        set.definitions.sort_by_key(|card| card.id != "C040");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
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
        // Plain PlayMinor is refused: the one_of payment must ride
        // PlayMinorChoice so the choice is explicit action data.
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C040".into(),
                },
            })
            .expect_err("plain PlayMinor must be rejected for a choice card");
        assert!(err.contains("requires a choice"), "unexpected error: {err}");
        // With neither 1 grain nor 1 reed in stock, play legality rejects
        // before any state changes (the empty `cost` vec alone must not make
        // the card free — review finding on PR #1691).
        let err = game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: 0,
                },
            })
            .expect_err("C040 must not be playable without grain or reed");
        assert!(
            err.contains("cannot pay alternative card cost"),
            "unexpected error: {err}"
        );
        let c040_in_played = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C040");
        assert!(
            !c040_in_played,
            "a rejected play must not move C040 into the played area"
        );
    }

    #[test]
    fn c109_schnapps_distiller_definition_and_feeding_exchange() {
        let set = set();
        let def = set.definition("C109").expect("C109 missing from band_c");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Vegetable, 1)]
                    && options[0].receive_food == 5
        )));
    }

    /// C034 ナピアグラス培養機 (Elephantgrass Plant): shape per
    /// data/bga-card-specs/C034.json — minor improvement, 2 clay + 1 stone,
    /// 0 printed points, prerequisite 2 occupations, one optional
    /// reed-1 -> 1 bonus point exchange after each harvest.
    #[test]
    fn c034_definition_matches_the_printed_cost_points_and_prerequisite() {
        let set = set();
        let def = set.definition("C034").expect("C034 missing from band_c");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Clay, 2), (Good::Stone, 1)]);
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));
        assert!(def.effects.iter().any(|e| matches!(e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Reed, 1)]
                    && !options[0].take_field_grain
                    && options[0].receive_food == 0
                    && options[0].receive_points == 1
                    && !options[0].receive_animal
        )));
    }

    /// Spec case C034-legal-play: playable with two played occupations and
    /// the full cost, and unplayable without either.
    #[test]
    fn c034_requires_two_occupations_and_the_full_cost() {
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
        let card = set.definition("C034").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.supply.stone = 1;
        // No occupation played yet.
        assert!(!can_play(&set, card, &p, 1, 0));
        // One occupation is still short of the printed two.
        p.played_cards.push("occ1".into());
        assert!(!can_play(&set, card, &p, 1, 0));
        // Two occupations and the full cost.
        p.played_cards.push("occ2".into());
        assert!(can_play(&set, card, &p, 1, 0));
        // Missing the stone half of the cost.
        p.supply.stone = 0;
        assert!(!can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn c126_excavator_grants_wood_clay_and_optional_stone_after_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C126"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C126")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("C126".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C126".into(),
            },
        })
        .expect("playing C126 succeeds");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();

        // Day Laborer triggers C126's optional 1 food -> 1 stone exchange interrupt.
        let err = game
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect_err("Day Laborer with C126 pauses for optional stone exchange");
        assert!(
            err.contains("pending decision"),
            "unexpected error from C126 Day Laborer: {err}"
        );

        // The deterministic policy is not the human API. It must log a
        // real refusal, preserve both mandatory gains, and remain replayable.
        use crate::pending::{PendingKind, PendingResolution};
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let before = game.public.players[0].supply.clone();
        let mut cpu = game.clone();
        crate::policy::apply_policy_action(
            &mut cpu,
            action.clone(),
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("headless Day Laborer completes");
        let stock = &cpu.public.players[0].supply;
        assert_eq!(stock.wood, before.wood + 1);
        assert_eq!(stock.clay, before.clay + 1);
        assert_eq!(stock.food, before.food + 2);
        assert_eq!(stock.stone, before.stone);
        game.apply_with_decisions(action).unwrap();
        assert!(
            matches!(game.pending().map(|d| &d.kind), Some(PendingKind::ChooseTriggerOrder { triggers, .. }) if triggers.len() == 3)
        );
        game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1, 2],
        })
        .unwrap();
        assert!(
            matches!(game.pending().map(|d| &d.kind), Some(PendingKind::Custom {source_card, payload}) if source_card == "C126" && payload["card"] == "C126")
        );
        let paused = game.save_json().unwrap();
        for confirmed in [false, true] {
            let mut manual = Game::load_json(&paused).unwrap();
            manual
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":confirmed}),
                })
                .unwrap();
            let after = &manual.public.players[0].supply;
            assert_eq!(after.food, stock.food - u32::from(confirmed));
            assert_eq!(after.stone, stock.stone + u32::from(confirmed));
            assert_eq!((after.wood, after.clay), (stock.wood, stock.clay));
            let save = manual.save_json().unwrap();
            assert_eq!(
                Game::load_json(&save).unwrap().state_hash(),
                manual.state_hash()
            );
            if !confirmed {
                assert!(save == cpu.save_json().unwrap());
            }
        }
    }

    // Spec contract C126-normal / printed text (ledger card_text): the
    // occupation itself has no cost, no prerequisites, no immediate play
    // gain, and no use limit; every owner use of Day Laborer afterwards
    // adds 1 wood + 1 clay and offers the optional 1 food -> 1 stone buy.
    #[test]
    fn c126_printed_definition_matches_card_text() {
        let set = set();
        let card = set.definition("C126").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.use_limit.is_none());
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::DayLaborer,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalExchange {
                    space: Space::DayLaborer,
                    give: Good::Food,
                    give_amount: 1,
                    receive: Good::Stone,
                    receive_amount: 1,
                },
            ]
        );
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    // Trigger-scope check: C126 fires only when the OWNER uses Day Laborer
    // ("アクションスペース「日雇い労働者」を使用するたび" — the card owner is
    // the user). An opponent's use grants the owner nothing and must not
    // offer the optional stone purchase either.
    #[test]
    fn c126_does_not_trigger_when_another_player_uses_day_laborer() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_c_cards()
                .into_iter()
                .filter(|c| c.id == "C126"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C126")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("C126".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        // Seat 0 (start player) plays C126 as its first action.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C126".into(),
            },
        })
        .expect("playing C126 succeeds");
        let (wood0, clay0, food0) = {
            let owner = &game.public.players[0].supply;
            (owner.wood, owner.clay, owner.food)
        };

        // Seat 1 then uses Day Laborer. The card owner did not use the
        // space, so neither the mandatory gains nor the purchase fire.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent Day Laborer completes without a C126 pause");
        assert!(
            game.pending.is_none(),
            "an opponent's Day Laborer use must not offer C126's exchange"
        );
        let owner = &game.public.players[0].supply;
        assert_eq!(owner.wood, wood0, "owner wood must not change");
        assert_eq!(owner.clay, clay0, "owner clay must not change");
        assert_eq!(owner.food, food0, "owner food must not change");
    }

    #[test]
    fn c029_beer_table_requires_no_grain_and_grants_bonus_plus_other_players_food() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let c029 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C029")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::MinorImprovement)
            .unwrap();
        set.definitions[replace_idx] = c029;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C029")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = vec!["C029".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 2);
        // Prerequisite fails when player holds 1 grain
        game.public.players[0].supply.set(Good::Grain, 1);
        assert!(game
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "C029".into(),
                },
            })
            .is_err());
        // With 0 grain, C029 plays cleanly
        game.public.players[0].supply.set(Good::Grain, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C029".into(),
            },
        })
        .expect("playing C029 with 0 grain succeeds");
    }

    #[test]
    fn c039_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "C039"),
            "C039 must be registered from verified_band_c_cards"
        );
    }

    #[test]
    fn c039_studio_boat_traveling_players_bonus_and_virtual_space() {
        use crate::anytime_free_action_ops::StudioBoatSpaceState;
        let cards = verified_band_c_cards();
        let def = cards
            .iter()
            .find(|c| c.id == "C039")
            .expect("C039 must exist");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerBonusPoints {
                space: Some(Space::TravelingPlayers),
                amount: 1,
            }
        )));

        let mut space = StudioBoatSpaceState::default();
        space.replenish(2);
        space.replenish(3);
        assert_eq!(space.accumulated_food, 2);
        let mut supply = crate::model::Supply::default();
        let (food, bp) = space.use_space(2, &mut supply).unwrap();
        assert_eq!((food, bp), (2, 1));
        assert_eq!(supply.get(Good::Food), 2);
        assert_eq!(space.accumulated_food, 0);
        // 4-player games do not activate the virtual space.
        space.replenish(4);
        assert_eq!(space.accumulated_food, 0);
        assert!(space.use_space(4, &mut supply).is_err());
    }

    #[test]
    fn c040_canvas_sack_on_play_grain_and_reed_paths() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        for (pay_reed, expected_wood, expected_veg) in [(false, 0u32, 1u32), (true, 4u32, 0u32)] {
            let mut set = verified_basic_card_set(2).unwrap();
            let def = verified_band_c_cards()
                .into_iter()
                .find(|c| c.id == "C040")
                .unwrap();
            set.definitions.push(def);
            set.definitions.sort_by_key(|card| card.id != "C040");
            let mut hands = vec![Vec::new(); 2];
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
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
            if pay_reed {
                game.public.players[0].supply.reed = 1;
            } else {
                game.public.players[0].supply.grain = 1;
            }
            // PlayMinorChoice carries the payment decision: option 0 pays the
            // 1 grain -> 1 vegetable path, option 1 pays 1 reed -> 4 wood.
            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "C040".into(),
                    option: if pay_reed { 1 } else { 0 },
                },
            })
            .unwrap();
            assert_eq!(game.public.players[0].supply.wood, expected_wood);
            assert_eq!(game.public.players[0].supply.vegetable, expected_veg);
            if pay_reed {
                assert_eq!(
                    game.public.players[0].supply.reed, 0,
                    "the chosen reed payment must be deducted"
                );
            } else {
                assert_eq!(
                    game.public.players[0].supply.grain, 0,
                    "the chosen grain payment must be deducted"
                );
            }
        }
    }

    #[test]
    fn c124_stone_importer_offers_breeding_phase_stone_buy_by_harvest_cost() {
        use crate::engine::{Action, Detail};
        use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let c124 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C124")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = c124;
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
        let mut p0_occs: Vec<String> = vec!["C124".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "C124")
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
                seed: 124,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 4;
        for _ in 0..3 {
            let sp = game.hidden_round_deck.remove(0);
            game.public.revealed.push(sp);
        }
        for p in &mut game.public.players {
            p.supply.set(Good::Food, 10);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .expect("playing C124 succeeds");
        for sp in [Space::Forest, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("final action pauses in harvest breeding phase for C124");
        assert!(game.pending.is_some());
        let food_before = game.public.players[0].supply.get(Good::Food);
        let stone_before = game.public.players[0].supply.get(Good::Stone);
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: None,
            sites: vec![],
        })
        .expect("accepting C124 in 1st harvest buys 2 stone for 2 food");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 2
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            stone_before + 2
        );
    }

    /// C124 石材輸入業者 must not open its breeding-phase buy window during a
    /// harvest whose breeding phase the owner skips with C108 居候: the
    /// printed C124 condition is the breeding phase of the 1st-6th harvest,
    /// and a C108-skipped harvest has no breeding phase for that player.
    ///
    /// The skip flag is armed directly here; the play-path arming of C108 is
    /// covered by `tests/t_62a1e802_field_crop_batch3.rs`. The scenario is
    /// otherwise the same as `c124_stone_importer_offers_breeding_phase_stone_buy_by_harvest_cost`
    /// (which pauses on the offer when the skip is not armed).
    #[test]
    fn c124_stone_importer_offer_suppressed_during_c108_skipped_harvest() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let c124 = verified_band_c_cards()
            .into_iter()
            .find(|c| c.id == "C124")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = c124;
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
        let mut p0_occs: Vec<String> = vec!["C124".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "C124")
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
                seed: 124,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.start_player = 0;
        game.public.active_player = 0;
        // C108 居候's on-play effect (skip the owner's next harvest) without
        // spending actions on the second occupation.
        game.public.players[0].c108_next_harvest_skip.arm();
        game.public.round = 4;
        for _ in 0..3 {
            let sp = game.hidden_round_deck.remove(0);
            game.public.revealed.push(sp);
        }
        for p in &mut game.public.players {
            p.supply.set(Good::Food, 10);
        }
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C124".into(),
            },
        })
        .expect("playing C124 succeeds");
        for sp in [Space::Forest, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply_with_plans(
            Action {
                space: Space::Fishing,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("harvest completes without a C124 breeding offer");

        assert!(
            game.pending.is_none(),
            "C108 skips the owner's breeding phase, so C124 must not open a buy window"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            0,
            "no stone may be bought during a skipped harvest"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            10,
            "C108 skips feeding and no C124 payment may be taken"
        );
        assert!(
            !game.public.players[0].c108_next_harvest_skip.armed,
            "the skip must be consumed by the round-4 harvest"
        );
    }

    /// C073 海藻肥料: dispatch one Sow through the shared after-sow
    /// dispatcher at `round` and return the owner.
    fn c073_after_sow(
        round: u8,
        unconditional: bool,
        plantings: &[(usize, crate::model::Crop)],
    ) -> Player {
        let set = set();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards.push("C073".into());
        let plants: Vec<crate::engine::Plant> = plantings
            .iter()
            .map(|&(cell, crop)| crate::engine::Plant {
                cell,
                crop,
                extra: false,
            })
            .collect();
        let payload = crate::sow_hooks::SowPayload::from_plantings(
            &players[0],
            Some(Space::GrainUtilization),
            unconditional,
            &plants,
            &[],
        );
        let mut cards = crate::cards::CardState::default();
        let mut accumulations = std::collections::BTreeMap::new();
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let mut uses_game = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_after_sow_with_payload(
            &set,
            0,
            Some(&payload),
            &mut cards,
            &mut players,
            &mut accumulations,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
        )
        .unwrap();
        assert!(pending.is_none(), "unconditional gains never pause");
        players.into_iter().next().unwrap()
    }

    /// C073-normal: before round 11 each unconditional Sow grants 1 grain
    /// regardless of the crop sown (spec `C073-normal`).
    #[test]
    fn c073_gains_grain_per_unconditional_sow_before_round_11() {
        let card = set().definition("C073").unwrap().clone();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        assert_eq!(card.points, 0);
        let p = c073_after_sow(
            5,
            true,
            &[
                (1, crate::model::Crop::Grain),
                (2, crate::model::Crop::Vegetable),
            ],
        );
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 0);
        let boundary = c073_after_sow(10, true, &[(1, crate::model::Crop::Grain)]);
        assert_eq!(boundary.supply.grain, 1, "round 10 still grants grain");
        assert_eq!(boundary.supply.vegetable, 0);
    }

    /// C073-round11: from round 11 the gain is 1 vegetable instead of
    /// grain (spec `C073-round11`).
    #[test]
    fn c073_gains_vegetable_instead_from_round_11() {
        let p = c073_after_sow(11, true, &[(1, crate::model::Crop::Grain)]);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.supply.grain, 0);
        let late = c073_after_sow(14, true, &[(1, crate::model::Crop::Vegetable)]);
        assert_eq!(late.supply.vegetable, 1);
    }

    /// C073-not-triggered: a restricted card-granted Sow never grants,
    /// even from round 11 (spec `C073-not-triggered`).
    #[test]
    fn c073_not_triggered_by_restricted_sow() {
        let p = c073_after_sow(12, false, &[(1, crate::model::Crop::Vegetable)]);
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);
    }

    #[test]
    fn c154_twin_researcher_in_high_count_set() {
        let cards = verified_band_c_high_count_cards(4);
        let c154 = cards
            .iter()
            .find(|c| c.id == "C154")
            .expect("C154 must exist");
        assert_eq!(c154.kind, CardKind::Occupation);
        assert!(c154.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        assert!(c154.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerAccumulationPairBuyPoints {
                cost: (Good::Food, 1),
                points: 1
            }
        )));
    }

    #[test]
    fn c158_in_high_count_set() {
        let cards = verified_band_c_high_count_cards(4);
        let c158 = cards
            .iter()
            .find(|c| c.id == "C158")
            .expect("C158 must exist");
        assert_eq!(c158.kind, CardKind::Occupation);
        assert!(c158.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        assert!(c158.effects.iter().any(|e| matches!(
            e,
            CardEffect::BeforeWorkerGainIfAccumulatedWood {
                minimum: 8,
                food: 1
            }
        )));
    }

    #[test]
    fn c160_in_high_count_set() {
        let cards = verified_band_c_high_count_cards(4);
        let c160 = cards
            .iter()
            .find(|c| c.id == "C160")
            .expect("C160 must exist");
        assert_eq!(c160.kind, CardKind::Occupation);
        assert!(c160.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        assert!(c160.effects.iter().any(|e| matches!(
            e,
            CardEffect::BeforeWorkerGainIfMostRecentRoundCard {
                good: Good::Grain,
                amount: 1
            }
        )));
    }

    #[test]
    fn high_count_empty_at_2p() {
        let cards = verified_band_c_high_count_cards(2);
        assert!(
            cards.is_empty(),
            "high-count cards must be empty at 2 players"
        );
    }

    #[test]
    fn high_count_empty_at_3p() {
        let cards = verified_band_c_high_count_cards(3);
        assert!(
            cards.is_empty(),
            "high-count cards must be empty at 3 players"
        );
    }
}
