//! D-deck band card definitions.
use super::{
    CardCounterTake, CardCounterWhen, CardDefinition, CardEffect, CardKind, CardRequirement,
    CountKind, ExchangeResource, FeedingExchangeOption, HarvestFieldRule, PostPlayDestination,
    RoundEndCondition, RoundSpacePlacementTrigger, RoundSpaceSchedule, ScoreBonusRule,
};
use crate::model::{Animal, Good, RoundSpaceItem, Space};

/// D-deck band 070-120 cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki;
/// D100 p=2821, D105 p=2816, D109 p=2812). Kept out of the A/B two-player
/// preset, same as [`verified_band_c_cards`].
/// D037 彫像 (Sculpture): playable only while more COMPLETE rounds are left
/// to play than the owner has unused farmyard spaces (`14 - round > unused`,
/// 2016 glossary: the current round is not "complete" — hence unplayable in
/// the final round). 1 stone, 2 printed points, no effect.
pub fn d037_sculpture() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D037".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Stone, 1)],
        points: 2,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::UnplayedRoundsExceedUnusedFarmyardSpaces,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// D050 対外援助 (Foreign Aid): playable only through round 11 (printed
/// condition 「ラウンド11以前に出します」); on play gain 6 food; until game
/// end the owner may not use the action spaces of rounds 12-14
/// (`PassiveRule::ForbidRoundSpaces`, enforced by the space legality gates).
/// The card image carries no travel arrow, so it stays in front.
pub fn d050_foreign_aid() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D050".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundAtMost(11),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 6,
            },
            CardEffect::Passive {
                rule: crate::cards::PassiveRule::ForbidRoundSpaces {
                    rounds: [12, 13, 14],
                },
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

pub fn verified_band_d_cards() -> Vec<CardDefinition> {
    let alternating_deliveries = |good, animal| CardEffect::PlaceOnRoundSpaces {
        trigger: RoundSpacePlacementTrigger::OnPlay,
        schedule: RoundSpaceSchedule::Sequence(
            [
                RoundSpaceItem::Good { good, amount: 1 },
                RoundSpaceItem::Animal { animal, amount: 1 },
            ]
            .into_iter()
            .cycle()
            // Even a card played in round 1 has at most 13 future spaces.
            .take(13)
            .collect(),
        ),
        once_per_game: false,
    };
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
        // ===== Issue #595: card-on-counter cards =====
        // D020 折り返し鋤 (Turnwrest Plow): 2 field tiles on the card; each
        // Farmland or Cultivation use plows up to 2 of them.
        CardDefinition {
            use_limit: None,
            id: "D020".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::PlaceFieldTilesOnCard { amount: 2 },
                CardEffect::PlowFieldTilesFromCard {
                    when: CardCounterWhen::WorkerSpaces(vec![Space::Farmland, Space::Cultivation]),
                    max: 2,
                    game_limit: None,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D118 唐変木 (Bonehead): 6 wood parked on the card at play; each
        // later card played from hand (including this one) takes 1 wood.
        CardDefinition {
            use_limit: None,
            id: "D118".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::PlaceGoodsOnCard {
                    good: Good::Wood,
                    amount: 6,
                    from_supply: true,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::AfterCardPlayedAny,
                    good: Good::Wood,
                    take: CardCounterTake::Amount(1),
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // D158 マメな会計士 (Bean Counter): each action-space use in rounds
        // 1-8 stacks 1 food; whenever the card holds 3, all 3 move to stock.
        CardDefinition {
            use_limit: None,
            id: "D158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AddGoodsToCard {
                    when: CardCounterWhen::WorkerPlacedRounds { from: 1, to: 8 },
                    good: Good::Food,
                    amount: 1,
                    from_supply: true,
                    point_per_unit_capped_by_rooms: false,
                },
                CardEffect::TakeGoodsFromCard {
                    when: CardCounterWhen::WorkerPlacedRounds { from: 1, to: 8 },
                    good: Good::Food,
                    take: CardCounterTake::Amount(3),
                    to_owner: true,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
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
        // each use of an action space with the sow action (grain seeds,
        // vegetable seeds, cultivation) grants 2 food.
        card(
            "D109",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                gain(Space::GrainSeeds, Good::Food, 2),
                gain(Space::VegetableSeeds, Good::Food, 2),
                gain(Space::Cultivation, Good::Food, 2),
            ],
        ),
        // D005 畑の粘土 (Clay from Fields): cost 1 food; on play gain 1 clay per sown field.
        card(
            "D005",
            CardKind::MinorImprovement,
            vec![(Good::Food, 1)],
            vec![CardEffect::OnPlayGainPerCount {
                count_kind: CountKind::SownFields,
                good: Good::Clay,
                amount: 1,
            }],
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
        // D070 わら肥料 (Straw Manure): minor improvement, no cost, printed
        // prerequisite 「畑2」 (at least 2 field tiles, spec predicate
        // `field_count` n=2 — a minimum via CardRequirement::MinimumFields,
        // not C017's 「ちょうど」 ExactFieldCount), printed
        // points 0. During each harvest's field phase, before crops are
        // taken, the owner may pay 1 grain to place 1 vegetable on each of
        // up to 2 fields standing a vegetable crop (「収穫の畑フェイズが始まる
        // 前に、任意でストックの小麦1を支払い、野菜のある畑を最大2つまで選ん
        // で、それぞれの畑に野菜1つずつ置く」). Implemented via the
        // 畑上農作物の直接操作・収穫ルール変更 mechanism: the decision travels
        // in FeedingPlan::d070_manure_fields and runs before the field-phase
        // yields (see harvest.rs). The card carries no automatic CardEffect
        // for the manure — only the printed prerequisite and the zone move:
        // after use it passes to the left neighbour's hand via
        // CardEffect::PostPlayPassLeft (same convention as D006/D007).
        card(
            "D070",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // D030 職人地区 (Artisan District): cost 1 stone, prerequisites 3
        // occupations, printed points 1; at scoring, 2/5/8 bonus points when
        // the bottom row of the supply board holds 3/4/5+ major improvements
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
        // left neighbour's hand via CardEffect::PostPlayPassLeft. The
        // `post_play` field remains PlayedArea so dispatch_play's separate
        // field-driven move cannot run before the canonical engine helper.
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
        // D006 珪化木 (Petrified Wood): cost 0, printed points 0, prerequisite
        // 2 occupations (printed card / ledger). On play, immediately exchange
        // up to 3 wood for 1 stone each, then pass to the left neighbour's hand
        // via CardEffect::PostPlayPassLeft (same post_play convention as D007).
        card(
            "D006",
            CardKind::MinorImprovement,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayExchange {
                    give: vec![ExchangeResource::Good(Good::Wood)],
                    receive: vec![ExchangeResource::Good(Good::Stone)],
                    give_is_cost: false,
                    optional: true,
                    cap: Some(3),
                },
                CardEffect::PostPlayPassLeft,
            ],
        ),
        // D038 搾乳台 (Milking Stool): cost 1 wood, printed points 0,
        // prerequisite 2 occupations (printed card / ledger). During each
        // harvest's field phase, gain 1/2/3 food if you own at least 1/3/5
        // cattle. At end-game scoring, gain 1 bonus point per 2 cattle.
        card(
            "D038",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::AnimalCountThresholds {
                        animal: Animal::Cattle,
                        thresholds: [1, 3, 5],
                        amounts: [1, 2, 3],
                    },
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::AnimalPerDivisor {
                        animal: Animal::Cattle,
                        divisor: 2,
                    },
                },
            ],
        ),
        // D131 職人技術奨励者 (Craftsmanship Promoter): occupation, no cost,
        // 0 points. On play gain 1 stone. Ongoing: major improvements on the
        // BOTTOM row of the supply board (ClayOven/StoneOven/Joinery/Pottery/
        // Basketry, `Improvement::is_bottom_row`) can be built with the
        // "Minor Improvement" (MeetingPlace) action via
        // `PassiveRule::AllowMajorViaMinorBottomRow`; cost and market rules
        // are unchanged (ledger card_text + BGA ?p=2790).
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
                    rule: crate::cards::PassiveRule::AllowMajorViaMinorBottomRow,
                },
            ],
        ),
        d037_sculpture(),
        d050_foreign_aid(),
        // D040 汚水溜め (Cesspit).
        CardDefinition {
            id: "D040".into(),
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
                alternating_deliveries(Good::Clay, Animal::Boar),
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        // D041 馬力船 (Horse-Drawn Boat).
        CardDefinition {
            id: "D041".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                alternating_deliveries(Good::Food, Animal::Sheep),
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "D047".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCardsInPlay(10),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::AllRemaining {
                        item: RoundSpaceItem::Good {
                            good: Good::Food,
                            amount: 2,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "D057".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Vegetable, 2)],
            points: 3,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: RoundSpacePlacementTrigger::OnPlay,
                schedule: RoundSpaceSchedule::AllRemaining {
                    item: RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                },
                once_per_game: false,
            }],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            id: "D078".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::PlaceOnRoundSpaces {
                    trigger: RoundSpacePlacementTrigger::OnPlay,
                    schedule: RoundSpaceSchedule::NextRounds {
                        count: 3,
                        item: RoundSpaceItem::Good {
                            good: Good::Reed,
                            amount: 1,
                        },
                    },
                    once_per_game: false,
                },
            ],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        },
        // D043 ウサギ小屋 (Hutch): minor improvement, cost 1 wood + 1 reed, 1 VP.
        // Place 0, 1, 2, and 3 food in this order on the next 4 round spaces.
        CardDefinition {
            id: "D043".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                schedule: crate::cards::RoundSpaceSchedule::Sequence(vec![
                    crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 0,
                    },
                    crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 2,
                    },
                    crate::model::RoundSpaceItem::Good {
                        good: Good::Food,
                        amount: 3,
                    },
                ]),
                once_per_game: false,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // D120 粘土配達人 (Clay Deliveryman): occupation, 0 VP.
        // Place 1 clay on each remaining round space from round 6 to round 14.
        CardDefinition {
            id: "D120".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PlaceOnRoundSpaces {
                trigger: crate::cards::RoundSpacePlacementTrigger::OnPlay,
                schedule: crate::cards::RoundSpaceSchedule::FixedRemaining {
                    rounds: vec![6, 7, 8, 9, 10, 11, 12, 13, 14],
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
        // D052 めん棒 (Rolling Pin): minor improvement, cost 1 wood, 0 VP.
        // At round end, gain 1 food if the owner has more clay than wood.
        CardDefinition {
            id: "D052".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::RoundEndGain {
                good: Good::Food,
                amount: 1,
                condition: RoundEndCondition::ClayGreaterThanWood,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

/// The four 4-player-only D-deck occupations (D160/D163/D166/D168) plus the
/// 3+-player D133/D155. They are kept out of [`verified_band_d_cards`] — the
/// same player-count-gated builder pattern as
/// [`crate::cards::verified_multiplayer_passive_cards`] — because a card whose
/// only effects are guarded by `MinimumPlayers(4)` projects to an empty effect
/// list at 2-3 players, which `CardSet::projected_for_players` rejects as a
/// dead card. These cards join the catalog only when the table is large
/// enough to use them.
pub fn verified_band_d_high_count_cards(players: usize) -> Vec<CardDefinition> {
    if players < 3 {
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
    vec![
        // D144 水辺の労働者 (Water Worker): no cost, 3+ players. Using 漁 /
        // 葦原 / 日雇い労働者, or the action space the round-4 card opened,
        // yields 1 reed (agricola.cloudfree.jp ?p=2772; the BGA list names the
        // three adjacent spaces plus 「4ラウンド目のアクションスペース」).
        card(
            "D144",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerGainAnySpace {
                    spaces: vec![Space::Fishing, Space::ReedBank, Space::DayLaborer],
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainIfSpaceRevealedInRound {
                    revealed_in_round: 4,
                    good: Good::Reed,
                    amount: 1,
                },
            ],
        ),
        // D160 助産師 (Midwife): no cost, 4 players only. Whenever another
        // player's FIRST worker of the round takes a family-growth action,
        // gain 1 grain (agricola.cloudfree.jp ?p=2761).
        card(
            "D160",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterOtherPlayerFirstPersonFamilyGrowthGain {
                    good: Good::Grain,
                    amount: 1,
                },
            ],
        ),
        // D163 旅する壁職人 (Journeyman Bricklayer): no cost, 4 players only.
        // On play gain 2 stone; whenever another player renovates to a stone
        // house or builds a stone room, gain 1 stone (agricola.cloudfree.jp
        // ?p=2758). The watch is one effect per affected action.
        card(
            "D163",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 2,
                },
                CardEffect::AfterOtherPlayerStoneConstructionGain {
                    good: Good::Stone,
                    amount: 1,
                },
            ],
        ),
        // D166 厩の乳搾り (Stable Milker): no cost, 4 players only. Each time
        // the owner builds at least 2 stables with one action, gain 1 cattle
        // (agricola.cloudfree.jp ?p=2755, BGA forum t=39894).
        card(
            "D166",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterStableBuildGainAnimal {
                    min_stables_built: 2,
                    animal: Animal::Cattle,
                },
            ],
        ),
        // D168 家畜の世話人 (Stockman): no cost, 4 players only. The 2nd, 3rd
        // and 4th stable the owner builds each yield 1 cattle / 1 wild boar /
        // 1 sheep, cumulative within one action but never retroactive
        // (agricola.playing.wiki/d/Stockman).
        card(
            "D168",
            CardKind::Occupation,
            vec![],
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterStableOrdinalGainAnimal {
                    stable_ordinal: 2,
                    animal: Animal::Cattle,
                },
                CardEffect::AfterStableOrdinalGainAnimal {
                    stable_ordinal: 3,
                    animal: Animal::Boar,
                },
                CardEffect::AfterStableOrdinalGainAnimal {
                    stable_ordinal: 4,
                    animal: Animal::Sheep,
                },
            ],
        ),
        // D155 黒檀細工職人 (Ebonist): no cost, 4 players only. Each harvest,
        // optionally turn exactly 1 wood into 1 food + 1 grain
        // (agricola.cloudfree.jp ?p=2766). The feeding phase runs plan-driven:
        // `FeedingPlan::d155_wood` selects the exchange in `harvest::feed`.
        card(
            "D155",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            }],
        ),
        // D133 ビール露店経営者 (Beer Tent Operator): no cost, 3+ players.
        // During each harvest's feeding phase the owner may turn 1 wood +
        // 1 grain into 1 bonus point and 2 food (agricola.cloudfree.jp
        // ?p=2788). Selected through `FeedingPlan::d133_brew`.
        card(
            "D133",
            CardKind::Occupation,
            vec![],
            vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            }],
        ),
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
        play(&set, &mut hand, &mut p, "D109", CardKind::Occupation, 0, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        for space in [
            Space::GrainSeeds,
            Space::VegetableSeeds,
            Space::Cultivation,
            Space::Farmland,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.food, 6, "three sow spaces -> 3 x 2 food");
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

    /// Bottom row = Joinery / Pottery / Basketry (same canonical set as
    /// `CountKind::MajorImprovementsBottomRow` / B007), each contributing one
    /// to the count; 3/4/5+ -> 2/5/8, 0-2 -> 0.
    #[test]
    fn d030_thresholds_two_five_eight_for_three_four_five_bottom_row_majors() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // 0 and 2 bottom-row majors -> no bonus (2 is the exact boundary).
        assert_eq!(end_game_bonus(&set, &p), 0);
        for imp in [Improvement::Joinery, Improvement::Pottery] {
            p.improvements.push(imp);
        }
        assert_eq!(end_game_bonus(&set, &p), 0);
        // 3 -> +2 (spec contract D030-three-majors).
        p.improvements.push(Improvement::Basketry);
        assert_eq!(end_game_bonus(&set, &p), 2);
        // 4 -> +5.
        p.improvements.push(Improvement::Joinery);
        assert_eq!(end_game_bonus(&set, &p), 5);
        // 5 -> +8.
        p.improvements.push(Improvement::Pottery);
        assert_eq!(end_game_bonus(&set, &p), 8);
        // 6 (above the top threshold) still caps at +8.
        p.improvements.push(Improvement::Basketry);
        assert_eq!(end_game_bonus(&set, &p), 8);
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
            Improvement::ClayOven,
            Improvement::StoneOven,
        ]);
        assert_eq!(end_game_bonus(&set, &p), 2);
        // Two bottom-row majors mixed with others stays below the threshold.
        let mut q = Player::new(0, 0);
        q.played_cards.push("D030".into());
        q.improvements.extend([
            Improvement::Joinery,
            Improvement::Basketry,
            Improvement::Fireplace2,
            Improvement::ClayOven,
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
        assert!(!can_play(&set, card, &p, 0, 0));
        // A third occupation (D109) opens the play.
        p.played_cards.push("D109".into());
        assert!(can_play(&set, card, &p, 0, 0));
        // Without the stone the cost alone blocks the play.
        p.supply.stone = 0;
        assert!(!can_play(&set, card, &p, 0, 0));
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
            0,
            0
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
            0,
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

    #[test]
    fn band_d_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "D100", "D105", "D109", "D032", "D034", "D065", "D030", "D007",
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
        let left = (owner + players - 1) % players;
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
        let left = (owner + players - 1) % players;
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
        let left = (owner + players - 1) % players;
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
        let left = (owner + players - 1) % players;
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
            "D007 must move to left neighbour (p+n-1)%n = {left} exactly once"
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
    fn d070_cost_points_prerequisite_and_mechanism_integration() {
        let set = set();
        let card = set.definition("D070").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "the printed cost is none");
        assert_eq!(card.points, 0);
        // The manure effect is plan-driven via FeedingPlan::d070_manure_fields
        // (see the harvest.rs mechanism tests); the only effects are the
        // printed prerequisite 「畑2」 (at least 2 field tiles) and the zone
        // move: the card passes to the left neighbour's hand after use.
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(2),
                },
                CardEffect::PostPlayPassLeft,
            ]
        );
        // The prerequisite is a MINIMUM: two fields admit the play, one does
        // not, and a third field still does (not C017's 「ちょうど」).
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 0, 1), "no field yet");
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(!can_play(&set, card, &p, 0, 1), "one field is not enough");
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, card, &p, 0, 1), "two fields admit the play");
        p.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            can_play(&set, card, &p, 0, 1),
            "more than two fields still admit it"
        );
        // Absent from the two-player preset (D-deck cards beyond the base A/B pool).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("D070").is_none());
    }
}
