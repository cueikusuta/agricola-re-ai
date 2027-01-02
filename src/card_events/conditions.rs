use super::*;

// Check if a space is a sow action space.
fn is_sow_space(space: Option<Space>) -> bool {
    matches!(
        space,
        Some(
            Space::GrainSeeds
                | Space::VegetableSeeds
                | Space::GrainUtilization
                | Space::Cultivation
                | Space::Farmland
        )
    )
}

// A068 アスパラガスの贈り物: the printed "build a number of fences" count is
/// Number of fences newly placed during the triggering work action, computed as
/// a pre-action snapshot difference (`D-1` / `D-7` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
///
/// Fails closed (`None`) when `trigger.site != EventKind::WorkerPlaced` or when
/// `trigger.previous_player` is absent.
pub fn fences_built_this_event(trigger: &PhaseTriggerData, player: &Player) -> Option<usize> {
    if trigger.site != EventKind::WorkerPlaced {
        return None;
    }
    let previous = trigger.previous_player.as_ref()?;
    Some(player.fences.len().saturating_sub(previous.fences.len()))
}

/// Pastures newly created during the triggering work action (`D-2` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
///
/// A pasture is considered newly created iff none of its cells belonged to any
/// pasture in `previous_player` (excluding splits and extensions of existing
/// pastures). Fails closed (empty `Vec`) on non-`WorkerPlaced` sites or missing
/// pre-action snapshots.
pub fn new_pastures<'a>(
    trigger: &PhaseTriggerData,
    player: &'a Player,
) -> Vec<&'a crate::model::Pasture> {
    if trigger.site != EventKind::WorkerPlaced {
        return Vec::new();
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return Vec::new();
    };
    let prev_cells: std::collections::BTreeSet<usize> = previous
        .pastures
        .iter()
        .flat_map(|p| p.cells.iter().copied())
        .collect();
    player
        .pastures
        .iter()
        .filter(|pasture| {
            crate::fence_and_stable_triggers::is_newly_created_pasture(
                &pasture.cells,
                &prev_cells,
                1,
            )
        })
        .collect()
}

/// Predicate `new_pasture_created{min_spaces}` (`D-2` / `D-7`): returns `true`
/// iff at least one newly created pasture spans at least `min_spaces` cells.
pub fn new_pasture_created(trigger: &PhaseTriggerData, player: &Player, min_spaces: usize) -> bool {
    new_pastures(trigger, player)
        .into_iter()
        .any(|pasture| pasture.cells.len() >= min_spaces)
}

/// Number of rooms newly built during the triggering work action (`D-3` / `D-7`).
/// Fails closed (`0`) on non-`WorkerPlaced` sites or missing pre-action snapshots.
pub fn rooms_built_this_turn(trigger: &PhaseTriggerData, player: &Player) -> usize {
    if trigger.site != EventKind::WorkerPlaced {
        return 0;
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return 0;
    };
    player.rooms().saturating_sub(previous.rooms())
}

/// Number of farm stables newly built during the triggering work action (`D-3` / `D-7`).
/// Counts actual farm stables (`occupied_stables`), excluding future-round
/// reservations. Fails closed (`0`) on non-`WorkerPlaced` sites or missing
/// pre-action snapshots.
pub fn stables_built_this_turn(trigger: &PhaseTriggerData, player: &Player) -> usize {
    if trigger.site != EventKind::WorkerPlaced {
        return 0;
    }
    let Some(previous) = trigger.previous_player.as_ref() else {
        return 0;
    };
    player
        .occupied_stables()
        .saturating_sub(previous.occupied_stables())
}

// the number built by THIS fence-building action, not the standing fence
// total. `PhaseTriggerData::previous_player` is the pre-action snapshot the
// post-work dispatcher threads through the engine, so the built count is a
// fence-set difference. Callers that cannot carry a snapshot keep the legacy
// standing-count fallback so direct dispatcher probes stay meaningful.
pub(super) fn a068_fence_count_reaches_round(
    trigger: &PhaseTriggerData,
    player: &Player,
    round: u8,
) -> bool {
    match fences_built_this_event(trigger, player) {
        Some(built) => built > 0 && usize::from(round) <= built,
        None => false,
    }
}

// D089 厩番 (Stablehand): returns true when THIS worker action actually built
// at least 1 new fence, measured against the pre-action player snapshot.
pub(super) fn built_fences_in_action(trigger: &PhaseTriggerData, player: &Player) -> bool {
    match trigger.previous_player.as_ref() {
        Some(previous) => player.fences.len() > previous.fences.len(),
        None => false,
    }
}

/// Only the owner who already had this effect may exchange after building.
pub(super) fn can_offer_fence_build_exchange(
    trigger: &PhaseTriggerData,
    player: &Player,
    card_id: &str,
    wood_cost: u32,
    fence_cost: u32,
) -> bool {
    trigger.site == EventKind::WorkerPlaced
        && trigger.space.is_some()
        && built_fences_in_action(trigger, player)
        && trigger
            .previous_player
            .as_ref()
            .is_some_and(|before| before.played_cards.iter().any(|id| id == card_id))
        && player.supply.wood >= wood_cost
        && player.fence_materials_remaining() >= fence_cost
}

// Round-card (Stage) reveal bookkeeping shared by the before/after-worker
// round-card predicates. `revealed[i]` is the card revealed in round `i + 1`.
pub(super) fn space_is_revealed_in(
    trigger: &PhaseTriggerData,
    space: Space,
    rounds: &[u8],
) -> bool {
    rounds.iter().any(|&round| {
        round >= 1
            && trigger
                .revealed_round_cards
                .get((round - 1) as usize)
                .is_some_and(|card| Space::from(*card) == space)
    })
}

pub(super) fn used_space_is_revealed_in(trigger: &PhaseTriggerData, rounds: &[u8]) -> bool {
    match trigger.space {
        Some(space) => space_is_revealed_in(trigger, space, rounds),
        None => false,
    }
}

pub(super) fn used_space_is_most_recent_round_card(trigger: &PhaseTriggerData) -> bool {
    match (trigger.space, trigger.revealed_round_cards.last()) {
        (Some(space), Some(latest)) => space == Space::from(*latest),
        _ => false,
    }
}

/// B112 サイロ番: the card revealed immediately before the most recent
/// completed harvest. Harvests end rounds 4/7/9/11/13/14, so the trigger card
/// is revealed in rounds 4/7/9/11/13 (round 14 is the final harvest and is
/// never "completed" while the game is still running). `round` is the round
/// the action is played in; no completed harvest (round <= 4) means no
/// trigger.
pub(super) fn pre_harvest_revealed_round(round: u8) -> Option<u8> {
    crate::model::HARVEST_ROUNDS
        .iter()
        .rev()
        .find(|&&h| h < round)
        .copied()
}

pub(super) fn used_space_is_pre_harvest_revealed_card(
    trigger: &PhaseTriggerData,
    round: u8,
) -> bool {
    match (trigger.space, pre_harvest_revealed_round(round)) {
        (Some(space), Some(h)) => space_is_revealed_in(trigger, space, &[h]),
        _ => false,
    }
}

// A legal market placement accounts for each animal taken from this stack.
// The pre-placement count excludes a later bonus animal from another card.
pub(super) fn special_food_points(
    ctx: &DispatchContext<'_>,
    card_id: &str,
    trigger: &PhaseTriggerData,
) -> u32 {
    if trigger.site != EventKind::WorkerPlaced
        || !trigger.all_accumulated_animals_accommodated
        || ctx.card_owner != ctx.actor
        || ctx.card_uses_game.get(card_id).copied().unwrap_or(0) != 0
    {
        return 0;
    }
    let Some(space) = trigger.space else {
        return 0;
    };
    ctx.previous_animal_accumulations
        .and_then(|before| before.get(&space))
        .copied()
        .unwrap_or(0)
}

