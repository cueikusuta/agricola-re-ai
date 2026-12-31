use super::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PlayCostAtom, PlayCostExpr,
    PostPlayDestination, RoundStartCardCondition,
};
use crate::model::{Good, Space};

/// B-deck counter cards (B019, B021, B048, B055)
pub fn verified_band_b_counter_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    vec![
        // B019 突き鋤 (Moldboard Plow) moved to src/cards/per_card/b019.rs
        // (Issue #2760): a second `id: "B019"` literal here would be a
        // duplicate definition site. build.rs collects the per-card file
        // into all_per_card_definitions(), which verified_band_a_cards()
        // chains for non-C ids, so the default registry keeps registering
        // B019 exactly once. The extra-plow handler and pending-resume
        // vocabulary stay in card_events / model for the same behaviour.
        // B021 干し草小屋 (Hayloft Barn): place 4 food on card; each time you store
        // 1+ grain, gain 1 food from card; when food reaches 0, gain
        // "Family Growth without room" action (CardEmptyTrigger).
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "B021".to_owned(),
            kind: minor,
            // Printed cost per spec `play.cost` (wood 3) and the ledger `cost`
            // column (wood:3): three wood, no reed. The former reed 1 + wood 2
            // definition disagreed with the printed body (hard finding
            // `cost-differs-from-spec`) and was corrected here.
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: super::CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Food,
                    amount: 4,
                },
                // Positive stock receipts drive the transfer and empty trigger
                // through card_events::react_to_stock_receipt, not a space-use proxy.
            ],
        },
        // B048 森の石 (Forest Stone): 1 printed point, prerequisite 1 occupation,
        // OR play cost 2 wood / 1 stone (spec `play.cost_expr` V08 one_of, so
        // no separate base cost). On play place 2 food on card; each use of a
        // wood accumulation space moves 1 food from card to supply; each use
        // of a stone accumulation space places 2 food on card.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "B048".to_owned(),
            kind: minor,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::PlayCost {
                    expr: PlayCostExpr::OneOf {
                        options: vec![
                            PlayCostExpr::Item {
                                item: PlayCostAtom::Good {
                                    good: Good::Wood,
                                    amount: 2,
                                },
                            },
                            PlayCostExpr::Item {
                                item: PlayCostAtom::Good {
                                    good: Good::Stone,
                                    amount: 1,
                                },
                            },
                        ],
                    },
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Forest,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Copse,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Grove,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::WesternQuarry,
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::EasternQuarry,
                    good: Good::Food,
                    amount: 2,
                },
            ],
        },
        // B055 整備保証 (Maintenance Premium): place 3 food on card; each use of
        // wood accumulation space gains 1 food from card; each renovation
        // restocks food on card to 3.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "B055".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: super::CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Food,
                    amount: 3,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Forest,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Copse,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGainFromCard {
                    space: Space::Grove,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterRenovationRestockCard {
                    good: Good::Food,
                    refill_to: 3,
                },
            ],
        },
    ]
}

