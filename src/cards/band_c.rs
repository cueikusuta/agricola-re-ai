//! C-deck band card definitions.
use super::{
    AccumulationMatcher, CardDefinition, CardEffect, CardKind, CardRequirement, ChoiceGainOption,
    CountKind, FeedingExchangeOption, HarvestFieldRule, PassiveRule, ScoreBonusRule,
};
use crate::card_stack::CardStackToken;
use crate::model::{Animal, Crop, Good, House, Improvement, Space};
use std::collections::BTreeMap;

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
        // C090 畑番 (Field Watchman, PR #809): occupation, no cost, 0 points.
        // Each time the owner uses the Grain Seeds space, they may plow 1
        // additional field (no cost). Spec: data/bga-card-specs/C090.json
        // (bga_checked, BGA wiki p=2999).
        card(
            "C090",
            occupation,
            vec![],
            vec![CardEffect::AfterWorkerSpaceOptionalPlow {
                spaces: vec![Space::GrainSeeds],
                amount: 1,
                cost: None,
                first_person_only: false,
            }],
        ),
        // C091 耕作の英雄 (Plow Hero, PR #809): occupation, no cost, 0 points.
        // When the owner's first person of the round uses Farmland or
        // Cultivation, they may pay 1 food to plow 1 additional field.
        // Spec: data/bga-card-specs/C091.json (BGA wiki p=2998).
        card(
            "C091",
            occupation,
            vec![],
            vec![CardEffect::AfterWorkerSpaceOptionalPlow {
                spaces: vec![Space::Farmland, Space::Cultivation],
                amount: 1,
                cost: Some((Good::Food, 1)),
                first_person_only: true,
            }],
        ),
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
        card(
            "C158",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
                CardEffect::BeforeWorkerGainIfAccumulatedWood { minimum: 8, food: 1 },
            ],
        ),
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
        // C160 Outrider: grain is usable in the action that grants it.
        card(
            "C160",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
                CardEffect::BeforeWorkerGainIfMostRecentRoundCard { good: Good::Grain, amount: 1 },
            ],
        ),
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
        // C164 黒羊飼い (German Heath Keeper): 4+ players. Each time any
        // player (owner included) uses the Pig Market, the owner gains 1
        // sheep. Spec: data/bga-card-specs/C164.json.
        card(
            "C164",
            occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterAnyWorkerPigMarketGainAnimal {
                    animal: Animal::Sheep,
                    amount: 1,
                },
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
        // C024 小麦畑のベッド (Bed in the Grain Field): minor improvement,
        // cost 0, 0 printed points, prerequisite 1 grain field. The spec
        // predicate `grain_field_count` n=1 (data/bga-card-specs/C024.json)
        // maps to `MinimumCropFields` like the sibling A026/E061
        // grain-field prerequisites. On play, arm the one-shot
        // next-harvest growth; at the start of the next harvest the flag
        // is consumed regardless of room and the family grows only when
        // the house has space for a newborn (see
        // `Game::apply_c024_next_harvest_growth` in harvest.rs).
        card(
            "C024",
            minor,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 1,
                    },
                },
                CardEffect::NextHarvestFamilyGrowthWithRoom,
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
        // C070 レタス畑 (Lettuce Patch): no cost, prerequisite 3 occupations,
        // 1 printed point. The played card itself IS one field
        // (spec `data/bga-card-specs/C070.json` `card_as_field`: counts/plants
        // as 1, vegetable-only, sown & harvested like vegetable — 2 placed),
        // and each vegetable harvested from this card may immediately be
        // turned into 4 food, one vegetable at a time at the owner's choice
        // (`harvested_this_card_at_least` n=1). The field registration is
        // wired in `card_zones::play_from_hand_in_round` and the optional
        // conversion is wired plan-driven (`FeedingPlan::c070_cook`) in
        // `harvest::Game::harvest_fields_for_plans`, because the shared
        // `card_field` infrastructure has no `CardEffect` vocabulary yet; the
        // hooks key on this card id, exactly like the E072/D126 inline
        // harvest hooks.
        CardDefinition {
            use_limit: None,
            id: "C070".to_owned(),
            kind: minor,
            cost: vec![],
            points: 1,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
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
        // C094 厩掃除人 (Stable Cleaner): occupation, no cost, no prerequisite,
        // 0 printed points. Anytime free action (V10): Build Stables without
        // placing a person, 1 wood + 1 food per stable, up to 4 stables per
        // use, on any legal stable site. The printed anytime timing across
        // other players' turns and harvest phases remains unresolved
        // (Issue #2677); only the owner's turn without a pending decision is
        // open, before or after work. Spec: data/bga-card-specs/C094.json.
        card(
            "C094",
            occupation,
            vec![],
            vec![CardEffect::Anytime(crate::cards::AnytimeSpec {
                allowed_windows: vec![
                    crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                    crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: crate::cards::AnytimeFrequency::Unlimited,
                commit_boundary: crate::cards::CommitBoundary::HardCommitImmediate,
                triggers_downstream: true,
                action: crate::cards::AnytimeActionKind::BuildStablesWithoutPerson {
                    cost_per_stable: vec![(Good::Wood, 1), (Good::Food, 1)],
                    max_stables_per_use: 4,
                },
            })],
        ),
        // C105 かご運び (Basket Carrier): occupation, no cost, no prerequisite,
        // 0 printed points (ledger and data/bga-card-specs/C105.json).
        // Once per harvest, the owner may pay 2 food at harvest start to buy
        // 1 wood, 1 reed, and 1 grain. Executed plan-driven by the engine's
        // harvest step via `FeedingPlan::c105_basket_carrier_purchase` in
        // `src/harvest.rs` (before fields yield and before feeding), so the
        // generic phase scan stays dormant (`HarvestStartBasketCarrierPurchase`
        // is `continue` in the registry event index and `false` in
        // `harvest_condition_holds`).
        CardDefinition {
            use_limit: None,
            id: "C105".to_owned(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestStartBasketCarrierPurchase {
                food_cost: 2,
                receive_goods: vec![(Good::Wood, 1), (Good::Reed, 1), (Good::Grain, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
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
        // C112 脱穀者 (Thresher), ledger source p=2977.
        card(
            "C112",
            occupation,
            vec![],
            vec![CardEffect::Passive {
                rule: PassiveRule::ActionTiming(
                    crate::action_timing_ops::ActionTimingRule::c112_thresher(),
                ),
            }],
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
        // C005 改修 (Renovation): cost 1 food; on play gain 1 clay per clay room
        // + 1 clay per OWNED MAJOR improvement only (not minor improvements and not
        // C005 itself; C005 is a minor improvement that passes left), then pass the
        // card to the left neighbour's hand (spec post_play.destination =
        // left_neighbor_hand). Per docs/rule-decisions.md the confirmed rule is
        // "count only owned major improvements (大きい進歩)".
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
                    count_kind: CountKind::MajorImprovements,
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
        // bonus point for the 5th vegetable and 1 more for the 6th, counting
        // supply and planted vegetables like the ordinary vegetable category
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
        // C072 収穫祭計画 (Harvest Festival Planning): minor improvement
        // costing 1 food, prerequisite 2 occupations, 0 printed points. On
        // play, immediately run the field phase of a harvest for the
        // owner's farm only, then gain a "Major or Minor Improvement"
        // action. Executed by `dispatch_play`'s dedicated scan (the field
        // phase first, then the pausing grant with candidates computed
        // after the yields); spec data/bga-card-specs/C072.json; BGA wiki
        // agricola.cloudfree.jp ?p=3017 (cross-checked against the English
        // list).
        card(
            "C072",
            minor,
            vec![(Good::Food, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement,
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
        // agricola.cloudfree.jp ?p=2953). On play, the highest 3/6/9+
        // complete-unstarted-round tier grants 2/3/4 wood (`14 -
        // current_round`, non-cumulative single tier; 0-2 unstarted rounds
        // grant nothing) through the shared C135/E136 bureaucrat table with
        // zero free fence spaces — the same series interpretation already
        // decided for the identically worded D135/D136 (play-agricola:
        // "If there are still 3/6/9 complete rounds left to play, you
        // immediately get 2/3/4 wood"; docs/rule-decisions.md C136). At
        // final scoring, every player — holder or not — whose best single
        // fenced pasture has the highest livestock capacity gains 3 bonus
        // points (the capacity of ONE fenced pasture, stables included, never
        // the sum over pastures); that rule compares the whole player table
        // and is resolved by the all-seats `AllPlayerEndGameBonus` comparison.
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
                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                    good: Good::Wood,
                    thresholds: vec![(3, 2), (6, 3), (9, 4)],
                    fence_spaces: 0,
                },
                CardEffect::AllPlayerEndGameBonus {
                    rule: super::AllPlayerScoreBonusRule::MostPastureCapacity(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C133 兵士 (Soldier): occupation, free, 0 printed points, 3+ players
        // only (Consul Dirigens number range: eligibility "2" = no,
        // agricola.cloudfree.jp ?p=2956). At scoring, every `[1 stone + 1 wood]`
        // pair in the personal supply grants 1 bonus point; the pairing is
        // automatic (spec `optional: false`, `decision_owner: none`), so
        // `min(stone, wood)` pairs always score. The exclusivity sentence
        // (「このカードでボーナス点にした資材では追加の得点を得られない」) is
        // wired through the shared scoring pool: the paired resources stay in
        // the stock — E124's per-wood/per-stone penalty still applies to them
        // (BGA developer answer #101927, docs/rule-decisions.md E124 entry) —
        // while A136 監督官's all-building-resources tiers read the pool AFTER
        // the pairs (`cards::supply_after_soldier_pairs`), so the same stone or
        // wood never scores twice. The pure pair arithmetic lives in
        // `scoring_and_pair_ops::available_stone_wood_pairs`.
        CardDefinition {
            use_limit: None,
            id: "C133".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::StoneWoodPairExclusive,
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
        // C140 包装の達人 (Packaging Artist): 3-4p occupation, no cost, 0 points.
        // On play, immediately gain 1 grain and register a persistent
        // alternative-action rule letting the owner take a Bake Bread action
        // instead of a Minor Improvement action (optional; may decline).
        CardDefinition {
            use_limit: None,
            id: "C140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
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
        // C167 家畜買い取り人 (Cattle Buyer): occupation, no cost, 0 points. When another
        // player uses Fencing, the owner may buy exactly 1 animal (sheep/boar/cattle) from the
        // common stock for 1/2/2 food. Handler: `c167_buy_animal` in
        // `src/other_player_interrupt_t3_ops.rs` (vocabulary: buy_animal-on-other-player-space,
        // tracked as C167 in docs/bga-card-effect-vocabulary.md V04).
        CardDefinition {
            use_limit: None,
            id: "C167".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerInterruptCard {
                kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::C167CattleBuyer,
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
        CardDefinition {
            use_limit: None,
            id: "C036".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                    card_id: "C036".to_owned(),
                    spaces: vec![Space::ClayPit, Space::Hollow],
                    give_good: Good::Clay,
                    give_amount: 1,
                    place_on_space: true,
                    place_only_if_min_players: None,
                    is_extra_good: false,
                    gain_goods: vec![],
                    gain_animal: None,
                    gain_bonus_points: 1,
                    plow_fields: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C093".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
                card_id: "C093".to_owned(),
                pair: crate::accum_hetero_ops::SpacePair::ForestClayPit,
                give_good: Good::Food,
                give_amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C102".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                card_id: "C102".to_owned(),
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                give_good: Good::Wood,
                give_amount: 4,
                place_on_space: true,
                place_only_if_min_players: None,
                is_extra_good: false,
                gain_goods: vec![
                    (Good::Stone, 2),
                    (Good::Clay, 1),
                    (Good::Reed, 1),
                    (Good::Grain, 1),
                ],
                gain_animal: None,
                gain_bonus_points: 0,
                plow_fields: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C114".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                    card_id: "C114".to_owned(),
                    spaces: vec![Space::ClayPit, Space::Hollow],
                    give_good: Good::Food,
                    give_amount: 1,
                    place_on_space: true,
                    place_only_if_min_players: None,
                    is_extra_good: true,
                    gain_goods: vec![(Good::Grain, 2)],
                    gain_animal: None,
                    gain_bonus_points: 0,
                    plow_fields: 0,
                },
                CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                    card_id: "C114".to_owned(),
                    spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
                    give_good: Good::Clay,
                    give_amount: 2,
                    place_on_space: true,
                    place_only_if_min_players: None,
                    is_extra_good: true,
                    gain_goods: vec![(Good::Vegetable, 1)],
                    gain_animal: None,
                    gain_bonus_points: 0,
                    plow_fields: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "C130".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
                    card_id: "C130".to_owned(),
                    pair: crate::accum_hetero_ops::SpacePair::Custom(Space::Copse, Space::Hollow),
                    give_good: Good::Reed,
                    give_amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C156 装蹄師 (Hoof Caregiver) moved to src/cards/per_card/c156.rs
        // (Issue #3498); build.rs auto-collects it into
        // all_per_card_definitions(), which verified_band_c_cards() chains.

        // C127 愛人 (Lover): occupation, no cost, 0 points. On play, pay
        // `unstarted_rounds(round)` food to grow family without room.
        // Implemented in `on_play_immediate_batch_ops::apply_c127_lover`.
        CardDefinition {
            use_limit: None,
            id: "C127".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind:
                    crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::C127LoverFamilyGrowth,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // C081 資源拠点 (Material Hub): cost 1 wood + 1 clay, 0 points.
        // Prerequisites: stock with 1+ reed AND 1+ stone (spec
        // resource_at_least x2; the base ledger's ストックに葦1と石材1 is
        // all-of, cross-checked against the card page ?p=3008). On play, 2
        // markers of EACH building material (wood/clay/reed/stone) are placed
        // on this card as a multiset. Whenever ANY player (the owner
        // included) takes 5+ wood, 4+ clay, 3+ reed or 3+ stone in one worker
        // action, the owner takes 1 matching marker from this card (no gain
        // once that kind is exhausted; the card holds 2 of each).
        // Spec: data/bga-card-specs/C081.json; contract:
        // data/bga-card-tests/C081.json (C081-normal, C081-trigger-wood,
        // C081-threshold-not-met, C081-owner-take, C081-exhausted,
        // C081-prerequisite-not-met).
        card(
            "C081",
            minor,
            vec![(Good::Wood, 1), (Good::Clay, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::ResourceAtLeast {
                        good: Good::Reed,
                        number: 1,
                    },
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::ResourceAtLeast {
                        good: Good::Stone,
                        number: 1,
                    },
                },
                CardEffect::CardStackLoadMultiset {
                    tokens: vec![
                        CardStackToken::Good(Good::Wood),
                        CardStackToken::Good(Good::Wood),
                        CardStackToken::Good(Good::Clay),
                        CardStackToken::Good(Good::Clay),
                        CardStackToken::Good(Good::Reed),
                        CardStackToken::Good(Good::Reed),
                        CardStackToken::Good(Good::Stone),
                        CardStackToken::Good(Good::Stone),
                    ],
                },
                CardEffect::AfterAnyTakeGainFromCardStack {
                    thresholds: BTreeMap::from([
                        (Good::Wood, 5),
                        (Good::Clay, 4),
                        (Good::Reed, 3),
                        (Good::Stone, 3),
                    ]),
                },
            ],
        ),
    ]
    // Per-card definitions (src/cards/per_card/*.rs, collected by build.rs)
    // join the band-C output here: C069 区画整理 lives in its own file since
    // Issue #2777, and C016 畑の柵 since Issue #3329. Only band-C ids are
    // chained so per-card files of other bands keep their own pools (the
    // registry rejects a duplicated external id across the independent
    // card arrays).
    .into_iter()
    .chain(
        crate::cards::all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id.starts_with('C')),
    )
    .collect()
}

#[cfg(test)]
#[path = "band_c_tests.rs"]
mod band_c_tests;

#[cfg(test)]
mod c112_real_game {
    use super::*;
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, RoundCard, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn thresher_buys_grain_for_a_mixed_sow_but_not_for_tree_farm_wood() {
        let cards = crate::cards::card_set_for_game(2, true);
        let mut hands = vec![vec!["C112".to_owned(), "D075".to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !matches!(card.id.as_str(), "C112" | "D075"));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let kept = usize::from(seat == 0);
                hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.public.revealed.contains(&RoundCard::GrainUtilization)
                    || game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|card| *card == RoundCard::GrainUtilization))
                .then_some(game)
            })
            .expect("Grain Utilization revealed by R3");

        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C112".into(),
            },
        );
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(
            &mut game,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "D075".into(),
            },
        );
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
        work(&mut game, 1, Space::Fishing, Detail::None);

        assert_eq!(game.public.round, 3);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0);
        assert!(owner.supply.food > 0 && owner.supply.wood > 0);
        let (food, wood) = (owner.supply.food, owner.supply.wood);
        let cell = crate::engine::wood_sow_cells(owner).next().unwrap();
        for with_grain in [false, true] {
            let mut branch = game.clone();
            let mut plantings = vec![Plant::wood(cell).unwrap()];
            if with_grain {
                plantings.push(Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                });
            }
            work(
                &mut branch,
                0,
                Space::GrainUtilization,
                Detail::SowDetailed {
                    plantings,
                    baking: vec![],
                },
            );
            let owner = &branch.public.players[0];
            assert_eq!(owner.supply.food, food - u32::from(with_grain));
            assert_eq!(owner.supply.wood, wood - 1);
            assert_eq!(owner.supply.grain, 0);
            assert_eq!(owner.total_card_field_goods(), 3);
            assert_eq!(
                owner.farm[2].tile,
                Tile::Field {
                    crop: with_grain.then_some(Crop::Grain),
                    remaining: if with_grain { 3 } else { 0 },
                }
            );
            let replay = Game::replay_with_setup_and_start_player(
                branch.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn thresher_headless_adds_only_the_one_missing_grain_to_a_real_two_seed_action() {
        let cards = crate::cards::card_set_for_game(2, true);
        let mut hands = vec![vec!["C112".to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C112");
            for (seat, hand) in hands.iter_mut().enumerate() {
                let kept = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                let revealed = game.public.revealed.contains(&RoundCard::GrainUtilization)
                    || game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(2)
                        .any(|card| *card == RoundCard::GrainUtilization);
                revealed.then_some(game)
            })
            .expect("Grain Utilization revealed by R3");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C112".into(),
            },
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 3 });
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.grain, 1);
        let before = game.public.players[0].supply.food;
        assert!(before > 0);
        for required in [1, 2] {
            let mut branch = game.clone();
            let plantings = (2..2 + required)
                .map(|cell| Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                })
                .collect();
            work(
                &mut branch,
                0,
                Space::GrainUtilization,
                Detail::SowDetailed {
                    plantings,
                    baking: vec![],
                },
            );
            let player = &branch.public.players[0];
            assert_eq!(player.supply.grain, 0);
            assert_eq!(player.supply.food, before - u32::from(required == 2));
            for cell in player.farm.iter().skip(2).take(required) {
                assert_eq!(
                    cell.tile,
                    Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 3
                    }
                );
            }
            let replay = Game::replay_with_setup_and_start_player(
                branch.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &branch.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, branch.public);
        }
    }

    #[test]
    fn thresher_resolves_before_worker_and_sows_the_seed_it_buys() {
        let cards = crate::cards::card_set_for_game(2, true);
        assert!(cards.definition("C112").is_some());
        let featured = ["C112", "B021"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let kept = usize::from(seat == 0);
                hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
            }
        }
        let mut game = (1..=128)
            .find_map(|seed| {
                let game = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: false,
                    },
                    cards.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                (game.public.revealed.contains(&RoundCard::GrainUtilization)
                    || game.hidden_round_deck.last() == Some(&RoundCard::GrainUtilization))
                .then_some(game)
            })
            .expect("Grain Utilization revealed by R2");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C112".into(),
            },
        );
        work(&mut game, 1, Space::Forest, Detail::None);
        let food = game.public.players[0].supply.food;
        let mut plow = game.clone();
        let space = Space::Farmland;
        let detail = Detail::Plow { cell: 2 };
        assert!(matches!(
            plow.apply_with_decisions(Action { space, detail }).unwrap(),
            Transition::Paused(ref decision) if matches!(&decision.kind,
                PendingKind::BeforeWorkerExchange { source_card, .. } if source_card == "C112")
        ));
        for take in [true, false] {
            let mut branch = plow.clone();
            branch
                .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take })
                .unwrap();
            assert_eq!(branch.public.players[0].supply.food, food - u32::from(take));
            assert_eq!(branch.public.players[0].supply.grain, u32::from(take));
            assert!(matches!(
                branch.public.players[0].farm[2].tile,
                Tile::Field { crop: None, .. }
            ));
        }
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));

        // The newly live B021 must see the real paid receipt exactly once,
        // not the intended purchase or the plow which follows it.
        let mut with_hayloft = game.clone();
        work(&mut with_hayloft, 0, Space::Forest, Detail::None);
        work(&mut with_hayloft, 1, Space::Fishing, Detail::None);
        work(
            &mut with_hayloft,
            0,
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B021".into(),
            },
        );
        work(&mut with_hayloft, 1, Space::ClayPit, Detail::None);
        assert_eq!(with_hayloft.public.round, 3);
        for take in [true, false] {
            let mut trial = with_hayloft.clone();
            let food = trial.public.players[0].supply.food;
            assert_eq!(trial.public.card_accumulations[&0]["B021"][&Good::Food], 4);
            let action = Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 3 },
            };
            assert!(matches!(
                trial.apply_with_decisions(action).unwrap(),
                Transition::Paused(_)
            ));
            trial
                .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take })
                .unwrap();
            assert_eq!(trial.public.players[0].supply.food, food);
            assert_eq!(trial.public.players[0].supply.grain, u32::from(take));
            assert_eq!(
                trial.public.card_accumulations[&0]["B021"][&Good::Food],
                4 - u32::from(take)
            );
            let replay = Game::replay_with_setup_and_start_player(
                trial.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &trial.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, trial.public);
        }

        let action = Action {
            space: Space::GrainUtilization,
            detail: Detail::SowDetailed {
                plantings: vec![Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                }],
                baking: vec![],
            },
        };
        {
            use crate::policy::{CardChoiceDetails, DetailPolicy};

            let proposal = CardChoiceDetails
                .produce(&game.observation(0).unwrap(), Space::GrainUtilization)
                .expect("normal CPU can request the seed supplied by C112");
            assert_eq!(proposal, action);
            let mut cpu = game.clone();
            let food = cpu.public.players[0].supply.food;
            cpu.apply(proposal).unwrap();
            assert_eq!(cpu.public.players[0].supply.food, food - 1);
            assert_eq!(cpu.public.players[0].supply.grain, 0);
            assert!(matches!(
                cpu.public.players[0].farm[2].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 3
                }
            ));
        }
        assert!(matches!(
            game.apply_with_decisions(action).unwrap(),
            Transition::Paused(_)
        ));
        let pending = game.save_json().unwrap();
        let mut game = Game::load_json(&pending).unwrap();
        let mut rejected = game.clone();
        assert!(rejected
            .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
            .is_err());
        assert_eq!(rejected.save_json().unwrap(), pending);
        let food = game.public.players[0].supply.food;
        game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
            .unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food - 1);
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            cards,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
    }
}