// Check if an effect's trigger condition holds, without consuming budget or card uses.
// This is the "condition evaluation first" pass (EventTrigger integration / Issue #270).
// Only effects whose condition holds proceed to budget/use consumption and execution.
pub(super) fn effect_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    player_count: usize,
) -> bool {
    match effect {
        CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => {
            trigger.site == EventKind::Harvest && ctx.round == 14
        }
        CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => {
            trigger.site == EventKind::WorkPhaseStart
        }
        CardEffect::StartRoundPlaceFoodAndPlayMinor { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { pair, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| pair.other_of(s).is_some())
        }
        CardEffect::AfterWorkerSpaceExtraAccumulationPlacement { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpacePlacePersonOnCardForResources { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && !trigger.worker_is_last
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpacePlaceAndBuildFences { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerForestReturnToPlayFreeOcc { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpacePlayOccupationIfLessonsOccupied { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space.is_some()
        }
        CardEffect::AfterWorkerPairTakeOther { pair, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| pair.other_of(s).is_some())
        }
        CardEffect::AfterWorkerAnimalSpaceLeaveOne { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerPairMoveFoodGainCattle { pair, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| pair.other_of(s).is_some())
        }
        CardEffect::AfterWorkerSpaceAddUnderCrop
        | CardEffect::AfterWorkerGain { .. }
        | CardEffect::AfterWorkerGainBundle { .. }
        | CardEffect::AfterWorkerGainPerNewAnimal { .. }
        | CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. }
        | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
        | CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
        | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
        | CardEffect::AfterWorkerRoundGatedGain { .. }
        | CardEffect::AfterWorkerChoiceGain { .. }
        | CardEffect::AfterWorkerGainIfUsed { .. }
        | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
        | CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalBundleGain { .. }
        | CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. }
        | CardEffect::AfterAnyWorkerOthersGain { .. }
        | CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
        | CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterOtherPlayerRenovationClaimPlacedPair
        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. }
        | CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
        | CardEffect::AfterOtherPlayerRoomBuildGain { .. }
        | CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterAnyWorkerBonusPoints { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables
        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::StartRoundGain { .. }
        | CardEffect::StartRoundGainIfFoodAtLeastRound { .. }
        | CardEffect::StartRoundGainIfNoMinorPlayed { .. }
        | CardEffect::StartRoundGainIfFamilyAndRooms { .. }
        | CardEffect::StartRoundGainIfLessonsOccupants { .. }
        | CardEffect::StartRoundGainIfAccumulationGrew { .. }
        | CardEffect::StartRoundGainIfAccumulationAtLeast { .. }
        | CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { .. }
        | CardEffect::StartRoundGainAccumulationDifference { .. }
        | CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse { .. }
        | CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. }
        | CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterOccupationGainPerFoodCost { .. }
        | CardEffect::EndGameBonus { .. }
        | CardEffect::AllPlayerEndGameBonus { .. }
        | CardEffect::AfterImprovementPlayedGain { .. }
        | CardEffect::AfterOccupationGain { .. }
        | CardEffect::AfterOccupationChooseGain { .. }
        | CardEffect::AfterOccupationBuildStableAtCounts { .. }
        | CardEffect::AfterOccupationBakeBread
        | CardEffect::OnPlayBakeBread => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
        | CardEffect::OnPlayGainChoice { .. }
        | CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. }
        | CardEffect::OnPlayPlowUpTo { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterRoomBuildGain { .. }
        | CardEffect::AfterRoomBuildDiscountedImprovementAction { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // E146 転売人: the generic-scan half fires only for a major
        // improvement build — the clay-construction event carries the
        // purchased improvement for Detail::Buy and BuyWithMode (including
        // the Fireplace-to-Cooking-Hearth exchange), while renovation and
        // bonus-stable arms leave it None. The scan runs for the actor's
        // own cards only, so the owner is always the builder. Minor plays
        // are offered separately by the engine's post-work hook.
        CardEffect::AfterImprovementGainPrintedCost => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        // E054 密輸品: the generic-scan half fires only for a major
        // improvement build (same shape as E146 転売人); minor plays are
        // offered by the engine's post-work hook.
        CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterClayConstructionGain { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterRenovationGain { .. }
        | CardEffect::AfterRenovationGainPerStabledPasture { .. }
        | CardEffect::AfterRenovationOptionalExchange { .. }
        | CardEffect::AfterRenovationBuildStable { .. }
        | CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries
        | CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayScheduleNonWoodHouse { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterFireplaceUpgradeGain { .. }
        | CardEffect::AfterRenovationInRounds { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainInRounds { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BeforeWorkerSpaceBuildFences { .. } => true,
        CardEffect::StartRoundGainInRounds { .. }
        | CardEffect::StartRoundMoveAllFromCardInRounds { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerGainInRounds { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterHarvestBakeGain { .. }
        | CardEffect::BeforeBakeBreadOptionalExchange { .. }
        | CardEffect::BeforeBakeBreadReplaceWithFreeOccupation
        | CardEffect::AfterBakeBreadOptionalExchange { .. }
        | CardEffect::HarvestFieldGain { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BeforeBakeBuildMajorImprovement { .. } => false,
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
        | CardEffect::AfterWorkerAccumulationCountGain { .. }
        | CardEffect::AfterWorkerGainByOtherAccumulation { .. }
        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
        // D093: never fires via the generic phase scan; the engine's inline
        // post-work offer owns it.
        | CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. }
        // A092: never fires via the generic phase scan; the engine's inline
        // post-work offer owns it.
        | CardEffect::AdoptNewbornPayToActSameRound { .. }
        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
        | CardEffect::ReturnFirstPersonOnSecondBuildRoom
        // C081: never fires via the generic phase scan; the engine's
        // dedicated after-worker scan owns it.
        | CardEffect::AfterAnyTakeGainFromCardStack { .. }
        | CardEffect::AfterAnyTakeAccumulationCountGain { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterSowGain { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
        | CardEffect::AfterSowGainPerDistinctCrop { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. }
        | CardEffect::AfterHarvestGain { .. }
        | CardEffect::AfterHarvestGainIfAtLeast { .. }
        | CardEffect::AfterHarvestGainPointsIfHouse { .. }
        | CardEffect::AfterHarvestChooseGainIfAtLeast { .. }
        | CardEffect::AfterHarvestOptionalExchange { .. }
        | CardEffect::AfterHarvestOptionalPurchase
        | CardEffect::HarvestFieldOptionalExchange { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGain { .. } | CardEffect::OnPlayGainBegging { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AnimalHolding { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainPerStored { .. }
        | CardEffect::OnPlayGainPerImprovementPlayed { .. }
        | CardEffect::OnPlayFirstOccupationImprovementBonus
        | CardEffect::OnPlayUnstartedStageBonus
        | CardEffect::OnPlayPayAnimal { .. }
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
        | CardEffect::OnPlayGainPerCount { .. }
        | CardEffect::OnPlayGainAmountEqualRound { .. }
        | CardEffect::OnPlayGainIfPlayerCount { .. }
        | CardEffect::OnPlayGainEachOtherPlayer { .. }
        | CardEffect::OnPlayGainIfRound { .. }
        | CardEffect::OnPlayGainIfHouse { .. }
        | CardEffect::OnPlayGainIfRoomCount { .. }
        | CardEffect::OnPlayGainByEmptyFields { .. }
        | CardEffect::OnPlayGainByAnimalTiers { .. }
        | CardEffect::OnPlayGainIfRemainingRounds { .. }
        | CardEffect::OnPlayGainByRemainingRounds { .. }
        | CardEffect::OnPlayBuildStable { .. }
        | CardEffect::OnPlayReturnStablesForGood { .. }
        | CardEffect::OnPlayBuildMajorImprovement { .. }
        | CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip
        | CardEffect::OnPlayRenovate { .. }
        | CardEffect::OnPlayExchange { .. }
        | CardEffect::OnPlayGainAnimal { .. }
        | CardEffect::OnPlayPlowField { .. }
        | CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound
        | CardEffect::OnPlayBuildPasture { .. }
        | CardEffect::OnPlayBuildFences
        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
        | CardEffect::OnPlayRunFieldPhaseOnlyOwner
        | CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }
        | CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
        | CardEffect::OnPlayGainByHandOccupationCount { .. }
        | CardEffect::OnPlayExchangeGain { .. }
        | CardEffect::OnPlayGainOrExchangeAnimal { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerGainAnimal { .. }
        | CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerSpendPlowField { .. }
        | CardEffect::AfterWorkerSpendAnimalExchange { .. }
        | CardEffect::AfterWorkerScheduleFood { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestBreedingOptionalBuy { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerOptionalBuyBuildingResource { .. }
        | CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
        | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
        | CardEffect::AfterWorkerDayLaborerChoice { .. }
        | CardEffect::AfterWorkerDayLaborerBuildOrRenovate { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. }
        | CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerGainPerAnimal { .. }
        | CardEffect::AfterWorkerPayToScheduleFood { .. }
        | CardEffect::AfterWorkerOptionalExchange { .. }
        | CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. }
        | CardEffect::AfterWorkerAccumulationPairBuyPoints { .. }
        | CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals { .. }
        | CardEffect::AfterWorkerSpaceBuildStable { .. }
        | CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. }
        | CardEffect::AfterWorkerSpaceBuildRooms { .. }
        | CardEffect::AfterWorkerSpacePlowFields { .. }
        | CardEffect::AfterWorkerSpaceOptionalPlow { .. }
        | CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. }
        | CardEffect::AfterWorkerSpaceGrantRenovation { .. }
        | CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
        | CardEffect::AfterWorkerSpaceImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceOptionalImprovementAction { .. }
        | CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceBakeBread { .. }
        | CardEffect::AfterLastAccumulationSpaceBakeBread
        | CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. }
        | CardEffect::AfterWorkerSpaceSowOneField { .. }
        | CardEffect::GrantActionAfterSpace { .. }
        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. }
        | CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. }
        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
        | CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. }
        | CardEffect::AfterWorkerGainIfOwnsAnimal { .. }
        | CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. }
        | CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // This decision is handled by `dispatch_before_work_step` at the
        // occupation payment boundary, not by the generic phase scan.
        CardEffect::BeforePayOccupationCostOptionalExchange { .. } => false,
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } | CardEffect::Passive { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::Prerequisite { .. } | CardEffect::PlayCost { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OpenAirFarmer | CardEffect::PlaceClayOnUnusedFarmyard => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::FreePlayRoundOneLaborStart => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerBonusPoints { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayChoiceGain { .. }
        | CardEffect::OnPlayChoiceAndBonusGain { .. }
        | CardEffect::OnPlayImmediateAction { .. }
        | CardEffect::OnPlayEachPlayerChooseGain { .. }
        | CardEffect::OnPlayPlaceResourcePairsOnImprovements
        | CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. }
        | CardEffect::OnPlayGainEachWithAtLeast { .. }
        | CardEffect::OnPlayGainPerMatchingImprovement { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        | CardEffect::PostPlayPassLeft => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::StartRoundPlowFieldIfHouse { .. }
        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
        | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
        | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
        | CardEffect::StartRoundCollectOwnRoundSpace
        | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
        | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingEndGainIfNoFood { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::HarvestFeedingBakeBread
        // E085 皮なめし職人 (Master Tanner): convert animal to food and check
        // card becomes room are executed by the engine's harvest step.
        | CardEffect::ConvertAnimalToFoodBoar
        | CardEffect::ConvertAnimalToFoodCattle
        | CardEffect::CheckCardBecomesRoom
        // E142 密輸業者 (Smuggler): harvest feeding exchange executed by
        // the engine's harvest step.
        | CardEffect::HarvestFeedingExchange
        | CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterSowGainPerStable { .. }
        | CardEffect::AfterSowGainPerVegetableField { .. }
        | CardEffect::AfterSowGainIfSownAtLeast { .. }
        | CardEffect::AfterSowExtraCropOnPastureAdjacent { .. }
        | CardEffect::AfterSowGainIfVegetableSown { .. }
        | CardEffect::AfterSowGainWithRoundAlternative { .. }
        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
        | CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndFoodDebt
        | CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::NonHarvestRoundEndBakeBread
        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::RoundEndGainFromVegetables { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeApiarySowOneField
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        | CardEffect::ReturningHomeReturnStableForMinorAction { .. }
        | CardEffect::ReturningHomeRelocateArchwayWorker
        | CardEffect::ReturningHomeCurator
        | CardEffect::ReturningHomeStrawHatRelocateOrFood
        // D097 無心する学生: the returning-home machinery owns the offer;
        // the generic phase scan never fires it.
        | CardEffect::HarvestStartFreeOccupation
        // C092 秋の母: the returning-home machinery owns the offer; the
        // generic phase scan never fires it.
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        // C097 種子研究者: the returning-home machinery owns both halves, so
        // the generic phase scan never fires it.
        | CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. }
        | CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. }
        | CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied { .. }
        | CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundBuildFencesIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundChooseGainIfStoneHouse { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::WorkPhaseStartOptionalExchange { .. }
        | CardEffect::WorkPhaseStartGain { .. }
        | CardEffect::WorkPhaseStartGainPointsIfResources { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // B081 手引き車: the work-phase-start accumulation take needs both
        // `accumulations` and `space_extra_goods`; the dedicated pass in
        // `dispatch_work_phase_start_with_accumulations` owns it, so the
        // generic phase scan must never collect it.
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => false,
        CardEffect::OnPlayPlaceOnCard { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerPlaceOnCard { .. } | CardEffect::AfterWorkerGainFromCard { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterRenovationRestockCard { .. }
        | CardEffect::CardEmptyTrigger { .. }
        | CardEffect::CardThresholdTrigger { .. }
        | CardEffect::EndGameScoreFromCard { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::StartRoundGainFromCard { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::FeedingPhaseGainFromCard { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterHarvestPlaceOnCard { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::ReturningHomePlaceOnCard { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerPlowExtraFromCard { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayPlaceFencesOnCard { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BuildFenceFreeFromCard { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::StartRoundCardChoice { .. } => {
            round_phase_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterCardPlayGainFromCard { .. }
        | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. }
        | CardEffect::AfterMajorImprovementPlaceOnCard { .. }
        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::MajorImprovementFreeFromCard { .. }
        | CardEffect::AfterRoomBuildPlaceOnCard { .. }
        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BeforeCookingImprovementMoveFromCard { .. }
        | CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterImprovementGain { .. }
        | CardEffect::AfterImprovementGainIfPrintedCost { .. }
        | CardEffect::AfterImprovementChooseGain { .. }
        | CardEffect::FeedingPhaseGainPerCardCounter { .. }
        | CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        | CardEffect::Anytime(..)
        | CardEffect::PlowField { .. }
        | CardEffect::AfterFenceBuildExchange { .. }
        | CardEffect::AfterFenceBuildStable { .. }
        | CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
        | CardEffect::AfterFenceNewPastureGain { .. }
        | CardEffect::AfterStableBuiltGainFood { .. }
        | CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. }
        | CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGain { .. }
        | CardEffect::AfterTurnBuildWorkshopGrant
        | CardEffect::AfterTurnUnusedFarmSpaceGain { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        | CardEffect::AfterTurnRetrainingSwapOffer
        | CardEffect::AfterWoodDepositThresholdExchange
        | CardEffect::AfterTurnWoodPaidRefund { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestFieldOptionalAddCrop { .. }
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets
        | CardEffect::SkipNextHarvest
        | CardEffect::NextHarvestFamilyGrowthWithRoom
        | CardEffect::SowYieldDelta { .. }
        | CardEffect::ReplantLastCropAfterHarvest
        | CardEffect::StableFertilizerExtraHarvest
        | CardEffect::HarvestFinalBonusExchange { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerOptionalMultiExchange { .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::CardActionSpace { .. } => false,
        CardEffect::OtherPlayerReactionCard { .. }
        | CardEffect::OtherPlayerInterruptCard { .. }
        | CardEffect::HardCluster2Card { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainPerRemainingRound { .. }
        | CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterOccupationPlayOrderReward { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayGainBySpace { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // E148: fired by the engine's dedicated post-work scans (on-play
        // reservation and other-player trigger), never the generic scan.
        CardEffect::LazybonesReserveStables { .. } => false,
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => {
            on_play_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // E097: the follow-up offer is created by `dispatch_play`'s dedicated
        // E097 branch, not by the generic condition scan.
        CardEffect::OnPlayBeneficiaryPlay => false,
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint
        | CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. }
        | CardEffect::CardStackLoad { .. }
        | CardEffect::CardStackLoadMultiset { .. }
        | CardEffect::SpendResource { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => {
            harvest_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. }
        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. } => {
            worker_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        // E026 日時計: the end-of-work-phase sow offer; the round gate is
        // judged in `farm_and_other_condition_holds`.
        CardEffect::WorkPhaseEndOfferSow { .. } => {
            farm_and_other_condition_holds(effect, trigger, ctx, card_id, player_count)
        }
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => true,
    }
}

fn worker_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let previous_accumulations = ctx.previous_accumulations;
    let used_spaces = ctx.used_spaces;
    let round = ctx.round;
    match effect {
        CardEffect::AfterWorkerSpaceAddUnderCrop => {
            trigger.site == EventKind::WorkerPlaced
                && matches!(trigger.space, Some(Space::Lessons | Space::ExtraLessons))
        }
        CardEffect::AfterWorkerGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainBundle { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| spaces.contains(&space))
        }
        CardEffect::AfterWorkerGainPerNewAnimal { spaces, animal, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| player.animal_count(*animal) > prev.animal_count(*animal))
        }
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::BeforeWorkerGainIfRevealedInRounds { rounds, .. }
        | CardEffect::AfterWorkerGainIfRevealedInRounds { rounds, .. } => {
            trigger.site == EventKind::WorkerPlaced && used_space_is_revealed_in(trigger, rounds)
        }
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && used_space_is_pre_harvest_revealed_card(trigger, round)
        }
        CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => {
            trigger.site == EventKind::WorkerPlaced && used_space_is_most_recent_round_card(trigger)
        }
        CardEffect::AfterWorkerRoundGatedGain { rule } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(rule.trigger_space)
                && rule.card_id == card_id
        }
        CardEffect::AfterWorkerChoiceGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainIfUsed {
            space,
            required_space,
            ..
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && used_spaces.contains(required_space)
        }
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => {
            // A161 菜園の世話人: classify with the canonical accumulation
            // vocabulary (`space_accum_kind`) so MeetingPlace — which
            // accumulates food only in the cardless layout and is
            // non-accumulating in the card game (`Space::is_accumulation_space`)
            // — can neither satisfy the current-space condition nor seed the
            // prior same-good history. The current space must also be a
            // different space than the prior use ("another accumulation
            // space", Compendium v4.1 A161).
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| {
                    crate::space_accum::space_accum_kind(space).is_some_and(|kind| {
                        player.work_phase_used_spaces.iter().any(|prior| {
                            *prior != space
                                && crate::space_accum::space_accum_kind(*prior) == Some(kind)
                        })
                    })
                })
        }
        CardEffect::AfterWorkerGainOtherAccumulationFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalTakeOtherAccumulation {
            sheep_market,
            reed_bank,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .space
                    .is_some_and(|space| space == *sheep_market || space == *reed_bank)
        }
        CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => {
            // A082 労働証明書: every action-space use may qualify; the handler
            // itself checks whether any accumulation space still holds the
            // printed 4+ building resources after the ordinary action.
            trigger.site == EventKind::WorkerPlaced
        }
        CardEffect::AfterWorkerOptionalBundleGain { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => false,
        CardEffect::AfterAnyWorkerGain { .. } | CardEffect::AfterAnyWorkerPigMarketGain { .. } => {
            false
        }
        CardEffect::AfterAnyWorkerOthersGain { .. } => false,
        CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterOwnFamilyGrowthGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterWorkerMoveSamePersonToOtherSpace { .. }
        | CardEffect::AfterWorkerMoveSamePersonToChoiceSpace { .. }
        | CardEffect::AfterWorkerSpaceExtraPlacementAnySpace { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterOtherPlayerRenovationClaimPlacedPair
        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. }
        | CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
        | CardEffect::AfterOtherPlayerRoomBuildGain { .. }
        | CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
        | CardEffect::AfterAnyWorkerQuarryGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
        | CardEffect::OnPlayBakeBread => false,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. }
        | CardEffect::AfterAnyWorkerBonusPoints { .. } => false,
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => false,
        CardEffect::AfterClayConstructionGain { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    (prev.house == House::Clay && player.rooms() > prev.rooms())
                        || (prev.house == House::Clay && player.house == House::Stone)
                })
        }
        CardEffect::AfterWorkerGainInRounds { spaces, rounds, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && rounds.matches(round)
                && (spaces.is_empty() || trigger.space.is_some_and(|s| spaces.contains(&s)))
        }
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        CardEffect::AfterWorkerAccumulationCountGain {
            matcher,
            mode,
            tiers,
            ..
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|space| {
                    accumulation_count_gains(ctx, space, *matcher, *mode, tiers).is_some()
                })
        }
        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .space
                    .zip(previous_accumulations)
                    .is_some_and(|(space, prior)| {
                        tiers.iter().any(|tier| tier.matches(space, prior))
                    })
        }
        CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => {
            trigger.site == EventKind::WorkerPlaced
        }
        CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. }
        | CardEffect::AdoptNewbornPayToActSameRound { .. }
        | CardEffect::ReturnFirstPersonOnSecondFamilyGrowth
        | CardEffect::ReturnFirstPersonOnSecondBuildRoom => false,
        // C081 資源拠点: the dedicated after-worker scan
        // (`dispatch_after_any_take_card_stacks`) resolves this effect, so
        // the generic scan must never fire it.
        CardEffect::AfterAnyTakeGainFromCardStack { .. }
        | CardEffect::AfterAnyTakeAccumulationCountGain { .. } => false,
        CardEffect::AfterWorkerGainAnimalIfHomeEmpty { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainIfStockAtMost { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::AfterWorkerGainPerMarketAnimal { space, .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { min_round, .. } => {
            trigger.site == EventKind::WorkerPlaced && can_offer_growth_for_penalty(ctx, *min_round)
        }
        CardEffect::AfterWorkerSpendPlowField { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpendAnimalExchange { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalBuyBuildingResource { spaces, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|sp| spaces.contains(&sp))
        }
        CardEffect::AfterWorkerOptionalBuySpecificAnimal {
            space,
            animal,
            food_cost,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && !worker::fixed_animal_purchase_options(player, *animal, *food_cost, ctx.card_set)
                    .is_empty()
        }
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable { space, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && worker::after_worker_optional_buy_table_ready(card_id, *space, trigger)
        }
        CardEffect::AfterWorkerDayLaborerChoice { .. }
        | CardEffect::AfterWorkerDayLaborerBuildOrRenovate { .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(Space::DayLaborer)
        }
        CardEffect::AfterWorkerGainPerAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerPayToScheduleFood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalExchange { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerOptionalPayGoodGainAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // C154: fires when the owner places on any accumulation space; the
        // dynamic pair/snapshot evidence is re-checked in the handler.
        CardEffect::AfterWorkerAccumulationPairBuyPoints { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| s.accumulation().is_some())
        }
        // C168 動物捕り: the generic scan reports the Day Laborer use; the
        // handler performs the affordability check (replaced food plus the
        // per-remaining-harvest payment) because it needs the round number.
        CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpaceBuildStable {
            spaces, min_wood, ..
        } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && player.supply.wood >= *min_wood
        }
        CardEffect::AfterWorkerSpaceBuildRooms { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // C090/C091/D090 (PR #809): every use of one of `spaces`, optionally
        // paying `cost` to plow. The ordinal gate lives in the handler
        // (needs ctx); a player who cannot pay has no trigger.
        CardEffect::AfterWorkerSpaceOptionalPlow { spaces, cost, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && cost.is_none_or(|(good, amount)| player.supply.get(good) >= amount)
        }
        // D112 若い農夫 (PR #809): sow grant on Major Improvement use; the
        // grant itself is gated on `can_sow` inside the handler.
        CardEffect::AfterWorkerSpaceGrantSowOnSpace { space } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        // B128 配管工: the granted discounted renovation follows the same
        // worker-space placement gate as the sibling after-worker grants; the
        // handler gates the offer on the discounted payment being affordable.
        CardEffect::AfterWorkerSpaceGrantRenovation { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpacePlowFields { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceFamilyGrowth { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && player.rooms() > player.family as usize
        }
        CardEffect::AfterWorkerSpaceImprovementAction { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceOptionalImprovementAction { spaces } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpacePayFoodRepeatImprovementAction { spaces, food_cost } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && player.supply.get(crate::model::Good::Food) >= *food_cost
        }
        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { spaces } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerSpaceBakeBread { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // C025 Steam Machine: the printed gate is exactly "the last action
        // space used is an accumulation space"; both halves ride engine
        // predicates (work-quota ordinal and the player-count-aware
        // accumulation predicate), never a static space list.
        CardEffect::AfterLastAccumulationSpaceBakeBread => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.worker_is_last
                && trigger
                    .space
                    .is_some_and(|s| s.is_accumulation_space(player_count, true))
        }
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerSpaceSowOneField { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // E115 種の下僕: the granted action follows the same worker-space
        // placement gate as the sibling Bake Bread / Sow grants.
        CardEffect::GrantActionAfterSpace { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // A073 農業用肥料: fires on every own worker placement; the
        // farmyard-conversion threshold itself is judged inside the
        // handler from the pre-action snapshot (missing snapshot fails
        // closed there, the B015 guard).
        CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
        }
        // E015 釘入れかご: only the owner's OWN use of a printed wood
        // accumulation space opens the offer. The after-worker scan only
        // walks the actor's played cards (actor == card_owner by
        // construction), and the explicit guard keeps that contract in the
        // condition itself so a future dispatcher change cannot silently
        // offer another seat's nail basket.
        CardEffect::AfterWorkerSpacePlaceStoneBuildFences { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // B015 工作台: only the owner's OWN use of a printed wood
        // accumulation space opens the pasture-build offer (same contract
        // as the sibling E015 nail basket above).
        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        // B026 耕地の垣根: only the owner's OWN use of Grain Utilization
        // opens the offer (E015's explicit actor guard). Whether the use
        // still has a replaceable action is checked before the trigger-order scan.
        CardEffect::AfterWorkerSpaceBuildFencesReplacement { space, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.space == Some(*space)
                && grain_utilization_has_fence_replacement(trigger.sow_detail.as_ref())
        }
        // B028 林学教育: only the owner's OWN use of the printed Forest
        // accumulation space opens the offer (E015's owner guard). The
        // definition's `spaces` list carries Forest only, so Copse and Grove
        // never satisfy the printed 「森林」 trigger.
        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.space.is_some_and(|s| spaces.contains(&s))
                && (card_id != "E131"
                    || (trigger.worker_is_last
                        && trigger.space.is_some_and(|space| {
                            crate::space_use_extra_action_ops::is_e131_trigger_space(
                                space,
                                player_count,
                            )
                        })))
        }
        CardEffect::AfterWorkerGainIfOwnsAnimal { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && a068_fence_count_reaches_round(trigger, player, round)
        }
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerBonusPoints { space, .. } => {
            trigger.event_kind == crate::registry::EventKind::WorkerPlaced
                && space.is_none_or(|s| trigger.space == Some(s))
        }
        CardEffect::AfterWorkerPlaceOnCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerGainFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterWorkerPlowExtraFromCard { space, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(*space)
                && super::counters::card_field_tiles(
                    &*ctx.card_accumulations,
                    ctx.card_owner,
                    card_id,
                ) > 0
                && !crate::sow_hooks::valid_plow_sites_for_player(ctx.player).is_empty()
        }
        CardEffect::AfterAnyWorkerPlaceOnCard { until_round, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && until_round.is_none_or(|last| u32::from(round) <= u32::from(last))
        }
        CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { spaces, .. } => {
            trigger.event_kind == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| spaces.contains(&s))
        }
        CardEffect::AfterWorkerOptionalMultiExchange { space, .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { space, .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(*space)
        }
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => false,
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
            min_rooms,
            min_stables,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    // C094 stables of the same turn are already in `prev`.
                    let earlier = usize::from(prev.special_ops.free_action_stables_this_turn);
                    let before = prev.occupied_stables();
                    let built = player.occupied_stables().saturating_sub(before);
                    player.rooms().saturating_sub(prev.rooms()) >= *min_rooms
                        && earlier + built >= *min_stables
                })
        }
        CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space.is_some_and(|s| {
                    crate::cards::building_resource_accumulation_spaces().contains(&s)
                })
                && crate::bonus_scoring_ops::card_play_round(player, card_id)
                    .is_some_and(|played_round| played_round.checked_add(1) == Some(round))
        }
        CardEffect::AfterWorkerOptionalDiscardForBuildingResource { .. } => {
            worker::discard_for_building_resource_offer(ctx, trigger).is_some()
        }
        _ => unreachable!("unexpected effect variant in worker_condition_holds"),
    }
}

fn on_play_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let round = ctx.round;
    match effect {
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => true,
        CardEffect::OnPlayGainChoice { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AdditionalPlayCostInRounds { .. }
        | CardEffect::PlayCostPerFamilyMember { .. } => false,
        CardEffect::OnPlayPlowUpTo { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayScheduleNonWoodHouse { .. } => {
            trigger.site == EventKind::CardPlayed && player.house != House::Wood
        }
        CardEffect::OnPlayGainInRounds { rounds, .. } => {
            trigger.site == EventKind::CardPlayed && rounds.matches(round)
        }
        CardEffect::OnPlayGain { .. } | CardEffect::OnPlayGainBegging { .. } => true,
        CardEffect::OnPlayGainPerStored { .. } => true,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => true,
        CardEffect::OnPlayFirstOccupationImprovementBonus => {
            trigger.site == EventKind::CardPlayed
                && crate::cards::first_occupation_improvement_bonus(ctx.card_set, player, card_id)
                    > 0
        }
        CardEffect::OnPlayUnstartedStageBonus => {
            trigger.site == EventKind::CardPlayed && crate::cards::unstarted_stage_bonus(round) > 0
        }
        CardEffect::OnPlayPayAnimal { .. }
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::OnPlayGainPerCount { .. } => true,
        CardEffect::OnPlayGainAmountEqualRound { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainIfPlayerCount { players, .. } => {
            trigger.site == EventKind::CardPlayed && usize::from(*players) == player_count
        }
        CardEffect::OnPlayGainEachOtherPlayer { .. } => false,
        CardEffect::OnPlayGainIfRound {
            round: effect_round,
            ..
        } => trigger.site == EventKind::CardPlayed && *effect_round == round,
        CardEffect::OnPlayGainIfHouse { house, rooms, .. } => {
            player.house == *house && player.rooms() == usize::from(*rooms)
        }
        CardEffect::OnPlayGainIfRoomCount { rooms, .. } => player.rooms() == usize::from(*rooms),
        CardEffect::OnPlayGainByEmptyFields { tiers, .. } => {
            crate::cards::resolve_threshold_tier(crate::cards::empty_field_count(player), tiers) > 0
        }
        CardEffect::OnPlayGainByAnimalTiers { animal, tiers, .. } => {
            crate::cards::animal_threshold_gain(player, *animal, tiers) > 0
        }
        CardEffect::OnPlayGainIfRemainingRounds {
            remaining_rounds, ..
        } => {
            let remaining = 15u8.saturating_sub(round);
            remaining == *remaining_rounds
        }
        CardEffect::OnPlayGainByRemainingRounds { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayBuildStable { .. } => true,
        CardEffect::OnPlayReturnStablesForGood { .. } => true,
        CardEffect::OnPlayBuildMajorImprovement { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows => false,
        CardEffect::OnPlayRenovate { .. } => true,
        CardEffect::OnPlayExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainAnimal { .. } => {
            // E155: boar gain only when played in rounds 1-4 (printed).
            card_id != "E155" || round <= 4
        }
        CardEffect::OnPlayPlowField { .. } => true,
        CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayBuildPasture { .. } => true,
        CardEffect::OnPlayBuildFences => true,
        // C072: owned by `dispatch_play`'s dedicated scan (the play-time
        // grant must pause through the post-work chain, which the generic
        // Before-phase scan cannot represent), so it never fires here.
        CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => false,
        CardEffect::OnPlayRunFieldPhaseOnlyOwner => false,
        // E167: owned by `dispatch_play`'s dedicated affected-player queue
        // scan (each affected player decides in turn order, which the
        // generic Before-phase scan cannot represent), so it never fires here.
        CardEffect::OnPlayEachPlayerChooseGain { .. } => false,
        // C146: owned by `dispatch_play`'s dedicated placement scan (the
        // owner choice pauses through the post-work chain, which the
        // generic Before-phase scan cannot represent), so it never fires here.
        CardEffect::OnPlayPlaceResourcePairsOnImprovements => false,
        CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. } => true,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => true,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => true,
        CardEffect::OnPlayExchangeGain { .. } => true,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => true,
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => false,
        CardEffect::Prerequisite { .. } | CardEffect::PlayCost { .. } => true,
        CardEffect::FreePlayRoundOneLaborStart => true,
        CardEffect::OnPlayChoiceGain { .. } => true,
        CardEffect::OnPlayChoiceAndBonusGain { .. } => true,
        CardEffect::OnPlayImmediateAction { .. } => true,
        CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn
        | CardEffect::OnPlayCarriageTrip
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. } => true,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => true,
        CardEffect::OnPlayGainPerMatchingImprovement { .. }
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => true,
        CardEffect::PostPlayPassLeft => true,
        CardEffect::OnPlayPlaceOnCard { .. } => true,
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => true,
        CardEffect::OnPlayPlaceFencesOnCard { .. } => true,
        CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => false,
        CardEffect::OnPlayGainPerRemainingRound { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
            trigger.site == EventKind::CardPlayed
        }
        CardEffect::OnPlayGainBySpace { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => false,
        CardEffect::OnPlayBeneficiaryPlay => false,
        _ => unreachable!("unexpected effect variant in on_play_condition_holds"),
    }
}

fn round_phase_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    _player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let used_spaces = ctx.used_spaces;
    let round = ctx.round;
    match effect {
        CardEffect::StartRoundGain { house, rooms, .. } => {
            trigger.site == EventKind::RoundStart && {
                let house_ok = house.is_none_or(|h| player.house == h);
                let rooms_ok = rooms.is_none_or(|r| player.rooms() == usize::from(r));
                house_ok && rooms_ok
            }
        }
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
            trigger.site == EventKind::RoundStart && player.supply.food >= u32::from(round)
        }
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // C157 資源分析者: the cross-player stock comparison is judged in the
        // handler against the round-start all-players snapshot, so the
        // condition scan only gates the round-start event.
        CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // C159 漁師の友人: the two-space accumulation comparison is judged in
        // the handler against the live accumulations map, so the condition
        // scan only gates the round-start event.
        CardEffect::StartRoundGainAccumulationDifference { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::BeforeWorkerSpaceBuildFences { .. } => true,
        CardEffect::StartRoundGainInRounds { rounds, .. }
        | CardEffect::StartRoundMoveAllFromCardInRounds { rounds, .. } => {
            trigger.site == EventKind::RoundStart && rounds.matches(round)
        }
        // A090 鋤職人: the owner's round start in a stone house can open
        // the optional paid plow offer. Food affordability and a legal empty
        // field cell are checked by the handler when it queues the
        // reservation, so a failed condition simply stays a no-op.
        CardEffect::StartRoundPlowFieldIfHouse { house, .. } => {
            trigger.site == EventKind::RoundStart && player.house == *house
        }
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => false,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => true,
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => {
            trigger.site == EventKind::RoundStart && player.house == crate::model::House::Stone
        }
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
            trigger.site == EventKind::RoundStart
        }
        CardEffect::StartRoundCollectOwnRoundSpace => trigger.site == EventKind::RoundStart,
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => false,
        CardEffect::NonHarvestRoundEndBakeBread => false,
        // A070 掘り取り機: the printed lift offer only exists at the end of
        // a non-harvest round AND while the owner still has a planted
        // vegetable field to lift from; otherwise the round end declines.
        CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
            trigger.site == EventKind::RoundEnd
                && !crate::model::HARVEST_ROUNDS.contains(&round)
                && player.farm.iter().any(|cell| {
                    matches!(
                        cell.tile,
                        Tile::Field {
                            crop: Some(Crop::Vegetable),
                            remaining: 1..,
                        }
                    )
                })
        }
        // D079 Carrot Museum: the printed round set is enforced here, so
        // the handler only reads the two scaled counts.
        CardEffect::RoundEndGainFromVegetables { rounds } => {
            trigger.site == EventKind::RoundEnd && rounds.matches(round)
        }
        CardEffect::ReturningHomeGainIf { .. }
        | CardEffect::ReturningHomeCopyEffect { .. }
        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
        | CardEffect::ReturningHomeRelocateArchwayWorker
        | CardEffect::ReturningHomeCurator
        | CardEffect::ReturningHomeStrawHatRelocateOrFood
        // A035 水泳教室: the returning-home phase machinery owns the trigger
        // check, so the generic dispatcher never fires it.
        | CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
        | CardEffect::ReturningHomeOptionalPayment { .. }
        | CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
        | CardEffect::ReturningHomePaidFarmlandUse { .. }
        | CardEffect::ReturningHomeApiarySowOneField
        | CardEffect::ReturningHomeDiscardAllClayChoice { .. }
        | CardEffect::ReturningHomeReturnStableForMinorAction { .. }
        // D097 無心する学生: the returning-home phase machinery owns the
        // trigger check, so the generic dispatcher never fires it.
        | CardEffect::HarvestStartFreeOccupation
        // C092 秋の母: the returning-home phase machinery owns the trigger
        // check, so the generic dispatcher never fires it.
        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
        // C097 種子研究者: the returning-home phase machinery owns the
        // trigger check, so the generic dispatcher never fires it.
        | CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. }
        | CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { .. } => false,
        CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { .. } => {
            trigger.site == EventKind::WorkPhaseEnd && player.work_phase_farmyard_goods_placed >= 1
        }
        CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { spaces, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && spaces.iter().all(|space| used_spaces.contains(space))
        }
        // E143: from round 3 onward, every clay accumulation space must
        // be unoccupied at the work-phase end.
        CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied {
            spaces,
            min_round,
            ..
        } => {
            trigger.site == EventKind::WorkPhaseEnd
                && round >= *min_round
                && spaces.iter().all(|space| !used_spaces.contains(space))
        }
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundBuildFencesIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundChooseGainIfStoneHouse { .. }
        | CardEffect::StartRoundGainAnimalPerUnoccupiedRoomByHouse { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
            trigger.site == EventKind::RoundStart
        }
        // E056 ローマ土器: the printed timing is the start of each work phase
        // (spec trigger `work_phase_start`, docs/rule-decisions.md 2026-12-14),
        // so E056 fires only at the distinct `EventKind::WorkPhaseStart`
        // site, never at `RoundStart`. Round-start effects (for example
        // StartRoundGainIfFoodAtLeastRound) are judged before the work phase
        // opens and must not see food moved from the card.
        CardEffect::StartRoundGainFromCard { condition, .. } => {
            let site = if card_id == "E056" {
                EventKind::WorkPhaseStart
            } else {
                EventKind::RoundStart
            };
            trigger.site == site
                && match condition {
                    crate::cards::RoundStartCardCondition::None => true,
                    crate::cards::RoundStartCardCondition::LastInTurnOrder => true,
                }
        }
        CardEffect::ReturningHomePlaceOnCard { .. } => trigger.site == EventKind::RoundEnd,
        CardEffect::StartRoundCardChoice { .. } => trigger.site == EventKind::RoundStart,
        _ => unreachable!("unexpected effect variant in round_phase_condition_holds"),
    }
}

fn harvest_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    _card_id: &str,
    _player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let round = ctx.round;
    match effect {
        CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables => {
            trigger.site == EventKind::Harvest
        }
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => false,
        CardEffect::BeforeBakeBuildMajorImprovement { .. } => false,
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => trigger.site == EventKind::Harvest,
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
            trigger.site == EventKind::Harvest
        }
        CardEffect::AfterHarvestBakeGain { .. } => trigger.site == EventKind::Bake && trigger.baked,
        CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        // A097: replacement is offered by dispatch_before_work_step.
        CardEffect::BeforeBakeBreadReplaceWithFreeOccupation => false,
        CardEffect::AfterBakeBreadOptionalExchange { .. } => {
            trigger.site == EventKind::AfterBakeBread && trigger.baked
        }
        CardEffect::HarvestFieldGain { .. } => trigger.site == EventKind::Harvest,
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. } => {
            trigger.site == EventKind::BeforeBakeBread && trigger.baked
        }
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
            trigger.site == EventKind::Harvest
        }
        CardEffect::AfterHarvestGain { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestGainPointsIfHouse { house, .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
                && player.house == *house
        }
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestOptionalExchange { .. } => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // B082 資産価値: "after each harvest" — the same harvest-tail site as
        // C113 冬場の管理人 and the A145/C066 family.
        CardEffect::AfterHarvestOptionalPurchase => {
            trigger.site == EventKind::AfterHarvestComplete
                && crate::model::HARVEST_ROUNDS.contains(&round)
        }
        CardEffect::HarvestFieldOptionalExchange { .. } => false,
        CardEffect::HarvestBreedingOptionalBuy { .. } => false,
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingGainIfHouse { .. }
        | CardEffect::HarvestFeedingEndGainIfNoFood { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. }
        | CardEffect::HarvestFeedingBakeBread => false,
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => false,
        CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndFoodDebt => {
            trigger.site == EventKind::RoundEnd && !crate::model::HARVEST_ROUNDS.contains(&round)
        }
        // A058 アスパラガスナイフ: the printed return-home offer only opens
        // in rounds 8, 10 and 12 (`crate::field_crop_ops::A058_ROUNDS`).
        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => {
            trigger.site == EventKind::RoundEnd
                && !crate::model::HARVEST_ROUNDS.contains(&round)
                && crate::field_crop_ops::A058_ROUNDS.contains(&round)
        }
        CardEffect::AfterHarvestPlaceOnCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::HarvestFieldOptionalAddCrop { .. }
        // The dedicated harvest window owns this decision. Ordinary field
        // dispatch also runs on previews and must not open a second window.
        | CardEffect::HarvestFieldBonusExchange { .. }
        | CardEffect::EndScoringGainVegetablesByCardSets => false,
        CardEffect::SkipNextHarvest
        | CardEffect::NextHarvestFamilyGrowthWithRoom
        | CardEffect::SowYieldDelta { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::ReplantLastCropAfterHarvest | CardEffect::StableFertilizerExtraHarvest => false,
        CardEffect::HarvestFinalBonusExchange { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => false,
        CardEffect::HarvestStartBasketCarrierPurchase { .. } => false,
        CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => false,
        CardEffect::ConvertAnimalToFoodBoar
        | CardEffect::ConvertAnimalToFoodCattle
        | CardEffect::CheckCardBecomesRoom
        | CardEffect::HarvestFeedingExchange => false,
        _ => unreachable!("unexpected effect variant in harvest_condition_holds"),
    }
}

fn farm_and_other_condition_holds(
    effect: &CardEffect,
    trigger: &PhaseTriggerData,
    ctx: &DispatchContext<'_>,
    card_id: &str,
    _player_count: usize,
) -> bool {
    let player = &*ctx.player;
    let used_spaces = ctx.used_spaces;
    let round = ctx.round;
    match effect {
        CardEffect::AfterOccupationGainPerFoodCost { .. } => false,
        CardEffect::EndGameBonus { .. } => false,
        CardEffect::AllPlayerEndGameBonus { .. } => false,
        CardEffect::AfterImprovementPlayedGain { .. } => false,
        CardEffect::AfterOccupationGain { .. } => false,
        // E163 女パトロン: dispatch_play's after-occupation scan owns the
        // building-resource choice (PendingKind::ChooseGain), so the generic
        // phase scan never fires it.
        CardEffect::AfterOccupationChooseGain { .. } => false,
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => false,
        // B025: dispatch_play's occupation-play scan owns the bake grant
        // (PendingKind::BakeBread), so the generic phase scan never fires it.
        CardEffect::AfterOccupationBakeBread => false,
        CardEffect::OnPlayBakeBread => false,
        CardEffect::AfterRoomBuildGain { house, .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|previous| rooms_built_of_material(previous, player, *house) > 0)
        }
        CardEffect::AfterRoomBuildDiscountedImprovementAction { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|previous| player.rooms() > previous.rooms())
        }
        CardEffect::AfterRenovationOptionalExchange {
            give, give_amount, ..
        } => renovation_qualifies(player, trigger) && player.supply.get(*give) >= *give_amount,
        CardEffect::AfterRenovationGain { .. }
        | CardEffect::AfterRenovationGainPerStabledPasture { .. }
        | CardEffect::AfterRenovationBuildStable { .. } => renovation_qualifies(player, trigger),
        // B076 天井: the cancellation fires only on the owner's next
        // renovation and only while this card still has deliveries standing
        // on future round spaces; once they are gone (collected or already
        // removed) the effect stays dormant instead of joining every later
        // renovation's trigger scan.
        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {
            renovation_qualifies(player, trigger)
                && player
                    .round_space_deliveries
                    .values()
                    .flat_map(|entries| entries.iter())
                    .any(|delivery| delivery.card_id == card_id)
        }
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
            min_round,
            max_round,
            ..
        } => {
            renovation_qualifies(player, trigger)
                && player.house == crate::model::House::Stone
                && (*min_round..=*max_round).contains(&round)
        }
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => {
            let schedules_on_play = ctx.card_set.definition(card_id).is_some_and(|definition| {
                definition
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, CardEffect::OnPlayScheduleNonWoodHouse { .. }))
            });
            renovation_qualifies(player, trigger)
                && player.house != House::Wood
                && (!schedules_on_play
                    || trigger
                        .previous_player
                        .as_ref()
                        .is_some_and(|prev| prev.house == House::Wood))
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => {
            renovation_qualifies(player, trigger) && player.house != House::Wood
        }
        CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. } => {
            renovation_qualifies(player, trigger)
        }
        CardEffect::AfterFireplaceUpgradeGain { .. } => {
            fireplace_upgrade_qualifies(player, trigger)
        }
        CardEffect::AfterRenovationInRounds { rounds, house, .. } => {
            renovation_qualifies(player, trigger)
                && rounds.matches(round)
                && house.is_none_or(|h| player.house == h)
        }
        // A065's printed wording grants the seed before the Sow resolves;
        // it is handled at the sow payment boundary, never in this post-work scan.
        CardEffect::AfterSowGain { .. } => false,
        CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. }
            if trigger.site == EventKind::AfterSow =>
        {
            player
                .last_sow_payload
                .as_ref()
                .is_some_and(|sow| sow.action_space.is_none() && sow.distinct_crop_types > 0)
        }
        CardEffect::AfterSowGainPerDistinctCrop { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && is_sow_space(trigger.space)
                && trigger.sow_detail.is_some()
        }
        CardEffect::AnimalHolding { .. } => true,
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && matches!(
                    trigger.space,
                    Some(Space::SheepMarket | Space::PigMarket | Space::CattleMarket)
                )
        }
        CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| player.rooms().saturating_sub(prev.rooms()) >= 1)
        }
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => false,
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => special_food_points(ctx, card_id, trigger) > 0,
        CardEffect::Passive { .. } => true,
        CardEffect::OpenAirFarmer => true,
        CardEffect::PlaceClayOnUnusedFarmyard => true,
        CardEffect::AfterSowGainPerStable { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_none_or(|sow| sow.is_unconditional)
        }
        CardEffect::AfterSowGainIfSownAtLeast { min_fields, .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_none_or(|sow| sow.sown_field_count >= *min_fields as usize)
        }
        CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_some_and(|sow| sow.sown_adjacent_to_pasture)
        }
        CardEffect::AfterSowGainIfVegetableSown { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_some_and(|sow| sow.matches_unconditional_vegetables(1))
        }
        CardEffect::AfterSowGainWithRoundAlternative { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_none_or(|sow| sow.is_unconditional && sow.sown_field_count > 0)
        }
        // D058: fires only when this action sowed at least one vegetable
        // field; the handler then counts every vegetable field standing
        // after the sow (including the new ones).
        CardEffect::AfterSowGainPerVegetableField { .. } => {
            trigger.site == EventKind::AfterSow
                && player
                    .last_sow_payload
                    .as_ref()
                    .is_some_and(|sow| sow.sown_vegetable_fields >= 1)
        }
        CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { good, than, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && player.supply.get(*good) > player.supply.get(*than)
        }
        // E158 Stone Custodian: at least one listed accumulation space holds
        // a unit at work-phase end. The snapshot map lists every revealed
        // accumulation space (used spaces keep a 0 entry), so a positive
        // count on a listed space is the whole condition; zero spaces with
        // goods grant nothing and the scan skips the effect.
        CardEffect::EndOfWorkPhaseGainPerAccumulationSpaceWithGood { spaces, .. } => {
            trigger.site == EventKind::WorkPhaseEnd
                && ctx.accumulations.as_deref().is_some_and(|board| {
                    spaces
                        .iter()
                        .any(|space| board.get(space).copied().unwrap_or(0) > 0)
                })
        }
        // E026 日時計 (end-of-work-phase offer; PR #919 chapter t_7b45f356
        // split port): the round gate is enforced here so the effect is not
        // even considered on other rounds. E026 is ledger rounds 7 and 9
        // ONLY — not the range [7,9] — so round 8 must evaluate false here.
        CardEffect::WorkPhaseEndOfferSow {
            allowed_rounds,
            round_min,
            round_max,
            ..
        } => {
            trigger.site == EventKind::WorkPhaseEnd
                && match allowed_rounds {
                    Some(allowed) => allowed.contains(&round),
                    None => round >= round_min.unwrap_or(0) && round <= round_max.unwrap_or(14),
                }
        }
        CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
            trigger.site == EventKind::RoundEnd
                && ctx.accumulations.as_deref().is_some_and(|board| {
                    board
                        .iter()
                        .filter(|(&space, _)| {
                            matches!(
                                crate::space_accum::space_accum_kind(space),
                                Some(crate::space_accum::SpaceAccumKind::Good(
                                    crate::model::Good::Wood
                                ))
                            )
                        })
                        .all(|(_, &qty)| qty == 0)
                })
        }
        CardEffect::WorkPhaseStartOptionalExchange { .. } => {
            trigger.site == EventKind::WorkPhaseStart
        }
        CardEffect::WorkPhaseStartGain { house, rooms, .. } => {
            trigger.site == EventKind::WorkPhaseStart
                && house.is_none_or(|h| player.house == h)
                && rooms.is_none_or(|r| player.rooms() == usize::from(r))
        }
        CardEffect::WorkPhaseStartGainPointsIfResources { required_goods, .. } => {
            trigger.site == EventKind::WorkPhaseStart
                && required_goods
                    .iter()
                    .all(|(good, min)| player.supply.get(*good) >= *min)
        }
        // Never routed here: `effect_condition_holds` returns false for the
        // variant so the generic scan skips it. Kept for exhaustiveness.
        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => false,
        CardEffect::AfterRenovationRestockCard { .. } => renovation_qualifies(player, trigger),
        CardEffect::CardEmptyTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::CardThresholdTrigger { .. } => trigger.site == EventKind::WorkerPlaced,
        CardEffect::EndGameScoreFromCard { .. } => false,
        CardEffect::FeedingPhaseGainFromCard { .. } => trigger.site == EventKind::Harvest,
        CardEffect::BuildFenceFreeFromCard { .. } => {
            trigger.site == EventKind::WorkerPlaced && trigger.space == Some(Space::Fencing)
        }
        CardEffect::AfterCardPlayGainFromCard { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => false,
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        // A131 工芸指南: the offer opens only on the printed 家具製作所
        // (Joinery) / 製陶所 (Pottery) / カゴ製作所 (Basketmaker's Workshop)
        // builds; every other major improvement (fireplaces, ovens, the
        // well) never triggers it.
        CardEffect::AfterCraftMajorImprovementPlayOccupations { improvements, .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger
                    .improvement
                    .is_some_and(|built| improvements.contains(&built))
        }
        CardEffect::MajorImprovementFreeFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        CardEffect::AfterRoomBuildPlaceOnCard { .. }
        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.space == Some(Space::FarmExpansion)
                && room_count_in_detail(trigger.sow_detail.as_ref()) > 0
        }
        CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => false,
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => {
            trigger.site == EventKind::ClayConstruction
                && trigger.improvement.is_some_and(is_fireplace_hearth_or_kiln)
        }
        CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterImprovementGain { .. }
        | CardEffect::AfterImprovementChooseGain { .. } => {
            trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
        }
        // D080 レンガハンマー (AfterImprovementGainIfPrintedCost): never through
        // the generic phase scan. Minor plays are settled by `dispatch_play`'s
        // after-play scan and major builds by
        // `engine::grant_after_improvement_printed_cost_gain`; a scan arm here
        // would grant the stone a second time.
        CardEffect::AfterImprovementGainIfPrintedCost { .. } => false,
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => trigger.site == EventKind::Harvest,
        CardEffect::GrowFamilyNoRoom
        | CardEffect::MoveAllCardCounterToSupply { .. }
        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
        | CardEffect::Anytime(_) => false,
        CardEffect::PlowField {
            trigger: plow_trigger,
            amount,
            cost,
            ..
        } => {
            if let Some((good, cost_amt)) = cost {
                if player.supply.get(*good) < *cost_amt {
                    return false;
                }
            }
            if super::worker::valid_plow_sites_for_player(player).len() < *amount as usize {
                return false;
            }
            match plow_trigger {
                crate::cards::PlowFieldTrigger::OnPlay => trigger.site == EventKind::CardPlayed,
                crate::cards::PlowFieldTrigger::AfterWorkerSpaces { spaces } => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.space.is_some_and(|s| spaces.contains(&s))
                }
                crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed {
                    spaces,
                    required_space,
                } => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.space.is_some_and(|s| spaces.contains(&s))
                        && used_spaces.contains(required_space)
                }
                crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                    trigger.site == EventKind::WorkerPlaced
                        && trigger.all_accumulated_animals_accommodated
                }
                crate::cards::PlowFieldTrigger::AfterMajorImprovement => {
                    trigger.site == EventKind::ClayConstruction && trigger.improvement.is_some()
                }
                // The post-play chain owns this choice after the minor's
                // immediate effects have fully resolved.
                crate::cards::PlowFieldTrigger::AfterMinorFromHand
                | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow => false,
            }
        }
        CardEffect::AfterFenceBuildExchange {
            wood_amount,
            fence_amount,
            ..
        } => can_offer_fence_build_exchange(trigger, player, card_id, *wood_amount, *fence_amount),
        CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { amount } => {
            // Project decision D-1/D-7 (rule-decisions.md, fence-stable-six-cards):
            // WorkerPlaced site + pre-action snapshot diff, fail closed without
            // a snapshot. Must already be in play before the action started.
            *amount > 0
                && trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|previous| {
                    previous.played_cards.iter().any(|id| id == card_id)
                        && player.fences.len() > previous.fences.len()
                })
        }
        CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
            if *amount == 0 || trigger.site != EventKind::WorkerPlaced {
                return false;
            }
            if !built_fences_in_action(trigger, player) {
                return false;
            }
            if trigger
                .previous_player
                .as_ref()
                .is_some_and(|prev| !prev.played_cards.iter().any(|id| id == card_id))
            {
                return false;
            }
            if player.supply.wood < *wood_cost {
                return false;
            }
            (0..crate::model::FARM_CELLS).any(|i| crate::engine::stable_site_available(player, i))
        }
        CardEffect::AfterFencePlaceSheepOnLargePasture { min_spaces, amount } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && built_fences_in_action(trigger, player)
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    let prev_cells: std::collections::BTreeSet<usize> = prev
                        .pastures
                        .iter()
                        .flat_map(|p| p.cells.iter().copied())
                        .collect();
                    player.pastures.iter().any(|pasture| {
                        crate::fence_and_stable_triggers::is_newly_created_pasture(
                            &pasture.cells,
                            &prev_cells,
                            *min_spaces as usize,
                        )
                    })
                })
        }
        CardEffect::AfterFenceNewPastureGain { amount, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && !ctx
                    .card_uses
                    .contains_key(&format!("{card_id}:once_per_work_phase:{}", ctx.card_owner))
                && built_fences_in_action(trigger, player)
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id) && {
                        let prev_cells: std::collections::BTreeSet<usize> = prev
                            .pastures
                            .iter()
                            .flat_map(|p| p.cells.iter().copied())
                            .collect();
                        player
                            .pastures
                            .iter()
                            .any(|p| p.cells.iter().any(|c| !prev_cells.contains(c)))
                    }
                })
        }
        CardEffect::AfterStableBuiltGainFood { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && player.stables_committed() > prev.stables_committed()
                })
        }
        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
        | CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && player.occupied_stables() > prev.occupied_stables()
                })
        }
        // B027 工具箱: the offer opens only on the owner's OWN work turn
        // whose after-worker snapshot shows at least one new room, committed
        // stable or fence edge (the printed 「1つ以上建設するたびに」 —
        // several builds inside one action are a single per-turn offer, and
        // renovation/plowing/family growth/improvement purchases move none of
        // the three counters).
        CardEffect::AfterTurnBuildWorkshopGrant => {
            trigger.site == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && (player.rooms() > prev.rooms()
                            || player.stables_committed() > prev.stables_committed()
                            || prev.special_ops.free_action_stables_this_turn > 0
                            || player.fences.len() > prev.fences.len())
                })
        }
        // C048 農園: the mandatory grant fires only on the owner's OWN work
        // turn whose after-worker snapshot shows the unused-farmyard-space
        // count dropped (the printed 「未使用の農場スペースを使った各手番の
        // 後」 — a room, a field, a stable or a fence uses the space, and
        // several spaces used inside one action are still a single
        // per-turn grant; playing C048 itself never qualifies because the
        // pre-action snapshot does not yet carry the card).
        CardEffect::AfterTurnUnusedFarmSpaceGain { amount, .. } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && ctx.actor == ctx.card_owner
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && crate::cards::unused_farm_spaces(player)
                            < crate::cards::unused_farm_spaces(prev)
                })
        }
        // D027 再教育: the offer opens only on the owner's OWN work turn
        // whose after-worker snapshot shows a house-material change (the
        // printed 「改築した手番の終わりに」 — one turn is one worker
        // placement, so one renovation turn opens a single offer; a
        // RenovateAndPlayMinor that plays D027 itself does not qualify
        // because the pre-action snapshot does not yet carry the card).
        CardEffect::AfterTurnRetrainingSwapOffer => {
            trigger.site == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id) && player.house != prev.house
                })
        }
        // A048 削り馬: fires on the owner's OWN work turn when wood increased
        // against the pre-action snapshot and post-deposit wood is at least 5.
        CardEffect::AfterWoodDepositThresholdExchange => {
            trigger.site == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    prev.played_cards.iter().any(|id| id == card_id)
                        && player.supply.wood > prev.supply.wood
                        && player.supply.wood >= 5
                })
        }
        // D074 uses the recorded payment even if the minor has passed left.
        CardEffect::AfterTurnWoodPaidRefund { .. } => {
            trigger.site == EventKind::WorkerPlaced
                && ctx.actor == ctx.card_owner
                && trigger
                    .previous_player
                    .as_ref()
                    .is_some_and(|prev| prev.played_cards.iter().any(|id| id == card_id))
                && trigger.d074_qualifying
        }
        CardEffect::AfterTurnMultipleStablesGainAnimal {
            min_stables,
            amount,
            ..
        } => {
            trigger.site == EventKind::WorkerPlaced
                && *amount > 0
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    // Fire only on the build that takes the turn's total
                    // across the threshold, so C094 builds and the placed
                    // action combine and still pay once per turn.
                    let earlier = u32::from(prev.special_ops.free_action_stables_this_turn);
                    let before = prev.stables_committed();
                    let built = player.stables_committed().saturating_sub(before) as u32;
                    prev.played_cards.iter().any(|id| id == card_id)
                        && earlier < *min_stables
                        && earlier + built >= *min_stables
                })
        }
        CardEffect::AfterStableOrdinalGain {
            good_rewards,
            animal_rewards,
        } => {
            trigger.site == EventKind::WorkerPlaced
                && trigger.previous_player.as_ref().is_some_and(|prev| {
                    if !prev.played_cards.iter().any(|id| id == card_id) {
                        return false;
                    }
                    let prev_s = prev.stables_committed() as u32;
                    let post_s = player.stables_committed() as u32;
                    post_s > prev_s
                        && ((prev_s + 1)..=post_s).any(|ord| {
                            good_rewards.iter().any(|(o, _, _)| *o == ord)
                                || animal_rewards.iter().any(|(o, _, _)| *o == ord)
                        })
                })
        }
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => false,
        CardEffect::OtherPlayerReactionCard { .. } => false,
        CardEffect::OtherPlayerInterruptCard { .. } => false,
        CardEffect::CardActionSpace { .. } => false,
        CardEffect::HardCluster2Card { .. } => trigger.site == EventKind::CardPlayed,
        CardEffect::AfterOccupationPlayOrderReward { .. } => false,
        CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => false,
        CardEffect::CardStackLoad { .. } => false,
        CardEffect::CardStackLoadMultiset { .. } => false,
        CardEffect::SpendResource { trigger: spec, .. } => match spec {
            crate::cards::SpendResourceTrigger::AfterWorkerSpaces { spaces, .. } => {
                // 「授業」 in a card's space list means the whole Lessons
                // family, 3–4p `ExtraLessons` included (D137 交易教師; the same
                // reading as A168). The handler applies the remaining gates
                // (own-play exclusion, affordability).
                trigger.site == EventKind::WorkerPlaced
                    && trigger
                        .space
                        .is_some_and(|s| worker::space_matches_spend_resource(spaces, s))
            }
            crate::cards::SpendResourceTrigger::AfterBakeBread => {
                trigger.site == EventKind::AfterBakeBread && trigger.baked
            }
            // Harvest triggers are executed plan-driven in src/harvest.rs.
            crate::cards::SpendResourceTrigger::HarvestStart
            | crate::cards::SpendResourceTrigger::HarvestFieldPhase
            | crate::cards::SpendResourceTrigger::HarvestFeeding
            | crate::cards::SpendResourceTrigger::HarvestAfterFeeding => false,
        },
        _ => unreachable!("unexpected effect variant in farm_and_other_condition_holds"),
    }
}
