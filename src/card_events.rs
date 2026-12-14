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
use counters::*;
#[cfg(test)]
mod counter_card_tests;
mod dispatch;
pub use dispatch::{
    dispatch_after_bake_bread, dispatch_after_clay_construction,
    dispatch_after_clay_construction_with_accumulations, dispatch_after_harvest_bake,
    dispatch_after_harvest_bake_with_accumulations, dispatch_after_harvest_complete,
    dispatch_after_harvest_complete_with_accumulations, dispatch_after_major_improvement_placed,
    dispatch_after_sow, dispatch_after_sow_with_accumulations, dispatch_after_worker,
    dispatch_after_worker_with_accumulations, dispatch_after_worker_with_board_context,
    dispatch_after_worker_with_board_context_and_accumulations,
    dispatch_after_worker_with_previous, dispatch_before_bake_bread, dispatch_before_work_step,
    dispatch_field_gained, dispatch_harvest_field, dispatch_harvest_field_with_accumulations,
    dispatch_play, dispatch_play_with_accumulations, dispatch_round_end,
    dispatch_round_end_with_accumulations, dispatch_start_round,
    dispatch_start_round_with_accumulations, dispatch_work_phase_end,
    dispatch_work_phase_end_with_accumulations, dispatch_work_phase_start,
    dispatch_work_phase_start_with_accumulations,
};

use crate::card_zones::{move_card, CardMoveCtx, CardZone};
use crate::cards::{
    future_site_locked, AccumulationCountMode, AccumulationMatcher, CardEffect, CardSet,
    OrdinalTier,
};
use crate::engine::Detail;
use crate::model::{Animal, Crop, Good, House, Player, Space, Tile};
use crate::pending::{ChainPosition, PendingDecision, PendingKind, Transition};
use crate::registry::EventKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
}

