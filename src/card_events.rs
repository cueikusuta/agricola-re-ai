//! Event dispatcher for card effects with official 2016 Lookout rulebook timing.
//!
//! Resolution order per 2016 Lookout rules (active player chooses own effects order):
//! 1) Replace — active player's played_cards order (play order = official "selection order")
//! 2) Before — same
//! 3) Core action
//! 4) After — same
//! 5) Interrupt — pauses via PendingDecision; resumes after resolution
//!
//! Each resolution site carries a comment citing the 2016 Lookout rulebook.
//! Source: docs/bga-card-specification.md and existing repo citations.

mod resolve;
use resolve::{resolve_effect, ResolutionRoute};
mod conditions;
use conditions::*;
mod on_play;
pub use on_play::handle_moonshine;
use on_play::*;
mod worker;
pub use worker::apply_after_worker_optional_decision;
use worker::*;
mod harvest;
use harvest::*;
mod round;
use round::*;
mod counters;
pub(crate) use counters::apply_room_build_counter;
use counters::*;
#[cfg(test)]
mod counter_card_tests;
mod dispatch;
pub use dispatch::{
    building_resources_converted_to_food_by_card,
    building_resources_converted_to_food_by_improvement, dispatch_after_bake_bread,
    dispatch_after_clay_construction, dispatch_after_clay_construction_with_accumulations,
    dispatch_after_harvest_bake, dispatch_after_harvest_bake_with_accumulations,
    dispatch_after_harvest_complete, dispatch_after_harvest_complete_with_accumulations,
    dispatch_after_sow, dispatch_after_sow_with_accumulations, dispatch_after_sow_with_payload,
    dispatch_after_worker, dispatch_after_worker_with_accumulations,
    dispatch_after_worker_with_board_context,
    dispatch_after_worker_with_board_context_and_accumulations,
    dispatch_after_worker_with_previous, dispatch_before_bake_bread, dispatch_before_work_step,
    dispatch_harvest_field, dispatch_harvest_field_with_accumulations, dispatch_play,
    dispatch_play_with_accumulations, dispatch_play_with_accumulations_and_space,
    dispatch_round_end, dispatch_round_end_with_accumulations, dispatch_start_round,
    dispatch_start_round_with_accumulations, dispatch_work_phase_end,
    dispatch_work_phase_end_with_accumulations, dispatch_work_phase_start,
    dispatch_work_phase_start_with_accumulations, trigger_wares_salesman_for_building_resources,
};
pub(crate) use dispatch::{dispatch_other_player_renovation, dispatch_room_build_rewards};

use crate::card_zones::CardMoveCtx;
use crate::cards::{
    future_site_locked, AccumulationCountMode, AccumulationMatcher, CardDefinition, CardEffect,
    CardSet, OrdinalTier,
};
use crate::engine::Detail;
use crate::model::{Animal, Crop, Good, House, Player, Space, Tile};
use crate::pending::{ChainPosition, DeferredDecision, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

// Phase in which a card effect triggers. Determines resolution order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerPhase {
    // Replacement effects that can modify or cancel the core action.
    // Per 2016 Lookout p.8: when multiple card effects trigger simultaneously,
    // the active player chooses the order of resolution.
    Replace,
    // Effects that trigger before the core action resolves.
    Before,
    // Core action itself (not a card effect phase, but the pivot point).
    Core,
    // Effects that trigger after the core action resolves.
    After,
    // Effects that interrupt and require a player decision (PendingDecision).
    Interrupt,
    /// Effects that trigger BEFORE the worker's action is executed (the
    /// "その前に得る" family, e.g. A124/A126/B120/C160/E105). Scanned by
    /// [`dispatch_before_worker`] only, so the on-play Before scan is
    /// unaffected; the phase exists so `resolve_phase` can be reused
    /// without mixing in on-play `Before` effects.
    BeforeWorker,
}

