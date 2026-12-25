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
        // C092 秋の母: scheduled and resolved by the returning-home
        // machinery.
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

#[allow(clippy::too_many_arguments)]
fn resolve_on_play(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::OnPlayPlowUpTo { maximum, sites } => {
            let sites = sites
                .as_deref()
                .ok_or("choose the fields to plow, or decline")?;
            if sites.len() > usize::from(*maximum) {
                return Err("too many fields chosen".into());
            }
            for &site in sites {
                crate::engine::plow_at(ctx.player, site, true)?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGain { good, amount } => handle_on_play_gain(ctx, player, good, *amount)?,
        CardEffect::OnPlayGainBegging { amount } => handle_on_play_gain_begging(ctx, *amount)?,
        // A027 窯置き場: the granted fixed-cost build from the improvement
        // market; no market entry / unpayable cost is a clean no-op.
        CardEffect::OnPlayBuildMajorImprovement { options, cost } => {
            handle_on_play_build_major_improvement(ctx, options, cost)?
        }
        CardEffect::OnPlayGainChoice { options } => {
            if let Some((good, amount)) = options.first() {
                handle_on_play_gain(ctx, player, good, *amount)?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainPerStored {
            stored,
            divisor,
            good,
            amount,
        } => handle_on_play_gain_per_stored(ctx, player, stored, *divisor, good, *amount)?,
        CardEffect::OnPlayGainIfHouse {
            house,
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_house(ctx, player, house, *rooms, good, *amount)?,
        CardEffect::OnPlayGainIfRoomCount {
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_room_count(ctx, player, *rooms, good, *amount)?,
        CardEffect::OnPlayGainByEmptyFields { good, tiers } => {
            handle_on_play_gain_by_empty_fields(ctx, player, good, tiers)?
        }
        CardEffect::OnPlayGainByAnimalTiers {
            animal,
            good,
            tiers,
        } => {
            let amount = crate::cards::animal_threshold_gain(ctx.player, *animal, tiers);
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayExchange {
            give,
            receive,
            give_is_cost,
            optional,
            cap,
        } => handle_on_play_exchange(ctx, player, give, receive, *give_is_cost, *optional, *cap)?,
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds,
            good,
            amount,
        } => {
            handle_on_play_gain_if_remaining_rounds(ctx, player, *remaining_rounds, good, *amount)?
        }
        CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
            handle_on_play_gain_by_remaining_rounds(ctx, player, good, rows)?
        }
        CardEffect::OnPlayFirstOccupationImprovementBonus => {
            crate::cards::award_first_occupation_improvement_bonus(
                ctx.card_set,
                ctx.player,
                card_id,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayUnstartedStageBonus => {
            crate::cards::award_unstarted_stage_bonus(ctx.player, round_now)?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { rule } => {
            handle_on_play_register_board_space_occ_payment(ctx, rule)?
        }
        CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal {
            space,
            animal,
            add_amount,
            gain_grain,
            gain_food_per_animal,
        } => handle_on_play_add_animal_to_space_and_gain_per_space_animal(
            ctx,
            *space,
            *animal,
            *add_amount,
            *gain_grain,
            *gain_food_per_animal,
        )?,
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => {
            handle_before_final_harvest_take_board_building_resources(ctx)?
        }
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => {
            handle_work_phase_start_take_building_material_from_rich_space(ctx)?
        }
        CardEffect::StartRoundPlaceFoodAndPlayMinor { space, food_amount } => {
            handle_start_round_place_food_and_play_minor(ctx, *space, *food_amount)?
        }
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
            card_id,
            spaces,
            give_good,
            give_amount,
            place_on_space,
            place_only_if_min_players,
            is_extra_good,
            gain_goods,
            gain_animal,
            gain_bonus_points,
            plow_fields,
        } => handle_after_worker_space_return_or_place_exchange(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            *place_on_space,
            *place_only_if_min_players,
            *is_extra_good,
            gain_goods,
            *gain_animal,
            *gain_bonus_points,
            *plow_fields,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
            card_id,
            pair,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_on_other_and_extra_worker(
            ctx,
            card_id,
            *pair,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceAndBuildFences {
            card_id,
            spaces,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_and_build_fences(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc {
            card_id,
            space,
            give_good,
            give_amount,
        } => handle_after_worker_forest_return_to_play_free_occ(
            ctx,
            card_id,
            *space,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial {
            card_id,
            min_on_space,
        } => handle_after_worker_any_space_take_building_material(
            ctx,
            card_id,
            *min_on_space,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairTakeOther { card_id, pair } => {
            handle_after_worker_pair_take_other(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::AfterWorkerAnimalSpaceLeaveOne {
            card_id,
            spaces,
            gain_food,
            gain_grain,
        } => handle_after_worker_animal_space_leave_one(
            ctx,
            card_id,
            spaces,
            *gain_food,
            *gain_grain,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairMoveFoodGainCattle { card_id, pair } => {
            handle_after_worker_pair_move_food_gain_cattle(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::OnPlayPayAnimal { animal, amount } => {
            crate::field_sow_occ_ops::remove_animals_from_any_location(
                ctx.player, *animal, *amount,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
            handle_on_play_gain_per_improvement_played(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainPerCount {
            count_kind,
            good,
            amount,
        } => handle_on_play_gain_per_count(ctx, player, count_kind, good, *amount)?,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { good, amount } => {
            handle_on_play_gain_if_harvests_equal_occupations(
                ctx, player, good, *amount, round_now,
            )?
        }
        CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        } => handle_on_play_plow_field(ctx, *fields, *adjacent, *vegetable_only)?,
        CardEffect::OnPlayGainAnimal { animal, amount } => {
            handle_on_play_gain_animal(ctx, card_id, animal, *amount)?
        }
        // D007: effect_condition_holds selected the current round's
        // single exact-match row, so grant that row unconditionally.
        CardEffect::OnPlayGainIfRound { good, amount, .. }
        | CardEffect::OnPlayGainIfPlayerCount { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainAmountEqualRound { good } => {
            handle_on_play_gain(ctx, player, good, u32::from(ctx.round))?
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => EffectResult::Resolved,
        // A001/C002/E001: free stable builds (A001: one-cell pasture
        // only); sites picked deterministically inside the handler.
        CardEffect::OnPlayBuildStable {
            amount,
            wood_cost,
            scope,
        } => {
            if ctx
                .card_set
                .definition(card_id)
                .is_some_and(crate::on_play_real_actions::is_shelter)
                && trigger_data
                    .space
                    .is_some_and(crate::on_play_real_actions::shelter_work_space)
            {
                // The ordinary worker path offers the choice after the card is in play.
                EffectResult::Resolved
            } else {
                handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?
            }
        }
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip => EffectResult::Resolved,
        CardEffect::OnPlayRenovate {
            cost,
            optional,
            target_house,
        } => handle_on_play_renovate(ctx, *cost, *optional, *target_house)?,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
        CardEffect::OnPlayBuildPasture { spaces } => {
            handle_on_play_build_pasture(ctx, player, *spaces)?
        }
        // E094 預言者: the granted normal-cost fence action; no legal or
        // affordable site resolves as a clean no-op.
        CardEffect::OnPlayBuildFences => handle_on_play_build_fences(ctx)?,
        // C072 収穫祭計画: owned by `dispatch_play`'s dedicated scan (the
        // immediate field phase plus the pausing improvement grant cannot
        // run inside this Before-phase scan); dormant here so a stray
        // generic-scan reach resolves as a no-op instead of double-yielding.
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => EffectResult::Resolved,
        // C135/E136: highest unstarted-rounds tier grants the resource and,
        // when configured, free pasture fences.
        CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces,
        } => handle_on_play_unstarted_rounds_wood_and_fence(
            ctx,
            player,
            good,
            thresholds,
            *fence_spaces,
        )?,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } if card_id == "A003" => {
            EffectResult::Resolved
        }
        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
            handle_on_play_draw_play_or_pass_occupation(ctx, player, *food_cost, player_count)?
        }
        CardEffect::OnPlayGainByHandOccupationCount { bands } => {
            handle_on_play_gain_by_hand_occupation_count(ctx, player, bands)?
        }
        CardEffect::OnPlayExchangeGain {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            if card_id == "C057" {
                // C057 Crudite's purchase is optional and offered once by the
                // interruptible post-play scan (`post_play_offer`); paying it
                // unconditionally here would deny the printed decline.
                EffectResult::Resolved
            } else {
                handle_on_play_exchange_gain(
                    ctx,
                    player,
                    give,
                    *give_amount,
                    receive,
                    *receive_amount,
                )?
            }
        }
        CardEffect::OnPlayGainOrExchangeAnimal {
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
        } => handle_on_play_gain_or_exchange_animal(
            ctx,
            player,
            gain_good,
            *gain_amount,
            pay_good,
            *pay_amount,
            animal,
        )?,
        CardEffect::OnPlayGainEachWithAtLeast {
            goods,
            threshold,
            amount,
        } => handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?,
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
            handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
        }
        CardEffect::OnPlayGainInRounds {
            rounds,
            goods,
            points,
        } => handle_on_play_gain_in_rounds(ctx, rounds, goods, *points)?,
        // A019/A044/A047/B020/D043: place the payload(s) on the upcoming
        // round spaces and record them on the owner.
        CardEffect::OnPlayScheduleNonWoodHouse {
            good,
            amount,
            rounds,
        } => {
            schedule_next_round_goods(ctx, card_id, *good, *amount, *rounds);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            action,
            from_supply,
        } => handle_on_play_place_on_round_spaces(
            ctx,
            card_id,
            targets,
            payloads,
            action.as_ref(),
            *from_supply,
        )?,
        // B041's user choice is materialized by the action layer before
        // play dispatch; a raw metadata effect is intentionally inert.
        CardEffect::OnPlayPlaceAlternatingPayloads { .. } => EffectResult::Resolved,
        // B065's paid-material choice is materialized by the action layer
        // (`selected_paid_material_round_space_card_set`) before play
        // dispatch, exactly like B041 above; a raw metadata effect is
        // intentionally inert here. `PlayMinor` without a choice is rejected
        // upstream, so the production path always materializes first.
        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => EffectResult::Resolved,
        // E139's chosen future round is materialized by the action layer
        // (`selected_round_space_card_set`) before play dispatch, exactly
        // like B041 above. A raw metadata effect therefore only reaches
        // here when the card was played without an explicit selection:
        // in round 14 there is no future round to choose, so it resolves
        // as a no-op; earlier rounds fail closed instead of silently
        // dropping the placement.
        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
            if ctx.round >= 14 {
                EffectResult::Resolved
            } else {
                return Err(
                    "E139 future-round placement requires an explicit play-time selection".into(),
                );
            }
        }
        // C117 補助作業員 (Legworker): gain 1 wood when using an action space
        // orthogonally adjacent to a space where you already have a worker.
        // This triggers in the After phase when a worker is placed.
        // We need a new CardEffect variant or handle via PassiveRule.
        // The PassiveRule::OrthogonalAdjacentWood sets a flag; the actual gain
        // happens in dispatch_after_worker when checking used spaces.
        // On-play effects handled by apply_on_play_effects in the play path
        // for the legacy API; here the Before-phase scan resolves them for
        // the production path.
        CardEffect::OnPlayImmediateAction { kind } => {
            crate::on_play_immediate_batch_ops::resolve_immediate_on_play(
                ctx.player,
                ctx.card_set,
                Some(ctx.improvement_market),
                ctx.round,
                *kind,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
            crate::pass_left_special_ops::apply_c001_overhaul_auto(
                ctx.player,
                usize::from(*free_fences),
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddGoodToSingleRemainingFields => {
            crate::pass_left_special_ops::apply_c008_plant_fertilizer(ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlowZigzagField => {
            crate::pass_left_special_ops::apply_d001_zigzag_plow(ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayReturnWorkerFromSpace { .. } => {
            // Engine play arm executes worker return against PublicState.used_by_player.
            EffectResult::Resolved
        }
        CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain } => {
            crate::pass_left_special_ops::apply_e004_lightning_strike(ctx.player, *wood_per_grain)?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => {
            if let Some(acc) = ctx.accumulations.as_deref_mut() {
                crate::pass_left_special_ops::apply_e005_night_loot_auto(
                    ctx.player,
                    acc,
                    player_count,
                    usize::from(*count),
                )?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
            handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
        }
        CardEffect::OnPlayGainPerCompletedRoundDiv {
            good,
            divisor,
            amount,
        } => {
            let amt = u32::from(round_now.saturating_sub(1))
                .checked_div(*divisor)
                .unwrap_or(0)
                * *amount;
            handle_on_play_gain(ctx, player, good, amt)?
        }
        CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { good, cap } => {
            let own_other_occs = ctx
                .player
                .played_cards
                .iter()
                .filter(|id| {
                    id.as_str() != card_id
                        && ctx
                            .card_set
                            .definition(id)
                            .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            if own_other_occs == 0 {
                let total_other_occs: u32 = all_players
                    .iter()
                    .enumerate()
                    .map(|(idx, p)| {
                        p.played_cards
                            .iter()
                            .filter(|id| {
                                !(idx == player && id.as_str() == card_id)
                                    && ctx.card_set.definition(id).is_some_and(|d| {
                                        d.kind == crate::cards::CardKind::Occupation
                                    })
                            })
                            .count() as u32
                    })
                    .sum();
                let amt = total_other_occs.min(*cap);
                handle_on_play_gain(ctx, player, good, amt)?
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => {
            // Resolved by the engine's PlayMinorChoice arm (choice index /
            // stable return count is action data): keep the scan a no-op so
            // plain PlayMinor cannot double-resolve it.
            EffectResult::Resolved
        }
        // E167: owned by `dispatch_play`'s dedicated affected-player queue
        // scan; the generic Before scan must never resolve it a second time.
        CardEffect::OnPlayEachPlayerChooseGain { .. } => EffectResult::Resolved,
        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => {
            let rooms = ctx.player.rooms() as u32;
            let extra = u32::from(ctx.player.rooms() > usize::from(ctx.player.family));
            handle_on_play_gain(ctx, player, &Good::Wood, rooms + extra)?
        }
        CardEffect::OnPlayExchangeAnimal {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            crate::cards::remove_animals_any(ctx.player, *give, *give_amount)?;
            crate::cards::auto_place_animals_with_capacity(
                ctx.player,
                *receive,
                *receive_amount,
                &ctx.card_set.definitions,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainWoodPerAccumulationSpace => {
            // Legacy direct callers only supply distinct used spaces. The live
            // card-play dispatcher resolves the effect with the worker count
            // from the occupancy ledger before this fallback is needed.
            let count = ctx
                .used_spaces
                .iter()
                .filter(|&&space| crate::bonus_scoring_ops::is_accumulation_space(space))
                .count() as u32;
            handle_on_play_gain(ctx, player, &Good::Wood, count)?
        }
        CardEffect::OnPlaySowCrop { crop, max_fields } => {
            crate::cards::sow_first_empty_field(ctx.player, *crop, *max_fields)?;
            EffectResult::Resolved
        }
        // Card counter effects
        CardEffect::OnPlayPlaceOnCard { good, amount } => {
            handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
        }
        CardEffect::OnPlayOccupationGainAllFromCard { good } => {
            handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
            handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayPlaceFencesOnCard { amount } => {
            handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayGainPerRemainingRound {
            good,
            amount,
            bonus_points,
        } => handle_on_play_gain_per_remaining_round(ctx, player, good, *amount, *bonus_points)?,
        CardEffect::OnPlayGainByMajorImprovementsThresholds { good, tiers } => {
            let major_count = ctx.player.improvements.len() as u32;
            let grant = tiers
                .iter()
                .filter(|(min_majors, _)| major_count >= *min_majors)
                .map(|(_, amount)| *amount)
                .max()
                .unwrap_or(0);
            if grant > 0 {
                let next = ctx
                    .player
                    .supply
                    .get(*good)
                    .checked_add(grant)
                    .ok_or("resource overflow")?;
                ctx.player.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainBySpace {
            space,
            good,
            on_space_amount,
            other_amount,
        } => {
            let amount = if trigger_data.space == Some(*space) {
                *on_space_amount
            } else {
                *other_amount
            };
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => EffectResult::Resolved,
        // E138: queued by the engine's post-work AfterCardPlay scan; the
        // generic resolve path must not queue a second decision.
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_on_play: {effect:?}"
            ))
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_after_worker(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::AfterWorkerSpaceAddUnderCrop => {
            ctx.player
                .under_crop_overlay
                .apply_a113_on_lesson(&ctx.player.farm);
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_after_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { good, amount } => {
            handle_after_worker_gain_if_pre_harvest_revealed(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerRoundGatedGain { rule } => {
            let grant = rule
                .selected_gain(rule.trigger_space, round_now, trigger_data.worker_gain)
                .ok_or("no matching worker gain for this round")?;
            gain_good(ctx, grant.good, grant.amount)?
        }
        CardEffect::AfterWorkerChoiceGain { space, options } => {
            handle_after_worker_choice_gain(ctx, space, options, trigger_data)?
        }
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
        CardEffect::AfterWorkerGainBundle { goods, .. } => {
            crate::cards::gain_worker_goods(ctx.player, goods)?;
            let grain = goods
                .iter()
                .filter(|(good, _)| *good == Good::Grain)
                .map(|(_, amount)| *amount)
                .sum();
            settle_grain_receipt(
                ctx.player,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            good,
            amount,
        } => handle_after_worker_gain_if_used(
            ctx,
            player,
            space,
            required_space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { good, amount } => {
            handle_after_worker_gain_same_good_accumulation(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerGainPerNewAnimal {
            spaces,
            animal,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced
                && trigger_data.space.is_some_and(|s| spaces.contains(&s))
            {
                if let Some(prev) = trigger_data.previous_player.as_ref() {
                    let gained = ctx
                        .player
                        .animal_count(*animal)
                        .saturating_sub(prev.animal_count(*animal));
                    if gained > 0 {
                        let total = gained.saturating_mul(*amount);
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(total));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
            space,
            inspected_space,
            min_accumulated,
            max_accumulated,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced && trigger_data.space == Some(*space) {
                if let Some(accums) = ctx.accumulations.as_deref() {
                    let count = accums.get(inspected_space).copied().unwrap_or(0);
                    let min_ok = min_accumulated.is_none_or(|m| count >= m);
                    let max_ok = max_accumulated.is_none_or(|m| count <= m);
                    if min_ok && max_ok {
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(*amount));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, good } => {
            handle_after_worker_gain_other_accumulation_food(
                ctx,
                player,
                space,
                good,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
            sheep_market,
            reed_bank,
        } => handle_after_worker_optional_take_other_accumulation(
            ctx,
            card_id,
            sheep_market,
            reed_bank,
            trigger_data,
        )?,
        // A082 労働証明書: after any action-space use, optionally take one
        // building resource from a 4+ building-resource accumulation space.
        CardEffect::AfterWorkerOptionalTakeBuildingResource {
            min_building_resources,
        } => handle_after_worker_optional_take_building_resource(
            ctx,
            card_id,
            *min_building_resources,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalBundleGain {
            space,
            owner_goods,
            others_good,
            others_amount,
        } => handle_after_worker_optional_bundle_gain(
            ctx,
            player,
            card_id,
            space,
            owner_goods,
            others_good,
            *others_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainAnimal {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
        CardEffect::AfterWorkerSpendPlowField {
            space,
            good,
            amount,
            plow,
        } => handle_after_worker_spend_plow_field(ctx, space, good, *amount, *plow, trigger_data)?,
        // A164 柴刈り: after using a wood accumulation space, optionally pay
        // wood for an animal; the paid wood returns to the space at resolution.
        CardEffect::AfterWorkerSpendAnimalExchange {
            space,
            give,
            give_amount,
            animal,
            animal_amount,
        } => handle_after_worker_spend_animal_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            animal,
            *animal_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerScheduleFood { space, rounds } => {
            handle_after_worker_schedule_food(ctx, space, *rounds, trigger_data)?
        }
        CardEffect::AfterWorkerOptionalBuyBuildingResource {
            spaces,
            wood_clay_reed_food_cost,
            stone_food_cost,
        } => handle_after_worker_optional_buy_building_resource(
            ctx,
            card_id,
            spaces,
            *wood_clay_reed_food_cost,
            *stone_food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty {
            min_round,
            bonus_point_delta,
        } => handle_after_worker_optional_family_growth_for_penalty(
            ctx,
            card_id,
            *min_round,
            *bonus_point_delta,
        )?,
        CardEffect::AfterWorkerOptionalBuySpecificAnimal {
            space,
            animal,
            food_cost,
        } => {
            let options = worker::fixed_animal_purchase_options(
                ctx.player,
                *animal,
                *food_cost,
                ctx.card_set,
            );
            if trigger_data.space != Some(*space) || options.is_empty() {
                EffectResult::Resolved
            } else {
                let payload = serde_json::json!({
                    "type": "b166_cattle_purchase", "cost": food_cost, "options": options,
                });
                let kind = PendingKind::Custom {
                    source_card: card_id.to_owned(),
                    payload: payload.clone(),
                };
                EffectResult::Pending(Box::new(PendingDecision::new(
                    0,
                    ctx.card_owner,
                    kind,
                    String::new(),
                    payload,
                )))
            }
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
            space,
            sheep_food,
            boar_food,
            cattle_food,
        } => handle_after_worker_optional_buy_animal_from_table(
            ctx,
            card_id,
            space,
            *sheep_food,
            *boar_food,
            *cattle_food,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainPerAnimal { space, good, per } => {
            handle_after_worker_gain_per_animal(ctx, space, good, *per, trigger_data)?
        }
        CardEffect::AfterWorkerPayToScheduleFood {
            space,
            pay_good,
            pay_amount,
            rounds,
        } => handle_after_worker_pay_to_schedule_food(
            ctx,
            space,
            pay_good,
            *pay_amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalExchange {
            space,
            give,
            give_amount,
            receive,
            receive_amount,
        } => handle_after_worker_optional_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            receive,
            *receive_amount,
            trigger_data,
        )?,
        // B147 緑衣の狩人
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
            space,
            pay_good,
            pay_amount,
            animal,
            amount,
        } => handle_after_worker_optional_pay_good_gain_animal(
            ctx,
            card_id,
            space,
            pay_good,
            *pay_amount,
            animal,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalMultiExchange {
            space,
            give,
            give_amount,
            gains,
        } => handle_after_worker_optional_multi_exchange(
            ctx,
            space,
            give,
            *give_amount,
            gains,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
            space,
            give,
            give_amount,
            food_per_person,
            bonus_good,
            bonus_amount,
        } => handle_after_worker_optional_pay_for_food_per_person_and_good(
            ctx,
            space,
            give,
            *give_amount,
            *food_per_person,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        // A015 大工の手斧
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces,
            min_wood,
            wood_cost,
        } => handle_after_worker_space_build_stable(
            ctx,
            spaces,
            *min_wood,
            *wood_cost,
            trigger_data,
        )?,
        // C090/C091/D090 (PR #809): optional extra plow on repeated use.
        CardEffect::AfterWorkerSpaceOptionalPlow {
            spaces,
            amount,
            cost,
            first_person_only,
        } => handle_after_worker_space_optional_plow(
            ctx,
            card_id,
            spaces,
            *amount,
            *cost,
            *first_person_only,
            trigger_data,
        )?,
        // D112 若い農夫 (PR #809): grant a sow action on Major Improvement use.
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { space } => {
            handle_after_worker_space_grant_sow_on_space(ctx, *space, trigger_data)?
        }
        // A018 車輪鋤
        CardEffect::AfterWorkerSpacePlowFields { spaces, amount } => {
            handle_after_worker_space_plow_fields(ctx, spaces, *amount, trigger_data)?
        }
        // A021 家族向け住宅
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
            handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
        }
        // A023 採石事業所
        CardEffect::AfterWorkerSpaceImprovementAction {
            spaces,
            must_spend_stone,
        } => handle_after_worker_space_improvement_action(
            ctx,
            spaces,
            *must_spend_stone,
            trigger_data,
        )?,
        // A024 脱穀板
        CardEffect::AfterWorkerSpaceBakeBread { spaces } => {
            handle_after_worker_space_bake_bread(ctx, card_id, spaces, trigger_data)?
        }
        // A072 石灰肥料: one extra of each planted field's own crop per
        // Quarry accumulation-space use.
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { spaces } => {
            handle_after_worker_space_add_crop_to_single_crop_type_fields(
                ctx,
                spaces,
                trigger_data,
            )?
        }
        // A095 釣り師
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space, max_food } => {
            handle_after_worker_accumulation_at_most_grant_improvement_action(
                ctx,
                *space,
                *max_food,
                trigger_data,
            )?
        }
        // A115 森林官
        CardEffect::AfterWorkerSpaceSowOneField { spaces } => {
            handle_after_worker_space_sow_one_field(ctx, spaces, trigger_data)?
        }
        // E115 種の下僕
        CardEffect::GrantActionAfterSpace {
            spaces,
            action,
            optional,
        } => {
            handle_grant_action_after_space(ctx, card_id, spaces, *action, *optional, trigger_data)?
        }
        // A073 農業用肥料: grant one extra Sow action when the single
        // action converted enough previously-unused farmyard spaces.
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { min_spaces } => {
            handle_a073_sow_grant_if_farmyard_spaces_converted(
                ctx,
                card_id,
                *min_spaces,
                trigger_data,
            )?
        }
        // E015 釘入れかご
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { spaces } => {
            handle_after_worker_space_place_stone_build_fences(ctx, card_id, spaces, trigger_data)?
        }
        // B015 工作台
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
            spaces,
            free_fence_segments,
        } => handle_after_worker_space_build_pasture_from_gained_wood(
            ctx,
            card_id,
            spaces,
            *free_fence_segments,
            trigger_data,
        )?,
        // B026 耕地の垣根
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { space } => {
            handle_after_worker_space_build_fences_replacement(ctx, card_id, *space, trigger_data)?
        }
        // B028 林学教育
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces } => {
            handle_after_worker_space_place_wood_play_occupation(
                ctx,
                card_id,
                spaces,
                trigger_data,
            )?
        }
        // A149 塗装美術家: grant the discounted extra Build Rooms action.
        CardEffect::AfterWorkerSpaceBuildRooms {
            space,
            reed_discount_per_room,
        } => handle_after_worker_space_build_rooms(
            ctx,
            space,
            *reed_discount_per_room,
            trigger_data,
        )?,
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::AfterWorkerGainIfOwnsAnimal {
            space,
            animal,
            good,
            amount,
        } => handle_after_worker_gain_if_owns_animal(
            ctx,
            player,
            space,
            animal,
            good,
            *amount,
            trigger_data,
        )?,
        // A107 待ち構え / A163 熟練建築家: worker-ordinal tier on an
        // accumulation space.
        CardEffect::AfterWorkerOrdinalAccumulationGain { matcher, tiers } => {
            handle_after_worker_ordinal_accumulation_gain(ctx, matcher, tiers, trigger_data)?
        }
        // A146/B162/D140/D143/D146/E055: pre-placement accumulation
        // count tiers.
        CardEffect::AfterWorkerAccumulationCountGain {
            matcher,
            mode,
            tiers,
            bonus_same_good,
        } => handle_after_worker_accumulation_count_gain(
            ctx,
            matcher,
            *mode,
            tiers,
            *bonus_same_good,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
            if let Some(tier) = trigger_data
                .space
                .zip(ctx.previous_accumulations)
                .and_then(|(space, prior)| tiers.iter().find(|tier| tier.matches(space, prior)))
            {
                grant_goods(ctx, &[(tier.reward_good, tier.reward_amount)])?;
            }
            EffectResult::Resolved
        }
        // B161 軟弱者: unused >= min accumulation exists.
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { min, gains } => {
            handle_after_worker_unused_accumulation_at_least_gain(ctx, *min, gains, trigger_data)?
        }
        // D165 猪追い: resolved in engine.rs using BoardLayout::revised_2016 + used_by_player.
        // C081 資源拠点: resolved by the engine's dedicated after-worker scan
        // (`dispatch_after_any_take_card_stacks`); the generic after-worker
        // resolver only no-ops it.
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterAnyTakeGainFromCardStack { .. } => EffectResult::Resolved,
        // D164 ペット育成人: market use with an empty home afterwards.
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal_if_home_empty(
            ctx,
            space,
            *animal,
            *amount,
            trigger_data,
        )?,
        // C058 木彫: wood-space use with own wood stock at most N.
        CardEffect::AfterWorkerGainIfStockAtMost {
            matcher,
            good,
            max,
            gains,
        } => handle_after_worker_gain_if_stock_at_most(
            ctx,
            matcher,
            *good,
            *max,
            gains,
            trigger_data,
        )?,
        // E059 刃付き櫛: food per animal standing on the sheep market.
        CardEffect::AfterWorkerGainPerMarketAnimal {
            space,
            market,
            good,
            amount,
            cap,
        } => handle_after_worker_gain_per_market_animal(
            ctx,
            space,
            market,
            *good,
            *amount,
            *cap,
            trigger_data,
        )?,
        // E067 穀物袋: grain per owned baking improvement.
        CardEffect::AfterWorkerGainPerBakingImprovement {
            space,
            good,
            amount,
        } => handle_after_worker_gain_per_baking_improvement(
            ctx,
            space,
            *good,
            *amount,
            trigger_data,
        )?,
        // A068 アスパラガスの贈り物: the fence-count condition needs the
        // round and the number of fences built by this action, both
        // available here through the pre-action snapshot.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { good, amount, .. } => {
            handle_after_worker_gain_if_fences_at_least_round(ctx, good, *amount, trigger_data)?
        }
        // A052 手投げ斧: Forest/Copse/Grove use + pig_market accumulation
        // >= min -> gain.
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space,
            accumulation,
            min,
            good,
            amount,
        } => handle_after_worker_gain_if_animal_accumulation_at_least(
            ctx,
            player,
            space,
            accumulation,
            *min,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces,
            targets,
            payloads,
        } => handle_after_worker_space_place_on_round_spaces(
            ctx,
            card_id,
            spaces,
            targets,
            payloads,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainInRounds {
            spaces,
            rounds,
            goods,
            points,
        } => handle_after_worker_gain_in_rounds(ctx, spaces, rounds, goods, *points, trigger_data)?,
        CardEffect::AfterWorkerPlaceOnCard {
            space,
            good,
            amount,
        } => handle_after_worker_place_on_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainFromCard {
            space,
            good,
            amount,
        } => handle_after_worker_gain_from_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPlowExtraFromCard { space, max } => {
            handle_after_worker_plow_extra_from_card(
                ctx,
                player,
                card_id,
                *space,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => {
            let animal = match ctx.player.house {
                House::Wood => Animal::Sheep,
                House::Clay => Animal::Boar,
                House::Stone => Animal::Cattle,
            };
            let plan = auto_animal_plan(ctx.player, animal, 1);
            let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
                source_card: card_id.to_string(),
                animal,
                amount: 1,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "auto_plan": plan }),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
        // E140 荷馬車の運転手: food per building resource taken from a
        // building-resource accumulation space, one round only. Both the
        // phase-scan and chosen-order routes reach this single arm, so the
        // >=2-triggerable fallback path behaves identically.
        CardEffect::AfterWorkerGainPerBuildingResourceTaken {
            amount_per_resource,
        } => handle_after_worker_gain_per_building_resource_taken(
            ctx,
            *amount_per_resource,
            card_id,
            trigger_data,
            round_now,
        )?,
        // B146 イリュージョニスト: `decide_hand_discard` answers the optional
        // cost, so this effect never pauses the chain.
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount } => {
            resolve_discard_for_building_resource(ctx, *amount, trigger_data, decide_hand_discard)?
        }
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_after_worker: {effect:?}"
            ))
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_build_and_card_hooks(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    Ok(match effect {
        // Never fires via the generic phase scan (see
        // effect_condition_holds); dispatch_play's after-play scan owns it.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's after-play
        // scan for improvements owns it.
        CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's
        // occupation-play scan owns the B025 bake grant (PendingKind::BakeBread).
        CardEffect::AfterOccupationBakeBread => EffectResult::Resolved,
        // D126 畑の耕作者: the stack lives in `PublicState::card_stacks` and is
        // created by the engine's play executor, so the dispatcher resolves it
        // as a no-op (never a double creation). C081 資源拠点's multiset
        // sibling behaves identically.
        CardEffect::CardStackLoad { .. } | CardEffect::CardStackLoadMultiset { .. } => {
            EffectResult::Resolved
        }
        CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. } => EffectResult::Resolved,
        CardEffect::Prerequisite { rule } => {
            handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
        }
        CardEffect::PlayCost { .. } => EffectResult::Resolved,
        CardEffect::BeforeWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_before_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { good, amount } => {
            handle_before_worker_gain_if_most_recent(ctx, good, *amount, trigger_data)?
        }
        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
            options,
            bonus_good,
            bonus_amount,
        } => handle_before_worker_choice_and_gain_if_most_recent(
            ctx,
            options,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        CardEffect::AfterBuildRoomOptionalFamilyGrowth {
            wood_cost,
            grain_cost,
        } => handle_after_build_room_optional_family_growth(ctx, card_id, *wood_cost, *grain_cost)?,
        CardEffect::AfterRoomBuildGain {
            house,
            good,
            amount,
        } => {
            if let Some(previous) = &trigger_data.previous_player {
                award_room_build_gain(previous, ctx.player, *house, *good, *amount)?;
            }
            EffectResult::Resolved
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
        }
        // B168 牧畜の達人 (Pasture Master): 1 extra animal of the species
        // kept in each stabled pasture after each renovation.
        CardEffect::AfterRenovationGainPerStabledPasture {
            animals_per_pasture,
        } => handle_after_renovation_gain_per_stabled_pasture(
            ctx,
            *animals_per_pasture,
            trigger_data,
        )?,
        // B076 天井: the owner's next renovation removes this card's
        // remaining round-space deliveries.
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {
            handle_after_renovation_cancel_own_round_space_deliveries(ctx, card_id, trigger_data)?
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { targets, payloads } => {
            if let Some(pattern) = crate::model::RoundSpacePayloads::from_slice(payloads) {
                crate::model::schedule_round_space_deliveries(
                    ctx.player, ctx.round, card_id, targets, &pattern,
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces_repeating(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => {
            let current = ctx.round;
            for offset in 1..=*rounds {
                ctx.player.schedule_round_space_delivery(
                    current + offset,
                    card_id,
                    crate::model::RoundSpacePayload::Good {
                        good: *good,
                        amount: *amount,
                    },
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationInRounds {
            rounds,
            house,
            goods,
            points,
            once_per_game,
        } => handle_after_renovation_in_rounds(
            ctx,
            card_id,
            rounds,
            *house,
            goods,
            *points,
            *once_per_game,
            trigger_data,
        )?,
        // B016 解体ハンマー (Mining Hammer): optional wood-0 stable
        // after each renovation, decided through a PendingDecision
        // (or declined when this dispatch cannot carry a decision).
        CardEffect::AfterRenovationBuildStable { free_stables } => {
            handle_after_renovation_build_stable(ctx, *free_stables, trigger_data, card_id)?
        }
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
            min_round,
            max_round,
            food,
            points,
        } => handle_after_renovation_food_and_points_if_round_in_range(
            ctx,
            *min_round,
            *max_round,
            *food,
            *points,
            trigger_data,
        )?,
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
        CardEffect::WorkPhaseStartOptionalExchange {
            give,
            give_amount,
            receive,
            require_good,
            require_amount,
        } => handle_work_phase_start_optional_exchange(
            ctx,
            *give,
            *give_amount,
            receive,
            *require_good,
            *require_amount,
        )?,
        CardEffect::WorkPhaseStartGain {
            good,
            amount,
            house,
            rooms,
        } => handle_work_phase_start_gain(ctx, *good, *amount, house, rooms)?,
        CardEffect::WorkPhaseStartGainPointsIfResources {
            required_goods,
            points,
        } => handle_work_phase_start_gain_points_if_resources(ctx, required_goods, *points)?,
        CardEffect::AfterRenovationRestockCard { good, refill_to } => {
            handle_after_renovation_restock_card(ctx, player, card_id, good, *refill_to)?
        }
        CardEffect::CardEmptyTrigger { good, effect } => {
            handle_card_empty_trigger(ctx, player, card_id, good, effect, trigger_data)?
        }
        CardEffect::CardThresholdTrigger {
            good,
            threshold,
            effect,
        } => handle_card_threshold_trigger(
            ctx,
            player,
            card_id,
            good,
            *threshold,
            effect,
            trigger_data,
        )?,
        CardEffect::BuildFenceFreeFromCard { max } => {
            handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
        }
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
        CardEffect::AfterMajorImprovementPlaceOnCard { good, amount } => {
            handle_after_major_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterCraftMajorImprovementPlayOccupations {
            improvements,
            max_count,
        } => handle_after_craft_major_improvement_play_occupations(
            ctx,
            player,
            card_id,
            improvements,
            *max_count,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnCard { good, amount } => {
            handle_after_room_build_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => EffectResult::Resolved,
        // D080 レンガハンマー (AfterImprovementGainIfPrintedCost): the owner's
        // minor play is settled by `dispatch_play`'s after-play scan and the
        // owner's major build by
        // `engine::grant_after_improvement_printed_cost_gain`, so the phase
        // scan resolves as a no-op (never a second grant).
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => EffectResult::Resolved,
        CardEffect::AfterImprovementGain { good, amount, .. } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let p = &mut ctx.player;
                let next = p
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                p.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::AfterImprovementChooseGain { options } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let kind = crate::pending::PendingKind::ChooseGain {
                    source_card: card_id.to_string(),
                    options: options
                        .iter()
                        .map(|&(good, amount)| crate::pending::GainOption { good, amount })
                        .collect(),
                };
                let decision = crate::pending::PendingDecision::new(
                    0,
                    player,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                );
                EffectResult::Pending(Box::new(decision))
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
            handle_after_fence_build_stable(ctx, card_id, *amount, *wood_cost, trigger_data)?
        }
        CardEffect::AfterFenceBuildExchange {
            wood_amount,
            fence_amount,
            food_amount,
            points,
        } => handle_after_fence_build_exchange(
            ctx,
            card_id,
            *wood_amount,
            *fence_amount,
            *food_amount,
            *points,
            trigger_data,
        )?,
        CardEffect::AfterFencePlaceSheepOnLargePasture { min_spaces, amount } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_cells: std::collections::BTreeSet<usize> = prev
                    .pastures
                    .iter()
                    .flat_map(|p| p.cells.iter().copied())
                    .collect();
                for idx in 0..ctx.player.pastures.len() {
                    let matches = crate::fence_and_stable_triggers::is_newly_created_pasture(
                        &ctx.player.pastures[idx].cells,
                        &prev_cells,
                        *min_spaces as usize,
                    );
                    if matches
                        && (ctx.player.pastures[idx].animal.is_none()
                            || ctx.player.pastures[idx].animal == Some(Animal::Sheep))
                    {
                        let cap = ctx.player.pasture_capacity(&ctx.player.pastures[idx]);
                        let cur = ctx.player.pastures[idx].quantity;
                        let add = (*amount).min(cap.saturating_sub(cur));
                        if add > 0 {
                            ctx.player.pastures[idx].animal = Some(Animal::Sheep);
                            ctx.player.pastures[idx].quantity = cur + add;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterFenceNewPastureGain { good, amount } => {
            grant_goods_and_points(ctx.player, &[(*good, *amount)], 0)?;
            EffectResult::Resolved
        }
        CardEffect::AfterOccupationPlayOrderReward { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
            "internal error: unexpected effect routed to resolve_build_and_card_hooks: {effect:?}"
        ))
        }
    })
}

/// A131 工芸指南 (Craft Teacher): after the owner builds one of the printed
/// 家具製作所 (Joinery) / 製陶所 (Pottery) / カゴ製作所 (Basketmaker's
/// Workshop) major improvements, offer up to `max_count` (2) cost-free
/// occupation plays through
/// `PendingKind::AfterCraftImprovementPlayOccupation`. The printed
/// 「〜出せる」 is optional, so the offer only opens when the dispatch can
/// represent a pause and at least one hand occupation is actually playable
/// at fee 0 (the B028 offer gate: E115's `can_perform` check applied to the
/// fee-0 occupation play — an occupation whose printed prerequisites are
/// unmet cannot be played even for free, so opening the offer for it would
/// only surface a rejected resolution). When the dispatch cannot represent
/// a pause (one-shot headless apply) the optional effect resolves without a
/// decision instead of forcing the auto-decline round-trip through the
/// post-work pause machinery; a decline is a no-op either way, and
/// interactive callers (pause permitted) still pause for the owner's
/// accept/decline. The headless default in
/// `PendingKind::default_resolution` declines, so both paths agree.
#[allow(clippy::too_many_arguments)]
fn handle_after_craft_major_improvement_play_occupations(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    improvements: &[crate::model::Improvement],
    max_count: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || max_count == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some(built) = trigger_data.improvement else {
        return Ok(EffectResult::Resolved);
    };
    if !improvements.contains(&built) {
        return Ok(EffectResult::Resolved);
    }
    // The context mirrors the canonical payment path
    // (`pay_for_card_play_with_cost_option`): the dispatch round, the
    // dispatcher's used-spaces snapshot and the owner's card counters, at
    // extra food 0 (the printed occupation-cost waiver).
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player_ref: &crate::model::Player = ctx.player;
    let card_set: &CardSet = ctx.card_set;
    let can_play = ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
        hand.iter().any(|held| {
            card_set.definition(held).is_some_and(|card| {
                card.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play_in_context(
                        card_set,
                        card,
                        player_ref,
                        play_context,
                        0,
                    )
            })
        })
    });
    if !can_play || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = PendingKind::AfterCraftImprovementPlayOccupation {
        source_card: card_id.to_owned(),
        plays_remaining: max_count,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "improvement": built.id(),
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

#[allow(clippy::too_many_arguments)]
fn resolve_misc_effects(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        // B081 手引き車: applied by the dedicated pass in
        // `dispatch_work_phase_start_with_accumulations` (needs
        // `space_extra_goods`); the generic handler is intentionally a no-op.
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => EffectResult::Resolved,
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => {
            let points = special_food_points(ctx, card_id, trigger_data);
            if points > 0 {
                ctx.player.bonus_points = ctx
                    .player
                    .bonus_points
                    .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
                    .ok_or("bonus points overflow")?;
                ctx.card_uses_game.insert(card_id.to_owned(), 1);
            }
            EffectResult::Resolved
        }
        CardEffect::Passive { rule } => handle_passive(ctx, player, card_id, rule)?,
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => EffectResult::Resolved,
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { food_cost } => {
            handle_after_animal_market_optional_buy_same_animal(
                ctx,
                card_id,
                *food_cost,
                trigger_data,
            )?
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal,
            threshold,
            points,
            food,
        } => handle_after_animal_acquisition_bonus_points(
            ctx, card_id, *animal, *threshold, *points, *food,
        )?,
        CardEffect::AfterImprovementGainPrintedCost => {
            handle_after_improvement_printed_cost_gain(ctx, player, trigger_data)?
        }
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::EndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AllPlayerEndGameBonus { .. } => {
            // Scoring is handled separately in standings_with_cards; no
            // runtime effect.
            EffectResult::Resolved
        }
        // Preserve the existing chosen-order executor's no-op cases.
        CardEffect::PlaceClayOnUnusedFarmyard
        | CardEffect::AfterWorkerBonusPoints { .. }
        | CardEffect::OpenAirFarmer
            if route == ResolutionRoute::ChosenOrder =>
        {
            EffectResult::Resolved
        }
        CardEffect::PlaceClayOnUnusedFarmyard => handle_place_clay_on_unused_farmyard(ctx)?,
        CardEffect::FreePlayRoundOneLaborStart => {
            // E096 長老: the free round-1 labour-start play timing is not
            // expressible in the current action vocabulary; the card counts
            // as an occupation and has no further runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerBonusPoints { space, amount } => {
            handle_after_worker_bonus_points(ctx, *space, *amount, trigger_data)?
        }
        CardEffect::OpenAirFarmer => handle_open_air_farmer(ctx)?,
        CardEffect::PostPlayPassLeft => {
            // Zone move executed by the engine play arm, not here.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good,
            than,
            gain,
            amount,
        } => handle_after_work_phase_gain_if_resource_greater_than(ctx, good, than, gain, *amount)?,
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        // A035 水泳教室: the per-newborn bonus is applied by the
        // returning-home phase machinery itself (returning_home.rs), so the
        // generic dispatcher treats it as already resolved.
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        // A029 ビールベンチ: the optional payment is scheduled and resolved by
        // the returning-home RoundEnd machinery, never by the generic
        // dispatcher.
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        // D097 無心する学生: scheduled and executed by the AfterReturningHome
        // machinery, never by the generic dispatcher.
        | CardEffect::HarvestStartFreeOccupation
        // C092 秋の母: scheduled and executed by the AfterReturningHome
        // machinery, never by the generic dispatcher.
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => EffectResult::Resolved,
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
            spaces,
            good,
            amount,
        } => handle_end_of_work_phase_gain_if_spaces_occupied(
            ctx,
            spaces,
            good,
            *amount,
            trigger_data,
        )?,
        // E026 日時計: the printed 「種をまく」 offer is an optional player
        // choice. The work-phase-end dispatcher cannot represent a pause
        // (see `dispatch_work_phase_end`), and the pending-decision
        // mechanism for end-of-work-phase offers is tracked in Issue #2168 /
        // #2171 (E026 wiring: Issue #2700). Until that lands, the offer
        // resolves as the printed decline (「～ことができる」 permits doing
        // nothing). The round gate (rounds 7 and 9 ONLY) is enforced in
        // `conditions::farm_and_other_condition_holds`, so this arm is only
        // reached on allowed rounds. Ported from PR #919's chapter where the
        // same arm is the explicit `TODO: Implement
        // handle_end_of_work_phase_grant_sow` stub.
        CardEffect::WorkPhaseEndOfferSow { .. } => EffectResult::Resolved,
        CardEffect::SpecialBreed {
            grain,
            allow_field_grain,
        } => handle_special_breed(ctx, *grain, *allow_field_grain, trigger_data)?,
        CardEffect::NonHarvestRoundEndChooseExchange { options } => {
            handle_non_harvest_round_end_choose_exchange(ctx, options, trigger_data)?
        }
        CardEffect::NonHarvestRoundEndBakeBread => {
            handle_non_harvest_round_end_bake_bread(ctx, trigger_data)?
        }
        // A070 掘り取り機: the condition scan
        // (`round_phase_condition_holds`) already gated the non-harvest
        // round end and the planted-vegetable source; the handler only
        // lifts via the shared card helper.
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
            handle_non_harvest_round_end_move_field_vegetable_to_supply(ctx, trigger_data)?
        }
        CardEffect::NonHarvestRoundEndFoodDebt => {
            if ctx.player.supply.food > 0 {
                ctx.player.supply.pay(Good::Food, 1)?;
            } else {
                ctx.player.begging = ctx
                    .player
                    .begging
                    .checked_add(1)
                    .ok_or("begging marker overflow")?;
            }
            EffectResult::Resolved
        }
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
            handle_non_harvest_round_end_take_vegetable_from_field_exchange(ctx, trigger_data)?
        }
        // B139 森林科学者: the condition scan (effect_condition_holds) already
        // gated the round-end site and the empty-board-wood check, so the
        // handler only picks the printed tier for the round and grants it.
        CardEffect::RoundEndGainIfBoardWoodEmpty {
            food_rounds_1_4,
            food_round_5_plus,
        } => handle_round_end_gain_if_board_wood_empty(ctx, *food_rounds_1_4, *food_round_5_plus)?,
        // D079 Carrot Museum: the condition scan (effect_condition_holds)
        // already gated the round-end site and the printed round set, so
        // the handler only reads the scaled field/supply counts.
        CardEffect::RoundEndGainFromVegetables { .. } => {
            handle_round_end_gain_from_vegetables(ctx)?
        }
        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
            handle_after_fireplace_upgrade_gain(ctx, *wood, *vegetable, trigger_data)?
        }
        CardEffect::EndGameScoreFromCard {
            good,
            exclude_counts,
            points_per,
        } => handle_end_game_score_from_card(
            ctx,
            player,
            card_id,
            good,
            exclude_counts,
            *points_per,
        )?,
        CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
        CardEffect::SpendResource {
            trigger: spec,
            options,
            optional,
        } => handle_spend_resource(ctx, card_id, spec, options, *optional, trigger_data)?,
        CardEffect::AfterAnyWorkerPlaceOnCard {
            good,
            amount,
            until_round,
        } => handle_after_any_worker_place_on_card(
            ctx,
            player,
            card_id,
            good,
            *amount,
            *until_round,
            trigger_data,
        )?,
        CardEffect::MajorImprovementFreeFromCard { food_amount } => {
            handle_major_improvement_free_from_card(
                ctx,
                player,
                card_id,
                *food_amount,
                trigger_data,
            )?
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
            handle_before_cooking_improvement_move_from_card(
                ctx,
                player,
                card_id,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } => {
            handle_after_any_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => {
            if let (EventKind::WorkerPlaced, Some(previous)) =
                (trigger_data.site, trigger_data.previous_player.as_ref())
            {
                ctx.player
                    .award_stable_build_round_good(previous, ctx.round, card_id, effect);
            }
            EffectResult::Resolved
        }
        // B027 工具箱 (Toolbox): the post-turn workshop build offer opens as
        // an optional decision (the B026/E015 decision-creation shape).
        CardEffect::AfterTurnBuildWorkshopGrant => {
            handle_after_turn_build_workshop_grant(ctx, card_id, trigger_data)?
        }
        // D027 再教育 (Retraining): the post-renovation-turn swap offer
        // opens as an optional decision (the B027 decision-creation shape).
        CardEffect::AfterTurnRetrainingSwapOffer => {
            handle_after_turn_retraining_swap_offer(ctx, card_id, trigger_data)?
        }
        // A048 削り馬 (Shaving Horse): mandatory exchange at 7+ wood, optional
        // decision at 5..=6 wood.
        CardEffect::AfterWoodDepositThresholdExchange => {
            handle_after_wood_deposit_threshold_exchange(ctx, card_id, trigger_data)?
        }
        CardEffect::AfterStableBuiltGainFood {
            amount,
            last_stable_amount,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                let mut food = 0u32;
                for ord in (prev_s + 1)..=post_s {
                    food += if ord == 4 {
                        *last_stable_amount
                    } else {
                        *amount
                    };
                }
                if food > 0 {
                    grant_goods_and_points(ctx.player, &[(Good::Food, food)], 0)?;
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal { animal, amount, .. } => {
            let plan = auto_animal_plan(ctx.player, *animal, *amount);
            crate::engine::place_animals(ctx.player, &plan, *amount, &ctx.card_set.definitions)?;
            EffectResult::Resolved
        }
        CardEffect::AfterStableOrdinalGain {
            good_rewards,
            animal_rewards,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                for ord in (prev_s + 1)..=post_s {
                    for &(o, good, amt) in good_rewards {
                        if o == ord && amt > 0 {
                            gain_good(ctx, good, amt)?;
                        }
                    }
                    for &(o, animal, amt) in animal_rewards {
                        if o == ord && amt > 0 {
                            let plan = auto_animal_plan(ctx.player, animal, amt);
                            crate::engine::place_animals(
                                ctx.player,
                                &plan,
                                amt,
                                &ctx.card_set.definitions,
                            )?;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::CardActionSpace { .. } => {
            // Registration is an engine post-play hook with access to the
            // owner and public occupancy state. It is not an on-play reward.
            EffectResult::Resolved
        }
        CardEffect::HardCluster2Card { kind } => {
            crate::hard_cluster_2_ops::on_play(ctx.player, round_now, card_id, *kind)?;
            EffectResult::Resolved
        }
        CardEffect::OtherPlayerReactionCard { .. } => EffectResult::Resolved,
        // A142 is collected once across all seats by the worker dispatcher.
        // Resolving it here too would duplicate the owner's own Reed Bank take.
        CardEffect::OtherPlayerInterruptCard { .. } => EffectResult::Resolved,
        CardEffect::Anytime(_) => EffectResult::Resolved,
        CardEffect::SkipNextHarvest => {
            ctx.player.c108_next_harvest_skip.arm();
            EffectResult::Resolved
        }
        CardEffect::NextHarvestFamilyGrowthWithRoom => {
            // C024: arm only; the harvest route consumes the flag at the
            // start of the next harvest (see harvest_fields).
            ctx.player.c024_next_harvest_family_growth = true;
            EffectResult::Resolved
        }
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_misc_effects: {effect:?}"
            ))
        }
    })
}
||||||| f072375ef

#[allow(clippy::too_many_arguments)]
fn resolve_on_play(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::OnPlayPlowUpTo { maximum, sites } => {
            let sites = sites
                .as_deref()
                .ok_or("choose the fields to plow, or decline")?;
            if sites.len() > usize::from(*maximum) {
                return Err("too many fields chosen".into());
            }
            for &site in sites {
                crate::engine::plow_at(ctx.player, site, true)?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGain { good, amount } => handle_on_play_gain(ctx, player, good, *amount)?,
        CardEffect::OnPlayGainBegging { amount } => handle_on_play_gain_begging(ctx, *amount)?,
        // A027 窯置き場: the granted fixed-cost build from the improvement
        // market; no market entry / unpayable cost is a clean no-op.
        CardEffect::OnPlayBuildMajorImprovement { options, cost } => {
            handle_on_play_build_major_improvement(ctx, options, cost)?
        }
        CardEffect::OnPlayGainChoice { options } => {
            if let Some((good, amount)) = options.first() {
                handle_on_play_gain(ctx, player, good, *amount)?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainPerStored {
            stored,
            divisor,
            good,
            amount,
        } => handle_on_play_gain_per_stored(ctx, player, stored, *divisor, good, *amount)?,
        CardEffect::OnPlayGainIfHouse {
            house,
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_house(ctx, player, house, *rooms, good, *amount)?,
        CardEffect::OnPlayGainIfRoomCount {
            rooms,
            good,
            amount,
        } => handle_on_play_gain_if_room_count(ctx, player, *rooms, good, *amount)?,
        CardEffect::OnPlayGainByEmptyFields { good, tiers } => {
            handle_on_play_gain_by_empty_fields(ctx, player, good, tiers)?
        }
        CardEffect::OnPlayGainByAnimalTiers {
            animal,
            good,
            tiers,
        } => {
            let amount = crate::cards::animal_threshold_gain(ctx.player, *animal, tiers);
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayExchange {
            give,
            receive,
            give_is_cost,
            optional,
            cap,
        } => handle_on_play_exchange(ctx, player, give, receive, *give_is_cost, *optional, *cap)?,
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds,
            good,
            amount,
        } => {
            handle_on_play_gain_if_remaining_rounds(ctx, player, *remaining_rounds, good, *amount)?
        }
        CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
            handle_on_play_gain_by_remaining_rounds(ctx, player, good, rows)?
        }
        CardEffect::OnPlayFirstOccupationImprovementBonus => {
            crate::cards::award_first_occupation_improvement_bonus(
                ctx.card_set,
                ctx.player,
                card_id,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayUnstartedStageBonus => {
            crate::cards::award_unstarted_stage_bonus(ctx.player, round_now)?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { rule } => {
            handle_on_play_register_board_space_occ_payment(ctx, rule)?
        }
        CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal {
            space,
            animal,
            add_amount,
            gain_grain,
            gain_food_per_animal,
        } => handle_on_play_add_animal_to_space_and_gain_per_space_animal(
            ctx,
            *space,
            *animal,
            *add_amount,
            *gain_grain,
            *gain_food_per_animal,
        )?,
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => {
            handle_before_final_harvest_take_board_building_resources(ctx)?
        }
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => {
            handle_work_phase_start_take_building_material_from_rich_space(ctx)?
        }
        CardEffect::StartRoundPlaceFoodAndPlayMinor { space, food_amount } => {
            handle_start_round_place_food_and_play_minor(ctx, *space, *food_amount)?
        }
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
            card_id,
            spaces,
            give_good,
            give_amount,
            place_on_space,
            place_only_if_min_players,
            is_extra_good,
            gain_goods,
            gain_animal,
            gain_bonus_points,
            plow_fields,
        } => handle_after_worker_space_return_or_place_exchange(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            *place_on_space,
            *place_only_if_min_players,
            *is_extra_good,
            gain_goods,
            *gain_animal,
            *gain_bonus_points,
            *plow_fields,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker {
            card_id,
            pair,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_on_other_and_extra_worker(
            ctx,
            card_id,
            *pair,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceAndBuildFences {
            card_id,
            spaces,
            give_good,
            give_amount,
        } => handle_after_worker_space_place_and_build_fences(
            ctx,
            card_id,
            spaces,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc {
            card_id,
            space,
            give_good,
            give_amount,
        } => handle_after_worker_forest_return_to_play_free_occ(
            ctx,
            card_id,
            *space,
            *give_good,
            *give_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial {
            card_id,
            min_on_space,
        } => handle_after_worker_any_space_take_building_material(
            ctx,
            card_id,
            *min_on_space,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairTakeOther { card_id, pair } => {
            handle_after_worker_pair_take_other(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::AfterWorkerAnimalSpaceLeaveOne {
            card_id,
            spaces,
            gain_food,
            gain_grain,
        } => handle_after_worker_animal_space_leave_one(
            ctx,
            card_id,
            spaces,
            *gain_food,
            *gain_grain,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPairMoveFoodGainCattle { card_id, pair } => {
            handle_after_worker_pair_move_food_gain_cattle(ctx, card_id, *pair, trigger_data)?
        }
        CardEffect::OnPlayPayAnimal { animal, amount } => {
            crate::field_sow_occ_ops::remove_animals_from_any_location(
                ctx.player, *animal, *amount,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
            handle_on_play_gain_per_improvement_played(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainPerCount {
            count_kind,
            good,
            amount,
        } => handle_on_play_gain_per_count(ctx, player, count_kind, good, *amount)?,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { good, amount } => {
            handle_on_play_gain_if_harvests_equal_occupations(
                ctx, player, good, *amount, round_now,
            )?
        }
        CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        } => handle_on_play_plow_field(ctx, *fields, *adjacent, *vegetable_only)?,
        CardEffect::OnPlayGainAnimal { animal, amount } => {
            handle_on_play_gain_animal(ctx, card_id, animal, *amount)?
        }
        // D007: effect_condition_holds selected the current round's
        // single exact-match row, so grant that row unconditionally.
        CardEffect::OnPlayGainIfRound { good, amount, .. }
        | CardEffect::OnPlayGainIfPlayerCount { good, amount, .. } => {
            handle_on_play_gain(ctx, player, good, *amount)?
        }
        CardEffect::OnPlayGainAmountEqualRound { good } => {
            handle_on_play_gain(ctx, player, good, u32::from(ctx.round))?
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => EffectResult::Resolved,
        // A001/C002/E001: free stable builds (A001: one-cell pasture
        // only); sites picked deterministically inside the handler.
        CardEffect::OnPlayBuildStable {
            amount,
            wood_cost,
            scope,
        } => {
            if ctx
                .card_set
                .definition(card_id)
                .is_some_and(crate::on_play_real_actions::is_shelter)
                && trigger_data
                    .space
                    .is_some_and(crate::on_play_real_actions::shelter_work_space)
            {
                // The ordinary worker path offers the choice after the card is in play.
                EffectResult::Resolved
            } else {
                handle_on_play_build_stable(ctx, player, *amount, *wood_cost, *scope)?
            }
        }
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip => EffectResult::Resolved,
        CardEffect::OnPlayRenovate {
            cost,
            optional,
            target_house,
        } => handle_on_play_renovate(ctx, *cost, *optional, *target_house)?,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
        CardEffect::OnPlayBuildPasture { spaces } => {
            handle_on_play_build_pasture(ctx, player, *spaces)?
        }
        // E094 預言者: the granted normal-cost fence action; no legal or
        // affordable site resolves as a clean no-op.
        CardEffect::OnPlayBuildFences => handle_on_play_build_fences(ctx)?,
        // C072 収穫祭計画: owned by `dispatch_play`'s dedicated scan (the
        // immediate field phase plus the pausing improvement grant cannot
        // run inside this Before-phase scan); dormant here so a stray
        // generic-scan reach resolves as a no-op instead of double-yielding.
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => EffectResult::Resolved,
        // C135/E136: highest unstarted-rounds tier grants the resource and,
        // when configured, free pasture fences.
        CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces,
        } => handle_on_play_unstarted_rounds_wood_and_fence(
            ctx,
            player,
            good,
            thresholds,
            *fence_spaces,
        )?,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } if card_id == "A003" => {
            EffectResult::Resolved
        }
        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
            handle_on_play_draw_play_or_pass_occupation(ctx, player, *food_cost, player_count)?
        }
        CardEffect::OnPlayGainByHandOccupationCount { bands } => {
            handle_on_play_gain_by_hand_occupation_count(ctx, player, bands)?
        }
        CardEffect::OnPlayExchangeGain {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            if card_id == "C057" {
                // C057 Crudite's purchase is optional and offered once by the
                // interruptible post-play scan (`post_play_offer`); paying it
                // unconditionally here would deny the printed decline.
                EffectResult::Resolved
            } else {
                handle_on_play_exchange_gain(
                    ctx,
                    player,
                    give,
                    *give_amount,
                    receive,
                    *receive_amount,
                )?
            }
        }
        CardEffect::OnPlayGainOrExchangeAnimal {
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
        } => handle_on_play_gain_or_exchange_animal(
            ctx,
            player,
            gain_good,
            *gain_amount,
            pay_good,
            *pay_amount,
            animal,
        )?,
        CardEffect::OnPlayGainEachWithAtLeast {
            goods,
            threshold,
            amount,
        } => handle_on_play_gain_each_with_at_least(ctx, player, goods, *threshold, *amount)?,
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
            handle_on_play_gain_per_matching_improvement(ctx, player, pairs)?
        }
        CardEffect::OnPlayGainInRounds {
            rounds,
            goods,
            points,
        } => handle_on_play_gain_in_rounds(ctx, rounds, goods, *points)?,
        // A019/A044/A047/B020/D043: place the payload(s) on the upcoming
        // round spaces and record them on the owner.
        CardEffect::OnPlayScheduleNonWoodHouse {
            good,
            amount,
            rounds,
        } => {
            schedule_next_round_goods(ctx, card_id, *good, *amount, *rounds);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            action,
            from_supply,
        } => handle_on_play_place_on_round_spaces(
            ctx,
            card_id,
            targets,
            payloads,
            action.as_ref(),
            *from_supply,
        )?,
        // B041's user choice is materialized by the action layer before
        // play dispatch; a raw metadata effect is intentionally inert.
        CardEffect::OnPlayPlaceAlternatingPayloads { .. } => EffectResult::Resolved,
        // B065's paid-material choice is materialized by the action layer
        // (`selected_paid_material_round_space_card_set`) before play
        // dispatch, exactly like B041 above; a raw metadata effect is
        // intentionally inert here. `PlayMinor` without a choice is rejected
        // upstream, so the production path always materializes first.
        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => EffectResult::Resolved,
        // E139's chosen future round is materialized by the action layer
        // (`selected_round_space_card_set`) before play dispatch, exactly
        // like B041 above. A raw metadata effect therefore only reaches
        // here when the card was played without an explicit selection:
        // in round 14 there is no future round to choose, so it resolves
        // as a no-op; earlier rounds fail closed instead of silently
        // dropping the placement.
        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
            if ctx.round >= 14 {
                EffectResult::Resolved
            } else {
                return Err(
                    "E139 future-round placement requires an explicit play-time selection".into(),
                );
            }
        }
        // C117 補助作業員 (Legworker): gain 1 wood when using an action space
        // orthogonally adjacent to a space where you already have a worker.
        // This triggers in the After phase when a worker is placed.
        // We need a new CardEffect variant or handle via PassiveRule.
        // The PassiveRule::OrthogonalAdjacentWood sets a flag; the actual gain
        // happens in dispatch_after_worker when checking used spaces.
        // On-play effects handled by apply_on_play_effects in the play path
        // for the legacy API; here the Before-phase scan resolves them for
        // the production path.
        CardEffect::OnPlayImmediateAction { kind } => {
            crate::on_play_immediate_batch_ops::resolve_immediate_on_play(
                ctx.player,
                ctx.card_set,
                Some(ctx.improvement_market),
                ctx.round,
                *kind,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
            crate::pass_left_special_ops::apply_c001_overhaul_auto(
                ctx.player,
                usize::from(*free_fences),
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddGoodToSingleRemainingFields => {
            crate::pass_left_special_ops::apply_c008_plant_fertilizer(ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayPlowZigzagField => {
            crate::pass_left_special_ops::apply_d001_zigzag_plow(ctx.player);
            EffectResult::Resolved
        }
        CardEffect::OnPlayReturnWorkerFromSpace { .. } => {
            // Engine play arm executes worker return against PublicState.used_by_player.
            EffectResult::Resolved
        }
        CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain } => {
            crate::pass_left_special_ops::apply_e004_lightning_strike(ctx.player, *wood_per_grain)?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => {
            if let Some(acc) = ctx.accumulations.as_deref_mut() {
                crate::pass_left_special_ops::apply_e005_night_loot_auto(
                    ctx.player,
                    acc,
                    player_count,
                    usize::from(*count),
                )?;
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
            handle_on_play_add_stone_to_empty_fields(ctx, player, *amount)?
        }
        CardEffect::OnPlayGainPerCompletedRoundDiv {
            good,
            divisor,
            amount,
        } => {
            let amt = u32::from(round_now.saturating_sub(1))
                .checked_div(*divisor)
                .unwrap_or(0)
                * *amount;
            handle_on_play_gain(ctx, player, good, amt)?
        }
        CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { good, cap } => {
            let own_other_occs = ctx
                .player
                .played_cards
                .iter()
                .filter(|id| {
                    id.as_str() != card_id
                        && ctx
                            .card_set
                            .definition(id)
                            .is_some_and(|d| d.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            if own_other_occs == 0 {
                let total_other_occs: u32 = all_players
                    .iter()
                    .enumerate()
                    .map(|(idx, p)| {
                        p.played_cards
                            .iter()
                            .filter(|id| {
                                !(idx == player && id.as_str() == card_id)
                                    && ctx.card_set.definition(id).is_some_and(|d| {
                                        d.kind == crate::cards::CardKind::Occupation
                                    })
                            })
                            .count() as u32
                    })
                    .sum();
                let amt = total_other_occs.min(*cap);
                handle_on_play_gain(ctx, player, good, amt)?
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => {
            // Resolved by the engine's PlayMinorChoice arm (choice index /
            // stable return count is action data): keep the scan a no-op so
            // plain PlayMinor cannot double-resolve it.
            EffectResult::Resolved
        }
        // E167: owned by `dispatch_play`'s dedicated affected-player queue
        // scan; the generic Before scan must never resolve it a second time.
        CardEffect::OnPlayEachPlayerChooseGain { .. } => EffectResult::Resolved,
        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => {
            let rooms = ctx.player.rooms() as u32;
            let extra = u32::from(ctx.player.rooms() > usize::from(ctx.player.family));
            handle_on_play_gain(ctx, player, &Good::Wood, rooms + extra)?
        }
        CardEffect::OnPlayExchangeAnimal {
            give,
            give_amount,
            receive,
            receive_amount,
        } => {
            crate::cards::remove_animals_any(ctx.player, *give, *give_amount)?;
            crate::cards::auto_place_animals_with_capacity(
                ctx.player,
                *receive,
                *receive_amount,
                &ctx.card_set.definitions,
            )?;
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainWoodPerAccumulationSpace => {
            // Legacy direct callers only supply distinct used spaces. The live
            // card-play dispatcher resolves the effect with the worker count
            // from the occupancy ledger before this fallback is needed.
            let count = ctx
                .used_spaces
                .iter()
                .filter(|&&space| crate::bonus_scoring_ops::is_accumulation_space(space))
                .count() as u32;
            handle_on_play_gain(ctx, player, &Good::Wood, count)?
        }
        CardEffect::OnPlaySowCrop { crop, max_fields } => {
            crate::cards::sow_first_empty_field(ctx.player, *crop, *max_fields)?;
            EffectResult::Resolved
        }
        // Card counter effects
        CardEffect::OnPlayPlaceOnCard { good, amount } => {
            handle_on_play_place_on_card(ctx, player, card_id, good, *amount)?
        }
        CardEffect::OnPlayOccupationGainAllFromCard { good } => {
            handle_on_play_occupation_gain_all_from_card(ctx, player, card_id, good)?
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { amount } => {
            handle_on_play_place_field_tiles_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayPlaceFencesOnCard { amount } => {
            handle_on_play_place_fences_on_card(ctx, player, card_id, *amount)?
        }
        CardEffect::OnPlayGainPerRemainingRound {
            good,
            amount,
            bonus_points,
        } => handle_on_play_gain_per_remaining_round(ctx, player, good, *amount, *bonus_points)?,
        CardEffect::OnPlayGainByMajorImprovementsThresholds { good, tiers } => {
            let major_count = ctx.player.improvements.len() as u32;
            let grant = tiers
                .iter()
                .filter(|(min_majors, _)| major_count >= *min_majors)
                .map(|(_, amount)| *amount)
                .max()
                .unwrap_or(0);
            if grant > 0 {
                let next = ctx
                    .player
                    .supply
                    .get(*good)
                    .checked_add(grant)
                    .ok_or("resource overflow")?;
                ctx.player.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::OnPlayGainBySpace {
            space,
            good,
            on_space_amount,
            other_amount,
        } => {
            let amount = if trigger_data.space == Some(*space) {
                *on_space_amount
            } else {
                *other_amount
            };
            handle_on_play_gain(ctx, player, good, amount)?
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => EffectResult::Resolved,
        // E138: queued by the engine's post-work AfterCardPlay scan; the
        // generic resolve path must not queue a second decision.
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_on_play: {effect:?}"
            ))
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_after_worker(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        CardEffect::AfterWorkerSpaceAddUnderCrop => {
            ctx.player
                .under_crop_overlay
                .apply_a113_on_lesson(&ctx.player.farm);
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_after_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { good, amount } => {
            handle_after_worker_gain_if_pre_harvest_revealed(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerRoundGatedGain { rule } => {
            let grant = rule
                .selected_gain(rule.trigger_space, round_now, trigger_data.worker_gain)
                .ok_or("no matching worker gain for this round")?;
            gain_good(ctx, grant.good, grant.amount)?
        }
        CardEffect::AfterWorkerChoiceGain { space, options } => {
            handle_after_worker_choice_gain(ctx, space, options, trigger_data)?
        }
        CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        } => handle_after_worker_gain(ctx, player, space, good, *amount, trigger_data)?,
        CardEffect::AfterWorkerGainBundle { goods, .. } => {
            crate::cards::gain_worker_goods(ctx.player, goods)?;
            let grain = goods
                .iter()
                .filter(|(good, _)| *good == Good::Grain)
                .map(|(_, amount)| *amount)
                .sum();
            settle_grain_receipt(
                ctx.player,
                ctx.card_accumulations,
                ctx.card_uses_game,
                ctx.round,
                grain,
                crate::trigger_phase::GainSource::CardEffect,
            )?;
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            good,
            amount,
        } => handle_after_worker_gain_if_used(
            ctx,
            player,
            space,
            required_space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { good, amount } => {
            handle_after_worker_gain_same_good_accumulation(ctx, good, *amount, trigger_data)?
        }
        CardEffect::AfterWorkerGainPerNewAnimal {
            spaces,
            animal,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced
                && trigger_data.space.is_some_and(|s| spaces.contains(&s))
            {
                if let Some(prev) = trigger_data.previous_player.as_ref() {
                    let gained = ctx
                        .player
                        .animal_count(*animal)
                        .saturating_sub(prev.animal_count(*animal));
                    if gained > 0 {
                        let total = gained.saturating_mul(*amount);
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(total));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
            space,
            inspected_space,
            min_accumulated,
            max_accumulated,
            good,
            amount,
        } => {
            if trigger_data.site == EventKind::WorkerPlaced && trigger_data.space == Some(*space) {
                if let Some(accums) = ctx.accumulations.as_deref() {
                    let count = accums.get(inspected_space).copied().unwrap_or(0);
                    let min_ok = min_accumulated.is_none_or(|m| count >= m);
                    let max_ok = max_accumulated.is_none_or(|m| count <= m);
                    if min_ok && max_ok {
                        let cur = ctx.player.supply.get(*good);
                        ctx.player.supply.set(*good, cur.saturating_add(*amount));
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, good } => {
            handle_after_worker_gain_other_accumulation_food(
                ctx,
                player,
                space,
                good,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
            sheep_market,
            reed_bank,
        } => handle_after_worker_optional_take_other_accumulation(
            ctx,
            card_id,
            sheep_market,
            reed_bank,
            trigger_data,
        )?,
        // A082 労働証明書: after any action-space use, optionally take one
        // building resource from a 4+ building-resource accumulation space.
        CardEffect::AfterWorkerOptionalTakeBuildingResource {
            min_building_resources,
        } => handle_after_worker_optional_take_building_resource(
            ctx,
            card_id,
            *min_building_resources,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalBundleGain {
            space,
            owner_goods,
            others_good,
            others_amount,
        } => handle_after_worker_optional_bundle_gain(
            ctx,
            player,
            card_id,
            space,
            owner_goods,
            others_good,
            *others_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainAnimal {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal(ctx, space, animal, *amount, trigger_data)?,
        CardEffect::AfterWorkerSpendPlowField {
            space,
            good,
            amount,
            plow,
        } => handle_after_worker_spend_plow_field(ctx, space, good, *amount, *plow, trigger_data)?,
        // A164 柴刈り: after using a wood accumulation space, optionally pay
        // wood for an animal; the paid wood returns to the space at resolution.
        CardEffect::AfterWorkerSpendAnimalExchange {
            space,
            give,
            give_amount,
            animal,
            animal_amount,
        } => handle_after_worker_spend_animal_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            animal,
            *animal_amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerScheduleFood { space, rounds } => {
            handle_after_worker_schedule_food(ctx, space, *rounds, trigger_data)?
        }
        CardEffect::AfterWorkerOptionalBuyBuildingResource {
            spaces,
            wood_clay_reed_food_cost,
            stone_food_cost,
        } => handle_after_worker_optional_buy_building_resource(
            ctx,
            card_id,
            spaces,
            *wood_clay_reed_food_cost,
            *stone_food_cost,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty {
            min_round,
            bonus_point_delta,
        } => handle_after_worker_optional_family_growth_for_penalty(
            ctx,
            card_id,
            *min_round,
            *bonus_point_delta,
        )?,
        CardEffect::AfterWorkerOptionalBuySpecificAnimal {
            space,
            animal,
            food_cost,
        } => {
            let options = worker::fixed_animal_purchase_options(
                ctx.player,
                *animal,
                *food_cost,
                ctx.card_set,
            );
            if trigger_data.space != Some(*space) || options.is_empty() {
                EffectResult::Resolved
            } else {
                let payload = serde_json::json!({
                    "type": "b166_cattle_purchase", "cost": food_cost, "options": options,
                });
                let kind = PendingKind::Custom {
                    source_card: card_id.to_owned(),
                    payload: payload.clone(),
                };
                EffectResult::Pending(Box::new(PendingDecision::new(
                    0,
                    ctx.card_owner,
                    kind,
                    String::new(),
                    payload,
                )))
            }
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
            space,
            sheep_food,
            boar_food,
            cattle_food,
        } => handle_after_worker_optional_buy_animal_from_table(
            ctx,
            card_id,
            space,
            *sheep_food,
            *boar_food,
            *cattle_food,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainPerAnimal { space, good, per } => {
            handle_after_worker_gain_per_animal(ctx, space, good, *per, trigger_data)?
        }
        CardEffect::AfterWorkerPayToScheduleFood {
            space,
            pay_good,
            pay_amount,
            rounds,
        } => handle_after_worker_pay_to_schedule_food(
            ctx,
            space,
            pay_good,
            *pay_amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalExchange {
            space,
            give,
            give_amount,
            receive,
            receive_amount,
        } => handle_after_worker_optional_exchange(
            ctx,
            card_id,
            space,
            give,
            *give_amount,
            receive,
            *receive_amount,
            trigger_data,
        )?,
        // B147 緑衣の狩人
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
            space,
            pay_good,
            pay_amount,
            animal,
            amount,
        } => handle_after_worker_optional_pay_good_gain_animal(
            ctx,
            card_id,
            space,
            pay_good,
            *pay_amount,
            animal,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalMultiExchange {
            space,
            give,
            give_amount,
            gains,
        } => handle_after_worker_optional_multi_exchange(
            ctx,
            space,
            give,
            *give_amount,
            gains,
            trigger_data,
        )?,
        CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
            space,
            give,
            give_amount,
            food_per_person,
            bonus_good,
            bonus_amount,
        } => handle_after_worker_optional_pay_for_food_per_person_and_good(
            ctx,
            space,
            give,
            *give_amount,
            *food_per_person,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        // A015 大工の手斧
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces,
            min_wood,
            wood_cost,
        } => handle_after_worker_space_build_stable(
            ctx,
            spaces,
            *min_wood,
            *wood_cost,
            trigger_data,
        )?,
        // C090/C091/D090 (PR #809): optional extra plow on repeated use.
        CardEffect::AfterWorkerSpaceOptionalPlow {
            spaces,
            amount,
            cost,
            first_person_only,
        } => handle_after_worker_space_optional_plow(
            ctx,
            card_id,
            spaces,
            *amount,
            *cost,
            *first_person_only,
            trigger_data,
        )?,
        // D112 若い農夫 (PR #809): grant a sow action on Major Improvement use.
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { space } => {
            handle_after_worker_space_grant_sow_on_space(ctx, *space, trigger_data)?
        }
        // A018 車輪鋤
        CardEffect::AfterWorkerSpacePlowFields { spaces, amount } => {
            handle_after_worker_space_plow_fields(ctx, spaces, *amount, trigger_data)?
        }
        // A021 家族向け住宅
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, food_amount } => {
            handle_after_worker_space_family_growth(ctx, space, *food_amount, trigger_data)?
        }
        // A023 採石事業所
        CardEffect::AfterWorkerSpaceImprovementAction {
            spaces,
            must_spend_stone,
        } => handle_after_worker_space_improvement_action(
            ctx,
            spaces,
            *must_spend_stone,
            trigger_data,
        )?,
        // A024 脱穀板
        CardEffect::AfterWorkerSpaceBakeBread { spaces } => {
            handle_after_worker_space_bake_bread(ctx, card_id, spaces, trigger_data)?
        }
        // A072 石灰肥料: one extra of each planted field's own crop per
        // Quarry accumulation-space use.
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { spaces } => {
            handle_after_worker_space_add_crop_to_single_crop_type_fields(
                ctx,
                spaces,
                trigger_data,
            )?
        }
        // A095 釣り師
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space, max_food } => {
            handle_after_worker_accumulation_at_most_grant_improvement_action(
                ctx,
                *space,
                *max_food,
                trigger_data,
            )?
        }
        // A115 森林官
        CardEffect::AfterWorkerSpaceSowOneField { spaces } => {
            handle_after_worker_space_sow_one_field(ctx, spaces, trigger_data)?
        }
        // E115 種の下僕
        CardEffect::GrantActionAfterSpace {
            spaces,
            action,
            optional,
        } => {
            handle_grant_action_after_space(ctx, card_id, spaces, *action, *optional, trigger_data)?
        }
        // A073 農業用肥料: grant one extra Sow action when the single
        // action converted enough previously-unused farmyard spaces.
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { min_spaces } => {
            handle_a073_sow_grant_if_farmyard_spaces_converted(
                ctx,
                card_id,
                *min_spaces,
                trigger_data,
            )?
        }
        // E015 釘入れかご
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { spaces } => {
            handle_after_worker_space_place_stone_build_fences(ctx, card_id, spaces, trigger_data)?
        }
        // B015 工作台
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
            spaces,
            free_fence_segments,
        } => handle_after_worker_space_build_pasture_from_gained_wood(
            ctx,
            card_id,
            spaces,
            *free_fence_segments,
            trigger_data,
        )?,
        // B026 耕地の垣根
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { space } => {
            handle_after_worker_space_build_fences_replacement(ctx, card_id, *space, trigger_data)?
        }
        // B028 林学教育
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces } => {
            handle_after_worker_space_place_wood_play_occupation(
                ctx,
                card_id,
                spaces,
                trigger_data,
            )?
        }
        // A149 塗装美術家: grant the discounted extra Build Rooms action.
        CardEffect::AfterWorkerSpaceBuildRooms {
            space,
            reed_discount_per_room,
        } => handle_after_worker_space_build_rooms(
            ctx,
            space,
            *reed_discount_per_room,
            trigger_data,
        )?,
        // A066 餌皿: 市場使用後に同種の家畜を既に保有していれば grain 1
        CardEffect::AfterWorkerGainIfOwnsAnimal {
            space,
            animal,
            good,
            amount,
        } => handle_after_worker_gain_if_owns_animal(
            ctx,
            player,
            space,
            animal,
            good,
            *amount,
            trigger_data,
        )?,
        // A107 待ち構え / A163 熟練建築家: worker-ordinal tier on an
        // accumulation space.
        CardEffect::AfterWorkerOrdinalAccumulationGain { matcher, tiers } => {
            handle_after_worker_ordinal_accumulation_gain(ctx, matcher, tiers, trigger_data)?
        }
        // A146/B162/D140/D143/D146/E055: pre-placement accumulation
        // count tiers.
        CardEffect::AfterWorkerAccumulationCountGain {
            matcher,
            mode,
            tiers,
            bonus_same_good,
        } => handle_after_worker_accumulation_count_gain(
            ctx,
            matcher,
            *mode,
            tiers,
            *bonus_same_good,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
            if let Some(tier) = trigger_data
                .space
                .zip(ctx.previous_accumulations)
                .and_then(|(space, prior)| tiers.iter().find(|tier| tier.matches(space, prior)))
            {
                grant_goods(ctx, &[(tier.reward_good, tier.reward_amount)])?;
            }
            EffectResult::Resolved
        }
        // B161 軟弱者: unused >= min accumulation exists.
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { min, gains } => {
            handle_after_worker_unused_accumulation_at_least_gain(ctx, *min, gains, trigger_data)?
        }
        // D165 猪追い: resolved in engine.rs using BoardLayout::revised_2016 + used_by_player.
        // C081 資源拠点: resolved by the engine's dedicated after-worker scan
        // (`dispatch_after_any_take_card_stacks`); the generic after-worker
        // resolver only no-ops it.
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterAnyTakeGainFromCardStack { .. } => EffectResult::Resolved,
        // D164 ペット育成人: market use with an empty home afterwards.
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty {
            space,
            animal,
            amount,
        } => handle_after_worker_gain_animal_if_home_empty(
            ctx,
            space,
            *animal,
            *amount,
            trigger_data,
        )?,
        // C058 木彫: wood-space use with own wood stock at most N.
        CardEffect::AfterWorkerGainIfStockAtMost {
            matcher,
            good,
            max,
            gains,
        } => handle_after_worker_gain_if_stock_at_most(
            ctx,
            matcher,
            *good,
            *max,
            gains,
            trigger_data,
        )?,
        // E059 刃付き櫛: food per animal standing on the sheep market.
        CardEffect::AfterWorkerGainPerMarketAnimal {
            space,
            market,
            good,
            amount,
            cap,
        } => handle_after_worker_gain_per_market_animal(
            ctx,
            space,
            market,
            *good,
            *amount,
            *cap,
            trigger_data,
        )?,
        // E067 穀物袋: grain per owned baking improvement.
        CardEffect::AfterWorkerGainPerBakingImprovement {
            space,
            good,
            amount,
        } => handle_after_worker_gain_per_baking_improvement(
            ctx,
            space,
            *good,
            *amount,
            trigger_data,
        )?,
        // A068 アスパラガスの贈り物: the fence-count condition needs the
        // round and the number of fences built by this action, both
        // available here through the pre-action snapshot.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { good, amount, .. } => {
            handle_after_worker_gain_if_fences_at_least_round(ctx, good, *amount, trigger_data)?
        }
        // A052 手投げ斧: Forest/Copse/Grove use + pig_market accumulation
        // >= min -> gain.
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
            space,
            accumulation,
            min,
            good,
            amount,
        } => handle_after_worker_gain_if_animal_accumulation_at_least(
            ctx,
            player,
            space,
            accumulation,
            *min,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
            spaces,
            targets,
            payloads,
        } => handle_after_worker_space_place_on_round_spaces(
            ctx,
            card_id,
            spaces,
            targets,
            payloads,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainInRounds {
            spaces,
            rounds,
            goods,
            points,
        } => handle_after_worker_gain_in_rounds(ctx, spaces, rounds, goods, *points, trigger_data)?,
        CardEffect::AfterWorkerPlaceOnCard {
            space,
            good,
            amount,
        } => handle_after_worker_place_on_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerGainFromCard {
            space,
            good,
            amount,
        } => handle_after_worker_gain_from_card(
            ctx,
            player,
            card_id,
            *space,
            good,
            *amount,
            trigger_data,
        )?,
        CardEffect::AfterWorkerPlowExtraFromCard { space, max } => {
            handle_after_worker_plow_extra_from_card(
                ctx,
                player,
                card_id,
                *space,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => {
            let animal = match ctx.player.house {
                House::Wood => Animal::Sheep,
                House::Clay => Animal::Boar,
                House::Stone => Animal::Cattle,
            };
            let plan = auto_animal_plan(ctx.player, animal, 1);
            let kind = crate::pending::PendingKind::ChooseAnimalPlacement {
                source_card: card_id.to_string(),
                animal,
                amount: 1,
            };
            let decision = PendingDecision::new(
                0,
                ctx.card_owner,
                kind,
                String::new(),
                serde_json::json!({ "card": card_id, "auto_plan": plan }),
            );
            return Ok(EffectResult::Pending(Box::new(decision)));
        }
        // E140 荷馬車の運転手: food per building resource taken from a
        // building-resource accumulation space, one round only. Both the
        // phase-scan and chosen-order routes reach this single arm, so the
        // >=2-triggerable fallback path behaves identically.
        CardEffect::AfterWorkerGainPerBuildingResourceTaken {
            amount_per_resource,
        } => handle_after_worker_gain_per_building_resource_taken(
            ctx,
            *amount_per_resource,
            card_id,
            trigger_data,
            round_now,
        )?,
        // B146 イリュージョニスト: `decide_hand_discard` answers the optional
        // cost, so this effect never pauses the chain.
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount } => {
            resolve_discard_for_building_resource(ctx, *amount, trigger_data, decide_hand_discard)?
        }
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_after_worker: {effect:?}"
            ))
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn resolve_build_and_card_hooks(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    _route: ResolutionRoute,
) -> Result<EffectResult, String> {
    Ok(match effect {
        // Never fires via the generic phase scan (see
        // effect_condition_holds); dispatch_play's after-play scan owns it.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's after-play
        // scan for improvements owns it.
        CardEffect::AfterImprovementPlayedGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationGain { .. } => EffectResult::Resolved,
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => EffectResult::Resolved,
        // Never fires via the generic phase scan; dispatch_play's
        // occupation-play scan owns the B025 bake grant (PendingKind::BakeBread).
        CardEffect::AfterOccupationBakeBread => EffectResult::Resolved,
        // D126 畑の耕作者: the stack lives in `PublicState::card_stacks` and is
        // created by the engine's play executor, so the dispatcher resolves it
        // as a no-op (never a double creation). C081 資源拠点's multiset
        // sibling behaves identically.
        CardEffect::CardStackLoad { .. } | CardEffect::CardStackLoadMultiset { .. } => {
            EffectResult::Resolved
        }
        CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. } => EffectResult::Resolved,
        CardEffect::Prerequisite { rule } => {
            handle_prerequisite(ctx, player, card_id, rule, trigger_data)?
        }
        CardEffect::PlayCost { .. } => EffectResult::Resolved,
        CardEffect::BeforeWorkerGainIfRevealedInRounds {
            rounds,
            good,
            amount,
        } => handle_before_worker_gain_if_reveal(ctx, good, *amount, rounds, trigger_data)?,
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { good, amount } => {
            handle_before_worker_gain_if_most_recent(ctx, good, *amount, trigger_data)?
        }
        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
            options,
            bonus_good,
            bonus_amount,
        } => handle_before_worker_choice_and_gain_if_most_recent(
            ctx,
            options,
            bonus_good,
            *bonus_amount,
            trigger_data,
        )?,
        CardEffect::AfterBuildRoomOptionalFamilyGrowth {
            wood_cost,
            grain_cost,
        } => handle_after_build_room_optional_family_growth(ctx, card_id, *wood_cost, *grain_cost)?,
        CardEffect::AfterRoomBuildGain {
            house,
            good,
            amount,
        } => {
            if let Some(previous) = &trigger_data.previous_player {
                award_room_build_gain(previous, ctx.player, *house, *good, *amount)?;
            }
            EffectResult::Resolved
        }
        // D081 屋根梯子 (Roof Ladder): fixed 1-stone gain after each
        // renovation; unconditional once the condition holds.
        CardEffect::AfterRenovationGain { good, amount } => {
            handle_after_renovation_gain(ctx, good, *amount, trigger_data)?
        }
        // B168 牧畜の達人 (Pasture Master): 1 extra animal of the species
        // kept in each stabled pasture after each renovation.
        CardEffect::AfterRenovationGainPerStabledPasture {
            animals_per_pasture,
        } => handle_after_renovation_gain_per_stabled_pasture(
            ctx,
            *animals_per_pasture,
            trigger_data,
        )?,
        // B076 天井: the owner's next renovation removes this card's
        // remaining round-space deliveries.
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {
            handle_after_renovation_cancel_own_round_space_deliveries(ctx, card_id, trigger_data)?
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { targets, payloads } => {
            if let Some(pattern) = crate::model::RoundSpacePayloads::from_slice(payloads) {
                crate::model::schedule_round_space_deliveries(
                    ctx.player, ctx.round, card_id, targets, &pattern,
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
            good,
            amount,
            rounds,
        } => handle_after_renovation_place_on_round_spaces_repeating(
            ctx,
            card_id,
            good,
            *amount,
            *rounds,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
            good,
            amount,
            rounds,
        } => {
            let current = ctx.round;
            for offset in 1..=*rounds {
                ctx.player.schedule_round_space_delivery(
                    current + offset,
                    card_id,
                    crate::model::RoundSpacePayload::Good {
                        good: *good,
                        amount: *amount,
                    },
                );
            }
            EffectResult::Resolved
        }
        CardEffect::AfterRenovationInRounds {
            rounds,
            house,
            goods,
            points,
            once_per_game,
        } => handle_after_renovation_in_rounds(
            ctx,
            card_id,
            rounds,
            *house,
            goods,
            *points,
            *once_per_game,
            trigger_data,
        )?,
        // B016 解体ハンマー (Mining Hammer): optional wood-0 stable
        // after each renovation, decided through a PendingDecision
        // (or declined when this dispatch cannot carry a decision).
        CardEffect::AfterRenovationBuildStable { free_stables } => {
            handle_after_renovation_build_stable(ctx, *free_stables, trigger_data, card_id)?
        }
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
            min_round,
            max_round,
            food,
            points,
        } => handle_after_renovation_food_and_points_if_round_in_range(
            ctx,
            *min_round,
            *max_round,
            *food,
            *points,
            trigger_data,
        )?,
        // AfterAnyWorkerGain / AfterAnyWorkerOthersGain are handled in
        // dispatch_after_worker_any_player, not the generic phase scan.
        // HarvestStartGainIfFields is handled in dispatch_harvest_field via the generic scan.
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
            panic!(
                "{:?} should be handled in special dispatch, not generic phase resolution",
                effect
            )
        }
        CardEffect::WorkPhaseStartOptionalExchange {
            give,
            give_amount,
            receive,
            require_good,
            require_amount,
        } => handle_work_phase_start_optional_exchange(
            ctx,
            *give,
            *give_amount,
            receive,
            *require_good,
            *require_amount,
        )?,
        CardEffect::WorkPhaseStartGain {
            good,
            amount,
            house,
            rooms,
        } => handle_work_phase_start_gain(ctx, *good, *amount, house, rooms)?,
        CardEffect::WorkPhaseStartGainPointsIfResources {
            required_goods,
            points,
        } => handle_work_phase_start_gain_points_if_resources(ctx, required_goods, *points)?,
        CardEffect::AfterRenovationRestockCard { good, refill_to } => {
            handle_after_renovation_restock_card(ctx, player, card_id, good, *refill_to)?
        }
        CardEffect::CardEmptyTrigger { good, effect } => {
            handle_card_empty_trigger(ctx, player, card_id, good, effect, trigger_data)?
        }
        CardEffect::CardThresholdTrigger {
            good,
            threshold,
            effect,
        } => handle_card_threshold_trigger(
            ctx,
            player,
            card_id,
            good,
            *threshold,
            effect,
            trigger_data,
        )?,
        CardEffect::BuildFenceFreeFromCard { max } => {
            handle_build_fence_free_from_card(ctx, player, card_id, *max, trigger_data)?
        }
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. } => EffectResult::Resolved,
        CardEffect::AfterMajorImprovementPlaceOnCard { good, amount } => {
            handle_after_major_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterCraftMajorImprovementPlayOccupations {
            improvements,
            max_count,
        } => handle_after_craft_major_improvement_play_occupations(
            ctx,
            player,
            card_id,
            improvements,
            *max_count,
            trigger_data,
        )?,
        CardEffect::AfterRoomBuildPlaceOnCard { good, amount } => {
            handle_after_room_build_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => EffectResult::Resolved,
        // D080 レンガハンマー (AfterImprovementGainIfPrintedCost): the owner's
        // minor play is settled by `dispatch_play`'s after-play scan and the
        // owner's major build by
        // `engine::grant_after_improvement_printed_cost_gain`, so the phase
        // scan resolves as a no-op (never a second grant).
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => EffectResult::Resolved,
        CardEffect::AfterImprovementGain { good, amount, .. } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let p = &mut ctx.player;
                let next = p
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                p.supply.set(*good, next);
            }
            EffectResult::Resolved
        }
        CardEffect::AfterImprovementChooseGain { options } => {
            if trigger_data.site == EventKind::ClayConstruction
                && trigger_data.improvement.is_some()
            {
                let kind = crate::pending::PendingKind::ChooseGain {
                    source_card: card_id.to_string(),
                    options: options
                        .iter()
                        .map(|&(good, amount)| crate::pending::GainOption { good, amount })
                        .collect(),
                };
                let decision = crate::pending::PendingDecision::new(
                    0,
                    player,
                    kind,
                    String::new(),
                    serde_json::json!({ "card": card_id }),
                );
                EffectResult::Pending(Box::new(decision))
            } else {
                EffectResult::Resolved
            }
        }
        CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
            handle_after_fence_build_stable(ctx, card_id, *amount, *wood_cost, trigger_data)?
        }
        CardEffect::AfterFenceBuildExchange {
            wood_amount,
            fence_amount,
            food_amount,
            points,
        } => handle_after_fence_build_exchange(
            ctx,
            card_id,
            *wood_amount,
            *fence_amount,
            *food_amount,
            *points,
            trigger_data,
        )?,
        CardEffect::AfterFencePlaceSheepOnLargePasture { min_spaces, amount } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_cells: std::collections::BTreeSet<usize> = prev
                    .pastures
                    .iter()
                    .flat_map(|p| p.cells.iter().copied())
                    .collect();
                for idx in 0..ctx.player.pastures.len() {
                    let matches = crate::fence_and_stable_triggers::is_newly_created_pasture(
                        &ctx.player.pastures[idx].cells,
                        &prev_cells,
                        *min_spaces as usize,
                    );
                    if matches
                        && (ctx.player.pastures[idx].animal.is_none()
                            || ctx.player.pastures[idx].animal == Some(Animal::Sheep))
                    {
                        let cap = ctx.player.pasture_capacity(&ctx.player.pastures[idx]);
                        let cur = ctx.player.pastures[idx].quantity;
                        let add = (*amount).min(cap.saturating_sub(cur));
                        if add > 0 {
                            ctx.player.pastures[idx].animal = Some(Animal::Sheep);
                            ctx.player.pastures[idx].quantity = cur + add;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterFenceNewPastureGain { good, amount } => {
            grant_goods_and_points(ctx.player, &[(*good, *amount)], 0)?;
            EffectResult::Resolved
        }
        CardEffect::AfterOccupationPlayOrderReward { .. } => EffectResult::Resolved,
        _ => {
            return Err(format!(
            "internal error: unexpected effect routed to resolve_build_and_card_hooks: {effect:?}"
        ))
        }
    })
}

/// A131 工芸指南 (Craft Teacher): after the owner builds one of the printed
/// 家具製作所 (Joinery) / 製陶所 (Pottery) / カゴ製作所 (Basketmaker's
/// Workshop) major improvements, offer up to `max_count` (2) cost-free
/// occupation plays through
/// `PendingKind::AfterCraftImprovementPlayOccupation`. The printed
/// 「〜出せる」 is optional, so the offer only opens when the dispatch can
/// represent a pause and at least one hand occupation is actually playable
/// at fee 0 (the B028 offer gate: E115's `can_perform` check applied to the
/// fee-0 occupation play — an occupation whose printed prerequisites are
/// unmet cannot be played even for free, so opening the offer for it would
/// only surface a rejected resolution). When the dispatch cannot represent
/// a pause (one-shot headless apply) the optional effect resolves without a
/// decision instead of forcing the auto-decline round-trip through the
/// post-work pause machinery; a decline is a no-op either way, and
/// interactive callers (pause permitted) still pause for the owner's
/// accept/decline. The headless default in
/// `PendingKind::default_resolution` declines, so both paths agree.
#[allow(clippy::too_many_arguments)]
fn handle_after_craft_major_improvement_play_occupations(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    improvements: &[crate::model::Improvement],
    max_count: u32,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger_data.site != EventKind::ClayConstruction || max_count == 0 {
        return Ok(EffectResult::Resolved);
    }
    let Some(built) = trigger_data.improvement else {
        return Ok(EffectResult::Resolved);
    };
    if !improvements.contains(&built) {
        return Ok(EffectResult::Resolved);
    }
    // The context mirrors the canonical payment path
    // (`pay_for_card_play_with_cost_option`): the dispatch round, the
    // dispatcher's used-spaces snapshot and the owner's card counters, at
    // extra food 0 (the printed occupation-cost waiver).
    let play_context =
        crate::cards::CardPlayContext::with_worker_spaces(ctx.round, Some(ctx.used_spaces))
            .with_card_counters(ctx.card_accumulations.get(&ctx.card_owner));
    let player_ref: &crate::model::Player = ctx.player;
    let card_set: &CardSet = ctx.card_set;
    let can_play = ctx.cards.hands.get(ctx.card_owner).is_some_and(|hand| {
        hand.iter().any(|held| {
            card_set.definition(held).is_some_and(|card| {
                card.kind == crate::cards::CardKind::Occupation
                    && crate::cards::can_play_in_context(
                        card_set,
                        card,
                        player_ref,
                        play_context,
                        0,
                    )
            })
        })
    });
    if !can_play || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let kind = PendingKind::AfterCraftImprovementPlayOccupation {
        source_card: card_id.to_owned(),
        plays_remaining: max_count,
    };
    let decision = PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        serde_json::json!({
            "card": card_id,
            "improvement": built.id(),
        }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

#[allow(clippy::too_many_arguments)]
fn resolve_misc_effects(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    effect: &CardEffect,
    trigger_data: &PhaseTriggerData,
    _player_count: usize,
    _all_players: &[Player],
    route: ResolutionRoute,
) -> Result<EffectResult, String> {
    // Read before the match: the handler arms re-borrow ctx mutably, so a
    // copy of the round number is needed for round-conditioned effects.
    let round_now = ctx.round;

    Ok(match effect {
        // B049 天秤: never fires via the generic phase scan;
        // dispatch_play's two after-play scans own it.
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            EffectResult::Resolved
        }
        // B081 手引き車: applied by the dedicated pass in
        // `dispatch_work_phase_start_with_accumulations` (needs
        // `space_extra_goods`); the generic handler is intentionally a no-op.
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => EffectResult::Resolved,
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => {
            let points = special_food_points(ctx, card_id, trigger_data);
            if points > 0 {
                ctx.player.bonus_points = ctx
                    .player
                    .bonus_points
                    .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
                    .ok_or("bonus points overflow")?;
                ctx.card_uses_game.insert(card_id.to_owned(), 1);
            }
            EffectResult::Resolved
        }
        CardEffect::Passive { rule } => handle_passive(ctx, player, card_id, rule)?,
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => EffectResult::Resolved,
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { food_cost } => {
            handle_after_animal_market_optional_buy_same_animal(
                ctx,
                card_id,
                *food_cost,
                trigger_data,
            )?
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal,
            threshold,
            points,
            food,
        } => handle_after_animal_acquisition_bonus_points(
            ctx, card_id, *animal, *threshold, *points, *food,
        )?,
        CardEffect::AfterImprovementGainPrintedCost => {
            handle_after_improvement_printed_cost_gain(ctx, player, trigger_data)?
        }
        CardEffect::AfterClayConstructionGain { good, amount } => {
            handle_after_clay_construction_gain(ctx, player, good, *amount, trigger_data)?
        }
        CardEffect::EndGameBonus { .. } => {
            // Scoring is handled separately in evaluation; no runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AllPlayerEndGameBonus { .. } => {
            // Scoring is handled separately in standings_with_cards; no
            // runtime effect.
            EffectResult::Resolved
        }
        // Preserve the existing chosen-order executor's no-op cases.
        CardEffect::PlaceClayOnUnusedFarmyard
        | CardEffect::AfterWorkerBonusPoints { .. }
        | CardEffect::OpenAirFarmer
            if route == ResolutionRoute::ChosenOrder =>
        {
            EffectResult::Resolved
        }
        CardEffect::PlaceClayOnUnusedFarmyard => handle_place_clay_on_unused_farmyard(ctx)?,
        CardEffect::FreePlayRoundOneLaborStart => {
            // E096 長老: the free round-1 labour-start play timing is not
            // expressible in the current action vocabulary; the card counts
            // as an occupation and has no further runtime effect.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkerBonusPoints { space, amount } => {
            handle_after_worker_bonus_points(ctx, *space, *amount, trigger_data)?
        }
        CardEffect::OpenAirFarmer => handle_open_air_farmer(ctx)?,
        CardEffect::PostPlayPassLeft => {
            // Zone move executed by the engine play arm, not here.
            EffectResult::Resolved
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
            good,
            than,
            gain,
            amount,
        } => handle_after_work_phase_gain_if_resource_greater_than(ctx, good, than, gain, *amount)?,
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        // A035 水泳教室: the per-newborn bonus is applied by the
        // returning-home phase machinery itself (returning_home.rs), so the
        // generic dispatcher treats it as already resolved.
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        // A029 ビールベンチ: the optional payment is scheduled and resolved by
        // the returning-home RoundEnd machinery, never by the generic
        // dispatcher.
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        // D097 無心する学生: scheduled and executed by the AfterReturningHome
        // machinery, never by the generic dispatcher.
        | CardEffect::HarvestStartFreeOccupation
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => EffectResult::Resolved,
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
            spaces,
            good,
            amount,
        } => handle_end_of_work_phase_gain_if_spaces_occupied(
            ctx,
            spaces,
            good,
            *amount,
            trigger_data,
        )?,
        // E026 日時計: the printed 「種をまく」 offer is an optional player
        // choice. The work-phase-end dispatcher cannot represent a pause
        // (see `dispatch_work_phase_end`), and the pending-decision
        // mechanism for end-of-work-phase offers is tracked in Issue #2168 /
        // #2171 (E026 wiring: Issue #2700). Until that lands, the offer
        // resolves as the printed decline (「～ことができる」 permits doing
        // nothing). The round gate (rounds 7 and 9 ONLY) is enforced in
        // `conditions::farm_and_other_condition_holds`, so this arm is only
        // reached on allowed rounds. Ported from PR #919's chapter where the
        // same arm is the explicit `TODO: Implement
        // handle_end_of_work_phase_grant_sow` stub.
        CardEffect::WorkPhaseEndOfferSow { .. } => EffectResult::Resolved,
        CardEffect::SpecialBreed {
            grain,
            allow_field_grain,
        } => handle_special_breed(ctx, *grain, *allow_field_grain, trigger_data)?,
        CardEffect::NonHarvestRoundEndChooseExchange { options } => {
            handle_non_harvest_round_end_choose_exchange(ctx, options, trigger_data)?
        }
        CardEffect::NonHarvestRoundEndBakeBread => {
            handle_non_harvest_round_end_bake_bread(ctx, trigger_data)?
        }
        // A070 掘り取り機: the condition scan
        // (`round_phase_condition_holds`) already gated the non-harvest
        // round end and the planted-vegetable source; the handler only
        // lifts via the shared card helper.
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
            handle_non_harvest_round_end_move_field_vegetable_to_supply(ctx, trigger_data)?
        }
        CardEffect::NonHarvestRoundEndFoodDebt => {
            if ctx.player.supply.food > 0 {
                ctx.player.supply.pay(Good::Food, 1)?;
            } else {
                ctx.player.begging = ctx
                    .player
                    .begging
                    .checked_add(1)
                    .ok_or("begging marker overflow")?;
            }
            EffectResult::Resolved
        }
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
            handle_non_harvest_round_end_take_vegetable_from_field_exchange(ctx, trigger_data)?
        }
        // B139 森林科学者: the condition scan (effect_condition_holds) already
        // gated the round-end site and the empty-board-wood check, so the
        // handler only picks the printed tier for the round and grants it.
        CardEffect::RoundEndGainIfBoardWoodEmpty {
            food_rounds_1_4,
            food_round_5_plus,
        } => handle_round_end_gain_if_board_wood_empty(ctx, *food_rounds_1_4, *food_round_5_plus)?,
        // D079 Carrot Museum: the condition scan (effect_condition_holds)
        // already gated the round-end site and the printed round set, so
        // the handler only reads the scaled field/supply counts.
        CardEffect::RoundEndGainFromVegetables { .. } => {
            handle_round_end_gain_from_vegetables(ctx)?
        }
        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
            handle_after_fireplace_upgrade_gain(ctx, *wood, *vegetable, trigger_data)?
        }
        CardEffect::EndGameScoreFromCard {
            good,
            exclude_counts,
            points_per,
        } => handle_end_game_score_from_card(
            ctx,
            player,
            card_id,
            good,
            exclude_counts,
            *points_per,
        )?,
        CardEffect::AfterCardPlayGainFromCard { .. } => EffectResult::Resolved,
        CardEffect::SpendResource {
            trigger: spec,
            options,
            optional,
        } => handle_spend_resource(ctx, card_id, spec, options, *optional, trigger_data)?,
        CardEffect::AfterAnyWorkerPlaceOnCard {
            good,
            amount,
            until_round,
        } => handle_after_any_worker_place_on_card(
            ctx,
            player,
            card_id,
            good,
            *amount,
            *until_round,
            trigger_data,
        )?,
        CardEffect::MajorImprovementFreeFromCard { food_amount } => {
            handle_major_improvement_free_from_card(
                ctx,
                player,
                card_id,
                *food_amount,
                trigger_data,
            )?
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { max } => {
            handle_before_cooking_improvement_move_from_card(
                ctx,
                player,
                card_id,
                *max,
                trigger_data,
            )?
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { good, amount, .. } => {
            handle_after_any_improvement_place_on_card(
                ctx,
                player,
                card_id,
                good,
                *amount,
                trigger_data,
            )?
        }
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => {
            if let (EventKind::WorkerPlaced, Some(previous)) =
                (trigger_data.site, trigger_data.previous_player.as_ref())
            {
                ctx.player
                    .award_stable_build_round_good(previous, ctx.round, card_id, effect);
            }
            EffectResult::Resolved
        }
        // B027 工具箱 (Toolbox): the post-turn workshop build offer opens as
        // an optional decision (the B026/E015 decision-creation shape).
        CardEffect::AfterTurnBuildWorkshopGrant => {
            handle_after_turn_build_workshop_grant(ctx, card_id, trigger_data)?
        }
        // D027 再教育 (Retraining): the post-renovation-turn swap offer
        // opens as an optional decision (the B027 decision-creation shape).
        CardEffect::AfterTurnRetrainingSwapOffer => {
            handle_after_turn_retraining_swap_offer(ctx, card_id, trigger_data)?
        }
        // A048 削り馬 (Shaving Horse): mandatory exchange at 7+ wood, optional
        // decision at 5..=6 wood.
        CardEffect::AfterWoodDepositThresholdExchange => {
            handle_after_wood_deposit_threshold_exchange(ctx, card_id, trigger_data)?
        }
        CardEffect::AfterStableBuiltGainFood {
            amount,
            last_stable_amount,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                let mut food = 0u32;
                for ord in (prev_s + 1)..=post_s {
                    food += if ord == 4 {
                        *last_stable_amount
                    } else {
                        *amount
                    };
                }
                if food > 0 {
                    grant_goods_and_points(ctx.player, &[(Good::Food, food)], 0)?;
                }
            }
            EffectResult::Resolved
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal { animal, amount, .. } => {
            let plan = auto_animal_plan(ctx.player, *animal, *amount);
            crate::engine::place_animals(ctx.player, &plan, *amount, &ctx.card_set.definitions)?;
            EffectResult::Resolved
        }
        CardEffect::AfterStableOrdinalGain {
            good_rewards,
            animal_rewards,
        } => {
            if let Some(prev) = trigger_data.previous_player.as_ref() {
                let prev_s = prev.stables_committed() as u32;
                let post_s = ctx.player.stables_committed() as u32;
                for ord in (prev_s + 1)..=post_s {
                    for &(o, good, amt) in good_rewards {
                        if o == ord && amt > 0 {
                            gain_good(ctx, good, amt)?;
                        }
                    }
                    for &(o, animal, amt) in animal_rewards {
                        if o == ord && amt > 0 {
                            let plan = auto_animal_plan(ctx.player, animal, amt);
                            crate::engine::place_animals(
                                ctx.player,
                                &plan,
                                amt,
                                &ctx.card_set.definitions,
                            )?;
                        }
                    }
                }
            }
            EffectResult::Resolved
        }
        CardEffect::CardActionSpace { .. } => {
            // Registration is an engine post-play hook with access to the
            // owner and public occupancy state. It is not an on-play reward.
            EffectResult::Resolved
        }
        CardEffect::HardCluster2Card { kind } => {
            crate::hard_cluster_2_ops::on_play(ctx.player, round_now, card_id, *kind)?;
            EffectResult::Resolved
        }
        CardEffect::OtherPlayerReactionCard { .. } => EffectResult::Resolved,
        // A142 is collected once across all seats by the worker dispatcher.
        // Resolving it here too would duplicate the owner's own Reed Bank take.
        CardEffect::OtherPlayerInterruptCard { .. } => EffectResult::Resolved,
        CardEffect::Anytime(_) => EffectResult::Resolved,
        CardEffect::SkipNextHarvest => {
            ctx.player.c108_next_harvest_skip.arm();
            EffectResult::Resolved
        }
        CardEffect::NextHarvestFamilyGrowthWithRoom => {
            // C024: arm only; the harvest route consumes the flag at the
            // start of the next harvest (see harvest_fields).
            ctx.player.c024_next_harvest_family_growth = true;
            EffectResult::Resolved
        }
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => EffectResult::Resolved,
        _ => {
            return Err(format!(
                "internal error: unexpected effect routed to resolve_misc_effects: {effect:?}"
            ))
        }
    })
}