/// C-deck counter cards (C019, C075, C115, C120, C148)
pub fn verified_band_c_counter_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        // C019 耕運鋤 (Swing Plow): place 4 field tiles on card; each use of
        // Farmland action may plow up to 2 additional fields from here.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "C019".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: super::CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 4 },
                CardEffect::AfterWorkerPlowExtraFromCard {
                    space: Space::Farmland,
                    max: 2,
                },
            ],
        },
        // C075 薪 (Firewood): each round's Return Home phase, place 1 wood on card;
        // when building Fireplace, Cooking Hearth, or Kiln, move up to 4 wood
        // from card to supply before building.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "C075".to_owned(),
            kind: minor,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::ReturningHomePlaceOnCard {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::BeforeCookingImprovementMoveFromCard { max: 4 },
            ],
        },
        // C115 種まき人 (Sower): each time you build a major improvement, place
        // 1 reed on card from supply; anytime you may move that reed to your
        // supply OR exchange it for a Sow action. The forced placement is the
        // first effect; the two printed "anytime" powers are the V10 anytime
        // effects below (counter reed -> supply, or counter reed -> granted
        // Sow action through `p.granted_actions`).
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "C115".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterMajorImprovementPlaceOnCard {
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::Anytime(crate::cards::AnytimeSpec {
                    allowed_windows: vec![
                        crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                        crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                        crate::cards::AnytimeWindowKind::OtherPlayerTurn,
                    ],
                    frequency: crate::cards::AnytimeFrequency::Unlimited,
                    commit_boundary: crate::cards::CommitBoundary::ReversibleUntilBarrier,
                    triggers_downstream: false,
                    action: crate::cards::AnytimeActionKind::TakeCardCounterToSupply {
                        good: Good::Reed,
                    },
                }),
                CardEffect::Anytime(crate::cards::AnytimeSpec {
                    allowed_windows: vec![
                        crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                        crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                        crate::cards::AnytimeWindowKind::OtherPlayerTurn,
                    ],
                    frequency: crate::cards::AnytimeFrequency::Unlimited,
                    commit_boundary: crate::cards::CommitBoundary::ReversibleUntilBarrier,
                    triggers_downstream: false,
                    action: crate::cards::AnytimeActionKind::GrantCardCounterForSow {
                        good: Good::Reed,
                        cost: 1,
                    },
                }),
            ],
        },
        // C120 農作業従事者 (Agricultural Labourer): place 8 clay on card; each
        // time you store grain, gain 1 clay from card.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "C120".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![(Good::Food, 1)],
            points: 0,
            // The receipt hook in card_events::counters settles each grain
            // credited to supply, not the act of sowing.
            effects: vec![CardEffect::OnPlayPlaceOnCard {
                good: Good::Clay,
                amount: 8,
            }],
        },
        // C148 泥だらけの入居者 (Mud Wallower): each use of accumulation space,
        // place 1 clay on card from supply; when clay on card reaches 4,
        // immediately exchange for 1 boar on card (CardThresholdTrigger).
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "C148".to_owned(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::ClayPit,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Hollow,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::WesternQuarry,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::EasternQuarry,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Forest,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Copse,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Grove,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::ReedBank,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Fishing,
                    good: Good::Clay,
                    amount: 1,
                },
                CardEffect::CardThresholdTrigger {
                    good: Good::Clay,
                    threshold: 4,
                    // "4になったらすぐにこの上で飼える猪1と交換": the four clay
                    // leave the card and one boar takes their place on it.
                    effect: Box::new(CardEffect::ExchangeCardCounterForBoarOnCard {
                        good: Good::Clay,
                    }),
                },
            ],
        },
    ]
}

/// D-deck counter cards (D118, D158)
pub fn verified_band_d_counter_cards() -> Vec<CardDefinition> {
    let occupation = CardKind::Occupation;
    vec![
        // D118 唐変木 (Bonehead): on play place 6 wood on card; each time you play
        // a card (including this), gain 1 wood from card.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "D118".to_owned(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Wood,
                    amount: 6,
                },
                CardEffect::AfterCardPlayGainFromCard {
                    good: Good::Wood,
                    amount: 1,
                },
            ],
        },
        // D158 マメな会計士 (Bean Counter): rounds 1-8, each action space use places
        // 1 food on card; when food reaches 3, move all to supply (CardThresholdTrigger).
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "D158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterAnyWorkerPlaceOnCard {
                    good: Good::Food,
                    amount: 1,
                    until_round: Some(8),
                },
                CardEffect::CardThresholdTrigger {
                    good: Good::Food,
                    threshold: 3,
                    effect: Box::new(CardEffect::MoveAllCardCounterToSupply { good: Good::Food }),
                },
            ],
        },
    ]
}

