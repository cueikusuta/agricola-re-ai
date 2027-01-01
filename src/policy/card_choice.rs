//! Card play priority heuristics and `CardChoiceDetails`.
//! Split from `src/policy.rs` with no behavior changes.

use super::*;

/// A card-aware detail policy for M7 search. Unlike SimpleDetails (which
/// takes the first playable card), this scores only the observing player's
/// known hand and makes a deterministic choice. It never reads hidden Game.
pub struct CardChoiceDetails;

fn card_good_value(good: Good) -> i64 {
    match good {
        Good::Food => 3,
        Good::Grain | Good::Vegetable => 4,
        Good::Wood | Good::Clay | Good::Reed | Good::Stone => 3,
    }
}

fn card_animal_value(animal: Animal) -> i64 {
    match animal {
        Animal::Sheep => 4,
        Animal::Boar => 5,
        Animal::Cattle => 6,
    }
}

/// Score the card's actual immediate resource/point change after payments,
/// then add a bounded forecast for explicitly recurring or passive effects.
/// This avoids treating conditional on-play rewards as unconditional.
fn card_priority(
    set: &crate::cards::CardSet,
    card: &crate::cards::CardDefinition,
    player: &Player,
    fee: u32,
    context: crate::cards::CardPlayContext<'_>,
) -> Option<i64> {
    use crate::bureaucrat_scoring_ops::unstarted_rounds_remaining;
    use crate::cards::CardEffect;
    let round = context.round();
    let mut after = player.clone();
    let mut hand = vec![card.id.clone()];
    crate::cards::play_in_context(
        set, &mut hand, &mut after, &card.id, card.kind, context, fee,
    )
    .ok()?;
    let mut value = i64::from(after.card_points - player.card_points) * 6;
    for good in [
        Good::Food,
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
    ] {
        value += card_good_value(good)
            * (i64::from(after.supply.get(good)) - i64::from(player.supply.get(good)));
    }
    let horizon = i64::from(15u8.saturating_sub(round)).min(5);
    for effect in &card.effects {
        value += match effect {
                // Exact gains and discounted costs were simulated above.
                                CardEffect::OnPlayGain { .. }
                                | CardEffect::OnPlayGainAnimal { .. }
                | CardEffect::OnPlayGainChoice { .. }
                                | CardEffect::OnPlayGainPerStored { .. }
                                | CardEffect::OnPlayGainIfHouse { .. }
                                | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
                                | CardEffect::OnPlayGainIfRoomCount { .. }
                                | CardEffect::OnPlayGainByEmptyFields { .. }
                                | CardEffect::OnPlayGainByAnimalTiers { .. }
                                | CardEffect::OnPlayGainIfRemainingRounds { .. }
                                | CardEffect::OnPlayGainPerImprovementPlayed { .. }
                                | CardEffect::OnPlayGainEachWithAtLeast { .. }
                                | CardEffect::OnPlayGainAmountEqualRound { .. }
                                | CardEffect::OnPlayGainIfRound { .. }
                                | CardEffect::OnPlayGainIfPlayerCount { .. }
                                // The single-player projection cannot update the opponents.
                                | CardEffect::OnPlayGainEachOtherPlayer { .. }
                                // This projection has no improvement market;
                                // do not pretend the paid Fireplace is a gain.
                                | CardEffect::OnPlayBuildFireplace
                                | CardEffect::OnPlaySiteManagerPurchase
                                // The headless default declines without choosing a crop.
                                | CardEffect::OnPlayFurrows
                                | CardEffect::OnPlayCarriageTrip
                                // A006 納屋: the owned-pair gains are simulated
                                // exactly by the cards::play projection above.
                                | CardEffect::OnPlayGainPerMatchingImprovement { .. }
                                | CardEffect::OnPlayScheduleNonWoodHouse { .. }
                                | CardEffect::Prerequisite { .. }
                                | CardEffect::PlayCost { .. }
                                | CardEffect::AdditionalPlayCostInRounds { .. } | CardEffect::PlayCostPerFamilyMember { .. }
                                | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                                | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
                                // This static estimate does not predict whether a player bakes.
                                | CardEffect::AfterBakeBreadGainIfAnimal { .. }
                                // t_45273004: conditional before/after-worker
                                // gains are not simulated by the projection
                                // (the round-card condition needs game state
                                // the value projection does not model).
                                | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
                                | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
                                | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
                                | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                                | CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
                                | CardEffect::AfterWorkerRoundGatedGain { .. }
                                | CardEffect::AfterWorkerChoiceGain { .. }
                                // A027: the granted build is an immediate Before
                                // effect like its on-play siblings — value 0.
                                | CardEffect::OnPlayBuildMajorImprovement { .. } => 0,
                | CardEffect::PlaceClayOnUnusedFarmyard
                | CardEffect::FreePlayRoundOneLaborStart
                | CardEffect::BeforePayOccupationCostOptionalExchange { .. }
                | CardEffect::AfterWorkerBonusPoints { .. }
                | CardEffect::OpenAirFarmer
                | CardEffect::AfterClaySpacePlaceClayToPlow
                | CardEffect::AfterReedBankExchangeReedForVegetable
                | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 0,
                CardEffect::BeforeWorkerGainIfAccumulatedWood { food, .. } => {
                    card_good_value(Good::Food) * i64::from(*food) * horizon
                }
                // E026 日時計: the end-of-work-phase sow offer's realized
                // value is decision-dependent; this static projection
                // reports 0 (PR #919 chapter convention).
                CardEffect::WorkPhaseEndOfferSow { .. } => 0,
                #[cfg(test)]
                // Test-only probe; never part of a real evaluated pool.
                CardEffect::PendingProbe { .. } => 0,
                CardEffect::AnimalHolding { .. } => {
                    // Bounded heuristic: one animal worth ~4 points per
                    // remaining round (scoring + breeding value).
                    horizon * 4
                }
                CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                    goods.iter().map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                        .sum::<i64>() * (spaces.len() as i64) * horizon
                }
                CardEffect::AfterWorkerSpaceAddUnderCrop => card_good_value(Good::Vegetable),
                CardEffect::AfterWorkerGain { good, amount, .. }
                | CardEffect::StartRoundGain { good, amount, .. }
                | CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount, .. }
                // C116's wood-per-food-cost is occupation-cost dependent; the
                                // heuristic treats one grant per remaining round as an upper bound.
                                | CardEffect::AfterOccupationGainPerFoodCost { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                CardEffect::AfterWorkerGainIfOwnsAnimal { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // A068 アスパラガスの贈り物: the fence-count-vs-round
                                // condition depends on farm history the heuristic cannot
                                // read; value the gain optimistically at one grant per
                                // remaining round, mirroring the sibling conditional arm.
                                CardEffect::AfterWorkerGainIfFencesAtLeastRound {
                                    good,
                                    amount,
                                    ..
                                } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // A052: conditional on a standing pig-market accumulation;
                                // value at the same conditional discount as A140/E111.
                                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { good, amount, .. } => {
                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                }
                                                                // t_128d1f02 action-space trigger chapter: the pre-placement
                                                                // accumulation counts and worker ordinals these cards read are
                                                                // board state this heuristic cannot see, so value the largest
                                                                // tier row at the same conditional discount as A052.
                                                                CardEffect::AfterWorkerOrdinalAccumulationGain { tiers, .. } => {
                                                                    let best = tiers
                                                                        .iter()
                                                                        .map(|(_, row)| {
                                                                                                                                                    row.iter()
                                                                                .map(|(good, amount)| {
                                                                                    card_good_value(*good) * i64::from(*amount)
                                                                                })
                                                                                .sum::<i64>()
                                                                        })
                                                                        .max()
                                                                        .unwrap_or(0);
                                                                    best * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerAccumulationCountGain { tiers, .. } => {
                                                                    let best = tiers
                                                                        .iter()
                                                                        .map(|(_, row)| {
                                                                            row.iter()
                                                                                .map(|(good, amount)| {
                                                                                    card_good_value(*good) * i64::from(*amount)
                                                                                })
                                                                                .sum::<i64>()
                                                                        })
                                                                        .max()
                                                                        .unwrap_or(0);
                                                                    best * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
                                                                    tiers.iter().map(|tier| card_good_value(tier.reward_good)
                                                                        * i64::from(tier.reward_amount))
                                                                        .max().unwrap_or(0) * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { gains, .. }
                                                                | CardEffect::AfterWorkerGainIfStockAtMost { gains, .. } => {
                                                                    gains
                                                                        .iter()
                                                                        .map(|(good, amount)| {
                                                                            card_good_value(*good) * i64::from(*amount)
                                                                        })
                                                                        .sum::<i64>()
                                                                        * horizon
                                                                        / 2
                                                                }
                                                                // D150: a once-per-round recall of the first person
                                                                // enables one same-round re-placement; value it far
                                                                // below a full placement, in the same spirit as the
                                                                // sibling conditional arms.
                                                                CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
                                                                | CardEffect::ReturnFirstPersonOnSecondBuildRoom => {
                                                                    card_good_value(Good::Food) * horizon / 2
                                                                }
                                                                // D093 羊調査員: a paid once-per-work-phase recall
                                                                // (1 sheep + 2 food) that reopens one placement per
                                                                // round. The printed cost halves the same-round
                                                                // re-placement value D150 gets for free, so value it a
                                                                // quarter of a placement-equivalent.
                                                                CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. } => {
                                                                    card_good_value(Good::Food) * horizon / 4
                                                                }
                                                                // A092 養父母: paying 1 food lets the newborn act in the same
                                                                // round (a real extra placement); value it about half a
                                                                // placement-equivalent net of the food.
                                                                CardEffect::AdoptNewbornPayToActSameRound { .. } => {
                                                                    card_good_value(Good::Food) * horizon / 2
                                                                }
                                                                // One animal at most, and only while the owner keeps
                                                                // none at home: value a quarter of the animal.
                                                                CardEffect::AfterWorkerAnimalMarketAdjacentGain { animal, .. }
                                                                | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { animal, .. } => {
                                                                    card_animal_value(*animal) * horizon / 4
                                                                }
                                                                // Rarely fires at the cap: value a quarter of the
                                                                // cap's worth of food.
                                                                CardEffect::AfterWorkerGainPerMarketAnimal { good, cap, .. } => {
                                                                    card_good_value(*good) * i64::from(*cap) * horizon / 4
                                                                }
                                                                // Counting baking improvements the owner owns is
                                                                // outside this heuristic; assume one.
                                                                CardEffect::AfterWorkerGainPerBakingImprovement { good, amount, .. } => {
                                                                    card_good_value(*good) * i64::from(*amount) * horizon
                                                                }
                                // C068 書棚: fixed gain per occupation played; similar heuristic to
                                // PerFoodCost but without food-cost scaling.
                                | CardEffect::AfterOccupationGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // E163 女パトロン: one mandatory building-resource
                                // choice per later occupation play; value the best
                                // printed option with C068 書棚's per-occupation shape.
                                CardEffect::AfterOccupationChooseGain { options } => {
                                    let best = options
                                        .iter()
                                        .map(|(good, amount)| {
                                            card_good_value(*good) * i64::from(*amount)
                                        })
                                        .max()
                                        .unwrap_or(0);
                                    best * horizon
                                }
                                // E089 厩大工: free stable at 2nd/3rd/5th/7th occupation.
                                CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                                    i64::try_from(counts.len()).unwrap_or(1) * 18
                                }
                                CardEffect::AfterWorkerGainPerNewAnimal { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                                    good,
                                    amount,
                                    ..
                                } => card_good_value(*good) * i64::from(*amount) * horizon / 3,
                                CardEffect::AfterWorkerGainIfUsed { good, amount, .. }
                                | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                                    good,
                                    amount,
                                }
                                | CardEffect::HarvestFieldGain { good, amount, .. }
                | CardEffect::AfterClayConstructionGain { good, amount }
                | CardEffect::BeforeBakeGainPerAccumulationWorker { good, amount }
                | CardEffect::BeforeBakeOptionalExchange {
                    gain_good: good,
                    gain_amount: amount,
                    ..
                }
                | CardEffect::AfterRoomBuildGain { good, amount, .. }
                | CardEffect::AfterSowGain { good, amount, .. }
                // D081 屋根梯子's printed stone follows the clay-bonus shape
                // (halved: at most two renovations per game, one stone each).
                | CardEffect::AfterRenovationGain { good, amount }
                // A120 レンガ大工: the renovation half of the round-space
                // placement family. Its scheduled clay arrives once per
                // round over the coming rounds (and only once per game), so
                // it is valued like D081's clay-bonus shape: a single
                // payload of `amount` at the recurring discount.
                | CardEffect::AfterRenovationPlaceOnRoundSpaces { good, amount, .. }
                | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { good, amount, .. }
                | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { good, amount, .. }
                | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { good, amount, .. }
                // E111's halves fire only while the owner stays minor-free; the
                // heuristic accepts the conditional gain optimistically.
                | CardEffect::StartRoundGainIfNoMinorPlayed { good, amount, .. }
                                | CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                // B134 名家録の編纂者: the printed table pays food + bonus
                // points (3/2/1 by renovation round); value each unit like
                // food and halve like the other renovation follow-ups (at
                // most one stone renovation per game).
                CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                    food,
                    points,
                    ..
                } => {
                    card_good_value(Good::Food) * i64::from(*food + *points) * horizon / 2
                }
                // B168 牧畜の達人: 1 extra animal per stabled pasture per
                // renovation. The species is the one already kept in the
                // pasture (unknown ahead of time), so value one unit at the
                // sheep weight — the commonest and lowest board value — and
                // halve like the other renovation follow-ups (at most two
                // renovations per game, and only stabled pastures count).
                CardEffect::AfterRenovationGainPerStabledPasture {
                    animals_per_pasture,
                } => {
                    card_animal_value(Animal::Sheep)
                        * i64::from(*animals_per_pasture)
                        * horizon
                        / 2
                }
                CardEffect::AfterSowGainPerDistinctCrop { amount }
                | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount } => {
                    // Heuristic: ~1.5 distinct crops per sow action on average
                    card_good_value(Good::Food) * i64::from(*amount) * 3 / 2 * horizon / 2
                }
                // C084 ライ麦飼料 family (A084/C084/D167): one newborn
                // animal per non-harvest round that fires: average animal
                // value minus the grain paid each time, for the remaining
                // horizon (same shape as the other recurring-gain arms).
                CardEffect::SpecialBreed { grain, .. } => {
                    (card_animal_value(Animal::Boar)
                        - card_good_value(Good::Grain) * i64::from(*grain))
                        * horizon
                }
                CardEffect::NonHarvestRoundEndChooseExchange { options } => {
                    let best_gain = options
                        .iter()
                        .map(|(g, ga, r, ra)| {
                            card_good_value(*r) * i64::from(*ra)
                                - card_good_value(*g) * i64::from(*ga)
                        })
                        .max()
                        .unwrap_or(0)
                        .max(0);
                    best_gain * horizon / 2
                }
                CardEffect::NonHarvestRoundEndBakeBread => {
                    card_good_value(Good::Food) * horizon / 2
                }
                // A070 掘り取り機: the lifted vegetable already belongs to
                // the owner (field -> supply relocation), so value one
                // vegetable per remaining non-harvest round end for its
                // feeding/flexibility utility, mirroring the other
                // recurring round-end estimates.
                CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
                    card_good_value(Good::Vegetable) * horizon / 2
                }
                CardEffect::NonHarvestRoundEndFoodDebt => {
                    let installments = (round..15)
                        .take(horizon as usize)
                        .filter(|round| !crate::model::HARVEST_ROUNDS.contains(round))
                        .count() as i64;
                    -card_good_value(Good::Food) * installments
                }
                // A058 アスパラガスナイフ: each firing trades one field
                // vegetable for the printed 3 food + 1 bonus point (points
                // valued like the sibling point arms); scale by half the
                // horizon like B053's recurring round-end exchange.
                CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
                    (card_good_value(Good::Food) * 3 + 6 - card_good_value(Good::Vegetable))
                        * horizon
                        / 2
                }
                                // A140 ショベル運搬人: the food amount equals the OTHER
                                // accumulation's current clay count, which this heuristic
                                // cannot read; approximate with a typical mid-game
                                // accumulation (2 clay) at the same conditional discount.
                                CardEffect::AfterWorkerGainOtherAccumulationFood { good, .. } => {
                                    card_good_value(*good) * 2 * horizon / 2
                                }
                                CardEffect::AfterWorkerOptionalBundleGain { owner_goods, others_good, others_amount, .. } => {
                                    let owner_value: i64 = owner_goods
                                        .iter()
                                        .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                                        .sum();
                                    (owner_value + card_good_value(*others_good) * i64::from(*others_amount)) * horizon / 4
                                }
                                // A137 川辺の羊飼い: one optional item from the paired
                                // space (reed for Sheep Market use, sheep for Reed Bank
                                // use). The heuristic cannot know which side the owner
                                // will use, so value the cheaper half at the same
                                // conditional discount as the sibling optional family.
                                CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                                    card_good_value(Good::Reed)
                                        .min(card_animal_value(Animal::Sheep))
                                        * horizon
                                        / 4
                                }
                                // A082 労働証明書: one free building resource
                                // per action use, gated by the printed 4+
                                // pile threshold, so value one wood per four
                                // remaining uses of the horizon.
                                CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => {
                                    card_good_value(Good::Wood) * horizon / 4
                                }
                CardEffect::OnPlayFirstOccupationImprovementBonus
                | CardEffect::OnPlayUnstartedStageBonus => {
                    (i64::from(after.bonus_points) - i64::from(player.bonus_points)) * 6
                }
                CardEffect::OnPlayPayAnimal { .. } => 0,
                CardEffect::OnPlayGainPerCompletedRoundDiv { amount, .. } => {
                    i64::from(*amount) * 8
                }
                CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { goods, .. } => {
                    i64::from(goods.iter().map(|g| player.supply.get(*g)).max().unwrap_or(0)) * 4
                }
                CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => 8,
                CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. } => 3 * horizon / 4,
                CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. } => 6,
                CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => 4,
                CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
                | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. } => 2 * horizon / 4,
                CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
                | CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. }
                | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                | CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { .. }
                | CardEffect::AfterWorkerSpacePlacePersonOnCardForResources { .. }
                | CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { .. }
                | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                | CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied { .. }
                | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                | CardEffect::AfterWorkerPairTakeOther { .. }
                | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
                // A131 工芸指南: up to two cost-free occupation plays per
                // qualifying major improvement — the same granted-action
                // weight as the other after-worker free-play grants.
                | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => 2 * horizon / 4,
                // OnPlayGainPerCount (ch3 OnPlayGainPerCount chapter): the exact
                // per-count quantity needs board state this heuristic does not
                // have, so use a per-kind typical count at play time.
                CardEffect::OnPlayGainPerCount {
                    count_kind,
                    good,
                    amount,
                    ..
                } => {
                    let avg_count: i64 = match count_kind {
                        crate::cards::CountKind::Occupations => 2, // ~2 occupations mid-game
                        crate::cards::CountKind::ClayRooms => 1, // ~1 clay room after upgrade
                        crate::cards::CountKind::Improvements => 3, // ~3 improvements (base + 2 minor)
                        crate::cards::CountKind::MajorImprovements => 1, // ~1 owned major improvement
                        crate::cards::CountKind::FamilyMembers => 3, // ~3 family members
                        crate::cards::CountKind::MajorImprovementsBottomRow => 1,
                        crate::cards::CountKind::SownFields => 2, // ~2 sown fields
                        crate::cards::CountKind::GrowingCropFields(_) => 1,
                    };
                    card_good_value(*good) * i64::from(*amount) * avg_count
                }
                // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                // C103/E102) and the work-phase-start card (A076): the printed
                // gains are small fixed amounts once per round, valued at the
                // same horizon as the other round-start family.
                CardEffect::StartRoundGainIfStoneStock {
                    good,
                    amount,
                    round14_good,
                    round14_amount,
                } => {
                    let typical_good_value = |g: &Good| card_good_value(*g);
                    typical_good_value(good).max(typical_good_value(round14_good))
                        * i64::from((*amount).max(*round14_amount))
                        * horizon
                        / 2
                }
                // E168: animals per unoccupied room \u2014 a rough animal value
                // once per round, same horizon shape as the other
                // round-start gains.
                CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse { .. } => {
                    card_good_value(Good::Food) * 2 * horizon / 2
                }
                CardEffect::StartRoundGainIfStoneSpaceRevealed { good, amount }
                | CardEffect::StartRoundGainIfReedBedReceivedReed { good, amount } => {
                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                }
                CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed => {
                    // Family growth is worth about 12 food-equivalent, the
                    // same estimate the AfterWorkerSpaceFamilyGrowth arm uses.
                    12 * horizon / 2
                }
                // E088: pay wood at round start to build fences; value the
                // larger printed tier like the B089 stable arm below.
                CardEffect::StartRoundBuildFencesIfStoneHouse { options } => options
                    .iter()
                    .map(|(wood_cost, fences)| {
                        card_good_value(Good::Wood) * i64::from(*fences) * horizon / 4
                            - card_good_value(Good::Wood) * i64::from(*wood_cost) * horizon / 4
                    })
                    .max()
                    .unwrap_or(0),
                CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => {
                    // One stable per round costs 1 wood on the printed card, so
                    // the saved wood is the value of the ability.
                    card_good_value(Good::Wood) * i64::from(*wood_cost) * horizon / 4
                }
                CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => offers
                    .iter()
                    .map(|offer| {
                        card_good_value(offer.gain_good) * i64::from(offer.gain_amount)
                            - card_good_value(Good::Food) * i64::from(offer.cost_food)
                    })
                    .max()
                    .unwrap_or(0)
                    * 3
                    / 2,
                CardEffect::StartRoundChooseExchange { options } => options
                    .iter()
                    .flat_map(|o| o.receive.iter())
                    .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                    .max()
                    .unwrap_or(0)
                    / 2,
                // E126 収税官: one printed choice per round while living in
                // a stone house; value the best printed option, like the
                // C103 exchange arm above.
                CardEffect::StartRoundChooseGainIfStoneHouse { options } => options
                    .iter()
                    .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                    .max()
                    .unwrap_or(0)
                    / 2,
                CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
                    card_good_value(Good::Wood) * horizon / 2
                }
                CardEffect::WorkPhaseStartOptionalExchange { receive, .. } => receive
                    .iter()
                    .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                    .sum::<i64>()
                    .max(0)
                    / 2,
                // D066/C061 bake-bread exchanges: net value per use (receive
                // minus give, plus the printed bonus points), halved like
                // the work-phase-start optional exchange.
                CardEffect::BeforeBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                }
                | CardEffect::AfterBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                } => {
                    let gain = card_good_value(*receive) * i64::from(*receive_amount);
                    let cost = card_good_value(*give) * i64::from(*give_amount);
                    ((gain - cost) + i64::from(*bonus_points) * 4).max(0) / 2
                }
                CardEffect::WorkPhaseStartGain {
                    good,
                    amount,
                    house,
                    rooms,
                } => {
                    let base = card_good_value(*good) * i64::from(*amount) * horizon;
                    if house.is_some() || rooms.is_some() {
                        base / 2
                    } else {
                        base
                    }
                }
                CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => {
                    i64::from(*points) * 6 * horizon / 2
                }
                // B081 手引き車: one threshold-gated building resource per
                // work phase; value it like the other half-weighted optional
                // work-phase-start gains.
                CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { take_amount, .. } => {
                    card_good_value(Good::Stone) * i64::from(*take_amount) * horizon / 2
                }
                CardEffect::Passive { .. } => horizon * 5,
                // B016 解体ハンマー's free stable saves the printed 2 wood and
                // doubles one pasture's capacity; halved like the other
                // optional triggers (at most two renovations per game).
                CardEffect::AfterRenovationOptionalExchange { .. } => horizon,
                CardEffect::AfterRenovationBuildStable { .. } => horizon * 6,
                                CardEffect::EndGameBonus { .. } => 12,
                                // E136 all-player "most pastures" comparison — the
                                // shared bonus can also go to opponents; scored like
                                // the owner-only end-game bonuses.
                                CardEffect::AllPlayerEndGameBonus { .. } => 12,
                                // C135/D135/D136/E136: highest unstarted-rounds resource tier;
                                // E136's Build Fences action is valued separately from
                                // free pasture spaces and still pays normal material costs.
                                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                                    good,
                                    thresholds,
                                    fence_spaces,
                                    build_fences_action,
                                } => {
                                    let top = thresholds
                                        .iter()
                                        .map(|(_, amount)| *amount)
                                        .max()
                                        .unwrap_or(0);
                                    let action_value = if *build_fences_action {
                                        horizon * 3
                                    } else {
                                        0
                                    };
                                    card_good_value(*good) * i64::from(top)
                                        + horizon * 3 * i64::from(*fence_spaces)
                                        + action_value
                                }
                                // A136 監督官: value the cumulative
                                // unstarted-rounds tier from the shared
                                // helpers (the hand-less `cards::play`
                                // projection has no round context).
                                CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
                                    let amount = crate::cards::resolve_threshold_tier(
                                        usize::from(unstarted_rounds_remaining(round)),
                                        rows,
                                    );
                                    card_good_value(*good) * i64::from(amount)
                                }
                                CardEffect::AfterHarvestBakeGain { amount } => i64::from(*amount) * horizon,
                                                                CardEffect::AfterHarvestGain { good, amount, .. }
                                | CardEffect::AfterHarvestGainIfAtLeast { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // E099 無関心な親: conditional on the stone
                                // house; same optimistic half-weight as the
                                // sibling house/work-phase-gated point arms.
                                CardEffect::AfterHarvestGainPointsIfHouse { points, .. } => {
                                    i64::from(*points) * 6 * horizon / 2
                                }
                                // C066: the conditional choice grants the primary or the
                                // upgrade gain; value the better of the two at the same
                                // optimistic discount as the sibling after-harvest arms.
                                CardEffect::AfterHarvestChooseGainIfAtLeast {
                                    good,
                                    amount,
                                    upgrade_gain,
                                    upgrade_amount,
                                    ..
                                } => {
                                    let primary = card_good_value(*good) * i64::from(*amount);
                                    let upgrade = card_good_value(*upgrade_gain) * i64::from(*upgrade_amount);
                                    primary.max(upgrade) * horizon
                                }
                                // A118: the exchange is plan-driven and capped at 2 buys per
                                                                // harvest, so value one purchase per remaining harvest at a
                                                                // 50% discount (mirrors the sibling conditional arms).
                                                                CardEffect::HarvestFieldOptionalExchange { gain, gain_amount, .. } => {
                                                                                                                                    card_good_value(*gain) * i64::from(*gain_amount) * horizon / 2
                                                                                                                                }
                                                                // C113 冬場の管理人: the fixed-policy end-of-harvest
                                                                // purchase nets the gained good against the food paid,
                                                                // once per harvest when affordable; halved like the
                                                                // sibling optional exchanges.
                                                                CardEffect::AfterHarvestOptionalExchange {
                                                                    cost,
                                                                    cost_amount,
                                                                    gain,
                                                                    gain_amount,
                                                                } => {
                                                                    let net = card_good_value(*gain) * i64::from(*gain_amount)
                                                                        - card_good_value(*cost) * i64::from(*cost_amount);
                                                                    net.max(0) * horizon / 2
                                                                }
                                                                // B082 資産価値: card-choice heuristic only. It values the card
                                                                // by the net of one 1-food -> 1-wood purchase per harvest, halved
                                                                // like the optional exchanges. The actual purchase is an explicit
                                                                // owner decision (the headless default declines).
                                                                CardEffect::AfterHarvestOptionalPurchase => {
                                                                    let net = card_good_value(Good::Wood)
                                                                        - card_good_value(Good::Food);
                                                                    net.max(0) * horizon / 2
                                                                }
                                                                                                                                // OnPlayExchange (A036/D009): value the receive resources.
                                                                // A036: food -> points (1 point ≈ 1 food value).
                                                                // D009: sheep -> boar + cattle (1 boar + 1 cattle ≈ 2 sheep value).
                                                                CardEffect::OnPlayExchange { receive, .. } => {
                                                                    receive
                                                                        .iter()
                                                                        .map(|res| match res {
                                                                            crate::cards::ExchangeResource::Good(g) => card_good_value(*g),
                                                                            crate::cards::ExchangeResource::Animal(a) => card_animal_value(*a),
                                                                            crate::cards::ExchangeResource::Points => 1, // 1 point ≈ 1 food value
                                                                        })
                                                                        .sum::<i64>()
                                                                        * horizon
                                                                }
                                                                // harvest_feeding automatic gains (D012): fixed per-harvest grant
                                                                                                                                CardEffect::HarvestFeedingGain { good, amount, .. } => {
                                                                                                                                    let good_val = good.map(card_good_value).unwrap_or(0);
                                                                                                                                    good_val * i64::from(*amount) * horizon
                                                                                                                                }
        CardEffect::HarvestFeedingGainIfHouse { good, clay_amount, stone_amount } => {
            let amount = match player.house {
                House::Clay => *clay_amount,
                House::Stone => *stone_amount,
                House::Wood => 0,
            };
            card_good_value(*good) * i64::from(amount) * horizon
        }
        // D076 生活保護: conditional post-feeding relief when food == 0
        CardEffect::HarvestFeedingEndGainIfNoFood { gains } => {
            let per_harvest: i64 = gains
                .iter()
                .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                .sum();
            per_harvest * horizon / 2
        }
                                                                                                                                // harvest_feeding optional exchanges (A062, C055, C059, C063, D062, D084): plan-driven, conditional
                                                                                                                                CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                                                                                                                                    let max_food = options.iter().map(|o| o.receive_food).max().unwrap_or(0);
                                                                                                                                    let max_points = options.iter().map(|o| o.receive_points).max().unwrap_or(0);
                                                                                                                                    let has_animal = options.iter().any(|o| o.receive_animal);
                                                                                                                                    let animal_val = if has_animal { card_animal_value(Animal::Sheep) } else { 0 };
                                                                                                                                    (card_good_value(Good::Food) * i64::from(max_food) + animal_val + i64::from(max_points)) * horizon / 2
                                                                                                                                }
                                                                                                                                // E085 皮なめし職人 (Master Tanner): when converting boar/cattle to food,
                                                                                                                                // may place 1 food on this card; when food equals rooms, card becomes a room.
                                                                                                                                CardEffect::ConvertAnimalToFoodBoar
                                                                                                                                | CardEffect::ConvertAnimalToFoodCattle => {
                                                                                                                                    // Heuristic: ~1 food per harvest when converting boar/cattle
                                                                                                                                    card_good_value(Good::Food) * horizon / 2
                                                                                                                                }
                                                                                                                                CardEffect::CheckCardBecomesRoom => {
                                                                                                                                    // Heuristic: room worth ~3 points, but conditional on food == rooms
                                                                                                                                    3 * horizon / 4
                                                                                                                                }
                                                                                                                                // E142 密輸業者 (Smuggler): up to 2 exchanges per harvest (wood->grain, grain->stone)
                                                                                                                                CardEffect::HarvestFeedingExchange => {
                                                                                                                                    // Heuristic: similar to optional exchanges, up to 2 food-equivalent per harvest
                                                                                                                                    card_good_value(Good::Food) * 2 * horizon / 2
                                                                                                                                }
                                                                                                                                // E083 牧人の笛: conditional per-harvest animal gain (needs an
                                                                                                                                // empty unfenced stable), so valued at half the animal worth.
                                                                                                                                CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { animal, amount, .. } => {
                                                                                                                                    card_animal_value(*animal) * i64::from(*amount) * horizon / 2
                                                                                                                                }
                                                                                                                                // New variants for market followup cards (PR #393)
                                // New variants for market followup cards (PR #393)
                                // New variants for after_worker_space simple gain cards (B017, B047, B051, B060, B063)
                                CardEffect::AfterWorkerSpendPlowField { .. } => horizon * 4, // plowing is valuable
                                CardEffect::HarvestBreedingOptionalBuy { gain_good, gain_amount, .. } => {
                                    card_good_value(*gain_good) * i64::from(*gain_amount) * 2
                                }
                                CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => {
                                    horizon * 2
                                }
                                CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
                                | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
                                | CardEffect::AfterWorkerDayLaborerChoice { .. } => {
                                    horizon * 3
                                }
                                CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
                                    horizon * 2
                                }
                                CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
                                    horizon * 5
                                }
                                CardEffect::AfterWorkerScheduleFood { rounds, .. } => {
                                    // Each use places 1 food on each of N future rounds
                                    card_good_value(Good::Food) * i64::from(*rounds) * horizon / 4
                                }
                                CardEffect::AfterWorkerGainPerAnimal { good, per, .. } => {
                                    // Approximate with 2 animals mid-game
                                    card_good_value(*good) * i64::from(*per) * 2 * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
                                    120 * horizon / 4
                                }
                                CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
                                    (card_good_value(Good::Wood) + card_good_value(Good::Reed))
                                        * horizon
                                        / 4
                                }
                                CardEffect::AfterWorkerPayToScheduleFood { pay_good, pay_amount, rounds, .. } => {
                                    // Net value: food gained minus grain paid
                                    let food_value = card_good_value(Good::Food) * i64::from(*rounds);
                                    let pay_cost = card_good_value(*pay_good) * i64::from(*pay_amount);
                                    (food_value - pay_cost) * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalExchange { give, give_amount, receive, receive_amount, .. } => {
                                    // Net value per use
                                    let gain = card_good_value(*receive) * i64::from(*receive_amount);
                                    let cost = card_good_value(*give) * i64::from(*give_amount);
                                    (gain - cost) * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                                    pay_good,
                                    pay_amount,
                                    animal,
                                    amount,
                                    ..
                                } => {
                                    // Net value per use: animal gained minus the
                                    // payment resource spent.
                                    (card_animal_value(*animal) * i64::from(*amount)
                                        - card_good_value(*pay_good) * i64::from(*pay_amount))
                                        * horizon
                                        / 4
                                }
                                // C154: the optional point purchase is a
                                // post-work decision, not a play-time gain.
                                CardEffect::AfterWorkerAccumulationPairBuyPoints { .. } => 0,
                                CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals {
                                    replaced_food,
                                    animals,
                                    food_per_remaining_harvest,
                                    ..
                                } => {
                                    // C168 動物捕り: net value per Day Laborer
                                    // use — the three species gained minus the
                                    // food paid (the returned printed food
                                    // plus the per-remaining-harvest payment,
                                    // valued at the current round's remaining
                                    // harvests).
                                    let gained: i64 = animals
                                        .iter()
                                        .map(|animal| card_animal_value(*animal))
                                        .sum();
                                    let remaining =
                                        crate::on_play_immediate_batch_ops::remaining_harvests(round);
                                    let paid = i64::from(*replaced_food)
                                        + i64::from(*food_per_remaining_harvest)
                                            * i64::from(remaining);
                                    (gained - card_good_value(Good::Food) * paid) * horizon / 4
                                }
                                // A164 柴刈り: net value per use; the paid wood
                                // returns to the accumulation space, so the
                                // exchange only defers spending it.
                                CardEffect::AfterWorkerSpendAnimalExchange { give, give_amount, animal, animal_amount, .. } => {
                                    let gain = card_animal_value(*animal) * i64::from(*animal_amount);
                                    let cost = card_good_value(*give) * i64::from(*give_amount);
                                    (gain - cost) * horizon / 4
                                }
                                CardEffect::StockProtectorFencing { wood } => card_good_value(Good::Wood) * i64::from(*wood) * horizon / 4,
                                CardEffect::AfterOwnFamilyGrowthGain { good, amount } => {
                                    card_good_value(*good)
                                        * i64::from(*amount)
                                        * i64::from(5u8.saturating_sub(after.family))
                                }
                                CardEffect::AfterOtherPlayerFifthPersonGain { good, amount } => card_good_value(*good) * i64::from(*amount),
                                // Issue #2165 vocabulary: both halves watch another
                                // player's construction; value them with the same
                                // conservative horizon share as the generic
                                // other-player renovation reward below.
                                CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { good, amount, .. }
                                | CardEffect::AfterOtherPlayerRenovationToHouseGain { good, amount, .. }
                                | CardEffect::AfterOtherPlayerRoomBuildGain { good, amount, .. }
                                | CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 3
                                }
                                CardEffect::AfterRoomBuildPerRoomFoodPoints { .. } => 0,
                                CardEffect::AfterRoomBuildDiscountedImprovementAction { .. } => 0,
                                CardEffect::AfterAnyWoodRoomBuildGain { good, amount } | CardEffect::AfterOtherPlayerRenovationGain { good, amount } => card_good_value(*good) * i64::from(*amount) * horizon / 3,
                                CardEffect::AfterAnyWorkerGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerOthersGain { good, amount, .. }
                                | CardEffect::AfterOtherPlayerWorkerGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerWoodlandPairGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerPigMarketGain { good, amount }
                                | CardEffect::AfterAnyWorkerQuarryGain { good, amount, .. } => {
                                    // Fires on any player's use of the space; approximate with per-round expectation
                                    card_good_value(*good) * i64::from(*amount) * horizon / 4
                                }
                                CardEffect::AfterAnyWorkerBonusPoints { amount, .. } => {
                                    // D134: fires on any player's use of Fishing; value
                                    // the bonus point at the per-round expectation like
                                    // the other any-player worker rewards above.
                                    i64::from(*amount) * horizon * 3 / 4
                                }
                                CardEffect::AfterAnyWorkerPigMarketGainAnimal { amount, .. } => {
                                    // C164: same per-round expectation, valued
                                    // like the other animal grants.
                                    3 * i64::from(*amount) * horizon / 4
                                }
                                CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                                    base_good,
                                    base_amount,
                                    ..
                                } => {
                                    // B143: fires on any player's use of Hollow;
                                    // value the base clay gain at per-round expectation.
                                    card_good_value(*base_good) * i64::from(*base_amount) * horizon / 4
                                }
                                CardEffect::HarvestStartGain { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => horizon * 3,
                                CardEffect::HarvestStartGainAnimalByFencedStables => horizon * 3,
                                CardEffect::BeforeBakeBreadGainPerAccumulationWorker {
                                    good,
                                    amount,
                                } => card_good_value(*good) * i64::from(*amount) * horizon / 2,
                                CardEffect::HarvestStartGainIfFields { good, amount, .. } => {
                                                                    // Conditional on field count; optimistic half-weight
                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                }
                                                                                                                                // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
                                                                                                                                CardEffect::OnPlayBuildPasture { .. } => {
                                                                                                                                    // Free 1-space pasture: ~1-2 wood value + animal capacity
                                                                                                                                    horizon * 3
                                                                                                                                }
                                                                                                                                // E094 預言者: normal-cost fence grant — one
                                                                                                                                // cell's pasture value minus the wood paid for
                                                                                                                                // its new segments (half of the free grant).
                                                                                                                                CardEffect::OnPlayBuildFences => horizon * 2,
                                                                                                                                CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                                                                                                                                    // Draw occupation, play for food_cost or pass left.
                                                                                                                                    // Heuristic: ~1 occupation value - food_cost
                                                                                                                                    10 - i64::from(*food_cost)
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayGainByHandOccupationCount { bands, .. } => {
                                                                                                                                    // Gain 1 resource based on hand occupation count.
                                                                                                                                    // Typical mid-game: 3-4 occupations -> stone (value ~2)
                                                                                                                                    card_good_value(bands[0].1) // first band's good as baseline
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayExchangeGain {
                                                                                                                                    give,
                                                                                                                                    receive,
                                                                                                                                    give_amount,
                                                                                                                                    receive_amount,
                                                                                                                                    ..
                                                                                                                                } => {
                                                                                                                                    // Exchange give_amount of give for receive_amount of receive
                                                                                                                                    (card_good_value(*receive) * i64::from(*receive_amount))
                                                                                                                                        .saturating_sub(card_good_value(*give) * i64::from(*give_amount))
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayGainOrExchangeAnimal {
                                                                                                                                    gain_good,
                                                                                                                                    gain_amount,
                                                                                                                                    pay_good,
                                                                                                                                    pay_amount,
                                                                                                                                    animal,
                                                                                                                                    ..
                                                                                                                                } => {
                                                                                                                                    // Gain gain_good or pay pay_good for animal
                                                                                                                                    // Heuristic: max of (gain value, animal value - pay cost)
                                                                                                                                    let gain_val = card_good_value(*gain_good) * i64::from(*gain_amount);
                                                                                                                                    let exchange_val = card_animal_value(*animal)
                                                                                                                                        .saturating_sub(card_good_value(*pay_good) * i64::from(*pay_amount));
                                                                                                                                    gain_val.max(exchange_val)
                                                                                                                                }
                                // A015/A018/A021/A023/A024 after_worker_space effects
                                CardEffect::AfterWorkerSpaceBuildStable { wood_cost, .. } => {
                                    // Build stable for reduced wood cost; value depends on board state
                                    i64::from(*wood_cost) * 3 * horizon / 4
                                }
                                CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => horizon * 6,
                                CardEffect::AfterWorkerSpaceOptionalPlow { amount, .. } => {
                                    3 * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerSpacePlowFields { amount, .. } => {
                                    // Plow fields; each field is worth ~3 food equivalent
                                    3 * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerSpaceFamilyGrowth { food_amount, .. } => {
                                    // Family growth (worth ~12) + food
                                    12 + card_good_value(Good::Food) * i64::from(*food_amount)
                                }
                                CardEffect::AfterWorkerSpaceImprovementAction { must_spend_stone, .. } => {
                                    // Improvement action with stone requirement
                                    if *must_spend_stone { horizon * 8 } else { horizon * 5 }
                                }
                                // E141 野菜販売人: an optional granted "Major or
                                // Minor Improvement" action with no stone
                                // requirement, valued like the A095 grant.
                                CardEffect::AfterWorkerSpaceOptionalImprovementAction { .. } => {
                                    horizon * 5
                                }
                                CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { .. } => {
                                    horizon * 5
                                }
                                // B128 配管工: an optional renovation that costs 2
                                // fewer building resources after the Major Improvement
                                // space; valued like the sibling granted actions, net of
                                // the one resource discount the heuristic can price.
                                CardEffect::AfterWorkerSpaceGrantRenovation { .. } => {
                                    horizon * 4
                                }
                                CardEffect::AfterWorkerSpaceBakeBread { .. } => {
                                    // Additional bake action; value depends on grain/improvements
                                    horizon * 6
                                }
                                // C025 Steam Machine: fires only when the
                                // owner's last worker lands on an accumulation
                                // space, so it is worth less than the
                                // unconditional sibling bake grants above.
                                CardEffect::AfterLastAccumulationSpaceBakeBread => {
                                    horizon * 5
                                }
                                // B025 パン焼き棒: an extra Bake Bread action
                                // after each occupation play; valued like the
                                // sibling granted bake actions.
                                CardEffect::AfterOccupationBakeBread => horizon * 6,
                                CardEffect::OnPlayBakeBread => horizon * 6,
                                CardEffect::BeforeBakeBreadReplaceWithFreeOccupation => {
                                    horizon * 4
                                }
                                CardEffect::HarvestFeedingBakeBread => card_good_value(Good::Food) * horizon / 2,
                                // A072 石灰肥料: one extra crop token per planted
                                // field per Quarry use; the heuristic cannot
                                // count quarry uses or farm growth, so value one
                                // per-field grant per remaining round at the
                                // conditional half-weight like the sibling
                                // conditional arms.
                                CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => {
                                    card_good_value(Good::Grain) * horizon / 2
                                }
                                // E115 Seed Servant: a granted Bake Bread or
                                // Sow action after the matching seed space,
                                // valued like the sibling granted actions.
                                CardEffect::GrantActionAfterSpace { .. } => horizon * 5,
                                // A073 農業用肥料: a granted Sow action after
                                // an action that converted enough unused
                                // farmyard spaces, valued like the sibling
                                // granted actions.
                                CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. } => {
                                    horizon * 5
                                }
                                // E015 釘入れかご: a granted Build Fences
                                // action after a wood space, net of the 1
                                // stone paid onto the space.
                                CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => {
                                    (horizon * 5).saturating_sub(card_good_value(Good::Stone))
                                }
                                // B015 工作台: a fence-discounted new
                                // pasture funded by the wood the space use
                                // just paid out; value it like the sibling
                                // granted Build Fences action above (the
                                // payment comes out of wood the owner would
                                // otherwise keep, not out of an extra cost).
                                CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. } => {
                                    horizon * 5
                                }
                                // B028 林学教育: each Forest use grants a free
                                // occupation play (after-worker decision), so
                                // value it like the other granted-action arms
                                // above rather than as a free gain.
                                CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => {
                                    horizon * 5
                                }
                                // B026 耕地の垣根: a granted Build Fences
                                // action after Grain Utilization with no
                                // resource payment beyond the fences'
                                // ordinary wood.
                                CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. } => {
                                    horizon * 5
                                }
                                // B027 工具箱: a post-turn workshop build
                                // offer. It is worth an improvement the
                                // owner still has to pay for, so it is
                                // valued like the granted improvement
                                // actions above (no stone requirement).
                                CardEffect::AfterTurnBuildWorkshopGrant => horizon * 5,
                                // C048 農園: 1 food after each own turn that
                                // uses a previously unused farmyard space;
                                // valued at the printed grant discounted
                                // for the turns that qualify.
                                CardEffect::AfterTurnUnusedFarmSpaceGain { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                // D027 再教育: an optional facility exchange
                                // (Joinery→Pottery or Pottery→Basketry) —
                                // valued like a granted workshop action.
                                CardEffect::AfterTurnRetrainingSwapOffer => horizon * 5,
                                // A048 削り馬: converts 1 wood into 3 food
                                // (net +3 food - 1 wood) after wood deposits
                                // leaving 5+ wood.
                                CardEffect::AfterWoodDepositThresholdExchange => {
                                    (card_good_value(Good::Food) * 3
                                        - card_good_value(Good::Wood))
                                    .max(0)
                                        * horizon
                                        / 2
                                }
                                // D074 王家の木材: a turn-end rebate of half
                                // the wood paid on qualifying build turns;
                                // worth about half a wood per remaining
                                // round of building activity.
                                CardEffect::AfterTurnWoodPaidRefund { .. } => {
                                    card_good_value(Good::Wood) * horizon / 2
                                }
                                // A095 釣り師: a granted "Major or Minor
                                // Improvement" action. It is worth an
                                // improvement the owner still has to pay for,
                                // so it is valued like the unconditional
                                // improvement action above (no stone
                                // requirement) rather than as a free gain.
                                CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                                    ..
                                } => horizon * 5,
                                // C072 収穫祭計画: an immediate field phase (a
                                // crop per planted field plus field-phase
                                // bonuses) followed by the same granted
                                // improvement action as A095 above.
                                CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => {
                                    horizon * 5
                                }
                                CardEffect::OnPlayRunFieldPhaseOnlyOwner => horizon * 5,
                                // A115 森林官: a granted one-field sow. The
                                // field's growth is worth a small conditional
                                // action grant, valued like the sibling
                                // granted-action estimate.
                                CardEffect::AfterWorkerSpaceSowOneField { .. } => horizon * 5,
                                CardEffect::AfterWorkerSpaceBuildRooms {
                                    reed_discount_per_room,
                                    ..
                                } => {
                                    // The extra room-building action is useful only when the
                                    // owner has room materials and an open site; value its reed
                                    // savings at a conditional, once-per-round estimate.
                                    card_good_value(Good::Reed)
                                        * i64::from(*reed_discount_per_room)
                                        * horizon
                                        / 2
                                }
                                // C083/C147 (main b876a46/f03d65b): animal gain variants from main.
                                CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { good, amount, .. } => {
                                    // D065 麦ふるい: conditional on harvesting 2+ grain this
                                    // field phase; optimistic half-weight like the sibling
                                    // conditional arms.
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerGainAnimal { animal, amount, .. } => {
                                                                    card_animal_value(*animal) * i64::from(*amount) * horizon
                                                                }
                                                                // A002 移動耕作 / B068 マメ畑 / C017 新しい畑: a free field is
                                                                // worth roughly one field's scoring and crop potential.
                                                                CardEffect::OnPlayPlowField { fields, .. } => {
                                                                    card_good_value(Good::Food) * i64::from(*fields) * horizon / 2
                                                                }
                                // C006/C007 on-play effects: stone placement and choice gain
                                // are resolved at play time; heuristic assigns neutral value.
                                // E097: the follow-up occupation/minor plays are player
                                // choices whose value depends on hand and supply; neutral.
                                CardEffect::OnPlayChoiceGain { .. }
                                | CardEffect::OnPlayChoiceAndBonusGain { .. }
                                | CardEffect::OnPlayImmediateAction { .. }
                                | CardEffect::OnPlayReturnStablesForGood { .. }
                                | CardEffect::OnPlayBeneficiaryPlay => 0,
                                // E167: the owner gains the printed extra
                                // animal plus one chosen gain at play time;
                                // the other seats' choices are not the
                                // owner's to value.
                                CardEffect::OnPlayEachPlayerChooseGain {
                                    good_options,
                                    animal_option,
                                    owner_extra_animal,
                                    owner_extra_amount,
                                } => {
                                    let chosen = good_options
                                        .iter()
                                        .map(|&(good, amount)| {
                                            card_good_value(good) * i64::from(amount)
                                        })
                                        .max()
                                        .unwrap_or(0)
                                        .max(match animal_option {
                                            Some((animal, amount)) => {
                                                card_animal_value(*animal) * i64::from(*amount)
                                            }
                                            None => 0,
                                        });
                                    chosen
                                        + card_animal_value(*owner_extra_animal)
                                            * i64::from(*owner_extra_amount)
                                }
                                CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
                                | CardEffect::OnPlayAddGoodToSingleRemainingFields
                                | CardEffect::OnPlayPlowZigzagField
                                | CardEffect::OnPlayReturnWorkerFromSpace { .. }
                                | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                                | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => 0,
                                CardEffect::OnPlayAddStoneToEmptyFields { .. }
                                | CardEffect::OnPlayPayAlternativeCost { .. }
                                | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                                | CardEffect::OnPlayExchangeAnimal { .. }
                                | CardEffect::OnPlayGainWoodPerAccumulationSpace
                                | CardEffect::OnPlayBuyAnimalWithFood { .. }
                                | CardEffect::OnPlayExchangeUpTo { .. }
                                | CardEffect::OnPlaySowCrop { .. }
                                | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => 0,
                                // PostPlayPassLeft is a zone move with no valuation.
                                CardEffect::PostPlayPassLeft => 0,
                                CardEffect::AfterImprovementPlayedGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // B049 天秤: the grant needs an occupation or improvement
                                // placement that rebalances the counts, so the same optimistic
                                // per-remaining-round estimate bounds it.
                                CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                                    good,
                                    amount,
                                    ..
                                } => card_good_value(*good) * i64::from(*amount) * horizon,
                                // Chapter 1 round-start cards: complex conditional effects not evaluated by heuristic
                                CardEffect::StartRoundPlowFieldIfHouse { .. }
                                | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                                | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                                | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                                | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                                | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => 0,
                                CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                                | CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 0,
                                // B114/A157/A049/C067: conditional round-start gains
                                // (B114 family+rooms, A157 Lessons occupants, A049
                                // accumulation grew, C067 non-harvest + pasture
                                // animals). Same optimistic per-remaining-round
                                // discount as the E111 conditional arm.
                                CardEffect::StartRoundGainIfFamilyAndRooms { good, amount, .. }
                                | CardEffect::StartRoundGainIfLessonsOccupants { good, amount, .. }
                                | CardEffect::StartRoundGainIfAccumulationGrew { good, amount, .. }
                                | CardEffect::StartRoundGainIfAccumulationAtLeast { good, amount, .. }
                                | CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { good, amount, .. }
                                | CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                                                                                                    good,
                                                                    amount,
                                                                    ..
                                                                } => card_good_value(*good) * i64::from(*amount) * horizon,
                                                                // C159 漁師の友人: the dynamic accumulation
                                                                // difference is valued optimistically as one
                                                                // printed good per remaining round.
                                                                CardEffect::StartRoundGainAccumulationDifference { good, .. } => card_good_value(*good) * horizon,
                                                                // A001/C002/E001: a free stable carries the same
                                                                                                // ongoing value as a built one (~2 wood saved +
                                                                                                // 2-animal capacity); E001's 3-stable "up to"
                                                                                                // counts each site.
                                                                                                CardEffect::OnPlayBuildStable { amount, .. } => {
                                                                                                    card_good_value(crate::model::Good::Wood)
                                                                                                        * i64::from(*amount)
                                                                                                        * 2
                                                                                                }
                                                                                                CardEffect::OnPlayRenovate { cost, .. } => match cost {
                                                                                                    crate::cards::RenovateCost::FreeBuildingResources => 18,
                                                                                                    crate::cards::RenovateCost::DiscountOneBuildingResource => 8,
                                                                                                    // B128 配管工: losing 2 building
                                                                                                    // resources sits between the free and
                                                                                                    // the 1-resource discount.
                                                                                                    crate::cards::RenovateCost::MaterialDiscount { .. } => 6,
                                                                                                    crate::cards::RenovateCost::Normal => 4,
                                                                                                },
                                                                                                // B-band ch01 remaining effects (B054/B117/B160)
                                                                                                // B054 肥料運搬車: one food per stable after each Sow;
                                                                                                // the heuristic cannot count sow actions, so value
                                                                                                // one gain per remaining round at a conditional
                                                                                                // half-weight like the sibling conditional arms.
                                                                                                CardEffect::AfterSowGainIfVegetableSown { gains } => {
                                    gains
                                        .iter()
                                        .map(|(good, amount)| {
                                            card_good_value(*good) * i64::from(*amount)
                                        })
                                        .sum::<i64>()
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterSowGainWithRoundAlternative {
                                    primary_good,
                                    primary_amount,
                                    ..
                                } => {
                                    card_good_value(*primary_good)
                                        * i64::from(*primary_amount)
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterSowGainPerStable { good, amount, .. }
                                | CardEffect::AfterSowGainPerVegetableField { good, amount, .. } => {
                                                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                // E079: one stone per sow action at a conditional half-weight;
                                                                                                // E071: one extra crop token per pasture-adjacent sown field,
                                                                                                // valued like one conditional grain-equivalent gain.
                                                                                                CardEffect::AfterSowGainIfSownAtLeast { good, amount, .. } => {
                                                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                CardEffect::AfterSowExtraCropOnPastureAdjacent { amount } => {
                                                                                                    i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                // B117 情報屋 / B160 飲み屋の亭主: conditional
                                                                                                // end-of-work-phase gains; value one grant per
                                                                                                // remaining round at the same conditional
                                                                                                // half-weight as the E111 conditional arm.
                                                                                                | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
                                                                                                                                    gain,
                                                                                                                                    amount,
                                                                                                                                    ..
                                                                                                                                }
                                                                                                                                | CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood {
                                                                                              good: gain,
                                                                                              amount,
                                                                                              ..
                                                                                          }
                                | CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced {
                                                                                                                                    good: gain,
                                                                                                                                    amount,
                                                                                                                                    ..
                                                                                                                                }
                                | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
                                                                                                                                    good: gain,
                                                                                                                                    amount,
                                                                                                                                    ..
                                                                                                                                } => card_good_value(*gain) * i64::from(*amount) * horizon / 2,
                                // E143: 1 stone + 1 food when every clay
                                // accumulation space stays unoccupied from
                                // round 3 on; value the bundle at the same
                                // conditional half-weight as B160's arm.
                                CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied { gains, .. } => {
                                    gains
                                        .iter()
                                        .map(|(good, amount)| {
                                            card_good_value(*good) * i64::from(*amount)
                                        })
                                        .sum::<i64>()
                                        * horizon
                                        / 2
                                }
                                CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { good, amount, .. } => card_good_value(*good) * i64::from(*amount) * horizon / 6,
                                CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { good, amount, .. } => card_good_value(*good) * i64::from(*amount) * horizon / 6,
                                CardEffect::ReturningHomeGainIf { good, amount, .. } => card_good_value(*good) * i64::from(*amount) * horizon / 6,
                                CardEffect::ReturningHomeCopyEffect { max_round } => i64::from(*max_round).min(horizon) * 20,
                                // A035 水泳教室: bonus points per newborn
                                // returned from the space; roughly one
                                // attributed newborn lands in the window, so
                                // value the printed points once per remaining
                                // round at the point weight the sibling
                                // point arms use (×6, discounted /6 like the
                                // conditional return-home arm above).
                                CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                                    points_per_newborn,
                                    ..
                                } => i64::from(*points_per_newborn).max(0) * horizon,
                                // A029 ビールベンチ: optional 1-grain payment
                                // for 1 bonus point; the owner can decline, so
                                // value only the point side per remaining
                                // round at the weight the sibling point arm
                                // uses (the avoidable 1-grain cost is not
                                // charged to the heuristic).
                                CardEffect::ReturningHomeOptionalPayment {
                                    gain_points,
                                    ..
                                } => i64::from(*gain_points).max(0) * horizon,
                                // D010 コウノトリの巣: optional family growth
                                // once per round while a room stands empty;
                                // value it like the other optional family
                                // growth arms (conservative: the family cap
                                // and room count bound how often it fires).
                                CardEffect::ReturningHomeOptionalFamilyGrowth { .. } => {
                                    horizon * 5
                                }
                                // D018 蒸気鋤: a paid plow the automatic
                                // paths decline, so it adds no value here.
                                CardEffect::ReturningHomePaidFarmlandUse { .. } => 0,
                                // E023 Apiary: the headless path declines the
                                // optional sow, so it adds no value here.
                                CardEffect::ReturningHomeApiarySowOneField => 0,
                                // D051 Archway: the relocation offer is
                                // declined on automatic/headless paths, so
                                // this static projection adds no value.
                                CardEffect::ReturningHomeRelocateArchwayWorker => 0,
                                CardEffect::ReturningHomeCurator => 0,
                                // E010 Straw Hat: the relocation-or-food offer
                                // is declined on automatic/headless paths, so
                                // this static projection adds no value.
                                CardEffect::ReturningHomeStrawHatRelocateOrFood => 0,
                                // D097 無心する学生: one free occupation play
                                // per harvest (the owner answers the offer, so
                                // the value is real) — the same granted-action
                                // weight as the A131 free-play arm.
                                CardEffect::HarvestStartFreeOccupation => 2 * horizon / 4,
                                // C092 秋の母: optional paid family growth once
                                // per harvest while a room stands empty; value
                                // it like the D010 optional family growth arm
                                // (conservative: the family cap, room count and
                                // the printed 3-food payment bound how often it
                                // fires).
                                CardEffect::HarvestStartOptionalFamilyGrowth { .. } => {
                                    horizon * 5
                                }
                                // C097 種子研究者: one fee-0 occupation play per
                                // round whose seed-pair condition holds (the
                                // owner answers the offer) at the same
                                // granted-action weight as the D097 arm.
                                CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied {
                                    ..
                                } => 2 * horizon / 4,
                                // E020: free plow when owner holds both seed spaces;
                                // declined on automatic paths, so no simulated value.
                                CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied {
                                    ..
                                } => 0,
                                // D097 無心する学生: the begging marker is not a
                                // Good, so the simulated supply delta above does
                                // not see it; charge the printed -3 points per
                                // marker at the same ×6 weight as card_points.
                                CardEffect::OnPlayGainBegging { amount } => {
                                    -6 * i64::from(*amount) * 3
                                }
                                // D107 釣鐘鋳造師: discarding ALL clay is a
                                // state-dependent optional payment the
                                // automatic paths decline; valuing either
                                // payout without charging the whole clay
                                // stock would overstate it, so like D018 it
                                // adds no value here.
                                CardEffect::ReturningHomeDiscardAllClayChoice { .. } => 0,
                                // D102 厩の見本作り: returning a stable is a
                                // state-dependent optional exchange (a built
                                // stable for 1 wood/1 grain/1 food plus a minor
                                // action) that the automatic paths decline; like
                                // D107 it adds no simulated value here.
                                CardEffect::ReturningHomeReturnStableForMinorAction { .. } => 0,
                                // B139 森林科学者: conditional return-home gain
                                // (board wood empty); value the larger printed
                                // tier per remaining round at the conditional
                                // half-weight like the B117/B160 arm above.
                                CardEffect::RoundEndGainIfBoardWoodEmpty { food_rounds_1_4, food_round_5_plus } => card_good_value(Good::Food) * i64::from((*food_rounds_1_4).max(*food_round_5_plus)) * horizon / 2,
                                // D079 Carrot Museum: value the current scaled
                                // counts once per remaining listed round end;
                                // floor the vegetable count at one expected
                                // later vegetable, mirroring the other
                                // recurring-gain estimates.
                                CardEffect::RoundEndGainFromVegetables { rounds } => {
                                    let opportunities =
                                        (round..=14).filter(|r| rounds.matches(*r)).count() as i64;
                                    let fields = crate::cards::declared_crop_fields_growing(
                                        player,
                                        crate::model::Crop::Vegetable,
                                    );
                                    let vegetables = player.supply.get(Good::Vegetable);
                                    (card_good_value(Good::Stone) * i64::from(fields)
                                        + card_good_value(Good::Wood)
                                            * i64::from(vegetables.max(1)))
                                        * opportunities
                                }
                                // Round-space placement chapter
                                // (A019/A044/A047/B020/B045/D043): the scheduled
                                // goods arrive over the coming rounds, so each
                                // payload is valued at the per-remaining-round
                                // discount the sibling scheduled-food arm
                                // (`AfterWorkerScheduleFood`) uses. The field
                                // tiles are worth the same free field an
                                // `OnPlayPlowField` is worth, and the
                                // collection half of the pair grants nothing
                                // new (it is what pays the schedule).
                                CardEffect::OnPlayPlaceAlternatingPayloads {
                                    rounds,
                                    first,
                                    second,
                                } => {
                                    let payload_value = |payload: &RoundSpacePayload| match payload {
                                        RoundSpacePayload::Good { good, amount } => {
                                            card_good_value(*good) * i64::from(*amount)
                                        }
                                        RoundSpacePayload::Animal { animal, amount } => {
                                            card_animal_value(*animal) * i64::from(*amount)
                                        }
                                        _ => 0,
                                    };
                                    let first_count = u32::from(*rounds).div_ceil(2);
                                    let second_count = u32::from(*rounds) / 2;
                                    (payload_value(first) * i64::from(first_count)
                                        + payload_value(second) * i64::from(second_count))
                                        * horizon
                                        / 4
                                }
                                CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                                | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
                                    payloads,
                                    ..
                                }
                                | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                                    payloads, ..
                                } => payloads
                                    .iter()
                                    .map(|payload| match payload {
                                        crate::model::RoundSpacePayload::Good { good, amount } => {
                                            card_good_value(*good) * i64::from(*amount) * horizon / 4
                                        }
                                        RoundSpacePayload::Animal { animal, amount } => {
                                            card_animal_value(*animal)
                                                * i64::from(*amount)
                                                * horizon
                                                / 4
                                        }
                                        crate::model::RoundSpacePayload::FieldTile => {
                                            card_good_value(Good::Food) * horizon / 2
                                        }
                                        // These are not unconditional grants;
                                        // their value depends on their future action.
                                        crate::model::RoundSpacePayload::Stable
                                        | crate::model::RoundSpacePayload::Room
                                        | crate::model::RoundSpacePayload::Marker => 0,
                                    })
                                    .sum(),
                                // B065 小麦貯蔵庫: the paid material picks how
                                // many upcoming round spaces receive 1 grain
                                // (wood 2 / clay 3 / stone 4). The player picks
                                // the branch, so like the sibling conditional
                                // arms this values the largest branch as an
                                // upper bound, each placement at the same
                                // per-remaining-round discount as
                                // `OnPlayPlaceOnRoundSpaces`. The raw effect is
                                // inert in the single-player projection above
                                // (engine::work materializes it), so only this
                                // forecast counts.
                                CardEffect::OnPlayPlaceGrainByPaidMaterial {
                                    rounds_by_paid_good,
                                } => {
                                    let max_rounds = rounds_by_paid_good
                                        .iter()
                                        .map(|(_, rounds)| i64::from(*rounds))
                                        .max()
                                        .unwrap_or(0);
                                    max_rounds * card_good_value(Good::Grain) * horizon / 4
                                }
                                CardEffect::StartRoundCollectOwnRoundSpace => 0,
                                // B076: removing its own remaining deliveries on
                                // the next renovation grants nothing by itself;
                                // the placed wood is already valued by the
                                // placement arm above.
                                CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => 0,
                                // A041 キッチンスライサー: 2 wood + 1 vegetable per
                                // fireplace -> hearth upgrade. The heuristic cannot
                                // count upgrades, so value one upgrade's bundle at
                                // the conditional half-weight the sibling
                                // conditional arms use.
                                CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                                    (card_good_value(Good::Wood) * i64::from(*wood)
                                        + card_good_value(Good::Vegetable) * i64::from(*vegetable))
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterRenovationInRounds {
                                    rounds,
                                    goods,
                                    points,
                                    ..
                                } => {
                                    if rounds.rounds.iter().any(|&r| r >= round) {
                                        goods
                                            .iter()
                                            .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                            .sum::<i64>()
                                            + i64::from(*points) * 6
                                    } else {
                                        0
                                    }
                                }
                                CardEffect::OnPlayGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                } => {
                                    if rounds.matches(round) {
                                        goods
                                            .iter()
                                            .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                            .sum::<i64>()
                                            + i64::from(*points) * 6
                                    } else {
                                        0
                                    }
                                }
                                CardEffect::StartRoundGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                }
                                | CardEffect::AfterWorkerGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                    ..
                                } => {
                                    let remaining = rounds
                                        .rounds
                                        .iter()
                                        .filter(|&&r| r >= round)
                                        .count()
                                        as i64;
                                    let per_hit = goods
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum::<i64>()
                                        + i64::from(*points) * 6;
                                    per_hit * remaining
                                }
                                CardEffect::OnPlayPlaceOnCard { .. }
                                | CardEffect::AfterWorkerPlaceOnCard { .. }
                                | CardEffect::AfterWorkerGainFromCard { .. }
                                | CardEffect::AfterRenovationRestockCard { .. }
                                | CardEffect::CardEmptyTrigger { .. }
                                | CardEffect::CardThresholdTrigger { .. }
                                | CardEffect::EndGameScoreFromCard { .. }
                                | CardEffect::OnPlayOccupationGainAllFromCard { .. }
                                | CardEffect::StartRoundGainFromCard { .. }
                                | CardEffect::StartRoundMoveAllFromCardInRounds { .. }
                                | CardEffect::BeforeWorkerSpaceBuildFences { .. }
                                | CardEffect::FeedingPhaseGainFromCard { .. }
                                | CardEffect::AfterHarvestPlaceOnCard { .. }
                                | CardEffect::ReturningHomePlaceOnCard { .. }
                                | CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
                                | CardEffect::AfterWorkerPlowExtraFromCard { .. }
                                | CardEffect::OnPlayPlaceFencesOnCard { .. }
                                | CardEffect::BuildFenceFreeFromCard { .. }
                                | CardEffect::StartRoundCardChoice { .. }
                                | CardEffect::AfterCardPlayGainFromCard { .. }
                                | CardEffect::AfterMajorImprovementPlaceOnCard { .. }
                                | CardEffect::AfterAnyWorkerPlaceOnCard { .. }
                                | CardEffect::MajorImprovementFreeFromCard { .. }
                                | CardEffect::AfterRoomBuildPlaceOnCard { .. }
                                | CardEffect::BeforeCookingImprovementMoveFromCard { .. }
                                | CardEffect::AfterAnyImprovementPlaceOnCard { .. }
                                | CardEffect::FeedingPhaseGainPerCardCounter { .. }
                                | CardEffect::GrowFamilyNoRoom
                                | CardEffect::MoveAllCardCounterToSupply { .. }
                                | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                                | CardEffect::Anytime(_) => 0,
                                CardEffect::PlowField { amount, .. } => {
                                    card_good_value(Good::Food) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => 0,
                                // C081 資源拠点: the multiset load's trickle is
                                // opponent-driven (one marker per threshold
                                // take by ANY player). The heuristic cannot
                                // count takes, so it stays neutral; the
                                // sibling LIFO load keeps its harvest estimate.
                                CardEffect::CardStackLoadMultiset { .. } => 0,
                                CardEffect::AfterAnyTakeGainFromCardStack { .. } => 0,
                                // C163 素材運び: likewise opponent-driven and
                                // rare on the base board; stay neutral.
                                CardEffect::AfterAnyTakeAccumulationCountGain { .. } => 0,
                                // D126 畑の耕作者: seven goods trickle in one per
                                // field harvest. The heuristic cannot count
                                // harvests, so value one building-resource good
                                // per remaining round at the conditional
                                // half-weight the sibling conditional arms use.
                                CardEffect::CardStackLoad { tokens } => {
                                    let per_good = tokens
                                        .iter()
                                        .filter_map(|token| match token {
                                            crate::card_stack::CardStackToken::Good(good) => {
                                                Some(card_good_value(*good))
                                            }
                                            _ => None,
                                        })
                                        .sum::<i64>()
                                        / tokens.len().max(1) as i64;
                                    per_good * horizon / 2
                                }
                                CardEffect::SpendResource { options, .. } => {
                                    let best_gain = options
                                        .iter()
                                        .map(|opt| {
                                            let goods_val: i64 = opt
                                                .gain_goods
                                                .iter()
                                                .map(|(g, a)| {
                                                    card_good_value(*g)
                                                        * i64::from(a.max_static_hint())
                                                })
                                                .sum();
                                            let animal_val = opt
                                                .gain_animal
                                                .map(|(a, n)| card_animal_value(a) * i64::from(n))
                                                .unwrap_or(0);
                                            let pts_val = i64::from(opt.gain_points) * 4;
                                            goods_val + animal_val + pts_val
                                        })
                                        .max()
                                        .unwrap_or(0);
                                    best_gain * horizon / 3
                                }
                                CardEffect::HarvestStartBasketCarrierPurchase { .. } => 0,
                                CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => 0,
                                CardEffect::AfterImprovementGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // D080 only pays on printed clay >= 2, which the
                                // printed-cost judgment decides at build time; the
                                // choice heuristic stays neutral.
                                CardEffect::AfterImprovementGainPrintedCost => 0,
                                CardEffect::AfterImprovementGainIfPrintedCost { .. } => 0,
                                // E054 密輸品 pays a building resource for food
                                // only when the owner chooses; the choice
                                // heuristic stays neutral.
                                CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood {
                                    ..
                                } => 0,
                                CardEffect::AfterImprovementChooseGain { options } => options
                                    .iter()
                                    .map(|(good, amount)| {
                                        card_good_value(*good) * i64::from(*amount)
                                    })
                                    .max()
                                    .unwrap_or(0)
                                    * horizon,
                                CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
                                    let net = card_good_value(Good::Wood)
                                        * (2i64 - i64::from(*wood_cost)).max(0);
                                    net * i64::from(*amount) * horizon / 4
                                }
                                CardEffect::AfterFenceBuildExchange {
                                    wood_amount,
                                    fence_amount,
                                    food_amount,
                                    points,
                                } => {
                                    let gain = card_good_value(Good::Food)
                                        * i64::from(*food_amount)
                                        + i64::from(*points) * 6;
                                    let cost = card_good_value(Good::Wood)
                                        * i64::from(*wood_amount)
                                        + i64::from(*fence_amount) * 10;
                                    (gain - cost).max(0) * horizon / 4
                                }
                                CardEffect::AfterFencePlaceSheepOnLargePasture {
                                    amount,
                                    ..
                                } => card_animal_value(crate::model::Animal::Sheep) * i64::from(*amount),
                                CardEffect::AfterFenceNewPastureGain { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount)
                                }
                                CardEffect::AfterStableBuiltGainFood { amount, .. } => {
                                    card_good_value(Good::Food) * i64::from(*amount) * 2
                                }
                                // E108: 1 food per fence built on upcoming
                                // round spaces (typically ~1-4 spaces, delayed).
                                CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount } => {
                                    card_good_value(Good::Food) * i64::from(*amount) * 2
                                }
                                // A043 堆肥: food placed on future round
                                // spaces, gated on building a stable on the
                                // owner's own turn; value the covered rounds
                                // at the same conditional discount as the
                                // other stable-build effects.
                                CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces {
                                    amount,
                                    rounds,
                                } => {
                                    card_good_value(Good::Food)
                                        * i64::from(*amount)
                                        * i64::from(*rounds)
                                        / 2
                                }
                                // A074 厩の木: the same stable-gated future
                                // placement as A043, parameterized by good.
                                CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces {
                                    good,
                                    amount,
                                    rounds,
                                } => {
                                    card_good_value(*good)
                                        * i64::from(*amount)
                                        * i64::from(*rounds)
                                        / 2
                                }
                                CardEffect::AfterTurnMultipleStablesGainAnimal {
                                    animal,
                                    amount,
                                    ..
                                } => card_animal_value(*animal) * i64::from(*amount),
                                CardEffect::AfterStableOrdinalGain { .. } => 6,
                                CardEffect::OtherPlayerReactionCard { .. } => 10,
                                CardEffect::OtherPlayerInterruptCard { .. } => 10,
                                CardEffect::OnPlayGainByMajorImprovementsThresholds {
                                    good,
                                    tiers,
                                } => {
                                    let max_amt =
                                        tiers.iter().map(|(_, a)| *a).max().unwrap_or(0);
                                    card_good_value(*good) * i64::from(max_amt) / 2
                                }
                                CardEffect::CardActionSpace { .. } => 12,
                                CardEffect::HardCluster2Card { .. } => 12,
                                CardEffect::OnPlayGainPerRemainingRound {
                                    good,
                                    amount,
                                    bonus_points,
                                } => {
                                    let remaining = i64::from(14u8.saturating_sub(round));
                                    remaining
                                        * (card_good_value(*good) * i64::from(*amount)
                                            + i64::from(*bonus_points) * 6)
                                }
                                CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                                    let played_occ = crate::cards::occupation_count(set, player);
                                    let upcoming = rewards.get(played_occ..).unwrap_or(&[]);
                                    let total: i64 = upcoming
                                        .iter()
                                        .take(3)
                                        .map(|reward| match reward {
                                            crate::cards::OccupationOrderReward::Gain {
                                                good,
                                                amount,
                                            } => card_good_value(*good) * i64::from(*amount),
                                            crate::cards::OccupationOrderReward::PlowField {
                                                amount,
                                            } => card_good_value(Good::Food) * i64::from(*amount) * 2,
                                        })
                                        .sum();
                                    total * horizon.min(6) / 6
                                }
                                CardEffect::OnPlayGainBySpace {
                                    good, other_amount, ..
                                } => card_good_value(*good) * i64::from(*other_amount),
                                CardEffect::OnPlayPlowUpTo { maximum, .. } =>
                                    policy_card_field_sites(player, *maximum).len() as i64 * 9,
                                // C022: the optional immediate move plus an
                                // extra placement is a full work-turn value.
                                CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn => horizon * 6,
                                CardEffect::LazybonesReserveStables { .. } => 6,
                                CardEffect::HarvestStartBuyAnimalPerPasture { .. } => 2,
                                CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                                    ..
                                } => 2,
                                // E140 荷馬車の運転手: one round of food tied to
                                // how many building resources the owner takes, which
                                // this heuristic cannot read; valued like a small
                                // one-shot gain.
                                CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => 4,
                                // B146 イリュージョニスト: one building resource per use,
                                // at the discount of the other optional payments because
                                // every use also costs a hand card.
                                CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount } => {
                                    card_good_value(Good::Wood) * i64::from(*amount) * horizon / 4
                                }
                                // No guaranteed gain: the owner needs standing crops and pays once.
                                CardEffect::HarvestFieldOptionalAddCrop { .. }
                                | CardEffect::HarvestFieldBonusExchange { .. } => 0,
                                CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { max_round } => {
                                    on_play_animal_double_priority(player, round, *max_round)
                                }
                                CardEffect::SkipNextHarvest
                                | CardEffect::NextHarvestFamilyGrowthWithRoom
                                | CardEffect::ReplantLastCropAfterHarvest
                                | CardEffect::StableFertilizerExtraHarvest
                                | CardEffect::SowYieldDelta { .. }
                                | CardEffect::HarvestFinalBonusExchange { .. } => 0,
                                CardEffect::OnPlayGainIfOnlyOwnerWithRooms { gains, .. } => {
                                    gains
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum::<i64>()
                                        / 2
                                }
                                // E139: the policy chooses round 14, so the
                                // food amount is the remaining-round count.
                                CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
                                    card_good_value(Good::Food)
                                        * i64::from(14u8.saturating_sub(round))
                                }
                                CardEffect::AfterWorkerOptionalMultiExchange {
                                    give,
                                    give_amount,
                                    gains,
                                    ..
                                } => {
                                    let gain_val: i64 = gains
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum();
                                    let cost_val = card_good_value(*give) * i64::from(*give_amount);
                                    (gain_val - cost_val).max(0) * horizon.min(4) / 4
                                }
                                CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                                    ..
                                } => 3,
                                CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                                    ..
                                } => 2,
                                CardEffect::BeforeBakeBuildMajorImprovement { .. } => 0,
                                CardEffect::EndScoringGainVegetablesByCardSets => {
                                    card_good_value(crate::model::Good::Vegetable)
                                }
                                // C146 工房の助手: the placed pairs bank two
                                // building resources each for later retrieval
                                // (one pair per other player's renovation), so
                                // value the bank modestly at placement time.
                                CardEffect::OnPlayPlaceResourcePairsOnImprovements => {
                                    horizon * 2
                                }
                                CardEffect::AfterOtherPlayerRenovationClaimPlacedPair => {
                                    horizon * 4
                                }
                            };
    }
    Some(value)
}

