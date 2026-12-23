//! E-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, AllPlayerScoreBonusRule, CardDefinition,
    CardEffect, CardKind, CardRequirement, FeedingExchangeOption, HarvestFieldRule, PassiveRule,
    ScoreBonusRule,
};
use crate::model::{Animal, Crop, Good, House, Space};

/// E146 転売人 (Reseller): occupation, no play cost, 0 points. Once this
/// game, immediately after playing or building an improvement, the owner
/// may gain that improvement's printed cost from the general supply (BGA
/// card wiki E146 and compendium v4.1). The typed
/// effect carries no fields: the offered goods are derived at trigger time
/// from the triggering improvement's printed cost, with grain, vegetable
/// and animal components withheld while their printed-cost handling stays
/// unresolved in the spec record (PR #859); the once-per-game use is held
/// in the per-game card-use ledger at offer time. No player-count
/// prerequisite: the ledger eligibility is unknown (kept out of the
/// two-player preset like the rest of band E).
pub fn e146_reseller() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E146".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterImprovementGainPrintedCost],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// E149 真夜中の柵作り (Midnight Fencer): no-cost, 0 VP occupation.
/// At the start of the final harvest (round 14 only), the owner may once per
/// game take up to 2 unbuilt fence materials from each other player and
/// immediately build them on their own farmyard at no cost; the farmyard may
/// exceed the 15-fence limit (spec: data/bga-card-specs/E149.json).
pub fn e149_midnight_fencer() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E149".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestStartTakeUnbuiltFencesAndBuild {
            max_per_other_player: 2,
            allow_over_15_fences: true,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// E148 怠け者 (Lazybones): 4+ player occupation, no cost, 0 VP.