// Mapping from CardEffect variant to its TriggerPhase.
fn effect_phase(effect: &CardEffect) -> TriggerPhase {
    match effect {
        #[cfg(test)]
        // The probe models an effect whose resolution needs a player choice,
        // which is exactly the Interrupt phase (2016 Lookout p.8: the active
        // player resolves their own effects in the order they choose).
        CardEffect::PendingProbe { .. } => TriggerPhase::Interrupt,
        // Optional before/after-bake-bread exchanges need a player decision
        // (2016 Lookout p.8): Interrupt phase, like the probe above.
        CardEffect::BeforeBakeBreadOptionalExchange { .. }
        | CardEffect::AfterBakeBreadOptionalExchange { .. } => TriggerPhase::Interrupt,
        // Prerequisite blocks play — Replace phase (can prevent the play)
        CardEffect::Prerequisite { .. } => TriggerPhase::Replace,
        CardEffect::AdditionalPlayCostInRounds { .. } | CardEffect::PlayCostPerFamilyMember { .. } | CardEffect::OnPlayPlowUpTo { .. } => TriggerPhase::Before,
        // On-play gains are instantaneous at play time — Before phase
        CardEffect::OnPlayGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainChoice { .. } => TriggerPhase::Before,
        // Animal-holding spaces are continuous, like other passives — Before.
        CardEffect::AnimalHolding { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerStored { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHouse { .. } => TriggerPhase::Before,
        // B073 贈り物かご's room-count table is an instantaneous play-time
        // effect — Before phase, same as the other on-play gains.
        CardEffect::OnPlayGainIfRoomCount { .. } => TriggerPhase::Before,
        // C161 芋掘り's empty-field threshold table is an instantaneous play-time
        // effect — Before phase, same as the other on-play gains.
        CardEffect::OnPlayGainByEmptyFields { .. }
        | CardEffect::OnPlayGainByAnimalTiers { .. } => TriggerPhase::Before,
        // On-play resource exchange — Before phase (instantaneous at play time)
        CardEffect::OnPlayExchange { .. } => TriggerPhase::Before,
        // A135 家畜官 (Animal Reeve): on-play remaining-rounds table is an
        // instantaneous play-time effect — Before phase.
        CardEffect::OnPlayGainIfRemainingRounds { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerImprovementPlayed { .. }
        | CardEffect::OnPlayFirstOccupationImprovementBonus
        | CardEffect::OnPlayUnstartedStageBonus
        | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => TriggerPhase::Before,
        // On-play animal gain is an instantaneous play-time effect — Before
        // phase. Its placement plan is derived and applied via place_animals
        // (the play executor cannot represent a play-time pause).
        CardEffect::OnPlayGainAnimal { .. } => TriggerPhase::Before,
        // D007 三つ又の矛: instantaneous on-play gain; the exact-round row is
        // selected by effect_condition_holds.
        CardEffect::OnPlayGainIfRound { .. }
        | CardEffect::OnPlayGainIfPlayerCount { .. }
        | CardEffect::OnPlayGainAmountEqualRound { .. }
        | CardEffect::OnPlayGainEachOtherPlayer { .. } => TriggerPhase::Before,
        // On-play plow fields are instantaneous play-time effects — Before
        // phase. Placement is derived from the board via auto_plow_fields and
        // never needs a player decision at play time.
        CardEffect::OnPlayPlowField { .. } => TriggerPhase::Before,
        // A001/C002/E001: free (or card-priced) stable builds are
        // instantaneous at play time — Before phase.
        CardEffect::OnPlayBuildStable { .. } => TriggerPhase::Before,
        // The Fireplace purchase waits for the post-play continuation.
        CardEffect::OnPlayBuildFireplace
        | CardEffect::OnPlaySiteManagerPurchase
        | CardEffect::OnPlayFurrows
        | CardEffect::OnPlayCarriageTrip => TriggerPhase::After,
        CardEffect::OnPlayRenovate { .. } => TriggerPhase::Before,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009) — Before phase.
        // The hand-dependent ones (B003/B005) resolve deterministically from
        // the dispatcher context; the play executor cannot represent a
        // play-time pause, so the printed choices use fixed engine policies
        // (documented on each handler).
        CardEffect::OnPlayBuildPasture { .. } => TriggerPhase::Before,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayExchangeGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => TriggerPhase::Before,
        // A006 納屋: per-matching-improvement gain is instantaneous at play
        // time — Before phase, same as the other on-play gains.
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => TriggerPhase::Before,
        // Passive effects are continuous — model as Before (no choices)
        CardEffect::Passive {
            rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
        } => TriggerPhase::After,
        CardEffect::Passive { .. } => TriggerPhase::Before,
        // Worker completion triggers — After phase
        // Before-worker triggers — BeforeWorker phase (scanned by dispatch_before_worker)
        CardEffect::BeforeWorkerGainIfAccumulatedWood { .. }
        | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
        | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => {
            TriggerPhase::BeforeWorker
        }
        // Worker completion triggers — After phase
        CardEffect::AfterWorkerGain { .. }
        | CardEffect::AfterWorkerGainBundle { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfRevealedInRounds { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerRoundGatedGain { .. }
        | CardEffect::AfterWorkerChoiceGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfUsed { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainPerNewAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpendPlowField { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerScheduleFood { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => TriggerPhase::After,
        CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
        | CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainPerAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerPayToScheduleFood { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalExchange { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerOptionalBundleGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => TriggerPhase::After,
        // A068 アスパラガスの贈り物: after-worker conditional gain — After phase.
        CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => TriggerPhase::After,
        CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => TriggerPhase::After,
        // Round start — After phase (happens after round begins)
        CardEffect::StartRoundGain { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfNoMinorPlayed { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfFamilyAndRooms { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfLessonsOccupants { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfAccumulationGrew { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => TriggerPhase::After,
        // Fired only by the play dispatcher's dedicated after-play scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        CardEffect::AfterOccupationGain { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        // E144 Wares Salesman: fired only by the dedicated any-player
        // play/build dispatcher in this module, never by the phase scan.
        CardEffect::AfterAnyPlayerCardPlayedGainWares => TriggerPhase::After,
        // E089 厩大工 (Stallwright): fired by dispatch_play occupation scan
        CardEffect::AfterOccupationBuildStableAtCounts { .. } => TriggerPhase::After,
        // Improvement played from hand — After phase (fired by dispatch_play's after-play scan)
        CardEffect::AfterImprovementPlayedGain { .. } => TriggerPhase::After,
        // B049 天秤 — After phase (fired by dispatch_play's two dedicated
        // after-play scans)
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => TriggerPhase::After,
        // Clay construction purchase — After phase
        CardEffect::AfterClayConstructionGain { .. }
        | CardEffect::AfterRoomBuildGain { .. } => TriggerPhase::After,
        CardEffect::OnPlayGainInRounds { .. } => TriggerPhase::Before,
        CardEffect::AfterRenovationInRounds { .. }
        | CardEffect::StartRoundGainInRounds { .. }
        | CardEffect::AfterWorkerGainInRounds { .. } => TriggerPhase::After,
        // Harvest/baking — After phase
        CardEffect::AfterHarvestBakeGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGain { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => TriggerPhase::After,
        CardEffect::AfterHarvestGain { .. } => TriggerPhase::After,
        CardEffect::AfterHarvestGainIfAtLeast { .. } => TriggerPhase::After,
        // C066: conditional choice at the harvest tail — After phase
        CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => TriggerPhase::After,
        // A118 optional exchange — Interrupt phase (requires player decision)
        CardEffect::HarvestFieldOptionalExchange { .. } => TriggerPhase::Interrupt,
        // Any-player worker triggers — After phase (fired by dispatch_after_worker_any_player)
        CardEffect::AfterAnyWorkerGain { .. }
        | CardEffect::AfterAnyWorkerPigMarketGain { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerOthersGain { .. } => TriggerPhase::After,
        CardEffect::AfterOtherPlayerWorkerGain { .. }
        | CardEffect::AfterOtherPlayerFifthPersonGain { .. }
        | CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
        | CardEffect::StockProtectorFencing { .. }
        | CardEffect::AfterAnyWoodRoomBuildGain { .. }
        | CardEffect::AfterOtherPlayerRenovationGain { .. }
        | CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => TriggerPhase::After,
        // AfterWorkerSpace triggers — After phase
        CardEffect::AfterWorkerSpaceBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBuildRooms { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpacePlowFields { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceImprovementAction { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBakeBread { .. } => TriggerPhase::After,
        // A095 釣り師: the granted action follows the ordinary space action.
        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. } => {
            TriggerPhase::After
        }
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => TriggerPhase::After,
        // Harvest start field check — After phase (fired by dispatch_harvest_field)
        CardEffect::HarvestStartGainIfFields { .. }
        | CardEffect::HarvestStartGain { .. }
        | CardEffect::HarvestStartGainAnimalByFencedStables => TriggerPhase::After,
        CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
        | CardEffect::AfterWorkerAccumulationCountGain { .. }
        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
        | CardEffect::AfterWorkerGainByOtherAccumulation { .. }
        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { .. } => TriggerPhase::After,
        CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
        | CardEffect::BeforeBakeOptionalExchange { .. } => TriggerPhase::Before,
        CardEffect::AfterSowGain { .. } => TriggerPhase::After,
        CardEffect::AfterSowGainPerDistinctCrop { .. }
        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => TriggerPhase::After,
        // End game scoring — After phase
        CardEffect::EndGameBonus { .. } => TriggerPhase::After,
        // B149 屋外飼育人 (on play: stables, wood, two-space pasture).
        CardEffect::OpenAirFarmer => TriggerPhase::Before,
        // A040 陶工の中庭: place clay on unused farm spaces (on play).
        CardEffect::PlaceClayOnUnusedFarmyard => TriggerPhase::Before,
        // E096 長老: free-play marker at round 1 labour start (on play).
        CardEffect::FreePlayRoundOneLaborStart => TriggerPhase::Before,
        // E033 ビーバーの巣: bonus point per reed gain from an action space.
        CardEffect::AfterWorkerBonusPoints { .. } => TriggerPhase::After,
        // On-play choice gain / stone placement — instantaneous at play time — Before phase
        CardEffect::OnPlayChoiceGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayReturnStablesForGood { .. } => TriggerPhase::Before,
        CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
        | CardEffect::OnPlayAddGoodToSingleRemainingFields
        | CardEffect::OnPlayPlowZigzagField
        | CardEffect::OnPlayReturnWorkerFromSpace { .. }
        | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
        | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
        | CardEffect::OnPlayAddStoneToEmptyFields { .. } => TriggerPhase::Before,
        // PostPlayPassLeft is zone-move metadata; classify as Before so the
        // play-time scan sees it, but the handler is a no-op (the engine arm
        // performs the move).
        CardEffect::PostPlayPassLeft
        | CardEffect::OnPlayPayAlternativeCost { .. }
        | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
        | CardEffect::OnPlayExchangeAnimal { .. }
        | CardEffect::OnPlayGainWoodPerAccumulationSpace
        | CardEffect::OnPlayBuyAnimalWithFood { .. }
        | CardEffect::OnPlayExchangeUpTo { .. }
        | CardEffect::OnPlaySowCrop { .. }
        | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => TriggerPhase::Before,
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064) — After phase
        CardEffect::StartRoundPlowFieldIfHouse { .. } => TriggerPhase::After,
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => TriggerPhase::After,
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => TriggerPhase::After,
        // A019/A044/A047/B020/B045/D043: the placement is instantaneous at play
        // time (Before phase, resolved by dispatch_play); the round-start
        // collection is the sibling variant below.
        CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayScheduleNonWoodHouse { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. }
        | CardEffect::OnPlayPlaceFoodOnChosenFutureRound => TriggerPhase::Before,
        CardEffect::StartRoundCollectOwnRoundSpace => TriggerPhase::After,
        // A120 レンガ大工 / D111 内装業者: renovation-triggered placement — After phase, on
        // the same ClayConstruction site as the D081/B016 follow-ups.
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => TriggerPhase::After,
        // Dormant: harvest-feeding effects (D012, A062, C055, C059, C063,
        // D062, D084) are executed plan-free/plan-driven by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. } => TriggerPhase::After,
        // Dormant: E083 牧人の笛 is executed directly by the engine's harvest
        // step (breeding_phase_start_grants / apply_breeding_phase_start_grants
        // in card_events.rs), not via the phase scan.
        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => {
            TriggerPhase::After
        }
        // D081 / B016 renovation follow-ups — After phase, same as the legacy
        // AfterClayConstructionGain they share the ClayConstruction site with.
        CardEffect::AfterRenovationGain { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => TriggerPhase::After,
        // B-band ch01 remaining effects (B054/B117/B160) — After phase of
        // their dedicated sites (`EventKind::AfterSow` / `WorkPhaseEnd`).
        CardEffect::AfterSowGainPerStable { .. }
        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => TriggerPhase::After,
        // E071/E079 — After phase of the after-sow site (`EventKind::AfterSow`).
        CardEffect::AfterSowGainIfSownAtLeast { .. }
        | CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => TriggerPhase::After,
        // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
        // C103/E102) fire once per player at the round-start dispatch, which
        // runs in the After phase - same as the chapter-1 round-start cards.
        CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
        | CardEffect::StartRoundGainIfStoneStock { .. }
        | CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        | CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        | CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        | CardEffect::StartRoundChooseExchange { .. }
        | CardEffect::StartRoundBuyGoodForFamilyFood { .. }
        // A076 Cob fires at the work-phase-start dispatch, also in its
        // After phase (the work phase has just opened).
        | CardEffect::WorkPhaseStartOptionalExchange { .. }
        | CardEffect::WorkPhaseStartGain { .. }
        | CardEffect::WorkPhaseStartGainPointsIfResources { .. } => TriggerPhase::After,
        // C084 ライ麦飼料 family — After phase of the round-end site
        // (`EventKind::RoundEnd`); the condition scan keeps it to
        // non-harvest rounds only.
        CardEffect::SpecialBreed { .. }
        | CardEffect::NonHarvestRoundEndChooseExchange { .. }
        | CardEffect::NonHarvestRoundEndBakeBread => TriggerPhase::After,
        // A041 キッチンスライサー: fireplace -> cooking-hearth upgrade —
        // After phase, on the same ClayConstruction site as the
        // D081/B016/A120 renovation follow-ups.
        CardEffect::AfterFireplaceUpgradeGain { .. } => TriggerPhase::After,
        // Card counter effects — phase depends on trigger
        CardEffect::OnPlayPlaceOnCard { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationRestockCard { .. } => TriggerPhase::After,
        CardEffect::CardEmptyTrigger { .. } => TriggerPhase::After,
        CardEffect::CardThresholdTrigger { .. } => TriggerPhase::After,
        CardEffect::EndGameScoreFromCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayOccupationGainAllFromCard { .. } => TriggerPhase::Replace,
        CardEffect::StartRoundGainFromCard { .. } => TriggerPhase::After,
        CardEffect::FeedingPhaseGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterHarvestPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerPlowExtraFromCard { .. } => TriggerPhase::After,
        CardEffect::OnPlayPlaceFencesOnCard { .. } => TriggerPhase::Before,
        CardEffect::BuildFenceFreeFromCard { .. } => TriggerPhase::Replace,
        CardEffect::StartRoundCardChoice { .. } => TriggerPhase::After,
        CardEffect::AfterCardPlayGainFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterMajorImprovementPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. }
        | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::MajorImprovementFreeFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterAnyImprovementPlaceOnCard { .. }
        | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
        | CardEffect::AfterBakeBreadGainIfAnimal { .. } => TriggerPhase::After,
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => TriggerPhase::After,
        CardEffect::GrowFamilyNoRoom => TriggerPhase::After,
        CardEffect::MoveAllCardCounterToSupply { .. } => TriggerPhase::After,
        CardEffect::ExchangeCardCounterForBoarOnCard { .. } => TriggerPhase::After,
        CardEffect::PlowField { trigger, .. } => match trigger {
            crate::cards::PlowFieldTrigger::OnPlay => TriggerPhase::Before,
            crate::cards::PlowFieldTrigger::AfterMinorFromHand
            | crate::cards::PlowFieldTrigger::AfterWorkerSpaces { .. }
            | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow
            | crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                TriggerPhase::After
            }
        },
        CardEffect::AfterImprovementGain { .. } => TriggerPhase::After,
        CardEffect::AfterImprovementChooseGain { .. } => TriggerPhase::Interrupt,
        CardEffect::AfterFenceBuildStable { .. }
        | CardEffect::AfterFenceBuildExchange { .. }
        | CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
        | CardEffect::AfterFenceNewPastureGain { .. }
        | CardEffect::AfterStableBuiltGainFood { .. }
        | CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
        | CardEffect::AfterStableOrdinalGain { .. } => TriggerPhase::After,
        CardEffect::OnPlayGainPerRemainingRound { .. } => TriggerPhase::Before,
        CardEffect::OtherPlayerReactionCard { .. } => TriggerPhase::After,
        CardEffect::OtherPlayerInterruptCard { .. } => TriggerPhase::After,
        CardEffect::AfterOccupationPlayOrderReward { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
CardEffect::Anytime(_) => TriggerPhase::After,
        CardEffect::OnPlayGainBySpace { .. } => TriggerPhase::Before,
        CardEffect::HarvestStartBuyAnimalPerPasture { .. } => TriggerPhase::After,
        CardEffect::AfterClaySpacePlaceClayToPlow
        | CardEffect::AfterReedBankExchangeReedForVegetable
        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => TriggerPhase::After,
        CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => TriggerPhase::After,
        CardEffect::HarvestFieldOptionalAddCrop { .. }
        | CardEffect::HarvestFieldBonusExchange { .. } => TriggerPhase::Interrupt,
        CardEffect::EndScoringGainVegetablesByCardSets => TriggerPhase::After,
        CardEffect::SkipNextHarvest => TriggerPhase::Before,
        CardEffect::ReplantLastCropAfterHarvest => TriggerPhase::After,
        CardEffect::StableFertilizerExtraHarvest => TriggerPhase::Interrupt,
        CardEffect::SowYieldDelta { .. } => TriggerPhase::Before,
        CardEffect::HarvestFinalBonusExchange { .. } => TriggerPhase::Before,
        CardEffect::AfterWorkerOptionalMultiExchange { .. }
        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. } => TriggerPhase::After,
        CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => {
            TriggerPhase::After
        }
    }
}

// Context passed to effect handlers during dispatch.
pub struct DispatchContext<'a> {
    pub card_set: &'a CardSet,
    pub player: &'a mut Player,
    pub card_accumulations: &'a mut BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    pub cards: &'a mut crate::cards::CardState,
    pub improvement_market: &'a mut Vec<crate::model::Improvement>,
    pub delayed_well: &'a mut BTreeMap<u8, Vec<usize>>,
    pub round: u8,
    pub start_player: usize,
    pub used_spaces: &'a std::collections::BTreeSet<Space>,
    // Public space accumulations (space -> amount). Provided by the
    // round-start dispatcher for accumulation-grew conditions (A049 営巣地)
    // and by the after-worker dispatcher for dynamic-count effects
    // (A140 ショベル運搬人 reads the OTHER clay accumulation). `None` on
    // every other dispatch path. Writable because B017 森林鋤 returns the
    // paid wood to the used accumulation space (spec `return_to:
    // accumulation_space`); read-only consumers just borrow through it.
    // Runtime-only borrow: the struct is never serialized, so
    // save/observation formats are untouched.
    pub accumulations: Option<&'a mut std::collections::BTreeMap<Space, u32>>,
    // Public mirror of `delayed_well` (PR #265 Finding A: `delayed_well` is the
    // private source of truth, `PublicState::well_food_schedule` its public
    // mirror). Provided by the after-worker dispatcher, whose handlers can
    // schedule well food (B047/B060); `None` on dispatch paths that cannot
    // fire those effects. Handlers that reserve well food write BOTH maps so
    // observations (MCTS, save/restore) stay in sync with the source of truth.
    pub well_food_schedule: Option<&'a mut BTreeMap<u8, Vec<usize>>>,
    // Public animal-market accumulations (space -> standing animals), the
    // pig/sheep/cattle ledger kept separately from `accumulations` because
    // animals are not goods. Provided by the after-worker dispatcher for
    // animal-accumulation conditions (A052 手投げ斧 reads the pig_market
    // count). `None` on every other dispatch path, and a missing entry or
    // zero count grants nothing. Runtime-only borrow, never serialized.
    pub animal_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    pub event_budget: &'a mut u32,
    pub card_uses: &'a mut BTreeMap<String, u32>,
    // Per-game card use counts for "once_per_game" effects.
    pub card_uses_game: &'a mut BTreeMap<String, u32>,
    // Declared per-card limits. Absent card = no per-period limit.
    pub card_use_limits: &'a BTreeMap<String, u32>,
    pub pending: &'a mut Option<PendingDecision>,
    // The player taking the action (actor). For worker placement, this is
    // the player who placed the worker. For round start, it's the start player.
    pub actor: usize,
    // The player who owns the card being resolved (card owner).
    // In the standard flow, this equals `player` parameter of resolve_phase.
    pub card_owner: usize,
    // The player(s) who benefit from the effect. For most effects, this is
    // the card owner, but some effects target other players (e.g., "all opponents").
    // Handlers should use this to determine the actual beneficiary.
    pub beneficiary: usize,
    // Whether this dispatch can still represent a player decision, i.e.
    // whether a handler may return `EffectResult::Pending` and have the
    // engine commit and later resume a `PendingDecision`. `false` marks
    // dispatchers whose caller discards (or rejects) a `Transition::Paused`
    // result: the one-shot `apply` chain, the >=2-trigger fallback inside
    // the scan itself, and the chosen-order executor inside a pending
    // resolution.
    // Runtime-only: the struct is never serialized, so saves and observations
    // are untouched.
    pub pause_permitted: bool,
    // PRE-placement snapshot of the public goods accumulations
    // (`space -> count`), captured by the engine before the core action
    // resolved and threaded read-only into the after-worker scan.
    // Accumulation spaces pay out everything, so the pre-count of the used
    // space equals the amount taken by the action — the tier effects
    // (A107/A146/B162/D140/D143/D146/E055) compare against this map.
    // `None` on dispatch paths that carry no pre-action snapshot (legacy
    // test helpers and non-worker dispatch sites).
    pub previous_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    // PRE-placement snapshot of the public animal-market ledger (same
    // contract as `previous_accumulations`, for the animal markets).
    pub previous_animal_accumulations: Option<&'a std::collections::BTreeMap<Space, u32>>,
    // 1-indexed position of THIS worker placement among the actor's
    // workers this round (A107/A163 read it to pay their ordinal tier).
    // 0 means the dispatch path does not know the ordinal, and ordinal
    // effects grant nothing rather than guessing.
    pub worker_ordinal: u8,
}

// Result of resolving a single effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectResult {
    // Effect resolved normally.
    Resolved,
    // Effect produced a pending decision; execution paused.
    Pending(PendingDecision),
    // Effect was replaced/cancelled (Replace phase only).
    Replaced,
}

/// Automatic end-of-work rewards based on completed actions of this owner,
/// separate from effects that inspect the board globally. The harvest preview
/// calls the same path on its private copy after the last worker commits.
pub(crate) fn dispatch_work_phase_owner_usage(
    set: &CardSet,
    players: &mut [Player],
    used_by_player: &[BTreeSet<Space>],
    budget: &mut u32,
    uses: &mut BTreeMap<String, u32>,
    limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    for (player, used) in players.iter_mut().zip(used_by_player) {
        for id in &player.played_cards {
            let Some(card) = set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces {
                    spaces,
                    good,
                    amount,
                } = effect
                else {
                    continue;
                };
                if spaces.is_empty() || !spaces.iter().all(|space| used.contains(space)) {
                    continue;
                }
                let result = player
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                consume_budget(budget)?;
                let limit = limits.get(id).copied().unwrap_or(u32::MAX);
                check_card_use(uses, id, EventKind::WorkPhaseEnd, limit)?;
                player.supply.set(*good, result);
            }
        }
    }
    Ok(())
}

/// Observe an actual family change, not the name of the space: an occupation
/// or an ordered card effect can also add a person. Run on the same working
/// copy as the growth so a failed payment never commits a partial action.
pub(crate) fn settle_family_growth(
    game: &mut crate::model::Game,
    actor: usize,
    before: u8,
) -> Result<(), String> {
    if before != 4 || game.public.players[actor].family != 5 {
        return Ok(());
    }
    for (seat, owner) in game.public.players.iter_mut().enumerate() {
        if seat == actor {
            continue;
        }
        for id in &owner.played_cards {
            if game.public.card_uses_game.contains_key(id) {
                continue;
            }
            let Some(card) = game.card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AfterOtherPlayerFifthPersonGain { good, amount } = effect else {
                    continue;
                };
                let total = owner
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                consume_budget(&mut game.event_budget)?;
                let limit = game.card_use_limits.get(id).copied().unwrap_or(u32::MAX);
                check_card_use(
                    &mut game.public.card_uses,
                    id,
                    EventKind::AfterFamilyGrowth,
                    limit,
                )?;
                owner.supply.set(*good, total);
                game.public.card_uses_game.insert(id.clone(), 1);
                break;
            }
        }
    }
    Ok(())
}

// Consume one unit of event budget. Returns Err if exhausted.
fn consume_budget(budget: &mut u32) -> Result<(), String> {
    if *budget == 0 {
        return Err("event chain budget exhausted".into());
    }
    *budget -= 1;
    Ok(())
}

// Check and increment per-(card, event_kind) use count. Returns Err if limit exceeded.
fn check_card_use(
    card_uses: &mut BTreeMap<String, u32>,
    card_id: &str,
    event_kind: EventKind,
    limit: u32,
) -> Result<(), String> {
    let key = format!("{}:{:?}", card_id, event_kind);
    let count = card_uses.entry(key).or_insert(0);
    if *count >= limit {
        return Err(format!(
            "card {card_id} use limit ({limit}) exceeded for {event_kind:?}"
        ));
    }
    *count += 1;
    Ok(())
}

/// Commit automatic income before payment or collection changes the board.
pub(crate) fn grant_placement_income(
    set: &CardSet,
    public: &mut crate::model::PublicState,
    actor: usize,
    space: Space,
    budget: &mut u32,
    limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    let player = &public.players[actor];
    let food = crate::engine::campaigner_income(&set.definitions, player, public);
    let stone = crate::engine::knapper_income(&set.definitions, player, public, space);
    let grain = crate::engine::outrider_income(&set.definitions, player, public, space);
    let gains = [
        ("C158", Good::Food, food),
        ("A124", Good::Stone, stone),
        ("C160", Good::Grain, grain),
        (
            "B094",
            Good::Wood,
            crate::engine::stock_protector_income(&set.definitions, player, space),
        ),
    ];
    for (id, good, amount) in gains {
        if amount == 0 {
            continue;
        }
        let total = public.players[actor]
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        consume_budget(budget)?;
        check_card_use(
            &mut public.card_uses,
            id,
            EventKind::WorkerPlaced,
            limits.get(id).copied().unwrap_or(u32::MAX),
        )?;
        public.players[actor].supply.set(good, total);
    }
    Ok(())
}

// Execute all effects of a given phase for a player's played cards in play order.
// Play order = the order cards appear in `played_cards` (official "selection order").
//
// Issue #268: a pause is `Ok(Transition::Paused(decision))`, not an
// `Err("pending decision")` sentinel, so the interrupted state can be
// committed instead of discarded. The decision stores the position AFTER
// which the scan paused, so a resume re-runs the same phase from the next
// effect without double-applying the paused one.
//
// Issue #270: Two-pass execution with condition evaluation first.
// 1. First pass: collect all triggerable effects (condition holds, phase matches).
// 2. If >=2 triggerable effects in After or Interrupt phase, pause for player to
//    choose order (2016 Lookout p.8) via PendingDecision with ChooseTriggerOrder.
// 3. Otherwise, second pass: execute the (0 or 1) triggerable effects in play order.
//
// The `allow_choose_trigger_order_pause` parameter controls whether a ChooseTriggerOrder
// pause is permitted. This is only enabled for post-work chain dispatchers
// (dispatch_after_worker, dispatch_after_clay_construction, dispatch_after_harvest_bake)
// where the engine's resume_post_work continuation contract applies. Other dispatchers
// (dispatch_play, dispatch_start_round, dispatch_harvest_field) pass `false` because
// they lack a post-work chain to resume.
pub fn resolve_phase(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    let played_cards = ctx.player.played_cards.clone();
    let pause = resolve_phase_from(
        ctx,
        player,
        phase,
        trigger_data,
        &played_cards,
        None,
        all_players,
        allow_choose_trigger_order_pause,
    )?;
    Ok(pause)
}

// Transient hint on a pending decision returned from the simultaneous
// play-order fallback. The engine removes it before committing the state.
pub(crate) const BYPASSED_TRIGGER_ORDER: &str = "bypassed_trigger_order";

// Scan a phase's effects with two-pass execution (Issue #270).
// First pass: collect triggerable effects (condition holds, use limit not exceeded).
// Second pass: execute them, or pause for ChooseTriggerOrder if >=2 in After/Interrupt.
#[allow(clippy::too_many_arguments)]
fn resolve_phase_scan(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    played_cards: &[String],
    after: Option<ChainPosition>,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    // First pass: collect all triggerable effects (condition holds, phase matches).
    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    struct TriggerableEffectInternal {
        card_id: String,
        card_index: usize,
        effect_index: usize,
        description: String,
    }

    let mut triggerable: Vec<TriggerableEffectInternal> = Vec::new();
    // Track how many effects per (card_id, event_kind) we've collected in this pass
    let mut collected_per_card: std::collections::BTreeMap<String, u32> =
        std::collections::BTreeMap::new();

    let mut card_index: usize = 0;
    for card_id in played_cards {
        let Some(card) = ctx.card_set.definition(card_id) else {
            card_index += 1;
            continue;
        };

        let mut effect_index: usize = 0;
        for effect in &card.effects {
            if effect_phase(effect) != phase {
                effect_index += 1;
                continue;
            }

            // Resume: skip everything up to AND including `after`.
            if let Some(a) = after {
                if (card_index, effect_index) <= (a.card_index, a.effect_index) {
                    effect_index += 1;
                    continue;
                }
            }

            // Evaluate the trigger condition FIRST (EventTrigger integration / Issue #270).
            // Only consume budget and card_use if the condition holds.
            if !effect_condition_holds(effect, trigger_data, ctx, card_id, all_players.len()) {
                effect_index += 1;
                continue; // Condition not met: skip this effect entirely, no budget/use consumed
            }

            // Check per-(card, event_kind) use limit - if already at limit, effect is not triggerable
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            let key = format!("{}:{:?}", card_id, trigger_data.event_kind);
            let current_use = ctx.card_uses.get(&key).copied().unwrap_or(0);
            let collected = collected_per_card.get(&key).copied().unwrap_or(0);
            if current_use + collected >= limit {
                effect_index += 1;
                continue; // Use limit reached (including effects collected in this pass): skip this effect entirely
            }

            // Build a description for the triggerable effect
            let description = format!("{:?}", effect);
            triggerable.push(TriggerableEffectInternal {
                card_id: card_id.clone(),
                card_index,
                effect_index,
                description,
            });
            // Increment collected count for this (card_id, event_kind)
            *collected_per_card.entry(key).or_insert(0) += 1;

            effect_index += 1;
        }
        card_index += 1;
    }

    // If >=2 triggerable effects gather in the After phase, the active player
    // chooses the resolution order (2016 Lookout p.8: "when multiple card
    // effects trigger simultaneously for the active player, the active player
    // chooses the order of resolution"). This pause is restricted to the After
    // phase AND to callers inside the post-work chain
    // (`allow_choose_trigger_order_pause`), where the engine's resume contract
    // (Issue #268 PostWork continuation) can carry it. The Interrupt phase is
    // excluded deliberately: its only effect kind that wants a decision
    // (test-only PendingProbe) already pauses the chain through the classic
    // single-effect Interrupt pause, so choosing a "first" probe and then
    // pausing on it again would deadlock the resolution path.
    if triggerable.len() >= 2 && phase == TriggerPhase::After && allow_choose_trigger_order_pause {
        // Convert to public TriggerableEffect for context serialization
        let triggerable_public: Vec<TriggerableEffect> = triggerable
            .iter()
            .map(|t| TriggerableEffect {
                card_id: t.card_id.clone(),
                effect_index: t.effect_index,
                description: t.description.clone(),
            })
            .collect();

        // Build the triggers list for PendingKind (card_id, effect_index, description)
        let triggers: Vec<(String, usize, String)> = triggerable
            .iter()
            .map(|t| (t.card_id.clone(), t.effect_index, t.description.clone()))
            .collect();

        // Resume position: strictly after the LAST triggerable effect of this
        // phase. The resolution executes every triggerable effect (in the
        // player-chosen order), so the resumed scan must skip them all.
        let last = triggerable.last().expect("len >= 2 checked above");

        // Create a PendingDecision for ChooseTriggerOrder.
        // The engine's apply() stamps decision_id / state_hash_before and
        // builds the PostWork continuation from pause_step. This context
        // carries everything the resolution and the resume need:
        // - triggerable_effects: what to execute in the chosen order
        // - trigger_data: the exact phase trigger context (space/bake/...)
        //   so effects evaluate identically when re-checked at resolution
        // - card_index/effect_index: the resume position for the chain scan
        // - card_owner: whose played_cards the effects belong to
        let trigger_data_json = serde_json::to_value(trigger_data).map_err(|e| e.to_string())?;
        let mut context = serde_json::Map::new();
        context.insert(
            "triggerable_effects".into(),
            serde_json::to_value(&triggerable_public).map_err(|e| e.to_string())?,
        );
        context.insert("trigger_data".into(), trigger_data_json);
        context.insert("phase".into(), serde_json::json!(format!("{:?}", phase)));
        context.insert("card_owner".into(), serde_json::json!(player));
        context.insert("card_index".into(), serde_json::json!(last.card_index));
        context.insert("effect_index".into(), serde_json::json!(last.effect_index));

        let decision = PendingDecision::new(
            0, // Will be stamped by engine
            player,
            PendingKind::ChooseTriggerOrder {
                phase,
                site: trigger_data.site,
                triggers,
            },
            String::new(), // Will be stamped by engine
            serde_json::Value::Object(context),
        );
        return Ok(Transition::Paused(Box::new(decision)));
    }

    // >=2 simultaneous triggers reached here only when the pause is not
    // permitted (non-post-work dispatcher, Interrupt phase, or resume): fall
    // back to play order so legacy behavior parity is preserved.
    if triggerable.len() >= 2 {
        // Fallback: auto-resolve with play order (for dispatchers without post-work chain)
        let chosen_order: Vec<usize> = (0..triggerable.len()).collect();

        // Serialize the triggerable list once for the chosen-order executor.
        let triggerable_public: Vec<TriggerableEffect> = triggerable
            .iter()
            .map(|t| TriggerableEffect {
                card_id: t.card_id.clone(),
                effect_index: t.effect_index,
                description: t.description.clone(),
            })
            .collect();

        // Build trigger data for execution
        let trigger_data_for_execute = PhaseTriggerData {
            space: trigger_data.space,
            improvement: trigger_data.improvement,
            baked: trigger_data.baked,
            previous_player: trigger_data.previous_player.clone(),
            used_spaces: trigger_data.used_spaces.clone(),
            site: trigger_data.site,
            event_kind: trigger_data.site,
            revealed_round_cards: trigger_data.revealed_round_cards.clone(),
            c066_take_food_instead: trigger_data.c066_take_food_instead,
            sow_detail: trigger_data.sow_detail.clone(),
            worker_gain: trigger_data.worker_gain,
            all_accumulated_animals_accommodated: trigger_data.all_accumulated_animals_accommodated,
        };

        // Collect all players for snapshot
        let all_players = all_players.to_vec();

        // Execute in chosen order (play order), ONE effect at a time: an
        // effect that raises a decision (e.g. an A-deck after_worker_space
        // card) must be able to pause the chain instead of escaping as the
        // legacy `Err("pending decision")` sentinel, which no caller can
        // represent. The pause carries the real chain position, so the resume
        // scan continues strictly after it and the remaining effects still
        // execute in the same order.
        let mut paused_at: Option<usize> = None;
        {
            let mut exec_ctx = DispatchContext {
                card_set: ctx.card_set,
                player: ctx.player,
                card_accumulations: ctx.card_accumulations,
                cards: ctx.cards,
                improvement_market: ctx.improvement_market,
                delayed_well: ctx.delayed_well,
                round: ctx.round,
                start_player: ctx.start_player,
                used_spaces: ctx.used_spaces,
                accumulations: ctx.accumulations.as_deref_mut(),
                well_food_schedule: ctx.well_food_schedule.as_deref_mut(),
                animal_accumulations: ctx.animal_accumulations,
                event_budget: ctx.event_budget,
                card_uses: ctx.card_uses,
                card_uses_game: ctx.card_uses_game,
                card_use_limits: ctx.card_use_limits,
                pending: ctx.pending,
                actor: ctx.actor,
                card_owner: player,
                beneficiary: player,
                pause_permitted: false,
                previous_accumulations: ctx.previous_accumulations,
                previous_animal_accumulations: ctx.previous_animal_accumulations,
                worker_ordinal: ctx.worker_ordinal,
            };
            for &idx in &chosen_order {
                let one = [idx];
                match execute_chosen_triggers(
                    &mut exec_ctx,
                    player,
                    phase,
                    &trigger_data_for_execute,
                    &all_players,
                    &one,
                    &triggerable_public,
                ) {
                    Ok(()) => {}
                    Err(e) if e == "pending decision" => {
                        paused_at = Some(idx);
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        if let Some(idx) = paused_at {
            let trigger = &triggerable[idx];
            let Some(mut pending) = ctx.pending.take() else {
                return Err("pending decision".into());
            };
            // Stamp the real chain position (the sentinel path only records a
            // single-card context with card_index 0) and the phase, so the
            // resume continues this same phase strictly after this effect.
            pending.context = serde_json::json!({
                "card": trigger.card_id,
                "card_index": trigger.card_index,
                "effect_index": trigger.effect_index,
                "phase": format!("{:?}", phase),
            });
            if phase == TriggerPhase::After {
                pending.context[BYPASSED_TRIGGER_ORDER] = serde_json::Value::Bool(true);
            }
            return Ok(Transition::Paused(Box::new(pending)));
        }
        // Continue to second pass for any remaining effects (should be none since we executed all)
        // But we need to skip the second pass for the effects we already executed.
        // For simplicity, we return here since execute_chosen_triggers handles all triggerable effects.
        return Ok(Transition::Completed);
    }

    // Second pass: execute the (0 or 1) triggerable effects in play order.
    let mut card_index: usize = 0;
    for card_id in played_cards {
        let Some(card) = ctx.card_set.definition(card_id) else {
            card_index += 1;
            continue;
        };

        // Set card_owner in context for this card
        ctx.card_owner = player;

        let mut effect_index: usize = 0;
        for effect in card.effects.iter() {
            if effect_phase(effect) != phase {
                effect_index += 1;
                continue;
            }

            // Resume: skip everything up to AND including `after`.
            if let Some(a) = after {
                if (card_index, effect_index) <= (a.card_index, a.effect_index) {
                    effect_index += 1;
                    continue;
                }
            }

            // Re-check condition (should still hold, but verify)
            if !effect_condition_holds(effect, trigger_data, ctx, card_id, all_players.len()) {
                effect_index += 1;
                continue;
            }

            // Consume event budget
            consume_budget(ctx.event_budget)?;

            // Per-(card, event_kind) use limit for the current period.
            let limit = ctx
                .card_use_limits
                .get(card_id.as_str())
                .copied()
                .unwrap_or(u32::MAX);
            check_card_use(ctx.card_uses, card_id, trigger_data.event_kind, limit)?;

            // For effects that target other players (beneficiary != card_owner),
            // set the beneficiary in context. Default is card_owner.
            ctx.beneficiary = player;
            let result = resolve_effect(
                ctx,
                player,
                card_id,
                effect,
                trigger_data,
                all_players.len(),
                all_players,
                ResolutionRoute::PhaseScan,
            )?;

            // Handle pending interrupt: pause with the resume position.
            // The handler's context (e.g. C142's optional-bundle payload) is
            // preserved; only the resume position is stamped on top.
            if let EffectResult::Pending(mut pending) = result {
                let resume_pos = serde_json::json!({
                    "card": card_id,
                    "card_index": card_index,
                    "effect_index": effect_index,
                    // The phase the pause happened in: the resume must re-run THIS
                    // phase strictly after this position (the remaining effects of
                    // the same phase), not skip it as if an Interrupt pause had
                    // already run the phase to completion.
                    "phase": format!("{:?}", phase),
                });
                if let Some(obj) = pending.context.as_object_mut() {
                    for (key, value) in resume_pos
                        .as_object()
                        .expect("resume position is an object")
                    {
                        obj.insert(key.clone(), value.clone());
                    }
                } else {
                    pending.context = resume_pos;
                }
                *ctx.pending = Some(pending.clone());
                return Ok(Transition::Paused(Box::new(pending)));
            }
            effect_index += 1;
        }
        card_index += 1;
    }

    Ok(Transition::Completed)
}

// Same as [`resolve_phase`] but the scan resumes strictly after `after`
// (Issue #268 resume path).
#[allow(clippy::too_many_arguments)]
pub fn resolve_phase_from(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    played_cards: &[String],
    after: Option<ChainPosition>,
    all_players: &[Player],
    allow_choose_trigger_order_pause: bool,
) -> Result<Transition, String> {
    resolve_phase_scan(
        ctx,
        player,
        phase,
        trigger_data,
        played_cards,
        after,
        all_players,
        allow_choose_trigger_order_pause,
    )
}

// Execute all effects of a given phase for ONLY the specified card (newly played).
// This is used by dispatch_play to avoid re-firing already-played cards' effects.
fn resolve_phase_for_card(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    card_id: &str,
    all_players: &[Player],
) -> Result<Transition, String> {
    let Some(_card) = ctx.card_set.definition(card_id) else {
        return Ok(Transition::Completed); // Card not found, nothing to do
    };

    // Single-card scan: the position only tracks the effect index within
    // THIS card, and the pause reports it via `paused_effect` so the caller
    // can build an accurate resume position (card_index comes from context).
    let paused_effect: Option<usize> = None;
    let card_id_owned = card_id.to_string();
    let played_cards = std::slice::from_ref(&card_id_owned);
    let result = resolve_phase_scan(
        ctx,
        player,
        phase,
        trigger_data,
        played_cards,
        None,
        all_players,
        false, // resolve_phase_for_card is for card play, not post-work chain
    )?;
    // The single-card scan stores position (0, effect_index) in context;
    // rewrite it with the real card position when the caller knows one.
    if let Transition::Paused(mut pending) = result {
        if let (Some(_effect), Some(obj)) = (paused_effect, pending.context.as_object_mut()) {
            // The scan wrote card_index 0 for the single-card slice; keep it
            // but record the true single-card flag so resume paths can tell.
            obj.insert("single_card".to_string(), serde_json::json!(true));
        }
        return Ok(Transition::Paused(pending));
    }
    Ok(result)
}

// Data passed to phase handlers for context-dependent effects.
#[derive(Debug, Clone, Serialize)]
pub struct PhaseTriggerData {
    // The space that was just activated (for worker completion effects).
    pub space: Option<Space>,
    // The improvement purchased (for clay construction effects).
    pub improvement: Option<crate::model::Improvement>,
    // Whether a bake action occurred (for harvest bake effects).
    pub baked: bool,
    // Previous player state (for clay construction comparison).
    pub previous_player: Option<Player>,
    // Used spaces in the current round (for AfterWorkerGainIfUsed).
    pub used_spaces: std::collections::BTreeSet<Space>,
    // The trigger site (event kind) where this dispatch originated.
    // Saves that lack this field default to WorkerPlaced via the custom
    // `Deserialize` impl below (`Helper`); this struct only derives
    // `Serialize`, so no struct-level `#[serde(default)]` belongs here.
    // Resume-time validation ensures the site matches the actual
    // execution context.
    pub site: EventKind,
    // Legacy field for deserializing saves that used `event_kind` instead of `site`.
    // Not serialized; only used during deserialization to populate `site`.
    #[serde(skip_serializing, default = "EventKind::default")]
    pub event_kind: EventKind,
    /// Revealed round cards (for round-start effects that need to know the round action spaces).
    /// Only populated for RoundStart triggers.
    #[serde(default)]
    pub revealed_round_cards: Vec<crate::model::RoundCard>,
    // C066 永遠のライ麦畑 owner's instead-choice for this harvest: `true`
    // takes the 1 food at grain >= 3, `false` (default) takes the 1 grain.
    // Only read by the `AfterHarvestComplete` dispatch; harmless elsewhere.
    // PR #385 review finding (b).
    #[serde(default)]
    pub c066_take_food_instead: bool,
    /// Sow action detail (plantings, bake) for after-sow effects.
    /// Only populated for sow spaces; `None` otherwise.
    /// v5 save compatibility: the field is omitted when `None` (identical
    /// bytes to pre-sow saves) and old saves without the field deserialize
    /// to `None` via `default`. Serializing it when `Some` is required for
    /// the ChooseTriggerOrder pause/resume path (model.rs rebuilds the
    /// trigger from the pending context; a skipped field would drop the
    /// payload and silently disable the sow effects at resolution time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sow_detail: Option<Detail>,
    /// Explicit round-gated worker bonus, retained across trigger ordering.
    /// Omitting the default keeps legacy saves and pending hashes unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_gain: Option<Good>,
    /// True when the triggering worker action took animals from an animal
    /// accumulation space (`SheepMarket`/`PigMarket`/`CattleMarket`) and
    /// accommodated all of them on the farm without cooking or discarding.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_accumulated_animals_accommodated: bool,
}

impl<'de> Deserialize<'de> for PhaseTriggerData {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Helper {
            space: Option<Space>,
            improvement: Option<crate::model::Improvement>,
            baked: bool,
            previous_player: Option<Player>,
            used_spaces: std::collections::BTreeSet<Space>,
            site: Option<EventKind>,
            event_kind: Option<EventKind>,
            revealed_round_cards: Option<Vec<crate::model::RoundCard>>,
            c066_take_food_instead: Option<bool>,
            // After-sow payload; absent in pre-sow saves and in every
            // non-sow trigger, so it deserializes to `None` there.
            sow_detail: Option<Detail>,
            worker_gain: Option<Good>,
            #[serde(default)]
            all_accumulated_animals_accommodated: bool,
        }

        let h = Helper::deserialize(deserializer)?;
        // Presence-based precedence: a `site` field (new format) always wins,
        // legacy saves carrying only `event_kind` fall back to it, and when
        // both are absent the site defaults to WorkerPlaced.
        let site = h.site.or(h.event_kind).unwrap_or_default();

        Ok(PhaseTriggerData {
            space: h.space,
            improvement: h.improvement,
            baked: h.baked,
            previous_player: h.previous_player,
            used_spaces: h.used_spaces,
            site,
            event_kind: site, // Keep in sync for any downstream code that reads event_kind
            revealed_round_cards: h.revealed_round_cards.unwrap_or_default(),
            c066_take_food_instead: h.c066_take_food_instead.unwrap_or(false),
            sow_detail: h.sow_detail,
            worker_gain: h.worker_gain,
            all_accumulated_animals_accommodated: h.all_accumulated_animals_accommodated,
        })
    }
}

// A triggerable effect that can be serialized for pending decision context.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TriggerableEffect {
    pub card_id: String,
    pub effect_index: usize,
    pub description: String,
}

// Execute a specific list of effects in the given order.
// Used when the active player has chosen a trigger resolution order via PendingDecision.
pub fn execute_chosen_triggers(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    all_players: &[Player],
    chosen_order: &[usize],
    triggerable: &[TriggerableEffect],
) -> Result<(), String> {
    // Keep the legacy dispatcher's single-effect stop signal. A player
    // resolving a saved order uses the typed pause below instead.
    if chosen_order.iter().any(|&i| i >= triggerable.len()) {
        return Err("invalid trigger index".into());
    }
    if let Some((_, child)) = execute_ordered_effects(
        ctx,
        player,
        phase,
        trigger_data,
        all_players.len(),
        chosen_order.iter().map(|&i| &triggerable[i]),
    )? {
        *ctx.pending = Some(child);
        return Err("pending decision".into());
    }
    Ok(())
}

/// Return the consumed prefix (including the effect asking the question)
/// with its decision. Resumption must not charge or run that effect twice.
pub(crate) fn execute_ordered_effects<'a>(
    ctx: &mut DispatchContext<'_>,
    player: usize,
    phase: TriggerPhase,
    trigger_data: &PhaseTriggerData,
    player_count: usize,
    effects: impl Iterator<Item = &'a TriggerableEffect>,
) -> Result<Option<(usize, PendingDecision)>, String> {
    // Keep the existing opt-out of handlers gated by pause_permitted (B016).
    ctx.pause_permitted = false;
    // Map card_id to its definition for quick lookup
    let mut card_defs: std::collections::BTreeMap<String, &crate::cards::CardDefinition> =
        std::collections::BTreeMap::new();
    for card_id in &ctx.player.played_cards {
        if let Some(card) = ctx.card_set.definition(card_id) {
            card_defs.insert(card_id.clone(), card);
        }
    }

    for (position, trigger) in effects.enumerate() {
        let card_id = &trigger.card_id;
        let Some(card) = card_defs.get(&trigger.card_id) else {
            continue; // Card not found, skip
        };
        if trigger.effect_index >= card.effects.len() {
            continue; // Invalid index, skip
        }

        let effect = &card.effects[trigger.effect_index];

        // Double-check phase matches
        if effect_phase(effect) != phase {
            continue;
        }

        // Double-check condition (should still hold, but verify)
        if !effect_condition_holds(effect, trigger_data, ctx, &trigger.card_id, player_count) {
            continue;
        }

        // Consume event budget
        consume_budget(ctx.event_budget)?;

        // Check card use limit
        let limit = ctx
            .card_use_limits
            .get(&trigger.card_id)
            .copied()
            .unwrap_or(u32::MAX);
        check_card_use(
            ctx.card_uses,
            &trigger.card_id,
            trigger_data.event_kind,
            limit,
        )?;

        ctx.card_owner = player;
        ctx.beneficiary = player;
        let result = resolve_effect(
            ctx,
            player,
            card_id,
            effect,
            trigger_data,
            player_count,
            &[],
            ResolutionRoute::ChosenOrder,
        )?;

        // Handle pending interrupt: pause with the resume position.
        // The handler's context (e.g. C142's optional-bundle payload) is
        // preserved; only the resume position is stamped on top.
        if let EffectResult::Pending(mut pending) = result {
            let resume_pos = serde_json::json!({
                "card": trigger.card_id,
                "card_index": 0, // Single-card execution context
                "effect_index": trigger.effect_index,
            });
            if let Some(obj) = pending.context.as_object_mut() {
                for (key, value) in resume_pos
                    .as_object()
                    .expect("resume position is an object")
                {
                    obj.insert(key.clone(), value.clone());
                }
            } else {
                pending.context = resume_pos;
            }
            return Ok(Some((position + 1, pending)));
        }
    }

    Ok(None)
}

// --- Effect Handlers (each phase handler cites the official timing rule) ---
// Test-only handler for the Interrupt branch: it produces a PendingDecision
// instead of resolving immediately, so the pause/resume contract is covered.
//
// It does NOT fire inside the clay-construction window. That dispatcher
// re-scans the acting player's already-played cards within the same worker
// action (it is gated by `improvement`/`previous_player`, both present only on
// a purchase), so a probe there would fire a second time in one action and the
// resume would re-pause on its own card. Firing only in the genuine
// own-effect windows (round start, harvest-bake, worker completion) models a
// single Interrupt choice per action (Issue #268 R2-P0-1).
#[cfg(test)]
fn handle_pending_probe(
    _ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    options: Vec<(Good, u32)>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let is_clay_construction_window =
        trigger_data.space.is_none() && trigger_data.previous_player.is_some();
    if is_clay_construction_window {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::ChooseGain {
        source_card: card_id.to_string(),
        options: options
            .into_iter()
            .map(|(good, amount)| crate::pending::GainOption { good, amount })
            .collect(),
    };
    // Handlers describe WHAT has to be decided; the engine stamps the decision
    // id and the pre-decision state hash when it actually pauses (it is the
    // only layer that knows them). Leaving them blank here keeps the handler
    // free of game-level bookkeeping.
    let decision = PendingDecision::new(
        0,
        player,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(decision))
}

fn handle_prerequisite(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    rule: &crate::cards::CardRequirement,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let ok = match rule {
        crate::cards::CardRequirement::HasLShapedFields(_) => {
            crate::pass_left_special_ops::has_l_shaped_three_fields(p)
        }
        crate::cards::CardRequirement::MinimumGrainFields(min) => {
            crate::pass_left_special_ops::sown_grain_field_count(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumFences(min) => p.fences.len() >= usize::from(*min),
        crate::cards::CardRequirement::HasCookingImprovement => {
            crate::vocab_ext_ops::has_cooking_improvement(p)
        }
        crate::cards::CardRequirement::MinimumOccupations(min) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count >= usize::from(*min)
        }
        crate::cards::CardRequirement::MaximumOccupations(max) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count <= usize::from(*max)
        }
        crate::cards::CardRequirement::MinimumAnimals { animal, number } => {
            p.animal_count(*animal) >= *number
        }
        crate::cards::CardRequirement::AnimalCountLess { animal, number } => {
            p.animal_count(*animal) < *number
        }
        crate::cards::CardRequirement::MinimumCropFields { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                >= usize::from(*number)
        }
        crate::cards::CardRequirement::MinimumFieldsWithCrop { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                >= usize::from(*number)
        }
        crate::cards::CardRequirement::MinimumImprovements(min) => {
            crate::cards::improvement_count_in_front(ctx.card_set, p) >= u32::from(*min)
        }
        crate::cards::CardRequirement::NoHandDiscard => !p.has_discarded_from_hand,
        crate::cards::CardRequirement::HouseIs(house) => p.house == *house,
        crate::cards::CardRequirement::ExactRoomCount(n) => p.rooms() == usize::from(*n),
        crate::cards::CardRequirement::MinimumSownFields(min) => {
            crate::cards::sown_field_count(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumRound(min) => ctx.round >= *min,
        crate::cards::CardRequirement::RoundIn(filter) => filter.matches(ctx.round),
        // Ownership of a board worker is checked before payment in the
        // canonical play validator. This post-placement dispatch has only
        // the global used spaces, which cannot establish who is there.
        crate::cards::CardRequirement::WorkerOnSpace(_) => true,
        crate::cards::CardRequirement::ExactFieldCount(n) => p.fields() == usize::from(*n),
        crate::cards::CardRequirement::MaxGood { good, max } => p.supply.get(*good) <= *max,
        crate::cards::CardRequirement::MinimumFields(min) => p.fields() >= usize::from(*min),
        crate::cards::CardRequirement::MinimumUnusedFarmSpaces(min) => {
            crate::cards::unused_farm_spaces(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumPlayers(_) => true, // Validated at card set level
        crate::cards::CardRequirement::PastureCount(n) => p.pastures.len() >= usize::from(*n),
        crate::cards::CardRequirement::PastureCountAtLeastCompletedRounds => {
            crate::cards::pasture_spaces_cover_completed_rounds(p, ctx.round)
        }
        // A068 アスパラガスの贈り物: empty fields are plowed fields with no crop
        // and no C006 stone (a stone field counts as sown, not empty).
        crate::cards::CardRequirement::MinimumEmptyFields(min) => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(cell.tile, crate::model::Tile::Field { crop: None, .. })
                        && cell.field_stones == 0
                })
                .count()
                >= usize::from(*min)
        }
        crate::cards::CardRequirement::MaximumPlayers(_) => true, // Validated at card set level
        crate::cards::CardRequirement::FarmyardAllUsed => p
            .farm
            .iter()
            .all(|cell| !matches!(cell.tile, Tile::Empty) || cell.stable),
        crate::cards::CardRequirement::ExactCropFields { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                == usize::from(*number)
        }
        crate::cards::CardRequirement::HouseIsNot(house) => p.house != *house,
        crate::cards::CardRequirement::RemainingRoundsExceedUnusedFarmSpaces => {
            crate::cd_special_and_renovate_ops::can_play_sculpture(
                ctx.round,
                crate::cards::unused_farm_spaces(p) as u32,
            )
        }
    };

    if !ok {
        return Err(format!("prerequisite failed for card {card_id}: {rule:?}"));
    }
    Ok(EffectResult::Resolved)
}

fn handle_passive(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    rule: &crate::cards::PassiveRule,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    match rule {
        crate::cards::PassiveRule::PastureCapacity(n) => p.pasture_capacity_bonus += n,
        crate::cards::PassiveRule::FenceWoodDiscount(n) => p.free_fence_wood += n,
        crate::cards::PassiveRule::ImprovementWoodDiscount(n) => p.improvement_wood_discount += n,
        crate::cards::PassiveRule::WoodenRoomCost(n) => p.wooden_room_cost = Some(*n),
        crate::cards::PassiveRule::RoomCost(n) => p.room_material_cost = Some(*n),
        crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
            p.major_stone_discount_by_rooms = true
        }
        crate::cards::PassiveRule::StoneDiscount(n) => p.stone_cost_discount += n,
        crate::cards::PassiveRule::HousingSpace(n) => p.extra_housing += n,
        crate::cards::PassiveRule::FutureBuildingSite => p.future_building_site = true,
        crate::cards::PassiveRule::PalisadePerimeterFences => p.palisade_perimeter_fences = true,
        crate::cards::PassiveRule::FreeOuterEdgeFences => p.free_outer_edge_fences = true,
        crate::cards::PassiveRule::FreeFieldFencesOnce => p.free_field_fences_once = true,
        crate::cards::PassiveRule::TimberShingleMaker => p.timber_shingle_maker = true,
        crate::cards::PassiveRule::DisableOneStablePasture => {
            p.must_have_empty_stable_pasture = true
        }
        crate::cards::PassiveRule::RequireEmptyPasture => p.must_have_empty_pasture = 1,
        crate::cards::PassiveRule::OrthogonalAdjacentWood => p.orthogonal_adjacent_wood = true,
        crate::cards::PassiveRule::ProhibitHandDiscard => p.prohibit_hand_discard = true,
        crate::cards::PassiveRule::TrackSheepAcquisition => {
            // D036: tracking is done in engine.rs when sheep are gained/converted
            // This passive just marks that the card is in play
        }
        // A025 Bassinet: per-round state (bassinet_first_occupied_used) is
        // reset at round start; nothing to do on play.
        crate::cards::PassiveRule::BassinetFirstOccupied => {}
        // B151 小百姓: the occupancy rule is continuous state read live by
        // the engine's availability gates; nothing to accumulate on play.
        crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
        // C129 Second Spouse: occupancy-sharing gate read live by engine
        // `passive_shared_space_allowed`; nothing to set on play.
        crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren => {}
        // A026 Sleeping Corner: flag is consulted by engine `legal_spaces` and
        // the apply gate.
        crate::cards::PassiveRule::SleepingCornerWishForChildren => {
            p.has_sleeping_corner = true;
        }
        // A085 Homekeeper: flag is consulted by `Player::homekeeper_extra_capacity`.
        crate::cards::PassiveRule::HomekeeperRoomCapacity => {
            p.has_homekeeper = true;
        }
        // A087 Conservator: flag is consulted by `next_house` / `can_renovate`.
        crate::cards::PassiveRule::ConservatorWoodToStone => {
            p.has_conservator = true;
        }
        crate::cards::PassiveRule::FirstRenovationStoneDiscount {
            min_wooden_rooms,
            discount,
            direct_to_stone,
        } => {
            let params = crate::model::FirstRenovationStoneDiscount {
                min_wooden_rooms: *min_wooden_rooms,
                discount: *discount,
                direct_to_stone: *direct_to_stone,
            };
            p.first_renovation_stone = match p.first_renovation_stone {
                None => Some(params),
                Some(existing) => Some(crate::model::FirstRenovationStoneDiscount {
                    min_wooden_rooms: existing.min_wooden_rooms.min(params.min_wooden_rooms),
                    discount: existing.discount.saturating_add(params.discount),
                    direct_to_stone: existing.direct_to_stone || params.direct_to_stone,
                }),
            };
        }
        crate::cards::PassiveRule::AllowMajorViaMinor { .. }
        | crate::cards::PassiveRule::AllowMajorViaMinorScoped { .. }
        | crate::cards::PassiveRule::ScopedMajorDiscount { .. }
        | crate::cards::PassiveRule::OtherFieldGain(_)
        | crate::cards::PassiveRule::OwnFieldGain(_)
        | crate::cards::PassiveRule::BeforeOccupationCost(_)
        | crate::cards::PassiveRule::BeforeOccupationCostCopyFoodCounter
        | crate::cards::PassiveRule::BeforeImprovementCostGain { .. }
        | crate::cards::PassiveRule::ForbidOccupationPlay
        | crate::cards::PassiveRule::ConstructionReedForWood
        | crate::cards::PassiveRule::CarpentersHammer
        | crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock => {}
        crate::cards::PassiveRule::HardworkingManPersonalSpace => {}
        // D081 屋根梯子: each renovation pays `n` less reed. The engine's
        // renovation gate and payment consult the accumulated field.
        crate::cards::PassiveRule::RenovationReedDiscount(n) => p.renovation_reed_discount += n,
        crate::cards::PassiveRule::PastureWithoutStableBonus(n) => {
            p.pasture_without_stable_bonus += n
        }
        crate::cards::PassiveRule::LawnFertilizerSizeOne => p.lawn_fertilizer_size_one = true,
        crate::cards::PassiveRule::UnfencedStableBonus(n) => p.unfenced_stable_bonus += n,
        crate::cards::PassiveRule::PastureWithStableBonus(n) => p.pasture_with_stable_bonus += n,
        crate::cards::PassiveRule::BuildStableAlternateCost { .. } => {}
        crate::cards::PassiveRule::ExtraSowCropPerField(n) => p.extra_sow_crop_per_field += n,
        crate::cards::PassiveRule::SkimmerPlow => p.sow_yield_delta -= 1,
        crate::cards::PassiveRule::SheepBreedingRequirement(n) => {
            p.sheep_breeding_requirement = Some(*n)
        }
        crate::cards::PassiveRule::SubstituteCost {
            scope,
            material_from,
            material_to,
            max_per_action,
        } => p
            .cost_substitutions
            .push(crate::model::CostSubstitutionRule {
                scope: *scope,
                material_from: *material_from,
                material_to: *material_to,
                max_per_action: *max_per_action,
            }),
        crate::cards::PassiveRule::ForbidRenovation => p.renovation_forbidden = true,
        crate::cards::PassiveRule::CardHousingLatch => p.grant_card_housing(card_id),
        crate::cards::PassiveRule::StrawThatchedRoof => {
            crate::persistent_effects::register_cost_waiver(
                p,
                crate::persistent_effects::CostWaiverRule::c014_straw_thatched_roof(),
            );
        }
        crate::cards::PassiveRule::HuntingTrophy => {
            for rule in crate::field_sow_occ_ops::SpaceScopedDiscountRule::d082_hunting_trophy() {
                crate::field_sow_occ_ops::register_space_scoped_discount(p, rule);
            }
        }
        crate::cards::PassiveRule::Millwright => {
            for rule in crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d088_millwright() {
                crate::field_sow_occ_ops::register_flexible_cost_substitution(p, rule);
            }
        }
        crate::cards::PassiveRule::CarpentersApprentice
        | crate::cards::PassiveRule::Bricklayer
        | crate::cards::PassiveRule::WoodenHutExtender
        | crate::cards::PassiveRule::ClayPlasterer
        | crate::cards::PassiveRule::ChimneySweep => {}
    }
    Ok(EffectResult::Resolved)
}

/// Register an animal-holding space when its card is played (Before phase),
/// mirroring `cards::apply_on_play_effects` so both dispatch paths agree.
/// Idempotent per card id, so a duplicated zone move cannot stack spaces.
fn handle_animal_holding(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    kind: &crate::card_animal_hold::SlotKind,
    capacity: &crate::card_animal_hold::SlotCapacity,
    unused_food_yield: bool,
) -> EffectResult {
    let mut holding = crate::card_animal_hold::CardAnimalHolding::new(card_id, *kind, *capacity);
    holding.unused_food_yield = unused_food_yield;
    crate::card_animal_hold::register(ctx.player, holding);
    EffectResult::Resolved
}

// Grant a fixed list of goods to the card owner, skipping zero rows.
fn grant_goods(ctx: &mut DispatchContext<'_>, gains: &[(Good, u32)]) -> Result<(), String> {
    let player = &mut ctx.player;
    for &(good, amount) in gains {
        if amount == 0 {
            continue;
        }
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
    }
    Ok(())
}

// Derive an explicit [`crate::engine::AnimalPlan`] that accounts for exactly
// `amount` animals of `animal`, honouring the same placement vocabulary the
// animal-market path uses: cattle-compatible pastures (id order), empty
// unfenced stables (cell order), the free pet slot, and discard for any
// overflow. Overflow discard is the official rule for animals with no room
// (2016 Lookout; 放棄 is one of the five legal destinations).
pub(crate) fn auto_animal_plan(
    p: &Player,
    animal: Animal,
    amount: u32,
) -> crate::engine::AnimalPlan {
    let mut plan = crate::engine::AnimalPlan {
        animal,
        to_pastures: vec![],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    };
    let mut remaining = amount;
    // 1. Pastures that already hold this species (or are empty), up to capacity.
    for past in &p.pastures {
        if remaining == 0 {
            break;
        }
        if past.animal.is_some() && past.animal != Some(animal) {
            continue;
        }
        let free = p.pasture_capacity(past).saturating_sub(past.quantity);
        if free > 0 {
            let take = free.min(remaining);
            plan.to_pastures.push((past.id, take));
            remaining -= take;
        }
    }
    // 2. Empty unfenced stables (one animal each), by cell index.
    for (i, cell) in p.farm.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
            plan.to_stables.push(i);
            remaining -= 1;
        }
    }
    // 3. The pet slot keeps one animal that would otherwise be lost.
    if remaining > 0 && p.pet.is_none() {
        plan.pet = true;
        remaining -= 1;
    }
    // 4. Overflow is discarded.
    plan.discard = remaining;
    plan
}

// B003 密造酒 (Moonshine) play/pass decision for the deterministic engine
// path. `Auto` pays the printed play cost when affordable and otherwise
// passes the drawn occupation to the left neighbour; `Pay`/`Pass` force one
// branch (used by the spec test contract, which drives both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonshineDecision {
    Auto,
    Pay,
    Pass,
}

// A153 豚持ち / B154 羊持ち: dedicated acquisition scan.
//
// The spec trigger is `after_animal_acquisition` — the bonus evaluates when
// an animal acquisition *completes*: the animal markets / accumulation spaces
// (`engine::execute_work`), card-granted placement (`engine::place_animals`
// via the on-play and pending-resolution paths), and breeding births
// (`harvest::harvest`). Those routes share no single event site, so each calls
// this scan directly after the placement it owns, instead of routing through
// the generic event scan (which would also fire on non-acquisition actions and
// would miss births entirely).
pub fn award_animal_acquisition_bonuses(
    card_set: &CardSet,
    player: &mut Player,
) -> Result<(), String> {
    award_animal_acquisition_bonuses_with_definitions(&card_set.definitions, player)
}

pub(crate) fn award_animal_acquisition_bonuses_with_definitions(
    definitions: &[crate::cards::CardDefinition],
    player: &mut Player,
) -> Result<(), String> {
    let played = player.played_cards.clone();
    for card_id in &played {
        let Some(card) = definitions.iter().find(|card| card.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            let CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal,
                threshold,
                points,
                food,
            } = effect
            else {
                continue;
            };
            award_animal_acquisition_bonus_point(
                player, card_id, *animal, *threshold, *points, *food,
            )?;
        }
    }
    Ok(())
}

// E083 牧人の笛 (Shepherd's Whistle), breeding-phase-start half — the
/// condition check.
///
/// At the start of the breeding phase of each harvest (after feeding, before
/// births), for each player who owns a card carrying
/// [`CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable`], judge
/// the printed condition — "at least one unfenced stable without an animal"
/// (a stable on a `Tile::Empty` cell with no `stable_animal`) — from the live
/// farm state, and return the `(player, animal, amount)` grants to apply.
///
/// The grants are returned rather than applied here so the engine can place
/// the gained animals AFTER the pre-computed breeding plan applies its births
/// (see [`apply_breeding_phase_start_grants`]): placing them before births
/// could exceed a pasture/stable capacity the breeding plan already targets,
/// and the breeding plan is fixed by the time the harvest step runs. The
/// condition is still judged at breeding-phase-start (before births), which is
/// the printed timing.
pub fn breeding_phase_start_grants(
    card_set: &CardSet,
    players: &[Player],
) -> Vec<(usize, Animal, u32)> {
    if !card_set.enabled() {
        return Vec::new();
    }
    let mut grants = Vec::new();
    for (index, player) in players.iter().enumerate() {
        // A player owns at most one copy of any card; collect the first
        // matching effect (the printed card carries exactly one).
        let mut found: Option<(Animal, u32)> = None;
        for id in &player.played_cards {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                    animal,
                    amount,
                } = effect
                {
                    found = Some((*animal, *amount));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((animal, amount)) = found else {
            continue;
        };
        // Condition: at least one unfenced stable (a stable on an Empty cell,
        // i.e. NOT inside a fenced pasture) without an animal in it.
        let mut has_empty_unfenced_stable = false;
        for cell in &player.farm {
            if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
                has_empty_unfenced_stable = true;
                break;
            }
        }
        if has_empty_unfenced_stable {
            grants.push((index, animal, amount));
        }
    }
    grants
}

/// E083 牧人の笛, breeding-phase-start half — the placement.
///
/// Applies the grants returned by [`breeding_phase_start_grants`] by placing
/// each gained animal following normal animal-acquisition priority (the same
/// order as a breeding birth: a pasture of the species with spare capacity,
/// then an empty pasture with spare capacity, then an empty unfenced stable,
/// then the pet slot, then discard). Called by the engine's harvest step
/// AFTER the breeding plan applies its births and BEFORE
/// `award_animal_acquisition_bonuses`, so A153/B154 threshold bonuses see the
/// gained animal too.
pub fn apply_breeding_phase_start_grants(
    players: &mut [Player],
    grants: &[(usize, Animal, u32)],
) -> Result<(), String> {
    for &(index, animal, amount) in grants {
        let player = players
            .get_mut(index)
            .ok_or("breeding_phase_start: bad index")?;
        for _ in 0..amount {
            place_gained_animal(player, animal);
        }
    }
    Ok(())
}

/// Place one gained animal following breeding-birth priority. Returns `true`
/// when the animal was housed (pasture/stable/pet) and `false` when it was
/// discarded (no legal destination). The priority mirrors
/// `breeding::BreedingPlan::simple`'s destination search so a card-granted
/// animal lands where a birth would.
fn place_gained_animal(player: &mut Player, animal: Animal) -> bool {
    // Compute pasture capacities up front (requires a shared borrow of player)
    // so the loop below can mutate pastures without a conflicting borrow.
    let mut capacities = Vec::with_capacity(player.pastures.len());
    for p in &player.pastures {
        capacities.push(player.pasture_capacity(p));
    }
    // 1. A pasture already holding this species with spare capacity.
    for (i, p) in player.pastures.iter().enumerate() {
        if p.animal == Some(animal) && p.quantity < capacities[i] {
            player.pastures[i].quantity += 1;
            player.pastures[i].animal = Some(animal);
            return true;
        }
    }
    // 2. An empty pasture with spare capacity.
    for (i, p) in player.pastures.iter().enumerate() {
        if p.animal.is_none() && p.quantity < capacities[i] {
            player.pastures[i].quantity += 1;
            player.pastures[i].animal = Some(animal);
            return true;
        }
    }
    // 3. An empty unfenced stable (a stable on an Empty cell with no animal).
    for cell in player.farm.iter_mut() {
        if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
            cell.stable_animal = Some(animal);
            return true;
        }
    }
    // 4. The pet slot, if empty.
    if player.pet.is_none() {
        player.pet = Some(animal);
        return true;
    }
    // 5. No legal destination — the animal is returned to the general supply.
    false
}

// Award `points` (plus `food` when non-zero) to the owner when the head count
// of `animal` is at least `threshold`. The threshold check is re-evaluated on
// every call, and the once-per-game guard (`frequency: once_per_game` in the
// spec, tracked on `Player::animal_acquisition_bonus_fired`) keeps an
// already-awarded card out of every later evaluation — the head count later
// dropping below and recovering above the threshold does not re-award.
fn award_animal_acquisition_bonus_point(
    player: &mut Player,
    card_id: &str,
    animal: Animal,
    threshold: u32,
    points: i32,
    food: u32,
) -> Result<(), String> {
    if player.animal_acquisition_bonus_fired.contains(card_id) {
        return Ok(());
    }
    if player.animal_count(animal) < threshold {
        return Ok(());
    }
    player.animal_acquisition_bonus_points = player
        .animal_acquisition_bonus_points
        .checked_add(points)
        .ok_or("animal acquisition bonus points overflow")?;
    if food > 0 {
        player.supply.food = player
            .supply
            .food
            .checked_add(food)
            .ok_or("animal acquisition bonus food overflow")?;
    }
    player
        .animal_acquisition_bonus_fired
        .insert(card_id.to_owned());
    Ok(())
}

// Scan-dispatch arm kept as defense in depth: the generic event scan never
// collects A153/B154 (see the `effect_condition_holds` arm — the spec trigger
// is acquisition completion, not an event site), but if a dispatch ever
// reaches this variant it applies the same once-per-game award.
fn handle_after_animal_acquisition_bonus_points(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    animal: Animal,
    threshold: u32,
    points: i32,
    food: u32,
) -> Result<EffectResult, String> {
    award_animal_acquisition_bonus_point(
        &mut *ctx.player,
        card_id,
        animal,
        threshold,
        points,
        food,
    )?;
    Ok(EffectResult::Resolved)
}

/// Handle AfterSowGain: gain `amount` of `good` after an unconditional sow action.
fn handle_after_sow_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Condition already checked in effect_condition_holds; trigger.space is a sow space
    // and sow_detail confirms unconditional sow.
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// Handle AfterSowGainPerDistinctCrop: gain `amount` food per distinct crop type
// sown in the action.
fn handle_after_sow_gain_per_distinct_crop(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let distinct_crops = if trigger.site == EventKind::AfterSow {
        let sow = ctx
            .player
            .last_sow_payload
            .as_ref()
            .ok_or("missing sow payload")?;
        u32::try_from(sow.distinct_crop_types).map_err(|_| "too many sown crop types")?
    } else {
        count_distinct_sown_crops(trigger.sow_detail.as_ref())
    };
    if distinct_crops == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = distinct_crops
        .checked_mul(amount)
        .ok_or("resource overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(Good::Food)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(Good::Food, next);
    Ok(EffectResult::Resolved)
}

/// A040 陶工の中庭 (Potter's Yard): place 1 clay on every unused farm space
/// (empty tile, no stable). Spaces that are already used are not affected.
fn handle_place_clay_on_unused_farmyard(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    for cell in &mut p.farm {
        if matches!(cell.tile, Tile::Empty) && !cell.stable && cell.clay_tokens == 0 {
            cell.clay_tokens = 1;
        }
    }
    Ok(EffectResult::Resolved)
}

/// B149 屋外飼育人 (Open Air Farmer): remove 3 stables from the farm, pay 2
/// wood, and build one pasture covering exactly 2 farm spaces. The engine picks
/// the first legal pair of adjacent empty spaces (an interactive cell choice is
/// not modelled); the farm must contain at least 3 stables and two adjacent
/// empty, unlocked spaces.
fn handle_open_air_farmer(ctx: &mut DispatchContext<'_>) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    if p.occupied_stables() < 3 {
        return Err("open air farmer requires 3 stables".into());
    }
    let mut removed = 0;
    for cell in &mut p.farm {
        if cell.stable && removed < 3 {
            cell.stable = false;
            cell.stable_animal = None;
            removed += 1;
        }
    }
    let pair = (0..crate::model::FARM_CELLS).find_map(|i| {
        if !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable || future_site_locked(p, i) {
            return None;
        }
        crate::model::neighbors(i).into_iter().find_map(|j| {
            if matches!(p.farm[j].tile, Tile::Empty)
                && !p.farm[j].stable
                && !future_site_locked(p, j)
            {
                Some((i, j))
            } else {
                None
            }
        })
    });
    let (a, b) = pair.ok_or("no two adjacent empty farm spaces for the pasture")?;
    crate::engine::build_specified_pasture(p, &[a, b], 2)?;
    Ok(EffectResult::Resolved)
}

/// Count distinct crop types (Grain/Vegetable) in a sow detail.
// Count distinct crop types (Grain/Vegetable) in a sow detail.
fn count_distinct_sown_crops(detail: Option<&Detail>) -> u32 {
    use crate::engine::Detail;
    let mut crops = std::collections::BTreeSet::new();
    match detail {
        Some(Detail::Sow { plantings, .. }) | Some(Detail::SowDetailed { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        Some(Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. }) => {
            for planting in plantings {
                crops.insert(planting.crop);
            }
        }
        _ => {}
    }
    crops.len() as u32
}

/// Gain `amount` of `good` on the card owner. Shared by the handlers below.
fn gain_good(
    ctx: &mut DispatchContext<'_>,
    good: Good,
    amount: u32,
) -> Result<EffectResult, String> {
    gain_good_for_player(ctx.player, good, amount)?;
    Ok(EffectResult::Resolved)
}

fn gain_good_for_player(player: &mut Player, good: Good, amount: u32) -> Result<(), String> {
    let next = player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    player.supply.set(good, next);
    Ok(())
}

/// Use the successful construction's room delta, not the requested cells
/// or the number of times the action fired. The same pre-action snapshot
/// is retained across a paused trigger order.
fn rooms_built_of_material(previous: &Player, player: &Player, house: House) -> u32 {
    if previous.id != player.id || previous.house != house || player.house != house {
        return 0;
    }
    player.rooms().saturating_sub(previous.rooms()) as u32
}

fn award_room_build_gain(
    previous: &Player,
    player: &mut Player,
    house: House,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let rooms = rooms_built_of_material(previous, player, house);
    if rooms != 0 {
        let total = amount.checked_mul(rooms).ok_or("room reward overflow")?;
        gain_good_for_player(player, good, total)?;
    }
    Ok(())
}

/// An extra BuildRooms action (A149) resolves during AfterWorker, after the
/// ordinary construction phase. Apply just the room rewards to its fully
/// paid projection; replaying the whole phase would repeat unrelated effects.
pub(crate) fn award_pending_room_build_gains(
    card_set: &CardSet,
    previous: &Player,
    projected: &mut Player,
) -> Result<(), String> {
    for id in &previous.played_cards {
        let Some(card) = card_set.definition(id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::AfterRoomBuildGain {
                house,
                good,
                amount,
            } = effect
            {
                award_room_build_gain(previous, projected, *house, *good, *amount)?;
            }
        }
    }
    Ok(())
}

fn handle_after_clay_construction_gain(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let Some(prev) = &trigger.previous_player else {
        return Ok(EffectResult::Resolved);
    };
    let current = &ctx.player;
    // The clay-construction condition is house material + a change in rooms or
    // an upgrade to stone. It does NOT require that an improvement was bought
    // in this action: the legacy cards::after_clay_construction fired on the
    // condition alone, and the equivalence tests pin that behaviour.
    let qualifies = (prev.house == House::Clay && current.rooms() > prev.rooms())
        || (prev.house == House::Clay && current.house == House::Stone);
    let _ = &trigger.improvement;
    if qualifies {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// True when the clay-construction event was a RENOVATION: the house changed
// material during this action (`engine::renovate` is the only writer of
// `Player::house`, so Wood -> Clay and Clay -> Stone are exactly the two
// renovations the 2016 rules define). Shared by the trigger condition
// (`effect_condition_holds`) and the D081/B016 handlers so the gate can never
// disagree with the execution.
fn renovation_qualifies(player: &crate::model::Player, trigger: &PhaseTriggerData) -> bool {
    trigger.site == EventKind::ClayConstruction
        && trigger
            .previous_player
            .as_ref()
            .is_some_and(|prev| prev.house != player.house)
}

// D081 屋根梯子 (Roof Ladder): gain `amount` of `good` (printed card: 1
// stone) at the end of each renovation. The printed gain is fixed and
// unconditional once the renovation condition holds, so it applies directly.
fn handle_after_renovation_food_and_points_if_round_in_range(
    ctx: &mut DispatchContext<'_>,
    min_round: u8,
    max_round: u8,
    food: u32,
    points: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.player.house != crate::model::House::Stone
        || !(min_round..=max_round).contains(&ctx.round)
    {
        return Ok(EffectResult::Resolved);
    }
    let next_food = ctx
        .player
        .supply
        .get(Good::Food)
        .checked_add(food)
        .ok_or("resource overflow")?;
    ctx.player.supply.set(Good::Food, next_food);
    let next_points = ctx
        .player
        .bonus_points
        .checked_add(i32::try_from(points).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    ctx.player.bonus_points = next_points;
    Ok(EffectResult::Resolved)
}

fn fireplace_upgrade_qualifies(player: &crate::model::Player, trigger: &PhaseTriggerData) -> bool {
    use crate::model::Improvement;
    let count_fireplaces = |improvements: &[Improvement]| {
        improvements
            .iter()
            .filter(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
            .count()
    };
    let count_hearths = |improvements: &[Improvement]| {
        improvements
            .iter()
            .filter(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
            .count()
    };
    trigger.site == EventKind::ClayConstruction
        && trigger.previous_player.as_ref().is_some_and(|prev| {
            let fireplace_delta = count_fireplaces(&prev.improvements)
                .saturating_sub(count_fireplaces(&player.improvements));
            let hearth_delta = count_hearths(&player.improvements)
                .saturating_sub(count_hearths(&prev.improvements));
            fireplace_delta == 1 && hearth_delta == 1
        })
}

fn handle_after_fireplace_upgrade_gain(
    ctx: &mut DispatchContext<'_>,
    wood: u32,
    vegetable: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !fireplace_upgrade_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    for (good, amount) in [(Good::Wood, wood), (Good::Vegetable, vegetable)] {
        let next = p
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(good, next);
    }
    Ok(EffectResult::Resolved)
}

fn handle_after_renovation_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

fn handle_after_renovation_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
    rounds: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || ctx.player.house == House::Wood {
        return Ok(EffectResult::Resolved);
    }
    if ctx.card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
        return Ok(EffectResult::Resolved);
    }
    *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
    schedule_next_round_goods(ctx, card_id, *good, amount, rounds);
    Ok(EffectResult::Resolved)
}

fn schedule_next_round_goods(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: Good,
    amount: u32,
    rounds: u8,
) {
    let current = ctx.round;
    for target in current.saturating_add(1)..=current.saturating_add(rounds).min(14) {
        ctx.player.schedule_round_space_delivery(
            target,
            card_id,
            crate::model::RoundSpacePayload::Good { good, amount },
        );
    }
}

fn handle_after_renovation_place_on_round_spaces_repeating(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
    rounds: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || ctx.player.house == House::Wood {
        return Ok(EffectResult::Resolved);
    }
    let current = ctx.round;
    for offset in 1..=rounds {
        ctx.player.schedule_round_space_delivery(
            current + offset,
            card_id,
            crate::model::RoundSpacePayload::Good {
                good: *good,
                amount,
            },
        );
    }
    Ok(EffectResult::Resolved)
}

fn handle_special_breed(
    ctx: &mut DispatchContext<'_>,
    grain: u32,
    allow_field_grain: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    crate::breeding::special_breed_one(ctx.player, grain, allow_field_grain);
    Ok(EffectResult::Resolved)
}

fn handle_non_harvest_round_end_choose_exchange(
    ctx: &mut DispatchContext<'_>,
    options: &[(crate::model::Good, u32, crate::model::Good, u32)],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let best = options
        .iter()
        .filter(|(give, give_amt, _, _)| ctx.player.supply.get(*give) >= *give_amt)
        .max_by_key(|(_, _, _, recv_amt)| *recv_amt);
    if let Some(&(give, give_amt, recv, recv_amt)) = best {
        let cur_give = ctx.player.supply.get(give);
        ctx.player.supply.set(give, cur_give - give_amt);
        let cur_recv = ctx.player.supply.get(recv);
        ctx.player
            .supply
            .set(recv, cur_recv.saturating_add(recv_amt));
    }
    Ok(EffectResult::Resolved)
}

fn handle_non_harvest_round_end_bake_bread(
    ctx: &mut DispatchContext<'_>,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    if crate::engine::can_bake_bread(ctx.player) {
        crate::engine::bake_bread_max(ctx.player)?;
    }
    Ok(EffectResult::Resolved)
}

/// Shared helper to grant `goods` and `points` (`Player::bonus_points`) for
/// `predicate: round_in` effects.
fn grant_goods_and_points(
    player: &mut Player,
    goods: &[(Good, u32)],
    points: u32,
) -> Result<(), String> {
    for &(good, amount) in goods {
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
    }
    if points > 0 {
        let add = i32::try_from(points).map_err(|_| "bonus points overflow")?;
        player.bonus_points = player
            .bonus_points
            .checked_add(add)
            .ok_or("bonus points overflow")?;
    }
    Ok(())
}

/// Reusable `after_renovation` + `predicate: round_in` handler (e.g., B134
/// 名家録の編纂者 / Housebook Master).
#[allow(clippy::too_many_arguments)]
fn handle_after_renovation_in_rounds(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    rounds: &crate::cards::RoundFilter,
    house: Option<House>,
    goods: &[(Good, u32)],
    points: u32,
    once_per_game: bool,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) || !rounds.matches(ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    if let Some(required_house) = house {
        if ctx.player.house != required_house {
            return Ok(EffectResult::Resolved);
        }
    }
    if once_per_game {
        let use_key = format!("{card_id}:after_renovation_in_rounds");
        if ctx.card_uses_game.get(&use_key).copied().unwrap_or(0) >= 1 {
            return Ok(EffectResult::Resolved);
        }
        ctx.card_uses_game.insert(use_key, 1);
    }
    grant_goods_and_points(ctx.player, goods, points)?;
    Ok(EffectResult::Resolved)
}

// B054 肥料運搬車 (Tumbrel): the after-sow per-stable gain. The condition
// scan already gated the site to `EventKind::AfterSow`; this handler counts
// the owner's standing stables (fenced or not — the printed card pays per
// stable on the farm) and grants `amount * stables` of `good`. Zero stables
// grant nothing.
fn handle_after_sow_gain_per_stable(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let stables = ctx.player.occupied_stables();
    if stables == 0 {
        return Ok(EffectResult::Resolved);
    }
    let total = amount
        .checked_mul(stables as u32)
        .ok_or("after-sow gain overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(total)
        .ok_or("resource overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// E079 土起こしシャベル (Field Spade): the after-sow stone gain. The
// condition scan already gated the site to `EventKind::AfterSow` and (when
// a rich payload is present) the sown-field count to `>= min_fields`; a
// legacy payload-less dispatch grants like `AfterSowGainPerStable`'s
// fallback. Unlike `AfterSowGain` this variant does not require an
// unconditional sow (printed: each time at least 1 field is sown).
fn handle_after_sow_gain_if_sown_at_least(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
    min_fields: u32,
) -> Result<EffectResult, String> {
    if let Some(payload) = ctx.player.last_sow_payload.as_ref() {
        if (payload.sown_field_count as u32) < min_fields {
            return Ok(EffectResult::Resolved);
        }
    }
    gain_good(ctx, *good, amount)
}

// E071 牛糞 (Cow Patty): place `amount` additional crops of the planted
// type on each sown field orthogonally adjacent to a pasture. The rich
// payload's per-field records carry the adjacency computed at sow time;
// a record only pays when the field still holds the planted crop, so a
// stale payload can never invent crops on an unrelated tile. No record
// (legacy payload-less dispatch) places nothing.
fn handle_after_sow_extra_crop_on_pasture_adjacent(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(payload) = ctx.player.last_sow_payload.clone() else {
        return Ok(EffectResult::Resolved);
    };
    for record in payload.sown_fields.iter().filter(|r| r.adjacent_to_pasture) {
        let cell = ctx
            .player
            .farm
            .get_mut(record.cell)
            .ok_or("after-sow extra crop: cell out of range")?;
        if let Tile::Field { crop, remaining } = &mut cell.tile {
            if *crop == Some(record.crop) {
                let extra = u8::try_from(amount).map_err(|_| "after-sow extra crop overflow")?;
                *remaining = remaining
                    .checked_add(extra)
                    .ok_or("after-sow extra crop overflow")?;
            }
        }
    }
    Ok(EffectResult::Resolved)
}

// B016 解体ハンマー (Mining Hammer): after each renovation the owner MAY build
// up to `free_stables` stables without paying wood. The construction is
// optional, so the handler asks the player through a
// `PendingKind::AfterRenovationBuildStable` decision whenever this dispatch
// can represent a pause carries it (main's chosen-order / single-effect pause
// machinery); the one-shot headless path declines the optional build via `PendingKind::default_resolution`, recorded as a real
// `pending_resolution` event so replay stays exact.
fn handle_after_renovation_build_stable(
    ctx: &mut DispatchContext<'_>,
    free_stables: u32,
    trigger: &PhaseTriggerData,
    source_card: &str,
) -> Result<EffectResult, String> {
    if !renovation_qualifies(ctx.player, trigger) {
        return Ok(EffectResult::Resolved);
    }
    // Legal stable sites at decision time. The engine already caps a farm at
    // 4 stables, so an empty list means there is nothing to build and the
    // optional effect resolves without a decision.
    let cells: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&i| crate::engine::stable_site_available(ctx.player, i))
        .collect();
    if free_stables == 0 || cells.is_empty() || !ctx.pause_permitted {
        return Ok(EffectResult::Resolved);
    }
    let decision = PendingDecision::new(
        0, // stamped by the engine when it actually pauses
        ctx.card_owner,
        crate::pending::PendingKind::AfterRenovationBuildStable {
            source_card: source_card.to_owned(),
            free_stables,
            cells,
        },
        String::new(), // stamped by the engine
        serde_json::json!({ "card": source_card }),
    );
    Ok(EffectResult::Pending(decision))
}

// E111 世捨て人: shared gain logic for its round-start and harvest-start
// halves. The no-minor-improvements condition needs card definitions, so it
// is checked here rather than in the generic condition scan.
fn handle_gain_if_no_minor_played(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let played = ctx.player.played_cards.clone();
    let condition = played.iter().all(|id| {
        ctx.card_set
            .definition(id)
            .is_none_or(|card| card.kind != crate::cards::CardKind::MinorImprovement)
    });
    if condition {
        let p = &mut ctx.player;
        let next = p
            .supply
            .get(*good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        p.supply.set(*good, next);
    }
    Ok(EffectResult::Resolved)
}

// ============================================================================
// Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
//
// B106 applies for real (unconditional when goods sit on the revealed round
// spaces). The optional cards stay dormant: a round-start PendingDecision has
// no resolution window (`GameState::start_round` discards the dispatch
// Transition and several owners would overwrite one shared `pending` slot),
// which is the PR #385 finding (c) brick pattern. Applying them needs a
// round-start plan channel carrying the player's choice; the trigger
// vocabulary, dispatch wiring and condition predicates are already in place.
/// The four building materials used by the Wares Salesman rule, in stable
/// choice order.
const BUILDING_MATERIALS: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];

/// Add one material when an effect has a positive food reward for it.
fn add_food_conversion_material(
    materials: &mut BTreeSet<Good>,
    cost: Good,
    reward: Good,
    amount: u32,
) {
    if amount > 0 && reward == Good::Food && cost.is_building_material() {
        materials.insert(cost);
    }
}

/// Add the building materials that an effect can spend to receive food.
/// This is intentionally based on printed effect structure, not whether its
/// condition is true or the owner can currently pay: conditional and
/// action-linked converters still qualify when the card is played.
fn collect_food_conversion_materials(effect: &CardEffect, materials: &mut BTreeSet<Good>) {
    match effect {
        CardEffect::HarvestFieldOptionalExchange {
            cost,
            cost_amount,
            gain,
            gain_amount,
        } => {
            add_food_conversion_material(materials, *cost, *gain, (*gain_amount).min(*cost_amount))
        }
        CardEffect::HarvestFeedingOptionalExchange { options } => {
            for option in options {
                if option.receive_food > 0 {
                    for (good, amount) in &option.give {
                        if *amount > 0 && good.is_building_material() {
                            materials.insert(*good);
                        }
                    }
                }
            }
        }
        CardEffect::OnPlayExchange { give, receive, .. } => {
            let receives_food = receive.iter().any(|resource| {
                matches!(resource, &crate::cards::ExchangeResource::Good(Good::Food))
            });
            if receives_food {
                for resource in give {
                    if let crate::cards::ExchangeResource::Good(good) = resource {
                        add_food_conversion_material(materials, *good, Good::Food, 1);
                    }
                }
            }
        }
        CardEffect::OnPlayExchangeGain {
            give,
            give_amount,
            receive,
            receive_amount,
        } => add_food_conversion_material(
            materials,
            *give,
            *receive,
            (*receive_amount).min(*give_amount),
        ),
        CardEffect::AfterWorkerPayToScheduleFood {
            pay_good,
            pay_amount,
            rounds,
            ..
        } => {
            if *pay_amount > 0 && *rounds > 0 && pay_good.is_building_material() {
                materials.insert(*pay_good);
            }
        }
        CardEffect::AfterWorkerOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            ..
        } => add_food_conversion_material(
            materials,
            *give,
            *receive,
            (*receive_amount).min(*give_amount),
        ),
        CardEffect::BeforeBakeBreadOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            ..
        } => add_food_conversion_material(
            materials,
            *give,
            *receive,
            (*receive_amount).min(*give_amount),
        ),
        CardEffect::AfterBakeBreadOptionalExchange {
            give,
            give_amount,
            receive,
            receive_amount,
            ..
        } => add_food_conversion_material(
            materials,
            *give,
            *receive,
            (*receive_amount).min(*give_amount),
        ),
        CardEffect::WorkPhaseStartOptionalExchange {
            give,
            give_amount,
            receive,
            ..
        } if *give_amount > 0
            && give.is_building_material()
            && receive
                .iter()
                .any(|(good, amount)| *good == Good::Food && *amount > 0) =>
        {
            materials.insert(*give);
        }
        _ => {}
    }
}

/// The 24 A–E converters on the BGA Wares Salesman list cross-checked for PR
/// #859. Entries are explicit because some printed effects are
/// conditional/action-linked or represented by a custom, not-a-resource-swap
/// effect variant; their eligible material set must not depend on whether
/// that effect happened to be modeled in the engine. See
/// `docs/e144-candidate-audit.md` for the printed-text audit and the known
/// non-converter that would otherwise be a false positive in a legacy model.
const E144_PRINTED_CONVERTERS: &[(&str, &[Good])] = &[
    ("A034", &[Good::Wood]),              // Loppers: wood + fence -> food + point
    ("A040", &[Good::Clay]),              // Potter's Yard: clay -> food
    ("A048", &[Good::Wood]),              // Shaving Horse: conditional wood -> food
    ("A056", &[Good::Wood]),              // Basket: wood -> food
    ("A108", &[Good::Wood]),              // Mushroom Collector: wood -> food
    ("A138", &[Good::Wood]),              // Harpooner: action-linked wood -> food
    ("A159", &[Good::Wood]),              // Joiner of the Sea: opponent wood -> food
    ("B042", &[Good::Wood]),              // Forest Inn: variable wood -> wood + food
    ("B053", &[Good::Wood, Good::Stone]), // Sculpture Course: choose wood or stone
    ("B109", &[Good::Wood]),              // Paper Maker: conditional wood -> food
    ("C055", &[Good::Wood, Good::Clay, Good::Stone]), // Studio: three exchanges
    ("C139", &[Good::Reed]),              // Basketmaker's Wife: reed -> food
    ("C153", &[Good::Wood]),              // Pattern Maker: wood -> food + grain + point
    ("D046", &[Good::Reed]),              // Pellet Press: reed -> future food
    ("D060", &[Good::Clay]),              // Large Pottery: clay -> food
    ("D107", &[Good::Clay]),              // Bellfounder: clay -> food OR points
    ("D108", &[Good::Stone]),             // Stone Carver: stone -> food
    ("D133", &[Good::Wood]),              // Beer Tent Operator: wood + grain -> food + point
    ("D155", &[Good::Wood]),              // Ebonist: wood -> food + grain
    ("E039", &[Good::Clay]),              // Paintbrush: clay -> food OR point
    ("E054", &BUILDING_MATERIALS),        // Contraband: conditional, any building material
    ("E106", &BUILDING_MATERIALS),        // Emergency Seller: choose a building material
    ("E109", &[Good::Reed]),              // Braid Maker: reed -> food
    ("E153", &[Good::Stone]),             // Stone Sculptor: stone -> food + point
];

/// Return the printed building-material types which a played card can turn
/// into food. The official BGA list is authoritative for current cards; the
/// typed-effect scan also handles future/custom definitions with the same
/// structured exchange semantics.
fn wares_salesman_materials(card: &CardDefinition) -> Vec<Good> {
    // C054 露店 (Market Stall) pays a grain and a fence for food. An older
    // card-spec approximation encoded the fence as wood, which would make a
    // generic typed-effect scan falsely qualify it. Fences are not building
    // materials, so keep this printed-text exception until the effect model
    // can represent fence payments directly.
    if card.id == "C054" {
        return Vec::new();
    }

    let mut materials = BTreeSet::new();
    if let Some((_, listed)) = E144_PRINTED_CONVERTERS
        .iter()
        .find(|(card_id, _)| *card_id == card.id.as_str())
    {
        materials.extend(listed.iter().copied());
    } else {
        for effect in &card.effects {
            collect_food_conversion_materials(effect, &mut materials);
        }
    }
    BUILDING_MATERIALS
        .into_iter()
        .filter(|good| materials.contains(good))
        .collect()
}

fn major_improvement_food_conversion_material(
    improvement: crate::model::Improvement,
) -> Option<Good> {
    match improvement {
        crate::model::Improvement::Joinery => Some(Good::Wood),
        crate::model::Improvement::Pottery => Some(Good::Clay),
        crate::model::Improvement::Basketry => Some(Good::Reed),
        _ => None,
    }
}

fn gain_wares_salesman_reward(player: &mut Player, material: Good) -> Result<(), String> {
    if !material.is_building_material() {
        return Err("Wares Salesman selected a non-building resource".into());
    }
    let mut supply = player.supply.clone();
    let material_total = supply
        .get(material)
        .checked_add(1)
        .ok_or("resource overflow")?;
    supply.set(material, material_total);
    supply.reed = supply.reed.checked_add(1).ok_or("resource overflow")?;
    player.supply = supply;
    Ok(())
}

/// Fire E144 for a card-play or major-improvement-build event. The choice is
/// made by each Wares Salesman owner, even when another player caused the
/// event. If a different choice is already pending, queue E144 after it rather
/// than discarding either effect.
#[allow(clippy::too_many_arguments)]
fn dispatch_wares_salesman(
    card_set: &CardSet,
    triggering_card_id: &str,
    materials: &[Good],
    event_kind: EventKind,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
    resume_after_clay_card_count: Option<usize>,
) -> Result<(), String> {
    if materials.is_empty() {
        return Ok(());
    }
    let choices = BUILDING_MATERIALS
        .into_iter()
        .filter(|good| materials.contains(good))
        .collect::<Vec<_>>();
    if choices.is_empty() {
        return Ok(());
    }

    let owners = players
        .iter()
        .enumerate()
        .map(|(owner, player)| {
            let salesman_cards = player
                .played_cards
                .iter()
                .filter(|card_id| {
                    card_set.definition(card_id).is_some_and(|card| {
                        card.effects.iter().any(|effect| {
                            matches!(effect, CardEffect::AfterAnyPlayerCardPlayedGainWares)
                        })
                    })
                })
                .cloned()
                .collect::<Vec<_>>();
            (owner, salesman_cards)
        })
        .collect::<Vec<_>>();

    for (owner, salesman_cards) in owners {
        for salesman_id in salesman_cards {
            consume_budget(event_budget)?;
            let limit = card_use_limits
                .get(&salesman_id)
                .copied()
                .unwrap_or(u32::MAX);
            check_card_use(card_uses, &salesman_id, event_kind, limit)?;
            if choices.len() == 1 {
                gain_wares_salesman_reward(&mut players[owner], choices[0])?;
                continue;
            }

            let kind = PendingKind::ChooseGain {
                source_card: salesman_id,
                options: choices
                    .iter()
                    .copied()
                    .map(|good| crate::pending::GainOption { good, amount: 1 })
                    .collect(),
            };
            let mut context = serde_json::json!({
                "e144_wares_salesman": true,
                "triggering_card_id": triggering_card_id,
            });
            if let Some(existing) = pending.as_mut() {
                crate::pending::append_deferred_decision(
                    existing,
                    DeferredDecision {
                        player: owner,
                        kind,
                        context,
                    },
                )?;
            } else {
                if let Some(card_count) = resume_after_clay_card_count {
                    context["phase"] = serde_json::json!("Interrupt");
                    context["card_index"] = serde_json::json!(card_count);
                    context["effect_index"] = serde_json::json!(0);
                }
                *pending = Some(PendingDecision::new(0, owner, kind, String::new(), context));
            }
        }
    }
    Ok(())
}

pub(crate) fn dispatch_wares_salesman_after_card_play(
    card_set: &CardSet,
    triggering_card_id: &str,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<(), String> {
    let Some(card) = card_set.definition(triggering_card_id) else {
        return Ok(());
    };
    if !matches!(
        card.kind,
        crate::cards::CardKind::Occupation | crate::cards::CardKind::MinorImprovement
    ) {
        return Ok(());
    }
    let materials = wares_salesman_materials(card);
    dispatch_wares_salesman(
        card_set,
        triggering_card_id,
        &materials,
        EventKind::CardPlayed,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_wares_salesman_after_major_build(
    card_set: &CardSet,
    actor: usize,
    improvement: Option<crate::model::Improvement>,
    players: &mut [Player],
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
    pending: &mut Option<PendingDecision>,
) -> Result<(), String> {
    let Some(improvement) = improvement else {
        return Ok(());
    };
    let Some(material) = major_improvement_food_conversion_material(improvement) else {
        return Ok(());
    };
    let resume_card_count = players
        .get(actor)
        .ok_or("invalid actor for Wares Salesman build trigger")?
        .played_cards
        .len();
    dispatch_wares_salesman(
        card_set,
        improvement.id(),
        &[material],
        EventKind::ClayConstruction,
        players,
        event_budget,
        card_uses,
        card_use_limits,
        pending,
        Some(resume_card_count),
    )
}

// ============================================================================

// Legacy compatibility functions (kept for equivalence testing).
// These are the original implementations from cards.rs, renamed with _legacy suffix.
/// Apply `CardEffect::BeforeBakeGainPerAccumulationWorker` effects for `player`
/// immediately before a Bake Bread action executes (e.g. B067 手押し台車).
pub fn apply_before_bake_gains(
    card_set: &CardSet,
    player: &mut Player,
    workers_on_accumulation_spaces: u32,
    event_budget: &mut u32,
    card_uses: &mut BTreeMap<String, u32>,
    card_use_limits: &BTreeMap<String, u32>,
) -> Result<(), String> {
    if !card_set.enabled() || workers_on_accumulation_spaces == 0 {
        return Ok(());
    }
    let played = player.played_cards.clone();
    for card_id in &played {
        let Some(card) = card_set.definition(card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::BeforeBakeGainPerAccumulationWorker { good, amount } = effect {
                if *amount == 0 {
                    continue;
                }
                consume_budget(event_budget)?;
                let limit = card_use_limits.get(card_id).copied().unwrap_or(u32::MAX);
                check_card_use(card_uses, card_id, EventKind::BeforeBakeBread, limit)?;
                player
                    .supply
                    .gain(*good, *amount * workers_on_accumulation_spaces);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub mod legacy;

#[cfg(test)]
mod e144_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod a052_throwing_axe_tests;

// 2026-11-20 static review boundary tests (#386/#387 triage, implementation
// card 3/4): B062 (Pitchfork) and B121 (Geologist) driven through the real
// engine placement path. B062 must pay food 3 to the card owner whenever the
// owner uses GrainSeeds while a family member (ANY player's) stands on
// Farmland: another player's worker fires the gain, the owner's own worker
// fires it too, and an unoccupied Farmland never fires. B121 pays clay 1 for
// Forest/ReedBank always, and for ClayPit only at 3+ players, so a 2-player
// ClayPit placement must pay exactly the accumulated clay and nothing more.
#[cfg(test)]
mod b062_b121_condition_boundary_tests;
