//! B-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, AllPlayerScoreBonusRule, CardDefinition,
    CardEffect, CardKind, CardRequirement, CountKind, HarvestFieldRule, PostPlayDestination,
    RenovateCost, ScoreBonusRule,
};
use crate::model::{Animal, Good, House, Improvement, Space};

use crate::scoring_and_pair_ops::FieldCaretakerTier;

// PlayOccupationChoice indexes these tiers. Plain play declines the exchange.
pub(crate) const B141_TIERS: [FieldCaretakerTier; 3] = [
    FieldCaretakerTier::Clay0ForGrain1,
    FieldCaretakerTier::Clay1ForGrain2,
    FieldCaretakerTier::Clay3ForGrain3,
];

/// B-deck band cards with typed effects (BGA Agricola card wiki;
/// B122 p=3135, B142 p=3207, B144 p=3113). Kept out of the A/B two-player
/// preset, same as the C/D/E band pools.
///
/// Chapter 1 (restack session 2026-11-23: `on_play` simple gains) adds cards
/// whose printed on-play effect is a single constant `gain_resource` step,
/// modelled with the existing `CardEffect::OnPlayGain` variant. The ch01
/// remaining-effect follow-up (PR t_1b68f6a4) wires their other triggers:
/// B054's after_sow per-stable gain, B117's after_work_phase conditional gain,
/// B151's passive occupancy rule and B160's end_of_work_phase gain now ride
/// dedicated new variants/EventKinds appended at the enum tails. Because
/// every built-in review entry is fail-closed `unverified`, no pool gate
/// admits these cards until official eligibility is recorded; the
/// experimental pool only ever grants the wired effects.
pub fn verified_band_b_cards() -> Vec<CardDefinition> {
    let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
        space,
        good,
        amount,
    };
    vec![
        // B141 畑の世話人. The engine pays for the chosen gain on play.
        CardDefinition {
            use_limit: None,
            id: "B141".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayChoiceGain {
                options: B141_TIERS
                    .iter()
                    .map(|tier| super::ChoiceGainOption {
                        good: Good::Grain,
                        amount: tier.grain_gain(),
                        per_animal: None,
                    })
                    .collect(),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B113 苗床の管理人. The two gains cost 1/3 food respectively.
        // Plain occupation play declines both. The zone move grants the field.
        CardDefinition {
            use_limit: None,
            id: "B113".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayChoiceGain {
                options: vec![
                    super::ChoiceGainOption {
                        good: Good::Grain,
                        amount: 1,
                        per_animal: None,
                    },
                    super::ChoiceGainOption {
                        good: Good::Vegetable,
                        amount: 1,
                        per_animal: None,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B103 畑の取引人 (Field Merchant): occupation, no cost, 0 points.
        // On play gain 1 wood and 1 reed (OnPlayGain x2, existing vocabulary).
        // The decline half (declining a Minor/Major improvement action gives
        // 1 food / 1 vegetable) is NOT an effect here: it is the owner-side
        // `DeclineImprovementGrantRule::field_merchant_b103` registered on play
        // (`register_played_card_special_ops`) and applied by the engine when
        // the owner declines the Major Improvement / Meeting Place action.
        // The engine gates that grant on the hash-visible `played_cards` fact
        // (`engine::work::b103_owner`), because `special_ops` is excluded from
        // the LOG_VERSION=5 state hash and cannot gate a supply gain without
        // breaking replay determinism (#2691/#2715).
        // Spec: data/bga-card-specs/B103.json; ledger row B103.
        CardDefinition {
            use_limit: None,
            id: "B103".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Reed,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B092 靴下編み (Little Stick Knitter): occupation, no cost, 0 points.
        // From round 5 on, each own use of the Sheep Market also grows the
        // family by one, if there is room. A021's
        // `AfterWorkerSpaceFamilyGrowth` has no round gate, so the definition
        // carries the `ActionTimingRule` instead. The rule is not dispatched
        // in real games yet: that wiring is split 2/2 of Issue #2197, and
        // `registry.rs` keeps the card out of deals until then.
        // Spec: data/bga-card-specs/B092.json; ledger row B092.
        CardDefinition {
            use_limit: None,
            id: "B092".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: super::PassiveRule::ActionTiming(
                    crate::action_timing_ops::ActionTimingRule::b092_little_stick_knitter(),
                ),
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B094".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StockProtectorFencing { wood: 2 }],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B111".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterRoomBuildPerRoomFoodPoints {
                house: House::Clay,
                food: 2,
                points: 1,
            }],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B166".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
                CardEffect::AfterWorkerOptionalBuySpecificAnimal {
                    space: Space::GrainSeeds,
                    animal: Animal::Cattle,
                    food_cost: 1,
                },
            ],
            post_play: super::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B036".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 4,
            effects: vec![CardEffect::PlayCostPerFamilyMember {
                goods: vec![(Good::Clay, 1), (Good::Food, 1)],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B164".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![2, 5, 8, 10]),
                    payloads: vec![crate::model::RoundSpacePayload::Animal {
                        animal: Animal::Sheep,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B158 森林地区管理 (District Manager), 4+: the owner has to
        // use both Forest and Grove during this same work phase.
        CardDefinition {
            use_limit: None,
            id: "B158".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces {
                    spaces: vec![Space::Forest, Space::Grove],
                    good: Good::Food,
                    amount: 5,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B104 夢羊病者 (Sheep Walker): only sheep already on the farm
        // may be traded. A boar must have a legal place after payment.
        CardDefinition {
            use_limit: None,
            id: "B104".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Anytime(super::AnytimeSpec {
                allowed_windows: vec![super::AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: super::AnytimeFrequency::Unlimited,
                commit_boundary: super::CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: super::AnytimeActionKind::ExchangeFarmAnimal(
                    crate::action_timing_ops::FarmAnimalExchangeRule::b104_sheep_exchange(),
                ),
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B079 荷揚げかご (Corf): cost 1 reed. Each time any player (owner
        // included) takes 3+ stone from a quarry, the owner gains 1 stone
        // from the general supply. Spec: data/bga-card-specs/B079.json.
        CardDefinition {
            use_limit: None,
            id: "B079".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![CardEffect::AfterAnyWorkerQuarryGain {
                min_taken: 3,
                good: Good::Stone,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B080 硬磁器 (Hard Porcelain): pay one clay to play. On the
        // owner's turn each exchange is a separate, repeatable free action.
        CardDefinition {
            use_limit: None,
            id: "B080".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1)],
            points: 0,
            effects: vec![CardEffect::Anytime(super::AnytimeSpec {
                allowed_windows: vec![super::AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: super::AnytimeFrequency::Unlimited,
                commit_boundary: super::CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: super::AnytimeActionKind::Exchange {
                    rates: crate::action_timing_ops::TieredAnytimeExchangeRule::b080_hard_porcelain()
                        .rates
                        .into_iter()
                        .map(|r| super::AnytimeExchangeRate {
                            cost: vec![(r.give_good, r.give_amount)],
                            gain: vec![(r.receive_good, r.receive_amount)],
                        })
                        .collect(),
                    allow_batch_quantity: false,
                },
            })],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B075 木工作業場 (Wood Workshop): one occupation, one clay.
        // The wood credit applies only to later improvement commitments.
        CardDefinition {
            use_limit: None,
            id: "B075".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::Passive {
                    rule: super::PassiveRule::BeforeImprovementCostGain { good: Good::Wood, amount: 1 },
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B122 鉱物学者 (Mineralogist): clay accumulation spaces (clay_pit, hollow)
        // grant 1 stone; stone accumulation spaces (western_quarry, eastern_quarry)
        // grant 1 clay. Available at all player counts.
        CardDefinition {
            use_limit: None,
            id: "B122".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                gain(Space::ClayPit, Good::Stone, 1),
                gain(Space::Hollow, Good::Stone, 1),
                gain(Space::WesternQuarry, Good::Clay, 1),
                gain(Space::EasternQuarry, Good::Clay, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B134 名家録の編纂者 (Housebook Master): after the owner renovates
        // to the stone house, the round decides the payout — rounds 1-11
        // grant 3 food and 3 bonus points, round 12 grants 2/2, round 13
        // grants 1/1, later rounds nothing. The stone-house renovation is a
        // once-per-game event by the wood->clay->stone ladder, so the rows
        // cannot repeat. Only available at 3+ players (spec eligibility
        // "2": "no" -> the B142/B144 MinimumPlayers(3) prerequisite).
        // Spec: data/bga-card-specs/B134.json (after_renovation × house_is
        // stone × round_in rows -> gain_resource food + gain_points).
        CardDefinition {
            use_limit: None,
            id: "B134".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                    min_round: 1,
                    max_round: 11,
                    food: 3,
                    points: 3,
                },
                CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                    min_round: 12,
                    max_round: 12,
                    food: 2,
                    points: 2,
                },
                CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                    min_round: 13,
                    max_round: 13,
                    food: 1,
                    points: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B142 八百屋 (Greengrocer): grain_seeds grants 1 vegetable.
        // Only available at 3+ players.
        CardDefinition {
            use_limit: None,
            id: "B142".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                gain(Space::GrainSeeds, Good::Vegetable, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B144 坑夫 (Collier): clay accumulation spaces (clay_pit, hollow) grant
        // 1 wood; clay_pit additionally grants 1 reed.
        // Only available at 3+ players.
        CardDefinition {
            use_limit: None,
            id: "B144".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                gain(Space::ClayPit, Good::Wood, 1),
                gain(Space::Hollow, Good::Wood, 1),
                gain(Space::ClayPit, Good::Reed, 1),
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B145 柴結び: choose independently after the discounts for each
        // room or renovation. No automatic payment and no supply mutation on play.
        CardDefinition {
            use_limit: None,
            id: "B145".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::ConstructionReedForWood,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B143 粘土守 (Clay Warden): on another player's Hollow use, each
        // non-actor owner gains clay 1; 3p -> +1 clay (clay 2 total), 4p ->
        // +1 food (clay 1 + food 1). Only available at 3+ players.
        CardDefinition {
            use_limit: None,
            id: "B143".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                    space: Space::Hollow,
                    base_good: Good::Clay,
                    base_amount: 1,
                    extra_3p_good: Good::Clay,
                    extra_3p_amount: 1,
                    extra_4p_good: Good::Food,
                    extra_4p_amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B006 採石場見学 (Excursion to the Quarry): cost 2 food; prerequisite:
        // at least 1 occupation played; on play gain 1 stone per family member,
        // then pass the card to the left neighbour's hand (spec
        // post_play.destination = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "B006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::FamilyMembers,
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // B007 賃金 (Wages): cost 0 (free); on play gain 2 food + 1 food per
        // controlled major improvement from the bottom row, including both ovens,
        // then pass the card to the left neighbour's hand (spec
        // post_play.destination = left_neighbor_hand).
        CardDefinition {
            use_limit: None,
            id: "B007".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::MajorImprovementsBottomRow,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::LeftNeighborHand,
        },
        // B037 大農場の称号 (Grange): minor improvement, no cost, 3 printed
        // points; on play the owner gains 1 food. Uses the existing
        // `OnPlayGain` variant only: no new effect variant, event kind or
        // saved field (agricola.cloudfree.jp ?p=3220 + /cardlist_en/, checked
        // 2026-11-09; data/bga-card-specs/B037.json).
        //
        // Hold (data/bga-card-specs/B037.json review.unresolved_fields, same
        // pattern as B007/C005): the spec's play prerequisites (field_count
        // n=6 + all_animal_types) are deliberately NOT enforced. The
        // `CardRequirement` vocabulary has no bare field-tile count and no
        // all-animal-types rule, and this chapter adds no new variant, so the
        // play stays unguarded until a vocabulary follow-up lands. The spec
        // test contract's `B037-not-triggered` case (play_rejected with 5
        // field tiles / 3 animal types) is pinned engine-side as
        // no-double-grant on later unrelated actions and on save/resume and
        // event replay instead; see the `b037_*` tests in
        // tests/ch03_onplay_per_count.rs.
        CardDefinition {
            use_limit: None,
            id: "B037".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 3,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B039 機織り機 (Loom): Minor Improvement, 1 printed point; cost
        // 2 wood — the printed cost (BGA bug #42953 corrected the 1-wood
        // display and execution to 2 wood, fixed 2021-06-15);
        // prerequisite: 2 occupations. In each harvest's field phase gain
        // 1/2/3 food for owning at least 1/4/7 sheep (single highest
        // tier), and at scoring gain 1 bonus point per 3 sheep. Typed
        // with the existing D038 vocabulary (HarvestFieldRule::
        // SheepThresholds plus ScoreBonusRule::SheepPerThree), so no new
        // CardEffect variant, event kind or saved field is introduced.
        // Spec: data/bga-card-specs/B039.json (PR #778 port).
        CardDefinition {
            use_limit: None,
            id: "B039".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::SheepThresholds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::SheepPerThree,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B058 雑草掻き (Crack Weeder): cost 1 wood; on play gain 1 food, and
        // at each harvest field phase gain 1 extra food per vegetable taken
        // from the fields (BGA Agricola card wiki; agricola.cloudfree.jp
        // ?p=3199, cross-checked against the English list page). Same typed
        // vocabulary as C106 じゃがいも収穫者: OnPlayGain plus HarvestFieldGain
        // with HarvestFieldRule::VegetablesHarvested, so no new variant, event
        // kind or saved field is introduced. Eligible at all player counts.
        CardDefinition {
            use_limit: None,
            id: "B058".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::VegetablesHarvested,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B059 食料箱 (Food Chest): cost 1 wood, 0 VP, no prerequisite; on play
        // gain 4 food if played via the Major Improvement action space, otherwise
        // gain 2 food (BGA Agricola card wiki; agricola.cloudfree.jp ?p=3198,
        // spec data/bga-card-specs/B059.json). Eligible at all player counts.
        CardDefinition {
            use_limit: None,
            id: "B059".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainBySpace {
                space: Space::MajorImprovement,
                good: Good::Food,
                on_space_amount: 4,
                other_amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B072 農業愛: the first sow registers one card field per pasture.
        CardDefinition {
            use_limit: None,
            id: "B072".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B073 贈り物かご (Gift Basket): cost 1 reed, 1 VP; prerequisite: at
        // least 3 occupations played. On play, if the owner has exactly
        // 2/3/4/5 rooms, gain 1 vegetable/food/grain/vegetable. Each table
        // row is one OnPlayGainIfRoomCount effect; only the row matching the
        // current room count exactly resolves. Eligible at all player counts
        // (spec eligibility 2/3/4 = yes).
        CardDefinition {
            use_limit: None,
            id: "B073".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayGainIfRoomCount {
                    rooms: 2,
                    good: Good::Vegetable,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRoomCount {
                    rooms: 3,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRoomCount {
                    rooms: 4,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfRoomCount {
                    rooms: 5,
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B105 箱造り (Case Builder): cost 0; on play, for each of
        // food/grain/vegetable/reed/wood the owner already holds at least 2
        // of, gain 1 of that good. Goods below threshold 2 grant nothing.
        // Judged per good against the owner's own supply. Eligible at all
        // player counts (spec 2/3/4 = yes).
        CardDefinition {
            use_limit: None,
            id: "B105".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainEachWithAtLeast {
                goods: vec![
                    Good::Food,
                    Good::Grain,
                    Good::Vegetable,
                    Good::Reed,
                    Good::Wood,
                ],
                threshold: 2,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B153 寮長 (Housemaster): no cost, no printed points; at final
        // scoring, sum the major-improvement scores after doubling the
        // lowest single one (one only, even when the lowest score is tied)
        // and take 1/2/3/4 bonus points at a doubled total of 5/7/9/11 or
        // more (BGA Agricola card wiki; agricola.cloudfree.jp ?p=3104,
        // cross-checked against the English list page). Only available at
        // 4 players (spec eligibility 2/3 = no, 4 = yes); the 2/3-player
        // registry projection drops the card through the MinimumPlayers(4)
        // prerequisite, and no new saved field or PendingDecision is
        // introduced.
        CardDefinition {
            use_limit: None,
            id: "B153".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MajorImprovementsLowestDoubledThresholds,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B154 羊持ち (Sheep Keeper): playable only with fewer than 7 sheep
        // (spec prerequisite `animal_count_less`); after any animal acquisition,
        // if the owner has at least 7 sheep, +3 bonus points and 2 food.
        // Once per game. Spec eligibility is 4 players only; encoded as
        // `MinimumPlayers(4)`, the same pattern A155/A143 use.
        CardDefinition {
            use_limit: None,
            id: "B154".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Sheep,
                        number: 7,
                    },
                },
                CardEffect::AfterAnimalAcquisitionBonusPoints {
                    animal: Animal::Sheep,
                    threshold: 7,
                    points: 3,
                    food: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B049 天秤 (Scales): cost 1 wood; prerequisite: no occupations
        // played; each time an occupation or improvement is placed after
        // this card, if the improvements in front and the occupations
        // become equal in number, gain 2 food.
        CardDefinition {
            use_limit: None,
            id: "B049".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                    good: Good::Food,
                    amount: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B054 肥料運搬車 (Tumbrel): cost 1 wood; on play gain 2 food; after
        // each unconditional Sow gain 1 food per stable standing on the
        // owner's farm (agricola.cloudfree.jp ?p=3203, spec B054.json).
        // Eligibility 2/3/4 = yes. The after-sow half is the
        // `AfterSowGainPerStable` variant fired from the engine's sow sites
        // (`EventKind::AfterSow`); zero stables grant nothing.
        CardDefinition {
            use_limit: None,
            id: "B054".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                },
                CardEffect::AfterSowGainPerStable {
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B071 収穫小屋 (Harvest House): minor improvement, cost wood 1 +
        // clay 1 + reed 1, 2 printed points. On play, when the number of
        // completed harvests (HARVEST_ROUNDS strictly before the current
        // round) equals the number of occupations the owner has played, gain
        // 1 food, 1 grain and 1 vegetable. The printed bundle is three
        // gains, so the definition carries three
        // OnPlayGainIfHarvestsEqualOccupations effects (one per good); the
        // occupation count never counts this minor improvement itself.
        // Eligible at all player counts (spec 2/3/4 = yes;
        // agricola.cloudfree.jp ?p=3186, cross-checked against cardlist_en).
        CardDefinition {
            use_limit: None,
            id: "B071".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1), (Good::Clay, 1), (Good::Reed, 1)],
            points: 2,
            effects: vec![
                CardEffect::OnPlayGainIfHarvestsEqualOccupations {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfHarvestsEqualOccupations {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::OnPlayGainIfHarvestsEqualOccupations {
                    good: Good::Vegetable,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B117 情報屋 (Informant): occupation, no cost; on play gain 1 wood;
        // at the end of each work phase, if the owner holds strictly more
        // stone than clay, gain 1 wood (agricola.cloudfree.jp ?p=3140, spec
        // B117.json). Eligibility 2/3/4 = yes (85-126 rule). The work-phase
        // half is the `AfterWorkPhaseGainIfResourceGreaterThan` variant fired
        // from `EventKind::WorkPhaseEnd`; equal counts do not fire.
        CardDefinition {
            use_limit: None,
            id: "B117".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
                    good: Good::Stone,
                    than: Good::Clay,
                    gain: Good::Wood,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B151 小百姓 (Little Peasant): occupation, no cost; on play gain
        // 1 stone; while the owner lives in a 2-room wooden house every
        // action space except the Meeting Place counts as unoccupied for
        // them (agricola.cloudfree.jp ?p=3106, spec B151.json).
        // 4 players only (148-168 rule), so the effects are guarded by
        // MinimumPlayers(4) and project only at 4 players. The passive half
        // is the `PassiveRule::IgnoreOccupationExceptMeetingPlace` rule, read
        // live by the engine's availability gates (`engine.rs`); the engine
        // keeps the additional-space mutual-exclusion rule outside it.
        CardDefinition {
            use_limit: None,
            id: "B151".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B159: the owner reacts to physical field tiles placed by a different
        // player. Both the award and the round-14 replacement are in the rule.
        CardDefinition {
            use_limit: None,
            id: "B159".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::OtherFieldGain(
                        crate::field_sow_occ_ops::CrossPlayerFieldGainTrigger::b159_lieutenant_general(),
                    ),
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        // B160 飲み屋の亭主 (Pub Owner): occupation, no cost; on play gain
        // 1 grain; at the end of each work phase, if Forest / Clay Pit /
        // Reed Field are all occupied, gain 1 grain
        // (agricola.cloudfree.jp ?p=3097, spec B160.json).
        // 4 players only (148-168 rule) -> MinimumPlayers(4) guard. The
        // work-phase half is the `EndOfWorkPhaseGainIfSpacesOccupied`
        // variant fired from `EventKind::WorkPhaseEnd`.
        CardDefinition {
            use_limit: None,
            id: "B160".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
                    spaces: vec![Space::Forest, Space::ClayPit, Space::ReedBank],
                    good: Good::Grain,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B139 森林科学者 (Forest Scientist): occupation, no cost; at each
        // round's Return Home phase, if no wood remains on the game board's
        // wood accumulation spaces, gain 1 food — from round 5 on, 2 food
        // instead (agricola.cloudfree.jp ?p=3118, spec B139.json, ledger row
        // B139). 3+ players only (127-147 rule) -> the MinimumPlayers(3)
        // guard, same as the other chapter cards. The printed effect is the
        // `RoundEndGainIfBoardWoodEmpty` variant fired from
        // `EventKind::RoundEnd` for every player; the board-wood condition
        // reads the V03 wood-accumulation ledger (Forest / Copse / Grove).
        CardDefinition {
            use_limit: None,
            id: "B139".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::RoundEndGainIfBoardWoodEmpty {
                    food_rounds_1_4: 1,
                    food_round_5_plus: 2,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B132 地主 (Estate Master): cost 0; at every harvest field phase, if
        // every farmyard space is used, gain 1 bonus point per vegetable
        // harvested this field phase (agricola.cloudfree.jp ?p=3125).
        // Eligible at 3+ players per the BGA wiki; no engine prerequisite is
        // expressed on the printed card.
        CardDefinition {
            use_limit: None,
            id: "B132".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::HarvestFieldGainPointsIfFarmyardFull {
                points_per_vegetable: 1,
            }],
            // Merge integration (PR #471 R1): `post_play` became a required
            // `CardDefinition` field on main; B132 地主 is an Occupation that
            // stays in the owner's played area (it does not pass left), so the
            // default PlayedArea preserves the reviewed semantics exactly.
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B068 マメ畑 (Beanfield): minor improvement, 1 food, prerequisite
        // 2 occupations, 1 point; on play the card becomes 1 field where only
        // vegetables can be planted (agricola.cloudfree.jp ?p=3189). Modelled
        // as an on-play plow field with the vegetable-only marker (spec
        // operation plow_field, params {vegetable_only, fields: 1}); the field
        // is recorded in Player::vegetable_only_fields and sowing rejects
        // grain on it.
        CardDefinition {
            use_limit: None,
            id: "B068".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlowField {
                    fields: 1,
                    adjacent: true,
                    vegetable_only: true,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B161 軟弱者 (Weakling): no cost, 0 points. Each time it is the owner's
        // turn in the work phase, if some accumulation space held at least 5
        // goods BEFORE the placement and the owner did not use that space, gain
        // 1 vegetable (BGA wiki B161 p=3096 and the English list). The
        // pre-placement snapshot makes "did not use" a comparison against the
        // just-used space, so using the 5-goods space itself pays nothing.
        CardDefinition {
            use_limit: None,
            id: "B161".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerUnusedAccumulationAtLeastGain {
                min: 5,
                gains: vec![(Good::Vegetable, 1)],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B162 伐採人 (Forest Clearer): no cost, 0 points. Each time the owner
        // obtains EXACTLY 2/3/4 wood from a wood accumulation space, gain 1
        // additional wood plus 1/0/1 food (BGA wiki B162 p=3095 and the English
        // list). Accumulation spaces pay out everything, so the pre-placement
        // count equals the amount taken.
        CardDefinition {
            use_limit: None,
            id: "B162".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerAccumulationCountGain {
                matcher: AccumulationMatcher::Wood,
                mode: AccumulationCountMode::Exact,
                tiers: vec![
                    (2, vec![(Good::Wood, 1), (Good::Food, 1)]),
                    (3, vec![(Good::Wood, 1)]),
                    (4, vec![(Good::Wood, 1), (Good::Food, 1)]),
                ],
                bonus_same_good: 0,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B146 イリュージョニスト (Illusionist): occupation, no cost, 0 points.
        // Each time the owner uses a building-resource accumulation space,
        // they may discard one hand card to gain 1 more of the good that
        // accumulates there (agricola.cloudfree.jp ?p=3111; spec
        // data/bga-card-specs/B146.json). Only available at 3+ players (spec
        // eligibility "2": "no" -> MinimumPlayers(3), as B142/B144/B147).
        CardDefinition {
            use_limit: None,
            id: "B146".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount: 1 },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B147 緑衣の狩人 (Green Huntsman): occupation, no cost, 0 points.
        // Each time the owner uses a wood accumulation space (Forest / Copse /
        // Grove), they may pay 1 grain to gain 1 boar (agricola.cloudfree.jp
        // ?p=3110; spec data/bga-card-specs/B147.json — canonical animal name
        // "wild boar", permanent effect per Compendium v4.1). Only available
        // at 3+ players (spec eligibility "2": "no" -> MinimumPlayers(3), the
        // same pattern B142/B144 use). One effect per space because the
        // after-worker optional exchange variants are single-space; the
        // owner's yes/no decision pauses the after-worker chain through the
        // `after_worker_optional` payload, and the headless one-shot path
        // declines it via `PendingKind::default_resolution` (B017/B060
        // precedent).
        CardDefinition {
            use_limit: None,
            id: "B147".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Forest,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Copse,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Grove,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B041 ハウベルグ (Hauberg): minor improvement costing 3 food,
        // requiring at least 3 played occupations, with no printed points.
        // On play, choose whether wood or wild boar starts; then alternate
        // wood 2 and wild boar 1 across the next four round spaces. The owner
        // collects each scheduled good when that round begins. Source:
        // data/bga-card-specs/B041.json and the BGA card page linked there;
        // this is a BGA-checked mapping, not official Lookout confirmation.
        CardDefinition {
            use_limit: None,
            id: "B041".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 3)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(3),
                },
                CardEffect::OnPlayPlaceAlternatingPayloads {
                    rounds: 4,
                    first: crate::model::RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 2,
                    },
                    second: crate::model::RoundSpacePayload::Animal {
                        animal: crate::model::Animal::Boar,
                        amount: 1,
                    },
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B020 鎖状農具 (Chain Float): minor improvement costing 3 wood, 0
        // points, no prerequisites. On play, place a field tile on each of
        // the round spaces 7, 8 and 9 rounds ahead (current round + 7/8/9);
        // when each of those rounds starts the owner chooses a legal farm
        // cell to plow for free or declines, and that round's reservation is
        // consumed exactly once either way. Source:
        // agricola.cloudfree.jp ?p=3237 (referenced by
        // data/bga-card-specs/B020.json): 「現在のラウンドに7、8、9を足す。
        // それらのラウンドスペースに畑1ずつ置く。各ラウンドのはじめにその畑を
        // 耕せる。」 The spec records the round-start half as `optional: true`
        // / `decision_owner: owner`, so each tile carries the same free
        // `RoundSpaceAction::Plow` reservation as A019 手押し鋤 (Issue #2610).
        // The planning document's card table (wood 1 /
        // rounds=remaining) disagrees with the spec JSON; the spec JSON is the
        // source of truth (recorded human decision, 2026-11-30).
        CardDefinition {
            use_limit: None,
            id: "B020".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![7, 8, 9]),
                    action: Some(crate::model::RoundSpaceAction::Plow { food_cost: 0 }),
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::FieldTile],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B024 投げ縄 (Lasso): minor improvement, cost 1 reed, 0 printed
        // points. Permanent optional ability on the owner's own work turn:
        // place 2 family members on two consecutive turns (not three), with
        // at least 1 on Sheep/Boar/Cattle Market; needs 2 remaining family
        // members and an available livestock market. Playing the card is one
        // ordinary turn and does not start the ability. Stays in the played
        // area (not a traveling card). Sources: ledger card_text row B024 and
        // data/bga-card-specs/B024.json (Lookout official Appendix confirms
        // only deck numbers 001-009 pass left). Turn-scoped state follows the
        // same pattern as boardgame.io's turn-order docs
        // (https://boardgame.io/documentation/turn-order.html): per-turn
        // bookkeeping resets on the turn/round boundary rather than being
        // hand-managed per move. The consecutive-placement mechanism is wired
        // in `src/engine/work.rs` (`consecutive_bonus_remaining` and
        // `grant_b024_consecutive_bonus`).
        CardDefinition {
            use_limit: None,
            id: "B024".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Reed, 1)],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B031 製陶所の敷地 (Pottery Yard): minor improvement, no cost, 1
        // printed point. Prerequisite: 「製陶所(またはその改良進歩)」 —
        // expressed as an OR over the Improvement vocabulary: the owner must
        // hold the major Pottery (Improvement::Pottery) OR its upgrade
        // 大製陶所 (D060 Large Pottery, Improvement::LargePottery). The
        // OR branch is now representable via CardRequirement::HasImprovementAnyOf
        // (Issue #2435 resolved; this card's spec `review.unresolved_fields` is empty).
        // At scoring: +2 points when at least two unused farmyard spaces are
        // orthogonally adjacent (「隣接する未使用の農場スペースが2つ以上」);
        // the ordinary unused-space penalty stays. Sources: printed card
        // (agricola.cloudfree.jp ?p=3226) and data/bga-card-specs/B031.json,
        // which agree. Ported from PR #754 (originally PR #506).
        CardDefinition {
            use_limit: None,
            id: "B031".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovementAnyOf {
                        improvements: vec![Improvement::Pottery, Improvement::LargePottery],
                    },
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedFarmAdjacentPair,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B045 Strawberry Patch: minor improvement, 1 wood and 2 points;
        // it requires two fields growing vegetables. On play, it schedules
        // one food on each of the next three round spaces for round-start
        // collection. The card stays outside the two-player starter preset.
        CardDefinition {
            use_limit: None,
            id: "B045".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFieldsWithCrop {
                        crop: crate::model::Crop::Vegetable,
                        number: 2,
                    },
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B125 Estate Worker: ordered deliveries for the next four actual rounds.
        CardDefinition {
            use_limit: None,
            id: "B125".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4]),
                    action: None,
                    from_supply: false,
                    payloads: [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                        .into_iter()
                        .map(|good| crate::model::RoundSpacePayload::Good { good, amount: 1 })
                        .collect(),
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B066 荷車 (Sack Cart): minor improvement costing 2 wood, 0 points,
        // prerequisite 2 occupations (spec play.prerequisites occupation_count
        // n=2, read as "at least 2 in play", the same reading A008/B006/B068
        // use for this prerequisite). On play, place 1 grain on each of the
        // round spaces 5, 8, 11 and 14 that has NOT yet begun, and gain that
        // grain at the start of each marked round. Source:
        // agricola.cloudfree.jp ?p=3191 (referenced by
        // data/bga-card-specs/B066.json). Unlike B020's offsets, the printed
        // text names absolute round numbers ("rounds 5/8/11/14 that have not
        // yet started"), so the targets are `RoundSpaceTargets::Absolute`,
        // whose resolver already keeps only rounds strictly after the play
        // round — exactly the printed restriction. Goods materialise when the
        // marked round starts (no stock is paid at play time).
        CardDefinition {
            use_limit: None,
            id: "B066".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: crate::cards::RoundSpaceTargets::Absolute(vec![5, 8, 11, 14]),
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Grain,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B067 手押し台車 (Hand Truck): cost 1 wood, 0 VP.
        // Before each Bake Bread action, gain 1 grain for each of your family
        // members currently occupying an accumulation space.
        CardDefinition {
            id: "B067".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::BeforeBakeGainPerAccumulationWorker {
                good: Good::Grain,
                amount: 1,
            }],
            use_limit: None,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B040 醸造所の池 (Brewery Pond): no cost, -1 printed point.
        // Prerequisite: 2+ occupations played. Each use of the Fishing or
        // Reed Bank accumulation space grants 1 grain and 1 wood in addition
        // to the space's own payout (agricola.cloudfree.jp ?p=3217; ledger
        // card_text: 累積スペース「漁」か「葦原」を使うたびに、追加で小麦1と
        // 木材1). The two goods are one printed payout, not orderable effects.
        CardDefinition {
            use_limit: None,
            id: "B040".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: -1,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerGainBundle {
                    spaces: vec![Space::Fishing, Space::ReedBank],
                    goods: vec![(Good::Grain, 1), (Good::Wood, 1)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B112 サイロ番 (Silokeeper): no cost, 0 points. Each use of the
        // round card revealed immediately before the most recent completed
        // harvest grants 1 additional grain (agricola.cloudfree.jp ?p=3145;
        // ledger card_text: 一番最近終わった収穫の直前に公開されたアクション
        // スペースカードを使うたびに、追加で小麦1). Harvests end rounds
        // 4/7/9/11/13/14, so the trigger card is the one revealed in rounds
        // 4/7/9/11/13 (round 14's harvest is the last one and has no
        // successor). Which card occupies the pre-harvest slot depends on
        // the per-stage shuffle, so the row is the dynamic predicate; the
        // spec JSON's is_most_recently_revealed_action_space predicate and
        // note contradict the original text (spec audit PR to follow
        // separately).
        CardDefinition {
            use_limit: None,
            id: "B112".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainIfPreHarvestRevealedCard {
                good: Good::Grain,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B156 倉庫番 (Storehouse Keeper): no cost, 0 points. After using
        // the 資材市場 (ResourceMarket) space, gain brick (Clay) 1 or grain
        // 1 (agricola.cloudfree.jp ?p=3101; ledger card_text: 「資材市場」の
        // アクションスペースを使うたびに、追加でレンガ1または小麦1). Mandatory
        // owner choice, resolved through the standard ChooseGain pause in
        // the post-work chain.
        CardDefinition {
            use_limit: None,
            id: "B156".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerChoiceGain {
                space: Space::ResourceMarket,
                options: vec![
                    crate::cards::ChoiceGainOption {
                        good: Good::Clay,
                        amount: 1,
                        per_animal: None,
                    },
                    crate::cards::ChoiceGainOption {
                        good: Good::Grain,
                        amount: 1,
                        per_animal: None,
                    },
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B129 隣り合わせた人 (Seatmate): occupation, 0 points.
        // Ignore occupation on round 13 space if occupied by neighbors only.
        // Spec: data/bga-card-specs/B129.json.
        CardDefinition {
            use_limit: None,
            id: "B129".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Passive {
                rule: crate::cards::PassiveRule::IgnoreOccupationNeighborRound13,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B001 裕福な生活 (Upscale Lifestyle): cost 3 wood; gain 5 clay + optional paid renovation; pass left.
        CardDefinition {
            use_limit: None,
            id: "B001".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 3)],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 5,
                },
                CardEffect::OnPlayRenovate {
                    cost: RenovateCost::Normal,
                    optional: true,
                    target_house: None,
                },
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B004 薪の山 (Wood Pile): cost 0; gain 1 wood per own person on accumulation spaces; pass left.
        CardDefinition {
            use_limit: None,
            id: "B004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::OnPlayGainWoodPerAccumulationSpace,
                CardEffect::PostPlayPassLeft,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B124 整地人 (Land Leveler): occupation, 0 VP.
        CardDefinition {
            use_limit: None,
            id: "B124".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterFenceNewPastureGain {
                good: Good::Stone,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B155".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayGain {
                    good: Good::Reed,
                    amount: 1,
                },
                CardEffect::OnPlayRegisterBoardSpaceOccPayment {
                    rule: crate::field_sow_occ_ops::BoardSpaceOccupationPaymentRule::b155_art_teacher(),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B052 成育農場 (Growing Farm): minor improvement, cost 2 clay + 1 reed, 2 points;
        // playable only when pasture space count >= completed rounds; on play gain food = current round.
        CardDefinition {
            use_limit: None,
            id: "B052".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Clay, 2), (Good::Reed, 1)],
            points: 2,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::PastureCountAtLeastCompletedRounds,
                },
                CardEffect::OnPlayGainAmountEqualRound { good: Good::Food },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B056 小川 (Brook): no cost, 0 points, prerequisite: one of your own
        // family members on 漁 (Fishing). Each use of one of the FOUR action
        // spaces standing above Fishing on the standard main board — the
        // round-1 action space card, 森林 (Forest), 粘土採掘場 (Clay Pit) and
        // 葦原 (Reed Bank) — grants 1 additional food
        // (agricola.cloudfree.jp ?p=3201; ledger card_text: 累積スペース「漁」
        // の上部にある4つのアクションスペースのいずれかを使うたびに、追加で
        // 食料1を得る。docs/rule-decisions.md 2026-12-04/2026-12-13 pin the
        // target set from the official rulebook p.2 board layout). The three
        // fixed accumulation spaces are plain AfterWorkerGain rows; the
        // round-1 slot holds whichever stage-1 card was dealt there, so that
        // row is the dynamic AfterWorkerGainIfRevealedInRounds predicate
        // (rounds=[1]; the same mechanism D055 rounds 8-11 and D144 round 4
        // use — its doc comment already names B056). The round-1 slot only
        // ever holds stage-1 cards (MajorImprovement / Fencing /
        // GrainUtilization / SheepMarket), which never coincide with the
        // three fixed spaces, so the rows cannot double-pay. The spec JSON
        // keeps needs_resolution: its round_slot_space(slot=1) predicate is
        // still unregistered in docs/bga-card-effect-vocabulary.md (V03),
        // fail-closed like E105's most-recently-revealed row.
        CardDefinition {
            use_limit: None,
            id: "B056".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::WorkerOnSpace(Space::Fishing),
                },
                gain(Space::Forest, Good::Food, 1),
                gain(Space::ClayPit, Good::Food, 1),
                gain(Space::ReedBank, Good::Food, 1),
                CardEffect::AfterWorkerGainIfRevealedInRounds {
                    rounds: vec![1],
                    good: Good::Food,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },

        // B163 牧師 (Pastor): on play, if you are the only player with exactly
        // 2 rooms, gain 3 wood, 2 clay, 1 reed, and 1 stone.
        CardDefinition {
            use_limit: None,
            id: "B163".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainIfOnlyOwnerWithRooms {
                rooms: 2,
                gains: vec![
                    (Good::Wood, 3),
                    (Good::Clay, 2),
                    (Good::Reed, 1),
                    (Good::Stone, 1),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B165 獲物調達人 (Game Provider): occupation, no cost, 0 printed
        // points, 4 players only (148-168 rule -> MinimumPlayers(4)).
        // Immediately before each harvest: discard 1/3/4 grain from separate
        // standing grain fields (1 grain per field) to gain 1/2/3 wild boars.
        // Executed plan-driven via `FeedingPlan::b165_grain_fields`.
        CardDefinition {
            use_limit: None,
            id: "B165".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::BeforeHarvestDiscardFieldGrainForBoars {
                    tiers: vec![(1, 1), (3, 2), (4, 3)],
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B043 料理店 (Chophouse): minor improvement, 1 printed point, no
        // prerequisites. The printed play cost is the OR-choice "2 木/2 レンガ"
        // (spec `alternative_cost_notes`): `cost` stays empty and the choice
        // rides `OnPlayPayAlternativeCost` (A004 幅木 pattern — the engine
        // validates and pays exactly one branch). Whenever the OWNER uses the
        // 小麦の種 (Grain Seeds) action space, place 1 food on each of the
        // next 3 round spaces; whenever the owner uses the 野菜の種
        // (Vegetable Seeds) action space, place 1 food on each of the next 2
        // round spaces; each marked food is collected at the start of that
        // round (`StartRoundCollectOwnRoundSpace`).
        // Spec: data/bga-card-specs/B043.json (effects 3/2 resolved per
        // Unofficial Compendium v4.1 + Lookout Appendix p.4 slash notation,
        // recorded in docs/rule-decisions.md). Test contract:
        // data/bga-card-tests/B043.json (B043-normal / B043-not-triggered).
        CardDefinition {
            use_limit: None,
            id: "B043".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 2)], vec![(Good::Clay, 2)]],
                },
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::GrainSeeds],
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::VegetableSeeds],
                    targets: crate::cards::RoundSpaceTargets::Offsets(vec![1, 2]),
                    payloads: vec![crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B082 資産価値 (Asset Value), minor improvement, cost none, 0 points
        // (data/bga-card-specs/B082.json): after each harvest, the owner may
        // buy exactly one building resource (1 food -> 1 wood, 1 food ->
        // 1 clay, 2 food -> 1 reed, 2 food -> 1 stone) or decline. The engine
        // never buys automatically: the harvest's post-harvest purchase stage
        // (src/harvest.rs) pauses for the owner's explicit choice, and the
        // answer is applied on resume (src/model/pending_resume.rs). Headless
        // and Web-CPU play default to declining (src/pending.rs). The price
        // table is [`crate::harvest_and_trigger_ops::AssetValuePurchase`].
        CardDefinition {
            use_limit: None,
            id: "B082".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterHarvestOptionalPurchase],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B123 屋根付け (Roofer): occupation, no cost, 0 points. On play, optionally
        // pay 1 food to gain `rooms()` stone. Implemented in
        // `on_play_immediate_batch_ops::apply_b123_roofer`.
        CardDefinition {
            use_limit: None,
            id: "B123".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::B123RooferStonePerRoom,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B127 女たらし (Lothario): occupation, no cost, 0 points. On play, if
        // round >= 5 and family < 5, pay 1 stone + 1 grain + 1 veg + 1 sheep
        // to grow family without room. Implemented in
        // `on_play_immediate_batch_ops::apply_b127_lothario`.
        CardDefinition {
            use_limit: None,
            id: "B127".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::B127LotharioFamilyGrowth,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B167 厩舎長 (Stable Master): occupation, no cost, 0 points. On play,
        // pay 2 food to gain 1 sheep + 1 boar + 1 cattle ONLY IF all 3 can be
        // housed simultaneously (strict all-or-nothing). Implemented in
        // `on_play_immediate_batch_ops::apply_b167_stable_master`.
        CardDefinition {
            use_limit: None,
            id: "B167".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::B167StableMasterThreeAnimals,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B136 執事 (House Steward): free occupation, 0 printed points, only
        // available at 3+ players (ledger eligible_2=no; same MinimumPlayers(3)
        // guard as the sibling A135 家畜官). On play, if the number of rounds
        // that have not yet started exactly matches one printed table entry,
        // the owner gains that much wood immediately: 1/3/6/9 rounds -> 1/2/3/4
        // wood (modeled as four `OnPlayGainIfRemainingRounds` rows, exactly one
        // of which can match — same shape as A135). At end scoring, every
        // player tied for the most rooms gets a 3-point bonus, holder or not
        // (`AllPlayerEndGameBonus` `MostRooms`, evaluated for all seats).
        // Sources: data/bga-card-specs/B136.json, BGA wiki ?p=3121; the
        // remaining-rounds convention (15 - current_round, counting the play
        // round) and the shared all-tied/all-zero most policy are inherited
        // from the merged A135 implementation and the bureaucrat family
        // decision (docs/rule-decisions.md, Official Rules p.11).
        CardDefinition {
            use_limit: None,
            id: "B136".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGainIfRemainingRounds {
                    remaining_rounds: 1,
                    good: Good::Wood,
                    amount: 1,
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
                CardEffect::AllPlayerEndGameBonus {
                    rule: AllPlayerScoreBonusRule::MostRooms(3),
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

/// B-deck chapter 1: bga-checked on-play cards (B002/B003/B005/B008/B009)
/// whose printed effects map onto the typed effect vocabulary, sourced from
/// the BGA Agricola card wiki (agricola.cloudfree.jp; B002 p=3255, B003
/// p=3254, B005 p=3252, B008 p=3249, B009 p=3248, cross-checked against the
/// English list). Every one of these cards is printed "pass left", expressed
/// as `post_play: LeftNeighborHand`.
///
/// These are deliberately kept OUT of `verified_basic_card_set` (same as the
/// band pools): the built-in A/B two-player preset must keep its pool size,
/// distribution digest and recorded replay hashes unchanged, and B003/B005's
/// hand-dependent effects are not modelled by the hand-less `cards::play`
/// projection the AI evaluators use.
pub fn verified_b_onplay_simple_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    vec![
        // B002 小牧場 (Mini Pasture): cost 2 food; on play fence one empty
        // farmyard cell into a pasture at no wood cost, adjacent to an
        // existing pasture when the player owns one.
        CardDefinition {
            use_limit: None,
            id: "B002".to_owned(),
            kind: minor,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayBuildPasture { spaces: 1 }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // B003 密造酒 (Moonshine): no cost; on play take one occupation from
        // hand and play it for 2 food, or pass it to the left neighbour.
        CardDefinition {
            use_limit: None,
            id: "B003".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 2 }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // B005 経験の蓄積 (Store of Experience): no cost; on play gain 1 good
        // by the number of occupations still in hand: 0-4 stone, 5 reed,
        // 6 clay, 7 wood.
        CardDefinition {
            use_limit: None,
            id: "B005".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainByHandOccupationCount {
                bands: vec![
                    (4, Good::Stone),
                    (5, Good::Reed),
                    (6, Good::Clay),
                    (7, Good::Wood),
                ],
            }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // B008 露店 (Market Stall): pay 1 grain once, then gain 1
        // vegetable and pass the card left.
        CardDefinition {
            use_limit: None,
            id: "B008".to_owned(),
            kind: minor,
            cost: vec![(Good::Grain, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Vegetable,
                amount: 1,
            }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
        // B009 むち (Beating Rod): no cost; on play gain 1 reed, or exchange
        // 1 reed for 1 cattle (deterministic engine policy: exchange when a
        // reed is available).
        CardDefinition {
            use_limit: None,
            id: "B009".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainOrExchangeAnimal {
                gain_good: Good::Reed,
                gain_amount: 1,
                pay_good: Good::Reed,
                pay_amount: 1,
                animal: Animal::Cattle,
            }],
            post_play: PostPlayDestination::LeftNeighborHand,
        },
    ]
}

/// The legacy on-play test set, with the same full definitions as the live pool
/// for the four cards that also have sow, work-phase, or passive effects.
pub fn verified_b_onplay_simple_cards_extended() -> Vec<CardDefinition> {
    let mut cards = verified_b_onplay_simple_cards();
    cards.extend(
        verified_band_b_cards()
            .into_iter()
            .filter(|card| matches!(card.id.as_str(), "B054" | "B117" | "B151" | "B160")),
    );
    cards
}

/// Test module for verified_band_b_cards.
/// B-deck chapter 1: after_worker_space simple gain cards (B017, B047, B051, B060, B063).
/// These are minor improvements with bga_checked after_worker_space triggers.
/// Kept out of the A/B two-player preset, same as the band pools.
pub fn verified_b_afterworker_simple_cards() -> Vec<CardDefinition> {
    let minor = CardKind::MinorImprovement;
    vec![
        // B017 森林鋤 (Forest Plow): cost 1 wood; after using Forest/Copse/Grove,
        // may pay 2 wood to plow 1 field. The wood stays on the accumulation space.
        CardDefinition {
            use_limit: None,
            id: "B017".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerSpendPlowField {
                    space: Space::Forest,
                    good: Good::Wood,
                    amount: 2,
                    plow: 1,
                },
                CardEffect::AfterWorkerSpendPlowField {
                    space: Space::Copse,
                    good: Good::Wood,
                    amount: 2,
                    plow: 1,
                },
                CardEffect::AfterWorkerSpendPlowField {
                    space: Space::Grove,
                    good: Good::Wood,
                    amount: 2,
                    plow: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B090 組合の鋤手 (Cooperative Plower): occupation, no cost, 0 points.
        // While Grain Seeds is occupied, each use of the Farmland action
        // space may plow 1 additional field. The ledger card_text and the
        // BGA wiki page (agricola.cloudfree.jp ?p=3167) both name the
        // Farmland space (農地), so the trigger is Farmland — not the
        // Cultivation space the earlier spec draft recorded. Rides the
        // shared `CardEffect::PlowField` extra-plow mechanism (same family
        // as A091/B091/C020) gated on Grain Seeds already used this round.
        // Spec: data/bga-card-specs/B090.json.
        CardDefinition {
            use_limit: None,
            id: "B090".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed {
                    spaces: vec![Space::Farmland],
                    required_space: Space::GrainSeeds,
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B091 鋤手助手 (Assistant Tiller): occupation, no cost, 0 points.
        // Each use of the Day Laborer action space may plow 1 additional
        // field, via the same shared `PlowField` mechanism as B090 (no
        // extra condition, no cost). Spec: data/bga-card-specs/B091.json;
        // BGA wiki agricola.cloudfree.jp ?p=3166.
        CardDefinition {
            use_limit: None,
            id: "B091".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces {
                    spaces: vec![Space::DayLaborer],
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B047 ニシン鍋 (Herring Pot): cost 1 clay; after using Fishing,
        // place 1 food on each of the next 3 round spaces.
        CardDefinition {
            use_limit: None,
            id: "B047".to_owned(),
            kind: minor,
            cost: vec![(Good::Clay, 1)],
            points: 0,
            effects: vec![CardEffect::AfterWorkerScheduleFood {
                space: Space::Fishing,
                rounds: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B051 採掘シャベル (Digging Spade): cost 1 wood; playable from round 7;
        // after using a brick (clay) accumulation space, gain food equal to the
        // number of wild boars on the farm. The ledger card_text names the brick
        // accumulation spaces in the plural, and the base game has two of them:
        // Clay Pit and Hollow (see B122/B144, which list the same pair).
        // `AfterWorkerGainPerAnimal` carries one space, so the two spaces are
        // two effect entries; each fires on its own space only.
        CardDefinition {
            use_limit: None,
            id: "B051".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumRound(7),
                },
                CardEffect::AfterWorkerGainPerAnimal {
                    space: Space::ClayPit,
                    good: Good::Food,
                    per: 1,
                },
                CardEffect::AfterWorkerGainPerAnimal {
                    space: Space::Hollow,
                    good: Good::Food,
                    per: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B060 仕込み水 (Brewing Water): free cost; after using Fishing,
        // may pay 1 grain to place 1 food on each of the next 6 round spaces.
        CardDefinition {
            use_limit: None,
            id: "B060".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerPayToScheduleFood {
                space: Space::Fishing,
                pay_good: Good::Grain,
                pay_amount: 1,
                rounds: 6,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B063 味見 (Tasting): cost 2 wood; 1 point; before paying for an
        // occupation on Lessons, optionally exchange 1 grain for 4 food.
        CardDefinition {
            use_limit: None,
            id: "B063".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![CardEffect::BeforePayOccupationCostOptionalExchange {
                space: Space::Lessons,
                give: Good::Grain,
                give_amount: 1,
                receive: Good::Food,
                receive_amount: 4,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B033 暖炉 (Mantlepiece): minor improvement, cost 1 stone, printed -3
        // VP, prerequisite 「レンガか石の家」 (clay or stone house; the
        // negated-house `HouseIsNot(Wood)` requirement). On play, immediately
        // gain 1 bonus point per complete round not yet started (`14 - round`,
        // the shared A033 新しい土地 `OnPlayGainPerRemainingRound` mechanism
        // with the resource half at amount 0), and the owner may no longer
        // renovate for the rest of the game (the shared A010 板張りの小屋
        // `PassiveRule::ForbidRenovation` / D-1 mechanism: the engine's
        // renovation gate excludes HouseRedevelopment and FarmRedevelopment
        // while still allowing room building). Spec:
        // data/bga-card-specs/B033.json, tests: data/bga-card-tests/B033.json,
        // wiki: agricola.cloudfree.jp/?p=3224.
        CardDefinition {
            use_limit: None,
            id: "B033".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Stone, 1)],
            points: -3,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::HouseIsNot(crate::model::House::Wood),
                },
                CardEffect::OnPlayGainPerRemainingRound {
                    // The printed card grants only bonus points; the resource
                    // half stays at amount 0 and the handler skips it.
                    good: Good::Stone,
                    amount: 0,
                    bonus_points: 1,
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::ForbidRenovation,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B034 特別な餌 (Special Food): free minor improvement, 0 VP, prerequisite: no livestock.
        // First time all livestock gained from an accumulation space are accommodated on the farm,
        // gain bonus points equal to the number taken on that action.
        CardDefinition {
            use_limit: None,
            id: "B034".to_owned(),
            kind: minor,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Sheep,
                        number: 1,
                    },
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Boar,
                        number: 1,
                    },
                },
                CardEffect::Prerequisite {
                    rule: CardRequirement::AnimalCountLess {
                        animal: Animal::Cattle,
                        number: 1,
                    },
                },
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: "B133".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::EndScoringGainVegetablesByCardSets],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B053 彫刻学科 (Sculpture Course): minor improvement, cost 1 grain, 0 VP.
        // At the end of each non-harvest round, exchange 1 wood -> 2 food or
        // 1 stone -> 4 food.
        CardDefinition {
            use_limit: None,
            id: "B053".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Grain, 1)],
            points: 0,
            effects: vec![CardEffect::NonHarvestRoundEndChooseExchange {
                options: vec![
                    (Good::Wood, 1, Good::Food, 2),
                    (Good::Stone, 1, Good::Food, 4),
                ],
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B109 紙すき (Paper Maker): whenever you play another occupation, may
        // pay 1 wood to gain 1 food per occupation already in play.
        CardDefinition {
            use_limit: None,
            id: "B109".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                    give: Good::Wood,
                    give_amount: 1,
                    food_per_occupation: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
    ]
}

#[cfg(test)]
#[path = "band_b_tests.rs"]
mod band_b_tests;