/// On play, place unbuilt stables from personal supply onto any subset of
/// Grain Seeds, Farmland, Day Laborer, and Farm Expansion; while reserved they
/// cannot be built elsewhere, and when another player uses one of those spaces
/// the owner immediately places that stable onto their farm for free (or
/// returns it to their unbuilt supply if no legal site exists).
pub fn e148_lazybones() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E148".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::LazybonesReserveStables {
                spaces: vec![
                    Space::GrainSeeds,
                    Space::Farmland,
                    Space::DayLaborer,
                    Space::FarmExpansion,
                ],
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// E-deck 3+/4+ player cards gated by table size so `verified_band_e_cards()`
/// and 2/3-player pools never project a 4-player-only card to empty effects.
pub fn verified_band_e_high_count_cards(players: usize) -> Vec<CardDefinition> {
    let mut cards = Vec::new();
    if players >= 4 {
        cards.push(e148_lazybones());
    }
    cards
}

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
        e146_reseller(),
        e149_midnight_fencer(),
        // E013 Stone House Reconstruction: one stone to play, one printed point.
        CardDefinition {
            use_limit: None,
            id: "E013".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: 1,
            effects: vec![CardEffect::Anytime(super::AnytimeSpec {
                allowed_windows: vec![
                    super::AnytimeWindowKind::OwnTurnBeforeWork,
                    super::AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: super::AnytimeFrequency::Unlimited,
                commit_boundary: super::CommitBoundary::HardCommitImmediate,
                triggers_downstream: true,
                action: super::AnytimeActionKind::RenovateClayToStone,
            })],
            post_play: super::PostPlayDestination::PlayedArea,
        },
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
        // E166 肉焼き名人 (Roastmaster): four-player-only (Consul Dirigens
        // card numbers 148–168). After using Fishing or Traveling Players
        // with at least 1 food on the space before collection, the
        // owner may move 1 food from that action's gain to the paired space and
        // gain 1 cattle. The existing optional spend-for-animal event provides
        // the choice; its E166-specific resolution returns the food to the
        // opposite accumulation instead of the used space (see worker.rs).
        CardDefinition {
            use_limit: None,
            id: "E166".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                // The revised rules restrict numbered cards 148–168 to the
                // four-player game; E166 therefore belongs in that pool only.
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::TravelingPlayers,
                    give: Good::Food,
                    give_amount: 1,
                    animal: Animal::Cattle,
                    animal_amount: 1,
                },
                CardEffect::AfterWorkerSpendAnimalExchange {
                    space: Space::Fishing,
                    give: Good::Food,
                    give_amount: 1,
                    animal: Animal::Cattle,
                    animal_amount: 1,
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
        // including a growth provided by another card (spec cases
        // E113-vegetable-on-family-growth / E113-multiple-family-growth /
        // E113-not-triggered-on-other-spaces). The mandatory reward settles
        // on the actual family increase, not on the action space used.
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
        // E037 牛の頭骨 (Ox Skull): minor improvement, no cost, prerequisite
        // 1 cattle, 0 printed points. When played, gain 1 food (English card
        // text / Compendium v4.1; the Japanese wiki summary omitted it). At
        // final scoring, if the owner has no cattle, gain 3 bonus points.
        // Spec: data/bga-card-specs/E037.json (bga_checked 2026-11-09).
        CardDefinition {
            use_limit: None,
            id: "E037".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Cattle,
                        number: 1,
                    },
                },
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::NoCattle,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E006 再集計 (Recount): cost 0; on play, for each of wood/clay/
        // E037 牛の頭骨 (Ox Skull): minor improvement, no cost, prerequisite
        // 1 cattle, 0 printed points. When played, gain 1 food (English card
        // text / Compendium v4.1; the Japanese wiki summary omitted it). At
        // final scoring, if the owner has no cattle, gain 3 bonus points.
        // Spec: data/bga-card-specs/E037.json (bga_checked 2026-11-09).
        CardDefinition {
            use_limit: None,
            id: "E037".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumAnimals {
                        animal: Animal::Cattle,
                        number: 1,
                    },
                },
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::NoCattle,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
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
        // E072 アーティチョーク畑 (Artichoke Field): cost 1 wood, prerequisite
        // 2 occupations, 1 printed point. The played card itself IS one field
        // (spec `data/bga-card-specs/E072.json` `card_as_field`: counts/plants
        // as 1, any crop, normal sow/harvest stack sizes), and each harvest
        // field phase that harvests at least 1 good from this card grants
        // exactly 1 food (`harvested_this_card_at_least` n=1, flat — more
        // goods never grant more food). The field registration and the
        // harvest grant are wired in the engine (see
        // `card_zones::play_from_hand_in_round` and
        // `harvest::Game::harvest_fields`) because the shared `card_field`
        // infrastructure has no `CardEffect` vocabulary yet; the hooks key on
        // this card id, exactly like the D126 inline harvest hook.
        CardDefinition {
            use_limit: None,
            id: "E072".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 1,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            }],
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
        // E026 日時計 (Sundial): minor improvement, 1 wood, 0 points. In
        // rounds 7 and 9, at the end of the work phase, the owner MAY
        // perform a full sow action (up to 2 plantings + baking) without
        // placing a person — harvest rounds included, the crops land BEFORE
        // the feeding (spec data/bga-card-specs/E026.json / builder table /
        // ledger card_text: 「ラウンド7と9の労働フェイズの終わりに、人物を
        // 配置せずに「種をまく」アクションを行うことができる」). The round
        // window is the SET {7, 9} — never the closed range 7..=9.
        // No player-count prerequisite: the spec carries none and the ledger
        // eligibility is unknown (kept out of the two-player preset like the
        // rest of band E). Ported from PR #919's end-of-work-phase chapter;
        // the optional accept/decline offer is Issue #2700 (until then the
        // effect resolves as the printed decline).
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
        // E132 野菜愛好家: spend one stock pair to feed, or up to three
        // remaining pairs in the separate final-scoring window.
        CardDefinition {
            use_limit: None,
            id: "E132".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Grain, 1), (Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 6,
                        receive_points: 0,
                        receive_animal: false,
                    }],
                },
                CardEffect::HarvestFinalBonusExchange {
                    rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule {
                        card_id: "E132".into(),
                        phase: crate::bonus_scoring_ops::HarvestBonusPhase::AfterFinalHarvest,
                        cost_per_exchange: vec![(Good::Grain, 1), (Good::Vegetable, 1)],
                        points_per_exchange: 2,
                        cap: crate::bonus_scoring_ops::HarvestExchangeCap::Fixed(3),
                        max_play_round: None,
                        other_players_gain: None,
                        require_any_player_improvement: None,
                    },
                },
            ],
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
        // 1 point. Ignore occupation by others on both Wish for Children spaces.
        // The shared Sleeping Corner rule enables Urgent Wish as well; keep the
        // E021 rule for its existing Basic Wish occupancy-ledger behavior.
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
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::SleepingCornerWishForChildren,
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
        // voluntary discard rule is enforced at the free-action boundary;
        // it does not restrict normal payments or exchanges.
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
        // E028 しおり (Bookmark): mark exactly three rounds ahead. At that
        // round's start the owner may play one occupation for free; the
        // occupation's printed cost and prerequisites still apply.
        CardDefinition {
            id: "E028".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: crate::cards::RoundSpaceTargets::Offsets(vec![3]),
                payloads: vec![crate::model::RoundSpacePayload::Marker],
                action: Some(crate::model::RoundSpaceAction::ChooseAction {
                    options: vec![crate::model::RoundSpaceGrantedAction::FreeOccupation],
                }),
                from_supply: false,
            }],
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
        // `decision_owner: owner`). Preserves main's full OnPlayRenovate +
        // OnPlayBuildFences implementation (data/bga-card-specs/E094.json).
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
        // E115 種の下僕 (Seed Servant): occupation, no cost, 0 points.
        // Each time the owner uses Grain Seeds, gain a Bake Bread action;
        // each time the owner uses Vegetable Seeds, gain a Sow action
        // (spec `grant_action`, `optional: true`, `every_use`). Grain
        // Utilization is a different space and never triggers it. Source:
        // BGA Agricola card wiki (https://agricola.cloudfree.jp/?p=2638),
        // recorded in data/bga-card-specs/E115.json. Kept out of the A/B
        // two-player preset like the other band-E cards; player-count
        // eligibility stays as recorded in the ledger (unknown), and the
        // review gate keeps the card out of official pools.
        CardDefinition {
            use_limit: None,
            id: "E115".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::GrantActionAfterSpace {
                    spaces: vec![Space::GrainSeeds],
                    action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
                    optional: true,
                },
                CardEffect::GrantActionAfterSpace {
                    spaces: vec![Space::VegetableSeeds],
                    action: crate::turn_flow_ops::GrantedActionKind::Sow,
                    optional: true,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E015 釘入れかご (Nail Basket): minor improvement, cost 1 reed,
        // 1 printed point. Each time the owner uses a wood accumulation
        // space (spec selector `any_wood_accumulation` = Forest / Copse /
        // Grove, docs/bga-card-effect-vocabulary.md V03), the owner may
        // place 1 stone from their supply onto that space (for the next
        // player to take; spec `spend_resource` `return_to:
        // accumulation_space`) and take a Build Fences action (spec
        // `grant_action build_fences`, `optional: true`, `every_use`).
        // Source: BGA Agricola card wiki (https://agricola.cloudfree.jp/?p=2738),
        // recorded in data/bga-card-specs/E015.json. The offer, the
        // accept/decline decision and the stone+fencing body all run
        // through the normal after-worker dispatcher (Issue #2263);
        // player-count eligibility stays as recorded in the ledger
        // (unknown), and the review gate keeps the card out of official
        // pools.
        CardDefinition {
            use_limit: None,
            id: "E015".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerSpacePlaceStoneBuildFences {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "E152".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundPlaceFoodAndPlayMinor {
                space: Space::TravelingPlayers,
                food_amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E112 穀物泥棒 (Grain Thief): occupation, no cost, 0 points, no
        // CardEffect. The printed rule (ledger card_text: 「小麦畑から収穫をし
        // ようとするたびに、小麦をその畑に残して共通のストックから小麦1を得る
        // ことができる。」) is resolved entirely through the harvest field
        // phase: the owner picks standing grain fields via
        // `FeedingPlan::e112_leave_crop_fields`, each selected field keeps its
        // grain token and grants 1 grain from the general supply instead
        // (data/bga-card-specs/E112.json, per-field granularity confirmed by
        // BGA bug #100442).
        CardDefinition {
            use_limit: None,
            id: "E112".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E078 手品 (Sleight of Hand): minor improvement, no cost, 0 points.
        // Prereq: at least 3 played occupations. On play, optionally exchange
        // up to 4 building resources 1:1 into other building resources.
        // Implemented in `on_play_immediate_batch_ops::apply_e078_sleight_of_hand`.
        CardDefinition {
            use_limit: None,
            id: "E078".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayImmediateAction {
                    kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::E078SleightOfHand,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E106 急ぎの売り手 (Hasty Seller): occupation, no cost, 0 points.
        // On play, optionally sell up to `family` building resources for food
        // (Wood/Clay -> 2 Food, Reed/Stone -> 3 Food).
        // Implemented in `on_play_immediate_batch_ops::apply_e106_hasty_seller`.
        CardDefinition {
            use_limit: None,
            id: "E106".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::E106HastySeller,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E127 勤勉な農夫 (Diligent Farmer): occupation, no cost, 0 points.
        // On play, if at least 3 scoring categories are at maximum 4 points,
        // build 1 free room (adjacent to existing room).
        // Implemented in `on_play_immediate_batch_ops::apply_e127_diligent_farmer`.
        CardDefinition {
            use_limit: None,
            id: "E127".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::E127DiligentFarmerFreeRoom,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // E161 パン職人の長老 (Elder Baker): owner-only action space granting 3 grain;
        // passive ability to build Stone Oven major improvement via Minor Improvement action.
        CardDefinition {
            use_limit: None,
            id: "E161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

// Keep the tier-2 representative doctest visible to Cargo's literal filter;
// the same target-specific file supplies ordinary integration tests under cfg(test).
#[cfg(doc)]
#[path = "../../tests/tier-2.rs"]
mod tier_2;

#[cfg(test)]
#[path = "band_e_tests.rs"]
mod band_e_tests;

#[cfg(test)]
#[path = "e148_lazybones_tests.rs"]
mod e148_lazybones_tests;
