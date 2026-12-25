//! Shared effect execution. Callers own eligibility, budgets and pause/resume state.
use super::*;

mod after_worker;
mod build_and_card_hooks;
mod harvest_and_sow;
mod misc_effects;
mod on_play;
mod start_round;

use after_worker::resolve_after_worker;
use build_and_card_hooks::resolve_build_and_card_hooks;
use harvest_and_sow::resolve_harvest_and_sow;
use misc_effects::resolve_misc_effects;
use on_play::resolve_on_play;
use start_round::resolve_start_round;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResolutionRoute {
    PhaseScan,
    ChosenOrder,
}

/// D066/C061 optional bake-bread exchange: when the owner cannot pay
/// `give_amount` of `give`, the exchange is simply unavailable (no pause,
/// no partial payment); otherwise pause with a typed decision carrying
/// every parameter so resuming never trusts mutable card/context data.
#[allow(clippy::too_many_arguments)] // mirrors the branch handler signature
pub(super) fn handle_bake_bread_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    bonus_points: i32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*give) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "bake_bread_optional_exchange",
        "site": trigger.site,
    });
    let kind = match trigger.site {
        EventKind::BeforeBakeBread => PendingKind::BeforeBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        EventKind::AfterBakeBread => PendingKind::AfterBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        _ => return Ok(EffectResult::Resolved),
    };
    Ok(EffectResult::Pending(Box::new(PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        context,
    ))))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_effect(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // These legacy effect bodies can only add grain, never pay it, move it
    // onto a field, or recursively resolve another card. Observe this single
    // grant's destination, not the net change across an action or a trade.
    let legacy_grant = matches!(
        effect,
        CardEffect::OnPlayGainPerCount { .. }
            | CardEffect::OnPlayGainIfRoomCount { .. }
            | CardEffect::OnPlayGainEachWithAtLeast { .. }
            | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
            | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
            | CardEffect::HarvestFieldGain { .. }
            | CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. }
            | CardEffect::AfterSowGain { .. }
            | CardEffect::AfterSowGainWithRoundAlternative { .. }
            | CardEffect::AfterWorkerGainIfOwnsAnimal { .. }
            | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
            | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
            | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
            | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
            | CardEffect::AfterHarvestChooseGainIfAtLeast { .. }
            | CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. }
    );
    let prior_grain = ctx.player.supply.grain;
    let prior_card_food = ctx
        .card_accumulations
        .get(&ctx.player.id)
        .and_then(|cards| cards.get("B021"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied();
    // Dispatch exhaustively by effect category (no wildcard arm so new
    // `CardEffect` variants are caught at compile time).
    let result = match effect {
        // E148: the engine's dedicated post-work scans own both halves
        // (on-play reservation pause and other-player trigger pause).
        CardEffect::LazybonesReserveStables { .. } => Ok(EffectResult::Resolved),
        #[cfg(test)]
        CardEffect::PendingProbe { options } => Ok(handle_pending_probe(
            ctx,
            player,
            card_id,
            options.clone(),
            trigger_data,
        )?),
        CardEffect::OnPlayPlowUpTo { .. }
        | CardEffect::OnPlayGain { .. }
        | CardEffect::OnPlayGainBegging { .. }
        | CardEffect::OnPlayBuildMajorImprovement { .. }
        | CardEffect::OnPlayGainChoice { .. }
        | CardEffect::OnPlayGainPerStored { .. }
        | CardEffect::OnPlayGainIfHouse { .. }
        | CardEffect::OnPlayGainIfRoomCount { .. }
        | CardEffect::OnPlayGainByEmptyFields { .. }
        | CardEffect::OnPlayGainByAnimalTiers { .. }
        | CardEffect::OnPlayExchange { .. }
        | CardEffect::OnPlayGainIfRemainingRounds { .. }
        | CardEffect::OnPlayGainByRemainingRounds { .. }
        | CardEffect::OnPlayFirstOccupationImprovementBonus
        | CardEffect::OnPlayUnstartedStageBonus
        | CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
        | CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
        | CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
        | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
        | CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
        | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
        | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
        | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
        | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
        | CardEffect::AfterWorkerPairTakeOther { .. }
        | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
        | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
        | CardEffect::OnPlayPayAnimal { .. }
        | CardEffect::OnPlayGainPerImprovementPlayed { .. }
        | CardEffect::OnPlayGainPerCount { .. }
        | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
        | CardEffect::OnPlayPlowField { .. }
        | CardEffect::OnPlayGainAnimal { .. }
        | CardEffect::OnPlayGainIfRound { .. }
        | CardEffect::OnPlayGainIfPlayerCount { .. }
        | CardEffect::OnPlayGainAmountEqualRound { .. }
        | CardEffect::OnPlayGainEachOtherPlayer { .. }
        | CardEffect::OnPlayBuildStable { .. }
        | CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip
        | CardEffect::OnPlayRenovate { .. }
        | CardEffect::OnPlayBuildPasture { .. }
        | CardEffect::OnPlayBuildFences
        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
        | CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }
        | CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
        | CardEffect::OnPlayGainByHandOccupationCount { .. }
        | CardEffect::OnPlayExchangeGain { .. }
        | CardEffect::OnPlayGainOrExchangeAnimal { .. }
        | CardEffect::OnPlayGainEachWithAtLeast { .. }
        | CardEffect::OnPlayGainPerMatchingImprovement { .. }
        | CardEffect::OnPlayGainInRounds { .. }
        | CardEffect::OnPlayScheduleNonWoodHouse { .. }
        | CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound
        | CardEffect::OnPlayImmediateAction { .. }
        | CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. }
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
        | CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayEachPlayerChooseGain { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayPlaceOnCard { .. }
        | CardEffect::OnPlayOccupationGainAllFromCard { .. }
        | CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
        | CardEffect::OnPlayPlaceFencesOnCard { .. }
        | CardEffect::OnPlayGainPerRemainingRound { .. }
        | CardEffect::OnPlayGainByMajorImprovementsThresholds { .. }
        | CardEffect::OnPlayGainBySpace { .. }
        | CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. }
        | CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => resolve_on_play(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::AfterWorkerSpaceAddUnderCrop
        | CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
        | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
        | CardEffect::AfterWorkerRoundGatedGain { .. }
        | CardEffect::AfterWorkerChoiceGain { .. }
        | CardEffect::AfterWorkerGain { .. }
        | CardEffect::AfterWorkerGainBundle { .. }
        | CardEffect::AfterWorkerGainIfUsed { .. }
        | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
        | CardEffect::AfterWorkerGainPerNewAnimal { .. }
        | CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. }
        | CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalBundleGain { .. }
        | CardEffect::AfterWorkerGainAnimal { .. }
        | CardEffect::AfterWorkerSpendPlowField { .. }
        | CardEffect::AfterWorkerSpendAnimalExchange { .. }
        | CardEffect::AfterWorkerScheduleFood { .. }
        | CardEffect::AfterWorkerOptionalBuyBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
        | CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
        | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
        | CardEffect::AfterWorkerGainPerAnimal { .. }
        | CardEffect::AfterWorkerPayToScheduleFood { .. }
        | CardEffect::AfterWorkerOptionalExchange { .. }
        | CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. }
        | CardEffect::AfterWorkerOptionalMultiExchange { .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. }
        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. }
        | CardEffect::AfterWorkerSpaceBuildStable { .. }
        | CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. }
        | CardEffect::AfterWorkerSpacePlowFields { .. }
        | CardEffect::AfterWorkerSpaceOptionalPlow { .. }
        | CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. }
        | CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
        | CardEffect::AfterWorkerSpaceImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceBakeBread { .. }
        | CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceSowOneField { .. }
        | CardEffect::GrantActionAfterSpace { .. }
        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. }
        | CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. }
        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
        | CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. }
        | CardEffect::AfterWorkerSpaceBuildRooms { .. }
        | CardEffect::AfterWorkerGainIfOwnsAnimal { .. }
        | CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
        | CardEffect::AfterWorkerAccumulationCountGain { .. }
        | CardEffect::AfterWorkerGainByOtherAccumulation { .. }
        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
        // C081: resolved by the engine's dedicated after-worker scan, not by
        // `resolve_after_worker` (which only no-ops it below).
        | CardEffect::AfterAnyTakeGainFromCardStack { .. }
        // D150 信仰深い配偶者: resolved by the engine's inline post-work hook
        // in `apply_post_work_card_effects`; never by `resolve_after_worker`.
        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
        | CardEffect::AfterAnyTakeAccumulationCountGain { .. }
        | CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. }
        | CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. }
        | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. }
        | CardEffect::AfterWorkerGainInRounds { .. }
        | CardEffect::AfterWorkerPlaceOnCard { .. }
        | CardEffect::AfterWorkerGainFromCard { .. }
        | CardEffect::AfterWorkerPlowExtraFromCard { .. }
        | CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. }
        | CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => resolve_after_worker(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::StartRoundGain { .. }
        | CardEffect::StartRoundGainIfFoodAtLeastRound { .. }
        | CardEffect::StartRoundGainIfNoMinorPlayed { .. }
        | CardEffect::StartRoundGainIfFamilyAndRooms { .. }
        | CardEffect::StartRoundGainIfLessonsOccupants { .. }
        | CardEffect::StartRoundGainIfAccumulationGrew { .. }
        | CardEffect::StartRoundGainIfAccumulationAtLeast { .. }
        | CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. }
        | CardEffect::StartRoundGainInRounds { .. }
        | CardEffect::StartRoundPlowFieldIfHouse { .. }
        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
        | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
        | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
        | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
        | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. }
        | CardEffect::StartRoundCollectOwnRoundSpace
        | CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. }
        | CardEffect::StartRoundGainFromCard { .. }
        | CardEffect::StartRoundCardChoice { .. } => resolve_start_round(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. }
        | CardEffect::AnimalHolding { .. }
        | CardEffect::HarvestBreedingOptionalBuy { .. }
        | CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. }
        | CardEffect::AfterSowGain { .. }
        | CardEffect::AfterSowGainPerDistinctCrop { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
        | CardEffect::HarvestFieldGainIfNoMinorPlayed { .. }
        | CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. }
        | CardEffect::AfterHarvestBakeGain { .. }
        | CardEffect::BeforeBakeBreadOptionalExchange { .. }
        | CardEffect::AfterBakeBreadOptionalExchange { .. }
        | CardEffect::HarvestFieldGain { .. }
        | CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. }
        | CardEffect::AfterHarvestGain { .. }
        | CardEffect::AfterHarvestGainIfAtLeast { .. }
        | CardEffect::AfterHarvestGainPointsIfHouse { .. }
        | CardEffect::AfterHarvestChooseGainIfAtLeast { .. }
        | CardEffect::AfterHarvestOptionalExchange { .. }
        | CardEffect::AfterHarvestOptionalPurchase
        | CardEffect::HarvestFieldOptionalExchange { .. }
        | CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables
        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. }
        | CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingEndGainIfNoFood { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. }
        | CardEffect::AfterSowGainPerStable { .. }
        | CardEffect::AfterSowGainIfVegetableSown { .. }
        | CardEffect::AfterSowGainWithRoundAlternative { .. }
        | CardEffect::AfterSowGainIfSownAtLeast { .. }
        | CardEffect::AfterSowExtraCropOnPastureAdjacent { .. }
        | CardEffect::FeedingPhaseGainFromCard { .. }
        | CardEffect::AfterHarvestPlaceOnCard { .. }
        | CardEffect::FeedingPhaseGainPerCardCounter { .. }
        | CardEffect::PlowField { .. }
        | CardEffect::HarvestFieldOptionalAddCrop { .. }
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets
        | CardEffect::SowYieldDelta { .. }
        | CardEffect::ReplantLastCropAfterHarvest
        | CardEffect::StableFertilizerExtraHarvest
        | CardEffect::HarvestFinalBonusExchange { .. }
        | CardEffect::HarvestStartBuyAnimalPerPasture { .. }
        | CardEffect::HarvestStartBasketCarrierPurchase { .. }
        | CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => resolve_harvest_and_sow(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        // The explicit pre-cost dispatcher owns this optional exchange.
        CardEffect::BeforePayOccupationCostOptionalExchange { .. } => Ok(EffectResult::Resolved),
        CardEffect::AfterOccupationGainPerFoodCost { .. }
        | CardEffect::AfterImprovementPlayedGain { .. }
        | CardEffect::AfterOccupationGain { .. }
        | CardEffect::AfterOccupationBuildStableAtCounts { .. }
        | CardEffect::AfterOccupationBakeBread
        | CardEffect::CardStackLoad { .. }
        | CardEffect::CardStackLoadMultiset { .. }
        | CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. }
        | CardEffect::Prerequisite { .. }
        | CardEffect::PlayCost { .. }
        | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
        | CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. }
        | CardEffect::AfterRoomBuildGain { .. }
        | CardEffect::AfterRenovationGain { .. }
        | CardEffect::AfterRenovationGainPerStabledPasture { .. }
        | CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries
        | CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. }
        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationInRounds { .. }
        | CardEffect::AfterRenovationBuildStable { .. }
        | CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. }
        | CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. }
        | CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
        | CardEffect::AfterOtherPlayerRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterAnyWorkerBonusPoints { .. }
        | CardEffect::WorkPhaseStartOptionalExchange { .. }
        | CardEffect::WorkPhaseStartGain { .. }
        | CardEffect::WorkPhaseStartGainPointsIfResources { .. }
        | CardEffect::AfterRenovationRestockCard { .. }
        | CardEffect::CardEmptyTrigger { .. }
        | CardEffect::CardThresholdTrigger { .. }
        | CardEffect::BuildFenceFreeFromCard { .. }
        | CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        | CardEffect::AfterMajorImprovementPlaceOnCard { .. }
        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. }
        | CardEffect::AfterRoomBuildPlaceOnCard { .. }
        | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. }
        | CardEffect::AfterImprovementGain { .. }
        | CardEffect::AfterImprovementGainIfPrintedCost { .. }
        | CardEffect::AfterImprovementChooseGain { .. }
        | CardEffect::AfterFenceBuildStable { .. }
        | CardEffect::AfterFenceBuildExchange { .. }
        | CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
        | CardEffect::AfterFenceNewPastureGain { .. }
        | CardEffect::AfterOccupationPlayOrderReward { .. } => resolve_build_and_card_hooks(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. }
        | CardEffect::Passive { .. }
        | CardEffect::OnAnyPlayerBuildingResourceConverterPlayed
        | CardEffect::ConvertAnimalToFoodBoar
        | CardEffect::ConvertAnimalToFoodCattle
        | CardEffect::CheckCardBecomesRoom
        | CardEffect::HarvestFeedingExchange
        | CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. }
        | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
        | CardEffect::AfterImprovementGainPrintedCost
        | CardEffect::AfterClayConstructionGain { .. }
        | CardEffect::EndGameBonus { .. }
        | CardEffect::AllPlayerEndGameBonus { .. }
        | CardEffect::PlaceClayOnUnusedFarmyard
        | CardEffect::AfterWorkerBonusPoints { .. }
        | CardEffect::OpenAirFarmer
        | CardEffect::FreePlayRoundOneLaborStart
        | CardEffect::PostPlayPassLeft
        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
        | CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        // D097 無心する学生: the per-harvest free occupation play is
        // scheduled and resolved by the returning-home machinery.
        | CardEffect::HarvestStartFreeOccupation
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
        | CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndBakeBread
        | CardEffect::NonHarvestRoundEndFoodDebt
        | CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange
        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply
        | CardEffect::RoundEndGainIfBoardWoodEmpty { .. }
        | CardEffect::RoundEndGainFromVegetables { .. }
        | CardEffect::AfterFireplaceUpgradeGain { .. }
        | CardEffect::EndGameScoreFromCard { .. }
        | CardEffect::AfterCardPlayGainFromCard { .. }
        | CardEffect::SpendResource { .. }
        | CardEffect::AfterAnyWorkerPlaceOnCard { .. }
        | CardEffect::MajorImprovementFreeFromCard { .. }
        | CardEffect::BeforeCookingImprovementMoveFromCard { .. }
        | CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuiltGainFood { .. }
        | CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGain { .. }
        | CardEffect::AfterTurnBuildWorkshopGrant
        | CardEffect::AfterTurnRetrainingSwapOffer
        | CardEffect::AfterWoodDepositThresholdExchange
        | CardEffect::CardActionSpace { .. }
        | CardEffect::HardCluster2Card { .. }
        | CardEffect::OtherPlayerReactionCard { .. }
        | CardEffect::OtherPlayerInterruptCard { .. }
        | CardEffect::Anytime(..)
        | CardEffect::SkipNextHarvest
        | CardEffect::NextHarvestFamilyGrowthWithRoom
        | CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint
        | CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. }
        | CardEffect::WorkPhaseEndOfferSow { .. } => resolve_misc_effects(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
    }?;
    if legacy_grant
        && matches!(&result, EffectResult::Resolved)
        && prior_card_food
            == ctx
                .card_accumulations
                .get(&ctx.player.id)
                .and_then(|cards| cards.get("B021"))
                .and_then(|goods| goods.get(&Good::Food))
                .copied()
    {
        let grain = ctx.player.supply.grain.saturating_sub(prior_grain);
        if grain > 0 {
            settle_grain_receipt(
                ctx.player,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    Ok(result)
}
//! Shared effect execution. Callers own eligibility, budgets and pause/resume state.
use super::*;

mod after_worker;
mod build_and_card_hooks;
mod harvest_and_sow;
mod misc_effects;
mod on_play;
mod start_round;

use after_worker::resolve_after_worker;
use build_and_card_hooks::resolve_build_and_card_hooks;
use harvest_and_sow::resolve_harvest_and_sow;
use misc_effects::resolve_misc_effects;
use on_play::resolve_on_play;
use start_round::resolve_start_round;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ResolutionRoute {
    PhaseScan,
    ChosenOrder,
}

/// D066/C061 optional bake-bread exchange: when the owner cannot pay
/// `give_amount` of `give`, the exchange is simply unavailable (no pause,
/// no partial payment); otherwise pause with a typed decision carrying
/// every parameter so resuming never trusts mutable card/context data.
#[allow(clippy::too_many_arguments)] // mirrors the branch handler signature
pub(super) fn handle_bake_bread_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    bonus_points: i32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if ctx.player.supply.get(*give) < give_amount {
        return Ok(EffectResult::Resolved);
    }
    let context = serde_json::json!({
        "card": card_id,
        "type": "bake_bread_optional_exchange",
        "site": trigger.site,
    });
    let kind = match trigger.site {
        EventKind::BeforeBakeBread => PendingKind::BeforeBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        EventKind::AfterBakeBread => PendingKind::AfterBakeBreadOptionalExchange {
            source_card: card_id.to_owned(),
            give: *give,
            give_amount,
            receive: *receive,
            receive_amount,
            bonus_points,
        },
        _ => return Ok(EffectResult::Resolved),
    };
    Ok(EffectResult::Pending(Box::new(PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        context,
    ))))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_effect(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // These legacy effect bodies can only add grain, never pay it, move it
    // onto a field, or recursively resolve another card. Observe this single
    // grant's destination, not the net change across an action or a trade.
    let legacy_grant = matches!(
        effect,
        CardEffect::OnPlayGainPerCount { .. }
            | CardEffect::OnPlayGainIfRoomCount { .. }
            | CardEffect::OnPlayGainEachWithAtLeast { .. }
            | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
            | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
            | CardEffect::HarvestFieldGain { .. }
            | CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. }
            | CardEffect::AfterSowGain { .. }
            | CardEffect::AfterSowGainWithRoundAlternative { .. }
            | CardEffect::AfterWorkerGainIfOwnsAnimal { .. }
            | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
            | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
            | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
            | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
            | CardEffect::AfterHarvestChooseGainIfAtLeast { .. }
            | CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. }
    );
    let prior_grain = ctx.player.supply.grain;
    let prior_card_food = ctx
        .card_accumulations
        .get(&ctx.player.id)
        .and_then(|cards| cards.get("B021"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied();
    // Dispatch exhaustively by effect category (no wildcard arm so new
    // `CardEffect` variants are caught at compile time).
    let result = match effect {
        // E148: the engine's dedicated post-work scans own both halves
        // (on-play reservation pause and other-player trigger pause).
        CardEffect::LazybonesReserveStables { .. } => Ok(EffectResult::Resolved),
        #[cfg(test)]
        CardEffect::PendingProbe { options } => Ok(handle_pending_probe(
            ctx,
            player,
            card_id,
            options.clone(),
            trigger_data,
        )?),
        CardEffect::OnPlayPlowUpTo { .. }
        | CardEffect::OnPlayGain { .. }
        | CardEffect::OnPlayGainBegging { .. }
        | CardEffect::OnPlayBuildMajorImprovement { .. }
        | CardEffect::OnPlayGainChoice { .. }
        | CardEffect::OnPlayGainPerStored { .. }
        | CardEffect::OnPlayGainIfHouse { .. }
        | CardEffect::OnPlayGainIfRoomCount { .. }
        | CardEffect::OnPlayGainByEmptyFields { .. }
        | CardEffect::OnPlayGainByAnimalTiers { .. }
        | CardEffect::OnPlayExchange { .. }
        | CardEffect::OnPlayGainIfRemainingRounds { .. }
        | CardEffect::OnPlayGainByRemainingRounds { .. }
        | CardEffect::OnPlayFirstOccupationImprovementBonus
        | CardEffect::OnPlayUnstartedStageBonus
        | CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
        | CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
        | CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
        | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
        | CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
        | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
        | CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { .. }
        | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
        | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
        | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
        | CardEffect::AfterWorkerPairTakeOther { .. }
        | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
        | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
        | CardEffect::OnPlayPayAnimal { .. }
        | CardEffect::OnPlayGainPerImprovementPlayed { .. }
        | CardEffect::OnPlayGainPerCount { .. }
        | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
        | CardEffect::OnPlayPlowField { .. }
        | CardEffect::OnPlayGainAnimal { .. }
        | CardEffect::OnPlayGainIfRound { .. }
        | CardEffect::OnPlayGainIfPlayerCount { .. }
        | CardEffect::OnPlayGainAmountEqualRound { .. }
        | CardEffect::OnPlayGainEachOtherPlayer { .. }
        | CardEffect::OnPlayBuildStable { .. }
        | CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip
        | CardEffect::OnPlayRenovate { .. }
        | CardEffect::OnPlayBuildPasture { .. }
        | CardEffect::OnPlayBuildFences
        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
        | CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }
        | CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
        | CardEffect::OnPlayGainByHandOccupationCount { .. }
        | CardEffect::OnPlayExchangeGain { .. }
        | CardEffect::OnPlayGainOrExchangeAnimal { .. }
        | CardEffect::OnPlayGainEachWithAtLeast { .. }
        | CardEffect::OnPlayGainPerMatchingImprovement { .. }
        | CardEffect::OnPlayGainInRounds { .. }
        | CardEffect::OnPlayScheduleNonWoodHouse { .. }
        | CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound
        | CardEffect::OnPlayImmediateAction { .. }
        | CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. }
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
        | CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayEachPlayerChooseGain { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayPlaceOnCard { .. }
        | CardEffect::OnPlayOccupationGainAllFromCard { .. }
        | CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
        | CardEffect::OnPlayPlaceFencesOnCard { .. }
        | CardEffect::OnPlayGainPerRemainingRound { .. }
        | CardEffect::OnPlayGainByMajorImprovementsThresholds { .. }
        | CardEffect::OnPlayGainBySpace { .. }
        | CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. }
        | CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => resolve_on_play(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::AfterWorkerSpaceAddUnderCrop
        | CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
        | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
        | CardEffect::AfterWorkerRoundGatedGain { .. }
        | CardEffect::AfterWorkerChoiceGain { .. }
        | CardEffect::AfterWorkerGain { .. }
        | CardEffect::AfterWorkerGainBundle { .. }
        | CardEffect::AfterWorkerGainIfUsed { .. }
        | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
        | CardEffect::AfterWorkerGainPerNewAnimal { .. }
        | CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. }
        | CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalBundleGain { .. }
        | CardEffect::AfterWorkerGainAnimal { .. }
        | CardEffect::AfterWorkerSpendPlowField { .. }
        | CardEffect::AfterWorkerSpendAnimalExchange { .. }
        | CardEffect::AfterWorkerScheduleFood { .. }
        | CardEffect::AfterWorkerOptionalBuyBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
        | CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
        | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
        | CardEffect::AfterWorkerGainPerAnimal { .. }
        | CardEffect::AfterWorkerPayToScheduleFood { .. }
        | CardEffect::AfterWorkerOptionalExchange { .. }
        | CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. }
        | CardEffect::AfterWorkerOptionalMultiExchange { .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. }
        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. }
        | CardEffect::AfterWorkerSpaceBuildStable { .. }
        | CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. }
        | CardEffect::AfterWorkerSpacePlowFields { .. }
        | CardEffect::AfterWorkerSpaceOptionalPlow { .. }
        | CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. }
        | CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
        | CardEffect::AfterWorkerSpaceImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceOptionalImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceBakeBread { .. }
        | CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceSowOneField { .. }
        | CardEffect::GrantActionAfterSpace { .. }
        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. }
        | CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. }
        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
        | CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. }
        | CardEffect::AfterWorkerSpaceBuildRooms { .. }
        | CardEffect::AfterWorkerGainIfOwnsAnimal { .. }
        | CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
        | CardEffect::AfterWorkerAccumulationCountGain { .. }
        | CardEffect::AfterWorkerGainByOtherAccumulation { .. }
        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
        // C081: resolved by the engine's dedicated after-worker scan, not by
        // `resolve_after_worker` (which only no-ops it below).
        | CardEffect::AfterAnyTakeGainFromCardStack { .. }
        // D093 羊調査員: resolved by the engine's inline post-work offer in
        // `apply_post_work_card_effects`; never by `resolve_after_worker`.
        | CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. }
        // D150 信仰深い配偶者: resolved by the engine's inline post-work hook
        // in `apply_post_work_card_effects`; never by `resolve_after_worker`.
        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
        | CardEffect::AfterAnyTakeAccumulationCountGain { .. }
        | CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. }
        | CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. }
        | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. }
        | CardEffect::AfterWorkerGainInRounds { .. }
        | CardEffect::AfterWorkerPlaceOnCard { .. }
        | CardEffect::AfterWorkerGainFromCard { .. }
        | CardEffect::AfterWorkerPlowExtraFromCard { .. }
        | CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. }
        | CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => resolve_after_worker(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::StartRoundGain { .. }
        | CardEffect::StartRoundGainIfFoodAtLeastRound { .. }
        | CardEffect::StartRoundGainIfNoMinorPlayed { .. }
        | CardEffect::StartRoundGainIfFamilyAndRooms { .. }
        | CardEffect::StartRoundGainIfLessonsOccupants { .. }
        | CardEffect::StartRoundGainIfAccumulationGrew { .. }
        | CardEffect::StartRoundGainIfAccumulationAtLeast { .. }
        | CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. }
        | CardEffect::StartRoundGainInRounds { .. }
        | CardEffect::StartRoundPlowFieldIfHouse { .. }
        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
        | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
        | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
        | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
        | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. }
        | CardEffect::StartRoundCollectOwnRoundSpace
        | CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. }
        | CardEffect::StartRoundGainFromCard { .. }
        | CardEffect::StartRoundCardChoice { .. } => resolve_start_round(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. }
        | CardEffect::AnimalHolding { .. }
        | CardEffect::HarvestBreedingOptionalBuy { .. }
        | CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. }
        | CardEffect::AfterSowGain { .. }
        | CardEffect::AfterSowGainPerDistinctCrop { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
        | CardEffect::HarvestFieldGainIfNoMinorPlayed { .. }
        | CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. }
        | CardEffect::AfterHarvestBakeGain { .. }
        | CardEffect::BeforeBakeBreadOptionalExchange { .. }
        | CardEffect::AfterBakeBreadOptionalExchange { .. }
        | CardEffect::HarvestFieldGain { .. }
        | CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. }
        | CardEffect::AfterHarvestGain { .. }
        | CardEffect::AfterHarvestGainIfAtLeast { .. }
        | CardEffect::AfterHarvestGainPointsIfHouse { .. }
        | CardEffect::AfterHarvestChooseGainIfAtLeast { .. }
        | CardEffect::AfterHarvestOptionalExchange { .. }
        | CardEffect::AfterHarvestOptionalPurchase
        | CardEffect::HarvestFieldOptionalExchange { .. }
        | CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables
        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. }
        | CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingEndGainIfNoFood { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. }
        | CardEffect::AfterSowGainPerStable { .. }
        | CardEffect::AfterSowGainIfVegetableSown { .. }
        | CardEffect::AfterSowGainWithRoundAlternative { .. }
        | CardEffect::AfterSowGainIfSownAtLeast { .. }
        | CardEffect::AfterSowExtraCropOnPastureAdjacent { .. }
        | CardEffect::FeedingPhaseGainFromCard { .. }
        | CardEffect::AfterHarvestPlaceOnCard { .. }
        | CardEffect::FeedingPhaseGainPerCardCounter { .. }
        | CardEffect::PlowField { .. }
        | CardEffect::HarvestFieldOptionalAddCrop { .. }
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets
        | CardEffect::SowYieldDelta { .. }
        | CardEffect::ReplantLastCropAfterHarvest
        | CardEffect::StableFertilizerExtraHarvest
        | CardEffect::HarvestFinalBonusExchange { .. }
        | CardEffect::HarvestStartBuyAnimalPerPasture { .. }
        | CardEffect::HarvestStartBasketCarrierPurchase { .. }
        | CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => resolve_harvest_and_sow(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        // The explicit pre-cost dispatcher owns this optional exchange.
        CardEffect::BeforePayOccupationCostOptionalExchange { .. } => Ok(EffectResult::Resolved),
        CardEffect::AfterOccupationGainPerFoodCost { .. }
        | CardEffect::AfterImprovementPlayedGain { .. }
        | CardEffect::AfterOccupationGain { .. }
        | CardEffect::AfterOccupationBuildStableAtCounts { .. }
        | CardEffect::AfterOccupationBakeBread
        | CardEffect::CardStackLoad { .. }
        | CardEffect::CardStackLoadMultiset { .. }
        | CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. }
        | CardEffect::Prerequisite { .. }
        | CardEffect::PlayCost { .. }
        | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
        | CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. }
        | CardEffect::AfterRoomBuildGain { .. }
        | CardEffect::AfterRenovationGain { .. }
        | CardEffect::AfterRenovationGainPerStabledPasture { .. }
        | CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries
        | CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. }
        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationInRounds { .. }
        | CardEffect::AfterRenovationBuildStable { .. }
        | CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. }
        | CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. }
        | CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
        | CardEffect::AfterOtherPlayerRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterAnyWorkerBonusPoints { .. }
        | CardEffect::WorkPhaseStartOptionalExchange { .. }
        | CardEffect::WorkPhaseStartGain { .. }
        | CardEffect::WorkPhaseStartGainPointsIfResources { .. }
        | CardEffect::AfterRenovationRestockCard { .. }
        | CardEffect::CardEmptyTrigger { .. }
        | CardEffect::CardThresholdTrigger { .. }
        | CardEffect::BuildFenceFreeFromCard { .. }
        | CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        | CardEffect::AfterMajorImprovementPlaceOnCard { .. }
        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. }
        | CardEffect::AfterRoomBuildPlaceOnCard { .. }
        | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. }
        | CardEffect::AfterImprovementGain { .. }
        | CardEffect::AfterImprovementGainIfPrintedCost { .. }
        | CardEffect::AfterImprovementChooseGain { .. }
        | CardEffect::AfterFenceBuildStable { .. }
        | CardEffect::AfterFenceBuildExchange { .. }
        | CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
        | CardEffect::AfterFenceNewPastureGain { .. }
        | CardEffect::AfterOccupationPlayOrderReward { .. } => resolve_build_and_card_hooks(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. }
        | CardEffect::Passive { .. }
        | CardEffect::OnAnyPlayerBuildingResourceConverterPlayed
        | CardEffect::ConvertAnimalToFoodBoar
        | CardEffect::ConvertAnimalToFoodCattle
        | CardEffect::CheckCardBecomesRoom
        | CardEffect::HarvestFeedingExchange
        | CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. }
        | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
        | CardEffect::AfterImprovementGainPrintedCost
        | CardEffect::AfterClayConstructionGain { .. }
        | CardEffect::EndGameBonus { .. }
        | CardEffect::AllPlayerEndGameBonus { .. }
        | CardEffect::PlaceClayOnUnusedFarmyard
        | CardEffect::AfterWorkerBonusPoints { .. }
        | CardEffect::OpenAirFarmer
        | CardEffect::FreePlayRoundOneLaborStart
        | CardEffect::PostPlayPassLeft
        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
        | CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        // D097 無心する学生: the per-harvest free occupation play is
        // scheduled and resolved by the returning-home machinery.
        | CardEffect::HarvestStartFreeOccupation
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
        | CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndBakeBread
        | CardEffect::NonHarvestRoundEndFoodDebt
        | CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange
        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply
        | CardEffect::RoundEndGainIfBoardWoodEmpty { .. }
        | CardEffect::RoundEndGainFromVegetables { .. }
        | CardEffect::AfterFireplaceUpgradeGain { .. }
        | CardEffect::EndGameScoreFromCard { .. }
        | CardEffect::AfterCardPlayGainFromCard { .. }
        | CardEffect::SpendResource { .. }
        | CardEffect::AfterAnyWorkerPlaceOnCard { .. }
        | CardEffect::MajorImprovementFreeFromCard { .. }
        | CardEffect::BeforeCookingImprovementMoveFromCard { .. }
        | CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuiltGainFood { .. }
        | CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGain { .. }
        | CardEffect::AfterTurnBuildWorkshopGrant
        | CardEffect::AfterTurnRetrainingSwapOffer
        | CardEffect::AfterWoodDepositThresholdExchange
        | CardEffect::CardActionSpace { .. }
        | CardEffect::HardCluster2Card { .. }
        | CardEffect::OtherPlayerReactionCard { .. }
        | CardEffect::OtherPlayerInterruptCard { .. }
        | CardEffect::Anytime(..)
        | CardEffect::SkipNextHarvest
        | CardEffect::NextHarvestFamilyGrowthWithRoom
        | CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint
        | CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. }
        | CardEffect::WorkPhaseEndOfferSow { .. } => resolve_misc_effects(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            all_players,
            route,
        ),
    }?;
    if legacy_grant
        && matches!(&result, EffectResult::Resolved)
        && prior_card_food
            == ctx
                .card_accumulations
                .get(&ctx.player.id)
                .and_then(|cards| cards.get("B021"))
                .and_then(|goods| goods.get(&Good::Food))
                .copied()
    {
        let grain = ctx.player.supply.grain.saturating_sub(prior_grain);
        if grain > 0 {
            settle_grain_receipt(
                ctx.player,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
        }
    }
    Ok(result)
}
