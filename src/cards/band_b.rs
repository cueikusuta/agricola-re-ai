//! B-deck band card definitions.
use super::{
    AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect, CardKind,
    CardRequirement, CountKind, HarvestFieldRule, PostPlayDestination, RenovateCost,
    ScoreBonusRule,
};
use crate::model::{Animal, Good, House, Improvement, Space};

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
        // the round spaces 7, 8 and 9 rounds ahead (current round + 7/8/9)
        // and plow one field for each when those rounds start. Source:
        // agricola.cloudfree.jp ?p=3237 (referenced by
        // data/bga-card-specs/B020.json): 「現在のラウンドに7、8、9を足す。
        // それらのラウンドスペースに畑1ずつ置く。各ラウンドのはじめにその畑を
        // 耕せる。」 The planning document's card table (wood 1 /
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
                    action: None,
                    from_supply: false,
                    payloads: vec![crate::model::RoundSpacePayload::FieldTile],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        },
        // B031 製陶所の敷地 (Pottery Yard): minor improvement, no cost, 1
        // printed point. Prerequisite: 「製陶所(またはその改良進歩)」 — the
        // major Pottery in front of the player. Its upgrade 大製陶所 (D060
        // Large Pottery) has no `Improvement` value yet, so only Pottery can
        // be required today; the OR branch is tracked in Issue #2435 and
        // recorded in the spec's `review.unresolved_fields`. At scoring: +2
        // points when at least two unused farmyard spaces are orthogonally
        // adjacent (「隣接する未使用の農場スペースが2つ以上」); the ordinary
        // unused-space penalty stays. Sources: printed card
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
                    rule: CardRequirement::HasImprovement(Improvement::Pottery),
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
                        cost: vec![],
                    },
                    crate::cards::ChoiceGainOption {
                        good: Good::Grain,
                        amount: 1,
                        per_animal: None,
                        cost: vec![],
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
        // B141 畑の世話人 (Field Caretaker): occupation, no cost, 0 VP.
        // On play: the owner may optionally exchange 0/1/3 clay for 1/2/3
        // grain (printed 「レンガ0/1/3を小麦1/2/3に交換できる」 — 〜できる makes
        // the exchange optional, so declining is a legal choice; spec
        // `optional: true`, `decision_owner: owner`). The card itself counts
        // as 1 field (printed 「このカードは畑1となる」), registered through
        // `OnPlayCreateCardField`; it is never a farmyard tile and scores no
        // field-tile VP (V14). Only available at 3+ players.
        // Spec: data/bga-card-specs/B141.json; frozen contract:
        // data/bga-card-tests/B141.json (B141-normal / B141-free /
        // B141-not-triggered).
        CardDefinition {
            use_limit: None,
            id: "B141".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayChoiceGain {
                    options: vec![
                        crate::cards::ChoiceGainOption {
                            good: Good::Grain,
                            amount: 1,
                            per_animal: None,
                            cost: vec![(Good::Clay, 0)],
                        },
                        crate::cards::ChoiceGainOption {
                            good: Good::Grain,
                            amount: 2,
                            per_animal: None,
                            cost: vec![(Good::Clay, 1)],
                        },
                        crate::cards::ChoiceGainOption {
                            good: Good::Grain,
                            amount: 3,
                            per_animal: None,
                            cost: vec![(Good::Clay, 3)],
                        },
                    ],
                },
                CardEffect::OnPlayCreateCardField {
                    allowed_crops: vec![
                        crate::model::Crop::Grain,
                        crate::model::Crop::Vegetable,
                    ],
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
        // B063 味見 (Tasting): cost 2 wood; 1 point; after using Lessons,
        // optionally exchange 1 grain for 4 food.
        CardDefinition {
            use_limit: None,
            id: "B063".to_owned(),
            kind: minor,
            cost: vec![(Good::Wood, 2)],
            points: 1,
            effects: vec![CardEffect::AfterWorkerOptionalExchange {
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
mod verified_band_b_tests {
    use super::super::*;

    /// Combined CardSet for band B tests that need band A prerequisites (e.g., B068 needs 2 occupations from band A).
    #[allow(dead_code)]
    fn band_b_test_card_set() -> CardSet {
        let mut definitions = Vec::new();
        definitions.extend(verified_band_a_cards());
        definitions.extend(verified_band_b_cards());
        CardSet { definitions }
    }

    fn applied(card_id: &str, spaces: &[Space], _players: usize) -> Player {
        let definitions = verified_band_b_cards();
        let mut player = Player::new(0, 0);
        player.played_cards.push(card_id.to_string());
        let set = CardSet { definitions };
        for &space in spaces {
            after_worker(&set, &mut player, space).unwrap();
        }
        player
    }

    #[test]
    fn b122_stone_from_clay_spaces_clay_from_stone_spaces() {
        // B122: clay_pit/hollow -> stone; western/eastern_quarry -> clay
        let p = applied(
            "B122",
            &[
                Space::ClayPit,
                Space::Hollow,
                Space::WesternQuarry,
                Space::EasternQuarry,
            ],
            2,
        );
        assert_eq!(p.supply.stone, 2); // clay_pit + hollow
        assert_eq!(p.supply.clay, 2); // western_quarry + eastern_quarry
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
    }

    #[test]
    fn b122_not_triggered_by_other_spaces() {
        let p = applied(
            "B122",
            &[
                Space::Forest,
                Space::ReedBank,
                Space::Fishing,
                Space::DayLaborer,
            ],
            2,
        );
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.clay, 0);
    }

    #[test]
    fn b122_playable_at_all_player_counts() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B122").unwrap();
        // No MinimumPlayers prerequisite, so playable at 2, 3, 4
        for players in [2, 3, 4] {
            let p = Player::new(0, 0);
            assert!(
                can_play(&set, card, &p, 1, 0),
                "B122 should be playable at {players} players"
            );
        }
    }

    #[test]
    fn b142_vegetable_from_grain_seeds_only() {
        let p = applied(
            "B142",
            &[Space::GrainSeeds, Space::Farmland, Space::GrainUtilization],
            3,
        );
        assert_eq!(p.supply.vegetable, 1); // only grain_seeds triggers
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b142_not_triggered_by_other_spaces() {
        let p = applied(
            "B142",
            &[
                Space::Forest,
                Space::ClayPit,
                Space::VegetableSeeds,
                Space::Cultivation,
            ],
            3,
        );
        assert_eq!(p.supply.vegetable, 0);
    }

    #[test]
    fn b142_requires_three_players() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B142").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )
        });
        assert!(
            has_min_players,
            "B142 should have MinimumPlayers(3) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "B142 should be playable via can_play"
        );
    }

    #[test]
    fn b144_not_triggered_by_other_spaces() {
        let p = applied(
            "B144",
            &[
                Space::Forest,
                Space::WesternQuarry,
                Space::ReedBank,
                Space::Fishing,
            ],
            3,
        );
        assert_eq!(p.supply.wood, 0);
        assert_eq!(p.supply.reed, 0);
    }

    #[test]
    fn b144_wood_from_clay_spaces_reed_from_clay_pit() {
        // B144: clay_pit/hollow -> wood; clay_pit -> reed
        let p = applied("B144", &[Space::ClayPit, Space::Hollow, Space::ClayPit], 3);
        assert_eq!(p.supply.wood, 3); // clay_pit + hollow + clay_pit
        assert_eq!(p.supply.reed, 2); // clay_pit + clay_pit
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.stone, 0);
    }

    #[test]
    fn b144_requires_three_players() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B144").unwrap();
        let has_min_players = card.effects.iter().any(|e| {
            matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                }
            )
        });
        assert!(
            has_min_players,
            "B144 should have MinimumPlayers(3) prerequisite"
        );
        let p = Player::new(0, 0);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "B144 should be playable via can_play"
        );
    }

    #[test]
    fn band_b_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        // A155 sits in the A-deck band pool rather than the B-deck one, but it
        // is covered here too: neither band pool may leak into the A/B
        // two-player preset.
        for id in [
            "B122", "B142", "B144", "B049", "B068", "B058", "A155", "B153",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn b068_creates_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1); // 1 food cost + 2 occupations prereq
                                       // Add 2 occupations to satisfy prerequisite
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        assert_eq!(p.fields(), 1, "B068 should create 1 field");
        assert_eq!(
            p.vegetable_only_fields.len(),
            1,
            "B068 field should be vegetable-only"
        );
        assert_eq!(p.supply.food, 0, "food cost paid");
        assert_eq!(p.card_points, 1, "B068 has 1 printed point");
    }

    #[test]
    fn b068_rejects_grain_on_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        // Try to sow grain on the vegetable-only field - should fail
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        let result = crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                cell: veg_field_idx,
                crop: Crop::Grain,
                extra: false,
            }],
        );
        assert!(
            result.is_err(),
            "grain sow on vegetable-only field should fail"
        );
    }

    #[test]
    fn b068_allows_vegetable_on_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        p.supply.vegetable = 1;
        crate::engine::sow(
            &mut p,
            &[crate::engine::Plant {
                cell: veg_field_idx,
                crop: Crop::Vegetable,
                extra: false,
            }],
        )
        .unwrap();
        assert!(matches!(
            p.farm[veg_field_idx].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                ..
            }
        ));
    }

    #[test]
    fn b068_save_resume_preserves_vegetable_only_field() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut hand = vec!["B068".into()];
        let mut p = Player::new(0, 1);
        p.played_cards.push("B122".into());
        p.played_cards.push("B142".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "B068",
            CardKind::MinorImprovement,
            0,
            0,
        )
        .unwrap();
        let veg_field_idx = *p.vegetable_only_fields.iter().next().unwrap();
        // Serialize and deserialize
        let json = serde_json::to_string(&p).unwrap();
        let p2: Player = serde_json::from_str(&json).unwrap();
        assert_eq!(
            p2.vegetable_only_fields,
            std::collections::BTreeSet::from([veg_field_idx])
        );
        assert!(matches!(
            p2.farm[veg_field_idx].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        ));
    }

    #[test]
    fn b058_is_minor_improvement_costing_wood_one_with_no_prerequisite() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B058").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B058 has no prerequisite (spec: prerequisites [])"
        );
        // Exactly the C106 vocabulary: OnPlayGain + HarvestFieldGain
        // (VegetablesHarvested); no new variant, event kind or saved field.
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::VegetablesHarvested,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );
    }

    /// B058-normal: the play path grants food 1 and pays the wood 1 cost.
    #[test]
    fn b058_play_grants_one_food_and_pays_wood_one() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        let mut hand = vec!["B058".to_owned()];
        play(
            &set,
            &mut hand,
            &mut p,
            "B058",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.wood, 0, "cost wood 1 is paid");
        assert_eq!(p.played_cards, vec!["B058"]);
    }

    /// B058-harvest: two growing vegetable fields grant 2 extra food; a grain
    /// field and vegetables already standing in the supply must not count.
    #[test]
    fn b058_harvest_grants_one_food_per_taken_vegetable() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B058".into());
        p.supply.vegetable = 5; // supply stock must never be miscounted
                                // 野菜畑2（生育中）＋麦畑1 → 野菜2に対して食料2。
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 2, "two vegetable fields -> +2 food");
        assert_eq!(p.supply.vegetable, 5, "supply vegetables are untouched");
        assert_eq!(p.supply.grain, 0, "a grain field yields nothing for B058");
    }

    /// B058-zero: a field phase that takes no vegetables grants no food, and
    /// a player without the card never gains the owner's bonus.
    #[test]
    fn b058_harvest_grants_zero_without_taken_vegetables() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B058".into());
        p.supply.vegetable = 4; // only on supply, not in fields
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        p.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.food, 0, "grain/empty fields -> no B058 food");
        let mut q = Player::new(1, 0);
        q.farm[1].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut q).unwrap();
        assert_eq!(q.supply.food, 0, "a non-owner never gains B058 food");
    }

    /// B153 寮長 (Housemaster): occupation, no cost, no printed points, the
    /// MinimumPlayers(4) prerequisite plus the doubled-lowest end-game bonus.
    #[test]
    fn b153_is_four_player_occupation_with_doubled_lowest_bonus() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B153").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::MajorImprovementsLowestDoubledThresholds,
                },
            ]
        );
    }

    /// Thresholds 5/7/9/11 pay 1/2/3/4 on the doubled total; the ordinary
    /// major-improvement points are not touched by the bonus.
    #[test]
    fn b153_thresholds_five_seven_nine_eleven() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        // All-1-point majors: n copies double the lowest one, so the doubled
        // total is n + 1 (4/6/8/10 copies land exactly on 5/7/9/11).
        let bonus = |count: usize| {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B153".into());
            p.improvements = vec![Improvement::Fireplace2; count];
            end_game_bonus(&set, &p)
        };
        assert_eq!(bonus(0), 0, "no major improvement -> no bonus");
        assert_eq!(bonus(3), 0, "doubled total 4 < 5");
        assert_eq!(bonus(4), 1, "doubled total 5 -> +1");
        assert_eq!(bonus(5), 1, "doubled total 6 still +1");
        assert_eq!(bonus(6), 2, "doubled total 7 -> +2");
        assert_eq!(bonus(7), 2, "doubled total 8 still +2");
        assert_eq!(bonus(8), 3, "doubled total 9 -> +3");
        assert_eq!(bonus(9), 3, "doubled total 10 still +3");
        assert_eq!(bonus(10), 4, "doubled total 11 -> +4");
    }

    /// The spec's [2, 3, 4] example: double the lowest score (2 -> 4), the
    /// doubled total is 11, and the stacked thresholds pay 4 points.
    #[test]
    fn b153_doubles_the_lowest_score_and_pays_the_top_threshold() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B153".into());
        p.improvements.extend([
            Improvement::ClayOven,
            Improvement::StoneOven,
            Improvement::Well,
        ]);
        assert_eq!(end_game_bonus(&set, &p), 4, "doubled total 11 -> +4");
    }

    /// A tied lowest score is doubled exactly once (BGA plays it that way:
    /// Well + ClayOven + Basketry scores 4+4+2 = 10 -> +3, not 12 -> +4).
    #[test]
    fn b153_doubles_only_one_of_the_tied_lowest_scores() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B153".into());
        p.improvements.extend([
            Improvement::Well,
            Improvement::ClayOven,
            Improvement::Basketry,
        ]);
        assert_eq!(end_game_bonus(&set, &p), 3, "4+4+2 = 10 -> +3");
        // Two tied lowest scores: ClayOven 2 + Basketry 2 tie, StoneOven 3;
        // only one of the tied 2s doubles, so 4+2+3 = 9 -> +3. Doubling
        // both tied scores would give 4+4+3 = 11 -> +4, which BGA does not
        // pay (the wiki play report for 4+2+2 paid 3, not 4).
        let mut q = Player::new(0, 0);
        q.played_cards.push("B153".into());
        q.improvements.extend([
            Improvement::ClayOven,
            Improvement::Basketry,
            Improvement::StoneOven,
        ]);
        assert_eq!(end_game_bonus(&set, &q), 3, "4+2+3 = 9 -> +3");
        // A lone 1-point major doubles to 2: Well 4 + Fireplace2 -> 4+2 = 6,
        // which clears only the 5 threshold (6 < 7).
        let mut r = Player::new(0, 0);
        r.played_cards.push("B153".into());
        r.improvements
            .extend([Improvement::Well, Improvement::Fireplace2]);
        assert_eq!(end_game_bonus(&set, &r), 1, "4+2 = 6 -> +1");
    }

    #[test]
    fn b059_metadata_and_effect_shape() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B059").expect("B059 must be defined");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B059 has no prerequisites (spec: prerequisites [])"
        );
        assert_eq!(
            card.effects,
            vec![CardEffect::OnPlayGainBySpace {
                space: Space::MajorImprovement,
                good: Good::Food,
                on_space_amount: 4,
                other_amount: 2,
            }]
        );
        assert_eq!(card.effects[0].public_tag(), "on_play_gain_by_space");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);

        for players in [2, 3, 4] {
            let mut p = Player::new(0, 0);
            p.supply.wood = 1;
            assert!(
                can_play(&set, card, &p, 1, 0),
                "B059 must be playable with 1 wood at {players} players"
            );
            p.supply.wood = 0;
            assert!(
                !can_play(&set, card, &p, 1, 0),
                "B059 must not be playable with 0 wood at {players} players"
            );
        }

        let preset = verified_basic_card_set(2).unwrap();
        assert!(
            preset.definition("B059").is_none(),
            "B059 must stay out of verified_basic_card_set"
        );
    }

    #[test]
    fn b059_dispatch_by_space_grants_expected_food() {
        use crate::card_events::dispatch_play_with_accumulations_and_space;
        use crate::model::{Config, Game};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = verified_basic_card_set(2).unwrap();
        let b059 = verified_band_b_cards()
            .into_iter()
            .find(|c| c.id == "B059")
            .unwrap();
        set.definitions.push(b059);

        let cases: [(Option<Space>, u32); 5] = [
            (Some(Space::MajorImprovement), 4),
            (Some(Space::MeetingPlace), 2),
            (Some(Space::FamilyGrowthWithRoom), 2),
            (Some(Space::ModestFamilyGrowth), 2),
            (None, 2),
        ];

        for (played_on_space, expected_food) in cases {
            let mut game = Game::with_cards(Config::default(), set.clone()).unwrap();
            game.public.players[0].supply.food = 0;
            game.public.players[0].played_cards.push("B059".to_owned());
            let mut acc = BTreeMap::new();
            let mut delayed_well = BTreeMap::new();
            let used = BTreeSet::new();
            let mut budget = 100;
            let mut uses = BTreeMap::new();
            let limits = BTreeMap::new();
            let mut pending = None;

            dispatch_play_with_accumulations_and_space(
                &set,
                0,
                "B059",
                0,
                &mut game.cards,
                &mut game.public.players,
                &mut acc,
                &mut game.public.improvement_market,
                &mut delayed_well,
                1,
                &used,
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                played_on_space == Some(Space::MajorImprovement)
                    || played_on_space == Some(Space::MeetingPlace),
                played_on_space,
            )
            .expect("B059 dispatch must succeed");

            assert_eq!(
                game.public.players[0].supply.food, expected_food,
                "played_on_space={played_on_space:?} must grant {expected_food} food"
            );
            assert!(pending.is_none());
        }
    }

    /// B147 緑衣の狩人 (Green Huntsman): occupation, no cost, 0 points, the
    /// MinimumPlayers(3) prerequisite (spec eligibility "2": "no") and one
    /// AfterWorkerOptionalPayGoodGainAnimal row per wood accumulation space
    /// (Forest / Copse / Grove), each paying 1 grain for 1 boar.
    #[test]
    fn b147_is_three_plus_player_occupation_with_three_wood_space_rows() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B147").unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.effects,
            vec![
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
            ]
        );
    }

    /// Drive the after-worker dispatch for B147 on `space` with `grain`
    /// in supply and return the paused decision (if any).
    fn b147_after_worker_decision(
        space: Space,
        grain: u32,
    ) -> Option<crate::pending::PendingDecision> {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use std::collections::BTreeMap;
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B147".into());
        p.supply.grain = grain;
        let mut cards = CardState::default();
        let mut players = vec![p];
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
        let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        pending
    }

    /// Contract data/bga-card-tests/B147.json B147-normal: using a wood
    /// cumulative space with pay_grain true spends exactly 1 grain and gains
    /// exactly 1 boar.
    #[test]
    fn b147_normal_pays_one_grain_for_one_boar() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 2;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Contract data/bga-card-tests/B147.json B147-not-triggered: without
    /// paying grain no boar is gained and nothing is spent.
    #[test]
    fn b147_declined_gains_nothing_and_spends_nothing() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Forest, 1)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 1;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            false,
        )
        .expect("declining the optional decision succeeds");
        assert_eq!(p.supply.grain, 1, "decline spends nothing");
        assert_eq!(p.animal_count(Animal::Boar), 0, "decline gains no boar");
    }

    /// An owner without grain gets no decision (same board result as a
    /// decline), and a non-wood space never triggers the effect.
    #[test]
    fn b147_not_triggered_without_grain_or_on_other_spaces() {
        assert!(b147_after_worker_decision(Space::Grove, 0).is_none());
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }

    /// Copse (林) is the second wood accumulation space row; the headless
    /// one-shot default declines the optional pay (B017/B060 precedent).
    #[test]
    fn b147_copse_row_pays_and_headless_default_declines() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Copse, 1)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 1;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        // Headless one-shot default: the optional payment is declined.
        let resolution = decision
            .kind
            .default_resolution()
            .expect("B147 is on the headless decline list");
        assert!(matches!(
            resolution,
            crate::pending::PendingResolution::Custom { .. }
        ));
    }

    /// Issue #2346: paying grain after using a wood accumulation space
    /// resolves the optional effect (1 grain -> 1 boar) and the dispatch
    /// completes (space use is not blocked).
    #[test]
    fn b147_pays_wheat_after_wood_space_resolves() {
        use std::collections::BTreeMap;
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let mut p = Player::new(0, 0);
        p.supply.grain = 2;
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            true,
        )
        .expect("optional decision resolution applies");
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Issue #2346: when the owner has zero grain, no decision is offered
    /// (the optional effect does not trigger), and the after-worker
    /// dispatch completes without pausing — the space use itself is not
    /// blocked by the card.
    #[test]
    fn b147_no_trigger_when_wheat_is_zero_and_space_use_still_completes() {
        // No pending decision is created when grain is zero.
        assert!(
            b147_after_worker_decision(Space::Grove, 0).is_none(),
            "no decision when grain is zero"
        );
        assert!(
            b147_after_worker_decision(Space::Forest, 0).is_none(),
            "no decision when grain is zero on Forest"
        );
        assert!(
            b147_after_worker_decision(Space::Copse, 0).is_none(),
            "no decision when grain is zero on Copse"
        );
        // Non-wood spaces never trigger the effect regardless of grain.
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }

    // ---- B141 畑の世話人 (Field Caretaker) ----

    /// Three-player fixture whose start player holds B141 and begins with
    /// `clay` in supply. B141 enters the default 3-player pool with the
    /// band; it is moved into the start player's hand by swapping it with
    /// one of that seat's other occupations so every hand keeps its seven
    /// occupations and seven minor improvements.
    fn b141_test_game(clay: u32) -> (crate::model::Game, usize) {
        use crate::model::{Config, Game};
        // The production 3-player set: `Game::new` would deal from an empty
        // `CardSet::default()`, and the raw band pool cannot project at 3
        // players (its MinimumPlayers(4) cards would fail
        // `projected_for_players`). `card_set_for_game(3, true)` is exactly
        // what a real 3-player game deals from, B141 included.
        let mut game = Game::with_cards(
            Config {
                seed: 7,
                additional_action_space_enabled: false,
                players: 3,
            },
            crate::cards::card_set_for_game(3, true),
        )
        .expect("the default 3-player card set projects and validates");
        let owner = game.public.start_player;
        let (from, pos) = game
            .cards
            .hands
            .iter()
            .enumerate()
            .find_map(|(i, hand)| hand.iter().position(|id| id == "B141").map(|p| (i, p)))
            .or_else(|| {
                game.cards
                    .undealt
                    .iter()
                    .position(|id| id == "B141")
                    .map(|p| (usize::MAX, p))
            })
            .expect("B141 is dealt or undealt in the default 3-player pool");
        if from != owner {
            let occ = game.cards.hands[owner]
                .iter()
                .position(|id| {
                    game.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation && id != "B141")
                })
                .expect("the owner holds another occupation to swap");
            let swapped = game.cards.hands[owner][occ].clone();
            game.cards.hands[owner][occ] = "B141".to_owned();
            if from == usize::MAX {
                game.cards.undealt[pos] = swapped;
            } else {
                game.cards.hands[from][pos] = swapped;
            }
        }
        game.public.players[owner].supply.set(Good::Clay, clay);
        (game, owner)
    }

    #[test]
    fn b141_card_definition_matches_printed_text() {
        let set = band_b_test_card_set();
        let card = set.definition("B141").expect("B141 is registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "printed cost: none");
        assert_eq!(card.points, 0, "printed victory points: none");
        assert!(
            matches!(
                card.effects.first(),
                Some(CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3)
                })
            ),
            "eligibility 3+/4+ rides the leading MinimumPlayers(3) guard"
        );
        let options = card
            .effects
            .iter()
            .find_map(|e| match e {
                CardEffect::OnPlayChoiceGain { options } => Some(options),
                _ => None,
            })
            .expect("the optional exchange rides OnPlayChoiceGain");
        let rates: Vec<_> = options
            .iter()
            .map(|o| (o.cost.clone(), o.good, o.amount))
            .collect();
        assert_eq!(
            rates,
            vec![
                (vec![(Good::Clay, 0)], Good::Grain, 1),
                (vec![(Good::Clay, 1)], Good::Grain, 2),
                (vec![(Good::Clay, 3)], Good::Grain, 3),
            ],
            "printed rates: 0/1/3 clay -> 1/2/3 grain"
        );
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::OnPlayCreateCardField { allowed_crops }
                    if allowed_crops
                        == &vec![crate::model::Crop::Grain, crate::model::Crop::Vegetable]
            )),
            "the card counts as one grain/vegetable field"
        );
    }

    #[test]
    fn b141_normal_exchange_via_lessons() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(3);
        let fields_before = game.public.players[owner].fields();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationChoice {
                card_id: "B141".to_owned(),
                option: 2,
            },
        })
        .expect("3 clay buys the 3-grain exchange");
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 0, "3 clay is paid");
        assert_eq!(p.supply.grain, 3, "3 grain is received");
        assert_eq!(p.fields(), fields_before + 1, "the card counts as 1 field");
        assert!(
            p.played_cards.iter().any(|id| id == "B141"),
            "the occupation moved to the played area"
        );
    }

    #[test]
    fn b141_free_exchange_via_lessons() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(0);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationChoice {
                card_id: "B141".to_owned(),
                option: 0,
            },
        })
        .expect("the 0-clay exchange is always affordable");
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 0, "nothing is paid");
        assert_eq!(p.supply.grain, 1, "1 grain is received");
        assert_eq!(p.fields(), 1, "the card counts as 1 field");
    }

    #[test]
    fn b141_declined_exchange_via_lessons() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(3);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationChoice {
                card_id: "B141".to_owned(),
                option: 3,
            },
        })
        .expect("declining the optional exchange is legal");
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 3, "no clay is paid");
        assert_eq!(p.supply.grain, 0, "no grain is received");
        assert_eq!(p.fields(), 1, "the field counts even when declined");
    }

    #[test]
    fn b141_plain_play_is_rejected() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(3);
        let err = game
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B141".to_owned(),
                },
            })
            .expect_err("a choice-gated occupation cannot resolve through plain PlayOccupation");
        assert!(
            err.contains("requires a choice"),
            "fail closed with the choice message, got: {err}"
        );
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 3, "the aborted play rolled back");
        assert_eq!(p.fields(), 0, "no field was registered");
        assert!(
            !p.played_cards.iter().any(|id| id == "B141"),
            "B141 stays in hand"
        );
    }

    #[test]
    fn b141_unpayable_exchange_is_rejected() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(1);
        let err = game
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupationChoice {
                    card_id: "B141".to_owned(),
                    option: 2,
                },
            })
            .expect_err("3 clay cannot be paid from a supply of 1");
        assert!(
            err.contains("cannot pay"),
            "fail closed on the unpayable cost, got: {err}"
        );
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 1, "the aborted play rolled back");
        assert_eq!(p.supply.grain, 0, "no grain was granted");
        assert_eq!(p.fields(), 0, "no field was registered");
    }

    #[test]
    fn b141_out_of_range_option_is_rejected() {
        use crate::engine::{Action, Detail};
        let (mut game, owner) = b141_test_game(3);
        let err = game
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupationChoice {
                    card_id: "B141".to_owned(),
                    option: 4,
                },
            })
            .expect_err("only the three printed options (and decline) exist");
        assert!(
            err.contains("out of range"),
            "fail closed on the index, got: {err}"
        );
        let p = &game.public.players[owner];
        assert_eq!(p.supply.clay, 3, "the aborted play rolled back");
        assert_eq!(p.fields(), 0, "no field was registered");
    }

    #[test]
    fn b141_projection_grants_field_and_default_exchange() {
        let set = band_b_test_card_set();
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Clay, 0);
        let mut hand = vec!["B141".to_owned()];
        crate::cards::play(
            &set,
            &mut hand,
            &mut player,
            "B141",
            CardKind::Occupation,
            1,
            0,
        )
        .expect("projection play succeeds");
        assert_eq!(player.supply.grain, 1, "default picks the free exchange");
        assert_eq!(player.fields(), 1, "the projection grants the field too");
        assert!(hand.is_empty(), "the card left the hand");
    }

    // ---------------- B039 機織り機 (Loom) ----------------

    fn b039_set() -> CardSet {
        CardSet {
            definitions: verified_band_b_cards(),
        }
    }

    #[test]
    fn b039_definition_matches_bga_spec() {
        let set = b039_set();
        let card = set.definition("B039").expect("B039 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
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
            ]
        );
    }

    #[test]
    fn b039_legal_play_requires_two_occupations_and_two_wood() {
        let set = b039_set();
        let mut hand = vec!["B039".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.wood = 2;

        // 0 occupations -> refused.
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 1 occupation -> still refused.
        p.played_cards.push("B094".into());
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations but only 1 wood -> refused (printed cost is 2 wood).
        p.played_cards.push("B111".into());
        p.supply.wood = 1;
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations and 2 wood -> succeeds and pays 2 wood.
        p.supply.wood = 2;
        play(
            &set,
            &mut hand,
            &mut p,
            "B039",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.wood, 0);
        assert!(p.played_cards.iter().any(|id| id == "B039"));
    }

    #[test]
    fn b039_dispatcher_harvest_field_sheep_thresholds() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = b039_set();
        let cases = [(0u32, 0u32), (1, 1), (3, 1), (4, 2), (6, 2), (7, 3), (9, 3)];
        for (sheep, expected_food) in cases {
            let mut cards = CardState::default();
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("B039".into());
            if sheep > 0 {
                players[0].pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = 100;
            let mut card_uses = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;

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
                players[0].supply.food, expected_food,
                "dispatcher harvest food mismatch for {sheep} sheep"
            );
        }

        // Sheep alone never grant field-phase food without B039 in play.
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![5, 6, 7],
            animal: Some(Animal::Sheep),
            quantity: 7,
        });
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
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
            players[0].supply.food, 0,
            "no B039 in play, no field-phase food"
        );
    }

    #[test]
    fn b039_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = b039_set();
        for (sheep, expected_food) in [(0u32, 0u32), (1, 1), (4, 2), (7, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B039".into());
            if sheep > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            harvest_field_rewards(&set, &mut p).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "legacy harvest food mismatch for {sheep} sheep"
            );
        }
    }

    #[test]
    fn b039_end_game_bonus_one_point_per_three_sheep() {
        let set = b039_set();
        for (sheep, expected_bonus) in [(0u32, 0i32), (2, 0), (3, 1), (6, 2), (8, 2), (9, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("B039".into());
            if sheep > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Sheep),
                    quantity: sheep,
                });
            }
            assert_eq!(
                end_game_bonus(&set, &p),
                expected_bonus,
                "end-game bonus mismatch for {sheep} sheep"
            );
        }
    }

    #[test]
    fn b031_definition_matches_the_printed_card() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B031").expect("B031 must be registered");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "B031 is printed without a cost");
        assert_eq!(card.points, 1, "B031 prints 1 victory point");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::HasImprovement(Improvement::Pottery)
                }
            )),
            "the printed prerequisite 製陶所(またはその改良進歩) resolves to the major Pottery"
        );
        assert!(
            card.effects.iter().any(|e| matches!(
                e,
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::UnusedFarmAdjacentPair
                }
            )),
            "the printed scoring effect is the adjacent-unused-pair bonus"
        );
    }

    #[test]
    fn b031_prerequisite_requires_the_major_pottery() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B031").expect("B031 must be registered");
        let mut p = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without any major improvement the prerequisite fails"
        );
        p.improvements.push(Improvement::Well);
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "a different major improvement does not satisfy 製陶所"
        );
        p.improvements.push(Improvement::Pottery);
        assert!(
            can_play(&set, card, &p, 1, 0),
            "owning the Pottery satisfies the printed prerequisite"
        );
    }

    #[test]
    fn b031_scoring_two_when_two_unused_spaces_are_adjacent() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Default farm: rooms at cells 0 and 5, the other 13 cells Empty
        // without stables — cells 1 and 6 share an edge, so a pair exists.
        assert_eq!(
            end_game_bonus(&set, &p),
            2,
            "two adjacent unused farmyard spaces grant the printed +2"
        );
        // Without the card in play the bonus cannot fire.
        let q = Player::new(0, 0);
        assert_eq!(end_game_bonus(&set, &q), 0);
    }

    #[test]
    fn b031_scoring_zero_when_no_two_unused_spaces_touch() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Checkerboard: every even-index cell becomes a field. Orthogonal
        // steps are ±1 and ±5 (both odd), so neighbours always differ in
        // index parity — the remaining Empty cells (all odd indices) can
        // never share an edge.
        for cell in [2usize, 4, 6, 8, 10, 12, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(
            end_game_bonus(&set, &p),
            0,
            "isolated unused spaces grant no bonus"
        );
    }

    #[test]
    fn b031_scoring_a_stable_uses_the_empty_space() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut p = Player::new(0, 0);
        p.played_cards.push("B031".into());
        // Only cells 1 and 6 stay Empty (they share an edge); every other
        // non-room cell becomes a field, so that pair alone carries the +2.
        for cell in [2usize, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert_eq!(end_game_bonus(&set, &p), 2, "the adjacent pair scores");
        // A stable on one half of the pair makes that space used, so no two
        // unused spaces remain adjacent.
        p.farm[6].stable = true;
        assert_eq!(
            end_game_bonus(&set, &p),
            0,
            "a stable on the empty space breaks the pair"
        );
    }

    #[test]
    fn b031_is_registered_and_stays_out_of_the_two_player_preset() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "B031"),
            "B031 must be registered from verified_band_b_cards"
        );
        let preset = verified_basic_card_set(2).expect("two-player preset");
        assert!(
            preset.definition("B031").is_none(),
            "the band pool stays out of the A/B two-player preset (experimental pool only)"
        );
    }
}