// Mapping from CardEffect variant to its TriggerPhase.
fn effect_phase(effect: &CardEffect) -> TriggerPhase {
    match effect {
        #[cfg(test)]
        // The probe models an effect whose resolution needs a player choice,
        // which is exactly the Interrupt phase (2016 Lookout p.8: the active
        // player resolves their own effects in the order they choose).
        CardEffect::PendingProbe { .. } => TriggerPhase::Interrupt,
        #[cfg(test)]
        // Fires on the field-gain/field-plowed site (After phase).
        CardEffect::FieldGainedProbe { .. } => TriggerPhase::After,
        // Prerequisite blocks play — Replace phase (can prevent the play)
        CardEffect::Prerequisite { .. } => TriggerPhase::Replace,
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
        CardEffect::OnPlayGainIfRemainingRounds { .. } => TriggerPhase::Before,
        // On-play resource exchange — Before phase (instantaneous at play time)
        CardEffect::OnPlayExchange { .. } => TriggerPhase::Before,
        // A135 家畜官 (Animal Reeve) and siblings: on-play cumulative
        // remaining-rounds tier table is an instantaneous play-time effect —
        // Before phase.
        CardEffect::OnPlayGainByRemainingRounds { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerImprovementPlayed { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPerCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => TriggerPhase::Before,
        // On-play animal gain is an instantaneous play-time effect — Before
        // phase. Its placement plan is derived and applied via place_animals
        // (the play executor cannot represent a play-time pause).
        CardEffect::OnPlayGainAnimal { .. } => TriggerPhase::Before,
        // D007 三つ又の矛: instantaneous on-play gain; the exact-round row is
        // selected by effect_condition_holds.
        CardEffect::OnPlayGainIfRound { .. } => TriggerPhase::Before,
        // On-play plow fields are instantaneous play-time effects — Before
        // phase. Placement is derived from the board via auto_plow_fields and
        // never needs a player decision at play time.
        CardEffect::OnPlayPlowField { .. } => TriggerPhase::Before,
        // A001/C002/E001: free (or card-priced) stable builds are
        // instantaneous at play time — Before phase.
        CardEffect::OnPlayBuildStable { .. } => TriggerPhase::Before,
        CardEffect::OnPlayRenovate { .. } => TriggerPhase::Before,
        // B-deck on-play chapter 1 (B002/B003/B005/B008/B009) — Before phase.
        // The hand-dependent ones (B003/B005) resolve deterministically from
        // the dispatcher context; the play executor cannot represent a
        // play-time pause, so the printed choices use fixed engine policies
        // (documented on each handler).
        CardEffect::OnPlayBuildPasture { .. } => TriggerPhase::Before,
        CardEffect::OnPlayAddGoodToSingleGoodFields { .. } => TriggerPhase::Before,
        CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainByHandOccupationCount { .. } => TriggerPhase::Before,
        CardEffect::OnPlayExchangeGain { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainOrExchangeAnimal { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainEachWithAtLeast { .. } => TriggerPhase::Before,
        // A006 納屋: per-matching-improvement gain is instantaneous at play
        // time — Before phase, same as the other on-play gains.
        CardEffect::OnPlayGainPerMatchingImprovement { .. } => TriggerPhase::Before,
        // Passive effects are continuous — model as Before (no choices)
        CardEffect::Passive { .. } => TriggerPhase::Before,
        // Worker completion triggers — After phase
        CardEffect::AfterWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfUsed { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerGainAnimal { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpendPlowField { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerScheduleFood { .. } => TriggerPhase::After,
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
        // C021 石の心臓: a round-start scan reads the newly revealed round card.
        CardEffect::StartRoundFamilyGrowthIfRevealed { .. } => TriggerPhase::After,
        // Fired only by the play dispatcher's dedicated after-play scan.
        CardEffect::AfterOccupationGainPerFoodCost { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        CardEffect::AfterOccupationGain { .. } => TriggerPhase::After, // fired by the dedicated after-play scan
        // Improvement played from hand — After phase (fired by dispatch_play's after-play scan)
        CardEffect::AfterImprovementPlayedGain { .. } => TriggerPhase::After,
        // B049 天秤 — After phase (fired by dispatch_play's two dedicated
        // after-play scans)
        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => TriggerPhase::After,
        // Clay construction purchase — After phase
        CardEffect::AfterClayConstructionGain { .. } => TriggerPhase::After,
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
        // B067: automatic gain before the Bake Bread conversion.
        CardEffect::PersonOnAccumulationSpaceGain { .. } => TriggerPhase::Before,
        // D066 and A030/C061: owner choices at the dedicated bake sites.
        CardEffect::BeforeBakeBreadOptionalExchange { .. }
        | CardEffect::AfterBakeBreadOptionalExchange { .. } => TriggerPhase::Interrupt,
        // Any-player worker triggers — After phase (fired by dispatch_after_worker_any_player)
        CardEffect::AfterAnyWorkerGain { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerOthersGain { .. } => TriggerPhase::After,
        // AfterWorkerSpace triggers — After phase
        CardEffect::AfterWorkerSpaceBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBuildRooms { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpacePlowFields { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceFamilyGrowthIfRoom { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceImprovementAction { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceBakeBread { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceGrantSow { .. } => TriggerPhase::After,
        CardEffect::AfterWorkerSpaceGainIfUnusedUsed { .. } => TriggerPhase::After,
        CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => TriggerPhase::After,
        // Harvest start field check — After phase (fired by dispatch_harvest_field)
        CardEffect::HarvestStartGainIfFields { .. } | CardEffect::HarvestStartGain { .. } => {
            TriggerPhase::After
        }
        CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
        | CardEffect::AfterWorkerAccumulationCountGain { .. }
        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
        | CardEffect::AfterWorkerGainPerBakingImprovement { .. } => TriggerPhase::After,
        CardEffect::AfterSowGain { .. } => TriggerPhase::After,
        CardEffect::AfterSowGainPerDistinctCrop { .. } => TriggerPhase::After,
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
        CardEffect::OnPlayAddStoneToEmptyFields { .. } => TriggerPhase::Before,
        // PostPlayPassLeft is zone-move metadata; classify as Before so the
        // play-time scan sees it, but the handler is a no-op (the engine arm
        // performs the move).
        CardEffect::PostPlayPassLeft => TriggerPhase::Before,
        // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064) — After phase
        CardEffect::StartRoundPlowFieldIfHouse { .. } => TriggerPhase::After,
        CardEffect::StartRoundCopyUnusedRoundSpace { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlayCardIfStoneHouse { .. } => TriggerPhase::After,
        CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => TriggerPhase::After,
        CardEffect::StartRoundExchangeForFoodAndPoints { .. } => TriggerPhase::After,
        CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => TriggerPhase::After,
        // A019/A044/A047/B020/D043: the placement is instantaneous at play
        // time (Before phase, resolved by dispatch_play); the round-start
        // collection is the sibling variant below.
        CardEffect::OnPlayPlaceOnRoundSpaces { .. }
        | CardEffect::OnPlayPlaceAlternatingPayloads { .. } => TriggerPhase::Before,
        CardEffect::StartRoundCollectOwnRoundSpace => TriggerPhase::After,
        // A120 レンガ大工: renovation-triggered placement — After phase, on
        // the same ClayConstruction site as the D081/B016 follow-ups.
        CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => TriggerPhase::After,
        // Dormant: harvest-feeding effects (D012, A062, C055, C059, C063,
        // D062, D084) are executed plan-free/plan-driven by the engine's
        // harvest step (harvest.rs), not via the phase scan.
        CardEffect::HarvestFeedingGain { .. }
        | CardEffect::HarvestFeedingOptionalExchange { .. } => TriggerPhase::After,
        // D081 / B016 renovation follow-ups — After phase, same as the legacy
        // AfterClayConstructionGain they share the ClayConstruction site with.
        CardEffect::AfterRenovationGain { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationBuildStable { .. } => TriggerPhase::After,
        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => TriggerPhase::After,
        // B-band ch01 remaining effects (B054/B117/B160) — After phase of
        // their dedicated sites (`EventKind::AfterSow` / `WorkPhaseEnd`).
        CardEffect::AfterSowGainPerStable { .. }
        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => TriggerPhase::After,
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
        | CardEffect::WorkPhaseStartOptionalExchange { .. } => TriggerPhase::After,
        // C084 ライ麦飼料 family — After phase of the round-end site
        // (`EventKind::RoundEnd`); the condition scan keeps it to
        // non-harvest rounds only.
        CardEffect::SpecialBreed { .. } => TriggerPhase::After,
        // A041 キッチンスライサー: fireplace -> cooking-hearth upgrade —
        // After phase, on the same ClayConstruction site as the
        // D081/B016/A120 renovation follow-ups.
        CardEffect::AfterFireplaceUpgradeGain { .. } => TriggerPhase::After,
        // t_8614b22b chapter: A020's up-to-2 plow is instantaneous at
        // play time — Before phase; B033's remaining-round bonus points
        // and E155's round-window gains likewise; A054's payment fires
        // from the round-end dispatcher's After scan (SpecialBreed site).
        CardEffect::OnPlayPlowUpToFields { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainPointsPerRemainingRound { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainIfRoundAtMost { .. } => TriggerPhase::Before,
        CardEffect::OnPlayGainAnimalIfRoundAtMost { .. } => TriggerPhase::Before,
        CardEffect::RoundEndPayFoodOrBegging { .. } => TriggerPhase::After,
        // C157/C159/D048/E168: round-start gains — After phase of the
        // round-start site, same as the other `StartRound*` variants.
        CardEffect::StartRoundGainIfBuildingResourcesExceedAll { .. }
        | CardEffect::StartRoundGainAccumulationDifference { .. }
        | CardEffect::StartRoundGainIfHandOccupationsExceedImprovements { .. }
        | CardEffect::StartRoundGainAnimalPerEmptyRoom => TriggerPhase::After,
        CardEffect::AfterRenovationGrantExchange { .. }
        | CardEffect::AfterRenovationGainPerWorkerPlaced { .. }
        | CardEffect::AfterWorkerSpaceGrantRenovation { .. } => TriggerPhase::After,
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
        CardEffect::AfterAnyWorkerPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::MajorImprovementFreeFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterRoomBuildPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::BeforeCookingImprovementMoveFromCard { .. } => TriggerPhase::After,
        CardEffect::AfterAnyImprovementPlaceOnCard { .. } => TriggerPhase::After,
        CardEffect::FeedingPhaseGainPerCardCounter { .. } => TriggerPhase::After,
        CardEffect::GrowFamilyNoRoom => TriggerPhase::After,
        CardEffect::MoveAllCardCounterToSupply { .. } => TriggerPhase::After,
        CardEffect::ExchangeCardCounterForBoarOnCard { .. } => TriggerPhase::After,
        CardEffect::PlowField { trigger, .. } => match trigger {
            crate::cards::PlowFieldTrigger::OnPlay => TriggerPhase::Before,
            crate::cards::PlowFieldTrigger::AfterWorkerSpaces { .. }
            | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow
            | crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                TriggerPhase::After
            }
        },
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
    // Number of field tiles gained in the current field-gain event, set by
    // `dispatch_field_gained`. Effects listening on the `FieldGained` /
    // `FieldPlowed` sites read this via `custom(["count",
    // "fields_gained_this_event"])` to grant per-tile rewards (A105, E164)
    // or per-tile costs (C037). Zero outside a field-gain dispatch.
    pub fields_gained_this_event: u32,
    /// Public per-space occupant identities for B067. Only the before-bake
    /// dispatcher supplies this; legacy paths leave it empty and grant 0.
    pub space_occupant_players: Option<&'a std::collections::BTreeMap<Space, Vec<usize>>>,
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
            if !effect_condition_holds(
                effect,
                trigger_data,
                ctx.player,
                ctx.actor,
                ctx.used_spaces,
                ctx.round,
                card_id,
            ) {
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
                fields_gained_this_event: ctx.fields_gained_this_event,
                space_occupant_players: None,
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
            if !effect_condition_holds(
                effect,
                trigger_data,
                ctx.player,
                ctx.actor,
                ctx.used_spaces,
                ctx.round,
                card_id,
            ) {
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
    // This executor runs INSIDE a pending resolution, so a handler that wants
    // a second decision cannot be represented: the optional B016 stable is
    // declined here instead of pausing (documented needs_resolution).
    ctx.pause_permitted = false;
    // Map card_id to its definition for quick lookup
    let mut card_defs: std::collections::BTreeMap<String, &crate::cards::CardDefinition> =
        std::collections::BTreeMap::new();
    for card_id in &ctx.player.played_cards {
        if let Some(card) = ctx.card_set.definition(card_id) {
            card_defs.insert(card_id.clone(), card);
        }
    }

    for &idx in chosen_order {
        let trigger = &triggerable[idx];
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
        if !effect_condition_holds(
            effect,
            trigger_data,
            ctx.player,
            ctx.actor,
            ctx.used_spaces,
            ctx.round,
            &trigger.card_id,
        ) {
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
            all_players,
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
            *ctx.pending = Some(pending.clone());
            return Err("pending decision".into()); // Signal to caller to pause
        }
    }

    Ok(())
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
        crate::cards::CardRequirement::MinimumFences(min) => p.fences.len() >= usize::from(*min),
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
        crate::cards::CardRequirement::MinimumImprovements(min) => {
            crate::cards::improvement_count_in_front(ctx.card_set, p) >= u32::from(*min)
        }
        crate::cards::CardRequirement::NoHandDiscard => !p.has_discarded_from_hand,
        crate::cards::CardRequirement::HouseIs(house) => p.house == *house,
        crate::cards::CardRequirement::ExactRoomCount(n) => p.rooms() == usize::from(*n),
        crate::cards::CardRequirement::MinimumRound(min) => ctx.round >= *min,
        crate::cards::CardRequirement::RoundIn(filter) => filter.matches(ctx.round),
        crate::cards::CardRequirement::ExactFieldCount(n) => p.fields() == usize::from(*n),
        crate::cards::CardRequirement::MinimumPlayers(_) => true, // Validated at card set level
        crate::cards::CardRequirement::PastureCount(n) => p.pastures.len() >= usize::from(*n),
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
        // B033 暖炉: 「レンガか石の家」 — house material at least clay on
        // the wood < clay < stone ladder.
        crate::cards::CardRequirement::HouseAtLeast(minimum) => {
            crate::cards::house_rank(p.house) >= crate::cards::house_rank(*minimum)
        }
        // D037 彫像: unplayed rounds must outnumber unused farm spaces.
        crate::cards::CardRequirement::UnplayedRoundsMoreThanUnusedFarmSpaces => {
            usize::from(crate::cards::remaining_rounds(ctx.round))
                > crate::cards::unused_farm_space_count(p)
        }
        // A033 新しい土地: every farmyard space must be used.
        crate::cards::CardRequirement::FarmyardAllUsed => crate::cards::farmyard_all_used(p),
        // D048 市民のはりぼて: 「3部屋」 — at least `min` room tiles.
        crate::cards::CardRequirement::MinimumRooms(min) => p.rooms() >= usize::from(*min),
    };

    if !ok {
        return Err(format!("prerequisite failed for card {card_id}: {rule:?}"));
    }
    Ok(EffectResult::Resolved)
}

fn handle_passive(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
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
        // A016 踏み粘土 (Rammed Clay): the continuous half stamps a flag the
        // engine / evaluation / fence detail policies read for NEW segments.
        crate::cards::PassiveRule::FenceMaterialSubstitution => {
            p.fence_material_substitution = true
        }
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
        crate::cards::PassiveRule::AllowMajorViaMinor { .. } => {}
        // D081 屋根梯子: each renovation pays `n` less reed. The engine's
        // renovation gate and payment consult the accumulated field.
        crate::cards::PassiveRule::RenovationReedDiscount(n) => p.renovation_reed_discount += n,
        // B033 / D050 / E155: continuous restrictions consulted live by
        // the engine's legality gates (renovation, rounds 12-14 space
        // use, family growth); nothing to accumulate on play.
        crate::cards::PassiveRule::NoRenovation => {}
        crate::cards::PassiveRule::BlockedRounds12to14 => {}
        crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11 => {}
        crate::cards::PassiveRule::WorkerFreeClayToStoneRenovation => {}
        crate::cards::PassiveRule::PastureWithoutStableBonus(n) => {
            p.pasture_without_stable_bonus += n
        }
        crate::cards::PassiveRule::LawnFertilizerSizeOne => p.lawn_fertilizer_size_one = true,
        crate::cards::PassiveRule::UnfencedStableBonus(n) => p.unfenced_stable_bonus += n,
        crate::cards::PassiveRule::PastureWithStableBonus(n) => p.pasture_with_stable_bonus += n,
        crate::cards::PassiveRule::ExtraSowCropPerField(n) => p.extra_sow_crop_per_field += n,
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
    let played = player.played_cards.clone();
    for card_id in &played {
        let Some(card) = card_set.definition(card_id) else {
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
    // Count distinct crop types from the sow detail.
    let distinct_crops = count_distinct_sown_crops(trigger.sow_detail.as_ref());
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
        Some(Detail::Cultivate { plantings, .. }) => {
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
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(good, next);
    Ok(EffectResult::Resolved)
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

// B134 名家録の編纂者 (Housebook Master): gain `food` food and `points`
// bonus points when the just-dispatched ClayConstruction event was the
// owner's renovation ENDING at the stone house (the wood->clay->stone
// ladder makes that once per game) and the current round is within
// `min_round..=max_round`. The condition scan gates the same predicate;
// this defensive re-check keeps every dispatch path (chosen-trigger
// execution included) on the printed table. Food goes to the supply; bonus
// points accumulate in `Player::bonus_points` (not `card_points` — printed
// points must keep matching played cards exactly, same as B132).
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

// True when the clay-construction event was a Fireplace -> Cooking Hearth
// upgrade: a かまど (Fireplace2/Fireplace3) present in the pre-action
// snapshot is gone now, and a 調理場 (Hearth4/Hearth5) present now was absent
// before. `engine::buy_improvement` is the only writer that swaps a fireplace
// for a hearth (PurchaseMode::Auto / Exchange), so this signature is exactly
// the printed upgrade. Shared by the trigger condition
// (`effect_condition_holds`) and the A041 handler so the gate can never
// disagree with the execution.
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
            // The hearth count grew and the fireplace count shrank by the same
            // amount: `engine::buy_improvement` removes exactly one fireplace
            // and adds exactly one hearth in the exchange purchase mode, so
            // the two deltas match only on a Fireplace -> Cooking Hearth
            // upgrade. Counting (instead of "any fireplace is gone") keeps the
            // detection correct for a player who owns several fireplaces and
            // upgrades only one of them.
            let fireplace_delta = count_fireplaces(&prev.improvements)
                .saturating_sub(count_fireplaces(&player.improvements));
            let hearth_delta = count_hearths(&player.improvements)
                .saturating_sub(count_hearths(&prev.improvements));
            fireplace_delta == 1 && hearth_delta == 1
        })
}

// A041 キッチンスライサー (Vegetable Slicer): gain `wood` wood and
// `vegetable` vegetables at the end of each Fireplace -> Cooking Hearth
// upgrade. The printed gain is fixed and unconditional once the upgrade
// condition holds, so it applies directly (same shape as the D081
// renovation gain).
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

// A120 レンガ大工 (Clay Hut Builder): schedule `amount` of `good` on each of
// the next `rounds` round spaces, once per game, at the end of a renovation
// that left the house no longer wooden. Written into the owner's public
// schedule so the shared round-start collector
// (`handle_start_round_collect_own_round_space`) pays this card's own
// deliveries and nothing else; rounds past the last one are dropped by the
// schedule helper.
fn handle_after_renovation_place_on_round_spaces(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    good: &Good,
    amount: u32,
    rounds: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // Same gate as the condition scan (defense in depth for the chosen-order
    // executor): a renovation that left the house non-wooden.
    if !renovation_qualifies(ctx.player, trigger) || ctx.player.house == House::Wood {
        return Ok(EffectResult::Resolved);
    }
    // Spec frequency once_per_game. The game-wide counter is never cleared
    // per round, and it is incremented before scheduling so a pause/resume
    // (the engine stamps the pause into the state hash) cannot re-arm the
    // card and schedule a second set of rounds.
    if ctx.card_uses_game.get(card_id).copied().unwrap_or(0) >= 1 {
        return Ok(EffectResult::Resolved);
    }
    *ctx.card_uses_game.entry(card_id.to_string()).or_insert(0) += 1;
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
// ============================================================================

// Legacy compatibility functions (kept for equivalence testing).
// These are the original implementations from cards.rs, renamed with _legacy suffix.
#[cfg(test)]
pub mod legacy;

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

/// テスト用: FieldGainedProbe のハンドラ。`DispatchContext::fields_gained_this_event`
/// だけを `good` としてプレイヤー供給に加算し、フィールド獲得イベントの
/// ディスパッチとイベント内獲得枚数がエフェクトに到達することを observable にする。
#[cfg(test)]
fn handle_field_gained_probe(
    ctx: &mut DispatchContext<'_>,
    good: Good,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    let amount = ctx.fields_gained_this_event;
    let next = p
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource overflow")?;
    p.supply.set(good, next);
    Ok(EffectResult::Resolved)
}

/// C008 植物性肥料 (Plant Fertilizer): on play, every field of the owner that
/// holds exactly one good immediately gets one more good of the SAME type
/// (BGA spec `add_good_to_single_good_fields`, `same_type: true`).
///
/// Scope decisions (recorded because the printed card leaves them to the
/// rules): a field "holds exactly one good" when it carries a crop whose
/// standing goods count is exactly 1 (`Tile::Field { crop: Some(_),
/// remaining: 1 }`); fallow fields (`crop: None`) and fields holding 2+ goods
/// are never touched. The added good is the field's own crop, so the tile's
/// `remaining` counter rises by `amount` (the engine's per-field goods
/// counter, the same one sowing writes and harvesting consumes). The owner's
/// own farm is the only state read, so no player decision is needed and the
/// hand-less `cards::apply_on_play_effects` projection applies the identical
/// arithmetic.
fn handle_on_play_add_good_to_single_good_fields(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
) -> Result<EffectResult, String> {
    add_good_to_single_good_fields(&mut ctx.player.farm, amount)?;
    Ok(EffectResult::Resolved)
}

/// Shared C008 arithmetic: every field holding exactly one good gets `amount`
/// more goods of its own crop. Fail-closed on per-field counter overflow so a
/// corrupt save cannot silently wrap the goods count; a farm with no
/// single-good field is a legal no-op (the spec's C008-zero contract case).
pub(crate) fn add_good_to_single_good_fields(
    farm: &mut [crate::model::Cell],
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    for cell in farm.iter_mut() {
        if let Tile::Field {
            crop: Some(_),
            ref mut remaining,
        } = cell.tile
        {
            if *remaining == 1 {
                let grown = u32::from(*remaining)
                    .checked_add(amount)
                    .ok_or("plant fertilizer: field goods overflow")?;
                if grown > u32::from(u8::MAX) {
                    return Err("plant fertilizer: field goods exceed the per-field cap".into());
                }
                *remaining = grown as u8;
            }
        }
    }
    Ok(())
}

/// B092 靴下編み (Little Stick Knitter): from `min_round` on, every use of
/// `space` (the Sheep Market accumulation space) grows the family when an
/// empty housing slot exists. Printed text: 「ラウンド5から、累積スペース
/// 「羊市場」を使うたびに、追加で「住む場所があれば家族を増やす」アクションを
/// 得る。」 The effect is not optional, so the growth is applied without a
/// decision. The "additional action" places no person, and the growth uses the
/// same `Player::grow_family(true)` mutation as the Build Rooms growth (five
/// person cap, rooms + B010 housing + A085 Homekeeper capacity).
///
/// `round` is the game round captured by `DispatchContext`; `min_round` is the
/// printed round gate. The scan already filters both, and the handler repeats
/// them so a direct call can never grow the family out of window.
fn handle_after_worker_space_family_growth_if_room(
    ctx: &mut DispatchContext<'_>,
    space: &Space,
    min_round: u8,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::WorkerPlaced {
        return Ok(EffectResult::Resolved);
    }
    if trigger.space != Some(*space) {
        return Ok(EffectResult::Resolved);
    }
    if ctx.round < min_round {
        return Ok(EffectResult::Resolved);
    }
    // `grow_family(true)` rejects the family cap and a missing empty room;
    // B092 prints no fallback benefit, so a rejected growth grants nothing.
    ctx.player.grow_family(true)?;
    Ok(EffectResult::Resolved)
}

/// C021 石の心臓 (Heart of Stone): when the round card revealed at THIS round
/// start is a stone-quarry space (`round_cards` lists the printed West/East
/// Quarry), the owner immediately grows the family if an empty housing slot
/// exists — no person is placed. Printed text: 「累積スペース「石切り場」が
/// 公開されるたび、あなたの家に空き部屋がある場合すぐに、人物を配置せずに
/// 「家族を増やす」アクションを行うことができる。」
///
/// Only `revealed_round_cards.last()` is inspected: `Game::start_round` pushes
/// exactly this round's card last, so a quarry revealed before C021 was played
/// (or in a round where the owner had no free room) can never fire late. Like
/// B092 the printed effect is not optional, so no decision is raised, and the
/// growth is `Player::grow_family(true)`.
fn handle_start_round_family_growth_if_revealed(
    ctx: &mut DispatchContext<'_>,
    round_cards: &[crate::model::RoundCard],
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.event_kind != EventKind::RoundStart {
        return Ok(EffectResult::Resolved);
    }
    let Some(revealed) = trigger.revealed_round_cards.last() else {
        return Ok(EffectResult::Resolved);
    };
    if !round_cards.contains(revealed) {
        return Ok(EffectResult::Resolved);
    }
    // `grow_family(true)` enforces the family cap and the empty-room gate;
    // C021 prints no fallback benefit, so a rejected growth grants nothing.
    ctx.player.grow_family(true)?;
    Ok(EffectResult::Resolved)
}

// A073 農業用肥料: 同一アクションで未使用→使用済みになった農場マスが
// n 以上なら、オーナーの granted-action ストアに "sow" を 1 つ追加する。
// pending decision にはせず、後続の手番で free action として実行する。
// 付与条件は can_sow（空の畑と穀物/野菜在庫）を満たす場合のみ。
fn handle_after_worker_space_grant_sow(
    ctx: &mut DispatchContext<'_>,
    _n: usize,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // can_sow ゲートを満たす場合のみ付与する（headless 適用のため pause しない）。
    if !crate::engine::can_sow(ctx.player) {
        return Ok(EffectResult::Resolved);
    }
    ctx.player
        .granted_actions
        .push(crate::model::GrantedAction {
            kind: "sow".to_string(),
            source_card: "A073".to_string(),
        });
    Ok(EffectResult::Resolved)
}

// C048 農園: 未使用農場スペースを使用した各アクション後に food 1。
fn handle_after_worker_space_gain_if_unused_used(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: Good,
    amount: u32,
    _trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    ctx.player.supply.gain(good, amount);
    Ok(EffectResult::Resolved)
}

// C157 資源分析者 (Resource Analyzer): before the start of each round, gain
// `amount` of `good` when the owner holds strictly MORE of at least
// `min_distinct_types` of the `goods` classes than EVERY other player.
//
// The printed card names the four building resources (wood, clay, reed, stone)
// and asks for two of them, so `goods` carries all four and the count of
// qualifying classes is compared against `min_distinct_types`. The comparison
// is judged over the dispatcher's `all_players` snapshot, which also carries
// the owner: the owner is skipped by `Player::id` so a snapshot reordering can
// never make the card compare a player with themselves. A table with fewer
// than two seats never satisfies "every other player", and with no other player
// present the card grants nothing (fail closed) — the printed card is 4-player
// only, so this path is a guard, not a rule.
//
// The material classes used are the four the card prints. The `goods` field is
// kept in the variant instead of a hard-coded list so a future printing with a
// different class set needs no new variant; the count is the number of classes
// that qualify, not the total surplus.
fn handle_start_round_gain_if_building_resources_exceed_all(
    ctx: &mut DispatchContext<'_>,
    goods: &[Good],
    min_distinct_types: u8,
    good: &Good,
    amount: u32,
    all_players: &[Player],
) -> Result<EffectResult, String> {
    let owner = ctx.player.id;
    let mut others = all_players.iter().filter(|other| other.id != owner);
    let Some(first_other) = others.next() else {
        return Ok(EffectResult::Resolved);
    };
    // Per class, the largest count held by any OTHER player.
    let mut rivals: Vec<u32> = goods.iter().map(|g| first_other.supply.get(*g)).collect();
    for other in others {
        for (index, g) in goods.iter().enumerate() {
            rivals[index] = rivals[index].max(other.supply.get(*g));
        }
    }
    // The owner strictly leads a class when their own count exceeds every other
    // player's. Requiring at least one unit keeps "0 vs 0" from counting as a
    // lead.
    let leading = goods
        .iter()
        .enumerate()
        .filter(|(index, g)| {
            let own = ctx.player.supply.get(**g);
            own > 0 && own > rivals[*index]
        })
        .count();
    if leading < usize::from(min_distinct_types) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start resource comparison overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// C159 漁師の友人 (Fisherman's Friend): at each round start, gain
// `amount * max(0, food_on(space_a) - food_on(space_b))` food from the general
// supply. The printed card compares 小劇場 (Small Theater, a BGA-specific food
// accumulation space that the board contract records as the 4-player-only
// [`crate::model::Space::TravelingPlayers`] slot) with 漁 (Fishing) and pays the
// difference; both are food accumulation spaces whose standing counts live in
// the public `accumulations` map the round-start dispatcher threads read-only
// through `DispatchContext`. A missing entry is the standing zero, so a
// dispatch path without the map grants nothing instead of guessing.
fn handle_start_round_gain_accumulation_difference(
    ctx: &mut DispatchContext<'_>,
    space_a: Space,
    space_b: Space,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(accumulations) = ctx.accumulations.as_deref() else {
        return Ok(EffectResult::Resolved);
    };
    let higher = accumulations.get(&space_a).copied().unwrap_or(0);
    let lower = accumulations.get(&space_b).copied().unwrap_or(0);
    let difference = higher.saturating_sub(lower);
    if difference == 0 {
        return Ok(EffectResult::Resolved);
    }
    let bonus = difference
        .checked_mul(amount)
        .ok_or("round-start accumulation difference overflow")?;
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(bonus)
        .ok_or("round-start accumulation difference overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// D048 市民のはりぼて (Civic Facade): before the start of each round, gain
// `amount` of `good` when the owner's HAND holds more occupations than minor
// improvements. Both hand slices are private state owned by `CardState`, so the
// handler classifies each card id through the card set — the same hand-aware
// shape B005 経験の蓄積 uses for its hand-occupation count. Cards whose
// definition is missing from the set are counted for neither side (fail
// closed), so an inconsistent set can under-count but never invent a surplus.
fn handle_start_round_gain_if_hand_occupations_exceed_improvements(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    // The hand that counts is the CARD OWNER's, not the acting player's: the
    // round-start dispatcher acts for the start player while it resolves every
    // seat's cards, so `ctx.actor` would read the wrong hand whenever the owner
    // is not the start player.
    let owner = ctx.card_owner;
    let Some(hand) = ctx.cards.hands.get(owner) else {
        return Ok(EffectResult::Resolved);
    };
    let mut occupations = 0usize;
    let mut improvements = 0usize;
    for id in hand {
        match ctx.card_set.definition(id).map(|card| card.kind) {
            Some(crate::cards::CardKind::Occupation) => occupations += 1,
            Some(crate::cards::CardKind::MinorImprovement) => improvements += 1,
            None => {}
        }
    }
    if occupations <= improvements {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    let next = p
        .supply
        .get(*good)
        .checked_add(amount)
        .ok_or("round-start hand-count overflow")?;
    p.supply.set(*good, next);
    Ok(EffectResult::Resolved)
}

// E168 見習い調教師 (Animal Tamer's Apprentice): at the start of each round,
// the owner gains 1 sheep per empty wooden room, 1 wild boar per empty clay
// room and 1 cattle per empty stone room.
//
// An empty room is a room with nobody living in it. Family members fill the
// owner's rooms in order, so `empty_rooms = max(0, rooms - family)`; the rooms
// are all built in the current house material, so only that material's animal
// is granted. The game caps a farmyard at 15 cells and a hand is never larger
// than the room count, so the count is bounded. Placement reuses the on-play
// animal path ([`auto_animal_plan`] + `engine::place_animals`: free capacity
// first, overflow discarded), which also keeps the round-start pause
// prohibition intact — the round-start dispatcher never pauses.
fn handle_start_round_gain_animal_per_empty_room(
    ctx: &mut DispatchContext<'_>,
) -> Result<EffectResult, String> {
    let animal = match ctx.player.house {
        crate::model::House::Wood => Animal::Sheep,
        crate::model::House::Clay => Animal::Boar,
        crate::model::House::Stone => Animal::Cattle,
    };
    let empty_rooms = ctx
        .player
        .rooms()
        .saturating_sub(usize::from(ctx.player.family));
    if empty_rooms == 0 {
        return Ok(EffectResult::Resolved);
    }
    let plan = auto_animal_plan(ctx.player, animal, empty_rooms as u32);
    crate::engine::place_animals(
        ctx.player,
        &plan,
        empty_rooms as u32,
        &ctx.card_set.definitions,
    )
    .map_err(|e| format!("round-start animal placement failed: {e}"))?;
    // A153/B154: every completed acquisition feeds the acquisition site.
    crate::card_events::award_animal_acquisition_bonuses(ctx.card_set, ctx.player)?;
    Ok(EffectResult::Resolved)
}

// A054 信用貸し (Credit): at the end of each round WITHOUT a harvest,
// pay `amount` food or take one begging marker when the stock cannot
// cover it (spec `otherwise: begging_marker`; the payment is forced, so
// no decision is needed and the round-end dispatcher resolves it, the
// same greedy rule every round-boundary effect uses). The condition
// scan already gated the site to `EventKind::RoundEnd` + a non-harvest
// round; re-checked here for chosen-order executor parity.
fn handle_round_end_pay_food_or_begging(
    ctx: &mut DispatchContext<'_>,
    amount: u32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    if trigger.site != EventKind::RoundEnd || crate::model::HARVEST_ROUNDS.contains(&ctx.round) {
        return Ok(EffectResult::Resolved);
    }
    let p = &mut ctx.player;
    if p.supply.food >= amount {
        p.supply.pay(Good::Food, amount)?;
    } else {
        p.begging += 1;
    }
    Ok(EffectResult::Resolved)
}

// A033 新しい土地 (Big Country) / B033 暖炉 (Mantlepiece): on play, gain
// `points_per_round` bonus points per complete round that has not started yet
// (`cards::remaining_rounds(round) = 14 - round`; current round excluded).
// Points accumulate in `Player::bonus_points` (B132 precedent) and count at
// final scoring; printed card points stay in `card_points`.
fn handle_on_play_gain_points_per_remaining_round(
    ctx: &mut DispatchContext<'_>,
    points_per_round: u32,
    round: u8,
) -> Result<EffectResult, String> {
    let remaining_rounds = crate::cards::remaining_rounds(round);
    let gain = points_per_round
        .checked_mul(u32::from(remaining_rounds))
        .ok_or("bonus points overflow")?;
    let p = &mut ctx.player;
    let next = p
        .bonus_points
        .checked_add(i32::try_from(gain).map_err(|_| "bonus points overflow")?)
        .ok_or("bonus points overflow")?;
    p.bonus_points = next;
    Ok(EffectResult::Resolved)
}

// A020 畝立て鋤 (Double-Turn Plow): plow UP TO `fields` fields,
// stopping when no legal cell remains (「畑2つまで耕せる」). The
// exact-placement sibling (`auto_plow_fields`) fails instead when the
// farm runs out of legal cells; this card's printed "up to" keeps the
// play alive.
fn handle_on_play_plow_up_to_fields(
    ctx: &mut DispatchContext<'_>,
    fields: u32,
    adjacent: bool,
) -> Result<EffectResult, String> {
    crate::engine::auto_plow_up_to_fields(ctx.player, fields, adjacent)?;
    Ok(EffectResult::Resolved)
}

#[allow(clippy::too_many_arguments)]
fn handle_bake_bread_optional_exchange(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    give: &Good,
    give_amount: u32,
    receive: &Good,
    receive_amount: u32,
    bonus_points: i32,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    // An unaffordable optional exchange is simply unavailable: no pause and no
    // partial payment. The typed decision carries every parameter so resuming
    // never has to trust mutable card/context data.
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
    Ok(EffectResult::Pending(PendingDecision::new(
        0,
        ctx.card_owner,
        kind,
        String::new(),
        context,
    )))
}

fn handle_person_on_accumulation_space_gain(
    ctx: &mut DispatchContext<'_>,
    good: &Good,
    amount: u32,
) -> Result<EffectResult, String> {
    let Some(occupants) = ctx.space_occupant_players else {
        return Ok(EffectResult::Resolved);
    };
    let owner = ctx.card_owner;
    let people = occupants
        .iter()
        .filter(|(space, _)| {
            space.accumulation().is_some()
                || matches!(
                    space,
                    Space::SheepMarket | Space::PigMarket | Space::CattleMarket
                )
        })
        .map(|(_, occupants)| {
            occupants
                .iter()
                .filter(|&&occupant| occupant == owner)
                .count() as u32
        })
        .sum::<u32>();
    let gained = amount.checked_mul(people).ok_or("card resource overflow")?;
    ctx.player.supply.gain(*good, gained);
    Ok(EffectResult::Resolved)
}

fn handle_on_play_gain_by_remaining_rounds(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    good: &Good,
    rows: &[(u8, u32)],
) -> Result<EffectResult, String> {
    let remaining = crate::cards::remaining_rounds(ctx.round);
    let amount = crate::cards::remaining_rounds_gain(rows, remaining);
    if amount == 0 {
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