/// E138 heuristic: value of the best species choice — animals that would
/// actually be placed (discards excluded) times the per-head card value.
/// Zero after `max_round` (playing then grants nothing) or with no animals.
fn on_play_animal_double_priority(player: &crate::model::Player, round: u8, max_round: u8) -> i64 {
    if round > max_round {
        return 0;
    }
    [
        crate::model::Animal::Sheep,
        crate::model::Animal::Boar,
        crate::model::Animal::Cattle,
    ]
    .iter()
    .map(|animal| {
        let kept = player.animal_count(*animal);
        if kept == 0 {
            return 0;
        }
        let plan = crate::card_events::auto_animal_plan(player, *animal, kept);
        i64::from(kept.saturating_sub(plan.discard)) * card_animal_value(*animal)
    })
    .max()
    .unwrap_or(0)
}

fn preferred_card(
    obs: &Observation,
    space: Space,
    kind: crate::cards::CardKind,
    fee: u32,
    after_family_growth: bool,
    shared_card_set: Option<&crate::cards::CardSet>,
) -> Option<(String, i64)> {
    let _hp_guard = crate::hotpath_profile::guard("preferred_card");
    if obs.hand.is_empty() {
        return None;
    }
    let candidates = {
        let _hp = crate::hotpath_profile::guard("pref_payers");
        crate::engine::candidate_placement_payers(
            &obs.card_definitions,
            obs.public.players.get(obs.player_id)?,
            &obs.public,
            space,
        )
    };
    let play_context = {
        let _hp = crate::hotpath_profile::guard("pref_play_context");
        crate::cards::CardPlayContext::for_seat(&obs.card_definitions, &obs.public, obs.player_id)
    };
    let owned_set;
    let set = match shared_card_set {
        Some(shared) => {
            debug_assert_eq!(shared.definitions, obs.card_definitions);
            shared
        }
        None => {
            let _hp = crate::hotpath_profile::guard("preferred_clone");
            owned_set = crate::cards::CardSet {
                definitions: obs.card_definitions.clone(),
            };
            &owned_set
        }
    };
    obs.hand
        .iter()
        .filter_map(|id| {
            let card = set.definition(id)?;
            let player: std::borrow::Cow<'_, Player> = candidates.iter().find_map(|payer| {
                let mut grown;
                // The engine resolves a family growth BEFORE paying and playing
                // the follow-up minor (the family-growth work flow calls grow()
                // and only then pay_for_card_play), so every playability check at
                // these spaces must use the post-growth state. The family-scaled
                // cost projection (B036) needs the +1 family member, and a
                // room-vs-family prerequisite (D021 男児希望's HasEmptyRoom)
                // would otherwise pass here with the pre-growth family and fail
                // in the engine after the growth fills the last room.
                let player = if after_family_growth {
                    grown = payer.as_ref().clone();
                    grown.family = grown.family.checked_add(1)?;
                    &grown
                } else {
                    payer.as_ref()
                };
                let can_play = {
                    let _hp = crate::hotpath_profile::guard("pref_can_play");
                    card.kind == kind
                        && crate::cards::can_play_in_context(set, card, player, play_context, fee)
                };
                if can_play {
                    let _hp = crate::hotpath_profile::guard("pref_player_clone");
                    Some(std::borrow::Cow::Owned(player.clone()))
                } else {
                    None
                }
            })?;
            let player = player.as_ref();
            // A010 板張りの小屋: cards printed 大きい進歩-only are legal only
            // through the Major Improvement action channel. The boardless
            // `can_play_in_context` defers that check to the play dispatcher
            // (documented on `CardRequirement::PlayViaMajorImprovementOnly`),
            // so the policy must not offer the card through this space's own
            // card-play channel (Meeting Place, Family Growth follow-ups, …).
            if space != Space::MajorImprovement
                && card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::Prerequisite {
                            rule: crate::cards::CardRequirement::PlayViaMajorImprovementOnly
                        }
                    )
                })
            {
                return None;
            }
            // `can_play_in_context` alone is not sufficient: the caller next
            // builds the action detail with `card_play_detail`, which can
            // still decline (e.g. a round-space placement whose minimum
            // count the projected supply cannot fund, or a choice option
            // with no affordable tier). Selecting such a card here would
            // make the whole detail policy decline for the chosen space
            // ("detail policy declined") even though another playable card
            // in hand has a producible detail. Require the detail too.
            {
                let _hp = crate::hotpath_profile::guard("pref_detail");
                card_play_detail(
                    obs,
                    space,
                    id.clone(),
                    kind == crate::cards::CardKind::Occupation,
                    fee,
                )?;
            }
            let priority = {
                let _hp = crate::hotpath_profile::guard("pref_priority");
                card_priority(set, card, player, fee, play_context)?
            };
            Some((id, priority))
        })
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(id, priority)| (id.clone(), priority))
}