/// E-deck counter cards (E027, E031, E038, E051, E052, E056, E074, E110, E162)
pub fn verified_band_e_counter_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    let occupation = CardKind::Occupation;
    vec![
        // E027 貯金箱 (Piggy Bank): each Work Phase end, may place 1 food on card;
        // anytime, discard 6 food from card to build 1 major improvement for free.
        // NOTE: the optional placement auto-resolves as a placement (the engine
        // has no player-decision hook at this site); the "anytime" free build is
        // modeled at the printed purchase trigger, discarding 6 food from the
        // card to take the cheapest available major improvement for free.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E027".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterHarvestPlaceOnCard {
                    good: Good::Food,
                    amount: 1,
                    optional: true,
                },
                CardEffect::MajorImprovementFreeFromCard { food_amount: 6 },
            ],
        },
        // E031 室内装飾品 (Upholstery): after playing this, each time you play/build
        // an improvement, may place 1 reed on card for 1 bonus point (max = rooms).
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E031".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterAnyImprovementPlaceOnCard {
                good: Good::Reed,
                amount: 1,
                points_per: 1,
            }],
        },
        // E038 釣竿集め (Rod Collection): prerequisite 3 occupations; each Fishing
        // action, may place up to 2 wood on card; scoring: 1 point per wood except
        // 1st, 4th, 7th, 10th; 1 printed point.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E038".to_owned(),
            kind: minor,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: super::CardRequirement::MinimumOccupations(3),
                },
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Fishing,
                    good: Good::Wood,
                    amount: 2,
                },
                CardEffect::EndGameScoreFromCard {
                    good: Good::Wood,
                    exclude_counts: vec![1, 4, 7, 10],
                    points_per: 1,
                },
            ],
        },
        // E051 鯨油 (Whale Oil): each Fishing, place 1 food on the card from general supply;
        // before paying to play an occupation, gain that much food without removing counters.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E051".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerPlaceOnCard {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: super::PassiveRule::BeforeOccupationCostCopyFoodCounter,
                },
            ],
        },
        // E052 小部屋 (Cubbyhole): cost 1 reed + (1 wood OR 1 clay), 1 printed
        // point; each room built, place 1 food per room on card; each Feeding
        // Phase, gain food equal to food on card.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E052".to_owned(),
            kind: minor,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 1)], vec![(Good::Clay, 1)]],
                },
                CardEffect::AfterRoomBuildPlaceOnCard {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::FeedingPhaseGainFromCard { good: Good::Food },
            ],
        },
        // E056 ローマ土器 (Roman Pot): place 4 food on card from supply; each Work
        // Phase start, if last in turn order, move 1 food from card to supply.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E056".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnCard {
                    good: Good::Food,
                    amount: 4,
                },
                CardEffect::StartRoundGainFromCard {
                    good: Good::Food,
                    amount: 1,
                    condition: RoundStartCardCondition::LastInTurnOrder,
                },
            ],
        },
        // E074 トネリコの木 (Ash Trees): on play, place 5 fences from your supply
        // on card; when building fences, fences from card are free.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E074".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumSownFields(2),
                },
                CardEffect::OnPlayPlaceFencesOnCard { amount: 5 },
                CardEffect::BuildFenceFreeFromCard { max: 5 },
            ],
        },
        // E110 歯医者 (Dentist): each Harvest start, may place 1 wood from supply on
        // card; each Feeding Phase, gain 1 food per wood on card.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E110".to_owned(),
            kind: occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterHarvestPlaceOnCard {
                    good: Good::Wood,
                    amount: 1,
                    optional: true,
                },
                CardEffect::FeedingPhaseGainPerCardCounter {
                    from: Good::Wood,
                    to: Good::Food,
                },
            ],
        },
        // E162 起業家 (Entrepreneur): each round start, may move 1 food to card OR
        // discard 1 food from card; if either done, gain 1 building resource type
        // not currently held.
        CardDefinition {
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
            id: "E162".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundCardChoice {
                food_move_amount: 1,
                food_discard_amount: 1,
            }],
        },
    ]
}