/// Test module for verified_b_afterworker_simple_cards (B017, B047, B051, B060, B063).
#[cfg(test)]
mod verified_b_afterworker_simple_tests {
    use super::super::*;
    use crate::card_events::dispatch_after_worker;
    use crate::cards::CardState;
    use std::collections::BTreeMap;

    fn set() -> CardSet {
        CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        }
    }

    /// Drive the after-worker dispatch and resolve the optional decision
    /// (B017/B060/B063) with the caller's choice. The contract's
    /// "use the card" cases accept; the declined cases pass `false`.
    /// Returns the public accumulation map so the B017 accumulation-return
    /// contract (space_wood_delta +2) can be asserted.
    fn after_worker_simple_choice(
        set: &CardSet,
        player: &mut Player,
        space: Space,
        confirmed: bool,
    ) -> BTreeMap<Space, u32> {
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well = BTreeMap::new();
        let mut mirror = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        dispatch_after_worker(
            set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            1,
            0,
            &used_spaces,
            &mut accumulations,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut mirror,
        )
        .unwrap();
        if let Some(decision) = pending {
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut mirror,
                Some(&mut accumulations),
                1,
                confirmed,
            )
            .expect("optional decision resolution applies");
        }
        *player = players[0].clone();
        accumulations
    }

    fn after_worker_simple(set: &CardSet, player: &mut Player, space: Space) {
        // The accepted case: the owner chooses to use the optional effect.
        after_worker_simple_choice(set, player, space, true);
    }

    // B017 森林鋤 (Forest Plow): cost 1 wood; after using Forest/Copse/Grove,
    // may pay 2 wood to plow 1 field. The wood stays on the accumulation space.
    #[test]
    fn b017_plows_field_on_forest_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3; // 2 for effect + 1 to have some
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, true);
        assert_eq!(p.supply.wood, 1); // 3 - 2 paid
                                      // Field should be plowed
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
        // The paid wood stays on the used accumulation space (spec
        // `return_to: accumulation_space`; contract B017-normal
        // space_wood_delta +2). Only the 2 paid wood returns.
        assert_eq!(accums.get(&Space::Forest).copied(), Some(2));
    }

    // Contract data/bga-card-tests/B017.json B017-normal: setup wood 2 ->
    // wood_delta -2, fields_delta +1, space_wood_delta +2.
    #[test]
    fn b017_paying_wood_returns_it_to_the_accumulation_space() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 2;
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, true);
        assert_eq!(p.supply.wood, 0, "wood_delta -2");
        let fields = p
            .farm
            .iter()
            .filter(|c| matches!(c.tile, Tile::Field { .. }))
            .count();
        assert_eq!(fields, 1, "fields_delta +1");
        assert_eq!(
            accums.get(&Space::Forest).copied(),
            Some(2),
            "space_wood_delta +2"
        );
    }

    // Contract B017-declined: setup wood 2, use_card false -> wood_delta 0.
    // The owner can pay but declines: nothing is paid, plowed or accumulated.
    #[test]
    fn b017_declined_when_paying_is_possible() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 2;
        let accums = after_worker_simple_choice(&s, &mut p, Space::Forest, false);
        assert_eq!(p.supply.wood, 2, "a decline pays nothing");
        assert!(
            !p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })),
            "a decline plows nothing"
        );
        assert!(
            accums.get(&Space::Forest).copied().unwrap_or(0) == 0,
            "a decline accumulates nothing"
        );
    }

    #[test]
    fn b017_plows_field_on_copse_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3;
        after_worker_simple(&s, &mut p, Space::Copse);
        assert_eq!(p.supply.wood, 1);
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_plows_field_on_grove_when_paying_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 3;
        after_worker_simple(&s, &mut p, Space::Grove);
        assert_eq!(p.supply.wood, 1);
        assert!(p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_declined_when_insufficient_wood() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 1; // Not enough to pay 2
        after_worker_simple(&s, &mut p, Space::Forest);
        assert_eq!(p.supply.wood, 1); // No wood spent
                                      // No field plowed
        assert!(!p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_not_triggered_by_other_spaces() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B017".into());
        p.supply.wood = 5;
        after_worker_simple(&s, &mut p, Space::ClayPit);
        after_worker_simple(&s, &mut p, Space::Fishing);
        after_worker_simple(&s, &mut p, Space::DayLaborer);
        assert_eq!(p.supply.wood, 5); // No wood spent
        assert!(!p.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. })));
    }

    #[test]
    fn b017_cost_and_points() {
        let s = set();
        let card = s.definition("B017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    // B047 ニシン鍋 (Herring Pot): cost 1 clay; after using Fishing,
    // place 1 food on each of the next 3 round spaces.
    #[test]
    fn b047_schedules_food_on_next_three_rounds() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B047".into());
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // Food scheduled on rounds 6, 7, 8
        assert_eq!(well.get(&6), Some(&vec![0]));
        assert_eq!(well.get(&7), Some(&vec![0]));
        assert_eq!(well.get(&8), Some(&vec![0]));
        assert_eq!(well.get(&9), None);
    }

    #[test]
    fn b047_twice_accumulates() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let mut used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        // First Fishing at round 5
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        used_spaces.clear();
        // Second Fishing at round 5 (same round)
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        // Each use schedules 3 food, so 2 uses = 6 food on each of rounds 6,7,8
        assert_eq!(well.get(&6), Some(&vec![0, 0]));
        assert_eq!(well.get(&7), Some(&vec![0, 0]));
        assert_eq!(well.get(&8), Some(&vec![0, 0]));
    }

    // P1-2 (PR #425 Round 1 review): a card-scheduled well reservation must
    // land in BOTH `delayed_well` (the source of truth) and the public mirror
    // `well_food_schedule` (PR #265 Finding A — buy_improvement writes both),
    // and `start_round` must grant the real food from the source of truth.
    #[test]
    fn b047_schedule_writes_both_well_maps_and_grants_food() {
        use crate::model::{Config, Game};

        let s = set();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well = BTreeMap::new();
        let mut mirror = BTreeMap::new();
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5 -> reserves rounds 6, 7, 8
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut mirror,
        )
        .unwrap();

        // Both maps carry the identical reservation (no public-only divergence).
        for round in [6u8, 7, 8] {
            assert_eq!(
                well.get(&round),
                Some(&vec![0]),
                "delayed_well must hold round {round}"
            );
            assert_eq!(
                mirror.get(&round),
                Some(&vec![0]),
                "public mirror must hold round {round}"
            );
        }
        assert_eq!(well, mirror, "mirror must equal the source of truth");

        // start_round grants the real food from the source of truth and consumes
        // both entries (same pattern as
        // mcts::tests::start_round_preserves_well_and_card_limits).
        let mut game = Game::with_cards(
            Config {
                seed: 7,
                ..Config::default()
            },
            verified_basic_card_set(2).unwrap(),
        )
        .unwrap();
        game.public.round = 5;
        game.delayed_well = well;
        game.public.well_food_schedule = mirror;
        let food_before = game.public.players[0].supply.food;
        game.start_round().expect("start_round must succeed");
        assert_eq!(game.public.round, 6);
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 1,
            "the reserved well food must be granted when round 6 starts"
        );
        assert!(!game.delayed_well.contains_key(&6));
        assert!(!game.public.well_food_schedule.contains_key(&6));
    }
    #[test]
    fn b047_not_triggered_by_other_spaces() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B047".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty());
    }

    #[test]
    fn b047_cost_and_points() {
        let s = set();
        let card = s.definition("B047").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 1)]);
        assert_eq!(card.points, 0);
    }

    // B051 採掘シャベル (Digging Spade): cost 1 wood; playable from round 7;
    // after using a brick (clay) accumulation space (Clay Pit / Hollow), gain
    // food equal to the number of wild boars.
    #[test]
    fn b051_gains_food_per_boar_on_hollow() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 3,
        });
        after_worker_simple(&s, &mut p, Space::Hollow);
        assert_eq!(p.supply.food, 3); // 3 boars * 1
    }

    #[test]
    fn b051_hollow_and_clay_pit_do_not_stack_on_one_use() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        // One Clay Pit use must fire only the Clay Pit entry (food 2, not 4).
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 2);
        // A later Hollow use fires the Hollow entry once more.
        after_worker_simple(&s, &mut p, Space::Hollow);
        assert_eq!(p.supply.food, 4);
    }

    #[test]
    fn b051_gains_food_per_boar_on_clay_pit() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        // Add 3 wild boars
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 3,
        });
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 3); // 3 boars * 1
    }

    #[test]
    fn b051_zero_when_no_boars() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        after_worker_simple(&s, &mut p, Space::ClayPit);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b051_round_prerequisite_enforced() {
        let s = set();
        let card = s.definition("B051").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        // Round 6 -> cannot play (minimum round 7)
        assert!(!can_play(&s, card, &p, 6, 0));
        // Round 7 -> can play
        assert!(can_play(&s, card, &p, 7, 0));
    }

    #[test]
    fn b051_too_early_cannot_play() {
        let s = set();
        let card = s.definition("B051").unwrap();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        // Round 1 -> cannot play
        assert!(!can_play(&s, card, &p, 1, 0));
    }

    #[test]
    fn b051_not_triggered_by_other_spaces() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B051".into());
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        after_worker_simple(&s, &mut p, Space::Forest);
        after_worker_simple(&s, &mut p, Space::Fishing);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b051_cost_and_points() {
        let s = set();
        let card = s.definition("B051").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
    }

    // B060 仕込み水 (Brewing Water): free cost; after using Fishing,
    // may pay 1 grain to place 1 food on each of the next 6 round spaces.
    #[test]
    fn b060_schedules_food_on_next_six_rounds_when_paying_grain() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5, // round 5
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        if let Some(decision) = pending {
            // B060 is optional: the accepted contract cases confirm the pay.
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut std::collections::BTreeMap::new(),
                None,
                5,
                true,
            )
            .expect("optional decision resolution applies");
        }
        // Food scheduled on rounds 6, 7, 8, 9, 10, 11
        for r in 6..=11 {
            assert_eq!(well.get(&r), Some(&vec![0]), "round {r} should have food");
        }
        assert_eq!(well.get(&12), None);
        // Grain should be spent
        assert_eq!(players[0].supply.grain, 0);
    }

    // Contract data/bga-card-tests/B060.json B060-decline: setup grain 1,
    // pay_grain false -> rounds_with_food 0. The owner can pay but declines:
    // nothing is paid and nothing is scheduled.
    #[test]
    fn b060_declined_when_paying_is_possible() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        let decision = pending.expect("an affordable owner gets the choice");
        crate::card_events::apply_after_worker_optional_decision(
            &decision,
            &mut players[0],
            &mut well,
            &mut std::collections::BTreeMap::new(),
            None,
            5,
            false, // declined
        )
        .expect("optional decision resolution applies");
        assert!(well.is_empty(), "rounds_with_food 0");
        assert_eq!(players[0].supply.grain, 1, "a decline pays nothing");
    }

    #[test]
    fn b060_declined_when_insufficient_grain() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 0; // Cannot pay
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty(), "no food scheduled when grain not paid");
    }

    #[test]
    fn b060_late_round_schedules_only_up_to_14() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B060".into());
        p.supply.grain = 1;
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![p];
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        // Round 12 -> schedules on 13, 14 only (15+ don't exist)
        dispatch_after_worker(
            &s,
            0,
            Space::Fishing,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            12,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        if let Some(decision) = pending {
            // B060 is optional: the accepted contract cases confirm the pay.
            crate::card_events::apply_after_worker_optional_decision(
                &decision,
                &mut players[0],
                &mut well,
                &mut std::collections::BTreeMap::new(),
                None,
                12,
                true,
            )
            .expect("optional decision resolution applies");
        }
        assert_eq!(well.get(&13), Some(&vec![0]));
        assert_eq!(well.get(&14), Some(&vec![0]));
        assert_eq!(well.get(&15), None);
        assert_eq!(well.get(&16), None);
    }

    #[test]
    fn b060_headless_fishing_declines_the_grain_payment() {
        let config = crate::model::Config::default();
        let mut game =
            crate::model::Game::with_cards(config, crate::cards::card_set_for_game(2, true))
                .unwrap();
        let seat = game.public.active_player;
        game.public.players[seat].played_cards.push("B060".into());
        game.public.players[seat].supply.grain = 1;
        let action = crate::engine::Action {
            space: Space::Fishing,
            detail: crate::engine::Detail::None,
        };
        let mut headless = game.clone();
        let crate::pending::Transition::Paused(pending) =
            game.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("the interactive payment must remain available")
        };
        assert_eq!(pending.player, seat);
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .unwrap();
        headless.apply(action).unwrap();
        assert!(!headless.has_pending());
        assert_eq!(headless.public.players[seat].supply.grain, 1);
        assert_eq!(headless.state_hash(), game.state_hash());
    }

    #[test]
    fn b060_not_triggered_by_other_spaces() {
        let s = set();
        let mut well = BTreeMap::new();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B060".into());
        players[0].supply.grain = 1;
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &s,
            0,
            Space::Forest,
            None,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert!(well.is_empty());
    }

    #[test]
    fn b060_cost_and_points() {
        let s = set();
        let card = s.definition("B060").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
    }

    // B063 味見 (Tasting): cost 2 wood; 1 point; after using Lessons,
    // optionally exchange 1 grain for 4 food.
    #[test]
    fn b063_exchanges_grain_for_food_on_lessons() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B063".into());
        p.supply.grain = 1;
        after_worker_simple(&s, &mut p, Space::Lessons);
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 4);
    }

    // Contract data/bga-card-tests/B063.json B063-decline: setup grain 1,
    // exchange false -> grain/food delta 0. The owner can exchange but
    // declines: both goods stay put.
    #[test]
    fn b063_declined_when_exchange_is_possible() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B063".into());
        p.supply.grain = 1;
        after_worker_simple_choice(&s, &mut p, Space::Lessons, false);
        assert_eq!(p.supply.grain, 1, "a decline gives no grain");
        assert_eq!(p.supply.food, 0, "a decline receives no food");
    }

    #[test]
    fn b063_declined_when_no_grain() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B063".into());
        p.supply.grain = 0;
        after_worker_simple(&s, &mut p, Space::Lessons);
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b063_not_triggered_by_other_spaces() {
        let s = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("B063".into());
        p.supply.grain = 5;
        after_worker_simple(&s, &mut p, Space::Forest);
        after_worker_simple(&s, &mut p, Space::ClayPit);
        after_worker_simple(&s, &mut p, Space::Fishing);
        assert_eq!(p.supply.grain, 5);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b063_cost_and_points() {
        let s = set();
        let card = s.definition("B063").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 2)]);
        assert_eq!(card.points, 1);
    }

    // Regression (PR #1857 m7 seeded benchmark): every Lessons use of a B063
    // owner holding grain pauses the play for the printed 「1穀物を食料4個に
    // 変えてもよい」 exchange, and the one-shot `apply` contract (batch runs,
    // the AI policies and the seeded benchmark) cannot represent that pause.
    // The headless default now declines the optional exchange (contract
    // B063-decline), while the interactive path keeps the real decision; both
    // answers must land on the same state hash.
    #[test]
    fn b063_headless_lessons_declines_the_grain_exchange() {
        use crate::engine::{Action, Detail};
        use crate::model::Game;
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        // B063 味見 lives in the after-worker simple pool (the same pool the
        // module's `set()` helper and the B033/B109 game tests read it from);
        // `verified_band_b_cards()` does not carry it, and the lookup used to
        // panic there before GitHub Actions ran this regression test.
        let b063 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B063")
            .unwrap();
        set.definitions.push(b063);
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B063")
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        // B107 must actually sit in seat 0's hand for the Lessons play below.
        // The occupation pool keeps growing (B121/A121/A125/A116/... now all
        // precede B107), so an index-based take(7) silently drops it and the
        // play fails with "card is not in the player's hand" (CI, 789674a24).
        // Deal B107 explicitly and keep it out of the shared occupation
        // slices so neither seat draws it twice.
        let mut p0_hand = vec!["B063".to_owned(), "B107".to_owned()];
        p0_hand.extend(minors.iter().take(6).cloned());
        p0_hand.extend(
            occs.iter()
                .filter(|id| id.as_str() != "B107")
                .take(6)
                .cloned(),
        );
        let mut p1_hand: Vec<String> = minors.iter().skip(6).take(7).cloned().collect();
        p1_hand.extend(
            occs.iter()
                .filter(|id| id.as_str() != "B107")
                .skip(6)
                .take(7)
                .cloned(),
        );
        let mut game = Game::with_cards_and_hands_with_start_player(
            crate::model::Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Food, 5);
        // Play B063 itself so the owner has it in play for later Lessons uses.
        // MeetingPlace accepts minor improvements from round 1 (same path as
        // the B067/B033 game tests); the MajorImprovement round space is only
        // revealed in some seeds, so it is not reliably legal here.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B063".into(),
            },
        })
        .expect("playing B063 succeeds");
        // Opponent filler so seat 0 acts again with its second worker (same
        // turn-order pattern as the A055 game test).
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent filler succeeds");
        game.public.players[0].supply.set(Good::Grain, 1);
        let food_before = game.public.players[0].supply.get(Good::Food);

        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B107".into(),
            },
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless B063 declines the optional exchange");
        assert!(!headless.has_pending());
        assert_eq!(
            headless.public.players[0].supply.grain, 1,
            "a decline pays no grain"
        );
        assert_eq!(
            headless.public.players[0].supply.get(Good::Food),
            food_before,
            "a decline receives no food"
        );

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("the interactive Lessons play pauses for the printed choice");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": false }),
        })
        .expect("declining B063 resumes the Lessons play");
        assert_eq!(
            game.state_hash(),
            headless.state_hash(),
            "declined interactive play and the headless default agree"
        );
    }

    #[test]
    fn afterworker_simple_cards_absent_from_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "B017", "B047", "B051", "B060", "B063", "B067", "B075", "B133",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    #[test]
    fn b067_handcart_grants_grain_per_accumulation_worker_before_bake_bread() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement};

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_band_b_cards()
                .into_iter()
                .filter(|c| c.id == "B067"),
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "B067")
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
        let mut p0_hand = vec!["B067".to_owned()];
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
        game.public
            .improvement_market
            .retain(|&imp| imp != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public.players[0].supply.set(Good::Grain, 0);

        // Round 1: Seat 0 plays B067 via MeetingPlace and advances cleanly to Round 2.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B067".into(),
            },
        })
        .expect("playing B067 succeeds");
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
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();

        // Round 2: Seat 0 (start player) places 1 worker on an accumulation space (Forest),
        // then takes GrainUtilization and bakes the 1 grain granted by B067.
        if !game
            .public
            .revealed
            .contains(&crate::model::RoundCard::GrainUtilization)
        {
            game.public
                .revealed
                .push(crate::model::RoundCard::GrainUtilization);
        }
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("B067 grants 1 grain before baking bread");
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 2
        );
    }

    #[test]
    fn b034_reachable_and_requires_no_livestock() {
        let s = set();
        let def = s
            .definition("B034")
            .expect("B034 must be in verified_band_b_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);

        let mut p = Player::new(0, 0);
        assert!(prerequisites_met(&s, def, &p, 1));

        p.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![1],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        assert!(!prerequisites_met(&s, def, &p, 1));
    }

    #[test]
    fn b034_special_food_awards_bonus_once_when_all_accommodated() {
        use crate::anytime_free_action_ops::SpecialFoodState;

        let mut state = SpecialFoodState::default();
        let mut bp = 0i32;

        // Partial accommodation (e.g. 1 cooked) does not fire and keeps the card armed.
        assert_eq!(state.on_accumulation_livestock_taken(3, 2, &mut bp), 0);
        assert!(!state.triggered);
        assert_eq!(bp, 0);

        // First full accommodation awards bonus points equal to the number of animals taken.
        assert_eq!(state.on_accumulation_livestock_taken(4, 4, &mut bp), 4);
        assert!(state.triggered);
        assert_eq!(bp, 4);

        // Subsequent full accommodations do not fire a second time.
        assert_eq!(state.on_accumulation_livestock_taken(2, 2, &mut bp), 0);
        assert_eq!(bp, 4);
    }

    #[test]
    fn b133_village_peasant_woman_grants_end_scoring_vegetables_by_card_sets() {
        use crate::model::{Improvement, Player};
        use crate::score::score_with_cards;

        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|c| c.id == "B133"),
        );

        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B133")
            .map(|c| c.id.clone())
            .collect();

        let mut p = Player::new(0, 2);
        p.played_cards.push("B133".into());
        // 0 majors, 0 minors, 1 occupation => 0 sets => 0 vegetables (-1 pt)
        assert_eq!(score_with_cards(&p, &set).categories["vegetables"], -1);

        // 1 major, 1 minor, 1 occupation (B133) => 1 set => +1 vegetable (+1 pt)
        p.improvements.push(Improvement::Fireplace2);
        p.played_cards.push(minors[0].clone());
        let s1 = score_with_cards(&p, &set);
        assert_eq!(s1.categories["vegetables"], 1);

        // 2 majors, 2 minors, 2 occupations => 2 sets => +2 vegetables (+2 pts)
        p.improvements.push(Improvement::Well);
        p.played_cards.push(minors[1].clone());
        p.played_cards.push(occs[0].clone());
        let s2 = score_with_cards(&p, &set);
        assert_eq!(s2.categories["vegetables"], 2);
    }

    // ------------------------------------------------------------------
    // B033 暖炉 (Mantlepiece) — contract mirrors data/bga-card-specs/B033.json
    // and data/bga-card-tests/B033.json (B033-normal / B033-boundary /
    // B033-renovation).
    // ------------------------------------------------------------------

    /// Two-player engine game with B033 in seat 0's hand at `round`, a clay
    /// house (the printed prerequisite) and affordable stone.
    fn b033_game_at_round(round: u8) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let b033 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B033")
            .expect("B033 must be registered in band B");
        set.definitions.push(b033);

        let mut hand0: Vec<String> = vec!["B033".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "B033" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }

        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3322,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B033 test game");
        game.public.round = round;
        // The printed 「レンガか石の家」 prerequisite: the A/B deal starts in a
        // wooden house, so give seat 0 a clay one. Also fund the stone cost.
        game.public.players[0].house = crate::model::House::Clay;
        game.public.players[0].supply.stone += 3;
        game
    }

    #[test]
    fn b033_definition_matches_spec() {
        let b033 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B033")
            .expect("B033 must be registered in band B");
        assert_eq!(b033.kind, CardKind::MinorImprovement);
        assert_eq!(b033.cost, vec![(Good::Stone, 1)]);
        assert_eq!(b033.points, -3);
        assert_eq!(b033.post_play, PostPlayDestination::PlayedArea);
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::HouseIsNot(crate::model::House::Wood)
            }
        )));
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGainPerRemainingRound {
                amount: 0,
                bonus_points: 1,
                ..
            }
        )));
        assert!(b033.effects.iter().any(|e| matches!(
            e,
            CardEffect::Passive {
                rule: crate::cards::PassiveRule::ForbidRenovation
            }
        )));
        // B033 stays out of verified_basic_card_set(2) so baseline preset
        // hashes stay stable (the A033 precedent).
        let mut preset = verified_basic_card_set(2).expect("verified basic preset");
        assert!(preset.definition("B033").is_none());
        preset.definitions.push(b033);
        assert!(
            preset.validate(2).is_ok(),
            "B033 must pass CardSet::validate inside a full card pool"
        );
    }

    #[test]
    fn b033_prerequisite_requires_clay_or_stone_house() {
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let b033 = set.definition("B033").expect("B033");
        // Wooden house: the printed 「レンガか石の家」 prerequisite blocks play.
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        assert!(!prerequisites_met(&set, b033, &p, 9));
        // Clay and stone houses both satisfy it.
        p.house = crate::model::House::Clay;
        assert!(prerequisites_met(&set, b033, &p, 9));
        p.house = crate::model::House::Stone;
        assert!(prerequisites_met(&set, b033, &p, 9));
        // The canonical play validator agrees; the stone cost is funded so the
        // house material is the only varying condition.
        assert!(!can_play(&set, b033, &Player::new(0, 0), 9, 0));
        let mut clay = Player::new(0, 0);
        clay.supply.stone = 1;
        clay.house = crate::model::House::Clay;
        assert!(can_play(&set, b033, &clay, 9, 0));
    }

    #[test]
    fn b033_grants_bonus_points_per_remaining_round() {
        use crate::engine::{Action, Detail};

        // data/bga-card-tests/B033.json: B033-normal (remaining 4 -> +4) and
        // B033-boundary (remaining 0 -> +0); +1 bonus point per complete round
        // not yet started (14 - round), the shared A033 mechanism.
        for (round, expected_vp) in [(10u8, 4i32), (13, 1), (14, 0)] {
            let mut game = b033_game_at_round(round);
            let stone_before = game.public.players[0].supply.stone;
            let score_before = crate::score::score(&game.public.players[0]).total;

            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "B033".to_owned(),
                },
            })
            .unwrap_or_else(|e| panic!("B033 play at round {round} failed: {e}"));

            let p0 = &game.public.players[0];
            assert!(p0.played_cards.iter().any(|id| id == "B033"));
            // Cost paid, and the amount-0 resource half grants nothing.
            assert_eq!(p0.supply.stone, stone_before - 1);
            assert_eq!(
                p0.bonus_points, expected_vp,
                "round {round} bonus_points mismatch"
            );
            let score_after = crate::score::score(p0);
            assert_eq!(
                score_after.categories.get("bonus_points"),
                Some(&expected_vp)
            );
            // Printed -3 (card_points) plus the remaining-rounds bonus.
            assert_eq!(
                score_after.total,
                score_before - 3 + expected_vp,
                "round {round} total score delta mismatch"
            );
        }
    }

    #[test]
    fn b033_renovation_allowed_before_play_and_forbidden_after() {
        use crate::engine::{Action, Detail};

        let mut game = b033_game_at_round(10);
        // Fund a clay -> stone renovation (stone per room + reed).
        game.public.players[0].supply.stone += 10;
        game.public.players[0].supply.reed += 5;
        // Reveal HouseRedevelopment so the renovation space is on the board.
        let redevelopment = crate::model::RoundCard::HouseRedevelopment;
        if !game.public.revealed.contains(&redevelopment) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|&c| c == redevelopment)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = redevelopment;
                game.hidden_round_deck[pos] = displaced;
            }
        }

        // できる場合: before playing B033, renovating is legal.
        assert!(
            game.legal_spaces().contains(&Space::HouseRedevelopment),
            "renovation must be possible before B033 is played"
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B033".to_owned(),
            },
        })
        .expect("B033 play");
        assert!(game.public.players[0].renovation_forbidden);

        // できない場合: after playing B033, HouseRedevelopment leaves the legal
        // spaces and the Renovate action is rejected (B033-renovation contract:
        // renovation_allowed = false).
        game.public.active_player = 0;
        assert!(
            !game.legal_spaces().contains(&Space::HouseRedevelopment),
            "HouseRedevelopment must be excluded once B033 forbids renovation"
        );
        let err = game
            .apply(Action {
                space: Space::HouseRedevelopment,
                detail: Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            })
            .expect_err("renovation must be forbidden after B033");
        assert!(
            err.contains("renovat") || err.contains("legal") || err.contains("forbid"),
            "unexpected error: {err}"
        );
        assert_eq!(game.public.players[0].house, crate::model::House::Clay);
    }

    fn extra_plow_test_game(card_id: &str) -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let defn = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == card_id)
            .unwrap_or_else(|| panic!("{card_id} must be registered in band B"));
        set.definitions.push(defn);

        let mut hand0: Vec<String> = vec![card_id.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != card_id {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("extra-plow test game setup")
    }

    fn field_count(game: &crate::model::Game, player: usize) -> usize {
        game.public.players[player]
            .farm
            .iter()
            .filter(|c| matches!(c.tile, crate::model::Tile::Field { .. }))
            .count()
    }

    #[test]
    fn b090_definition_is_farmland_extra_plow_gated_on_grain_seeds() {
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let card = set.definition("B090").expect("B090");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed {
                    spaces,
                    required_space: Space::GrainSeeds,
                },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::Farmland]
        )));
    }

    #[test]
    fn b090_plows_extra_on_farmland_only_when_grain_seeds_occupied() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        // Grain Seeds occupied by the opponent earlier this round: using
        // Farmland offers the B090 extra-field plow decision.
        let mut game = extra_plow_test_game("B090");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B090".into(),
            },
        })
        .expect("play B090");
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("opponent occupies Grain Seeds");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland with Grain Seeds occupied");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    ..
                } => {
                    assert_eq!(source_card, "B090");
                    assert_eq!(*amount, 1);
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B090 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B090 extra plow");
        assert_eq!(
            field_count(&game, 0),
            2,
            "Farmland base plow plus B090 additional field"
        );

        // Grain Seeds free: Farmland completes with no extra-plow offer.
        let mut game = extra_plow_test_game("B090");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B090".into(),
            },
        })
        .expect("play B090");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("opponent passes on Day Laborer");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("farmland with Grain Seeds free");
        assert!(
            matches!(tr, Transition::Completed),
            "no B090 extra plow while Grain Seeds is free, got {tr:?}"
        );
        assert_eq!(field_count(&game, 0), 1, "only the Farmland base plow");
    }

    #[test]
    fn b091_plows_extra_on_day_laborer_but_not_forest() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let card = set.definition("B091").expect("B091");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::DayLaborer]
        )));

        let mut game = extra_plow_test_game("B091");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .expect("day laborer");
        match &tr {
            Transition::Paused(p) => match &p.kind {
                PendingKind::PlowFields {
                    source_card,
                    amount,
                    ..
                } => {
                    assert_eq!(source_card, "B091");
                    assert_eq!(*amount, 1);
                }
                other => panic!("expected PlowFields pending, got {other:?}"),
            },
            other => panic!("expected Paused for B091 extra plow, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0],
        })
        .expect("resolve B091 extra plow");
        assert_eq!(field_count(&game, 0), 1);

        // A non-Day-Laborer space does not trigger the extra plow.
        let mut game = extra_plow_test_game("B091");
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B091".into(),
            },
        })
        .expect("play B091");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("opponent takes Clay Pit");
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("forest");
        assert!(matches!(tr, Transition::Completed));
        assert_eq!(field_count(&game, 0), 0);
    }

    #[test]
    fn b109_paper_maker_offers_wood_for_food_per_existing_occupation() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        let mut set = verified_basic_card_set(2).unwrap();
        let b109 = verified_b_afterworker_simple_cards()
            .into_iter()
            .find(|c| c.id == "B109")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = b109;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B109")
            .map(|c| c.id.clone())
            .collect();
        let occ1 = occs[0].clone();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("B109".to_owned());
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
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B109".into(),
            },
        })
        .expect("playing B109 as 1st occupation succeeds");
        assert!(game.pending.is_none());
        // Finish round 1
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
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2: play 2nd occupation -> B109 pauses for 1 wood -> 1 food
        let food_before = game.public.players[0].supply.get(Good::Food);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let action = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: occ1 },
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless B109 declines");
        assert!(!headless.has_pending());
        assert_eq!(headless.public.players[0].supply.wood, wood_before);

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("2nd occupation triggers B109 pending decision");
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .expect("decline B109 through the real engine");
        assert_eq!(declined.state_hash(), headless.state_hash());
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
        .expect("confirming B109 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before - 1
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before);
    }

    fn b056_after_worker_dispatch(
        space: Space,
        revealed: &[crate::model::RoundCard],
        round: u8,
    ) -> Player {
        use crate::card_events::dispatch_after_worker_with_previous;
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("B056".to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let _transition = dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            revealed.to_vec(),
        )
        .expect("after-worker dispatch resolves");
        players.remove(0)
    }

    /// Definition shape: minor improvement, no cost, 0 points, the
    /// WorkerOnSpace(Fishing) play prerequisite, the three fixed gains and
    /// the dynamic round-1 row.
    #[test]
    fn b056_definition_shape_matches_the_printed_card() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B056").expect("B056 defined");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "no printed cost");
        assert_eq!(card.points, 0);
        assert!(matches!(
            card.effects.first(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::WorkerOnSpace(Space::Fishing)
            })
        ));
        let fixed: Vec<(Space, Good, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::AfterWorkerGain {
                    space,
                    good,
                    amount,
                } => Some((*space, *good, *amount)),
                _ => None,
            })
            .collect();
        assert_eq!(
            fixed,
            vec![
                (Space::Forest, Good::Food, 1),
                (Space::ClayPit, Good::Food, 1),
                (Space::ReedBank, Good::Food, 1),
            ]
        );
        let Some(CardEffect::AfterWorkerGainIfRevealedInRounds { rounds, .. }) =
            card.effects.last()
        else {
            panic!("B056 must end with the dynamic round-1 row");
        };
        assert_eq!(rounds.as_slice(), [1u8], "only the round-1 slot");
    }

    /// Each of the three fixed spaces above Fishing pays exactly 1 food.
    #[test]
    fn b056_forest_clay_pit_reed_bank_pay_one_food() {
        for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
            let p = b056_after_worker_dispatch(space, &[], 1);
            assert_eq!(p.supply.food, 1, "{space:?} pays the printed food");
            assert_eq!(p.supply.wood, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.clay, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.reed, 0, "{space:?} leaks nothing else");
            assert_eq!(p.supply.grain, 0, "{space:?} leaks nothing else");
        }
    }

    /// Fishing itself is NOT above Fishing, and neither Day Laborer nor the
    /// Meeting Place belongs to the four target spaces.
    #[test]
    fn b056_non_target_spaces_pay_nothing() {
        for space in [Space::Fishing, Space::DayLaborer, Space::MeetingPlace] {
            let p = b056_after_worker_dispatch(space, &[], 1);
            assert_eq!(p.supply.food, 0, "{space:?} pays nothing");
        }
    }

    /// Play prerequisite: one own family member on Fishing. Without board
    /// context a standalone helper cannot certify the requirement (fail
    /// closed), mirroring E029's Day Laborer prerequisite.
    #[test]
    fn b056_requires_an_own_worker_on_fishing() {
        let set = CardSet {
            definitions: verified_band_b_cards(),
        };
        let card = set.definition("B056").unwrap();
        let owner = Player::new(0, 0);
        let mut fishing_used: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        fishing_used.insert(Space::Fishing);
        assert!(super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::CardPlayContext::with_worker_spaces(1, Some(&fishing_used)),
            0,
        ));
        let empty: std::collections::BTreeSet<Space> = std::collections::BTreeSet::new();
        assert!(!super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::CardPlayContext::with_worker_spaces(1, Some(&empty)),
            0,
        ));
        assert!(!super::super::can_play_in_context(
            &set,
            card,
            &owner,
            super::super::CardPlayContext::without_board(1),
            0,
        ));
    }

    /// The fourth space above Fishing is the round-1 slot card: it pays in
    /// round 1, its identity persists into later rounds (D144's round-4
    /// reading), and the other stage-1 cards never pay.
    #[test]
    fn b056_round1_card_pays_and_other_stage1_cards_do_not() {
        let revealed = [
            crate::model::RoundCard::Fencing,
            crate::model::RoundCard::GrainUtilization,
            crate::model::RoundCard::SheepMarket,
            crate::model::RoundCard::MajorImprovement,
        ];
        let p = b056_after_worker_dispatch(Space::Fencing, &revealed, 1);
        assert_eq!(p.supply.food, 1, "round-1 card food");
        let p = b056_after_worker_dispatch(Space::Fencing, &revealed, 5);
        assert_eq!(p.supply.food, 1, "round-1 card keeps paying");
        for space in [
            Space::GrainUtilization,
            Space::SheepMarket,
            Space::MajorImprovement,
        ] {
            let p = b056_after_worker_dispatch(space, &revealed, 1);
            assert_eq!(p.supply.food, 0, "{space:?} is not the round-1 card");
        }
    }

    /// A dispatch path without a reveal list must not guess the round-1
    /// card: the dynamic row stays silent (fail closed).
    #[test]
    fn b056_without_a_revealed_list_the_round1_row_stays_silent() {
        let p = b056_after_worker_dispatch(Space::Fencing, &[], 1);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn b163_pastor_grants_resources_only_when_sole_two_room_player() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Tile};
        let mut set = verified_basic_card_set(2).unwrap();
        let b163 = verified_band_b_cards()
            .into_iter()
            .find(|c| c.id == "B163")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = b163;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "B163")
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = Vec::new();
        p0_hand.extend(minors.iter().take(7).cloned());
        p0_hand.push("B163".to_owned());
        p0_hand.extend(occs.iter().take(6).cloned());
        let mut p1_hand = Vec::new();
        p1_hand.extend(minors.iter().skip(7).take(7).cloned());
        p1_hand.extend(occs.iter().skip(6).take(7).cloned());

        // Case 1: opponent has 3 rooms, owner has 2 rooms -> triggers
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set.clone(),
            vec![p0_hand.clone(), p1_hand.clone()],
            0,
        )
        .unwrap();
        game.public.players[1].farm[1].tile = Tile::Room;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B163".into(),
            },
        })
        .expect("playing B163 succeeds");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 3);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);

        // Case 2: both players have 2 rooms -> does not trigger
        let mut game2 = Game::with_cards_and_hands_with_start_player(
            Config::default(),
            set,
            vec![p0_hand, p1_hand],
            0,
        )
        .unwrap();
        game2
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "B163".into(),
                },
            })
            .expect("playing B163 succeeds without bonus");
        assert_eq!(game2.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(game2.public.players[0].supply.get(Good::Stone), 0);
    }
}

