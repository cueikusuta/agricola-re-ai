//! E-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, AllPlayerScoreBonusRule, CardDefinition,
    CardEffect, CardKind, CardRequirement, FeedingExchangeOption, HarvestFieldRule, PassiveRule,
    ScoreBonusRule,
};
use crate::model::{Animal, Crop, Good, House, Space};

/// E-deck cards whose printed effects are fully expressible with
/// the current typed effect vocabulary (BGA Agricola card wiki;
/// E117 p=2636). Kept out of the A/B two-player preset, same as
/// [`verified_band_c_cards`] and [`verified_band_d_cards`].
pub fn verified_band_e_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        CardDefinition {
            use_limit: None,
            id: "E165".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainAnimal {
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterImprovementGainAnimalIfMajor {
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E049".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            effects: vec![CardEffect::AfterAnyWoodRoomBuildGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E057 Cheese Fondue: once per actual bake, add 1 food for
        // each of the two listed species kept by the owner.
        CardDefinition {
            use_limit: None,
            id: "E057".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1)],
            points: 1,
            effects: vec![
                CardEffect::AfterBakeBreadGainIfAnimal {
                    animal: Animal::Sheep,
                    amount: 1,
                },
                CardEffect::AfterBakeBreadGainIfAnimal {
                    animal: Animal::Cattle,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E041 泥水 (Muddy Waters): minor improvement, no cost, prereq 5 cards
        // in front, 1 pt. Place 1 food and 1 clay alternately on remaining even
        // round spaces starting with food (at most 7 even rounds in a 14-round
        // game); gain at those round starts. Source: agricola.cloudfree.jp ?p=2712.
        CardDefinition {
            use_limit: None,
            id: "E041".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumCardsInFront(5),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::RemainingEven,
                    payloads: vec![
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Clay,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Clay,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Clay,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1,
                        },
                    ],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E042 水路 (Water Gully): minor improvement, cost 1 stone, prereq Well
        // major improvement, 0 pts. Place 1 cattle, 1 grain, 1 cattle on the
        // next 3 round spaces in that order; gain at those round starts.
        // Source: agricola.cloudfree.jp ?p=2711.
        CardDefinition {
            use_limit: None,
            id: "E042".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovement(crate::model::Improvement::Well),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    payloads: vec![
                        crate::model::RoundSpacePayload::Animal {
                            animal: crate::model::Animal::Cattle,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Good {
                            good: Good::Grain,
                            amount: 1,
                        },
                        crate::model::RoundSpacePayload::Animal {
                            animal: crate::model::Animal::Cattle,
                            amount: 1,
                        },
                    ],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E043 納屋の猫 (Barn Cats): minor improvement, no cost, prereq 1
        // stable, 1 pt. With 1/2/3/4 stables on farm, place 1 food on each of
        // the next 2/3/4/5 round spaces; gain at those round starts.
        // Source: agricola.cloudfree.jp ?p=2710.
        CardDefinition {
            use_limit: None,
            id: "E043".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumStables(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::ByStableCountThresholds {
                        thresholds: vec![(1, 2), (2, 3), (3, 4), (4, 5)],
                    },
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
        // E044 飼料ビート (Fodder Beets): minor improvement, no cost, prereq 3
        // field tiles, 1 pt. Place 1 food on each remaining odd round space;
        // gain at those round starts. Source: agricola.cloudfree.jp ?p=2709.
        CardDefinition {
            use_limit: None,
            id: "E044".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(3),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::RemainingOdd,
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
        // E045 折りたたみはしご (Fruit Ladder): minor improvement, cost 2 wood,
        // 1 pt, no prereq. Place 1 food on each remaining even round space;
        // gain at those round starts. Source: agricola.cloudfree.jp ?p=2708.
        CardDefinition {
            use_limit: None,
            id: "E045".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::RemainingEven,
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
        // E046 睡蓮の池 (Waterlily Pond): minor improvement, no cost, prereq
        // exactly 2 occupations, 1 pt. Place 1 food on each of the next 2 round
        // spaces; gain at those round starts. Source: agricola.cloudfree.jp ?p=2707.
        CardDefinition {
            use_limit: None,
            id: "E046".to_owned(),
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
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2]),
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
        // E048 町役場 (Town Hall): cost 2 wood + 2 clay, 2 points. During each
        // harvest feeding phase, if the owner lives in a clay house, gain 1 food;
        // if in a stone house, gain 2 food. Wood houses grant nothing (implicit 0).
        CardDefinition {
            use_limit: None,
            id: "E048".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2), (Good::Clay, 2)],
            points: 2,
            effects: vec![CardEffect::HarvestFeedingGainIfHouse {
                good: Good::Food,
                clay_amount: 1,
                stone_amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E104 スパイス商人 (Spice Trader): occupation, no cost, 0 pts. If
        // played in round 4 or earlier, place 3 vegetables on round 11 space;
        // gain them at the start of round 11. Played in round 5+, no placement.
        // Source: agricola.cloudfree.jp ?p=2649.
        CardDefinition {
            use_limit: None,
            id: "E104".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::AbsoluteIfPlayedBy {
                        max_play_round: 4,
                        rounds: vec![11],
                    },
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 3,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E029: no cost and no resolving effect beyond the two printed points.
        CardDefinition {
            use_limit: None,
            id: "E029".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 2,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::WorkerOnSpace(Space::DayLaborer),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E066 穀物小屋 (Barn Shed): cost 2 wood, prereq 3 occupations, 0 VP;
        // whenever another player (or self in solo) uses Forest, owner gains 1 grain.
        CardDefinition {
            use_limit: None,
            id: "E066".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::AfterOtherPlayerWorkerGain {
                    space: Space::Forest,
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E061: two grain fields are required only when playing the card.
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
        // E140 荷馬車の運転手 (Carter): "Next round, each time you use a
        // building resource accumulation space, you also get 1 food for each
        // building resource that you take from the space"
        // (agricola.cloudfree.jp ?p=2613; E-deck 2016, free occupation,
        // no prerequisite, 0 printed points). The trigger itself enforces the
        // one-round window from the play round recorded at play time.
        CardDefinition {
            use_limit: None,
            id: "E140".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                amount_per_resource: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E098 Prodigy: printed 1+; one point per already-owned improvement
        // if played as the owner's first occupation.
        CardDefinition {
            use_limit: None,
            id: "E098".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayFirstOccupationImprovementBonus],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E101 Blighter: printed 1+; unstarted stages score immediately,
        // and the owner cannot play another occupation for the rest of the game.
        CardDefinition {
            use_limit: None,
            id: "E101".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayUnstartedStageBonus,
                CardEffect::Passive {
                    rule: PassiveRule::ForbidOccupationPlay,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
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
        // E113 教母 (Godmother): 1 vegetable per own Family Growth action,
        // including a growth provided by another card.
        CardDefinition {
            use_limit: None,
            id: "E113".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterOwnFamilyGrowthGain {
                good: Good::Vegetable,
                amount: 1,
            }],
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
            // Destination is expressed by the legacy `PostPlayPassLeft` effect
            // rather than the `post_play` field; the shared post-play helper
            // treats both encodings identically and uses the canonical seat.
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
        // E050 野草 (Wild Greens): each time you sow, gain 1 food per distinct
        // crop type sown in that action. Minor improvement, 0 points.
        CardDefinition {
            use_limit: None,
            id: "E050".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount: 1 }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E071 牛糞 (Cow Patty): cost none, 1 printed point, prerequisite
        // 1 cattle. Each time you sow in a field orthogonally adjacent to a
        // pasture, you may place 1 additional crop of the planted type on
        // that field (ledger card_text; spec E071.json `after_sow` +
        // `field_adjacent_to_pasture`). Expressed with the dedicated
        // `AfterSowExtraCropOnPastureAdjacent` variant fired from the
        // after-sow dispatcher, which reads the payload's per-field
        // pasture adjacency. The printed "may" takes the extra token from
        // the general supply at no cost and with no downside, so the
        // pause-less after-sow dispatcher applies it directly.
        CardDefinition {
            use_limit: None,
            id: "E071".to_owned(),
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
                CardEffect::AfterSowExtraCropOnPastureAdjacent { amount: 1 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E079 土起こしシャベル (Field Spade): cost 1 wood, 0 printed
        // points, no prerequisite. Each time you sow in at least 1 field,
        // gain 1 stone (ledger card_text; spec E079.json `after_sow` +
        // `sown_at_least_one_field`). Expressed with the dedicated
        // `AfterSowGainIfSownAtLeast` variant fired from the after-sow
        // dispatcher; it does not require an unconditional sow.
        CardDefinition {
            use_limit: None,
            id: "E079".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterSowGainIfSownAtLeast {
                good: Good::Stone,
                amount: 1,
                min_fields: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E055 石の堰 (Stone Weir): cost 1 stone, 1 bonus point, prerequisites
        // 2 occupations. Each time the owner uses the Fishing accumulation
        // space with 0/1/2/3 food standing on it, gain an additional 4/3/2/1
        // food from the general supply (BGA wiki E055 p=2698 and the English
        // list). The pre-placement count is the amount standing, because the
        // Fishing space pays out what it holds.
        CardDefinition {
            use_limit: None,
            id: "E055".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerAccumulationCountGain {
                    matcher: AccumulationMatcher::Space(Space::Fishing),
                    mode: AccumulationCountMode::Exact,
                    tiers: vec![
                        (0, vec![(Good::Food, 4)]),
                        (1, vec![(Good::Food, 3)]),
                        (2, vec![(Good::Food, 2)]),
                        (3, vec![(Good::Food, 1)]),
                    ],
                    bonus_same_good: 0,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E059 刃付き櫛 (Comb and Cutter): cost 1 wood, 0 points. Each time the
        // owner uses the Day Laborer action space, gain 1 food per sheep
        // standing on the Sheep Market accumulation space, up to 4 (BGA wiki
        // E059 p=2694 and the English list). The sheep ledger is read from the
        // animal-market accumulations the dispatcher threads.
        CardDefinition {
            use_limit: None,
            id: "E059".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainPerMarketAnimal {
                space: Space::DayLaborer,
                market: Space::SheepMarket,
                good: Good::Food,
                amount: 1,
                cap: 4,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E067 穀物袋 (Grain Bag): cost 1 reed, 1 bonus point. Each time the
        // owner uses the Grain Seeds action space, gain 1 grain per baking
        // improvement the owner has (BGA wiki E067 p=2686 and the English list:
        // fireplace / cooking hearth / clay oven / stone oven).
        CardDefinition {
            use_limit: None,
            id: "E067".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerGainPerBakingImprovement {
                space: Space::GrainSeeds,
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E116 もみの木切り (Fir Cutter): no cost, 0 points. On play gain 1 food
        // immediately; each time the owner uses an animal accumulation space
        // with their 1st/2nd/3rd/4th/5th person, gain 1/1/2/2/3 wood (BGA wiki
        // E116 p=2637 and the English list). The on-play gain is the plain
        // OnPlayGain; the wood rows read the worker ordinal and the animal
        // markets, which pay no good accumulation so no pre-count applies.
        CardDefinition {
            use_limit: None,
            id: "E116".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerOrdinalAccumulationGain {
                    matcher: AccumulationMatcher::Livestock,
                    tiers: vec![
                        (None, vec![(Good::Wood, 1)]),
                        (None, vec![(Good::Wood, 1)]),
                        (None, vec![(Good::Wood, 2)]),
                        (None, vec![(Good::Wood, 2)]),
                        (None, vec![(Good::Wood, 3)]),
                    ],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E100 博物館の館長 (Museum Caretaker): at the start of each work phase,
        // if your supply holds at least 1 each of wood, clay, reed, stone,
        // grain and vegetable, gain 1 bonus point (agricola.cloudfree.jp
        // ?p=2653 and English list).
        CardDefinition {
            use_limit: None,
            id: "E100".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::WorkPhaseStartGainPointsIfResources {
                required_goods: vec![
                    (Good::Wood, 1),
                    (Good::Clay, 1),
                    (Good::Reed, 1),
                    (Good::Stone, 1),
                    (Good::Grain, 1),
                    (Good::Vegetable, 1),
                ],
                points: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E099 無関心な親 (Uncaring Parents): occupation, no cost, 0 printed
        // points. At the end of each harvest, if you live in a stone house,
        // gain 1 bonus point (agricola.cloudfree.jp ?p=2654 and the English
        // card list; every harvest, permanent). Same harvest-tail trigger
        // site (EventKind::AfterHarvestComplete) as A145 綱作り / C066
        // 永遠のライ麦畑.
        CardDefinition {
            use_limit: None,
            id: "E099".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterHarvestGainPointsIfHouse {
                house: House::Stone,
                points: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E135 ピクルス作り (Pickler): occupation, no cost, 0 printed points.
        // On play: use the highest eligible complete-unstarted-round tier
        // (1/3/6/9+ rounds -> 1/2/3/4 wood; not cumulative). The shared
        // `OnPlayGainIfRemainingRounds` variant matches the remaining-round
        // count including the current round (`15 - round`) exactly. Since the
        // current round is already started, each printed threshold expands to
        // the exact rows below (1-2 complete rounds -> rows 2-3; 3-5 -> 4-6;
        // 6-8 -> 7-9; 9-13 -> 10-14; 0 -> row 1, which grants nothing).
        // Exactly one row can match, so a play grants at most one tier.
        // At end scoring, while any E135 is in play, every player tied for
        // most total vegetables scores 3 points. All seats are compared and
        // eligible; `Player::total_crop` counts planted and supplied crops
        // once. A zero-vegetable tie is still a tie for most.
        CardDefinition {
            use_limit: None,
            id: "E135".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 2,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 3,
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 4,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 5,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 6,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 7,
                    good: Good::Wood,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 8,
                    good: Good::Wood,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 9,
                    good: Good::Wood,
                    amount: 3,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 10,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 11,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 12,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 13,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 14,
                    good: Good::Wood,
                    amount: 4,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MostTotalVegetables,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E122 小作農 (Cottar): occupation, cost 0, 0 points.
        // Each time you play or build a major or minor improvement, after paying
        // its cost, choose to gain 1 wood or 1 clay.
        CardDefinition {
            use_limit: None,
            id: "E122".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterImprovementChooseGain {
                options: vec![(Good::Wood, 1), (Good::Clay, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E076 材木の山 (Lumber Pile): when you play this card, immediately
        // return up to 3 stables from your farmyard board to your supply to
        // gain 3 wood for each returned stable (agricola.cloudfree.jp ?p=2677).
        CardDefinition {
            use_limit: None,
            id: "E076".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayReturnStablesForGood {
                max_stables: 3,
                good: Good::Wood,
                amount_per_stable: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E153 石の彫刻家 (Stone Sculptor): occupation, no cost, 0 printed
        // points. In the feeding phase of every harvest the owner may
        // exchange exactly 1 stone for 1 food and 1 bonus point
        // (agricola.cloudfree.jp ?p=2600: 「各収穫時に、ちょうど石材1を
        // ボーナス1点と食料1に交換できる。」). Expressed entirely with the
        // existing `HarvestFeedingOptionalExchange` vocabulary: the option's
        // `give` bundle is the 1 stone price and `receive_food` /
        // `receive_points` carry the reward, so no new variant is needed.
        // The exchange is plan-driven (`FeedingPlan::e153_stone_exchange`)
        // and executed by `harvest::execute_harvest_feeding_exchanges`;
        // like every feeding-exchange card, the generic phase scan stays
        // dormant for this effect.
        CardDefinition {
            use_limit: None,
            id: "E153".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                options: vec![FeedingExchangeOption {
                    give: vec![(Good::Stone, 1)],
                    take_field_grain: false,
                    receive_food: 1,
                    receive_points: 1,
                    receive_animal: false,
                }],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E121 丘の耕作者 (Hill Cultivator): no cost, 0 points. Each use of
        // the Grain Seeds action space grants 2 clay; each use of the
        // Vegetable Seeds action space grants 3 clay (agricola.cloudfree.jp
        // ?p=2632; ledger card_text: 「小麦の種」か「野菜の種」のアクション
        // スペースを使うたびに、それぞれレンガ2か3を得る - 2 pairs with
        // grain seeds, 3 with vegetable seeds).
        CardDefinition {
            use_limit: None,
            id: "E121".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::GrainSeeds, Good::Clay, 2),
                gain(Space::VegetableSeeds, Good::Clay, 3),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E137 亜麻農家 (Flax Farmer): no cost, 0 points. Each use of the
        // Reed Bank accumulation space grants 1 additional grain; each use of
        // the Grain Seeds action space grants 1 additional reed
        // (agricola.cloudfree.jp ?p=2616; ledger card_text: 累積スペース
        // 「葦原」を使うたびに、追加で小麦1。「小麦の種」のアクションスペースを
        // 使うたびに、追加で葦1).
        CardDefinition {
            use_limit: None,
            id: "E137".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::ReedBank, Good::Grain, 1),
                gain(Space::GrainSeeds, Good::Reed, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E021 羊皮の絨毯 (Sheep Rug): minor improvement, prereq 4 sheep, cost 1 sheep,
        // 1 point. Ignore occupation by others on Wish for Children (with room).
        // Spec: data/bga-card-specs/E021.json.
        CardDefinition {
            use_limit: None,
            id: "E021".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: crate::model::Animal::Sheep,
                        number: 4,
                    },
                },
                CardEffect::OnPlayPayAnimal {
                    animal: crate::model::Animal::Sheep,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::IgnoreOccupationWishForChildren,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E129 模倣者 (Imitator): occupation, prereq person on Day Laborer, 0 points.
        // In rounds 1..=9, if owner has a person on Day Laborer, may use occupied
        // non-accumulating action spaces. Spec: data/bga-card-specs/E129.json.
        CardDefinition {
            use_limit: None,
            id: "E129".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::WorkerOnSpace(Space::DayLaborer),
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E150 石打ち (Rock Beater): occupation, 0 points. Ignore occupation by others
        // on Resource Market (stone + building resource); stone rooms cost 2 less stone.
        // Spec: data/bga-card-specs/E150.json.
        CardDefinition {
            use_limit: None,
            id: "E150".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::IgnoreOccupationStoneAndBuildingResource,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::StoneRoomDiscount(2),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E138 家畜の専門家 (Livestock Expert): occupation, no cost, no
        // prerequisite, 0 points. When played in round 11 or earlier, choose
        // 1 livestock species and immediately gain animals of that species
        // equal to the number already kept on the owner's farm
        // (agricola.cloudfree.jp ?p=2615). Playing it in rounds 12-14 stays
        // legal and grants nothing.
        CardDefinition {
            use_limit: None,
            id: "E138".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { max_round: 11 }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E002 改築資材 (Renovation Materials): cost 3 clay + 1 reed, prereq wood house; renovate to clay for free; pass left.
        CardDefinition {
            use_limit: None,
            id: "E002".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 3), (Good::Reed, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(House::Wood),
                },
                CardEffect::OnPlayRenovate {
                    cost: crate::cards::RenovateCost::FreeBuildingResources,
                    optional: false,
                    target_house: Some(House::Clay),
                },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E009 物々交換所 (Bartering Hut): cost 0; up to 2 times exchange 2/3/4 mixed building resources for 1 sheep/boar/cattle; pass left.
        CardDefinition {
            use_limit: None,
            id: "E009".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges: 2 },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E077 根掘り鍬 (Mattock): cost 1 wood, 0 points. Each time you get
        // reed and/or stone from an action space, gain 1 additional clay
        // (agricola.cloudfree.jp ?p=2676). All reed/stone-granting action
        // spaces on the 2016 Revised board are ReedBank, WesternQuarry,
        // EasternQuarry, and ResourceMarket (grants reed and/or stone at every
        // player count).
        CardDefinition {
            use_limit: None,
            id: "E077".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                gain(Space::ReedBank, Good::Clay, 1),
                gain(Space::WesternQuarry, Good::Clay, 1),
                gain(Space::EasternQuarry, Good::Clay, 1),
                gain(Space::ResourceMarket, Good::Clay, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E124 市長候補者 (Mayor Candidate): free occupation, 0 printed
        // points. On play gain 2 wood and 2 stone; at final scoring subtract
        // one point for each wood and stone left in the owner's supply. The
        // printed discard prohibition remains recorded as unresolved because
        // this engine exposes no voluntary goods-discard action.
        CardDefinition {
            use_limit: None,
            id: "E124".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 2,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::WoodStoneSupplyPenalty,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E089 厩大工 (Stallwright): occupation, cost 0, 0 points. After
        // playing your 2nd, 3rd, 5th, and 7th occupation (including this
        // card), build 1 stable for free (agricola.cloudfree.jp ?p=2664).
        CardDefinition {
            use_limit: None,
            id: "E089".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterOccupationBuildStableAtCounts {
                counts: vec![2, 3, 5, 7],
                wood_cost: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E065".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::OnPlayGainPerCompletedRoundDiv {
                    good: Good::Grain,
                    divisor: 2,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E145 成金 (Parvenu): occupation, 0 points. If round ≤ 7, double chosen supply (clay/reed).
        CardDefinition {
            use_limit: None,
            id: "E145".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost {
                max_round: 7,
                goods: vec![Good::Clay, Good::Reed],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E157 使用権利人 (Usufructuary): occupation, 0 points. Gain 1 food per other occupation if first own, cap 7.
        CardDefinition {
            use_limit: None,
            id: "E157".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn {
                good: Good::Food,
                cap: 7,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E144 セールスマン (Wares Salesman): whenever any player plays/builds a
        // card or Major Improvement that converts a building resource to food,
        // gain 1 of that building resource and 1 Reed.
        CardDefinition {
            use_limit: None,
            id: "E144".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnAnyPlayerBuildingResourceConverterPlayed],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E114 物置小屋作り (Shed Builder): occupation, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "E114".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterStableOrdinalGain {
                good_rewards: vec![
                    (1, Good::Grain, 1),
                    (2, Good::Grain, 1),
                    (3, Good::Vegetable, 1),
                    (4, Good::Vegetable, 1),
                ],
                animal_rewards: vec![],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E017 Skimmer Plow: choose two consecutive field placements instead
        // of one on Farmland/Cultivation; sow one fewer good on each field.
        CardDefinition {
            id: "E017".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::Passive {
                    rule: PassiveRule::OrderedPlowPair,
                },
                CardEffect::Passive {
                    rule: PassiveRule::SowFieldGoodsReduction { per_field: 1 },
                },
            ],
        },
        // E018 Seed Almanac: only subsequent minor improvements from hand.
        CardDefinition {
            id: "E018".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(4),
                },
                CardEffect::PlowField {
                    trigger: crate::cards::PlowFieldTrigger::AfterMinorFromHand,
                    amount: 1,
                    optional: true,
                    once_per_game: false,
                    cost: Some(crate::field_sow_special_ops::SEED_ALMANAC_PAYMENT),
                },
            ],
        },
        // E019 牛突き棒 (Ox Goad): minor improvement, cost 1 wood,
        // prerequisite 3 occupations, 1 printed point. Each time the owner
        // uses the Cattle Market accumulation space, they may pay 2 food to
        // plow 1 field (ledger card_text; spec data/bga-card-specs/E019.json;
        // BGA wiki agricola.cloudfree.jp ?p=2734). Shared `PlowField`
        // mechanism (same family as A091/B017/E017/E018): the food is
        // charged only when the player accepts the plow decision, and an
        // unpayable cost or a farm with no legal field cell simply resolves
        // without pausing (cost-bearing optional effect default).
        CardDefinition {
            id: "E019".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::PlowField {
                    trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces {
                        spaces: vec![Space::CattleMarket],
                    },
                    amount: 1,
                    optional: true,
                    once_per_game: false,
                    cost: Some((Good::Food, 2)),
                },
            ],
        },
        CardDefinition {
            use_limit: None,
            id: "E147".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::HarvestStartGainAnimalByFencedStables,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E160".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OtherPlayerReactionCard {
                kind: crate::other_player_reactions::OtherPlayerReactionCardKind::E160KelpGatherer,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E083 牧人の笛 (Shepherd's Whistle): cost 1 wood, 0 printed points. At
        // the start of the breeding phase of each harvest, if the owner has at
        // least one unfenced stable without an animal, gain 1 sheep
        // (agricola.cloudfree.jp ?p=2670). The gained animal is placed after
        // the breeding plan applies (see the harvest-step wiring in
        // harvest.rs and the handlers in card_events.rs). The effect variant
        // is `continue` in the registry event index — the generic phase scan
        // never fires it; the engine's harvest step calls
        // `breeding_phase_start_grants` / `apply_breeding_phase_start_grants`
        // directly.
        CardDefinition {
            use_limit: None,
            id: "E083".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                    animal: Animal::Sheep,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E082 不当利得 (Profiteering): minor improvement, no cost, 0 printed
        // points. On play gain 1 food immediately; each time the owner uses
        // the Day Laborer action space, they may exchange 1 building resource
        // for a different building resource (agricola.cloudfree.jp ?p=2671;
        // ledger card_text / spec E082.json). The on-play gain is the plain
        // OnPlayGain. The exchange is the `card_special_ops` rule the play
        // dispatcher registers (`register_played_card_special_ops`, called
        // from `dispatch_play`) and the owner applies through
        // `Game::apply_post_space_building_exchanges` right after a Day
        // Laborer action — the same API-driven shape as the sibling
        // special-ops cards (B103/B155/D117).
        CardDefinition {
            use_limit: None,
            id: "E082".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E139 ウサギ飼い (Bunny Breeder): occupation. Choose a future round
        // space (`current_round < target_round <= 14`) and place
        // `(target_round - current_round)` food on it; gain that food at the
        // start of that round. The choice is materialized by the action
        // layer (`Detail::PlayOccupationWithRoundSpaces`) into
        // `OnPlayPlaceOnRoundSpaces` with the offset as the payload amount;
        // collection is the round-start sibling below. In round 14 there is
        // no future round, so playing the card places nothing. Source:
        // data/bga-card-specs/E139.json (BGA wiki ?p=2614 cross-checked
        // against the Revised Edition Compendium v4.1).
        CardDefinition {
            use_limit: None,
            id: "E139".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceFoodOnChosenFutureRound,
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E003 脱穀棒 (Flail): cost food1, prereq worker on Grain Utilization;
        // return that worker home so it can be placed again this round. Pass left.
        CardDefinition {
            use_limit: None,
            id: "E003".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::WorkerOnSpace(Space::GrainUtilization),
                },
                CardEffect::OnPlayReturnWorkerFromSpace {
                    space: Space::GrainUtilization,
                },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E004 落雷 (Lightning Strike): cost 0, prereq >= 1 sown grain field;
        // discard all grain from one grain field to gain 2 wood per grain. Pass left.
        CardDefinition {
            use_limit: None,
            id: "E004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumGrainFields(1),
                },
                CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain: 2 },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E005 夜の戦利品 (Night Loot): cost food2; take 1 each of 2 distinct
        // building resources from accumulation spaces with stock >= 1. Pass left.
        CardDefinition {
            use_limit: None,
            id: "E005".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count: 2 },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E136 畜産労働者 (Animal Husbandry Worker): occupation, no cost,
        // 0 points. On play, only the highest eligible unstarted-round tier
        // (3/6/9) grants wood 2/3/4 and one no-wood single-cell pasture;
        // lower tiers do not stack and no tier means no grant. At end scoring,
        // every player tied for the most pastures gets 2 bonus points.
        // Interpretation and BGA wiki cross-check are inherited from PR #901
        // (agricola.cloudfree.jp ?p=2617). Out of the A/B two-player preset.
        CardDefinition {
            use_limit: None,
            id: "E136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                    good: Good::Wood,
                    thresholds: vec![(3, 2), (6, 3), (9, 4)],
                    fence_spaces: 1,
                },
                CardEffect::AllPlayerEndGameBonus {
                    rule: AllPlayerScoreBonusRule::MostPastures(2),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E094 預言者 (Prophet): free occupation, 0 printed points, prereq
        // 「木の家」 (Wood house). On play, immediately perform a Renovation
        // action at the normal cost (mandatory: spec effect `order: 0`,
        // `optional: false`), then a Build Fences action at the normal cost
        // (optional: spec effect `order: 1`, `optional: true`,
        // `decision_owner: owner`). The two spec steps carry no conditions
        // and resolve independently in the play's Before chain: the
        // renovation half degrades to a no-op when the normal-cost payment
        // cannot be made (the play never fails), and the fence half picks
        // the deterministic first legal cell in farm order
        // (`CardEffect::OnPlayBuildFences`,
        // data/bga-card-specs/E094.json).
        CardDefinition {
            use_limit: None,
            id: "E094".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIs(crate::model::House::Wood),
                },
                CardEffect::OnPlayRenovate {
                    cost: crate::cards::RenovateCost::Normal,
                    optional: false,
                    target_house: None,
                },
                CardEffect::OnPlayBuildFences,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E159 老いた守銭奴 (Old Miser): 4-player-only occupation, 0 cost,
        // 0 printed points. Passive: each family member requires 1 less food
        // in the feeding phase (adults 2→1, newborns 1→0 — printed
        // 「家族1人あたりに必要となる食料が1つ減る」). End-game scoring:
        // family members are worth 2 points each instead of 3, applied as
        // the `-family` delta in `card_bonus` (never negative points, so
        // C135's zero-negative-points test is unaffected). Collected at
        // every player count like A155/B153; the leading `MinimumPlayers(4)`
        // prerequisite makes `merge_card_variants` derive eligibility
        // `{4}`, so the 2/3-player pools exclude the card (printed
        // text: data/bga-card-specs/E159.json).
        CardDefinition {
            use_limit: None,
            id: "E159".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Passive {
                    rule: PassiveRule::FeedingDiscountPerPerson(1),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::FamilyWorthTwoInsteadOfThree,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
mod verified_band_e_tests {
    use super::super::*;

    #[test]
    fn e124_on_play_gains_two_wood_and_two_stone() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut player = Player::new(0, 0);
        player.supply.wood = 0;
        player.supply.stone = 0;

        apply_on_play_effects(&set, &mut player, "E124").expect("E124 on-play effects resolve");

        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.stone, 2);
    }

    #[test]
    fn e124_scoring_penalizes_only_wood_and_stone_in_supply() {
        let definitions = verified_band_e_cards();
        let mut player = Player::new(0, 0);
        player.played_cards.push("E124".into());
        player.supply.wood = 3;
        player.supply.stone = 2;
        player.supply.reed = 4;
        player.supply.clay = 2;
        player.supply.food = 5;
        player.supply.grain = 6;
        player.supply.vegetable = 7;

        assert_eq!(end_game_bonus_for_definitions(&definitions, &player), -5);

        player.supply.wood = 0;
        player.supply.stone = 0;
        assert_eq!(end_game_bonus_for_definitions(&definitions, &player), 0);
    }

    #[test]
    fn e124_definition_is_free_zero_point_occupation_in_experimental_pool() {
        let card = verified_band_e_cards()
            .into_iter()
            .find(|card| card.id == "E124")
            .expect("E124 is registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::WoodStoneSupplyPenalty
            }
        )));

        let experimental = card_set_for_game(2, true);
        assert!(experimental.definition("E124").is_some());
        let official = card_set_for_game(2, false);
        assert!(official.definition("E124").is_none());
    }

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
        for id in [
            "E107", "E111", "E113", "E117", "E118", "E034", "E035", "E050",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn e136_cost_points_and_mechanism_integration() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E136").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        // On-play effect: highest unstarted-rounds tier (3/6/9) grants wood
        // 2/3/4 and one free fence build (non-cumulative).
        let effect = card
            .effects
            .iter()
            .find(|effect| matches!(effect, CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }))
            .expect("E136 carries the unstarted-rounds wood+fence effect");
        let CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces,
        } = effect
        else {
            unreachable!("matched above");
        };
        assert_eq!(*good, Good::Wood);
        assert_eq!(*thresholds, vec![(3, 2), (6, 3), (9, 4)]);
        assert_eq!(*fence_spaces, 1);
        // End-game effect: all players tied for the most pastures get 2 points.
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AllPlayerEndGameBonus {
                rule: AllPlayerScoreBonusRule::MostPastures(2)
            }
        )));
        // Absent from the two-player preset (E-deck cards beyond the base A/B pool).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E136").is_none());
    }

    fn dispatch_e136_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            hands: vec![vec!["E136".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        // dispatch_play runs after the card enters the played area.
        players[0].played_cards.push("E136".to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            "E136",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .expect("dispatch_play E136");
        assert!(pending.is_none(), "E136 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn e136_unstarted_rounds_grant_highest_wood_tier_and_one_free_pasture() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        // Round 1 also proves non-cumulative behavior: 13 unstarted rounds
        // grant only the 9+ tier (4 wood), not 2+3+4 wood and three pastures.
        for (round, expected_wood, expected_pastures) in [
            (1, 4, 1),
            (5, 4, 1),
            (8, 3, 1),
            (11, 2, 1),
            (12, 0, 0),
            (14, 0, 0),
        ] {
            let mut player = Player::new(0, 0);
            dispatch_e136_play(&set, &mut player, round);
            assert_eq!(player.supply.wood, expected_wood, "round {round}");
            assert_eq!(
                player.pastures.len(),
                expected_pastures,
                "round {round} pasture count"
            );
            for good in [
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(player.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    fn e136_player_with_pastures(id: usize, count: usize) -> Player {
        let mut player = Player::new(id, 0);
        for pasture_id in 0..count {
            let cells = vec![2 * pasture_id, 2 * pasture_id + 1];
            for &cell in &cells {
                player.farm[cell].tile = Tile::Pasture {
                    id: pasture_id as u8,
                };
            }
            player.pastures.push(crate::model::Pasture {
                id: pasture_id as u8,
                cells,
                animal: None,
                quantity: 0,
            });
        }
        player
    }

    #[test]
    fn e136_most_pastures_tie_scores_every_leader_in_standings() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut owner = e136_player_with_pastures(0, 2);
        owner.played_cards.push("E136".to_owned());
        let tied_non_owner = e136_player_with_pastures(1, 2);
        let lower = e136_player_with_pastures(2, 1);
        let players = vec![owner, tied_non_owner, lower];

        assert_eq!(
            all_player_end_game_bonuses(&set, &players),
            vec![2, 2, 0],
            "both leaders score even when one does not own E136"
        );
        let standings = crate::score::standings_with_cards(&players, &set);
        for score in &standings.scores[..2] {
            assert_eq!(score.categories.get("card_bonus"), Some(&2));
        }
        assert_eq!(standings.scores[2].categories.get("card_bonus"), Some(&0));
    }

    #[test]
    fn e136_most_pastures_single_non_owner_leader_and_all_zero_tie() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut owner = e136_player_with_pastures(0, 1);
        owner.played_cards.push("E136".to_owned());
        let leader = e136_player_with_pastures(1, 3);
        assert_eq!(
            all_player_end_game_bonuses(&set, &[owner, leader]),
            vec![0, 2]
        );

        let mut owner = Player::new(0, 0);
        owner.played_cards.push("E136".to_owned());
        let other = Player::new(1, 0);
        assert_eq!(
            all_player_end_game_bonuses(&set, &[owner, other]),
            vec![2, 2],
            "the shared zero policy allows an all-zero tie"
        );
    }

    #[test]
    fn e136_reachable_via_default_registry() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        let card_id = registry.card_id("E136").expect("E136 has a CardId");
        let card = registry.get(card_id).expect("E136 is retrievable");
        assert_eq!(card.external_id, "E136");
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. })));
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::AllPlayerEndGameBonus { .. })));
    }

    #[test]
    fn e061_requires_two_grain_fields_and_is_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E061").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2), (Good::Stone, 2)]);
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::HarvestStartGain {
                good: Good::Food,
                amount: 4
            }
        )));
        let mut p = Player::new(0, 0);
        p.supply.clay = 2;
        p.supply.stone = 2;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(!can_play(&set, card, &p, 1, 0));
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, card, &p, 1, 0));
        // 石を置かれた空き畑も栽培中とみなされ、2 畑の要件を満たす
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].field_stones = 1;
        assert!(can_play(&set, card, &p, 1, 0));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E061").is_none(),
            "E061 must stay out of the A/B two-player preset"
        );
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
                .map(|(cell, crop)| crate::engine::Plant {
                    cell,
                    crop,
                    extra: false,
                })
                .collect(),
            bake: 0,
        })
    }

    #[test]
    fn e050_food_per_distinct_crop_sown() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        p.supply.grain = 2;
        p.supply.vegetable = 2;
        // Sow 1 grain: 1 distinct crop -> 1 food
        dispatch_sow_action(&set, &mut p, Space::GrainSeeds, sow(vec![(1, Crop::Grain)]));
        assert_eq!(p.supply.food, 1);
        // Sow 1 vegetable: 1 distinct crop -> 1 food (total 2)
        dispatch_sow_action(
            &set,
            &mut p,
            Space::VegetableSeeds,
            sow(vec![(2, Crop::Vegetable)]),
        );
        assert_eq!(p.supply.food, 2);
        // Verify card definition
        let card = set.definition("E050").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        assert!(matches!(
            card.effects[0],
            CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount: 1 }
        ));
    }

    /// 境界（単一種）: two plantings of the SAME crop still count one distinct
    /// type -> exactly 1 food per action.
    #[test]
    fn e050_two_plantings_of_same_crop_give_one_food() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(
            &set,
            &mut p,
            Space::GrainSeeds,
            sow(vec![(1, Crop::Grain), (2, Crop::Grain)]),
        );
        assert_eq!(p.supply.food, 1);
    }

    /// 境界（複数種）: one cultivation sowing both grain and vegetable yields
    /// 2 food in a single action.
    #[test]
    fn e050_two_distinct_crops_in_one_action_give_two_food() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(
            &set,
            &mut p,
            Space::Cultivation,
            Some(crate::engine::Detail::Cultivate {
                plow: Some(5),
                plantings: vec![
                    crate::engine::Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    },
                    crate::engine::Plant {
                        cell: 2,
                        crop: Crop::Vegetable,
                        extra: false,
                    },
                ],
            }),
        );
        assert_eq!(p.supply.food, 2);
    }

    /// 不発: non-sow actions never carry a sow payload and never fire E050.
    #[test]
    fn e050_not_triggered_by_non_sow_action() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E050".into());
        dispatch_sow_action(&set, &mut p, Space::Forest, None);
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.food, 0);
    }

    /// Run one resolved sow through the engine's after-sow dispatcher
    /// (`EventKind::AfterSow`) with the rich payload built from `plantings`
    /// against the player's current farm (pasture tiles / planted fields
    /// must already be set up, exactly as after `engine::sow`).
    fn dispatch_after_sow(
        set: &CardSet,
        p: &mut Player,
        space: Space,
        plantings: Vec<crate::engine::Plant>,
        is_unconditional: bool,
    ) {
        use crate::pending::PendingDecision;
        let payload = crate::sow_hooks::SowPayload::from_plantings(
            p,
            Some(space),
            is_unconditional,
            &plantings,
            &[],
        );
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0] = std::mem::replace(p, Player::new(0, 0));
        let mut card_accumulations = std::collections::BTreeMap::new();
        let mut improvement_market = vec![];
        let mut delayed_well = std::collections::BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = std::collections::BTreeMap::new();
        let mut card_uses_game = std::collections::BTreeMap::new();
        let card_use_limits = std::collections::BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        crate::card_events::dispatch_after_sow_with_payload(
            set,
            0,
            Some(&payload),
            &mut cards,
            &mut players,
            &mut card_accumulations,
            &mut improvement_market,
            &mut delayed_well,
            1,
            &std::collections::BTreeSet::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert!(pending.is_none(), "after-sow dispatch must not pause");
        *p = std::mem::replace(&mut players[0], Player::new(0, 0));
    }

    fn plant(cell: usize, crop: Crop) -> crate::engine::Plant {
        crate::engine::Plant {
            cell,
            crop,
            extra: false,
        }
    }

    fn field_tile(p: &mut Player, cell: usize, crop: Crop, remaining: u8) {
        p.farm[cell].tile = Tile::Field {
            crop: Some(crop),
            remaining,
        };
    }

    fn remaining_of(p: &Player, cell: usize) -> u8 {
        match p.farm[cell].tile {
            Tile::Field { remaining, .. } => remaining,
            tile => panic!("cell {cell} is not a field: {tile:?}"),
        }
    }

    /// E071 牛糞 (Cow Patty): definition pins cost/points/prerequisite.
    #[test]
    fn e071_definition_cost_points_and_cattle_prerequisite() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E071").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Cattle,
                    number: 1,
                }
            }
        )));
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AfterSowExtraCropOnPastureAdjacent { amount: 1 }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E071").is_none());
    }

    /// E071-adjacent: a pasture-adjacent sown grain field gains 1 extra
    /// grain token (3 -> 4) from the general supply, not the owner's stock.
    #[test]
    fn e071_adjacent_grain_field_gains_one_extra_crop() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        // Pasture at cell 2 (0,2); field at cell 1 (0,1) is orthogonally
        // adjacent, field at cell 14 (2,4) is not. Sow through the real
        // engine sow (pays 1 grain per field from supply, plants 3), then
        // run the after-sow dispatch exactly as the GrainUtilization /
        // Cultivation sites do.
        p.farm[2].tile = Tile::Pasture { id: 0 };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[14].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.supply.grain = 5;
        crate::engine::sow(&mut p, &[plant(1, Crop::Grain), plant(14, Crop::Grain)]).unwrap();
        assert_eq!(remaining_of(&p, 1), 3);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain), plant(14, Crop::Grain)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 4);
        assert_eq!(remaining_of(&p, 14), 3);
        assert_eq!(p.supply.grain, 3);
    }

    /// E071-adjacent (vegetable): the extra token matches the planted type.
    #[test]
    fn e071_adjacent_vegetable_field_gains_one_extra_crop() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        p.farm[2].tile = Tile::Pasture { id: 0 };
        field_tile(&mut p, 1, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Vegetable)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 3);
    }

    /// E071-not-adjacent: with no pasture next to the sown field (and with
    /// only a diagonal pasture) nothing is placed.
    #[test]
    fn e071_not_adjacent_places_nothing() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E071".into());
        // Pasture at cell 7 (1,2) is diagonal to cell 1 (0,1) and to
        // cell 13 (2,3); neither sown field is orthogonally adjacent.
        p.farm[7].tile = Tile::Pasture { id: 0 };
        field_tile(&mut p, 1, Crop::Grain, 3);
        field_tile(&mut p, 13, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain), plant(13, Crop::Vegetable)],
            true,
        );
        assert_eq!(remaining_of(&p, 1), 3);
        assert_eq!(remaining_of(&p, 13), 2);
    }

    /// E079 土起こしシャベル (Field Spade): definition pins cost/points.
    #[test]
    fn e079_definition_cost_and_points() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E079").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AfterSowGainIfSownAtLeast {
                good: Good::Stone,
                amount: 1,
                min_fields: 1,
            }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("E079").is_none());
    }

    /// E079-sow-at-least-one: sowing 1 or 2 fields grants exactly 1 stone
    /// per sow action (once per action, not per field).
    #[test]
    fn e079_grants_one_stone_once_per_sow_action() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        field_tile(&mut p, 1, Crop::Grain, 3);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Grain)],
            true,
        );
        assert_eq!(p.supply.stone, 1);
        field_tile(&mut p, 2, Crop::Grain, 3);
        field_tile(&mut p, 3, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(2, Crop::Grain), plant(3, Crop::Vegetable)],
            true,
        );
        assert_eq!(p.supply.stone, 2);
    }

    /// E079 fires on any sow (the printed trigger has no "unconditional"
    /// restriction), including a restricted sow payload.
    #[test]
    fn e079_fires_on_restricted_sow_payload() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        field_tile(&mut p, 1, Crop::Vegetable, 2);
        dispatch_after_sow(
            &set,
            &mut p,
            Space::GrainUtilization,
            vec![plant(1, Crop::Vegetable)],
            false,
        );
        assert_eq!(p.supply.stone, 1);
    }

    /// E079-no-sow: an empty planting list and non-sow worker actions
    /// never grant the stone.
    #[test]
    fn e079_no_sow_no_stone() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E079".into());
        dispatch_after_sow(&set, &mut p, Space::GrainUtilization, vec![], true);
        dispatch_sow_action(&set, &mut p, Space::GrainUtilization, None);
        dispatch_sow_action(&set, &mut p, Space::Forest, None);
        after_worker(&set, &mut p, Space::DayLaborer).unwrap();
        assert_eq!(p.supply.stone, 0);
    }

    // E135 ピクルス作り (Pickler) tests
    // Spec: E135-pre-rounds / E135-scoring

    /// Plays E135 through the real `dispatch_play` path at `round` and
    /// returns the owner afterwards. `dispatch_play` runs after the card has
    /// entered the played area, matching the production play path.
    fn dispatch_e135_play(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec!["E135".to_owned()], vec![]],
            ..Default::default()
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        players[0].played_cards.push("E135".to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_play(
            set,
            0,
            "E135",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .expect("dispatch_play E135");
        assert!(pending.is_none(), "E135 must not create a pending decision");
        *player = players[0].clone();
    }

    #[test]
    fn e135_pre_rounds_wood_gain_by_round() {
        // Complete rounds remaining = 14 - round (the current round does not
        // count): R1..=R5 (9+) -> 4 wood, R6..=R8 (6..=8) -> 3 wood,
        // R9..=R11 (3..=5) -> 2 wood, R12..=R13 (1..=2) -> 1 wood,
        // R14 (0) -> 0 wood. Covers the spec rounds 1/5/8/11/13/14.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let expected: [(u8, u32); 14] = [
            (1, 4),
            (2, 4),
            (3, 4),
            (4, 4),
            (5, 4),
            (6, 3),
            (7, 3),
            (8, 3),
            (9, 2),
            (10, 2),
            (11, 2),
            (12, 1),
            (13, 1),
            (14, 0),
        ];
        for (round, wood) in expected {
            let mut p = Player::new(0, 0);
            dispatch_e135_play(&set, &mut p, round);
            assert_eq!(p.supply.wood, wood, "round {round}");
            for good in [
                Good::Clay,
                Good::Reed,
                Good::Stone,
                Good::Food,
                Good::Grain,
                Good::Vegetable,
            ] {
                assert_eq!(p.supply.get(good), 0, "round {round} good {good:?}");
            }
        }
    }

    #[test]
    fn e135_scoring_single_winner_most_vegetables() {
        // Single player has most vegetables -> gets 3 points
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        p1.played_cards.push("E135".into());
        // p1: 3 vegetables on fields + 2 in supply = 5 total
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 1 vegetable on field + 0 in supply = 1 total
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };

        let standings = crate::score::standings_with_cards(&[p1, p2], &set);
        // p1 should have +3 cross_player_card_bonus
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        assert_eq!(
            standings.scores[1]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
    }

    #[test]
    fn e135_scoring_tie_includes_non_holder() {
        // Every player tied for the global maximum gets 3 points, even if only
        // one of the tied players has E135.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        let mut p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());
        // p1: 4 vegetables total
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 4 vegetables total (tied, but no E135)
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.supply.vegetable = 2;
        // p3: 2 vegetables total
        p3.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p3.supply.vegetable = 1;

        let standings = crate::score::standings_with_cards(&[p1, p2, p3], &set);
        // Both global leaders, including non-holder p2, score +3.
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        assert_eq!(standings.scores[1].categories.get("card_bonus"), Some(&3));
        assert_eq!(
            standings.scores[2]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
    }

    #[test]
    fn e135_scoring_all_zero_vegetables_includes_non_holders() {
        // All seats tie at 0, and all score even though only one holds E135.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let p2 = Player::new(1, 0);
        let p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());

        let standings = crate::score::standings_with_cards(&[p1, p2, p3], &set);
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            Some(&3)
        );
        for score in standings.scores.iter().skip(1) {
            assert_eq!(score.categories.get("card_bonus"), Some(&3));
        }
    }

    #[test]
    fn e135_scoring_non_holder_with_most_vegetables_scores() {
        // The comparison and recipients include every seat, not only card holders.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        let mut p3 = Player::new(2, 0);
        p1.played_cards.push("E135".into());
        // p1: 5 vegetables
        p1.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p1.supply.vegetable = 2;
        // p2: 3 vegetables
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p2.supply.vegetable = 1;
        // p3: 10 vegetables, most, but no E135
        for cell in p3.farm.iter_mut().take(6).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        p3.supply.vegetable = 5;

        let standings = crate::score::standings_with_cards(&[p1, p2, p3], &set);
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(
            standings.scores[1]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(standings.scores[2].categories.get("card_bonus"), Some(&3));
    }

    #[test]
    fn e135_scoring_counts_supply_vegetables_once() {
        // total_crop includes supply; it must not be added a second time when
        // comparing the global maximum.
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        p1.played_cards.push("E135".into());
        p1.supply.vegetable = 4;
        for cell in p2.farm.iter_mut().take(7).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }

        let standings = crate::score::standings_with_cards(&[p1, p2], &set);
        assert_eq!(
            standings.scores[0]
                .categories
                .get("cross_player_card_bonus"),
            None
        );
        assert_eq!(standings.scores[1].categories.get("card_bonus"), Some(&3));
    }

    #[test]
    fn e135_scoring_requires_card_in_play() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p1 = Player::new(0, 0);
        let mut p2 = Player::new(1, 0);
        for cell in p1.farm.iter_mut().take(5).skip(1) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
        }
        p2.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };

        let standings = crate::score::standings_with_cards(&[p1, p2], &set);
        for score in standings.scores {
            assert_eq!(score.categories.get("cross_player_card_bonus"), None);
        }
    }

    #[test]
    fn e135_card_definition() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E135").unwrap();
        assert_eq!(card.id, "E135");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        // 13 exact remaining-rounds (incl. current round) wood rows expand
        // the printed complete-rounds tiers 1+/3+/6+/9+ -> 1/2/3/4 wood:
        // incl. 2-3 -> 1, 4-6 -> 2, 7-9 -> 3, 10-14 -> 4.
        let rows: Vec<(u8, Good, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds,
                    good,
                    amount,
                } => Some((*remaining_rounds, *good, *amount)),
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            vec![
                (2, Good::Wood, 1),
                (3, Good::Wood, 1),
                (4, Good::Wood, 2),
                (5, Good::Wood, 2),
                (6, Good::Wood, 2),
                (7, Good::Wood, 3),
                (8, Good::Wood, 3),
                (9, Good::Wood, 3),
                (10, Good::Wood, 4),
                (11, Good::Wood, 4),
                (12, Good::Wood, 4),
                (13, Good::Wood, 4),
                (14, Good::Wood, 4),
            ]
        );
        // Last effect: EndGameBonus with MostTotalVegetables.
        assert!(matches!(
            card.effects.last(),
            Some(CardEffect::EndGameBonus {
                rule: ScoreBonusRule::MostTotalVegetables
            })
        ));
        assert_eq!(card.effects.len(), 14);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    fn e122_test_game() -> crate::model::Game {
        use crate::model::{Config, Game};
        let mut definitions: Vec<_> = verified_band_e_cards()
            .into_iter()
            .filter(|c| c.id == "E122")
            .collect();
        let mut seat0_hand = vec!["E122".to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..14 {
            let id = format!("M_E122_{i}");
            // Give M_E122_0 a cost of 1 wood so we can verify "after paying its cost".
            let cost = if i == 0 {
                vec![(Good::Wood, 1)]
            } else {
                vec![]
            };
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost,
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        for i in 0..13 {
            let id = format!("O_E122_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 6 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        Game::with_cards_and_hands(
            Config {
                seed: 7, // round 1 reveals MajorImprovement
                ..Config::default()
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
        )
        .unwrap()
    }

    #[test]
    fn e122_minor_improvement_pauses_after_cost_and_grants_wood_or_clay() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

        let mut game = e122_test_game();
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.clay = 0;

        // Play E122 itself: Occupation does NOT trigger E122.
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "E122".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert_eq!(t, Transition::Completed);

        // Opponent acts.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        // Seat 0 plays M_E122_0 (cost 1 wood): pauses AFTER paying cost!
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "M_E122_0".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        match t {
            Transition::Paused(dec) => match &dec.kind {
                PendingKind::ChooseGain {
                    source_card,
                    options,
                } => {
                    assert_eq!(source_card, "E122");
                    assert_eq!(
                        options,
                        &vec![
                            GainOption {
                                good: Good::Wood,
                                amount: 1
                            },
                            GainOption {
                                good: Good::Clay,
                                amount: 1
                            },
                        ]
                    );
                }
                other => panic!("expected ChooseGain, got {other:?}"),
            },
            Transition::Completed => panic!("expected pause on E122"),
        }
        // Cost (1 wood) was already deducted before the pause.
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Choose 1 wood.
        let done = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 0);
    }

    #[test]
    fn e122_major_improvement_pauses_after_cost_and_survives_save_load() {
        use crate::engine::{Action, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Game, Improvement};
        use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};

        let mut game = e122_test_game();
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 2;

        // Play E122.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E122".into(),
            },
        })
        .unwrap();

        // Opponent plays a MinorImprovement: must NOT trigger seat 0's E122.
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "M_E122_7".into(),
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert_eq!(t, Transition::Completed);

        // Seat 0 builds Fireplace2 (cost 2 clay): pauses AFTER paying 2 clay!
        let t = game
            .apply_with_plans(
                Action {
                    space: Space::MajorImprovement,
                    detail: Detail::Buy {
                        improvement: Improvement::Fireplace2,
                        instant_bake: 0,
                    },
                },
                None,
                None,
                &SimpleHarvestDetails,
            )
            .unwrap();
        assert!(matches!(
            t,
            Transition::Paused(ref dec) if matches!(dec.kind, PendingKind::ChooseGain { .. })
        ));
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Save/load mid-pause preserves state_hash and resolves cleanly to 1 clay.
        let saved = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        let done = reloaded
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert_eq!(reloaded.public.players[0].supply.clay, 1);
        assert_eq!(reloaded.public.players[0].supply.wood, 0);
    }
    fn e076_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified basic 2p card set");
        let e076 = verified_band_e_cards()
            .into_iter()
            .find(|c| c.id == "E076")
            .expect("E076 defined");
        set.definitions.push(e076);

        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "E076")
            .map(|c| c.id.clone())
            .collect();
        let mut occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        occs.sort();

        let mut p0_hand = vec!["E076".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(occs.iter().take(7).cloned());

        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(6).take(7).cloned());
        p1_hand.extend(occs.iter().skip(7).take(7).cloned());

        Game::with_cards_and_hands_with_start_player(
            Config {
                seed: 7, // round 1 reveals MajorImprovement as well as MeetingPlace
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("valid 2p game with E076")
    }

    #[test]
    fn e076_card_definition() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E076").expect("E076 registered");
        assert_eq!(card.id, "E076");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayReturnStablesForGood {
                max_stables: 3,
                good: Good::Wood,
                amount_per_stable: 3,
            }]
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn e076_return_zero_to_three_stables_for_wood() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        for return_count in 0..=3usize {
            let mut game = e076_game();
            {
                let p = &mut game.public.players[0];
                p.farm[2].stable = true;
                p.farm[3].stable = true;
                p.farm[4].stable = true;
            }
            let wood_before = game.public.players[0].supply.wood;
            let action = Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: return_count,
                },
            };
            game.apply(action)
                .expect("E076 play with valid return count");

            let owner = &game.public.players[0];
            assert_eq!(owner.occupied_stables(), 3 - return_count);
            assert_eq!(owner.supply.wood, wood_before + (return_count as u32) * 3);
            assert!(owner.played_cards.iter().any(|c| c == "E076"));
            assert_eq!(game.public.workers_placed[0], 1);
        }
    }

    #[test]
    fn e076_zero_stables_and_invalid_choices_fail_closed() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        // With 0 stables on board, returning 0 stables is legal and yields 0 wood.
        let mut game_zero = e076_game();
        let wood_before = game_zero.public.players[0].supply.wood;
        game_zero
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 0,
                },
            })
            .expect("returning 0 stables with 0 on farm is legal");
        assert_eq!(game_zero.public.players[0].supply.wood, wood_before);
        assert_eq!(game_zero.public.players[0].occupied_stables(), 0);

        // Plain Detail::PlayMinor fails closed.
        let mut game_plain = e076_game();
        game_plain.public.players[0].farm[2].stable = true;
        assert!(game_plain
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E076".into(),
                },
            })
            .is_err());

        // Returning more stables than built on farm fails closed.
        let mut game_too_many = e076_game();
        game_too_many.public.players[0].farm[2].stable = true;
        game_too_many.public.players[0].farm[3].stable = true;
        assert!(game_too_many
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 3,
                },
            })
            .is_err());

        // Even with 4 stables on board, returning 4 exceeds the card's max of 3.
        let mut game_four = e076_game();
        for idx in [1, 2, 3, 4] {
            game_four.public.players[0].farm[idx].stable = true;
        }
        assert!(game_four
            .apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 4,
                },
            })
            .is_err());

        // Returning 3 of 4 stables via MajorImprovement succeeds and leaves 1 stable.
        let wood_before_four = game_four.public.players[0].supply.wood;
        game_four
            .apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinorChoice {
                    card_id: "E076".into(),
                    option: 3,
                },
            })
            .expect("returning 3 of 4 stables via MajorImprovement succeeds");
        assert_eq!(game_four.public.players[0].occupied_stables(), 1);
        assert_eq!(
            game_four.public.players[0].supply.wood,
            wood_before_four + 9
        );
    }

    #[test]
    fn e076_prefers_unfenced_empty_stables_before_pasture_stables() {
        use crate::engine::{Action, Detail};
        use crate::model::{Animal, Pasture, Space};

        let mut game = e076_game();
        {
            let p = &mut game.public.players[0];
            p.farm[2].stable = true;
            p.farm[10].tile = Tile::Pasture { id: 0 };
            p.farm[10].stable = true;
            p.pastures.push(Pasture {
                id: 0,
                cells: vec![10],
                animal: Some(Animal::Sheep),
                quantity: 4,
            });
            p.fences = crate::model::pasture_border(&[10]);
        }
        let wood_before = game.public.players[0].supply.wood;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "E076".into(),
                option: 1,
            },
        })
        .expect("E076 returns unfenced empty stable");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, wood_before + 3);
        assert!(!owner.farm[2].stable);
        assert!(owner.farm[10].stable);
        assert_eq!(owner.animal_count(Animal::Sheep), 4);
    }

    #[test]
    fn e147_livestock_driver_grants_non_cumulative_animal_by_fenced_stables_at_harvest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Pasture, Tile};

        for seats in 2..=4 {
            assert_eq!(
                crate::cards::card_set_for_game(seats, true)
                    .definition("E147")
                    .is_some(),
                seats >= 3,
            );
        }
        let set = crate::cards::card_set_for_game(3, true);
        let mut hands = vec![vec!["E147".into()], vec![], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut available = set
                .definitions
                .iter()
                .filter(|c| c.id != "E147" && c.kind == kind);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let occupied = usize::from(seat == 0 && kind == CardKind::Occupation);
                hand.extend(available.by_ref().take(7 - occupied).map(|c| c.id.clone()));
            }
        }

        let run_harvest = |fenced_stables: usize, unfenced_stable: bool| -> (u32, u32, u32) {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 3,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            game.public.round = 4;
            for _ in 0..3 {
                let sp = game.hidden_round_deck.remove(0);
                game.public.revealed.push(sp);
            }
            for p in &mut game.public.players {
                p.supply.set(Good::Food, 10);
            }
            if fenced_stables > 0 {
                let cells: Vec<usize> = (1..=fenced_stables).collect();
                for &c in &cells {
                    game.public.players[0].farm[c].tile = Tile::Pasture { id: 0 };
                    game.public.players[0].farm[c].stable = true;
                }
                game.public.players[0].fences = crate::model::pasture_border(&cells);
                game.public.players[0].pastures.push(Pasture {
                    id: 0,
                    cells,
                    animal: None,
                    quantity: 0,
                });
            }
            if unfenced_stable {
                game.public.players[0].farm[11].stable = true;
            }
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E147".into(),
                },
            })
            .expect("playing E147 succeeds");
            for sp in [
                Space::ClayPit,
                Space::Forest,
                Space::Fishing,
                Space::ReedBank,
                Space::DayLaborer,
            ] {
                game.apply(Action {
                    space: sp,
                    detail: Detail::None,
                })
                .unwrap();
            }
            let p0 = &game.public.players[0];
            (
                p0.animal_count(Animal::Sheep),
                p0.animal_count(Animal::Boar),
                p0.animal_count(Animal::Cattle),
            )
        };

        assert_eq!(run_harvest(0, true), (0, 0, 0));
        assert_eq!(run_harvest(1, true), (1, 0, 0));
        assert_eq!(run_harvest(2, false), (0, 1, 0));
        assert_eq!(run_harvest(3, false), (0, 0, 1));
    }

    #[test]
    fn e083_gains_sheep_when_an_unfenced_stable_has_no_animal() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // An unfenced stable (stable on an Empty cell) without an animal.
        p.farm[14].stable = true;
        // farm[14] defaults to Tile::Empty and stable_animal None.

        // Condition holds at breeding-phase start -> one sheep grant.
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert_eq!(grants, vec![(0, Animal::Sheep, 1)]);

        // Place the granted sheep: it lands in the empty unfenced stable.
        let mut players = vec![p];
        apply_breeding_phase_start_grants(&mut players, &grants).unwrap();
        assert_eq!(
            players[0].farm[14].stable_animal,
            Some(Animal::Sheep),
            "the gained sheep fills the empty unfenced stable"
        );
    }

    #[test]
    fn e083_does_not_fire_for_a_fenced_stable() {
        use crate::card_events::breeding_phase_start_grants;
        use crate::model::{Animal, Pasture};

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // A fenced stable: stable on a Pasture cell (inside a fence), empty.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: None,
            quantity: 0,
        });
        p.farm[14].tile = Tile::Pasture { id: 0 };
        p.farm[14].stable = true;
        // No unfenced empty stable exists -> no grant.
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert!(
            grants.is_empty(),
            "a fenced stable does not qualify; expected no grant, got {grants:?}"
        );
        // Sanity: the pasture itself has no animal either, so the only
        // disqualifier is the stable being fenced.
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    #[test]
    fn e083_does_not_fire_when_the_unfenced_stable_is_occupied() {
        use crate::card_events::breeding_phase_start_grants;
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // An unfenced stable that already holds an animal.
        p.farm[14].stable = true;
        p.farm[14].stable_animal = Some(Animal::Sheep);
        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert!(
            grants.is_empty(),
            "an occupied unfenced stable does not qualify; expected no grant, got {grants:?}"
        );
    }

    #[test]
    fn e083_registered_with_printed_cost_and_absent_from_two_player_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E083").expect("E083 is in band E");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // Like the other band E cards, E083 stays out of the verified
        // two-player preset (it is an experimental-pool card).
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E083").is_none(),
            "E083 must stay out of the A/B two-player preset"
        );
    }

    #[test]
    fn e083_gained_sheep_fills_a_pasture_before_an_empty_stable() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::{Animal, Pasture};

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E083".into());
        // A sheep pasture with one sheep and spare capacity (capacity is
        // 2 for a one-cell pasture without a stable).
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![13],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        p.farm[13].tile = Tile::Pasture { id: 0 };
        // AND an empty unfenced stable (the condition would also be satisfied
        // by this alone). The gained sheep must prefer the pasture.
        p.farm[14].stable = true;

        let grants = breeding_phase_start_grants(&set, std::slice::from_ref(&p));
        assert_eq!(grants, vec![(0, Animal::Sheep, 1)]);

        let mut players = vec![p];
        apply_breeding_phase_start_grants(&mut players, &grants).unwrap();
        // The pasture gained the sheep (1 -> 2); the empty stable stays empty.
        assert_eq!(players[0].pastures[0].quantity, 2);
        assert_eq!(players[0].pastures[0].animal, Some(Animal::Sheep));
        assert_eq!(
            players[0].farm[14].stable_animal, None,
            "the stable is only a fallback destination"
        );
    }

    #[test]
    fn e083_fires_every_harvest_while_the_condition_holds() {
        use crate::card_events::{apply_breeding_phase_start_grants, breeding_phase_start_grants};
        use crate::model::Animal;

        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("E083".into());
        // Two empty unfenced stables so the condition survives the first
        // placement (the first sheep fills one stable, the second still
        // leaves the other empty for the next harvest's condition check).
        players[0].farm[13].stable = true;
        players[0].farm[14].stable = true;

        // First harvest: condition holds (two empty stables) -> sheep into
        // the first empty stable.
        let g1 = breeding_phase_start_grants(&set, &players);
        assert_eq!(g1, vec![(0, Animal::Sheep, 1)]);
        apply_breeding_phase_start_grants(&mut players, &g1).unwrap();
        assert_eq!(players[0].animal_count(Animal::Sheep), 1);

        // Second harvest: one stable is now occupied, but the other is still
        // empty, so the condition still holds -> a second sheep.
        let g2 = breeding_phase_start_grants(&set, &players);
        assert_eq!(g2, vec![(0, Animal::Sheep, 1)]);
        apply_breeding_phase_start_grants(&mut players, &g2).unwrap();
        assert_eq!(players[0].animal_count(Animal::Sheep), 2);

        // Third harvest: both unfenced stables are occupied -> no grant.
        let g3 = breeding_phase_start_grants(&set, &players);
        assert!(g3.is_empty(), "no empty unfenced stable left -> no grant");
    }

    fn issue_1646_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified basic 2p card set");
        for cid in ["E065", "E145", "E157"] {
            let def = verified_band_e_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .expect("target card defined");
            set.definitions.push(def);
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "E065")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .map(|c| c.id.clone())
            .collect();
        let mut hand0 = vec!["E065".to_owned(), "E145".to_owned(), "E157".to_owned()];
        hand0.extend(minors.iter().take(6).cloned());
        hand0.extend(occs.iter().take(5).cloned());
        let mut hand1 = Vec::new();
        hand1.extend(minors.iter().skip(6).take(7).cloned());
        hand1.extend(occs.iter().skip(5).take(7).cloned());
        Game::with_cards_and_hands(Config::default(), set, vec![hand0, hand1])
            .expect("game created")
    }

    #[test]
    fn e065_almsbag_grants_grain_per_two_completed_rounds_and_requires_zero_occs() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g1 = issue_1646_game();
        g1.public.round = 1;
        g1.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E065".into(),
            },
        })
        .expect("E065 playable in round 1 with 0 occs");
        assert_eq!(g1.public.players[0].supply.grain, 0);

        let mut g5 = issue_1646_game();
        g5.public.round = 5;
        g5.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E065".into(),
            },
        })
        .expect("E065 playable in round 5 with 0 occs");
        assert_eq!(g5.public.players[0].supply.grain, 2);

        let mut g_occ = issue_1646_game();
        let occ_id = g_occ
            .card_set
            .definitions
            .iter()
            .find(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .unwrap()
            .id
            .clone();
        g_occ.public.players[0].played_cards.push(occ_id);
        assert!(g_occ
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E065".into(),
                },
            })
            .is_err());
    }

    #[test]
    fn e145_parvenu_doubles_chosen_clay_or_reed_up_to_round_7() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g = issue_1646_game();
        g.public.round = 4;
        g.public.players[0].supply.clay = 3;
        g.public.players[0].supply.reed = 2;
        assert!(g
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E145".into(),
                },
            })
            .is_err());

        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationChoice {
                card_id: "E145".into(),
                option: 0,
            },
        })
        .expect("E145 doubles clay");
        assert_eq!(g.public.players[0].supply.clay, 6);
        assert_eq!(g.public.players[0].supply.reed, 2);

        let mut g_late = issue_1646_game();
        g_late.public.round = 8;
        g_late.public.players[0].supply.clay = 3;
        g_late
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E145".into(),
                },
            })
            .expect("E145 in round 8 grants nothing");
        assert_eq!(g_late.public.players[0].supply.clay, 3);
    }

    #[test]
    fn e157_usufructuary_gains_food_per_other_occ_capped_at_7_only_if_first_own() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut g = issue_1646_game();
        let other_occs: Vec<String> = g
            .card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E145" && c.id != "E157")
            .take(8)
            .map(|c| c.id.clone())
            .collect();
        g.public.players[1]
            .played_cards
            .extend(other_occs[..2].iter().cloned());
        let food_before = g.public.players[0].supply.food;
        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E157".into(),
            },
        })
        .expect("E157 playable as first occ");
        assert_eq!(g.public.players[0].supply.food, food_before + 2);

        let mut g_second = issue_1646_game();
        g_second.public.players[0]
            .played_cards
            .push(other_occs[0].clone());
        g_second.public.players[1]
            .played_cards
            .extend(other_occs[1..3].iter().cloned());
        g_second.public.players[0].supply.food = 5;
        g_second
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E157".into(),
                },
            })
            .expect("E157 playable as second occ");
        // Fee 1 food paid for 2nd occupation, 0 food gained.
        assert_eq!(g_second.public.players[0].supply.food, 4);

        let mut g_cap = issue_1646_game();
        g_cap.public.players[1]
            .played_cards
            .extend(other_occs.iter().cloned());
        let cap_food_before = g_cap.public.players[0].supply.food;
        g_cap
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E157".into(),
                },
            })
            .expect("E157 capped at 7");
        assert_eq!(g_cap.public.players[0].supply.food, cap_food_before + 7);
    }
    #[test]
    fn e046_water_lily_pond_and_e041_muddy_water_round_space_deliveries() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["E046", "E041"] {
            let def = verified_band_e_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "E046" | "E041"));
        // Dummy cards to satisfy prerequisites: E041 needs 5 cards in front,
        // E046 needs exactly 2 occupations in front.
        for i in 0..3 {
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
        for i in 0..2 {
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
                "TEST_OCC_0",
                "TEST_OCC_1",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 plays E041 (places food on R2, clay on R4, ...).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E041".into(),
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
        // Round 2 start: E041 delivers 1 food on even round 2.
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Round 2: seat 0 plays E046 (places 1 food on R3 and R4).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E046".into(),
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
        // Round 3 start: E046 delivers +1 food (E041 skips odd round 3).
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Finish Round 3 -> Round 4 start: E046 delivers +1 food, E041 delivers +1 clay.
        for sp in [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
        ] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.players[0].supply.food, food_before + 3);
        assert_eq!(game.public.players[0].supply.clay, 1);
    }

    #[test]
    fn e066_barn_shed_grants_grain_only_when_other_player_uses_forest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        let def = verified_band_e_cards()
            .into_iter()
            .find(|c| c.id == "E066")
            .unwrap();
        set.definitions.push(def);
        set.definitions.sort_by_key(|card| card.id != "E066");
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

        // Seat 0 already has E066 in play.
        game.cards.hands[0].retain(|id| id != "E066");
        game.public.players[0].played_cards.push("E066".into());

        // Round 1: seat 0 uses Forest -> own use does NOT trigger E066 in 2p.
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);

        // Seat 1 uses ClayPit -> wrong space, no grain.
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);

        // Finish Round 1.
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
        assert_eq!(game.public.round, 2);

        // Round 2: seat 0 takes DayLaborer, then seat 1 uses Forest -> seat 0 gains +1 grain.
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
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[1].supply.grain, 0);
    }

    #[test]
    fn e066_pays_once_across_a_forest_order_pause_and_harvest() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = card_set_for_game(2, true);
        // A real deal: three occupations and 2 wood for the owner, two Forest triggers for the actor.
        let mut hands = vec![Vec::new(), Vec::new()];
        for (kind, owner, actor) in [
            (
                CardKind::Occupation,
                vec!["D100", "A085", "E098"],
                vec!["B121"],
            ),
            (CardKind::MinorImprovement, vec!["E066"], vec!["A042"]),
        ] {
            let mut extra = set
                .definitions
                .iter()
                .filter(|d| {
                    d.kind == kind
                        && !owner.contains(&d.id.as_str())
                        && !actor.contains(&d.id.as_str())
                })
                .map(|d| d.id.as_str());
            for (hand, priority) in hands.iter_mut().zip([&owner, &actor]) {
                hand.extend(
                    priority
                        .iter()
                        .copied()
                        .chain(extra.by_ref())
                        .take(7)
                        .map(str::to_owned),
                );
            }
        }
        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 1,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let take = |space| Action {
            space,
            detail: Detail::None,
        };
        let lesson = |card: &str| Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card.into(),
            },
        };
        let minor = |card: &str| Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: card.into(),
            },
        };
        // R2: the actor buys A042. R3: the owner takes starting player back.
        // R4: the last worker uses Forest with A042 and B121 in play.
        let sequence = [
            lesson("D100"),
            take(Space::ClayPit),
            take(Space::Forest),
            take(Space::DayLaborer),
            lesson("A085"),
            take(Space::ClayPit),
            take(Space::DayLaborer),
            minor("A042"),
            lesson("B121"),
            take(Space::MeetingPlace),
            take(Space::ReedBank),
            take(Space::Fishing),
            lesson("E098"),
            take(Space::DayLaborer),
            minor("E066"),
        ];
        for (step, a) in sequence.into_iter().enumerate() {
            g.apply(a).unwrap_or_else(|e| panic!("step {step}: {e}"));
        }
        assert_eq!(g.public.round, 4);
        assert_eq!(g.public.active_player, 1);
        assert_eq!(g.public.players[0].supply.grain, 0);
        let Transition::Paused(order) = g.apply_with_decisions(take(Space::Forest)).unwrap() else {
            panic!("no order");
        };
        let PendingKind::ChooseTriggerOrder { triggers, .. } = order.kind else {
            panic!("wrong decision");
        };
        assert_eq!(triggers.len(), 2);
        let saved = g.save_json().unwrap();
        assert_eq!(g.public.players[0].supply.grain, 1);
        for chosen_order in [vec![0, 1], vec![1, 0]] {
            let mut game = Game::load_json(&saved).unwrap();
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order
                })
                .unwrap(),
                Transition::Completed
            );
            assert_eq!(game.public.round, 5);
            let end = game.save_json().unwrap();
            assert_eq!(Game::load_json(&end).unwrap().save_json().unwrap(), end);
            assert_eq!(game.public.players[0].supply.grain, 1);
            assert_eq!(game.public.players[1].supply.grain, 0);
        }
    }

    #[test]
    fn e144_wares_salesman_triggers_on_major_improvement_building_resource_converter() {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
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
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E144")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].iter().cloned());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].iter().cloned());
        let mut game = crate::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 144,
                ..crate::model::Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("init game");
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::MajorImprovement)
        {
            let pos = game
                .hidden_round_deck
                .iter()
                .position(|&s| s == crate::model::RoundCard::MajorImprovement)
                .unwrap();
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        // Seat 1 owns E144; Seat 0 buys Joinery (Wood -> Food).
        game.cards.undealt.retain(|id| id != "E144");
        game.public.players[1].played_cards.push("E144".into());
        if let Err(e) = game
            .cards
            .validate_location_invariant(&game.card_set, &game.public.players)
        {
            let mut seen = std::collections::BTreeSet::new();
            let mut bad = Vec::new();
            for (zone, id) in game
                .cards
                .undealt
                .iter()
                .map(|s| ("undealt", s))
                .chain(game.cards.hands.iter().flatten().map(|s| ("hand", s)))
                .chain(
                    game.public
                        .players
                        .iter()
                        .flat_map(|p| p.played_cards.iter().map(|s| ("played", s))),
                )
            {
                if game.card_set.definition(id).is_none() {
                    bad.push(format!("unknown:{zone}:{id}"));
                } else if !seen.insert(id.as_str()) {
                    bad.push(format!("dup:{zone}:{id}"));
                }
            }
            panic!(
                "pre-apply validate_location_invariant failed: {e}; bad={bad:?}; has_e144={}",
                game.card_set.definition("E144").is_some()
            );
        }
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.stone = 2;
        let p1_wood_before = game.public.players[1].supply.wood;
        let p1_reed_before = game.public.players[1].supply.reed;

        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::Buy {
                improvement: crate::model::Improvement::Joinery,
                instant_bake: 0,
            },
        })
        .expect("seat 0 buys Joinery");

        assert_eq!(game.public.players[1].supply.wood, p1_wood_before + 1);
        assert_eq!(game.public.players[1].supply.reed, p1_reed_before + 1);
    }

    #[test]
    fn e144_wares_salesman_triggers_on_card_converting_building_resource_to_food() {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
                set.definitions.push(c);
            }
        }
        // Synthetic converter card (Clay -> Food) to verify card-play hook.
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TEST_CLAY_CONV".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayExchange {
                give: vec![crate::cards::ExchangeResource::Good(Good::Clay)],
                receive: vec![crate::cards::ExchangeResource::Good(Good::Food)],
                give_is_cost: true,
                optional: true,
                cap: Some(1),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let mut players = vec![
            crate::model::Player::new(0, 2),
            crate::model::Player::new(1, 3),
        ];
        players[1].played_cards.push("E144".into());
        let goods = crate::card_events::building_resources_converted_to_food_by_card(
            set.definition("TEST_CLAY_CONV").unwrap(),
        );
        assert_eq!(goods, vec![Good::Clay]);
        crate::card_events::trigger_wares_salesman_for_building_resources(
            &mut players,
            &set,
            &goods,
            None,
        );
        assert_eq!(players[1].supply.clay, 1);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// Two-player game with seat 1 owning E144 and seat 0 free to build a
    /// major improvement on the Major Improvement space (the round card is
    /// forced open). p1's building-resource supplies start at 0.
    fn e144_major_build_game() -> crate::model::Game {
        let mut set = verified_basic_card_set(2).unwrap();
        for c in verified_band_e_cards() {
            if c.id == "E144" {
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
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E144")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].iter().cloned());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].iter().cloned());
        let mut game = crate::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 144,
                ..crate::model::Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .expect("init game");
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::MajorImprovement)
        {
            let pos = game
                .hidden_round_deck
                .iter()
                .position(|&s| s == crate::model::RoundCard::MajorImprovement)
                .unwrap();
            std::mem::swap(
                &mut game.public.revealed[0],
                &mut game.hidden_round_deck[pos],
            );
        }
        game.cards.undealt.retain(|id| id != "E144");
        game.public.players[1].played_cards.push("E144".into());
        // Cover every improvement cost (Well costs 1 wood + 4 stone).
        let p0 = &mut game.public.players[0];
        p0.supply.wood = 10;
        p0.supply.stone = 10;
        game
    }

    /// Building Joinery through the UI's purchase path (`Detail::BuyWithMode`,
    /// `web/index.html` calls `game.apply()` with `purchaseMode`) must count
    /// as a build for E144 — PR #954's dispatch loop covered `Detail::Buy`
    /// only. Regression test for the "build via buy" trigger gap.
    #[test]
    fn e144_wares_salesman_triggers_on_major_build_via_buy_with_mode() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::BuyWithMode {
                improvement: crate::model::Improvement::Joinery,
                instant_baking: vec![],
                mode: crate::engine::PurchaseMode::Pay,
            },
        })
        .expect("BuyWithMode work should resolve without a pause");
        let players = &game.public.players;
        assert_eq!(players[1].supply.wood, 1);
        assert_eq!(players[1].supply.clay, 0);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// The stock-purchase dispatch (`Detail::BuyDetailed`) is the third build
    /// shape on the Major Improvement space and must trigger E144 too.
    #[test]
    fn e144_wares_salesman_triggers_on_major_build_via_buy_detailed() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::BuyDetailed {
                improvement: crate::model::Improvement::Joinery,
                instant_baking: vec![],
            },
        })
        .expect("BuyDetailed work should resolve without a pause");
        let players = &game.public.players;
        assert_eq!(players[1].supply.wood, 1);
        assert_eq!(players[1].supply.clay, 0);
        assert_eq!(players[1].supply.reed, 1);
    }

    /// Building a major improvement that does NOT convert a building resource
    /// to food (Well) grants E144 nothing: the printed card triggers per build
    /// of a converting card, not per build in general.
    #[test]
    fn e144_wares_salesman_ignores_non_converter_major_build() {
        let mut game = e144_major_build_game();
        game.apply(crate::engine::Action {
            space: Space::MajorImprovement,
            detail: crate::engine::Detail::Buy {
                improvement: crate::model::Improvement::Well,
                instant_bake: 0,
            },
        })
        .expect("non-converter build should resolve");
        let p1 = &game.public.players[1];
        assert_eq!(p1.supply.wood, 0);
        assert_eq!(p1.supply.clay, 0);
        assert_eq!(p1.supply.reed, 0);
        assert_eq!(p1.supply.stone, 0);
    }

    /// The printed trigger set ("a card that converts building resources to
    /// food is played or built") against the BGA-qualifying cards defined on
    /// `main` (PR #953 candidate audit). PR #954's scan covered A108, C055,
    /// C139, D108, E153; the cards below were missing and are covered since
    /// this change. C054 露店 stays out of scope (PR #953's exclusion).
    #[test]
    fn e144_qualifying_converter_card_scan_matrix() {
        fn scan(id: &str) -> Vec<Good> {
            let definitions: Vec<crate::cards::CardDefinition> = [
                verified_band_a_cards(),
                verified_band_b_cards(),
                verified_b_afterworker_simple_cards(),
                verified_band_c_cards(),
                verified_band_d_cards(),
                verified_band_e_cards(),
            ]
            .concat();
            let card = definitions
                .iter()
                .find(|c| c.id == id)
                .unwrap_or_else(|| panic!("{id} missing from verified pools"));
            crate::card_events::building_resources_converted_to_food_by_card(card)
        }
        // Coverage gap fixed here (shape effect -> one building resource).
        assert_eq!(scan("A034"), vec![Good::Wood]); // 剪定ばさみ
        assert_eq!(scan("A138"), vec![Good::Wood]); // 建築用品店
        assert_eq!(scan("B053"), vec![Good::Wood, Good::Stone]); // 林業局
        assert_eq!(scan("B109"), vec![Good::Wood]); // 屋根ふき職人
        assert_eq!(scan("D046"), vec![Good::Reed]); // 葦細工師
                                                    // Already covered by PR #954's scan (kept as a matrix guard).
        assert_eq!(scan("A108"), vec![Good::Wood]); // 建築資材置き場
        assert_eq!(scan("C055"), vec![Good::Wood, Good::Clay, Good::Stone]); // 救貧院
        assert_eq!(scan("C139"), vec![Good::Reed]); // 葦採取
        assert_eq!(scan("D108"), vec![Good::Stone]); // 石切所
        assert_eq!(scan("E153"), vec![Good::Stone]); // 石工
                                                     // A non-converter card scans empty (scope boundary; C054 露店's
                                                     // exclusion per PR #953 is the same kind of boundary).
        assert!(scan("E144").is_empty());
    }

    // E082 不当利得 (Profiteering) tests
    // Spec: E082-on-play-food / E082-exchange-on-day-laborer

    /// Two-player game with E082 in seat 0's hand plus filler cards so the
    /// deal validation passes (7 minors + 7 occupations per seat).
    fn e082_test_game() -> crate::model::Game {
        let mut definitions: Vec<_> = verified_band_e_cards()
            .into_iter()
            .filter(|c| c.id == "E082")
            .collect();
        let mut seat0_hand = vec!["E082".to_owned()];
        let mut seat1_hand = Vec::new();
        for i in 0..13 {
            let id = format!("M_E082_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 6 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        for i in 0..14 {
            let id = format!("O_E082_{i}");
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.clone(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            if i < 7 {
                seat0_hand.push(id);
            } else {
                seat1_hand.push(id);
            }
        }
        crate::model::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 2,
                seed: 7,
                ..crate::model::Config::default()
            },
            CardSet { definitions },
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap()
    }

    /// E082 definition pins, and the contract's `E082-on-play-food` case
    /// through the real engine play path: playing the card grants 1 food and
    /// makes the post-Day-Laborer exchange rule active for the owner.
    #[test]
    fn e082_on_play_grants_one_food_and_registers_the_exchange_rule() {
        use crate::engine::{Action, Detail};
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E082").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }]
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

        let mut game = e082_test_game();
        let base_food = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E082".into(),
            },
        })
        .unwrap();
        // On play: +1 food (MeetingPlace holds no food in round 1).
        assert_eq!(game.public.players[0].supply.food, base_food + 1);
        // The card stays in the played area (no pass-left printed).
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E082"));
        // The canonical Profiteering exchange rule is registered exactly once.
        assert_eq!(
            game.public.players[0]
                .special_ops
                .post_space_building_exchanges,
            vec![
                crate::card_special_ops::PostSpaceBuildingResourceExchangeRule::profiteering_e082()
            ]
        );
        // The opponent has no rule: the exchange is owner-only.
        assert!(game.public.players[1]
            .special_ops
            .post_space_building_exchanges
            .is_empty());
    }

    /// Contract's `E082-exchange-on-day-laborer` case through the real
    /// engine: after the owner uses Day Laborer, they may exchange 1 clay
    /// for 1 wood via the special-ops API (`clay 1 -> clay 0 / wood 1`).
    #[test]
    fn e082_exchange_after_day_laborer_swaps_one_building_resource() {
        use crate::card_special_ops::BuildingResourceExchangeChoice;
        use crate::engine::{Action, Detail};

        let mut game = e082_test_game();
        // Seat 0 plays E082 (no printed cost; MeetingPlace holds no food in round 1).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E082".into(),
            },
        })
        .unwrap();
        // Opponent acts so the turn comes back to seat 0 (Grain Seeds pays
        // no food, so the seat-0 supplies stay exact).
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
        // Seat 0 uses Day Laborer (+2 food), then exchanges 1 clay for 1 wood.
        game.public.players[0].supply.clay = 1;
        let food_before_laborer = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before_laborer + 2);
        let applied = game
            .apply_post_space_building_exchanges(
                0,
                Space::DayLaborer,
                &[BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Clay,
                    receive: Good::Wood,
                }],
            )
            .unwrap();
        assert_eq!(applied.len(), 1);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);

        // Without the rule the exchange is refused and nothing changes.
        assert!(game
            .apply_post_space_building_exchanges(
                1,
                Space::DayLaborer,
                &[BuildingResourceExchangeChoice {
                    card_id: "E082".into(),
                    give: Good::Clay,
                    receive: Good::Wood,
                }],
            )
            .is_err());
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);
    }

    // E094 預言者 (Prophet): the definition matches the printed spec —
    // free occupation, 0 points, played area, prereq + mandatory normal-
    // cost renovation + optional normal-cost fence grant — and the card
    // stays out of the A/B two-player preset.
    #[test]
    fn e094_definition_matches_the_printed_spec_and_stays_out_of_the_preset() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E094").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(card.effects.len(), 3, "prerequisite + renovation + fences");
        assert!(matches!(card.effects[1], CardEffect::OnPlayRenovate { .. }));
        assert!(matches!(card.effects[2], CardEffect::OnPlayBuildFences));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E094").is_none(),
            "E094 must stay out of the A/B two-player preset"
        );
    }

    // E159 老いた守銭奴 (Old Miser): definition matches the printed spec —
    // 4-player-only occupation, 0 cost, 0 points; each family member needs
    // 1 less food in the feeding phase (adults 2→1, newborns 1→0); family
    // members score 2 points each instead of 3 (data/bga-card-specs/E159.json).
    #[test]
    fn e159_definition_matches_printed_text_and_is_four_player_only() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let card = set.definition("E159").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        // The leading MinimumPlayers(4) prerequisite is what makes
        // `merge_card_variants` derive pool eligibility {4} (A155/B153
        // pattern), keeping E159 out of the 2/3-player pools while the
        // ledger eligibility columns stay `unknown`.
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                }
            )
        });
        assert!(has_min_players, "E159 must lead with MinimumPlayers(4)");
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Passive {
                rule: PassiveRule::FeedingDiscountPerPerson(1)
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::FamilyWorthTwoInsteadOfThree
            }
        )));
        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("E159").is_none(),
            "E159 must stay out of the A/B two-player preset"
        );
    }

    #[test]
    fn e159_pool_eligibility_is_four_players_only() {
        let registry = crate::registry::build_default_registry().unwrap();
        let id = registry.card_id("E159").unwrap();
        for players in 2..=4 {
            let pool = crate::registry::CardPool::new(&registry, players);
            assert_eq!(
                pool.eligible().contains(&id),
                players == 4,
                "E159 eligibility at {players} players"
            );
        }
    }

    #[test]
    fn e159_on_play_accumulates_the_feeding_discount() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("E159".into());
        apply_on_play_effects(&set, &mut p, "E159").expect("E159 applies");
        assert_eq!(p.feeding_discount_per_person, 1);
    }

    #[test]
    fn e159_family_scores_two_points_each_at_end_game() {
        let set = CardSet {
            definitions: verified_band_e_cards(),
        };
        let mut p = Player::new(0, 0);
        p.family = 4;
        p.played_cards.push("E159".into());
        // Standard family category stays 3/person (12); the -family delta
        // lands in `card_bonus`, netting 2 points per family member. It is
        // never a negative-points category (C135 interplay).
        assert_eq!(end_game_bonus(&set, &p), -4);
        let sc = crate::score::score_with_cards(&p, &set);
        assert_eq!(sc.categories["family"], 12);
        assert_eq!(sc.categories["card_bonus"], -4);
        // A cardless player keeps the standard 3 points per family member.
        let mut plain = Player::new(1, 0);
        plain.family = 4;
        assert_eq!(end_game_bonus(&set, &plain), 0);
        assert_eq!(
            crate::score::score_with_cards(&plain, &set).categories["family"],
            12
        );
    }
}