/// Deterministic major-improvement buy on MeetingPlace via played
/// `AllowMajorViaMinor` / `AllowMajorViaMinorScoped` passives, reusing the
/// same ranking as `improvement_choice` and consulting resolved prices
/// (overrides + scoped/global discounts).
pub(super) fn major_via_minor_buy(obs: &Observation, p: &Player) -> Option<Action> {
    let market = &obs.public.improvement_market;
    let improvement = market
        .iter()
        .copied()
        .filter(|&i| {
            crate::cards::major_via_minor_allowed_for_defs(
                &obs.card_definitions,
                &p.played_cards,
                i,
            ) && crate::engine::affordable_with_cards(&obs.card_definitions, p, i, true)
        })
        .max_by_key(|&i| improvement_buy_value(i))?;
    Some(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement,
            instant_bake: 0,
        },
    })
}

fn improvement_buy_value(i: Improvement) -> i32 {
    match i {
        Improvement::Hearth4 | Improvement::Hearth5 => 50,
        Improvement::Fireplace2 | Improvement::Fireplace3 => 45,
        Improvement::Well => 40,
        Improvement::ClayOven | Improvement::StoneOven => 35,
        _ => 20,
    }
}

impl CardChoiceDetails {
    /// Same as [`DetailPolicy::produce`], reusing a caller-owned `CardSet` when
    /// available so search rollouts avoid deep-cloning `obs.card_definitions`.
    pub(crate) fn produce_with_card_set(
        &self,
        obs: &Observation,
        space: Space,
        shared_card_set: Option<&crate::cards::CardSet>,
    ) -> Option<Action> {
        let _hp_guard = crate::hotpath_profile::guard("card_choice_details");
        use crate::cards::CardKind;
        match space {
            Space::Lessons | Space::ExtraLessons => {
                let p = obs.public.players.get(obs.player_id)?;
                let played = p
                    .played_cards
                    .iter()
                    .filter(|id| {
                        obs.card_definitions
                            .iter()
                            .any(|card| card.id == **id && card.kind == CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(played > 0)
                } else if obs.public.players.len() == 3 || played >= 2 {
                    2
                } else {
                    1
                };
                let (card_id, _) = preferred_card(
                    obs,
                    space,
                    CardKind::Occupation,
                    fee,
                    false,
                    shared_card_set,
                )?;
                // A preferred occupation whose automatic detail cannot be
                // generated (e.g. round-space targets with no valid round)
                // must not decline the whole space: fall through to the
                // simple generator, which tries the first playable card.
                if let Some(detail) = card_play_detail(obs, space, card_id, true, fee) {
                    return Some(Action { space, detail });
                }
            }
            Space::MeetingPlace => {
                // D026 / E024 passive: a played AllowMajorViaMinor card lets the
                // owner build a major improvement with this Minor Improvement
                // space.
                if let Some(action) = major_via_minor_buy(obs, &obs.public.players[obs.player_id]) {
                    return Some(action);
                }
                if let Some((card_id, priority)) = preferred_card(
                    obs,
                    space,
                    CardKind::MinorImprovement,
                    0,
                    false,
                    shared_card_set,
                ) {
                    if priority >= 12 {
                        // As in the Lessons arm above, an ungeneratable
                        // automatic detail falls through to the simple
                        // generator instead of declining the space.
                        if let Some(detail) = card_play_detail(obs, space, card_id, false, 0) {
                            return Some(Action { space, detail });
                        }
                    }
                }
            }
            Space::MajorImprovement => {
                if let Some((card_id, priority)) = preferred_card(
                    obs,
                    space,
                    CardKind::MinorImprovement,
                    0,
                    false,
                    shared_card_set,
                ) {
                    if priority >= 12 {
                        if let Some(detail) = card_play_detail(obs, space, card_id, false, 0) {
                            return Some(Action { space, detail });
                        }
                    }
                }
            }
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                if let Some((card_id, priority)) = preferred_card(
                    obs,
                    space,
                    CardKind::MinorImprovement,
                    0,
                    true,
                    shared_card_set,
                ) {
                    if priority >= 12 {
                        let detail = match card_play_detail(obs, space, card_id.clone(), false, 0) {
                            Some(chosen @ Detail::PlayMinorWithPlow { .. }) => chosen,
                            Some(Detail::PlayMinorChoice { card_id, option })
                                if matches!(
                                    card_id.as_str(),
                                    "A064" | "B044" | "B046" | "C044" | "C040" | "C065"
                                ) =>
                            {
                                Detail::PlayMinorChoice { card_id, option }
                            }
                            Some(Detail::PlayMinor { .. }) => Detail::GrowWithMinor { card_id },
                            _ => Detail::None,
                        };
                        return Some(Action { space, detail });
                    }
                }
            }
            _ => {}
        }
        SimpleDetails.produce_with_card_set(obs, space, shared_card_set)
    }
}

impl DetailPolicy for CardChoiceDetails {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
        self.produce_with_card_set(obs, space, None)
    }
}
