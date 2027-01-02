//! Shared structural validation for card points, costs, and `CardEffect` payloads.
//!
//! Single source of truth used by both `CardSet::validate` and
//! `CardRegistryBuilder::validate_structure` (Issue #3410), eliminating the
//! ~950-line duplicate `match CardEffect` block and preventing silent drift.

use super::*;

/// Returns `true` when `points`, `cost`, or any entry in `effects` violates
/// structural card-definition invariants (player-count-independent).
pub(crate) fn has_invalid_card_structure(
    points: i32,
    cost: &[(Good, u32)],
    effects: &[CardEffect],
) -> bool {
    !(-10..=20).contains(&points)
        || cost
            .iter()
            .any(|(_, quantity)| *quantity == 0 || *quantity > 30)
                || effects.iter().any(|effect| {
                    let amount = match effect {
                        CardEffect::LazybonesReserveStables { spaces } => spaces.len() as u32,
                        CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                            if spaces.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            goods.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                        }
                        CardEffect::PlayCostPerFamilyMember { goods } => {
                            if goods.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            1
                        }
                        CardEffect::AdditionalPlayCostInRounds { rounds, goods } => {
                            if rounds.rounds.is_empty()
                                || rounds.rounds.iter().any(|r| !(1..=14).contains(r))
                                || goods.is_empty()
                                || goods.iter().any(|(_, n)| *n == 0 || *n > 30)
                            {
                                return true;
                            }
                            1
                        }
                        CardEffect::OnPlayPlowUpTo { maximum, sites } => {
                            if !(1..=2).contains(maximum) || sites.is_some() {
                                return true;
                            }
                            u32::from(*maximum)
                        }
                        // A113 異端教師: the placed under-crop vegetable
                        // grants no good by itself, so the resource-amount
                        // sanity check has nothing to measure and reports
                        // the neutral unit (same as A095/A115 above).
                        CardEffect::AfterWorkerSpaceAddUnderCrop => 1,
                        // C168 動物捕り: the replacement set must name at
                        // least one species and both food figures must be
                        // positive; the measured amount is the species
                        // count (the gained animals themselves).
                        CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals {
                            animals,
                            replaced_food,
                            food_per_remaining_harvest,
                            ..
                        } => {
                            if *replaced_food == 0 || *food_per_remaining_harvest == 0 {
                                return true;
                            }
                            animals.len() as u32
                        }
                        CardEffect::OnPlayGain { amount, .. }
                        // D097 無心する学生: begging markers taken on play.
                        | CardEffect::OnPlayGainBegging { amount }
                        | CardEffect::AfterWorkerGain { amount, .. }
                        | CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | CardEffect::AfterBakeBreadGainIfAnimal { amount, .. }
                        | CardEffect::OnPlayGainAnimal { amount, .. }
                        | CardEffect::AfterWorkerGainAnimal { amount, .. }
                        | CardEffect::AfterWorkerSpendPlowField { amount, .. }
                        | CardEffect::AfterWorkerSpendAnimalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerGainPerAnimal { per: amount, .. }
                        | CardEffect::AfterWorkerPayToScheduleFood {
                            pay_amount: amount, ..
                        }
                        | CardEffect::AfterWorkerOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::BeforePayOccupationCostOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount }
                        | CardEffect::AfterWorkerOptionalPayGoodGainAnimal { amount, .. }
                        | CardEffect::ReturningHomePlaceOnCard { amount, .. } => *amount,
                        // C154: the bought bonus-point amount (printed 1)
                        // is the sanity unit for this offer.
                        CardEffect::AfterWorkerAccumulationPairBuyPoints {
                            points: amount,
                            ..
                        } => *amount,
                        CardEffect::AfterWorkerOptionalBuySpecificAnimal { food_cost, .. } => {
                            *food_cost
                        }
                        CardEffect::EndGameBonus { .. }
                        | CardEffect::Prerequisite { .. }
                        | CardEffect::PlayCost { .. }
                        | CardEffect::Passive { .. }
                        | CardEffect::PlaceClayOnUnusedFarmyard
                        | CardEffect::FreePlayRoundOneLaborStart
                        | CardEffect::AfterWorkerBonusPoints { .. }
                        | CardEffect::OpenAirFarmer
                        | CardEffect::OnPlayGainByMajorImprovementsThresholds { .. }
                        | CardEffect::HardCluster2Card { .. }
                        | CardEffect::CardActionSpace { .. }
                        | CardEffect::OnPlayBuildFences
                        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
                        | CardEffect::OnPlayRunFieldPhaseOnlyOwner
                        | CardEffect::AfterWorkerScheduleFood { .. }
                        | CardEffect::HarvestBreedingOptionalBuy { .. }
                        | CardEffect::AfterWorkerOptionalBuyBuildingResource { .. }
                        | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
                        | CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. }
                        | CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. }
                        | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                        | CardEffect::OnPlayGainChoice { .. }
                        | CardEffect::OnPlayFirstOccupationImprovementBonus
                        | CardEffect::OnPlayUnstartedStageBonus
                        | CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
                        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
                        | CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
                        | CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
                        | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
                        | CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
                        | CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. }
                        | CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { .. }
                        | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                        | CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { .. }
                        | CardEffect::AfterWorkerSpacePlacePersonOnCardForResources { .. }
                        | CardEffect::ReturningHomeRelocateArchwayWorker
                        | CardEffect::ReturningHomeCurator
                        | CardEffect::ReturningHomeStrawHatRelocateOrFood
                        | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                        | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                        | CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied { .. }
                        | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                        | CardEffect::AfterWorkerPairTakeOther { .. }
                        | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                        | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
                        | CardEffect::OnPlayPayAnimal { .. }
                        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                        | CardEffect::HarvestFieldBonusExchange { .. }
                        | CardEffect::HarvestFinalBonusExchange { .. }
                        | CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. }
                        | CardEffect::AfterWorkerOptionalMultiExchange { .. }
                        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. }
                        | CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            ..
                        }
                        | CardEffect::AnimalHolding { .. }
                        | CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                        | CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. }
                        | CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. }
                        | CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => 1,
                        // E140: the printed value is the per-resource food
                        // multiplier; the total depends on the space use.
                        CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                            amount_per_resource,
                            ..
                        } => *amount_per_resource,
                        // t_128d1f02 action-space trigger chapter: every row of
                        // every tier grants a single unit of a good (or one
                        // animal), so the per-effect ceiling is 1.
                        CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                        | CardEffect::AfterWorkerAccumulationCountGain { .. }
                        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                        // D150 信仰深い配偶者: one recall per round (cap in
                        // `card_uses`), so the sanity ceiling is 1.
                        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
                        | CardEffect::ReturnFirstPersonOnSecondBuildRoom
                        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
                        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                        | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
                        | CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
                        | CardEffect::OnAnyPlayerBuildingResourceConverterPlayed
                        // C163 素材運び: one tier row pays per take action.
                        | CardEffect::AfterAnyTakeAccumulationCountGain { .. } => 1,

                        // D093 羊調査員: an optional payment (1 sheep + 2 food)
                        // that grants no good; the printed cost bounds the
                        // sanity check, like the other cost-carrying arms.
                        CardEffect::AfterWorkerOptionalReturnPlacedPersonHome {
                            sheep_cost,
                            food_cost,
                        } => (*sheep_cost).max(*food_cost),
                        // A092 養父母: an optional 1-food payment that grants no
                        // good; the printed cost bounds the sanity check.
                        CardEffect::AdoptNewbornPayToActSameRound { food_cost } => *food_cost,
                        // C081: the dedicated after-worker scan grants at most
                        // one token per good per action, so the per-kind
                        // threshold list bounds the ceiling.
                        CardEffect::AfterAnyTakeGainFromCardStack { thresholds } => {
                            thresholds.len() as u32
                        }
                        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => tiers
                            .iter()
                            .map(|tier| tier.reward_amount)
                            .max()
                            .unwrap_or(0),
                        // Choice-based single grants: option lists are bounded,
                        // report the printed single unit for the sanity check.
                        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
                            options,
                            bonus_good: _,
                            bonus_amount,
                        } => {
                            if options.is_empty()
                                || options.iter().any(|o| o.amount == 0)
                                || *bonus_amount == 0
                            {
                                0
                            } else {
                                options
                                    .iter()
                                    .map(|o| o.amount)
                                    .max()
                                    .unwrap_or(1)
                                    .saturating_add(*bonus_amount)
                            }
                        }
                        CardEffect::AfterWorkerRoundGatedGain { .. }
                        | CardEffect::AfterWorkerChoiceGain { .. }
                        | CardEffect::AfterWorkerDayLaborerChoice { .. }
                        | CardEffect::AfterWorkerDayLaborerBuildOrRenovate { .. }
                        | CardEffect::AfterClaySpacePlaceClayToPlow
                        | CardEffect::AfterReedBankExchangeReedForVegetable
                        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 1,
                        // End-of-work-phase offers (E026) are actions and
                        // report the neutral unit for the sanity check
                        // (PR #919 chapter convention).
                        CardEffect::WorkPhaseEndOfferSow { .. } => 1,
                        // D096's follow-up improvement offer is a dynamic
                        // action, so report the neutral unit for the sanity
                        // check instead of binding an amount.
                        CardEffect::AfterRoomBuildDiscountedImprovementAction { .. } => 1,
                        #[cfg(test)]
                        CardEffect::PendingProbe { .. } => 1,
                        CardEffect::OnPlayGainPerStored { amount, .. }
                        | CardEffect::OnPlayScheduleNonWoodHouse { amount, .. }
                        | CardEffect::OnPlayGainIfHouse { amount, .. }
                        | CardEffect::StartRoundGain { amount, .. }
                        | CardEffect::StartRoundGainIfFoodAtLeastRound { amount, .. }
                        | CardEffect::AfterOccupationGainPerFoodCost { amount, .. }
                        | CardEffect::AfterOccupationGain { amount, .. }
                        | CardEffect::StartRoundGainIfNoMinorPlayed { amount, .. }
                        | CardEffect::HarvestFieldGainIfNoMinorPlayed { amount, .. }
                        | CardEffect::OnPlayGainPerImprovementPlayed { amount, .. }
                        | CardEffect::HarvestFieldGain { amount, .. }
                        | CardEffect::AfterWorkerGainIfUsed { amount, .. }
                        | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                            amount, ..
                        }
                        | CardEffect::AfterClayConstructionGain { amount, .. }
                        | CardEffect::AfterRoomBuildPerRoomFoodPoints { food: amount, .. }
                        | CardEffect::AfterRoomBuildGain { amount, .. }
                        | CardEffect::StockProtectorFencing { wood: amount }
                        | CardEffect::AfterHarvestBakeGain { amount }
                        | CardEffect::OnPlayGainPerCount { amount, .. }
                        | CardEffect::OnPlayGainIfHarvestsEqualOccupations { amount, .. }
                        | CardEffect::AfterImprovementPlayedGain { amount, .. }
                        | CardEffect::OnPlayGainIfRound { amount, .. }
                        | CardEffect::OnPlayGainIfPlayerCount { amount, .. }
                        | CardEffect::AfterAnyWoodRoomBuildGain { amount, .. }
                        | CardEffect::AfterOtherPlayerRenovationGain { amount, .. }
                        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { amount, .. }
                        | CardEffect::AfterOtherPlayerRenovationToHouseGain { amount, .. }
                        | CardEffect::AfterOtherPlayerRoomBuildGain { amount, .. }
                        | CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { amount, .. }
                        | CardEffect::OnPlayGainEachOtherPlayer { amount, .. } => *amount,
                        CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        CardEffect::AfterWorkerSpacePlowFields { amount, .. } => *amount,
                        // C090/C091/D090: the per-use optional plow reports
                        // its printed plow amount like A018; D112's sow
                        // grant is an extra action and reports the neutral
                        // unit for the sanity check.
                        CardEffect::AfterWorkerSpaceOptionalPlow { amount, .. } => *amount,
                        CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => 1,
                        CardEffect::AfterWorkerSpaceFamilyGrowth { food_amount, .. } => {
                            *food_amount
                        }
                        CardEffect::BeforeWorkerGainIfRevealedInRounds { amount, .. }
                        | CardEffect::BeforeWorkerGainIfAccumulatedWood { food: amount, .. }
                        | CardEffect::AfterWorkerGainIfRevealedInRounds { amount, .. }
                        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { amount, .. }
                        | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { amount, .. } => {
                            *amount
                        }
                        CardEffect::AfterWorkerSpaceBuildStable { wood_cost, .. } => *wood_cost,
                        // B015: the printed free fence segment bounds the
                        // validation check (a single printed segment).
                        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
                            free_fence_segments,
                            ..
                        } => *free_fence_segments,
                        CardEffect::AfterWorkerSpaceBuildRooms {
                            reed_discount_per_room,
                            ..
                        } => *reed_discount_per_room,
                        CardEffect::AfterHarvestGain { amount, .. }
                        | CardEffect::AfterHarvestGainIfAtLeast { amount, .. }
                        | CardEffect::StartRoundGainIfFamilyAndRooms { amount, .. }
                        | CardEffect::StartRoundGainIfLessonsOccupants { amount, .. }
                        | CardEffect::StartRoundGainIfAccumulationGrew { amount, .. }
                        | CardEffect::StartRoundGainIfAccumulationAtLeast { amount, .. }
                        | CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll {
                            amount, ..
                        }
                        | CardEffect::StartRoundGainIfNoHarvestAndAnimals { amount, .. }
                        | CardEffect::OnPlayGainIfRoomCount { amount, .. }
                        | CardEffect::OnPlayGainIfRemainingRounds { amount, .. }
                        | CardEffect::OnPlayGainPerCompletedRoundDiv { amount, .. } => *amount,
                        CardEffect::OnPlayGainByEmptyFields { tiers, .. }
                        | CardEffect::OnPlayGainByAnimalTiers { tiers, .. } => {
                            if tiers.is_empty() || tiers.iter().any(|(_, a)| *a == 0) {
                                0
                            } else {
                                tiers.iter().map(|(_, a)| *a).max().unwrap_or(0)
                            }
                        }
                        // On-play cumulative remaining-round tier table (A136
                        // 監督官): the largest row amount bounds the sanity
                        // check; empty tables and zero-amount rows report 0
                        // so the `amount == 0` bound rejects them.
                        CardEffect::OnPlayGainByRemainingRounds { rows, .. } => {
                            if rows.is_empty() || rows.iter().any(|(_, amount)| *amount == 0) {
                                0
                            } else {
                                rows.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                            }
                        }
                        CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                            counts.len().max(1) as u32
                        }
                        // B025: the bake grant carries no good amount; the
                        // sanity bound reports the neutral unit.
                        CardEffect::AfterOccupationBakeBread
                        | CardEffect::OnPlayBakeBread
                        | CardEffect::BeforeBakeBreadReplaceWithFreeOccupation
                        | CardEffect::HarvestFeedingBakeBread => 1,
                        CardEffect::ConvertAnimalToFoodBoar
                        | CardEffect::ConvertAnimalToFoodCattle
                        | CardEffect::CheckCardBecomesRoom
                        | CardEffect::HarvestFeedingExchange => 1,
                        CardEffect::OnPlayBuildMajorImprovement { .. }
                        | CardEffect::OnPlayBuildFireplace
                        | CardEffect::OnPlaySiteManagerPurchase
                        | CardEffect::OnPlayFurrows
                        | CardEffect::OnPlayCarriageTrip
                        | CardEffect::OnPlayRenovate { .. } => 1,
                        // Issue #573: immediate on-play actions/exchanges/
                        // purchases/constructions are actions, not direct
                        // supply grants; the neutral unit applies (same
                        // convention as the other OnPlay action variants).
                        CardEffect::OnPlayImmediateAction { .. } => 1,
                        CardEffect::OnPlayGainEachWithAtLeast { amount, .. } => *amount,
                        // A006 納屋: every matching pair grants one unit, so
                        // the per-effect ceiling is 1 (same convention as the
                        // tier-row variants below).
                        CardEffect::OnPlayGainPerMatchingImprovement { .. } => 1,
                        CardEffect::AfterWorkerGainIfOwnsAnimal { amount, .. } => *amount,
                        CardEffect::AfterWorkerGainIfFencesAtLeastRound { amount, .. } => *amount,
                        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                            amount, ..
                        } => *amount,
                        CardEffect::AfterRenovationGain { amount, .. } => *amount,
                        // B168: the printed per-stabled-pasture animal gain
                        // bounds the sanity check like the other per-unit
                        // grants.
                        CardEffect::AfterRenovationGainPerStabledPasture {
                            animals_per_pasture,
                        } => *animals_per_pasture,
                        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                            food, ..
                        } => *food,
                        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                            amount,
                            ..
                        } => *amount,
                        // B054/B117/B160: fixed printed amounts (1) on the
                        // chapter-1 remaining-effect variants.
                        CardEffect::AfterSowGainPerStable { amount, .. }
                        | CardEffect::AfterSowGainPerVegetableField { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood { amount, .. }
                        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { amount, .. }
                        | CardEffect::ReturningHomeGainIf { amount, .. } => *amount,
                        // E143: the printed per-good amounts (1 stone,
                        // 1 food) bound the sanity check.
                        CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied { gains, .. } => {
                            gains.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
                        // A035 水泳教室: the printed per-newborn points bound
                        // the gain; negative printed values are rejected by
                        // the same `== 0` bound below.
                        CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                            points_per_newborn,
                            ..
                        } => u32::try_from(*points_per_newborn).unwrap_or(0),
                        // A029 ビールベンチ: the printed payment, bonus point
                        // and per-player grant are each 1; the payment bounds
                        // the bounded quantity (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalPayment { cost, .. }
                        | CardEffect::ReturningHomePaidFarmlandUse { cost } => {
                            cost.values().copied().max().unwrap_or(1)
                        }
                        // E023 Apiary: exactly one planting per offer.
                        CardEffect::ReturningHomeApiarySowOneField => 1,
                        // D010 コウノトリの巣: the printed food payment bounds
                        // the sanity check (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost } => {
                            *food_cost
                        }
                        // D107 釣鐘鋳造師: the larger printed payout (3 food
                        // vs 1 bonus point) bounds the sanity check (twin of
                        // the registry builder's amount arm).
                        CardEffect::ReturningHomeDiscardAllClayChoice {
                            food_amount,
                            bonus_points,
                        } => (*food_amount).max(u32::try_from(*bonus_points).unwrap_or(0)),
                        // D102 厩の見本作り: the printed bundle is one unit of
                        // each of wood/grain/food; the larger printed gain
                        // bounds the sanity check (the D107 twin arm).
                        CardEffect::ReturningHomeReturnStableForMinorAction {
                            wood,
                            grain,
                            food,
                        } => (*wood).max(*grain).max(*food),
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        // D079: the printed unit is one good per counted
                        // field/vegetable, so the dynamic total is
                        // state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::RoundEndGainFromVegetables { .. } => 1,
                        // E071/E079: fixed printed amounts (1) on the
                        // after-sow variants (E071 places crop tokens, not
                        // supply goods, but reports the same fixed amount).
                        CardEffect::AfterSowGainIfSownAtLeast { amount, .. }
                        | CardEffect::AfterSowExtraCropOnPastureAdjacent { amount } => *amount,
                        // A079: the bundle total bounds the sanity check;
                        // C073: the larger of the two round-switch amounts.
                        CardEffect::AfterSowGainIfVegetableSown { gains } => {
                            gains.iter().map(|(_, amount)| *amount).sum()
                        }
                        CardEffect::AfterSowGainWithRoundAlternative {
                            primary_amount,
                            alternate_amount,
                            ..
                        } => (*primary_amount).max(*alternate_amount),
                        // B016 builds a stable instead of granting goods; the
                        // resource-amount sanity check has nothing to measure,
                        // so it reports the neutral unit like the other
                        // non-resource effects.
                        CardEffect::AfterRenovationOptionalExchange { receive_amount, .. } => *receive_amount,
                        CardEffect::AfterRenovationBuildStable { .. } => 1,
                        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, .. } => *amount,
                        CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount } => *amount,
                        CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { amount, .. } => *amount,
                        CardEffect::BeforeBakeGainPerAccumulationWorker { amount, .. } => *amount,
                        CardEffect::BeforeBakeOptionalExchange { gain_amount, .. } => *gain_amount,
                        CardEffect::AfterHarvestChooseGainIfAtLeast {
                            amount,
                            upgrade_amount,
                            ..
                        } => (*amount).max(*upgrade_amount),
                        CardEffect::HarvestFieldOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }

                        CardEffect::AfterAnyWorkerGain { amount, .. }
                        | CardEffect::AfterAnyWorkerBonusPoints { amount, .. }
                        | CardEffect::AfterAnyWorkerPigMarketGain { amount, .. }
                        | CardEffect::AfterAnyWorkerOthersGain { amount, .. }
                        | CardEffect::AfterOwnFamilyGrowthGain { amount, .. }
                        | CardEffect::AfterOtherPlayerFifthPersonGain { amount, .. }
                        | CardEffect::AfterOtherPlayerWorkerGain { amount, .. }
                        | CardEffect::AfterAnyWorkerWoodlandPairGain { amount, .. }
                        | CardEffect::AfterAnyWorkerQuarryGain { amount, .. }
                        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { amount, .. }
                        | CardEffect::HarvestStartGainIfFields { amount, .. }
                        | CardEffect::HarvestStartGain { amount, .. }
                        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => 1,
                        CardEffect::HarvestStartGainAnimalByFencedStables => 1,
                        CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                            base_amount: amount,
                            ..
                        }
                        | CardEffect::OnPlayDiscardGrainFieldForWood {
                            wood_per_grain: amount,
                        }
                        | CardEffect::OnPlayAddStoneToEmptyFields { amount, .. } => *amount,
                        CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
                            u32::from(*free_fences)
                        }
                        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                            count,
                        } => u32::from(*count),
                        CardEffect::OnPlayAddGoodToSingleRemainingFields
                        | CardEffect::OnPlayPlowZigzagField
                        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
                        | CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn => 1,
                        // PostPlayPassLeft is a zone move, not a gain: no
                        // amount to bound.
                        CardEffect::PostPlayPassLeft
                        | CardEffect::OnPlayPayAlternativeCost { .. }
                        | CardEffect::OnPlaySowCrop { .. } => 1,
                        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                        | CardEffect::OnPlayGainWoodPerAccumulationSpace => 6,
                        CardEffect::OnPlayExchangeAnimal { receive_amount, .. } => *receive_amount,
                        CardEffect::OnPlayBuyAnimalWithFood { .. } => 1,
                        CardEffect::OnPlayExchangeUpTo { max_amount, .. } => *max_amount,
                        CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                            u32::from(*max_exchanges)
                        }
                        CardEffect::OnPlayChoiceGain { options } => {
                            options.iter().map(|o| o.amount).max().unwrap_or(1)
                        }
                        CardEffect::OnPlayChoiceAndBonusGain {
                            options,
                            bonus_good: _,
                            bonus_amount,
                        } => {
                            if options.is_empty()
                                || options.iter().any(|o| o.amount == 0)
                                || *bonus_amount == 0
                            {
                                0
                            } else {
                                options
                                    .iter()
                                    .map(|o| o.amount)
                                    .max()
                                    .unwrap_or(1)
                                    .saturating_add(*bonus_amount)
                            }
                        }
                        CardEffect::OnPlayEachPlayerChooseGain {
                            good_options,
                            animal_option,
                            owner_extra_amount,
                            ..
                        } => good_options
                            .iter()
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1)
                            .max(animal_option.map_or(1, |(_, amount)| amount))
                            .max(*owner_extra_amount),
                        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { amount, .. } => {
                            *amount
                        }
                        // C142: the owner's all-or-nothing bundle total bounds
                        // the gain amount to validate.
                        CardEffect::AfterWorkerOptionalBundleGain { owner_goods, .. } => {
                            owner_goods.iter().map(|(_, amount)| *amount).sum::<u32>()
                        }
                        // E136 reports its highest wood tier (the fence half
                        // reports the neutral unit like other non-resource
                        // effects).
                        CardEffect::OnPlayUnstartedRoundsWoodAndFence { thresholds, .. } => {
                            thresholds.iter().map(|(_, amt)| *amt).max().unwrap_or(0)
                        }
                        CardEffect::AllPlayerEndGameBonus { rule } => {
                            all_player_end_game_bonus_points(*rule).max(0) as u32
                        }
                        CardEffect::OnPlayBuildPasture { .. } => 1,
                        // The fee REPLACES the drawn occupation's own play
                        // cost (A003 ペーパーナイフ prints 「職業コストを払わず
                        // に出せる」 = fee 0), so it is not a grant amount:
                        // the bounded quantity is the one drawn occupation.
                        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            (*food_cost).max(1)
                        }
                        CardEffect::OnPlayGainByHandOccupationCount { .. } => 1,
                        CardEffect::OnPlayExchangeGain {
                            give_amount,
                            receive_amount,
                            ..
                        } => (*give_amount).max(*receive_amount),
                        CardEffect::OnPlayExchange { receive, .. } => {
                            // Each receive resource represents 1 unit; validate count
                            receive.len().max(1) as u32
                        }
                        CardEffect::OnPlayGainOrExchangeAnimal {
                            gain_amount,
                            pay_amount,
                            ..
                        } => (*gain_amount).max(*pay_amount),
                        // A140: the amount is read from the public
                        // accumulations at resolution time, not fixed here.
                        // A137: one item moves from the paired space, so the
                        // per-effect ceiling is the single unit.
                        // A082: one building resource per qualifying use.
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
                        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
                        | CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | CardEffect::ReturningHomeCopyEffect { .. }
                        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                        // D097 無心する学生: one free occupation play per
                        // harvest — the returning-home resolver validates the
                        // hand choice, so the per-effect ceiling is the unit.
                        | CardEffect::HarvestStartFreeOccupation
                        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
                        // C097 種子研究者: the seed-pair offer is one
                        // occupation play per round; the returning-home
                        // resolver validates the hand choice.
                        | CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. }
                        | CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. }
                        | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                        | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                        | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                        | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => 1,
                        CardEffect::AfterSowGain { amount, .. }
                        | CardEffect::AfterSowGainPerDistinctCrop { amount }
                        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount } => {
                            *amount
                        }
                        // Round-space placement (A019/A044/A047/B020/B045/D043):
                        // the payoff is per payload, so the largest payload
                        // amount bounds the sanity check; a field-tile
                        // placement pays no good and reports the neutral
                        // unit. The collection variant grants nothing new.
                        CardEffect::OnPlayPlaceAlternatingPayloads { first, second, .. } => {
                            let amount = |payload: &RoundSpacePayload| match payload {
                                RoundSpacePayload::Good { amount, .. }
                                | RoundSpacePayload::Animal { amount, .. } => *amount,
                                _ => 1,
                            };
                            amount(first).max(amount(second))
                        }
                        CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
                            payloads, ..
                        }
                        | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { payloads, .. } => {
                            payloads
                                .iter()
                                .map(|payload| match payload {
                                    RoundSpacePayload::Good { amount, .. }
                                    | RoundSpacePayload::Animal { amount, .. } => *amount,
                                    RoundSpacePayload::FieldTile
                                    | RoundSpacePayload::Stable
                                    | RoundSpacePayload::Room
                                    | RoundSpacePayload::Marker => 1,
                                })
                                .max()
                                .unwrap_or(1)
                        }
                        // E139: the placed food amount is the chosen round
                        // offset, at most 13 (round 1 -> round 14).
                        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => 13,
                        CardEffect::StartRoundCollectOwnRoundSpace => 1,
                        // B076: the cancellation grants no good; the neutral
                        // unit applies like its round-start collection sibling.
                        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => 1,
                        // B065: the materialized placement pays 1 grain per round.
                        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => 1,
                        CardEffect::AfterRenovationInRounds { goods, points, .. }
                        | CardEffect::OnPlayGainInRounds { goods, points, .. }
                        | CardEffect::StartRoundGainInRounds { goods, points, .. }
                        | CardEffect::AfterWorkerGainInRounds { goods, points, .. } => goods
                            .iter()
                            .map(|(_, a)| *a)
                            .max()
                            .unwrap_or(0)
                            .max(*points),
                        // A120 レンガ大工 / D111 内装業者: the scheduled payload pays per round,
                        // so the per-round payload amount bounds the check.
                        CardEffect::AfterRenovationPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
                            amount, ..
                        } => *amount,
                        // Special breed: the grain cost is a payment, not a
                        // grant; bound it like any other amount (0 is valid
                        // for D167 純血種の育成者, so map to a neutral 1).
                        CardEffect::SpecialBreed { grain, .. } => (*grain).clamp(1, 30),
                        CardEffect::NonHarvestRoundEndChooseExchange { options } => options
                            .iter()
                            .map(|(_, _, _, receive)| *receive)
                            .max()
                            .unwrap_or(1)
                            .clamp(1, 30),
                        CardEffect::NonHarvestRoundEndBakeBread
                        | CardEffect::NonHarvestRoundEndFoodDebt
                        // A070: the move lifts a printed single vegetable.
                        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => 1,
                        // A058 アスパラガスナイフ: the printed exchange grants
                        // 3 food (the 1 bonus point is not a supply resource);
                        // the taken vegetable leaves a field, not the supply.
                        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => 3,
                        // A041 キッチンスライサー: two goods are granted per
                        // upgrade; the larger printed amount bounds the check.
                        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        CardEffect::OnPlayPlowField { .. } => 1,
                        // B132: no good-amount to validate (points only)
                        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | CardEffect::AfterWorkerSpaceOptionalImprovementAction { .. }
                        | CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { .. }
                        | CardEffect::AfterWorkerSpaceBakeBread { .. }
                        | CardEffect::AfterLastAccumulationSpaceBakeBread
                        | CardEffect::GrantActionAfterSpace { .. }
                        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
                        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. }
                        // B128 配管工: the granted renovation is an extra
                        // action and reports the neutral unit for the sanity
                        // check (it grants no good by itself).
                        | CardEffect::AfterWorkerSpaceGrantRenovation { .. } => 1,
                        // B026 耕地の垣根: the granted Build Fences action
                        // grants no good by itself (the fences' wood is paid
                        // by the canonical builder), so the neutral unit
                        // applies.
                        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
                        // B027 工具箱: the post-turn workshop build grants
                        // no good by itself (the workshop's normal cost is
                        // paid by the canonical purchase), so the neutral
                        // unit applies.
                        | CardEffect::AfterTurnBuildWorkshopGrant => 1,
                        // D027 再教育: the post-renovation-turn swap grants no
                        // good by itself (it exchanges an owned major
                        // improvement against the market copy), so the
                        // neutral unit applies.
                        | CardEffect::AfterTurnRetrainingSwapOffer => 1,
                        // A048 削り馬: exchanges 1 wood for 3 food after a
                        // wood deposit meeting the threshold.
                        | CardEffect::AfterTurnWoodPaidRefund { .. } => 1,
                        | CardEffect::AfterWoodDepositThresholdExchange => 3,
                        // B028 林学教育 returns 2 wood; C028 教師机 (same
                        // variant, same decision shape) pays 1 food. The
                        // larger printed amount bounds the sanity check.
                        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => 2,
                        CardEffect::AfterWorkerGainPerNewAnimal { amount, .. }
                        | CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                            amount, ..
                        } => *amount,
                        // A095 釣り師: the granted action grants no good by
                        // itself, so the resource-amount sanity check has
                        // nothing to measure and reports the neutral unit.
                        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                            ..
                        }
                        // A115 森林官: the granted sow grants no good either;
                        // the same neutral unit applies.
                        | CardEffect::AfterWorkerSpaceSowOneField { .. }
                        // A131 工芸指南: the granted free occupation plays
                        // move no resource either; the same neutral unit
                        // applies.
                        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => 1,
                        // A072 石灰肥料: the printed unit is one crop per
                        // planted field per Quarry use, so the dynamic total
                        // is state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => 1,
                        CardEffect::HarvestFeedingGain { amount, .. }
                        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestFeedingGainIfHouse { clay_amount, stone_amount, .. } => (*clay_amount).max(*stone_amount),
                        CardEffect::HarvestFeedingEndGainIfNoFood { gains } => {
                            if gains.is_empty() || gains.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            gains.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
                        CardEffect::HarvestFeedingOptionalExchange { options, .. } => options
                            .iter()
                            .map(|option| {
                                option.receive_food
                                    + option.receive_points.max(0) as u32
                                    + if option.receive_animal { 1 } else { 0 }
                            })
                            .max()
                            .unwrap_or(1),
                        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                            amount,
                            ..
                        } => *amount,
                        // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                        // C103/E102) and the work-phase-start card (A076): fixed printed
                        // amounts, so the sanity check reports them directly.
                        CardEffect::StartRoundGainIfStoneStock {
                            amount,
                            round14_amount,
                            ..
                        } => (*amount).max(*round14_amount),
                        CardEffect::StartRoundGainIfStoneSpaceRevealed { amount, .. } => *amount,
                        // C159 漁師の友人: the granted amount is the dynamic
                        // positive difference of two accumulation counts; the
                        // neutral unit bounds the sanity check like other
                        // computed round-start gains.
                        CardEffect::StartRoundGainAccumulationDifference { .. } => 1,
                        // C021 石の心臓: family growth grants no supply good, so
                        // the resource-amount sanity check uses the neutral unit.
                        CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed => 1,
                        // E097: the follow-up plays pay through the canonical
                        // play helpers; this variant itself grants no good.
                        CardEffect::OnPlayBeneficiaryPlay => 1,
                        // E168: one animal per unoccupied room (at most 5
                        // rooms minus family), bounded by the neutral
                        // sanity unit like other count-scaled grants.
                        CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse { .. } => 5,
                        CardEffect::StartRoundGainIfReedBedReceivedReed { amount, .. } => *amount,
                        CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => *wood_cost,
                        // E088: the largest printed wood payment.
                        CardEffect::StartRoundBuildFencesIfStoneHouse { options } => options
                            .iter()
                            .map(|(wood_cost, _)| *wood_cost)
                            .max()
                            .unwrap_or(1),
                        CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
                            offers.iter().map(|o| o.gain_amount).max().unwrap_or(1)
                        }
                        CardEffect::StartRoundChooseExchange { options } => options
                            .iter()
                            .flat_map(|o| o.receive.iter())
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1),
                        // E126 収税官: the largest printed choice gain.
                        CardEffect::StartRoundChooseGainIfStoneHouse { options } => options
                            .iter()
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1),
                        CardEffect::StartRoundBuyGoodForFamilyFood { .. } => 1,
                        CardEffect::WorkPhaseStartOptionalExchange { give_amount, .. } => {
                            *give_amount
                        }
                        CardEffect::BeforeBakeBreadOptionalExchange { receive_amount, .. }
                        | CardEffect::AfterBakeBreadOptionalExchange { receive_amount, .. } => {
                            *receive_amount
                        }
                        CardEffect::WorkPhaseStartGain { amount, .. } => *amount,
                        CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => *points,
                        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                            take_amount,
                            ..
                        } => *take_amount,
                        // E099: bonus points are not a supply resource; the
                        // printed 1 point still bounds the value used here.
                        CardEffect::AfterHarvestGainPointsIfHouse { points, .. } => *points,
                        CardEffect::OnPlayPlaceOnCard { amount, .. }
                        | CardEffect::AfterWorkerPlaceOnCard { amount, .. }
                        | CardEffect::AfterWorkerGainFromCard { amount, .. }
                        | CardEffect::AfterRenovationRestockCard {
                            refill_to: amount, ..
                        }
                        | CardEffect::StartRoundGainFromCard { amount, .. }
                        | CardEffect::AfterHarvestPlaceOnCard { amount, .. }
                        | CardEffect::OnPlayPlaceFieldTilesOnCard { amount }
                        | CardEffect::AfterWorkerPlowExtraFromCard { max: amount, .. }
                        | CardEffect::OnPlayPlaceFencesOnCard { amount }
                        | CardEffect::BuildFenceFreeFromCard { max: amount, .. }
                        | CardEffect::StartRoundCardChoice {
                            food_move_amount: amount,
                            ..
                        }
                        | CardEffect::AfterCardPlayGainFromCard { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnCard { amount, .. }
                        | CardEffect::AfterAnyWorkerPlaceOnCard { amount, .. }
                        | CardEffect::MajorImprovementFreeFromCard {
                            food_amount: amount,
                        }
                        | CardEffect::AfterRoomBuildPlaceOnCard { amount, .. }
                        | CardEffect::BeforeCookingImprovementMoveFromCard { max: amount }
                        | CardEffect::AfterAnyImprovementPlaceOnCard { amount, .. }
                        | CardEffect::PlowField { amount, .. }
                        | CardEffect::AfterImprovementGain { amount, .. }
                        | CardEffect::AfterImprovementGainIfPrintedCost { amount, .. }
                        | CardEffect::AfterFenceBuildStable { amount, .. } => *amount,
                        CardEffect::AfterImprovementChooseGain { options } => {
                            options.iter().map(|(_, a)| *a).max().unwrap_or(0)
                        }
                        // E163 女パトロン: the largest printed option bounds
                        // the same sanity check as the improvement sibling.
                        CardEffect::AfterOccupationChooseGain { options } => {
                            options.iter().map(|(_, a)| *a).max().unwrap_or(0)
                        }
                        CardEffect::AfterFencePlaceSheepOnLargePasture { amount, .. }
                        | CardEffect::AfterFenceNewPastureGain { amount, .. }
                        | CardEffect::AfterStableBuiltGainFood { amount, .. }
                        | CardEffect::AfterTurnMultipleStablesGainAnimal { amount, .. }
                        | CardEffect::AfterTurnUnusedFarmSpaceGain { amount, .. } => *amount,
                        CardEffect::AfterFenceBuildExchange {
                            food_amount,
                            points,
                            ..
                        } => (*food_amount).saturating_add((*points).max(0) as u32),
                        CardEffect::AfterStableOrdinalGain { .. } => 1,
                        CardEffect::HarvestFieldOptionalAddCrop { rule } => {
                            u32::from(rule.amount_per_field) * u32::from(rule.max_fields)
                        }
                        CardEffect::OtherPlayerReactionCard { .. } => 1,
                        CardEffect::SkipNextHarvest
                        | CardEffect::NextHarvestFamilyGrowthWithRoom
                        | CardEffect::ReplantLastCropAfterHarvest
                        | CardEffect::StableFertilizerExtraHarvest => 1,
                        CardEffect::SowYieldDelta { delta } => delta.unsigned_abs(),
                        CardEffect::OtherPlayerInterruptCard { .. } => 1,
                        CardEffect::OnPlayGainPerRemainingRound {
                            amount,
                            bonus_points,
                            ..
                        } => (*amount).max(*bonus_points),
                        CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                            if rewards.is_empty()
                                || rewards.iter().any(|reward| match reward {
                                    OccupationOrderReward::Gain { amount, .. }
                                    | OccupationOrderReward::PlowField { amount } => {
                                        *amount == 0 || *amount > 30
                                    }
                                })
                            {
                                0
                            } else {
                                1
                            }
                        }
                        CardEffect::OnPlayReturnStablesForGood {
                            amount_per_stable, ..
                        } => *amount_per_stable,
                        CardEffect::OnPlayGainBySpace {
                            on_space_amount,
                            other_amount,
                            ..
                        } => (*on_space_amount).max(*other_amount),
                        CardEffect::BeforeWorkerSpaceBuildFences { .. } => 1,
                        CardEffect::StartRoundMoveAllFromCardInRounds { rounds, goods } => {
                            if rounds.validate().is_err() || goods.is_empty() {
                                return true;
                            }
                            1
                        }
                        CardEffect::CardEmptyTrigger { .. }
                        | CardEffect::CardThresholdTrigger { .. }
                        | CardEffect::EndGameScoreFromCard { .. }
                        | CardEffect::OnPlayOccupationGainAllFromCard { .. }
                        | CardEffect::FeedingPhaseGainFromCard { .. }
                        | CardEffect::FeedingPhaseGainPerCardCounter { .. }
                        | CardEffect::GrowFamilyNoRoom
                        | CardEffect::MoveAllCardCounterToSupply { .. }
                        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                        | CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. }
                        | CardEffect::HarvestStartBasketCarrierPurchase { .. }
                        | CardEffect::EndScoringGainVegetablesByCardSets => 1,
                        CardEffect::Anytime(spec) => return !spec.action.valid_exchange(),
                        // C113 冬場の管理人: the purchased amount bounds the
                        // gain; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }
                        // B082 資産価値: each purchase option grants exactly one
                        // building resource; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalPurchase => 1,
                        // CardStackLoad places tokens on the card instead of
                        // granting them; the token count bounds the sanity
                        // check the same way a grant amount would.
                        // E146 転売人: gains the triggering improvement's
                        // printed cost, unknown at definition time; report
                        // the neutral unit like other non-resource effects
                        // (0 would fail the sanity range below).
                        CardEffect::AfterImprovementGainPrintedCost => 1,
                        // C060 陶工の小窯: the before-bake build is priced at
                        // its printed major-improvement cost by the engine.
                        CardEffect::BeforeBakeBuildMajorImprovement { .. } => 1,
                        // E054 密輸品: the food gain is fixed; the paid
                        // building resource is chosen from the triggering
                        // improvement's printed cost at trigger time.
                        CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood {
                            food,
                        } => *food,
                        // check the same way a grant amount would. The
                        // multiset sibling (C081) behaves identically.
                        CardEffect::CardStackLoad { tokens }
                        | CardEffect::CardStackLoadMultiset { tokens } => {
                            tokens.len().max(1) as u32
                        }
                        CardEffect::SpendResource { options, .. } => options
                            .iter()
                            .map(|opt| {
                                let g = opt
                                    .gain_goods
                                    .iter()
                                    .map(|(_, amt)| amt.max_static_hint())
                                    .max()
                                    .unwrap_or(0);
                                let a = opt.gain_animal.map(|(_, n)| n).unwrap_or(0);
                                let p = u32::try_from(opt.gain_points.max(0)).unwrap_or(0);
                                g.max(a).max(p).max(1)
                            })
                            .max()
                            .unwrap_or(1),
                        // C146 工房の助手: placement banks pairs from the
                        // general supply and the claim moves one pair into
                        // the owner's supply; neither grants beyond the
                        // stored resources, so report the neutral unit.
                        CardEffect::OnPlayPlaceResourcePairsOnImprovements
                        | CardEffect::AfterOtherPlayerRenovationClaimPlacedPair => 1,
                    };
                    amount == 0 || amount > 30
                })
                || effects.iter().any(|effect| {
                    matches!(effect, CardEffect::OnPlayGainPerStored { divisor: 0, .. })
                        || match effect {
                            CardEffect::Prerequisite {
                                rule: CardRequirement::RoundIn(filter),
                            }
                            | CardEffect::AfterRenovationInRounds { rounds: filter, .. }
                            | CardEffect::OnPlayGainInRounds { rounds: filter, .. }
                            | CardEffect::StartRoundGainInRounds { rounds: filter, .. }
                            | CardEffect::AfterWorkerGainInRounds { rounds: filter, .. }
                            | CardEffect::RoundEndGainFromVegetables { rounds: filter } => {
                                filter.validate().is_err()
                            }
                            _ => false,
                        }
                        || matches!(
                            effect,
                            CardEffect::AfterWorkerOptionalExchange {
                                receive_amount: 0,
                                ..
                            }
                                | CardEffect::BeforePayOccupationCostOptionalExchange {
                                    receive_amount: 0,
                                    ..
                                }
                        )
                        || matches!(
                            effect,
                            CardEffect::HarvestFieldGain {
                                rule: HarvestFieldRule::Animals { sheep_per: 0, .. }
                                    | HarvestFieldRule::Animals { cattle_per: 0, .. },
                                ..
                            }
                        )
                })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{build_default_registry, CardRegistryBuilder};

    #[test]
    fn default_registry_cards_all_pass_shared_structure_validation() {
        let registry = build_default_registry().expect("default registry freezes");
        assert!(!registry.cards.is_empty());
        for card in &registry.cards {
            assert!(
                !has_invalid_card_structure(card.points, &card.cost, &card.effects),
                "live registered card {} failed shared validation",
                card.external_id
            );
        }
    }

    #[test]
    fn card_set_and_registry_builder_reject_identical_invalid_structures() {
        let bad_cases = [
            // Out-of-range points
            CardDefinition {
                id: "A001".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 25,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            },
            // Zero receive_amount in AfterWorkerOptionalExchange (previously drifted in builder.rs)
            CardDefinition {
                id: "A002".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerOptionalExchange {
                    space: Space::Forest,
                    give: Good::Wood,
                    give_amount: 1,
                    receive: Good::Food,
                    receive_amount: 0,
                }],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            },
            // Zero divisor in OnPlayGainPerStored
            CardDefinition {
                id: "A003".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainPerStored {
                    stored: Good::Wood,
                    divisor: 0,
                    good: Good::Food,
                    amount: 1,
                }],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            },
            // Out-of-bounds OnPlayGainAnimal amount (previously masked as 1 in builder.rs)
            CardDefinition {
                id: "A004".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainAnimal {
                    animal: Animal::Sheep,
                    amount: 0,
                }],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            },
        ];

        for bad in bad_cases {
            assert!(has_invalid_card_structure(
                bad.points,
                &bad.cost,
                &bad.effects
            ));
            let set = CardSet {
                definitions: vec![bad.clone()],
            };
            assert!(
                set.validate(2).is_err(),
                "CardSet::validate must reject {}",
                bad.id
            );
            let builder = CardRegistryBuilder::new()
                .add_card(
                    bad.id.clone(),
                    bad.kind,
                    bad.cost.clone(),
                    bad.points,
                    bad.effects.clone(),
                    bad.use_limit,
                    bad.post_play,
                    crate::card_pool::CardReview::unverified(&bad.id),
                )
                .expect("add_card accepts canonical external_id before freeze");
            let err = builder
                .freeze()
                .expect_err("CardRegistryBuilder::freeze must reject invalid structure");
            assert!(
                matches!(
                    err,
                    crate::registry::RegistryBuildError::InvalidDefinition(_)
                ),
                "expected InvalidDefinition for {}, got {err:?}",
                bad.id
            );
        }
    }
}