/// B091 鋤手助手 (Assistant Tiller) decline / no-site lib tests, rebuilt from
/// PR #1805. The definition shape, the free accept path and the
/// non-Day-Laborer boundary are already proven by
/// `b091_plows_extra_on_day_laborer_but_not_forest` (the PR's duplicates of
/// those were dropped during the rebuild), so only the cases main lacks are
/// kept here: the same shared PlowField pending route as A091, with no cost,
/// exercised through the engine's after-worker dispatch and the typed
/// pending resolution (decline / no legal site).
#[cfg(test)]
mod b091_assistant_tiller_tests {
    use super::super::*;
    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::model::{Config, Game};
    use crate::pending::{PendingDecision, PendingResolution};
    use std::collections::BTreeMap;

    fn b091_dispatch(
        space: Space,
        owner_food: u32,
        prepare: impl FnOnce(&mut Player),
    ) -> (Player, Option<PendingDecision>) {
        // B091 is registered in `verified_b_afterworker_simple_cards` (the
        // set `b091_plows_extra_on_day_laborer_but_not_forest` already
        // uses), not in `verified_band_b_cards`; a dispatch set without the
        // card can never offer its plow.
        let set = CardSet {
            definitions: verified_b_afterworker_simple_cards(),
        };
        let mut players = vec![Player::new(0, owner_food)];
        prepare(&mut players[0]);
        players[0].played_cards.push("B091".to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let mut well_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        dispatch_after_worker_with_previous(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_schedule,
            None,
            None,
            None,
            0,
            vec![],
        )
        .expect("after-worker dispatch resolves");
        (players.remove(0), pending)
    }

    /// Resolves `decision` on a fresh two-player game whose player 0 owns the
    /// card, with the state hash stamped so the typed resolution accepts it.
    fn resolve_on_game(
        p: Player,
        mut decision: PendingDecision,
        resolution: PendingResolution,
    ) -> Player {
        let mut game = Game::new(Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        });
        game.public.players[0] = p;
        decision.state_hash_before = game.state_hash();
        game.pending = Some(decision);
        game.resolve_pending(resolution)
            .expect("the typed resolution applies");
        game.public.players.remove(0)
    }

    /// Declining the offered free plow changes nothing: no extra field.
    #[test]
    fn b091_decline_plows_nothing() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |_| {});
        let decision = pending.expect("B091 offers the free plow on Day Laborer");
        let fields_before = p.fields();
        let owner = resolve_on_game(
            p,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![],
            },
        );
        assert_eq!(owner.fields(), fields_before, "no extra field");
        assert_eq!(owner.supply.food, 5, "nothing is charged either way");
    }

    /// A farm without a legal plow site offers nothing.
    #[test]
    fn b091_without_a_legal_field_site_no_offer() {
        let (p, pending) = b091_dispatch(Space::DayLaborer, 5, |player| {
            for cell in player.farm.iter_mut() {
                cell.tile = Tile::Room;
            }
        });
        assert!(pending.is_none(), "no legal plow site means no offer");
        assert_eq!(p.fields(), 0);
    }
}
