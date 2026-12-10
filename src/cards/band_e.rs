//! E-deck band card definitions.
use super::{
    CardCounterTake, CardCounterWhen, CardDefinition, CardEffect, CardKind, CardRequirement,
    HarvestFieldRule, PassiveRule, PostPlayDestination, RoundSpaceCountSource,
    RoundSpacePlacementTrigger, RoundSpaceSchedule, ScoreBonusRule,
};
use crate::model::{Animal, Crop, Good, RoundSpaceItem, Space};

/// E-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki;
/// E117 p=2636). Kept out of the A/B two-player preset, same as
/// [`verified_band_c_cards`] and [`verified_band_d_cards`].
/// E155 空想家 (Visionary): occupation. Played in round 4 or before, gain
/// 1 stone + 1 vegetable + 2 wild boar (`OnPlayGainIfRoundAtMost`); through
/// round 11 (inclusive) the owner cannot grow the family unless every other
/// player has already grown (`PassiveRule::ForbidFamilyGrowth`, enforced by
/// the family-growth legality gates).
pub fn e155_visionary() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E155".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainIfRoundAtMost {
                max_round: 4,
                goods: vec![(Good::Stone, 1), (Good::Vegetable, 1)],
                animals: vec![(Animal::Boar, 2)],
            },
            CardEffect::Passive {
                rule: crate::cards::PassiveRule::ForbidFamilyGrowth {
                    until_round: 11,
                    unless_all_others_grown: true,
                },
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

pub fn verified_band_e_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        // ===== Issue #595: card-on-counter cards =====
        // E027 貯金箱 (Piggy Bank): at each work phase end (engine timing:
        // next round start) 1 food may be parked on the card from the stock
        // (engine policy: parks while at least 1 food remains in stock);
        // discarding 6 builds 1 major improvement free (handler
        // postcondition, market order).
        CardDefinition {
            use_limit: None,
            id: "E027".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AddGoodsToCard {
                when: CardCounterWhen::RoundStart,
                good: Good::Food,
                amount: 1,
                from_supply: false,
                point_per_unit_capped_by_rooms: false,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E031 室内装飾品 (Upholstery): after each improvement played or
        // built, 1 reed may be parked on the card; each parked reed scores 1
        // bonus point up to the room count (engine policy: auto-park while
        // under the cap).
        CardDefinition {
            use_limit: None,
            id: "E031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::AfterMinorImprovementPlayed,
                    good: Good::Reed,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: true,
                },
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::AfterMajorImprovementBuilt,
                    good: Good::Reed,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E038 釣竿集め (Rod Collection): each Fishing use parks up to 2 of
        // the owner's wood on the card; at scoring each parked wood scores 1
        // point except the 1st, 4th, 7th and 10th.
        CardDefinition {
            use_limit: None,
            id: "E038".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::WorkerSpaces(vec![Space::Fishing]),
                    good: Good::Wood,
                    amount: 2,
                    from_supply: false,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::WoodOnCardExceptPositions {
                        excluded: [1, 4, 7, 10],
                    },
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E051 鯨油 (Whale Oil): each Fishing use stacks 1 food from the
        // supply; before each occupation play the owner gains all of it
        // (pre-payment hook).
        CardDefinition {
            use_limit: None,
            id: "E051".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::WorkerSpaces(vec![Space::Fishing]),
                    good: Good::Food,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::BeforeOccupationPlayed,
                    good: Good::Food,
                    take: CardCounterTake::All,
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E052 小部屋 (Cubbyhole): each room built by any player stacks 1
        // food from the supply; each feeding phase moves all of it to stock.
        CardDefinition {
            use_limit: None,
            id: "E052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1), (Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::RoomConstructionAny,
                    good: Good::Food,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::FeedingPhaseStart,
                    good: Good::Food,
                    take: CardCounterTake::All,
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E056 ローマ土器 (Roman Pot): 4 food parked on the card at play;
        // each round start, the last player of the round moves 1 food off.
        CardDefinition {
            use_limit: None,
            id: "E056".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1)],
            points: 1,
            effects: vec![
                CardEffect::PlaceGoodsOnCard {
                    good: Good::Food,
                    amount: 4,
                    from_supply: true,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::RoundStartIfLastPlayer,
                    good: Good::Food,
                    take: CardCounterTake::Amount(1),
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E074 トネリコの木 (Ash Trees): 5 fence counters parked on the card
        // at play; fence construction consumes them before wood (free).
        CardDefinition {
            use_limit: None,
            id: "E074".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::PlaceFencesOnCard { amount: 5 },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E110 歯医者 (Dentist): at each harvest start 1 wood moves from the
        // stock onto the card (engine policy: always when affordable); each
        // feeding phase yields 1 food per wood parked (wood stays).
        CardDefinition {
            use_limit: None,
            id: "E110".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::HarvestStart,
                    good: Good::Wood,
                    amount: 1,
                    from_supply: false,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::GainPerGoodsOnCard {
                    when: CardCounterWhen::FeedingPhaseStart,
                    good_on_card: Good::Wood,
                    gained: Good::Food,
                    amount_per: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // E162 起業家 (Entrepreneur): each round start, move 1 food from the
        // stock onto the card, else discard 1 from the card; doing either
        // grants 1 building material of a type the owner holds none of
        // (deterministic policy: first such material in wood/clay/reed/stone
        // order).
        CardDefinition {
            use_limit: None,
            id: "E162".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EntrepreneurRoundStartExchange],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E117".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::HasWheatField,
                good: Good::Wood,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E107 土地調査士 (Land Surveyor): at the field phase, 2/4/6/7 or
        // more plowed fields yield 1/2/3/4 food
        // (agricola.cloudfree.jp ?p=2646).
        CardDefinition {
            use_limit: None,
            id: "E107".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldGain {
                rule: HarvestFieldRule::FieldCountThresholds {
                    thresholds: [2, 4, 6, 7],
                    amounts: [1, 2, 3, 4],
                },
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E111 世捨て人 (Recluse): with no minor improvements played, 1 food
        // at each round start and 1 wood at the start of each harvest
        // (agricola.cloudfree.jp ?p=2642).
        CardDefinition {
            use_limit: None,
            id: "E111".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::StartRoundGainIfNoMinorPlayed {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFieldGainIfNoMinorPlayed {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E113 教母 (Godmother): 1 vegetable per family-growth action (the
        // engine's family-growth spaces: with room, without room, and the
        // modest 2p variant) (agricola.cloudfree.jp ?p=2640).
        CardDefinition {
            use_limit: None,
            id: "E113".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::FamilyGrowthWithRoom, Good::Vegetable, 1),
                gain(Space::FamilyGrowthNoRoom, Good::Vegetable, 1),
                gain(Space::ModestFamilyGrowth, Good::Vegetable, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E118 薪切り (Kindling Gatherer): 1 extra wood per food gain from an
        // action space; the BGA wiki lists 日雇い/漁/小劇場/資材市場 as the
        // trigger spaces (agricola.cloudfree.jp ?p=2635), same printed list
        // style as A155.
        CardDefinition {
            use_limit: None,
            id: "E118".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::DayLaborer, Good::Wood, 1),
                gain(Space::Fishing, Good::Wood, 1),
                gain(Space::TravelingPlayers, Good::Wood, 1),
                gain(Space::ResourceMarket, Good::Wood, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E061 揚げ床 (Raised Bed): minor improvement, cost 2 clay + 2 stone,
        // 1 printed point, prerequisite 2 grain fields. At the start of each
        // harvest, gain 4 food (no condition). BGA wiki E061.
        CardDefinition {
            use_limit: None,
            id: "E061".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2), (Good::Stone, 2)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 2,
                    },
                },
                CardEffect::HarvestStartGain {
                    good: Good::Food,
                    amount: 4,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E034 登記簿 (Land Register): cost 1 wood; at scoring, +2 points if
        // every farmyard space is used.
        CardDefinition {
            use_limit: None,
            id: "E034".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::FarmyardAllUsed,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E035 人間不信 (Misanthropy): cost 1 wood; at scoring, 2/3/5 points for
        // exactly 4/3/2 family members.
        CardDefinition {
            use_limit: None,
            id: "E035".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::ExactFamilyMembers,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E073 大鎌 (Great Scythe): minor improvement, cost 1 wood. At each
        // harvest's field phase, the owner may choose exactly one field and
        // harvest all goods planted there (the entire crop stack). Implemented
        // via the 畑上農作物の直接操作・収穫ルール変更 mechanism (FeedingPlan::e073_full_harvest_field).
        // The card grants no automatic effect; the owner must specify the target
        // field in their harvest plan. Requires the printed card.
        CardDefinition {
            use_limit: None,
            id: "E073".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E006 再集計 (Recount): cost 0; on play, for each of wood/clay/
        // reed/stone the owner already holds at least 4 of, gain 1 of that
        // good, then pass the card to the left neighbor's hand
        // (PostPlayPassLeft). The card does not remain in the owner's
        // played_cards. Spec eligibility 2/3/4 = unknown, so no
        // MinimumPlayers prerequisite is expressed here.
        CardDefinition {
            use_limit: None,
            id: "E006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainEachWithAtLeast {
                    goods: vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone],
                    threshold: 4,
                    amount: 1,
                },
                CardEffect::PostPlayPassLeft,
            ],
            // Destination is expressed by the `PostPlayPassLeft` effect (main's
            // engine-level `handle_post_play_destination`), not the
            // `post_play` field, so it stays at the default PlayedArea here.
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E032 身廊 (Nave): cost 2 stone + 1 reed; at scoring, 1 point per
        // farmyard column (of the 5) holding at least one room
        // (agricola.cloudfree.jp ?p=2721).
        CardDefinition {
            use_limit: None,
            id: "E032".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 2), (Good::Reed, 1)],
            points: 0,
            effects: vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::ColumnsWithRoom,
            }],
            // post_play is left at PlayedArea: this card prints no pass-left
            // effect (scoring-only card).
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E091 畑作り (Plow Builder): occupation, no cost, 0 points.
        // 大きい進歩の家具製作所を「小さい進歩」アクションでも建設できる。
        // 収穫の間に家具製作所(またはその改良進歩)を使うとき、食料1を支払って
        // 畑1を耕せる。 (agricola.cloudfree.jp ?p=2662)
        //
        // First half: `PassiveRule::JoineryViaMinor` — the same MeetingPlace
        // major-improvement purchase D026/E024 already implement, narrowed to
        // the Joinery major alone. Second half:
        // `CardEffect::HarvestFieldPayFoodToPlow` — executed plan-driven by
        // `harvest::FeedingPlan::e091_plow_buys` inside `Game::harvest`.
        CardDefinition {
            use_limit: None,
            id: "E091".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::JoineryViaMinor,
                },
                CardEffect::HarvestFieldPayFoodToPlow,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E019 牛突き棒 (Cattle Prod): cost 1 wood, prerequisite 3 occupations,
        // printed 1 point; after using Cattle Market may pay 2 food to plow 1
        // field (spec E019, bga_checked).
        CardDefinition {
            use_limit: None,
            id: "E019".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::AfterWorkerSpaceOptionalPlow {
                    spaces: vec![Space::CattleMarket],
                    amount: 1,
                    cost: Some((Good::Food, 2)),
                    requires_occupied_space: None,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E026 日時計 (Sundial): minor improvement, 1 wood; in rounds 7 and
        // 9, at the end of the work phase, the owner MAY perform a full sow
        // action (up to 2 plantings + baking) without a worker — harvest
        // rounds included, the gain lands BEFORE the feeding
        // (agricola.cloudfree.jp, spec E026.json / builder table).
        // No player-count prerequisite: the spec carries none and the
        // ledger eligibility is unknown (kept out of the two-player preset
        // like the rest of band E).
        CardDefinition {
            use_limit: None,
            id: "E026".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::WorkPhaseEndOfferSow {
                max_plantings: 2,
                allow_bake: true,
                round_min: None,
                round_max: None,
                allowed_rounds: Some(vec![7, 9]),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E087 改築名人 (Master Renovator): occupation, no cost; in rounds 7
        // and 9, at the end of the work phase, the owner MAY renovate
        // without a worker and pay exactly ONE chosen material unit less
        // (wood/clay/reed/stone; a stone house has no target and is never
        // offered) — a mechanism distinct from stone_cost_discount /
        // renovation_reed_discount / C013
        // (agricola.cloudfree.jp, spec E087.json).
        // No player-count prerequisite: the spec carries none and the
        // ledger eligibility is unknown (kept out of the two-player preset
        // like the rest of band E).
        CardDefinition {
            use_limit: None,
            id: "E087".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::WorkPhaseEndOfferRenovate {
                round_min: 0,
                round_max: 0,
                allowed_rounds: Some(vec![7, 9]),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E060 軍手 (Working Gloves): minor improvement, no cost, 0 points.
        // On play gain 1 food. Ongoing: when paying an occupation cost
        // (Lessons/ExtraLessons fee), up to 2 food may be substituted with
        // 1 building material — the engine offers it as
        // `Detail::PlayOccupationWithCostSubstitution`; only the fee is
        // substitutable, never the printed cost (ledger card_text +
        // BGA agricola.cloudfree.jp ?p=2693).
        CardDefinition {
            use_limit: None,
            id: "E060".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::OccupationCostFoodSubstitution { max_food: 2 },
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        e155_visionary(),
        // E018 種子図鑑 (Seed Almanac) — minor improvement (Req: 4 Occs, Cost: 1 reed, 0 VP):
        // Each time after you play a minor improvement after this one, you can
        // pay 1 food to plow 1 field.
        CardDefinition {
            use_limit: None,
            id: "E018".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(4),
                },
                CardEffect::SpendResource {
                    trigger: crate::cards::SpendTrigger::AfterMinorImprovementPlayed,
                    optional: true,
                    options: vec![crate::cards::SpendOption {
                        costs: vec![crate::cards::ResourceSpend {
                            good: Good::Food,
                            amount: 1,
                            destination: crate::cards::SpendDestination::Supply,
                        }],
                        reward: crate::cards::SpendReward::PlowField { amount: 1 },
                    }],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "E041".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCardsInPlay(5),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::RemainingEvenAlternating {
                        items: vec![
                            RoundSpaceItem::Good {
                                good: Good::Food,
                                amount: 1,
                            },
                            RoundSpaceItem::Good {
                                good: Good::Clay,
                                amount: 1,
                            },
                        ],
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "E043".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumStables(1),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::DynamicNextRounds {
                        count: RoundSpaceCountSource::StablesThresholdTable(vec![
                            (1, 2),
                            (2, 3),
                            (3, 4),
                            (4, 5),
                        ]),
                        item: RoundSpaceItem::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "E044".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(3),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::RemainingOdd {
                        item: RoundSpaceItem::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        // E045 折りたたみはしご (Fruit Ladder): minor improvement, cost 2 wood, 1 VP.
        // Place 1 food on each remaining even-numbered round space.
        CardDefinition {
            id: "E045".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                schedule: crate::cards::RoundSpaceSchedule::RemainingEven {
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
        CardDefinition {
            id: "E046".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(2),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::NextRounds {
                        count: 2,
                        item: RoundSpaceItem::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        // E050 野草 (Wild Greens): minor improvement, cost 0, 0 VP.
        // After sowing, gain 1 food for each distinct crop type sown (1 or 2).
        CardDefinition {
            id: "E050".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterSowGain {
                good: Good::Food,
                amount: 1,
                unconditional_only: false,
                condition: crate::cards::AfterSowCondition::PerDistinctCropType,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E071 牛糞 (Cow Patty): minor improvement, cost 0, 1 VP, req >= 1 cattle.
        // Each time you sow in a field orthogonally adjacent to a pasture, place
        // 1 additional good of the planted type on that field.
        CardDefinition {
            id: "E071".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Cattle,
                        number: 1,
                    },
                },
                CardEffect::AfterSowAdjacentPastureExtraGood {
                    unconditional_only: false,
                    extra_amount: 1,
                },
            ],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E079 土起こしシャベル (Field Spade): minor improvement, cost 1 wood, 0 VP.
        // Each time after you sow in at least 1 field, gain 1 stone.
        CardDefinition {
            id: "E079".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterSowGain {
                good: Good::Stone,
                amount: 1,
                unconditional_only: false,
                condition: crate::cards::AfterSowCondition::Always,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod verified_band_e_tests {
    use super::super::*;

    #[test]
    fn e117_wood_per_harvest_with_wheat_field() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E117".into());
        // 小麦畑がなければ得ない。
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 0);
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 2);
        // 野菜畑や空き畑では発動しない。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 2);
        // 複数の小麦畑でも1収穫につき1回（木2）。
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 4);
    }

    #[test]
    fn e117_has_no_cost_and_is_absent_from_the_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E117").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        for id in ["E107", "E111", "E113", "E117", "E118", "E034", "E035"] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn e107_food_by_field_count_thresholds() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E107".into());
        // 0〜1畑では得ない。
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0);
        // 2畑→1。
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        // 6畑→3（最高到達閾値の段階のみ）。
        for cell in p.farm.iter_mut().take(7).skip(3) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 4);
        // 7畑→4。
        p.farm[7].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 8);
    }

    #[test]
    fn e111_gains_only_while_no_minor_improvement_is_played() {
        let mut set = CardSet {
            definitions: verified_band_e_cards(),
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
        p.played_cards.push("E111".into());
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
        // 小進歩を出した後は両方とも得られない。
        p.played_cards.push("minor1".into());
        start_round_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 1);
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.wood, 1);
    }

    #[test]
    fn e113_vegetable_per_family_growth_space() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E113".into());
        for space in [
            Space::FamilyGrowthWithRoom,
            Space::FamilyGrowthNoRoom,
            Space::ModestFamilyGrowth,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.vegetable, 3);
        // 増員以外のスペースでは得ない。
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.vegetable, 3);
    }

    #[test]
    fn e118_wood_per_food_gaining_action_space() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E118".into());
        for space in [
            Space::DayLaborer,
            Space::Fishing,
            Space::TravelingPlayers,
            Space::ResourceMarket,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.wood, 4);
        // 資材系スペースでは得ない。
        after_worker(&set, &mut p, Space::Forest).unwrap();
        after_worker(&set, &mut p, Space::GrainSeeds).unwrap();
        assert_eq!(p.supply.wood, 4);
    }

    #[test]
    fn e034_two_points_only_when_every_farmyard_cell_is_used() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E034".into());
        // Default farm has two Room cells and 13 Empty cells -> not all used.
        assert_eq!(end_game_bonus(&set, &p), 0);
        // Fill most cells but leave one Empty -> still 0 (boundary: 14 of 15).
        for cell in p.farm.iter_mut().take(14) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        assert_eq!(end_game_bonus(&set, &p), 0);
        // All 15 cells used (two rooms + 13 fields) -> +2.
        p.farm[14].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        assert_eq!(end_game_bonus(&set, &p), 2);
        // Pasture tiles also count as used.
        let mut q = Player::new(0, 0);
        q.played_cards.push("E034".into());
        q.farm[0].tile = Tile::Room;
        q.farm[5].tile = Tile::Room;
        for cell in q.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Pasture { id: 0 };
        }
        for cell in q.farm.iter_mut().skip(6).take(9) {
            cell.tile = Tile::Pasture { id: 0 };
        }
        assert_eq!(end_game_bonus(&set, &q), 2);
    }

    #[test]
    fn e034_stable_on_empty_counts_as_used() {
        // P2: a stable-on-empty cell (Tile::Empty with stable == true) is
        // occupied by the stable and must count as used for E034.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E034".into());
        p.farm[0].tile = Tile::Room;
        p.farm[5].tile = Tile::Room;
        for cell in p.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        for cell in p.farm.iter_mut().skip(6).take(8) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        // Cell 14 is an Empty tile carrying a stable: stable-on-empty.
        p.farm[14].tile = Tile::Empty;
        p.farm[14].stable = true;
        assert_eq!(end_game_bonus(&set, &p), 2);

        // Same layout without the stable -> not all used -> 0.
        let mut q = p.clone();
        q.farm[14].stable = false;
        assert_eq!(end_game_bonus(&set, &q), 0);
    }

    #[test]
    fn e034_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E034").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E034").is_none());
    }

    #[test]
    fn e035_table_pays_two_three_five_for_exactly_four_three_two() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        // 2 family members -> +5.
        let mut p = Player::new(0, 0);
        p.played_cards.push("E035".into());
        assert_eq!(p.family, 2);
        assert_eq!(end_game_bonus(&set, &p), 5);
        // 3 family members -> +3.
        p.family = 3;
        assert_eq!(end_game_bonus(&set, &p), 3);
        // 4 family members -> +2.
        p.family = 4;
        assert_eq!(end_game_bonus(&set, &p), 2);
        // 5 family members -> 0 (printed card pays nothing at 5).
        p.family = 5;
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 1 family member is not a listed row -> 0.
        p.family = 1;
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn e035_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E035").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E035").is_none());
    }

    #[test]
    fn e032_normal_three_columns_with_room_scores_three() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Place rooms in 3 different columns (0, 1, 2).
        // Column c uses cells c, c+5, c+10.
        p.farm[0].tile = Tile::Room; // column 0
        p.farm[6].tile = Tile::Room; // column 1 (1 + 5)
        p.farm[12].tile = Tile::Room; // column 2 (2 + 10)
                                      // Other cells empty -> no more columns with rooms.
        assert_eq!(end_game_bonus(&set, &p), 3);
    }

    #[test]
    fn e032_multiple_rooms_same_column_scores_once() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Two rooms in column 0 (cells 0 and 5), one room in column 1 (cell 6).
        p.farm[0].tile = Tile::Room; // column 0
        p.farm[5].tile = Tile::Room; // column 0 (5 + 0)
        p.farm[6].tile = Tile::Room; // column 1
                                     // Column 0 has 2 rooms -> still scores 1. Column 1 scores 1. Total 2.
        assert_eq!(end_game_bonus(&set, &p), 2);
    }

    #[test]
    fn e032_zero_default_rooms_only_scores_one() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Default farm has rooms at cells 0 and 5 (both column 0).
        // No additional rooms added -> only column 0 has rooms.
        assert_eq!(end_game_bonus(&set, &p), 1);
    }

    #[test]
    fn e032_fields_pastures_stables_do_not_count_as_rooms() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Clear default rooms (cells 0 and 5 are in column 0).
        p.farm[0].tile = Tile::Empty;
        p.farm[5].tile = Tile::Empty;
        // Fill column 0 with a field, column 1 with a pasture, column 2 with a stable.
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        }; // column 0
        p.farm[6].tile = Tile::Pasture { id: 0 }; // column 1
        p.farm[12].stable = true; // column 2 (cell 12), stable on empty
        p.farm[12].tile = Tile::Empty;
        // None are Tile::Room -> bonus 0.
        assert_eq!(end_game_bonus(&set, &p), 0);
    }

    #[test]
    fn e032_all_five_columns_with_room_scores_five() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E032".into());
        // Place a room in each of the 5 columns (cells 0, 1, 2, 3, 4).
        for cell in p.farm.iter_mut().take(5) {
            cell.tile = Tile::Room;
        }
        assert_eq!(end_game_bonus(&set, &p), 5);
    }

    #[test]
    fn e032_cost_and_points_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E032").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Stone, 2), (Good::Reed, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E032").is_none());
    }

    #[test]
    fn e061_cost_points_prerequisite_and_unconditional_harvest_food() {
        use super::super::*;
        use crate::card_events::dispatch_harvest_field;
        use std::collections::{BTreeMap, BTreeSet};

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E061").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2), (Good::Stone, 2)]);
        assert_eq!(card.points, 1);

        // Prerequisite: at least 2 grain fields (BGA wiki: 小麦畑2).
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.supply.stone = 2;
        p.supply.food = 0;
        assert!(!can_play(&set, card, &p, 0, 0));
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(!can_play(&set, card, &p, 0, 0));
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, card, &p, 0, 0));

        // Harvest start: 4 food each harvest, with or without fields.
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("E061".into());
        let used_spaces = BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        for expected in [4, 8] {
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
            assert_eq!(players[0].supply.food, expected);
        }
    }

    // E026/E087 round-gate behavior tests (round 8 false, rounds 7/9 true)
    // live in `card_events.rs::e026_e087_round_gate_tests`, where the
    // `effect_condition_holds` gate path is directly reachable.

    #[test]
    fn e073_cost_points_and_mechanism_integration() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E073").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        // E073 has no automatic effects — the effect is plan-driven via
        // FeedingPlan::e073_full_harvest_field (see harvest.rs mechanism tests).
        assert!(card.effects.is_empty());
        // Absent from the two-player preset (E-deck cards beyond the base A/B pool).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E073").is_none());
    }
}
